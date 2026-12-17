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
    Router,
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
use rustls::{ClientConfig, RootCertStore, pki_types::ServerName, version::TLS13};
use serde_json::{Value, json};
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

/// A sign-in or a registration from `peer`, with the address a proxy would forward.
async fn from_address(
    router: &Router,
    path: &str,
    name: &str,
    password: &str,
    peer: &str,
    forwarded: Option<&str>,
) -> StatusCode {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }
    let body = json!({"username": name, "password": password}).to_string();
    let mut request = request.body(Body::from(body)).unwrap();
    let peer: IpAddr = peer.parse().unwrap();
    request.extensions_mut().insert(Peer(peer));
    router.clone().oneshot(request).await.unwrap().status()
}

// covers: REQ-155
#[tokio::test]
async fn an_administrator_is_never_locked_and_an_address_is_limited_for_everybody() {
    let app = App::new().await;
    app.account("chief", Role::Admin).await;
    app.account("ada", Role::Reader).await;
    // By name only (no address): the administrator is not locked, however many failures.
    for _ in 0..12 {
        app.sign_in("chief", "wrong password here").await;
    }
    assert_eq!(app.sign_in("chief", PASSWORD).await.status, StatusCode::OK);

    let sign_in = async |name: &str, password: &str, peer: &str| {
        from_address(&app.router, "/api/v1/session", name, password, peer, None).await
    };
    // Successful sign-ins never count against an address.
    for _ in 0..7 {
        assert_eq!(sign_in("ada", PASSWORD, "192.0.2.1").await, StatusCode::OK);
    }
    // Five failures from one address, over several names, refuse it for every account...
    for name in ["ada", "chief", "nobody", "chief"] {
        sign_in(name, "wrong password here", "192.0.2.1").await;
    }
    // ...and a success in between does not clear them.
    assert_eq!(sign_in("ada", PASSWORD, "192.0.2.1").await, StatusCode::OK);
    sign_in("chief", "wrong password here", "192.0.2.1").await;
    for name in ["chief", "ada"] {
        let status = sign_in(name, PASSWORD, "192.0.2.1").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
        // Another address is not affected.
        assert_eq!(sign_in(name, PASSWORD, "192.0.2.2").await, StatusCode::OK);
    }
}

// covers: REQ-156
#[tokio::test]
async fn behind_a_trusted_proxy_the_forwarded_address_is_the_client() {
    let app = App::new().await;
    let proxy = "10.0.0.1";
    let state = AppState {
        proxies: Arc::from([proxy.parse::<IpAddr>().unwrap()]),
        ..AppState::new(app.db.store.clone(), DEFAULT_BODY_LIMIT)
    };
    let router = api::router(state, Duration::from_secs(30));
    let register = async |name: &str, peer: &str, forwarded: &str| {
        let path = "/api/v1/accounts";
        from_address(&router, path, name, PASSWORD, peer, Some(forwarded)).await
    };
    // Eleven clients behind the proxy all register.
    for n in 0..11 {
        let status = register(&format!("client{n}"), proxy, &format!("198.51.100.{n}")).await;
        assert_eq!(status, StatusCode::CREATED, "{n}");
    }
    // The header of a sender that is not a proxy is ignored: one address, ten registrations.
    for n in 0..10 {
        let status = register(
            &format!("direct{n}"),
            "192.0.2.9",
            &format!("203.0.113.{n}"),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{n}");
    }
    let status = register("direct10", "192.0.2.9", "203.0.113.200").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    // The sign-in limit follows the same address.
    let sign_in = async |password: &str, forwarded: &str| {
        let path = "/api/v1/session";
        from_address(&router, path, "client0", password, proxy, Some(forwarded)).await
    };
    for _ in 0..5 {
        sign_in("wrong password here", "198.51.100.77").await;
    }
    // (the account itself is locked too now)
    app.account("client-fresh", Role::Reader).await;
    let path = "/api/v1/session";
    let fresh = async |forwarded: &str| {
        let name = "client-fresh";
        from_address(&router, path, name, PASSWORD, proxy, Some(forwarded)).await
    };
    assert_eq!(fresh("198.51.100.77").await, StatusCode::UNAUTHORIZED);
    assert_eq!(fresh("198.51.100.78").await, StatusCode::OK);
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
    let page = app
        .browse(&admin, Method::GET, "/history/changes", None)
        .await;
    assert!(page.text.contains("role of target"), "{}", page.text);
    let filtered = app
        .browse(
            &admin,
            Method::GET,
            "/history/changes?kind=team_removed",
            None,
        )
        .await;
    assert!(!filtered.text.contains("role of target"));
    assert!(filtered.text.contains("team removed"));
    let page = app
        .browse(&reader, Method::GET, "/history/changes", None)
        .await;
    assert_eq!(page.status, StatusCode::FORBIDDEN);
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
    let config = ClientConfig::builder_with_provider(Arc::new(transport::crypto_provider()))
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
        app.browse(
            &admin,
            Method::POST,
            "/api/v1/admin/certificates/reload",
            None,
        )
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

// covers: REQ-090, REQ-152, REQ-153
#[tokio::test]
async fn an_administrator_makes_renews_and_downloads_the_certificates_on_the_page() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let folder = TempDir::new("cert-page");
    let backend = Backend::connected(app.db.store.clone());
    let context = Context {
        path: Some(folder.path().join("settings.toml")),
        ..Context::default()
    };
    let control = Control::new(context, backend.clone(), pool_settings(), None);
    let state = AppState {
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    let app = App {
        router: api::router(state, Duration::from_secs(30)),
        ..app
    };
    let call = async |method: Method, path: &str, body: Option<Value>| {
        let path = format!("/api/v1/admin/certificates{path}");
        app.browse(&admin, method, &path, body).await
    };
    let tls = folder.path().join("tls");

    let none = call(Method::GET, "", None).await.json();
    assert_eq!(none["set"]["authority"], Value::Null, "{none}");
    assert_eq!(none["set"]["authorityFile"], false, "{none}");
    assert_eq!(
        call(Method::GET, "/authority", None).await.status,
        StatusCode::NOT_FOUND
    );
    // Without an authority nothing is renewed; bad names and days make nothing.
    let refused = call(Method::POST, "/renew", Some(json!({}))).await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text);
    for bad in [json!({"names": ["a b"]}), json!({"days": 0})] {
        let reply = call(Method::POST, "", Some(bad)).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(!tls.join("ca.crt").exists());
    }

    let request = json!({"names": ["broker.example", "10.1.2.3"], "days": 100});
    let made = call(Method::POST, "", Some(request)).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.text);
    assert_eq!(made.json()["authority"], "new");
    let read = |name: &str| std::fs::read_to_string(tls.join(name)).unwrap();
    let (authority, server) = (read("ca.crt"), read("broker.crt"));
    let shown = call(Method::GET, "", None).await;
    let set = &shown.json()["set"];
    assert_eq!(set["server"]["daysLeft"], 99, "{set}");
    assert_eq!(set["authority"]["daysLeft"], 3649, "{set}");
    assert_eq!(
        set["server"]["names"],
        json!(["broker.example", "10.1.2.3"])
    );
    assert_eq!(set["authorityKey"], true);
    let download = call(Method::GET, "/authority", None).await;
    assert_eq!(download.status, StatusCode::OK);
    assert!(
        download.headers["content-disposition"]
            .to_str()
            .unwrap()
            .contains("ca.crt")
    );
    assert_eq!(download.text.trim(), authority.trim());
    for reply in [&made, &shown, &download] {
        assert!(!reply.text.contains("PRIVATE"), "{}", reply.text);
    }

    // A second set is refused and changes nothing; a renewal keeps the names and the
    // authority that is still good.
    let again = call(Method::POST, "", Some(json!({"names": ["broker.example"]}))).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.text);
    assert_eq!(
        (read("ca.crt"), read("broker.crt")),
        (authority.clone(), server.clone())
    );
    let renewed = call(Method::POST, "/renew", Some(json!({}))).await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.text);
    assert_eq!(renewed.json()["authority"], "kept");
    assert_eq!(
        renewed.json()["names"],
        json!(["broker.example", "10.1.2.3"])
    );
    assert_eq!(read("ca.crt"), authority);
    assert_ne!(read("broker.crt"), server);
    std::fs::remove_file(tls.join("ca.key")).unwrap();
    let refused = call(Method::POST, "/renew", Some(json!({}))).await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text);
    // This broker has no HTTPS listener to reload.
    let reload = call(Method::POST, "/reload", Some(json!({}))).await;
    assert_eq!(reload.status, StatusCode::CONFLICT, "{}", reload.text);

    let events = app
        .db
        .store
        .audit_events(None, None, 20)
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.subject == "certificate")
        .map(|event| event.new.unwrap_or_default())
        .collect::<Vec<_>>();
    for said in ["creation:", "creation failed", "renewal:", "renewal failed"] {
        assert!(
            events.iter().any(|event| event.starts_with(said)),
            "{said}: {events:?}"
        );
    }
    assert!(!events.concat().contains("PRIVATE"));
}

/// An app whose settings file is in a folder of its own, so that the certificate routes work.
async fn certificate_app(name: &str) -> (App, crate::support::Browser, TempDir) {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let folder = TempDir::new(name);
    let backend = Backend::connected(app.db.store.clone());
    let context = Context {
        path: Some(folder.path().join("settings.toml")),
        ..Context::default()
    };
    let control = Control::new(context, backend.clone(), pool_settings(), None);
    let state = AppState {
        control: Some(Arc::new(control)),
        ..AppState::new(backend, DEFAULT_BODY_LIMIT)
    };
    let app = App {
        router: api::router(state, Duration::from_secs(30)),
        ..app
    };
    (app, admin, folder)
}

/// A self-signed certificate and its key, from `days` ago to `days` ahead.
fn made(days: i64) -> (String, String) {
    let key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new(vec!["upload.example".to_owned()]).unwrap();
    params.not_before = time::OffsetDateTime::now_utc() - time::Duration::days(days.abs() + 1);
    params.not_after = time::OffsetDateTime::now_utc() + time::Duration::days(days);
    (params.self_signed(&key).unwrap().pem(), key.serialize_pem())
}

// covers: REQ-213
#[tokio::test]
async fn the_form_needs_a_host_name_and_the_optional_fields_reach_the_certificate() {
    let (app, admin, folder) = certificate_app("cert-form").await;
    let make = async |body: Value| {
        app.browse(
            &admin,
            Method::POST,
            "/api/v1/admin/certificates",
            Some(body),
        )
        .await
    };
    for empty in [json!({}), json!({"names": []}), json!({"names": [" "]})] {
        let refused = make(empty).await;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.text
        );
        assert!(
            refused.text.contains("at least one host name"),
            "{}",
            refused.text
        );
    }
    assert!(!folder.path().join("tls/ca.crt").exists());
    let bad_country = make(json!({"names": ["a.example"], "country": "Italy"})).await;
    assert_eq!(bad_country.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        bad_country.text.contains("two-letter"),
        "{}",
        bad_country.text
    );
    // Only the host names and the days are mandatory.
    let plain = make(json!({"names": ["only.example"]})).await;
    assert_eq!(plain.status, StatusCode::CREATED, "{}", plain.text);
    std::fs::remove_dir_all(folder.path().join("tls")).unwrap();
    let full = make(json!({
        "names": ["full.example", "10.0.0.7"], "days": 90, "organization": "Example Org",
        "unit": "Platform", "country": "it", "state": "Lazio", "city": "Rome"
    }))
    .await;
    assert_eq!(full.status, StatusCode::CREATED, "{}", full.text);
    let pem = std::fs::read_to_string(folder.path().join("tls/broker.crt")).unwrap();
    let (_, block) = x509_parser::pem::parse_x509_pem(pem.as_bytes()).unwrap();
    let certificate = block.parse_x509().unwrap();
    let subject = certificate.subject().to_string();
    for part in [
        "O=Example Org",
        "OU=Platform",
        "C=IT",
        "ST=Lazio",
        "L=Rome",
        "CN=full.example",
    ] {
        assert!(subject.contains(part), "{part} in {subject}");
    }
    // A renewal keeps the optional fields it is not given again.
    let renewed = app
        .browse(
            &admin,
            Method::POST,
            "/api/v1/admin/certificates/renew",
            Some(json!({})),
        )
        .await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.text);
    let pem = std::fs::read_to_string(folder.path().join("tls/broker.crt")).unwrap();
    let (_, block) = x509_parser::pem::parse_x509_pem(pem.as_bytes()).unwrap();
    assert!(
        block
            .parse_x509()
            .unwrap()
            .subject()
            .to_string()
            .contains("O=Example Org")
    );
}

// covers: REQ-214, REQ-212
#[tokio::test]
async fn an_upload_is_accepted_when_it_matches_and_refused_with_its_reason_otherwise() {
    let (app, admin, folder) = certificate_app("cert-upload").await;
    let upload = async |body: Value| {
        app.browse(
            &admin,
            Method::POST,
            "/api/v1/admin/certificates/upload",
            Some(body),
        )
        .await
    };
    let (certificate, key) = made(60);
    let (other_certificate, other_key) = made(60);
    let tls = folder.path().join("tls");
    let refusals = [
        (
            json!({"certificate": certificate, "key": other_key}),
            "does not belong",
        ),
        (
            json!({"certificate": other_certificate, "key": key}),
            "does not belong",
        ),
        (
            json!({"certificate": certificate, "key": "nothing"}),
            "cannot be read",
        ),
        (json!({"certificate": "nothing", "key": key}), "no readable"),
        (
            json!({"certificate": certificate, "key": key, "chain": "junk"}),
            "chain file",
        ),
    ];
    for (body, reason) in refusals {
        let reply = upload(body).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            reply.text
        );
        assert!(reply.text.contains(reason), "{reason}: {}", reply.text);
        assert!(!reply.text.contains("PRIVATE"), "{}", reply.text);
        assert!(
            !tls.join("broker.crt").exists(),
            "nothing is written when refused"
        );
    }
    let (old_certificate, old_key) = made(-1);
    let expired = upload(json!({"certificate": old_certificate, "key": old_key})).await;
    assert_eq!(expired.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(expired.text.contains("expired on"), "{}", expired.text);
    let accepted = upload(json!({"certificate": certificate, "key": key})).await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text);
    assert!(!accepted.text.contains("PRIVATE"), "{}", accepted.text);
    // A self-signed certificate is its own root: complete. One more block would not be.
    assert_eq!(
        accepted.json()["chain"]["complete"],
        true,
        "{}",
        accepted.text
    );
    let stored = std::fs::read_to_string(tls.join("broker.crt")).unwrap();
    assert_eq!(stored.trim(), certificate.trim());
    assert!(
        std::fs::read_to_string(tls.join("broker.key"))
            .unwrap()
            .contains("PRIVATE")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(tls.join("broker.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let shown = app
        .browse(&admin, Method::GET, "/api/v1/admin/certificates", None)
        .await;
    let set = &shown.json()["set"];
    assert_eq!(set["chain"]["certificates"], 1, "{set}");
    // The authority file is offered only for an authority the broker made.
    assert_eq!(set["authoritySignsServer"], false, "{set}");
    assert_eq!(set["authorityFile"], false, "{set}");
    // The key is never in the audit history.
    let events = app.db.store.audit_events(None, None, 20).await.unwrap();
    let said: Vec<String> = events.into_iter().filter_map(|e| e.new).collect();
    assert!(
        said.iter().any(|text| text.starts_with("upload:")),
        "{said:?}"
    );
    assert!(
        said.iter().any(|text| text.starts_with("upload failed")),
        "{said:?}"
    );
    assert!(!said.concat().contains("PRIVATE"));
}

// covers: REQ-214
#[tokio::test]
async fn the_plain_listener_never_takes_a_key() {
    let hello = Router::new().route(
        "/api/v1/admin/certificates/upload",
        axum::routing::post(async || "stored"),
    );
    let address: SocketAddr = "127.0.0.1:8081".parse().unwrap();
    let router = transport::plain_router(hello, address, HostNames::default());
    let reply = router
        .oneshot(
            Request::post("/api/v1/admin/certificates/upload")
                .header("host", "127.0.0.1:8081")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::FORBIDDEN);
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
