// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! TLS to MySQL, Redis and Cassandra servers that accept nothing else, with certificates made
//! for the test. The certificate is verified: the same server is refused without its authority.
//!
//! Redis and Cassandra trust the certificate store of the system, which `SSL_CERT_FILE`
//! replaces: their client runs in a process of its own, so that no test changes the
//! environment of another.

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use contract_broker::{
    model::{DatabaseName, Engine},
    settings::{DatabaseConfig, TlsRule},
    store::{
        DatabaseStatus, Store,
        kv::{CassandraBackend, CassandraOptions, KvBackend},
        postgres::PoolSettings,
        provision,
    },
};
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};

use crate::containers;

const SERVER: &str = "CB_TLS_SERVER";

/// An authority and a certificate of this machine, as PEM texts and the authority as a file.
struct Certificates {
    folder: PathBuf,
    ca: String,
    certificate: String,
    key: String,
}

impl Certificates {
    fn new(name: &str) -> Self {
        let ca_key = KeyPair::generate().unwrap();
        let mut ca = CertificateParams::new(Vec::new()).unwrap();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca_certificate = ca.self_signed(&ca_key).unwrap();
        let issuer = Issuer::new(ca, ca_key);
        let key = KeyPair::generate().unwrap();
        let certificate = CertificateParams::new(vec!["127.0.0.1".into(), "localhost".into()])
            .unwrap()
            .signed_by(&key, &issuer)
            .unwrap();
        let folder = std::env::temp_dir().join(format!("cb-tls-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let made = Self {
            folder,
            ca: ca_certificate.pem(),
            certificate: certificate.pem(),
            key: key.serialize_pem(),
        };
        std::fs::write(made.ca_file(), &made.ca).unwrap();
        made
    }

    fn ca_file(&self) -> PathBuf {
        self.folder.join("ca.pem")
    }
}

impl Drop for Certificates {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Runs one ignored test of this executable that trusts the authority of `ca`.
fn client(test: &str, ca: &Path, server: &str) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--ignored", "--nocapture"])
        .env("SSL_CERT_FILE", ca)
        .env(SERVER, server)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn pool() -> PoolSettings {
    PoolSettings {
        max_connections: 2,
        acquire_timeout: Duration::from_secs(10),
        ..PoolSettings::default()
    }
}

fn url(text: String) -> DatabaseConfig {
    DatabaseConfig::Url(text.parse().unwrap())
}

// covers: REQ-112
#[tokio::test]
async fn mysql_is_reached_over_verified_tls() {
    let certificates = Certificates::new("mysql");
    let server = containers::start_with(
        "mysql",
        "9.7",
        3306,
        &[("MYSQL_ROOT_PASSWORD", "secret-pw")],
        &[
            ("/certs/ca.pem", certificates.ca.as_bytes()),
            ("/certs/server.pem", certificates.certificate.as_bytes()),
            ("/certs/server.key", certificates.key.as_bytes()),
        ],
        &[
            "--ssl-ca=/certs/ca.pem",
            "--ssl-cert=/certs/server.pem",
            "--ssl-key=/certs/server.key",
            "--require-secure-transport=ON",
        ],
    );
    let address = format!(
        "mysql://root:secret-pw@{}:{}/contracts",
        server.host, server.port
    );
    let trusted = url(format!(
        "{address}?ssl-mode=VERIFY_IDENTITY&ssl-ca={}",
        certificates.ca_file().display()
    ));
    let start = Instant::now();
    let store = loop {
        match provision::open(&trusted, pool()).await {
            Ok(store) => break store,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(240), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    store.ping().await.unwrap();
    store.close().await;
    for refused in ["VERIFY_IDENTITY", "DISABLED"] {
        let config = url(format!("{address}?ssl-mode={refused}"));
        assert!(provision::test(&config).await.is_err(), "{refused}");
    }
}

// covers: REQ-112
#[tokio::test]
async fn redis_is_reached_over_verified_tls() {
    let certificates = Certificates::new("redis");
    let server = containers::start_with(
        "redis",
        "8-alpine",
        6380,
        &[],
        &[
            ("/certs/ca.pem", certificates.ca.as_bytes()),
            ("/certs/server.pem", certificates.certificate.as_bytes()),
            ("/certs/server.key", certificates.key.as_bytes()),
        ],
        &[
            "redis-server",
            "--port",
            "0",
            "--tls-port",
            "6380",
            "--tls-cert-file",
            "/certs/server.pem",
            "--tls-key-file",
            "/certs/server.key",
            "--tls-ca-cert-file",
            "/certs/ca.pem",
            "--tls-auth-clients",
            "no",
        ],
    );
    let address = format!("{}:{}", server.host, server.port);
    client("tls::redis_client", &certificates.ca_file(), &address);
    // Without the authority of the test the certificate is not trusted.
    let config = url(format!("rediss://{address}"));
    assert!(provision::test(&config).await.is_err());
}

#[tokio::test]
#[ignore = "the client process of redis_is_reached_over_verified_tls"]
async fn redis_client() {
    let Ok(address) = std::env::var(SERVER) else {
        return;
    };
    let config = url(format!("rediss://{address}"));
    let start = Instant::now();
    let store = loop {
        match provision::open(&config, pool()).await {
            Ok(store) => break store,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(90), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    store.ping().await.unwrap();
    assert!(matches!(
        store.database_status(),
        DatabaseStatus::Connected(info) if info.engine == Engine::Redis
    ));
}

/// Turns on TLS for the clients in the configuration of the image, then starts as usual.
const CASSANDRA: &str = r#"set -e
file=/etc/cassandra/cassandra.yaml
awk '/^client_encryption_options:/{skip=1; next} skip && /^[^ #]/{skip=0} !skip' "$file" > /tmp/new
cat /tmp/new > "$file"
cat >> "$file" <<'YAML'
client_encryption_options:
  ssl_context_factory:
    class_name: org.apache.cassandra.security.PEMBasedSslContextFactory
  enabled: true
  optional: false
  keystore: /certs/keystore.pem
  require_client_auth: false
YAML
exec docker-entrypoint.sh cassandra -f
"#;

fn cassandra(node: &str) -> CassandraOptions {
    CassandraOptions {
        nodes: vec![node.to_owned()],
        login: None,
        tls: TlsRule::Required,
        keyspace: DatabaseName::new("secured").unwrap(),
        replication_factor: 1,
        data_center: None,
    }
}

// covers: REQ-112
#[tokio::test]
async fn cassandra_is_reached_over_verified_tls() {
    let certificates = Certificates::new("cassandra");
    let keystore = format!("{}{}", certificates.key, certificates.certificate);
    let server = containers::start_with(
        "cassandra",
        "5.0",
        9042,
        &[
            ("MAX_HEAP_SIZE", "512M"),
            ("HEAP_NEWSIZE", "128M"),
            ("CASSANDRA_BROADCAST_RPC_ADDRESS", "127.0.0.1"),
        ],
        &[("/certs/keystore.pem", keystore.as_bytes())],
        &["bash", "-c", CASSANDRA],
    );
    let node = format!("{}:{}", server.host, server.port);
    client("tls::cassandra_client", &certificates.ca_file(), &node);
    assert!(CassandraBackend::connect(&cassandra(&node)).await.is_err());
}

#[tokio::test]
#[ignore = "the client process of cassandra_is_reached_over_verified_tls"]
async fn cassandra_client() {
    let Ok(node) = std::env::var(SERVER) else {
        return;
    };
    let start = Instant::now();
    let backend = loop {
        match CassandraBackend::connect(&cassandra(&node)).await {
            Ok(backend) => break backend,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(240), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    backend.put("runs/tls", "one", vec![1]).await.unwrap();
    assert_eq!(backend.list("runs/tls").await.unwrap().len(), 1);
}
