// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! One PostgreSQL container shared by the tests that run at the same time, one database per test.

use std::{
    cell::RefCell,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Once, PoisonError, Weak,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use contract_broker::{
    account::Passwords,
    api::{self, AppState},
    auth,
    config::{DEFAULT_BODY_LIMIT, RuntimeSettings},
    model::{Role, ServiceName, TeamName, Username},
    store::{AccountStore, AdminStore, Store, postgres::PgStore, postgres::PoolSettings},
};
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection};
use testcontainers_modules::{
    postgres::Postgres,
    testcontainers::{Container, ImageExt, runners::SyncRunner},
};
use tower::ServiceExt;

/// The container is removed when the last test that uses it ends.
struct Server {
    base_url: String,
    container: Option<Container<Postgres>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(container) = self.container.take() {
            // The blocking client must not be dropped inside an async runtime.
            let removed = std::thread::spawn(move || drop(container)).join();
            if removed.is_err() {
                eprintln!("the PostgreSQL test container could not be removed");
            }
        }
    }
}

fn server() -> Arc<Server> {
    static SERVER: Mutex<Weak<Server>> = Mutex::new(Weak::new());
    let mut shared = SERVER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(server) = shared.upgrade() {
        return server;
    }
    let started = std::thread::spawn(|| {
        let container = Postgres::default()
            .with_tag("17-alpine")
            .start()
            .expect("start PostgreSQL (is Docker running?)");
        let host = container.get_host().expect("container host");
        let port = container.get_host_port_ipv4(5432).expect("container port");
        Server {
            base_url: format!("postgres://postgres:postgres@{host}:{port}"),
            container: Some(container),
        }
    })
    .join()
    .expect("PostgreSQL test container");
    let server = Arc::new(started);
    *shared = Arc::downgrade(&server);
    server
}

/// Settings small enough for many tests against one server.
pub fn pool_settings() -> PoolSettings {
    PoolSettings {
        max_connections: 2,
        acquire_timeout: Duration::from_secs(30),
        ..PoolSettings::default()
    }
}

/// An empty database with a connected store.
pub struct Db {
    pub url: String,
    pub store: PgStore,
    _server: Arc<Server>,
}

impl Db {
    pub async fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let server = server();
        let name = format!("test_{}", NEXT.fetch_add(1, Ordering::Relaxed));
        // The random suffix keeps names unique if a second server is ever started.
        let name = format!("{name}_{}", std::process::id());
        let mut admin = PgConnection::connect(&format!("{}/postgres", server.base_url))
            .await
            .expect("connect to PostgreSQL");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut admin)
            .await
            .expect("create database");
        admin.close().await.expect("close");
        let url = format!("{}/{name}", server.base_url);
        let store = PgStore::connect(&url, pool_settings())
            .await
            .expect("connect and migrate");
        Self {
            url,
            store,
            _server: server,
        }
    }

    /// A further database on the same server, without any table.
    pub async fn empty_database(&self) -> String {
        let name = format!("{}_empty", self.url.rsplit('/').next().unwrap());
        let mut admin = PgConnection::connect(&self.url).await.expect("connect");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut admin)
            .await
            .expect("create database");
        admin.close().await.expect("close");
        let (server, _) = self.url.rsplit_once('/').unwrap();
        format!("{server}/{name}")
    }

    /// A team with a token that has registered the services; returns the clear token and its
    /// id.
    pub async fn team(&self, team: &str, services: &[&str]) -> (String, i64) {
        let team = TeamName::new(team).unwrap();
        self.store.add_team(&team).await.unwrap();
        let token = auth::generate().unwrap();
        let id = self.store.add_token(&team, &token.hash).await.unwrap();
        for service in services {
            let service = ServiceName::new(*service).unwrap();
            self.store.register(&service, None, id).await.unwrap();
        }
        (token.clear, id)
    }
}

/// A response of the router.
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub text: String,
    /// The body as sent, for files that are not text.
    pub bytes: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|e| panic!("{e}: {}", self.text))
    }
}

/// The password of the test accounts.
pub const PASSWORD: &str = "a long test password";

/// What a signed-in browser holds.
#[derive(Debug, Clone)]
pub struct Browser {
    /// `cb_session=...`
    pub cookie: String,
    /// The CSRF token of the session.
    pub csrf: String,
}

impl Browser {
    /// The browser after a successful sign-in.
    pub fn of(reply: &Reply) -> Self {
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        let set = reply.headers[header::SET_COOKIE].to_str().unwrap();
        Self {
            cookie: set.split(';').next().unwrap().to_owned(),
            csrf: reply.json()["csrf_token"].as_str().unwrap().to_owned(),
        }
    }
}

/// Settings that the configuration page can show.
pub fn settings() -> RuntimeSettings {
    RuntimeSettings {
        listen: "127.0.0.1:8080".into(),
        transport: "plain",
        database_engine: "postgres".into(),
        database_host: "db.internal".into(),
        database_name: Some("contracts".into()),
        ..RuntimeSettings::default()
    }
}

/// A directory of its own, removed at the end.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cb-it-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A certificate for `localhost` and its key in `folder`, as the paths of the two files; the key
/// is private to its owner, as the broker requires.
pub fn tls_pair(folder: &Path) -> (PathBuf, PathBuf) {
    let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let (certificate, key) = (folder.join("pair.crt"), folder.join("pair.key"));
    std::fs::write(&certificate, pair.cert.pem()).unwrap();
    contract_broker::settings::write_private(&key, pair.signing_key.serialize_pem().as_bytes())
        .unwrap();
    (certificate, key)
}

/// The HTTP service over a fresh database.
pub struct App {
    pub db: Db,
    pub router: Router,
}

impl App {
    pub async fn new() -> Self {
        Self::with_limit(DEFAULT_BODY_LIMIT).await
    }

    pub async fn with_limit(body_limit: usize) -> Self {
        let db = Db::new().await;
        let state = AppState {
            settings: Arc::new(settings()),
            ..AppState::new(db.store.clone(), body_limit)
        };
        let router = api::router(state, Duration::from_secs(30));
        Self { db, router }
    }

    pub async fn send(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: impl Into<Body>,
    ) -> Reply {
        let bearer = token.map(|token| format!("Bearer {token}"));
        let headers: Vec<(&str, &str)> = bearer
            .iter()
            .map(|value| ("authorization", value.as_str()))
            .collect();
        self.request(method, path, &headers, body).await
    }

    /// A request with exactly these headers.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Reply {
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(body.into()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        Reply {
            status,
            headers,
            text: String::from_utf8_lossy(&bytes).into_owned(),
            bytes: bytes.to_vec(),
        }
    }

    /// A request as the broker's own page sends it: JSON, the cookie and the CSRF token.
    pub async fn browse(
        &self,
        browser: &Browser,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Reply {
        let mut headers = vec![("cookie", browser.cookie.as_str())];
        if method != Method::GET {
            headers.push(("content-type", "application/json"));
            headers.push(("x-csrf-token", browser.csrf.as_str()));
        }
        let body = body.map_or_else(Body::empty, |body| Body::from(body.to_string()));
        self.request(method, path, &headers, body).await
    }

    /// An account of this role with [`PASSWORD`].
    pub async fn account(&self, name: &str, role: Role) -> Username {
        let name = Username::new(name).unwrap();
        let hash = Passwords::default().hash(PASSWORD.into()).await.unwrap();
        self.db.store.create_user(&name, &hash, role).await.unwrap();
        name
    }

    pub async fn sign_in(&self, name: &str, password: &str) -> Reply {
        self.request(
            Method::POST,
            "/api/v1/session",
            &[("content-type", "application/json")],
            json!({"username": name, "password": password}).to_string(),
        )
        .await
    }

    /// A browser signed in to a new account of this role.
    pub async fn signed_in(&self, name: &str, role: Role) -> Browser {
        self.account(name, role).await;
        Browser::of(&self.sign_in(name, PASSWORD).await)
    }

    pub async fn get(&self, path: &str) -> Reply {
        self.send(Method::GET, path, None, Body::empty()).await
    }

    pub async fn put(&self, path: &str, token: &str, body: &Value) -> Reply {
        self.send(Method::PUT, path, Some(token), body.to_string())
            .await
    }

    pub async fn post(&self, path: &str, token: &str, body: &Value) -> Reply {
        self.send(Method::POST, path, Some(token), body.to_string())
            .await
    }

    /// Publishes a client definition that calls each provider once.
    pub async fn publish_clients(&self, token: &str, service: &str, version: &str, to: &[&str]) {
        let reply = self
            .put(
                &format!("/api/v1/services/{service}/versions/{version}/clients"),
                token,
                &clients(service, version, to),
            )
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }

    pub async fn publish_endpoints(&self, token: &str, service: &str, version: &str) {
        let reply = self
            .put(
                &format!("/api/v1/services/{service}/versions/{version}/endpoints"),
                token,
                &openapi(version),
            )
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }

    pub async fn deploy(&self, token: &str, service: &str, environment: &str, version: &str) {
        let reply = self
            .put(
                &format!("/api/v1/services/{service}/environments/{environment}/deployment"),
                token,
                &json!({"version": version}),
            )
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }
}

/// A small OpenAPI document whose title identifies it.
pub fn openapi(title: &str) -> Value {
    json!({
        "openapi": "3.0.3",
        "info": {"title": title, "version": "1"},
        "paths": {"/orders/{id}": {"get": {"responses": {"200": {"description": "ok"}}}}}
    })
}

/// A client definition with one call to each provider.
pub fn clients(service: &str, version: &str, providers: &[&str]) -> Value {
    let calls: Vec<Value> = providers
        .iter()
        .map(|provider| {
            json!({
                "id": format!("call-{provider}"), "library": "restclient", "provider": provider,
                "providerSource": "annotation", "method": "GET", "path": format!("/to-{provider}")
            })
        })
        .collect();
    json!({"schemaVersion": 1, "service": service, "version": version, "calls": calls,
           "unresolved": []})
}

thread_local! {
    /// The log lines of this thread, while a test collects them.
    static LOG: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// Writes into the collection of the thread that logs.
struct Log;

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        LOG.with_borrow_mut(|log| {
            if let Some(log) = log {
                log.extend_from_slice(bytes);
            }
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Starts collecting the log of this thread (a test's runtime runs on its own thread).
///
/// One subscriber for the whole process: with a subscriber per thread, a log line first reached
/// by another test at that moment could be remembered as one nobody listens to.
pub fn collect_log() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_ansi(false)
            .with_writer(|| Log)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("the only subscriber");
    });
    LOG.set(Some(Vec::new()));
}

/// What this thread has logged since `collect_log`.
pub fn collected_log() -> String {
    String::from_utf8(LOG.take().expect("the log is collected")).expect("the log is UTF-8")
}
