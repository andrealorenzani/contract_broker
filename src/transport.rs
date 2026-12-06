// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The listeners of the broker: HTTPS with a certificate and key (TLS 1.3 only), or plain HTTP.
//! A plain connection is routed by the address of its peer: the broker's own machine gets every
//! route, any other machine only the token calls and the open reads, so that passwords and
//! session cookies never cross a network without encryption.

use std::{
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::{
        conn::auto::Builder,
        graceful::{GracefulShutdown, Watcher},
    },
    service::TowerToHyperService,
};
use rustls::{ServerConfig, crypto::ring, version::TLS13};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;

use crate::error::ApiError;

mod certificate;
mod hosts;
pub mod local_cert;

pub use certificate::{Certificates, EXPIRY_WARNING_DAYS, Expiry, ExpiryState};
pub use hosts::{HostNames, parse_host_names};

/// The address of the connection a request arrived on, as a request extension. No header can
/// set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer(pub IpAddr);

/// Gives every request of a connection its [`Peer`].
#[derive(Clone)]
struct FromPeer {
    router: Router,
    peer: Peer,
}

impl<B> tower::Service<axum::http::Request<B>> for FromPeer
where
    Router: tower::Service<axum::http::Request<B>>,
{
    type Response = <Router as tower::Service<axum::http::Request<B>>>::Response;
    type Error = <Router as tower::Service<axum::http::Request<B>>>::Error;
    type Future = <Router as tower::Service<axum::http::Request<B>>>::Future;

    fn poll_ready(
        &mut self,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        tower::Service::<axum::http::Request<B>>::poll_ready(&mut self.router, context)
    }

    fn call(&mut self, mut request: axum::http::Request<B>) -> Self::Future {
        request.extensions_mut().insert(self.peer);
        tower::Service::call(&mut self.router, request)
    }
}

/// Value of `Strict-Transport-Security`, sent in HTTPS mode only.
const HSTS: &str = "max-age=31536000";

/// A transport setting that stops the start-up. Messages name files, never their content.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// Only one of the certificate and the key was given.
    #[error("HTTPS needs both a certificate and a key: set {0} too, or neither")]
    HalfPair(&'static str),
    /// The launcher was asked to listen where other machines may reach it.
    #[error("refusing to serve the launcher on {0}: it is for a loopback address only")]
    NotLoopback(SocketAddr),
    /// A certificate or key file cannot be read.
    #[error("cannot read the TLS file {path}: {source}")]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The certificate file holds no readable PEM certificate.
    #[error("the TLS certificate file {0} holds no valid PEM certificate")]
    BadCertificate(PathBuf),
    /// The key file holds no readable PEM private key.
    #[error("the TLS key file {0} holds no valid PEM private key (PKCS#8, PKCS#1 or SEC1)")]
    BadKey(PathBuf),
    /// Other accounts can read the private key.
    #[error(
        "the TLS key file {0} is readable by its group or by others: make it private to the \
         broker's user (chmod 0400 {0})"
    )]
    ExposedKey(PathBuf),
    /// The key does not belong to the certificate, or TLS refuses them.
    #[error("the TLS certificate {certificate} and key {key} cannot be used together: {source}")]
    Mismatch {
        /// Certificate file.
        certificate: PathBuf,
        /// Key file.
        key: PathBuf,
        /// Why.
        source: rustls::Error,
    },
}

/// How the listener speaks.
#[derive(Debug, Clone)]
pub enum Mode {
    /// Plain HTTP; what a connection may do depends on its peer.
    Plain,
    /// HTTPS.
    Tls(Arc<ServerConfig>),
    /// HTTPS of the double-click launcher: loopback only, no `Strict-Transport-Security`.
    Launcher(Arc<ServerConfig>),
}

/// Bounds of the listener.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Longest TLS handshake.
    pub handshake_timeout: Duration,
    /// Longest wait for the headers of a request, also on a connection kept open.
    pub header_timeout: Duration,
    /// Most connections open at once; further ones wait.
    pub max_connections: usize,
    /// Longest wait for open requests when stopping.
    pub drain_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(10),
            header_timeout: Duration::from_secs(30),
            max_connections: 1024,
            drain_timeout: Duration::from_secs(10),
        }
    }
}

/// Decides the mode from the settings and loads the certificate. Nothing is bound or contacted,
/// so a broken setting stops the start-up at once.
pub fn prepare(certificate: Option<&Path>, key: Option<&Path>) -> Result<Mode, TransportError> {
    Ok(prepare_reloadable(certificate, key)?.0)
}

/// The same, with the handle that reloads the certificate of an HTTPS mode.
pub fn prepare_reloadable(
    certificate: Option<&Path>,
    key: Option<&Path>,
) -> Result<(Mode, Option<Arc<Certificates>>), TransportError> {
    match (certificate, key) {
        (Some(certificate), Some(key)) => {
            let certificates = Arc::new(Certificates::load(certificate, key)?);
            let config = server_config(Arc::clone(&certificates)).map_err(|source| {
                TransportError::Mismatch {
                    certificate: certificate.to_owned(),
                    key: key.to_owned(),
                    source,
                }
            })?;
            Ok((Mode::Tls(config), Some(certificates)))
        }
        (Some(_), None) => Err(TransportError::HalfPair("CONTRACTBROKER_TLS_KEY")),
        (None, Some(_)) => Err(TransportError::HalfPair("CONTRACTBROKER_TLS_CERT")),
        (None, None) => Ok((Mode::Plain, None)),
    }
}

/// A TLS 1.3 server that asks `certificates` for its certificate at each handshake.
fn server_config(certificates: Arc<Certificates>) -> Result<Arc<ServerConfig>, rustls::Error> {
    Ok(Arc::new(
        ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_protocol_versions(&[&TLS13])?
            .with_no_client_auth()
            .with_cert_resolver(certificates),
    ))
}

/// Whether the address is the broker's own machine (`::ffff:127.0.0.1` included).
fn is_local(address: IpAddr) -> bool {
    address.to_canonical().is_loopback()
}

/// First path segments under `/api/v1` that another machine may call without encryption: they
/// use a team token or no credential. Everything else (sign-in, accounts, administration,
/// set-up and the web pages) is refused.
const REMOTE_API: [&str; 7] = [
    "services",
    "teams",
    "endpoints",
    "map",
    "faults",
    "history",
    "status",
];

fn open_to_other_machines(path: &str) -> bool {
    matches!(path, "/mcp" | "/health")
        || path
            .strip_prefix("/api/v1/")
            .and_then(|rest| rest.split('/').next())
            .is_some_and(|first| REMOTE_API.contains(&first))
}

/// What a plain connection from another machine gets: the token calls and the reads. A cookie it
/// may send is dropped, so no session is ever accepted over this path.
async fn token_calls_only(mut request: Request, next: Next) -> Response {
    if !open_to_other_machines(request.uri().path()) {
        return ApiError::HttpsRequired.into_response();
    }
    request.headers_mut().remove(header::COOKIE);
    next.run(request).await
}

/// The router that a plain listener on `address` gives to a connection from `peer`. The choice is
/// made from the connection only, never from a header.
pub fn plain_router(router: Router, address: SocketAddr, peer: IpAddr) -> Router {
    plain_router_with(router, address, peer, HostNames::default())
}

/// The same, accepting further `Host` names from the broker's own machine, as a reverse proxy
/// that keeps the public name sends.
pub fn plain_router_with(
    router: Router,
    address: SocketAddr,
    peer: IpAddr,
    hosts: HostNames,
) -> Router {
    if is_local(peer) {
        check_host(router, address, hosts)
    } else {
        router.layer(middleware::from_fn(token_calls_only))
    }
}

fn unreadable(path: &Path) -> impl FnOnce(io::Error) -> TransportError {
    |source| TransportError::Unreadable {
        path: path.to_owned(),
        source,
    }
}

fn read(path: &Path) -> Result<Vec<u8>, TransportError> {
    std::fs::read(path).map_err(unreadable(path))
}

#[cfg(unix)]
fn check_private(path: &Path) -> Result<(), TransportError> {
    use std::os::unix::fs::PermissionsExt;

    let metadata = std::fs::metadata(path).map_err(unreadable(path))?;
    if metadata.permissions().mode() & 0o077 == 0 {
        Ok(())
    } else {
        Err(TransportError::ExposedKey(path.to_owned()))
    }
}

#[cfg(not(unix))]
fn check_private(_path: &Path) -> Result<(), TransportError> {
    Ok(())
}

async fn add_hsts(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static(HSTS),
    );
    response
}

/// Refuses a `Host` that does not name this loopback listener or an accepted name, so a web page cannot reach it
/// through a name that resolves to loopback (DNS rebinding).
fn check_host(router: Router, address: SocketAddr, hosts: HostNames) -> Router {
    let port = address.port();
    let allowed: Arc<[String]> = Arc::from([
        address.to_string(),
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ]);
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let allowed = Arc::clone(&allowed);
        let hosts = hosts.clone();
        async move {
            let known = request
                .headers()
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                .is_some_and(|host| {
                    allowed.iter().any(|name| name.eq_ignore_ascii_case(host))
                        || hosts.accepts(host)
                });
            if known {
                next.run(request).await
            } else {
                ApiError::ForbiddenHost.into_response()
            }
        }
    }))
}

/// Serves one HTTP/1 connection until it ends or the listener stops.
async fn http<I>(stream: I, router: FromPeer, header_timeout: Duration, watcher: Watcher)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    // HTTP/1 only: the header timeout then covers a connection from its first byte.
    let mut builder = Builder::new(TokioExecutor::new()).http1_only();
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(header_timeout);
    let connection =
        builder.serve_connection(TokioIo::new(stream), TowerToHyperService::new(router));
    if let Err(error) = watcher.watch(connection.into_owned()).await {
        tracing::debug!(%error, "connection ended with an error");
    }
}

async fn connection(
    stream: TcpStream,
    acceptor: Option<TlsAcceptor>,
    router: FromPeer,
    limits: Limits,
    watcher: Watcher,
) {
    let Some(acceptor) = acceptor else {
        return http(stream, router, limits.header_timeout, watcher).await;
    };
    match tokio::time::timeout(limits.handshake_timeout, acceptor.accept(stream)).await {
        Ok(Ok(stream)) => http(stream, router, limits.header_timeout, watcher).await,
        Ok(Err(error)) => tracing::debug!(%error, "TLS handshake failed"),
        Err(_) => tracing::debug!("TLS handshake timed out"),
    }
}

/// Serves the router on the listener until `shutdown` completes, then lets open requests finish.
/// The launcher is refused on an address that is not loopback.
pub async fn serve(
    listener: TcpListener,
    router: Router,
    mode: Mode,
    limits: Limits,
    shutdown: impl Future<Output = ()> + Send,
) -> io::Result<()> {
    let hosts = HostNames::default();
    serve_with(listener, router, mode, limits, hosts, shutdown).await
}

/// The same, with the further `Host` names that plain HTTP and the launcher accept.
pub async fn serve_with(
    listener: TcpListener,
    router: Router,
    mode: Mode,
    limits: Limits,
    hosts: HostNames,
    shutdown: impl Future<Output = ()> + Send,
) -> io::Result<()> {
    let address = listener.local_addr()?;
    // The first router serves the broker's own machine, the second one every other peer.
    let (local, remote, acceptor) = match mode {
        Mode::Plain => {
            tracing::info!("serving plain HTTP on {address}");
            if !is_local(address.ip()) {
                tracing::warn!("plain HTTP on {address}: team tokens travel without encryption");
            }
            let remote_peer = IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED);
            let local_peer = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
            (
                plain_router_with(router.clone(), address, local_peer, hosts),
                plain_router(router, address, remote_peer),
                None,
            )
        }
        Mode::Launcher(config) => {
            if !is_local(address.ip()) {
                return Err(io::Error::other(TransportError::NotLoopback(address)));
            }
            tracing::info!("serving HTTPS on {address}, local use only");
            let router = check_host(router, address, hosts);
            (router.clone(), router, Some(TlsAcceptor::from(config)))
        }
        Mode::Tls(config) => {
            tracing::info!("serving HTTPS on {address}");
            let router = router.layer(middleware::map_response(add_hsts));
            (router.clone(), router, Some(TlsAcceptor::from(config)))
        }
    };
    let slots = Arc::new(Semaphore::new(limits.max_connections));
    let graceful = GracefulShutdown::new();
    let mut connections = JoinSet::new();
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        // A free slot first, then a connection: further clients wait in the accept queue.
        let accept = async {
            let slot = Arc::clone(&slots).acquire_owned().await;
            (slot, listener.accept().await)
        };
        tokio::select! {
            () = &mut shutdown => break,
            Some(_) = connections.join_next() => {}
            (slot, accepted) = accept => match accepted {
                Ok((stream, peer)) => {
                    let router = if is_local(peer.ip()) { &local } else { &remote };
                    let task = connection(
                        stream,
                        acceptor.clone(),
                        FromPeer {
                            router: router.clone(),
                            peer: Peer(peer.ip().to_canonical()),
                        },
                        limits,
                        graceful.watcher(),
                    );
                    connections.spawn(async move {
                        task.await;
                        drop(slot);
                    });
                }
                Err(error) => {
                    // For example no file descriptor left: wait instead of spinning.
                    tracing::warn!(%error, "cannot accept a connection");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
        }
    }
    drop(listener);
    if tokio::time::timeout(limits.drain_timeout, graceful.shutdown())
        .await
        .is_err()
    {
        tracing::warn!("closing connections that did not finish in time");
    }
    // Dropping the set ends what is left.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_may_listen_anywhere_and_peers_are_told_apart() {
        // covers: REQ-044, REQ-045
        assert!(matches!(prepare(None, None), Ok(Mode::Plain)));
        for text in ["127.0.0.1", "127.0.0.2", "::1", "::ffff:127.0.0.1"] {
            assert!(is_local(text.parse().unwrap()), "{text}");
        }
        for text in ["0.0.0.0", "::", "192.168.1.10", "10.0.0.1", "fe80::1"] {
            assert!(!is_local(text.parse().unwrap()), "{text}");
        }
        for path in [
            "/mcp",
            "/health",
            "/api/v1/services",
            "/api/v1/services/a/registration",
            "/api/v1/teams/red",
            "/api/v1/endpoints",
            "/api/v1/map",
            "/api/v1/faults",
            "/api/v1/history/outages",
            "/api/v1/status",
        ] {
            assert!(open_to_other_machines(path), "{path}");
        }
        for path in [
            "/",
            "/login",
            "/config",
            "/account",
            "/map",
            "/static/app.js",
            "/api/v1/session",
            "/api/v1/session/password",
            "/api/v1/accounts",
            "/api/v1/admin/users",
            "/api/v1/setup/database",
            "/api/v1/%73ession",
            "/api/v1//session",
            "/api/v1",
        ] {
            assert!(!open_to_other_machines(path), "{path}");
        }
    }

    // covers: REQ-044, REQ-045
    #[test]
    fn every_route_of_the_broker_is_classified_for_remote_plain_connections() {
        // Whether another machine may call the route without encryption. A new route fails
        // this test until it is listed here.
        const OPEN: [&str; 21] = [
            "/api/v1/services",
            "/api/v1/services/{service}/versions",
            "/api/v1/services/{service}/versions/{version}/endpoints",
            "/api/v1/services/{service}/versions/{version}/clients",
            "/api/v1/services/{service}/versions/{version}/external/{provider}/swagger",
            "/api/v1/services/{service}/versions/{version}/verifications",
            "/api/v1/services/{service}/environments/{environment}/deployment",
            "/api/v1/services/{service}/deployments",
            "/api/v1/services/{service}/verifications",
            "/api/v1/services/{service}/consumers",
            "/api/v1/services/{service}/endpoints/resolve",
            "/api/v1/services/{service}/registration",
            "/api/v1/services/{service}/alias",
            "/api/v1/services/{service}/outage",
            "/api/v1/services/{service}/fault",
            "/api/v1/teams",
            "/api/v1/teams/{team}",
            "/api/v1/endpoints",
            "/api/v1/map",
            "/api/v1/faults",
            "/api/v1/status",
        ];
        const ALSO_OPEN: [&str; 4] = [
            "/health",
            "/api/v1/history/outages",
            "/api/v1/history/broken-contracts",
            "/mcp",
        ];
        let sources = [
            ("/api/v1", include_str!("api.rs")),
            ("/api/v1", include_str!("api/account.rs")),
            ("/api/v1", include_str!("api/admin.rs")),
            ("/api/v1", include_str!("api/endpoints.rs")),
            ("/api/v1", include_str!("api/history.rs")),
            ("/api/v1", include_str!("api/map.rs")),
            ("/api/v1", include_str!("api/setup.rs")),
            ("/api/v1", include_str!("api/teams.rs")),
            ("", include_str!("web.rs")),
            ("", include_str!("ui.rs")),
        ];
        let mut open = 0;
        for (prefix, source) in sources {
            for part in source.split(".route").skip(1) {
                // `.route(` or `.route_service(`, then the path as the first string.
                if !(part.starts_with('(') || part.starts_with("_service(")) {
                    continue;
                }
                let path = part.split('"').nth(1).unwrap();
                let full = if path == "/mcp" || path == "/health" {
                    path.to_owned()
                } else {
                    format!("{prefix}{path}")
                };
                let listed = OPEN.contains(&full.as_str()) || ALSO_OPEN.contains(&full.as_str());
                assert_eq!(open_to_other_machines(&full), listed, "{full}");
                open += usize::from(listed);
            }
        }
        assert_eq!(open, OPEN.len() + ALSO_OPEN.len());
    }

    #[test]
    fn a_certificate_without_its_key_is_refused() {
        // covers: REQ-044
        let file = Some(Path::new("/nowhere"));
        for (certificate, key, missing) in [
            (file, None, "CONTRACTBROKER_TLS_KEY"),
            (None, file, "CONTRACTBROKER_TLS_CERT"),
        ] {
            let error = prepare(certificate, key).unwrap_err();
            assert!(error.to_string().contains(missing), "{error}");
        }
    }

    /// A directory of certificate files, removed at the end.
    struct Files(PathBuf);

    impl Files {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("cb-tls-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, content: &str, mode: u32) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, content).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            }
            #[cfg(not(unix))]
            let _ = mode;
            path
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn certificate_files_are_checked() {
        // covers: REQ-043, REQ-044
        let files = Files::new("checks");
        let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let other = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let secret = pair.signing_key.serialize_pem();
        let certificate = files.write("tls.crt", &pair.cert.pem(), 0o644);
        let key = files.write("tls.key", &secret, 0o400);
        let load = |certificate: &Path, key: &Path| prepare(Some(certificate), Some(key));
        assert!(matches!(load(&certificate, &key), Ok(Mode::Tls(_))));

        let missing = files.0.join("absent.pem");
        let garbage = files.write("garbage.pem", "not a certificate", 0o600);
        let broken = files.write(
            "broken.pem",
            "-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n",
            0o600,
        );
        let foreign = files.write("other.key", &other.signing_key.serialize_pem(), 0o600);
        for (certificate, key, file) in [
            (&missing, &key, "absent.pem"),
            (&certificate, &missing, "absent.pem"),
            (&garbage, &key, "garbage.pem"),
            (&broken, &key, "broken.pem"),
            (&certificate, &garbage, "garbage.pem"),
            (&certificate, &foreign, "other.key"),
        ] {
            let error = load(certificate, key).unwrap_err().to_string();
            assert!(error.contains(file), "{file}: {error}");
            assert!(!error.contains("PRIVATE KEY-----"), "{error}");
        }
        #[cfg(unix)]
        for mode in [0o640, 0o604, 0o660] {
            let exposed = files.write("exposed.key", &secret, mode);
            let error = load(&certificate, &exposed).unwrap_err();
            assert!(matches!(error, TransportError::ExposedKey(_)), "{error}");
            assert!(error.to_string().contains("chmod 0400"), "{error}");
            std::fs::remove_file(exposed).unwrap();
        }
    }

    // covers: REQ-046
    #[tokio::test]
    async fn the_launcher_is_refused_off_loopback() {
        let pair = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let files = Files::new("launcher");
        let certificate = files.write("tls.crt", &pair.cert.pem(), 0o644);
        let key = files.write("tls.key", &pair.signing_key.serialize_pem(), 0o400);
        let Ok(Mode::Tls(config)) = prepare(Some(&certificate), Some(&key)) else {
            panic!("the pair is valid");
        };
        let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
        let error = serve(
            listener,
            Router::new(),
            Mode::Launcher(config),
            Limits::default(),
            std::future::ready(()),
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("loopback"), "{error}");
    }
}
