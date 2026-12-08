// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The start without a command, the first set-up of the database, running without one and the
//! settings changed from the interface or from the command line.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{Method, StatusCode},
};
use clap::Parser;
use contract_broker::{
    api::{self, AppState, SETUP_HEADER},
    app,
    config::{Cli, DEFAULT_BODY_LIMIT},
    control::Control,
    launcher::Opener,
    model::Role,
    settings::{Context, DATABASE_URL_ENV, load},
    store::{AccountStore, MapStore, SecurityStore, backend::Backend},
    transport,
};
use rustls::{
    ClientConfig, RootCertStore,
    pki_types::{CertificateDer, ServerName, pem::PemObject},
    version,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{mpsc, oneshot},
};
use tokio_rustls::TlsConnector;

use crate::support::{App, Db, Reply, TempDir, pool_settings, settings};

const LAUNCH: &str = "cbl_test_launch_token";

fn context(folder: &Path) -> Context {
    Context {
        database_allow_unencrypted: false,
        path: Some(folder.join("settings.toml")),
        ..Context::default()
    }
}

/// The set-up fields of a test database.
fn fields(db: &Db) -> Value {
    let rest = db.url.strip_prefix("postgres://").unwrap();
    let (login, place) = rest.split_once('@').unwrap();
    let (user, password) = login.split_once(':').unwrap();
    let (address, name) = place.split_once('/').unwrap();
    let (host, port) = address.rsplit_once(':').unwrap();
    json!({"host": host, "port": port.parse::<u16>().unwrap(), "name": name,
           "user": user, "password": password})
}

/// A broker without a database, as the launcher builds it.
fn disconnected(folder: &Path) -> App2 {
    let backend = Backend::disconnected("no database is configured");
    let control = Control::new(
        context(folder),
        backend.clone(),
        pool_settings(),
        Some(LAUNCH),
    );
    let state = AppState {
        settings: Arc::new(settings()),
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    App2(api::router(state, Duration::from_secs(30)))
}

struct App2(Router);

impl App2 {
    async fn send(&self, method: Method, path: &str, token: Option<&str>, body: &str) -> Reply {
        use tower::ServiceExt;
        let mut request = axum::http::Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("host", "localhost:8080");
        if let Some(token) = token {
            request = request.header(SETUP_HEADER, token);
        }
        let response = self
            .0
            .clone()
            .oneshot(request.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        Reply {
            status,
            headers,
            text: String::from_utf8_lossy(&bytes).into_owned(),
            bytes: bytes.to_vec(),
        }
    }

    async fn get(&self, path: &str) -> Reply {
        self.send(Method::GET, path, None, "").await
    }
}

// covers: REQ-048
#[tokio::test]
async fn only_signed_in_callers_see_which_database_is_connected() {
    let app = App::new().await;
    let fields = fields(&app.db);
    let user = fields["user"].as_str().unwrap();
    let name = fields["name"].as_str().unwrap();
    let port = fields["port"].as_u64().unwrap();
    let host = fields["host"].as_str().unwrap();
    let password = fields["password"].as_str().unwrap();
    let details = format!("{user}@{host}:{port}/{name}");

    let forged = crate::support::Browser {
        cookie: "cb_session=cbs_forged".into(),
        csrf: String::new(),
    };
    let get = async |browser: Option<&crate::support::Browser>, path: &str| match browser {
        Some(browser) => app.browse(browser, Method::GET, path, None).await,
        None => app.get(path).await,
    };
    for anonymous in [None, Some(&forged)] {
        let status = get(anonymous, "/api/v1/status").await;
        assert_eq!(status.json()["database"], json!({"connected": true}));
        assert!(status.json().get("setupRequired").is_none());
        assert_eq!(status.headers["cache-control"], "no-store");
        let reply = get(anonymous, "/login").await;
        assert!(reply.text.contains("Database: connected"));
        assert!(!reply.text.contains(&details), "{}", reply.text);
        assert!(!reply.text.contains(name), "{}", reply.text);
        let sent = get(anonymous, "/config/database").await;
        assert_eq!(sent.headers["location"], "/login");
    }

    // Also an account without a role yet is signed in.
    for (account, role) in [("boss", Role::Admin), ("newcomer", Role::Untrusted)] {
        app.account(account, role).await;
        let reply = app.sign_in(account, crate::support::PASSWORD).await;
        let browser = crate::support::Browser::of(&reply);
        let status = get(Some(&browser), "/api/v1/status").await;
        assert_eq!(
            status.json()["database"],
            json!({"connected": true, "engine": "postgres", "host": host, "port": port, "name": name, "user": user})
        );
        assert_eq!(status.json()["setupRequired"], false);
        assert!(!status.text.contains("password"), "{}", status.text);
        for page in ["/", "/login", "/config/database", "/map"] {
            let reply = get(Some(&browser), page).await;
            assert!(reply.text.contains(&details), "{page}: {}", reply.text);
            let secret = format!("{user}:{password}@");
            assert!(!reply.text.contains(&secret), "{page}: {}", reply.text);
        }
    }
}

// covers: REQ-047, REQ-048, REQ-049
#[tokio::test]
async fn without_a_database_only_the_status_and_the_set_up_answer() {
    let folder = TempDir::new("nodb");
    let app = disconnected(folder.path());
    let status = app.get("/api/v1/status").await;
    assert_eq!(status.status, StatusCode::OK);
    // The reason, which can name the server, is not told.
    assert_eq!(status.json(), json!({"database": {"connected": false}}));
    for path in ["/api/v1/services", "/api/v1/map", "/api/v1/nothing"] {
        let reply = app.get(path).await;
        assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(reply.json()["error"], "no_database");
    }
    let mcp = app.send(Method::POST, "/mcp", None, "{}").await;
    assert_eq!(mcp.status, StatusCode::SERVICE_UNAVAILABLE, "{}", mcp.text);
    let root = app.get("/").await;
    assert_eq!(root.status, StatusCode::SEE_OTHER);
    assert_eq!(root.headers["location"], "/setup");
    for page in ["/setup", "/login", "/config", "/config/users", "/map"] {
        let reply = app.get(page).await;
        assert!(!reply.text.contains("configured"), "{page}: {}", reply.text);
        assert!(
            reply.text.contains("No database is connected"),
            "{page}: {}",
            reply.text
        );
    }
}

// covers: REQ-047, REQ-048, REQ-052
#[tokio::test]
async fn the_set_up_needs_the_launch_token_and_saves_only_a_working_database() {
    let folder = TempDir::new("setup");
    let app = disconnected(folder.path());
    let db = Db::new().await;
    let good = fields(&db);
    let file = folder.path().join("settings.toml");
    for token in [None, Some("cbl_wrong")] {
        let reply = app
            .send(
                Method::PUT,
                "/api/v1/setup/database",
                token,
                &good.to_string(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN);
        assert_eq!(reply.json()["error"], "setup_token_invalid");
    }
    let mut wrong = good.clone();
    wrong["password"] = json!("not-the-password");
    for path in ["/api/v1/setup/database/test", "/api/v1/setup/database"] {
        let method = if path.ends_with("test") {
            Method::POST
        } else {
            Method::PUT
        };
        let reply = app
            .send(method, path, Some(LAUNCH), &wrong.to_string())
            .await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            reply.text
        );
        assert_eq!(reply.json()["error"], "database_unreachable");
        assert!(!reply.text.contains("not-the-password"), "{}", reply.text);
        // covers: REQ-097
        let message = reply.json()["message"].as_str().unwrap().to_owned();
        assert!(message.contains("authentication failed"), "{message}");
    }
    assert!(!file.exists(), "nothing is saved");
    let path = "/api/v1/setup/database/test";
    let tested = app
        .send(Method::POST, path, Some(LAUNCH), &good.to_string())
        .await;
    assert_eq!(tested.status, StatusCode::NO_CONTENT, "{}", tested.text);
    assert!(!file.exists(), "a test saves nothing");
    let path = "/api/v1/setup/database";
    let saved = app
        .send(Method::PUT, path, Some(LAUNCH), &good.to_string())
        .await;
    assert_eq!(saved.status, StatusCode::NO_CONTENT, "{}", saved.text);
    assert!(load(&file).unwrap().database.is_some());
    // The same running broker now uses it, with its first administrator.
    assert_eq!(app.get("/api/v1/services").await.status, StatusCode::OK);
    let status = app.get("/api/v1/status").await.json();
    assert_eq!(status, json!({"database": {"connected": true}}));
    assert!(app.get("/login").await.text.contains("Database: connected"));
    let again = app
        .send(Method::PUT, path, Some(LAUNCH), &good.to_string())
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

// covers: REQ-051, REQ-052, REQ-078
#[tokio::test]
async fn an_administrator_changes_the_settings_and_the_database() {
    let app = App::new().await;
    let folder = TempDir::new("settings");
    let backend = Backend::connected(app.db.store.clone());
    let mut sources = context(folder.path());
    sources
        .env
        .insert("CONTRACTBROKER_POOL_SIZE".into(), "7".into());
    let control = Control::new(sources, backend.clone(), pool_settings(), None);
    let state = AppState {
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    app.account("chief", Role::Admin).await;
    let app = App {
        router: api::router(state, Duration::from_secs(30)),
        db: app.db,
    };
    let admin = crate::support::Browser::of(&app.sign_in("chief", crate::support::PASSWORD).await);
    let put = async |path: &str, body: Value| {
        let path = format!("/api/v1/admin/{path}");
        app.browse(&admin, Method::PUT, &path, Some(body)).await
    };
    let saved = put("settings/running", json!({"body_limit": 4096})).await;
    assert_eq!(saved.status, StatusCode::NO_CONTENT, "{}", saved.text);
    let fixed = put("settings/running", json!({"pool_size": 3})).await;
    assert_eq!(fixed.status, StatusCode::CONFLICT, "{}", fixed.text);
    let startup = json!({"listen": "0.0.0.0:80", "http_listen": "127.0.0.1:8081"});
    let saved = put("settings/startup", startup).await;
    assert_eq!(saved.status, StatusCode::NO_CONTENT, "{}", saved.text);
    // Each part has its own fields, and the start-up checks refuse what could not start.
    for (path, body) in [
        ("settings/running", json!({"listen": "127.0.0.1:1"})),
        ("settings/running", json!({"body_limit": 0})),
        ("settings/startup", json!({"body_limit": 1})),
        ("settings/startup", json!({"http_listen": "localhost:1"})),
        ("settings/startup", json!({"http_listen": "0.0.0.0:80"})),
        ("settings/startup", json!({"http_listen": "0.0.0.0:8081"})),
        ("settings/startup", json!({"http_listen": "[::1]:8081"})),
        ("settings/startup", json!({"http_listen": "127.0.0.2:8081"})),
        ("settings/startup", json!({"tls_certificate": "/nowhere"})),
    ] {
        let bad = put(path, body.clone()).await;
        assert_eq!(
            bad.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}: {}",
            bad.text
        );
    }
    let shown = app
        .browse(&admin, Method::GET, "/api/v1/admin/settings", None)
        .await
        .json();
    assert_eq!(shown["editable"]["http_listen"]["value"], "127.0.0.1:8081");
    assert_eq!(shown["editable"]["http_listen"]["source"], "file");
    let other = Db::new().await;
    let target = fields(&other);
    let moved = put("settings/database", target.clone()).await;
    assert_eq!(moved.status, StatusCode::NO_CONTENT, "{}", moved.text);
    // The new database is in use at once: the session of the old one is gone.
    let after = app
        .browse(&admin, Method::GET, "/api/v1/admin/settings", None)
        .await;
    assert_eq!(after.status, StatusCode::UNAUTHORIZED);
    assert_eq!(other.store.users().await.unwrap().len(), 1);
    let file = load(&folder.path().join("settings.toml")).unwrap();
    assert_eq!(file.server.body_limit, Some(4096));
    assert_eq!(file.server.http_listen.as_deref(), Some("127.0.0.1:8081"));
    assert_eq!(
        file.database.unwrap().name,
        target["name"].as_str().unwrap()
    );
    let status = app.get("/api/v1/status").await.text;
    assert!(!status.contains("password"), "{status}");
}

async fn command(args: &[&str], settings: &Path, input: &str) -> Result<String, String> {
    let cli = Cli::try_parse_from([&["contract_broker"][..], args].concat()).unwrap();
    let context = Context {
        database_allow_unencrypted: false,
        path: Some(settings.to_owned()),
        ..Context::default()
    };
    let mut out = Vec::new();
    app::run_with(
        cli.command,
        context,
        &Silent,
        async {},
        &mut input.as_bytes(),
        &mut out,
    )
    .await
    .map_err(|error| error.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

struct Silent;

impl Opener for Silent {
    fn open(&self, _: &str) -> std::io::Result<()> {
        Ok(())
    }
}

// covers: REQ-050, REQ-051, REQ-052, REQ-056, REQ-083, REQ-090
#[tokio::test]
async fn the_command_line_does_what_the_interface_does() {
    let folder = TempDir::new("cli");
    let file = folder.path().join("settings.toml");
    let db = Db::new().await;
    let target = fields(&db);
    let text = |key: &str| target[key].as_str().unwrap().to_owned();
    let none = command(&["config", "database", "test"], &file, "").await;
    assert!(none.unwrap_err().contains("no database"));
    let port = target["port"].to_string();
    let set = [
        "config",
        "database",
        "set",
        "--host",
        &text("host"),
        "--port",
        &port,
        "--name",
        &text("name"),
        "--user",
        &text("user"),
    ];
    let password = format!("{}\n", text("password"));
    command(&set, &file, &password).await.unwrap();
    let tested = command(&["config", "database", "test"], &file, "").await;
    assert!(tested.unwrap().contains("answers"));
    let shown = command(&["config", "show"], &file, "").await.unwrap();
    assert!(shown.contains("passwordSet"), "{shown}");
    assert!(!shown.contains("\"password\":"), "{shown}");

    // The saved database serves the administration commands.
    command(
        &["admin", "user", "add", "ada", "reader"],
        &file,
        "a temporary password\n",
    )
    .await
    .unwrap();
    let users = command(&["admin", "user", "list"], &file, "")
        .await
        .unwrap();
    assert!(users.contains("ada\treader\tenabled\tyes"), "{users}");
    command(&["admin", "team", "add", "red"], &file, "")
        .await
        .unwrap();
    // A fault needs a service the broker knows: an alias makes `shop` known.
    let url = &db.url;
    let store = contract_broker::store::postgres::PgStore::connect(url, pool_settings())
        .await
        .unwrap();
    let name = |text: &str| contract_broker::model::ServiceName::new(text).unwrap();
    store
        .set_alias(&name("shop"), Some(&name("Shop")), None)
        .await
        .unwrap();
    store.close().await;
    command(&["admin", "fault", "set", "shop"], &file, "")
        .await
        .unwrap();
    let listed = command(&["admin", "fault", "list"], &file, "")
        .await
        .unwrap();
    assert!(
        listed.contains("shop") && listed.contains("operator"),
        "{listed}"
    );
    command(&["admin", "fault", "clear", "shop"], &file, "")
        .await
        .unwrap();
    let listed = command(&["admin", "fault", "list"], &file, "")
        .await
        .unwrap();
    assert!(!listed.contains("operator"), "{listed}");
    let unknown = command(&["admin", "fault", "set", "ghost"], &file, "").await;
    assert!(unknown.is_err());
    // covers: REQ-169
    let said = ["--severity", "CRITICAL", "--description", "disk\nfull"];
    let set = ["admin", "fault", "set", "shop"];
    command(&[&set[..], &said[..]].concat(), &file, "")
        .await
        .unwrap();
    let listed = command(&["admin", "fault", "list"], &file, "")
        .await
        .unwrap();
    assert!(listed.contains("CRITICAL\tdisk full"), "{listed}");
    let refused = command(&[&set[..], &["--severity", "bad"]].concat(), &file, "").await;
    assert!(refused.unwrap_err().contains("WARNING, HIGH or CRITICAL"));

    // The changes are in the audit history, without the passwords.
    let store = contract_broker::store::postgres::PgStore::connect(url, pool_settings())
        .await
        .unwrap();
    let events = store.audit_events(None, None, 100).await.unwrap();
    store.close().await;
    for subject in [
        "database",
        "database password (changed)",
        "user ada",
        "team red",
    ] {
        assert!(
            events
                .iter()
                .any(|e| e.subject == subject && e.actor_type == "operator"),
            "{subject}: {events:?}"
        );
    }
    let written = serde_json::to_string(&events).unwrap();
    assert!(!written.contains("a temporary password"), "{written}");
}

/// Sends the addresses to the test instead of opening a browser.
struct Capture(Mutex<mpsc::UnboundedSender<String>>);

impl Opener for Capture {
    fn open(&self, url: &str) -> std::io::Result<()> {
        let _ = self.0.lock().unwrap().send(url.to_owned());
        Err(std::io::Error::other("no browser here"))
    }
}

// covers: REQ-044, REQ-046, REQ-047, REQ-049, REQ-089
#[tokio::test]
async fn without_a_command_the_broker_serves_https_on_loopback_and_opens_the_browser() {
    let folder = TempDir::new("launcher");
    let file = folder.path().join("settings.toml");
    std::fs::write(&file, "[server]\nlisten = \"127.0.0.1:0\"\n").unwrap();
    let mut sources = context(folder.path());
    // A database that cannot be reached does not stop the start.
    sources.env.insert(
        DATABASE_URL_ENV.into(),
        "postgres://u:p@127.0.0.1:1/none".into(),
    );
    let (send, mut opened) = mpsc::unbounded_channel();
    let (stop, stopped) = oneshot::channel::<()>();
    let opener = Capture(Mutex::new(send));
    let (mut input, mut out) = (std::io::empty(), Vec::new());
    let server = app::run_with(
        None,
        sources,
        &opener,
        async {
            let _ = stopped.await;
        },
        &mut input,
        &mut out,
    );
    let tls_folder = folder.path().join("tls");
    let page = folder.path().join("setup-open.html");
    let visit = async {
        let target = tokio::time::timeout(Duration::from_secs(60), opened.recv())
            .await
            .unwrap()
            .unwrap();
        // The opener is given the file only: no argument of it holds the token.
        assert_eq!(target, page.display().to_string());
        assert!(!target.contains("cbl_"), "{target}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&page).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let written = std::fs::read_to_string(&page).unwrap();
        let url = written
            .split_once("url=")
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(url, _)| url.to_owned())
            .unwrap();
        let (address, token) = url
            .strip_prefix("https://")
            .unwrap()
            .split_once("/#setup=")
            .unwrap();
        assert!(token.starts_with("cbl_") && token.len() > 40);
        assert!(address.starts_with("127.0.0.1:"));
        // The broker is this process: no command line and no variable carries the token.
        assert!(!std::env::args().any(|argument| argument.contains(token)));
        assert!(!std::env::vars().any(|(_, value)| value.contains(token)));

        let certificate = tls_folder.join("launcher.crt");
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_file(certificate).unwrap())
            .unwrap();
        let client = |protocol| {
            let config =
                ClientConfig::builder_with_provider(Arc::new(transport::crypto_provider()))
                    .with_protocol_versions(&[protocol])
                    .unwrap()
                    .with_root_certificates(roots.clone())
                    .with_no_client_auth();
            TlsConnector::from(Arc::new(config))
        };
        let name = ServerName::try_from("localhost").unwrap();
        let old = client(&version::TLS12)
            .connect(name.clone(), TcpStream::connect(address).await.unwrap())
            .await;
        assert!(old.is_err());
        for (host, expected) in [(address, "HTTP/1.1 200"), ("evil.example", "HTTP/1.1 403")] {
            let tcp = TcpStream::connect(address).await.unwrap();
            let mut stream = client(&version::TLS13)
                .connect(name.clone(), tcp)
                .await
                .unwrap();
            let request =
                format!("GET /api/v1/status HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut reply = Vec::new();
            let _ = stream.read_to_end(&mut reply).await;
            let reply = String::from_utf8_lossy(&reply);
            assert!(reply.starts_with(expected), "{reply}");
            assert!(!reply.contains("strict-transport-security"), "{reply}");
        }
        stop.send(()).unwrap();
        url
    };
    let (result, url) = tokio::join!(server, visit);
    result.unwrap();
    assert!(!page.exists(), "removed when the broker stops");
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains(&url), "the address is printed: {out}");
}

// covers: REQ-046, REQ-049
#[tokio::test]
async fn the_launcher_refuses_other_addresses_and_serve_still_needs_a_database() {
    let folder = TempDir::new("refuse");
    let file = folder.path().join("settings.toml");
    std::fs::write(&file, "[server]\nlisten = \"0.0.0.0:0\"\n").unwrap();
    let error = command(&[], &file, "").await.unwrap_err();
    assert!(error.contains("loopback"), "{error}");
    let missing = folder.path().join("none.toml");
    let error = command(&["serve"], &missing, "").await.unwrap_err();
    assert!(error.contains("CONTRACTBROKER_DATABASE_URL"), "{error}");
    // `serve` makes no certificate of its own.
    assert!(!folder.path().join("tls").exists());
}

// covers: REQ-097
#[tokio::test]
async fn the_set_up_learns_why_the_saved_database_does_not_connect() {
    let folder = TempDir::new("reason");
    let path = "/api/v1/setup/database/reason";
    for (saved, expected) in [
        (
            "cannot use the database: Connection refused by db.internal",
            json!("host unreachable"),
        ),
        ("no database is configured", Value::Null),
    ] {
        let backend = Backend::disconnected(saved);
        let control = Control::new(
            context(folder.path()),
            backend.clone(),
            pool_settings(),
            Some(LAUNCH),
        );
        let state = AppState {
            control: Some(Arc::new(control)),
            ..AppState::new(backend, DEFAULT_BODY_LIMIT)
        };
        let app = App2(api::router(state, Duration::from_secs(30)));
        let refused = app.send(Method::GET, path, None, "").await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        let answer = app.send(Method::GET, path, Some(LAUNCH), "").await;
        assert_eq!(answer.json(), json!({ "reason": expected }));
        assert!(!answer.text.contains("db.internal"), "{}", answer.text);
    }
}
