// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The limits on sign-in and registration, the audit history, the certificate reload and the
//! accepted host names.

use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use contract_broker::{
    api::{self, AppState},
    config::DEFAULT_BODY_LIMIT,
    control::Control,
    model::Role,
    settings::Context,
    store::{AuditKind, SecurityStore, backend::Backend},
    transport::{self, HostNames, Limits, Mode, Peer},
};
use rustls::{ClientConfig, RootCertStore, crypto::ring, pki_types::ServerName, version::TLS13};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};
use tokio_rustls::TlsConnector;
use tower::ServiceExt;

use crate::support::{App, PASSWORD, TempDir, pool_settings, settings};

// covers: REQ-084
#[tokio::test]
async fn five_failed_sign_ins_lock_the_account_with_the_answer_of_a_wrong_password() {
    let app = App::new().await;
    app.account("ada", Role::Reader).await;
    app.account("bob", Role::Reader).await;
    // A success forgets the failures before it.
    for _ in 0..4 {
        app.sign_in("ada", "wrong password here").await;
    }
    assert_eq!(app.sign_in("ada", PASSWORD).await.status, StatusCode::OK);
    let mut wrong = Vec::new();
    for _ in 0..5 {
        wrong.push(app.sign_in("ada", "wrong password here").await);
    }
    let locked = app.sign_in("ada", PASSWORD).await;
    assert_eq!(locked.status, StatusCode::UNAUTHORIZED);
    assert_eq!(locked.text, wrong[0].text);
    assert_eq!(app.sign_in("bob", PASSWORD).await.status, StatusCode::OK);
}

// covers: REQ-094
#[tokio::test]
async fn one_address_registers_ten_times_per_hour() {
    let app = App::new().await;
    let register = async |name: &str, peer: &str| {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/accounts")
            .header("content-type", "application/json")
            // No header decides the address.
            .header("x-forwarded-for", format!("198.51.100.{}", name.len()))
            .body(Body::from(
                json!({"username": name, "password": PASSWORD}).to_string(),
            ))
            .unwrap();
        let peer: IpAddr = peer.parse().unwrap();
        request.extensions_mut().insert(Peer(peer));
        let response = app.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    };
    assert_eq!(register("first", "192.0.2.1").await.0, StatusCode::CREATED);
    // A taken name is answered as before, and counts.
    assert_eq!(register("first", "192.0.2.1").await.0, StatusCode::CONFLICT);
    for n in 0..8 {
        let status = register(&format!("user{n}"), "192.0.2.1").await.0;
        assert_eq!(status, StatusCode::CREATED, "{n}");
    }
    let (status, text) = register("late", "192.0.2.1").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(text.contains("too many requests"), "{text}");
    assert_eq!(register("late", "192.0.2.2").await.0, StatusCode::CREATED);
}

// covers: REQ-090
#[tokio::test]
async fn configuration_changes_are_in_the_history_without_secrets() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let reader = app.signed_in("looker", Role::Reader).await;
    app.account("target", Role::Untrusted).await;
    app.db.team("old", &["billing"]).await;
    let secret = "a very secret password";
    let issued = {
        let post = async |method: Method, path: &str, body| {
            let path = format!("/api/v1/admin/{path}");
            let reply = app.browse(&admin, method, &path, body).await;
            assert!(reply.status.is_success(), "{path}: {}", reply.text);
            reply
        };
        let role = Some(json!({"role": "writer"}));
        post(Method::PUT, "users/target/role", role).await;
        let password = Some(json!({"password": secret}));
        post(Method::PUT, "users/target/password", password).await;
        let disabled = Some(json!({"disabled": true}));
        post(Method::PUT, "users/target/disabled", disabled).await;
        post(Method::POST, "teams", Some(json!({"name": "new"}))).await;
        let issued = post(Method::POST, "teams/new/token", None).await;
        let team = Some(json!({"team": "new"}));
        post(Method::PUT, "services/billing/team", team).await;
        post(Method::DELETE, "teams/old", None).await;
        issued.json()["token"].as_str().unwrap().to_owned()
    };

    let events = app.db.store.audit_events(None, None, 100).await.unwrap();
    let text = serde_json::to_string(&events).unwrap();
    assert!(!text.contains(secret) && !text.contains(&issued), "{text}");
    let find = |subject: &str| {
        events
            .iter()
            .find(|e| e.subject == subject)
            .unwrap_or_else(|| panic!("{subject}: {text}"))
    };
    let role = find("role of target");
    assert_eq!(
        (
            role.actor.as_str(),
            role.old.as_deref(),
            role.new.as_deref()
        ),
        ("chief", Some("untrusted"), Some("writer"))
    );
    assert_eq!(find("password of target (changed)").new, None);
    assert_eq!(find("billing").kind, AuditKind::ServiceReassigned);
    assert_eq!(find("old").kind, AuditKind::TeamRemoved);

    // Administrators see them on the history page; readers do not.
    let page = app.browse(&admin, Method::GET, "/history", None).await;
    assert!(page.text.contains("role of target"), "{}", page.text);
    let filtered = app
        .browse(&admin, Method::GET, "/history?kind=team_removed", None)
        .await;
    assert!(!filtered.text.contains("role of target"));
    assert!(filtered.text.contains("team removed"));
    let page = app.browse(&reader, Method::GET, "/history", None).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.text.contains("role of target"), "{}", page.text);
}

/// A new self-signed pair in these files, and the client that trusts it only.
fn pair(folder: &Path) -> TlsConnector {
    let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let key = folder.join("tls.key");
    let _ = std::fs::remove_file(&key);
    std::fs::write(folder.join("tls.crt"), pair.cert.pem()).unwrap();
    contract_broker::settings::write_private(&key, pair.signing_key.serialize_pem().as_bytes())
        .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(pair.cert.der().clone()).unwrap();
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_protocol_versions(&[&TLS13])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
}

async fn handshakes(client: &TlsConnector, address: SocketAddr) -> bool {
    let name = ServerName::try_from("localhost").unwrap();
    let tcp = TcpStream::connect(address).await.unwrap();
    client.connect(name, tcp).await.is_ok()
}

// covers: REQ-091, REQ-092
#[tokio::test]
async fn an_administrator_reloads_the_certificate_without_a_restart() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let folder = TempDir::new("reload");
    let first = pair(folder.path());
    let (mode, certificates) = transport::prepare_reloadable(
        Some(&folder.path().join("tls.crt")),
        Some(&folder.path().join("tls.key")),
    )
    .unwrap();
    let backend = Backend::connected(app.db.store.clone());
    let context = Context {
        path: Some(folder.path().join("settings.toml")),
        ..Context::default()
    };
    let control = Control::new(context, backend.clone(), pool_settings(), None)
        .with_certificates(certificates);
    let state = AppState {
        settings: Arc::new(settings()),
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    let router = api::router(state, Duration::from_secs(30));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(transport::serve(
        listener,
        router.clone(),
        mode,
        Limits::default(),
        async {
            let _ = stopped.await;
        },
    ));
    let app = App { router, ..app };
    let reload = async || {
        app.browse(&admin, Method::POST, "/api/v1/admin/tls/reload", None)
            .await
    };
    let shown = app
        .browse(&admin, Method::GET, "/api/v1/admin/settings", None)
        .await
        .json();
    assert_eq!(shown["certificate"]["state"], "valid", "{shown}");

    let second = pair(folder.path());
    assert!(handshakes(&first, address).await);
    assert!(!handshakes(&second, address).await);
    assert_eq!(reload().await.status, StatusCode::NO_CONTENT);
    assert!(handshakes(&second, address).await);
    assert!(!handshakes(&first, address).await);

    std::fs::write(folder.path().join("tls.crt"), "broken").unwrap();
    let failed = reload().await;
    assert_eq!(failed.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(failed.text.contains("tls.crt"), "{}", failed.text);
    assert!(handshakes(&second, address).await);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

// covers: REQ-090, REQ-093
#[tokio::test]
async fn an_accepted_host_name_applies_without_a_restart() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let folder = TempDir::new("hosts");
    let hosts = HostNames::default();
    let backend = Backend::connected(app.db.store.clone());
    let context = Context {
        path: Some(folder.path().join("settings.toml")),
        ..Context::default()
    };
    let control =
        Control::new(context, backend.clone(), pool_settings(), None).with_hosts(hosts.clone());
    let state = AppState {
        settings: Arc::new(settings()),
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    let router = api::router(state, Duration::from_secs(30));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(transport::serve_with(
        listener,
        router.clone(),
        Mode::Plain,
        Limits::default(),
        hosts,
        async {
            let _ = stopped.await;
        },
    ));
    let app = App { router, ..app };
    let status = async |host: &str| {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET /api/v1/status HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply[9..12].to_owned()
    };
    let set = async |value: serde_json::Value| {
        let body = Some(json!({"allowed_hosts": value}));
        app.browse(&admin, Method::PUT, "/api/v1/admin/settings/running", body)
            .await
    };
    assert_eq!(status("proxy.example").await, "403");
    let refused = set(json!("*.example")).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        set(json!("proxy.example")).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(status("proxy.example").await, "200");
    assert_eq!(status("proxy.example:8443").await, "200");
    assert_eq!(status("other.example").await, "403");
    assert_eq!(status(&address.to_string()).await, "200");
    let shown = app
        .browse(&admin, Method::GET, "/api/v1/admin/settings", None)
        .await
        .json();
    assert_eq!(shown["editable"]["allowed_hosts"]["value"], "proxy.example");
    let events = app.db.store.audit_events(None, None, 10).await.unwrap();
    let event = events
        .iter()
        .find(|e| e.subject == "allowed_hosts")
        .unwrap();
    assert_eq!(event.new.as_deref(), Some("proxy.example"));
    assert_eq!(set(json!(null)).await.status, StatusCode::NO_CONTENT);
    assert_eq!(status("proxy.example").await, "403");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}
