// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The listeners of the broker: HTTPS with a certificate and key (TLS 1.3 only) on any address,
//! and, when asked, plain HTTP on `127.0.0.1` only. A plain connection from any other address is
//! closed at once, so that passwords, team tokens and session cookies never cross a network
//! without encryption.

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
use rustls::{ServerConfig, crypto::CryptoProvider, version::TLS13};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;

use crate::error::ApiError;

mod certificate;
pub mod chain;
mod hosts;
pub mod issue;
mod key_check;
pub mod local_cert;
mod proxies;
pub(crate) mod windows_acl;

pub use certificate::{Certificates, EXPIRY_WARNING_DAYS, Expiry, ExpiryState};
pub use hosts::{HostNames, parse_host_names};
use key_check::check_private;
pub use proxies::{client_address, parse_proxies};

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
/// File name of the server certificate that `contract_broker certificate` makes, and that `serve`
/// finds in the `tls` folder of the settings when no other pair is set.
pub const DEFAULT_CERTIFICATE: &str = "broker.crt";
/// The key of that certificate.
pub const DEFAULT_KEY: &str = "broker.key";
/// File name of the authority certificate that clients trust (`caCertificate`).
pub const DEFAULT_CA: &str = "ca.crt";
/// File name of the authority key: for the command only, never given to `serve`.
pub const DEFAULT_CA_KEY: &str = "ca.key";

/// A transport setting that stops the start-up. Messages name files, never their content.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// No certificate and key: the broker serves HTTPS only.
    #[error(
        "the broker serves HTTPS only and has no certificate and key: make a pair with \
         `contract_broker certificate` (it writes {DEFAULT_CERTIFICATE} and {DEFAULT_KEY} in the \
         `tls` folder of the settings, where the broker finds them), or set the files with \
         CONTRACTBROKER_TLS_CERT and CONTRACTBROKER_TLS_KEY"
    )]
    NoPair,
    /// Plain HTTP was asked for an address other than 127.0.0.1.
    #[error(
        "refusing plain HTTP on {0}: it is accepted on 127.0.0.1 only (for example \
         127.0.0.1:8080); other machines use HTTPS"
    )]
    PlainAddress(SocketAddr),
    /// The certificate of the pair is past its end.
    #[error(
        "the TLS certificate {file} ended on {ended}: make a new pair with \
         `contract_broker certificate --force`, or replace the files"
    )]
    Expired {
        /// The certificate file.
        file: PathBuf,
        /// When it ended.
        ended: String,
    },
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
         broker's user (chmod 0400 {0}; on Windows, remove the other accounts from its access list)"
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
    /// Plain HTTP on `127.0.0.1` only; connections of other peers are closed.
    Plain,
    /// HTTPS, on any address.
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

/// Plain HTTP is accepted on the address `127.0.0.1` (any port) and nowhere else: not `localhost`,
/// `::1`, another loopback address, a wildcard or a network address.
pub fn check_plain_address(address: SocketAddr) -> Result<(), TransportError> {
    if address.ip() == IpAddr::V4(std::net::Ipv4Addr::LOCALHOST) {
        Ok(())
    } else {
        Err(TransportError::PlainAddress(address))
    }
}

/// Checks the settings of a certificate and a key that may both be unset: only a half pair or a
/// pair that cannot be loaded is refused.
pub fn check_settings(
    certificate: Option<&Path>,
    key: Option<&Path>,
) -> Result<(), TransportError> {
    if certificate.is_none() && key.is_none() {
        return Ok(());
    }
    prepare(certificate, key).map(drop)
}

/// Decides the mode of the main listener from the settings and loads the certificate: HTTPS
/// always, so a missing pair or a half pair stops the start-up. Nothing is bound or contacted.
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
        (None, None) => Err(TransportError::NoPair),
    }
}

/// The cryptography of every TLS connection of the broker: its listeners, the health probe and
/// the database clients. It is *ring*, the provider the broker always used.
///
/// rustls 0.23.48 deprecates this function because *ring* offers no post-quantum key exchange;
/// the replacement (the aws-lc-rs provider) changes the key exchange of every connection and is
/// a decision of its own, so the deprecation is allowed here, in this one place.
#[allow(deprecated)]
pub fn crypto_provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// A TLS 1.3 server that asks `certificates` for its certificate at each handshake.
fn server_config(certificates: Arc<Certificates>) -> Result<Arc<ServerConfig>, rustls::Error> {
    Ok(Arc::new(
        ServerConfig::builder_with_provider(Arc::new(crypto_provider()))
            .with_protocol_versions(&[&TLS13])?
            .with_no_client_auth()
            .with_cert_resolver(certificates),
    ))
}

/// Whether the address is the broker's own machine (`::ffff:127.0.0.1` included).
fn is_local(address: IpAddr) -> bool {
    address.to_canonical().is_loopback()
}

/// The router of the plain listener on `address`: the `Host` must name it, so a web page cannot
/// reach it through a name that resolves to loopback (DNS rebinding).
pub fn plain_router(router: Router, address: SocketAddr, hosts: HostNames) -> Router {
    check_host(router, address, hosts, Checked::Everything).layer(middleware::from_fn(
        |request: Request, next: Next| async move {
            // A private key never crosses plain HTTP, even on loopback (REQ-214).
            if request.uri().path() == UPLOAD_PATH {
                return crate::error::ApiError::Forbidden.into_response();
            }
            next.run(request).await
        },
    ))
}

/// The route that takes a private key: served on the HTTPS listener only.
const UPLOAD_PATH: &str = "/api/v1/admin/certificates/upload";

/// Whether the plain listener serves a connection from `peer`: the broker's own machine only.
fn admits_plain(peer: IpAddr) -> bool {
    is_local(peer)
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

async fn add_hsts(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static(HSTS),
    );
    response
}

/// The routes whose `Host` is checked.
#[derive(Clone, Copy)]
enum Checked {
    Everything,
    /// The MCP endpoint only: it is checked on every listener (REQ-175), while the other routes
    /// of the HTTPS listener answer to any name.
    Mcp,
}

/// Refuses a `Host` that does not name this listener (its address, or loopback on its port) or an
/// accepted name, so a web page cannot reach it through a name that resolves to it (DNS
/// rebinding).
fn check_host(router: Router, address: SocketAddr, hosts: HostNames, checked: Checked) -> Router {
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
            let known = match checked {
                Checked::Mcp if request.uri().path() != crate::mcp::PATH => true,
                _ => request
                    .headers()
                    .get(header::HOST)
                    .and_then(|host| host.to_str().ok())
                    .is_some_and(|host| {
                        allowed.iter().any(|name| name.eq_ignore_ascii_case(host))
                            || hosts.accepts(host)
                    }),
            };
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

/// The same, with the further accepted `Host` names.
pub async fn serve_with(
    listener: TcpListener,
    router: Router,
    mode: Mode,
    limits: Limits,
    hosts: HostNames,
    shutdown: impl Future<Output = ()> + Send,
) -> io::Result<()> {
    let address = listener.local_addr()?;
    let (router, acceptor, plain) = match mode {
        Mode::Plain => {
            check_plain_address(address).map_err(io::Error::other)?;
            tracing::info!("serving plain HTTP on {address}, local use only");
            (plain_router(router, address, hosts), None, true)
        }
        Mode::Launcher(config) => {
            if !is_local(address.ip()) {
                return Err(io::Error::other(TransportError::NotLoopback(address)));
            }
            tracing::info!("serving HTTPS on {address}, local use only");
            let router = check_host(router, address, hosts, Checked::Everything);
            (router, Some(TlsAcceptor::from(config)), false)
        }
        Mode::Tls(config) => {
            tracing::info!("serving HTTPS on {address}");
            let router = check_host(router, address, hosts, Checked::Mcp)
                .layer(middleware::map_response(add_hsts));
            (router, Some(TlsAcceptor::from(config)), false)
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
                    if plain && !admits_plain(peer.ip()) {
                        // Closed before any byte is read.
                        tracing::warn!(%peer, "closed a plain HTTP connection from another machine");
                        continue;
                    }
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

    // covers: REQ-044, REQ-147
    #[test]
    fn plain_http_is_accepted_on_127_0_0_1_only() {
        for text in ["127.0.0.1:8080", "127.0.0.1:0", "127.0.0.1:65535"] {
            assert!(check_plain_address(text.parse().unwrap()).is_ok(), "{text}");
        }
        for text in [
            "127.0.0.2:8080",
            "[::1]:8080",
            "0.0.0.0:8080",
            "[::]:8080",
            "192.168.1.10:8080",
            "10.0.0.1:80",
            "[::ffff:127.0.0.1]:8080",
        ] {
            let error = check_plain_address(text.parse().unwrap()).unwrap_err();
            assert!(matches!(error, TransportError::PlainAddress(_)), "{text}");
            assert!(error.to_string().contains("127.0.0.1"), "{error}");
        }
    }

    // covers: REQ-044, REQ-045
    #[test]
    fn the_plain_listener_serves_the_broker_machine_only() {
        for text in ["127.0.0.1", "127.0.0.2", "::1", "::ffff:127.0.0.1"] {
            assert!(admits_plain(text.parse().unwrap()), "{text}");
        }
        for text in ["0.0.0.0", "::", "192.168.1.10", "10.0.0.1", "fe80::1"] {
            assert!(!admits_plain(text.parse().unwrap()), "{text}");
        }
    }

    // covers: REQ-043, REQ-147
    #[test]
    fn without_a_pair_the_start_is_refused_with_the_command_and_both_files() {
        let error = prepare(None, None).unwrap_err();
        assert!(matches!(error, TransportError::NoPair));
        let text = error.to_string();
        for needed in ["broker.crt", "broker.key", "contract_broker certificate"] {
            assert!(text.contains(needed), "{needed}: {text}");
        }
        assert!(check_settings(None, None).is_ok());
        assert!(check_settings(Some(Path::new("/nowhere")), None).is_err());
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
