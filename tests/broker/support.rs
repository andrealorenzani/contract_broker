// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! One PostgreSQL container shared by the tests that run at the same time, one database per test.

use std::{
    sync::{
        Arc, Mutex, PoisonError, Weak,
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
    api::{self, AppState},
    auth,
    config::DEFAULT_BODY_LIMIT,
    model::{ServiceName, TeamName},
    store::{AdminStore, postgres::PgStore, postgres::PoolSettings},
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

    /// A team with a token that covers the services; returns the clear token and its id.
    pub async fn team(&self, team: &str, services: &[&str]) -> (String, i64) {
        let team = TeamName::new(team).unwrap();
        self.store.add_team(&team).await.unwrap();
        for service in services {
            let service = ServiceName::new(*service).unwrap();
            self.store.grant(&team, &service).await.unwrap();
        }
        let token = auth::generate().unwrap();
        let id = self.store.add_token(&team, &token.hash).await.unwrap();
        (token.clear, id)
    }
}

/// A response of the router.
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub text: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|e| panic!("{e}: {}", self.text))
    }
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
            store: Arc::new(db.store.clone()),
            body_limit,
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
        let mut request = Request::builder().method(method).uri(path);
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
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
            text: String::from_utf8(bytes.to_vec()).unwrap(),
        }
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
