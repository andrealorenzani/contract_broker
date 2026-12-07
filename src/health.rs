// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `GET /health`, and the `health` command that asks it from the broker's own machine, as the
//! container check does. The answer says nothing but whether the store can be read.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use rustls::{
    ClientConfig, DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

use crate::{api::AppState, store::Store};

/// Longest wait for the store: a stuck database must show as unhealthy.
const STORE_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest wait of the probe, longer than the route's own.
const PROBE_TIMEOUT: Duration = Duration::from_secs(8);

/// Why the probe failed.
#[derive(Debug, thiserror::Error)]
pub enum HealthError {
    /// The certificate file cannot be read.
    #[error("cannot read the certificate of the broker")]
    Certificate,
    /// No connection or no answer.
    #[error("the broker does not answer: {0}")]
    Unreachable(#[from] io::Error),
    /// The broker answered something else than 200.
    #[error("the broker is not healthy: {0}")]
    Unhealthy(String),
}

/// 200 `ok` when the store answers, else 503 `unavailable`.
pub(crate) async fn route<S: Store>(State(state): State<AppState<S>>) -> impl IntoResponse {
    let answered = tokio::time::timeout(STORE_TIMEOUT, state.store.ping()).await;
    let (status, body) = if matches!(answered, Ok(Ok(()))) {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    };
    (status, [(header::CACHE_CONTROL, "no-store")], body)
}

/// Where the probe connects for a listener: loopback when it listens on every address.
fn target(listen: SocketAddr) -> SocketAddr {
    let ip = match listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, listen.port())
}

/// Accepts exactly the certificate of the configured file, with a proof that the server holds its
/// key. The names in it are public ones, so they cannot be checked against a loopback address.
#[derive(Debug)]
struct Pinned {
    certificate: CertificateDer<'static>,
    provider: CryptoProvider,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() == self.certificate.as_ref() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(
                "not the configured certificate".into(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn connector(certificate: &Path) -> Result<TlsConnector, HealthError> {
    // The leaf comes first in the file.
    let leaf = CertificateDer::pem_file_iter(certificate)
        .ok()
        .and_then(|mut found| found.next())
        .and_then(Result::ok)
        .ok_or(HealthError::Certificate)?;
    let provider = crate::transport::crypto_provider();
    let verifier = Arc::new(Pinned {
        certificate: leaf,
        provider: provider.clone(),
    });
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|_| HealthError::Certificate)?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

/// Sends the request and reads the status line.
async fn ask(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    host: SocketAddr,
) -> Result<(), HealthError> {
    let request = format!("GET /health HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut reply = Vec::new();
    let read = (&mut stream).take(1024).read_to_end(&mut reply).await;
    let reply = String::from_utf8_lossy(&reply);
    let status = reply.lines().next().unwrap_or_default();
    if status.starts_with("HTTP/1.1 200") {
        return Ok(());
    }
    // A server may close without the TLS goodbye: what was read counts.
    read?;
    Err(HealthError::Unhealthy(status.to_owned()))
}

/// Asks the broker that listens on `listen`, over HTTPS when it has a certificate.
pub async fn probe(listen: SocketAddr, certificate: Option<&Path>) -> Result<(), HealthError> {
    let address = target(listen);
    let connector = certificate.map(connector).transpose()?;
    let asked = async {
        let stream = TcpStream::connect(address).await?;
        match connector {
            Some(connector) => {
                let name = ServerName::from(address.ip());
                ask(connector.connect(name, stream).await?, address).await
            }
            None => ask(stream, address).await,
        }
    };
    tokio::time::timeout(PROBE_TIMEOUT, asked)
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::config::{Cli, Command};

    // covers: REQ-096
    #[test]
    fn the_probe_goes_to_loopback_for_a_listener_on_every_address() {
        let cli = Cli::try_parse_from(["contract_broker", "health"]).unwrap();
        assert!(matches!(cli.command, Some(Command::Health)));
        for (listen, expected) in [
            ("0.0.0.0:8443", "127.0.0.1:8443"),
            ("[::]:8443", "[::1]:8443"),
            ("127.0.0.1:80", "127.0.0.1:80"),
            ("192.0.2.7:80", "192.0.2.7:80"),
        ] {
            assert_eq!(target(listen.parse().unwrap()).to_string(), expected);
        }
        let missing = connector(Path::new("/no/such/file"));
        assert!(matches!(missing, Err(HealthError::Certificate)));
    }
}
