// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The listener on real connections: HTTPS, plain loopback HTTP and the bounds.

use std::{net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};

use axum::{Router, routing::get};
use clap::Parser;
use contract_broker::{
    api::AppState,
    app::{self, AppError},
    config::{Cli, DEFAULT_BODY_LIMIT},
    model::Role,
    store::AccountStore,
    transport::{self, HostNames, Limits, Mode},
};
use rustls::{
    ClientConfig, RootCertStore, SupportedProtocolVersion,
    pki_types::ServerName,
    version::{TLS12, TLS13},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::JoinHandle,
};
use tokio_rustls::TlsConnector;

use crate::support::{App, Db, PASSWORD, TempDir, pool_settings};

/// A generated certificate for `localhost`, written to files.
struct Certificate {
    directory: TempDir,
    der: rustls::pki_types::CertificateDer<'static>,
}

impl Certificate {
    fn new(name: &str) -> Self {
        let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        Self::written(name, &pair.cert.pem(), &pair)
    }

    /// A certificate whose validity ended yesterday.
    fn expired(name: &str) -> Self {
        let pair = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        let now = time::OffsetDateTime::now_utc();
        params.not_before = now - time::Duration::days(30);
        params.not_after = now - time::Duration::days(1);
        let cert = params.self_signed(&pair).unwrap();
        let generated = rcgen::CertifiedKey {
            cert,
            signing_key: pair,
        };
        Self::written(name, &generated.cert.pem(), &generated)
    }

    fn written(name: &str, pem: &str, pair: &rcgen::CertifiedKey<rcgen::KeyPair>) -> Self {
        let directory = TempDir::new(name);
        std::fs::write(directory.path().join("tls.crt"), pem).unwrap();
        let key = directory.path().join("tls.key");
        std::fs::write(&key, pair.signing_key.serialize_pem()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o400)).unwrap();
        }
        Self {
            der: pair.cert.der().clone(),
            directory,
        }
    }

    fn files(&self) -> (PathBuf, PathBuf) {
        (
            self.directory.path().join("tls.crt"),
            self.directory.path().join("tls.key"),
        )
    }

    fn mode(&self) -> Mode {
        let (certificate, key) = self.files();
        transport::prepare(Some(&certificate), Some(&key)).unwrap()
    }

    /// A client that trusts only this certificate.
    fn client(&self, version: &'static SupportedProtocolVersion) -> TlsConnector {
        let mut roots = RootCertStore::empty();
        roots.add(self.der.clone()).unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(transport::crypto_provider()))
            .with_protocol_versions(&[version])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        TlsConnector::from(Arc::new(config))
    }
}

/// Sends a raw request and reads until the server closes.
async fn exchange(mut stream: impl AsyncRead + AsyncWrite + Unpin, request: &str) -> String {
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = Vec::new();
    // A server may close without the TLS goodbye: what was read counts.
    let _ = stream.read_to_end(&mut reply).await;
    String::from_utf8_lossy(&reply).into_owned()
}

const LIST: &str = "GET /api/v1/services HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";

/// A request line and headers naming the listener, as the plain mode requires.
fn request_for(path: &str, host: impl std::fmt::Display) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
}

fn sign_in(name: &str, host: impl std::fmt::Display) -> String {
    let body = format!("{{\"username\":\"{name}\",\"password\":\"{PASSWORD}\"}}");
    format!(
        "POST /api/v1/session HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// A running listener.
struct Running {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

impl Running {
    async fn start(router: Router, mode: Mode, limits: Limits) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(transport::serve(listener, router, mode, limits, async {
            let _ = stopped.await;
        }));
        Self {
            address,
            stop,
            task,
        }
    }

    async fn connect(&self) -> TcpStream {
        TcpStream::connect(self.address).await.unwrap()
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.task.await.unwrap().unwrap();
    }
}

async fn soon<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), future)
        .await
        .expect("finished in time")
}

fn hello() -> Router {
    Router::new().route("/", get(async || "hello"))
}

// covers: REQ-043, REQ-045, REQ-111
#[tokio::test]
async fn with_a_certificate_everything_is_https_with_tls_1_3_only() {
    let app = App::new().await;
    app.account("ada", Role::Reader).await;
    let certificate = Certificate::new("https");
    let server = Running::start(app.router.clone(), certificate.mode(), Limits::default()).await;
    let name = ServerName::try_from("localhost").unwrap();
    let secure = async |request: &str| {
        let tcp = server.connect().await;
        let stream = certificate
            .client(&TLS13)
            .connect(name.clone(), tcp)
            .await
            .unwrap();
        soon(exchange(stream, request)).await
    };
    let listed = secure(LIST).await;
    assert!(listed.starts_with("HTTP/1.1 200"), "{listed}");
    assert!(
        listed.contains("strict-transport-security: max-age=31536000"),
        "{listed}"
    );
    let page = secure("GET /login HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await;
    assert!(page.contains("strict-transport-security"), "{page}");
    let signed_in = secure(&sign_in("ada", "localhost")).await;
    assert!(signed_in.starts_with("HTTP/1.1 200"), "{signed_in}");
    assert!(signed_in.contains("; Secure"), "{signed_in}");

    // An older protocol is refused.
    let old = certificate
        .client(&TLS12)
        .connect(name.clone(), server.connect().await)
        .await;
    assert!(old.is_err());
    // Plain HTTP on the same port gets no HTTP answer.
    let plain = soon(exchange(server.connect().await, LIST)).await;
    assert!(!plain.contains("HTTP/1.1"), "{plain:?}");
    server.stop().await;
}

// covers: REQ-123
#[tokio::test]
async fn https_on_loopback_answers_to_localhost_and_the_ip_address_alike() {
    let certificate = Certificate::new("https-names");
    let server = Running::start(hello(), certificate.mode(), Limits::default()).await;
    let port = server.address.port();
    let name = ServerName::try_from("localhost").unwrap();
    // The Host rule of the plain mode does not apply behind TLS: any of the names works, with or
    // without the port, so that only the scheme and the port change between the two modes.
    for host in [
        format!("localhost:{port}"),
        server.address.to_string(),
        "localhost".to_owned(),
    ] {
        let stream = certificate
            .client(&TLS13)
            .connect(name.clone(), server.connect().await)
            .await
            .unwrap();
        let reply = soon(exchange(stream, &request_for("/", &host))).await;
        assert!(reply.contains("hello"), "{host}: {reply}");
    }
    server.stop().await;
}

// covers: REQ-175
#[tokio::test]
async fn the_mcp_endpoint_of_the_https_listener_answers_only_to_accepted_names() {
    let app = App::new().await;
    let certificate = Certificate::new("https-mcp");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(transport::serve_with(
        listener,
        app.router.clone(),
        certificate.mode(),
        Limits::default(),
        HostNames::new(vec!["broker.example".into()]),
        async {
            let _ = stopped.await;
        },
    ));
    let server = Running {
        address,
        stop,
        task,
    };
    let port = address.port();
    let ask = async |host: &str| {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\
             Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
             Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let stream = certificate
            .client(&TLS13)
            .connect(
                ServerName::try_from("localhost").unwrap(),
                server.connect().await,
            )
            .await
            .unwrap();
        soon(exchange(stream, &request)).await
    };
    for host in [
        "broker.example".to_owned(),
        format!("Broker.Example:{port}"),
        address.to_string(),
        format!("localhost:{port}"),
    ] {
        let reply = ask(&host).await;
        assert!(reply.starts_with("HTTP/1.1 200"), "{host}: {reply}");
        assert!(reply.contains("broker_map"), "{host}: {reply}");
    }
    for host in [
        "evil.example".to_owned(),
        format!("evil.example:{port}"),
        "broker.example.evil".into(),
    ] {
        let reply = ask(&host).await;
        // The answer the other listeners give on every route.
        assert!(reply.starts_with("HTTP/1.1 403"), "{host}: {reply}");
        assert!(reply.contains("forbidden_host"), "{host}: {reply}");
        assert!(!reply.contains("broker_map"), "{host}: {reply}");
    }
    server.stop().await;
}

// covers: REQ-044, REQ-045
#[tokio::test]
async fn plain_loopback_http_has_no_hsts_and_still_secures_the_cookie() {
    let app = App::new().await;
    app.account("ada", Role::Reader).await;
    let server = Running::start(app.router.clone(), Mode::Plain, Limits::default()).await;
    let host = server.address;
    let request = request_for("/api/v1/services", host);
    let listed = soon(exchange(server.connect().await, &request)).await;
    assert!(listed.starts_with("HTTP/1.1 200"), "{listed}");
    assert!(!listed.contains("strict-transport-security"), "{listed}");
    let signed_in = soon(exchange(server.connect().await, &sign_in("ada", host))).await;
    assert!(signed_in.contains("; Secure"), "{signed_in}");
    server.stop().await;
}

// covers: REQ-043, REQ-044, REQ-145
#[tokio::test]
async fn plain_http_is_never_served_on_an_address_that_others_reach() {
    for address in ["0.0.0.0:0", "[::]:0", "127.0.0.2:0", "[::1]:0"] {
        let Ok(listener) = TcpListener::bind(address).await else {
            // For example a machine without IPv6.
            continue;
        };
        let error = transport::serve(
            listener,
            hello(),
            Mode::Plain,
            Limits::default(),
            std::future::ready(()),
        )
        .await
        .unwrap_err();
        assert!(
            error.to_string().contains("127.0.0.1"),
            "{address}: {error}"
        );
    }
    // The main listener of the same wildcard address is fine with a pair.
    let certificate = Certificate::new("wildcard");
    let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(transport::serve(
        listener,
        hello(),
        certificate.mode(),
        Limits::default(),
        async {
            let _ = stopped.await;
        },
    ));
    let stream = certificate
        .client(&TLS13)
        .connect(
            ServerName::try_from("localhost").unwrap(),
            TcpStream::connect(("127.0.0.1", port)).await.unwrap(),
        )
        .await
        .unwrap();
    let reply = soon(exchange(stream, &request_for("/", "localhost"))).await;
    assert!(reply.contains("hello"), "{reply}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

// covers: REQ-044, REQ-046
#[tokio::test]
async fn the_plain_listener_answers_only_to_its_own_names() {
    let server = Running::start(hello(), Mode::Plain, Limits::default()).await;
    let port = server.address.port();
    for host in [
        server.address.to_string(),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ] {
        let reply = soon(exchange(server.connect().await, &request_for("/", &host))).await;
        assert!(reply.contains("hello"), "{host}: {reply}");
    }
    for host in [
        "evil.example".to_owned(),
        format!("evil.example:{port}"),
        "localhost".into(),
    ] {
        let reply = soon(exchange(server.connect().await, &request_for("/", &host))).await;
        assert!(reply.starts_with("HTTP/1.1 403"), "{host}: {reply}");
        assert!(reply.contains("forbidden_host"), "{reply}");
    }
    server.stop().await;
}

// covers: REQ-111
#[tokio::test]
async fn silent_connections_are_closed_after_their_time() {
    // The broker's own bound; the connections below use a short one.
    assert_eq!(Limits::default().header_timeout, Duration::from_secs(30));
    let certificate = Certificate::new("silent");
    let limits = Limits {
        handshake_timeout: Duration::from_millis(200),
        header_timeout: Duration::from_millis(200),
        ..Limits::default()
    };
    for (mode, sent) in [
        // No handshake at all.
        (certificate.mode(), ""),
        // No request, then headers that never end.
        (Mode::Plain, ""),
        (Mode::Plain, "GET / HTTP/1.1\r\nHost: x\r\n"),
    ] {
        let server = Running::start(hello(), mode, limits).await;
        let reply = soon(exchange(server.connect().await, sent)).await;
        assert!(!reply.contains("hello"), "{reply}");
        server.stop().await;
    }
}

#[tokio::test]
async fn connections_over_the_limit_wait_for_a_free_place() {
    let limits = Limits {
        max_connections: 1,
        ..Limits::default()
    };
    let server = Running::start(hello(), Mode::Plain, limits).await;
    let host = server.address;
    let mut first = server.connect().await;
    // A complete answer shows that the first connection holds the only place.
    first
        .write_all(format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut start = [0_u8; 12];
    first.read_exact(&mut start).await.unwrap();
    let mut second = server.connect().await;
    second
        .write_all(request_for("/", host).as_bytes())
        .await
        .unwrap();
    let mut byte = [0_u8; 1];
    let waiting = tokio::time::timeout(Duration::from_millis(200), second.read(&mut byte)).await;
    assert!(waiting.is_err(), "the second connection waits");
    drop(first);
    let reply = soon(exchange(second, "")).await;
    assert!(reply.contains("hello"), "{reply}");
    server.stop().await;
}

#[tokio::test]
async fn stopping_finishes_open_requests_but_not_forever() {
    for (delay, drain, answered) in [(200, 10_000, true), (60_000, 100, false)] {
        let (started, mut running) = tokio::sync::mpsc::channel::<()>(1);
        let slow = Router::new().route(
            "/",
            get(move || {
                let started = started.clone();
                async move {
                    started.send(()).await.unwrap();
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    "hello"
                }
            }),
        );
        let limits = Limits {
            drain_timeout: Duration::from_millis(drain),
            ..Limits::default()
        };
        let server = Running::start(slow, Mode::Plain, limits).await;
        let stream = server.connect().await;
        let request = request_for("/", server.address);
        let client = tokio::spawn(async move { exchange(stream, &request).await });
        soon(running.recv()).await.unwrap();
        soon(server.stop()).await;
        let reply = soon(client).await.unwrap();
        assert_eq!(reply.contains("hello"), answered, "{reply:?}");
    }
}

// covers: REQ-043, REQ-044, REQ-051, REQ-145, REQ-147
#[tokio::test]
async fn the_service_starts_only_with_a_safe_listener() {
    // An unsafe or broken setting stops before the database is contacted: there is none here.
    let unreachable = "postgres://user:secret@127.0.0.1:1/none";
    let certificate = Certificate::new("start");
    let (crt, key) = certificate.files();
    let (crt, key) = (crt.to_str().unwrap(), key.to_str().unwrap());
    let folder = TempDir::new("start-settings");
    let file = folder.path().join("settings.toml");
    let settings = file.to_str().unwrap();
    // The settings folder is a new one, so that no pair of the user is found there.
    let run = async |url: &str, extra: &[&str]| {
        let fixed = [
            "contract_broker",
            "serve",
            "--settings-file",
            settings,
            "--database-url",
            url,
        ];
        let cli = Cli::try_parse_from([&fixed[..], extra].concat()).unwrap();
        app::run(cli, async {}, &mut std::io::empty(), &mut Vec::new()).await
    };
    // The broker serves HTTPS only: no pair, half a pair or a plain address that is not
    // 127.0.0.1 stops it before the database is contacted.
    let error = soon(run(unreachable, &[])).await.unwrap_err();
    assert!(matches!(error, AppError::Transport(_)), "{error}");
    let text = error.to_string();
    for needed in ["broker.crt", "broker.key", "contract_broker certificate"] {
        assert!(text.contains(needed), "{needed}: {text}");
    }
    for (extra, expected) in [
        (&["--tls-cert", crt][..], "CONTRACTBROKER_TLS_KEY"),
        (&["--tls-key", key], "CONTRACTBROKER_TLS_CERT"),
        (&["--tls-cert", crt, "--tls-key", crt], "tls.crt"),
        (
            &[
                "--tls-cert",
                crt,
                "--tls-key",
                key,
                "--http-listen",
                "0.0.0.0:8081",
            ],
            "127.0.0.1",
        ),
        (
            &[
                "--tls-cert",
                crt,
                "--tls-key",
                key,
                "--http-listen",
                "[::1]:8081",
            ],
            "127.0.0.1",
        ),
    ] {
        let error = soon(run(unreachable, extra)).await.unwrap_err();
        assert!(matches!(error, AppError::Transport(_)), "{error}");
        assert!(error.to_string().contains(expected), "{error}");
    }
    // A pair that ended stops the start and names the command that renews it.
    let ended = Certificate::expired("ended");
    let (old_crt, old_key) = ended.files();
    let pair = [
        "--tls-cert",
        old_crt.to_str().unwrap(),
        "--tls-key",
        old_key.to_str().unwrap(),
    ];
    let error = soon(run(unreachable, &pair)).await.unwrap_err();
    assert!(matches!(error, AppError::Transport(_)), "{error}");
    assert!(error.to_string().contains("certificate --force"), "{error}");
    // With a pair any address is accepted, and a loopback plain listener can stand next to it.
    let db = Db::new().await;
    let https = ["--listen", "0.0.0.0:0", "--tls-cert", crt, "--tls-key", key];
    soon(run(&db.url, &https)).await.unwrap();
    assert_eq!(db.store.users().await.unwrap().len(), 1);
    let both = [&https[..], &["--http-listen", "127.0.0.1:0"]].concat();
    soon(run(&db.url, &both)).await.unwrap();
    // The memory store is refused as soon as the main listener is open to other machines.
    std::fs::write(&file, "[database]\nengine = \"memory\"\n").unwrap();
    for listen in ["0.0.0.0:0", "127.0.0.1:0"] {
        let extra = ["--listen", listen, "--tls-cert", crt, "--tls-key", key];
        let fixed = ["contract_broker", "serve", "--settings-file", settings];
        let cli = Cli::try_parse_from([&fixed[..], &extra].concat()).unwrap();
        let outcome = soon(app::run(
            cli,
            async {},
            &mut std::io::empty(),
            &mut Vec::new(),
        ))
        .await;
        match outcome {
            Err(AppError::MemoryNotLoopback) => assert_eq!(listen, "0.0.0.0:0"),
            other => {
                assert_eq!(listen, "127.0.0.1:0");
                other.unwrap();
            }
        }
    }
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let busy = taken.local_addr().unwrap().to_string();
    let extra = [
        "--listen",
        "127.0.0.1:0",
        "--tls-cert",
        crt,
        "--tls-key",
        key,
        "--http-listen",
        &busy,
    ];
    let error = soon(run(&db.url, &extra)).await.unwrap_err();
    assert!(matches!(error, AppError::Bind { .. }), "{error}");

    // The whole service over HTTPS, as the executable wires it.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let store = contract_broker::store::postgres::PgStore::connect(&db.url, pool_settings())
        .await
        .unwrap();
    let mode = certificate.mode();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        let state = AppState::new(store, DEFAULT_BODY_LIMIT);
        let timeout = Duration::from_secs(60);
        app::serve(listener, state, timeout, mode, async {
            let _ = stopped.await;
        })
        .await
    });
    let stream = certificate
        .client(&TLS13)
        .connect(
            ServerName::try_from("localhost").unwrap(),
            TcpStream::connect(address).await.unwrap(),
        )
        .await
        .unwrap();
    let reply = soon(exchange(stream, LIST)).await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}
