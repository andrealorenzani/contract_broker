// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The one listener of the broker: HTTPS with a certificate and key (TLS 1.3 only), or plain HTTP
//! on a loopback address only. No other combination starts.

use std::{
    future::Future,
    io,
    net::SocketAddr,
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
use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;

use crate::error::ApiError;

pub mod local_cert;

/// Value of `Strict-Transport-Security`, sent in HTTPS mode only.
const HSTS: &str = "max-age=31536000";

/// A transport setting that stops the start-up. Messages name files, never their content.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// Only one of the certificate and the key was given.
    #[error("HTTPS needs both a certificate and a key: set {0} too, or neither")]
    HalfPair(&'static str),
    /// Plain HTTP was asked on an address that other machines may reach.
    #[error(
        "refusing to serve plain HTTP on {0}: without a certificate and key the broker listens on \
         a loopback address only (127.0.0.1 or ::1). Set CONTRACTBROKER_TLS_CERT and \
         CONTRACTBROKER_TLS_KEY to serve HTTPS"
    )]
    PlainNotLoopback(SocketAddr),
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
    /// Plain HTTP, on a loopback address only.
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
/// so an unsafe or broken setting stops the start-up at once.
pub fn prepare(
    address: SocketAddr,
    certificate: Option<&Path>,
    key: Option<&Path>,
) -> Result<Mode, TransportError> {
    match (certificate, key) {
        (Some(certificate), Some(key)) => load(certificate, key).map(Mode::Tls),
        (Some(_), None) => Err(TransportError::HalfPair("CONTRACTBROKER_TLS_KEY")),
        (None, Some(_)) => Err(TransportError::HalfPair("CONTRACTBROKER_TLS_CERT")),
        (None, None) => check_plain(address).map(|()| Mode::Plain),
    }
}

/// Plain HTTP is allowed on `127.0.0.0/8` and `::1` only (not on an IPv4-mapped IPv6 address).
fn check_plain(address: SocketAddr) -> Result<(), TransportError> {
    if address.ip().is_loopback() {
        Ok(())
    } else {
        Err(TransportError::PlainNotLoopback(address))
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

/// Reads the PEM files and builds a TLS 1.3 server configuration.
fn load(certificate: &Path, key: &Path) -> Result<Arc<ServerConfig>, TransportError> {
    // The parse errors are replaced: they can repeat lines of the file.
    let bad_certificate = || TransportError::BadCertificate(certificate.to_owned());
    let chain = CertificateDer::pem_slice_iter(&read(certificate)?)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| bad_certificate())?;
    if chain.is_empty() {
        return Err(bad_certificate());
    }
    check_private(key)?;
    let private = PrivateKeyDer::from_pem_slice(&read(key)?)
        .map_err(|_| TransportError::BadKey(key.to_owned()))?;
    ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_protocol_versions(&[&TLS13])
        .and_then(|builder| {
            builder
                .with_no_client_auth()
                .with_single_cert(chain, private)
        })
        .map(Arc::new)
        .map_err(|source| TransportError::Mismatch {
            certificate: certificate.to_owned(),
            key: key.to_owned(),
            source,
        })
}

async fn add_hsts(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static(HSTS),
    );
    response
}

/// Refuses a `Host` that does not name this loopback listener, so a web page cannot reach it
/// through a name that resolves to loopback (DNS rebinding).
fn check_host(router: Router, address: SocketAddr) -> Router {
    let port = address.port();
    let allowed: Arc<[String]> = Arc::from([
        address.to_string(),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ]);
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let allowed = Arc::clone(&allowed);
        async move {
            let known = request
                .headers()
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                .is_some_and(|host| allowed.iter().any(|name| name.eq_ignore_ascii_case(host)));
            if known {
                next.run(request).await
            } else {
                ApiError::ForbiddenHost.into_response()
            }
        }
    }))
}

/// Serves one HTTP/1 connection until it ends or the listener stops.
async fn http<I>(stream: I, router: Router, header_timeout: Duration, watcher: Watcher)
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
    router: Router,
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
/// A plain listener on an address that is not loopback is refused here too.
pub async fn serve(
    listener: TcpListener,
    router: Router,
    mode: Mode,
    limits: Limits,
    shutdown: impl Future<Output = ()> + Send,
) -> io::Result<()> {
    let address = listener.local_addr()?;
    let (router, acceptor) = match mode {
        Mode::Plain => {
            check_plain(address).map_err(io::Error::other)?;
            tracing::info!("serving plain HTTP on {address}, local use only");
            (check_host(router, address), None)
        }
        Mode::Launcher(config) => {
            check_plain(address).map_err(io::Error::other)?;
            tracing::info!("serving HTTPS on {address}, local use only");
            (check_host(router, address), Some(TlsAcceptor::from(config)))
        }
        Mode::Tls(config) => {
            tracing::info!("serving HTTPS on {address}");
            (
                router.layer(middleware::map_response(add_hsts)),
                Some(TlsAcceptor::from(config)),
            )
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
                Ok((stream, _)) => {
                    let task = connection(
                        stream,
                        acceptor.clone(),
                        router.clone(),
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

    fn address(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    #[test]
    fn plain_http_is_only_for_loopback_addresses() {
        // covers: REQ-044, REQ-045
        for text in [
            "127.0.0.1:8080",
            "127.0.0.2:0",
            "127.255.0.9:1",
            "[::1]:8080",
        ] {
            let mode = prepare(address(text), None, None);
            assert!(matches!(mode, Ok(Mode::Plain)), "{text}");
        }
        for text in [
            "0.0.0.0:8080",
            "[::]:8080",
            "192.168.1.10:8080",
            "10.0.0.1:80",
            "8.8.8.8:80",
            "[::ffff:127.0.0.1]:8080",
            "[fe80::1]:8080",
        ] {
            let error = prepare(address(text), None, None).unwrap_err();
            assert!(
                matches!(error, TransportError::PlainNotLoopback(_)),
                "{text}: {error}"
            );
            assert!(error.to_string().contains("CONTRACTBROKER_TLS_CERT"));
        }
    }

    #[test]
    fn a_certificate_without_its_key_is_refused() {
        // covers: REQ-044
        let file = Some(Path::new("/nowhere"));
        for (certificate, key, missing) in [
            (file, None, "CONTRACTBROKER_TLS_KEY"),
            (None, file, "CONTRACTBROKER_TLS_CERT"),
        ] {
            for text in ["127.0.0.1:8080", "0.0.0.0:8443"] {
                let error = prepare(address(text), certificate, key).unwrap_err();
                assert!(error.to_string().contains(missing), "{error}");
            }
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
        let public = address("0.0.0.0:8443");
        let load = |certificate: &Path, key: &Path| prepare(public, Some(certificate), Some(key));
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

    // covers: REQ-045
    #[tokio::test]
    async fn a_plain_listener_off_loopback_is_refused_when_serving() {
        let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
        let error = serve(
            listener,
            Router::new(),
            Mode::Plain,
            Limits::default(),
            std::future::ready(()),
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("loopback"), "{error}");
    }
}
