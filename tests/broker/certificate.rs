// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `contract_broker certificate`: the pair it makes and the rules it keeps.

use std::{path::Path, sync::Arc};

use axum::{Router, routing::get};
use clap::Parser;
use contract_broker::{
    app,
    config::Cli,
    transport::{self, Limits},
};
use rustls::{ClientConfig, pki_types::ServerName, version::TLS13};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};
use tokio_rustls::TlsConnector;
use x509_parser::{extensions::GeneralName, pem::parse_x509_pem};

use crate::support::TempDir;

/// Runs `contract_broker certificate` with the settings file in `folder`.
async fn run(folder: &Path, extra: &[&str]) -> Result<String, app::AppError> {
    let settings = folder.join("settings.toml");
    let fixed = [
        "contract_broker",
        "--settings-file",
        settings.to_str().unwrap(),
        "certificate",
    ];
    let cli = Cli::try_parse_from([&fixed[..], extra].concat()).unwrap();
    let mut out = Vec::new();
    app::run(cli, async {}, &mut std::io::empty(), &mut out).await?;
    Ok(String::from_utf8(out).unwrap())
}

fn parsed(path: &Path) -> Vec<u8> {
    let text = std::fs::read(path).unwrap();
    parse_x509_pem(&text).unwrap().1.contents
}

fn read_certificate<T>(
    path: &Path,
    check: impl FnOnce(&x509_parser::certificate::X509Certificate) -> T,
) -> T {
    let der = parsed(path);
    let (_, certificate) = x509_parser::parse_x509_certificate(&der).unwrap();
    check(&certificate)
}

fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Seconds from now to the end of the certificate.
fn left(certificate: &x509_parser::certificate::X509Certificate) -> i64 {
    certificate.validity().not_after.timestamp() - time::OffsetDateTime::now_utc().unix_timestamp()
}

// covers: REQ-146
#[tokio::test]
async fn the_command_makes_an_authority_and_a_server_certificate_signed_by_it() {
    let folder = TempDir::new("cert-default");
    let report = run(folder.path(), &[]).await.unwrap();
    let tls = folder.path().join("tls");
    let (ca, ca_key) = (tls.join("ca.crt"), tls.join("ca.key"));
    let (crt, key) = (tls.join("broker.crt"), tls.join("broker.key"));
    // The report names the four files, the names and both ends, and never a key.
    for needed in [
        "ca.crt",
        "ca.key",
        "broker.crt",
        "broker.key",
        "localhost",
        "127.0.0.1",
        "valid until",
        "authority: new",
    ] {
        assert!(report.contains(needed), "{needed}: {report}");
    }
    assert!(!report.contains("PRIVATE"), "{report}");

    // The authority: a CA that signs certificates, with no names.
    read_certificate(&ca, |authority| {
        assert!(authority.basic_constraints().unwrap().unwrap().value.ca);
        let usage = authority.key_usage().unwrap().unwrap().value;
        assert!(usage.key_cert_sign() && usage.crl_sign());
        assert!(authority.subject_alternative_name().unwrap().is_none());
        let serial = authority.raw_serial();
        assert_eq!(serial.len(), 16, "16-byte serial");
        assert!(serial[0] != 0 && serial[0] < 0x80, "positive: {serial:?}");
        assert!(
            authority
                .subject()
                .to_string()
                .contains("contract_broker local CA")
        );
        assert!((3649 * 86_400..=3650 * 86_400).contains(&left(authority)));
    });
    // The server certificate: not a CA, for the names, 365 days, signed by the authority.
    let authority_der = parsed(&ca);
    let (_, authority) = x509_parser::parse_x509_certificate(&authority_der).unwrap();
    read_certificate(&crt, |server| {
        let constraints = server.basic_constraints().unwrap();
        assert!(constraints.is_none_or(|c| !c.value.ca), "not a CA");
        let usage = server.key_usage().unwrap().unwrap().value;
        assert!(usage.digital_signature() && !usage.key_cert_sign());
        assert!(
            server
                .extended_key_usage()
                .unwrap()
                .unwrap()
                .value
                .server_auth
        );
        let names = &server
            .subject_alternative_name()
            .unwrap()
            .unwrap()
            .value
            .general_names;
        assert_eq!(names.len(), 2);
        assert!(names.contains(&GeneralName::DNSName("localhost")));
        assert!(names.contains(&GeneralName::IPAddress(&[127, 0, 0, 1])));
        assert!(
            (364 * 86_400..=365 * 86_400).contains(&left(server)),
            "365 days"
        );
        let before = time::OffsetDateTime::now_utc().unix_timestamp()
            - server.validity().not_before.timestamp();
        assert!((3_000..=4_200).contains(&before), "an hour back: {before}");
        // The signature itself is checked by the TLS client of the last test.
        assert_eq!(server.issuer(), authority.subject());
    });
    // Both keys are PKCS#8 ECDSA P-256 and private from their creation.
    for path in [&ca_key, &key] {
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.starts_with("-----BEGIN PRIVATE KEY-----"), "PKCS#8");
        let pair = rcgen::KeyPair::from_pem(&text).unwrap();
        assert!(pair.is_compatible(&rcgen::PKCS_ECDSA_P256_SHA256));
        assert_eq!(mode(path), 0o600);
    }
    assert_eq!(mode(&tls), 0o700);
    // The broker loads the server pair as it is, without any setting, and needs no authority.
    transport::prepare(Some(&crt), Some(&key)).unwrap();
}

// covers: REQ-146
#[tokio::test]
async fn names_days_and_paths_follow_the_rules() {
    let folder = TempDir::new("cert-rules");
    let long_label = "a".repeat(64);
    let long_name = format!("{}.example", vec!["a".repeat(60); 5].join("."));
    let many: Vec<String> = (0..21).map(|n| format!("h{n}.example")).collect();
    let many: Vec<&str> = many.iter().flat_map(|name| ["--name", name]).collect();
    for bad in [
        &["--name=-a.example"][..],
        &["--name=a-.example"],
        &["--name", "a..example"],
        &["--name", "a b"],
        &["--name", "exämple.org"],
        &["--name", "*.example"],
        &["--name", "http://host"],
        &["--name", ""],
        &["--name", &long_label],
        &["--name", &long_name],
        &many,
        &["--days", "0"],
        &["--days", "826"],
    ] {
        let error = run(folder.path(), bad).await.unwrap_err();
        assert!(matches!(error, app::AppError::Issue(_)), "{bad:?}: {error}");
        let tls = folder.path().join("tls");
        assert!(
            !tls.join("broker.key").exists() && !tls.join("ca.key").exists(),
            "{bad:?}"
        );
    }
    let [crt, key, ca, ca_key] = [
        "own.crt",
        "sub/own.key",
        "authority.crt",
        "sub/authority.key",
    ]
    .map(|name| folder.path().join(name));
    let arguments = [
        "--name",
        "broker.example.com",
        "--name",
        "10.0.0.5",
        "--name",
        "::1",
        "--days",
        "825",
        "--certificate",
        crt.to_str().unwrap(),
        "--key",
        key.to_str().unwrap(),
        "--ca",
        ca.to_str().unwrap(),
        "--ca-key",
        ca_key.to_str().unwrap(),
    ];
    run(folder.path(), &arguments).await.unwrap();
    read_certificate(&crt, |server| {
        let names = &server
            .subject_alternative_name()
            .unwrap()
            .unwrap()
            .value
            .general_names;
        assert_eq!(names.len(), 3);
        assert!(names.contains(&GeneralName::DNSName("broker.example.com")));
        assert!(names.contains(&GeneralName::IPAddress(&[10, 0, 0, 5])));
        assert!(
            (824 * 86_400..=825 * 86_400).contains(&left(server)),
            "{}",
            left(server)
        );
    });
    assert!(key.is_file() && ca.is_file() && ca_key.is_file());
    assert!(
        !folder.path().join("tls").exists(),
        "nothing at the default place"
    );
    // No settings place and no path: the command cannot choose one.
    let cli = Cli::try_parse_from(["contract_broker", "certificate"]).unwrap();
    let outcome = app::run_with(
        cli.command,
        contract_broker::settings::Context::default(),
        &contract_broker::launcher::SystemOpener,
        async {},
        &mut std::io::empty(),
        &mut Vec::new(),
    )
    .await;
    assert!(outcome.unwrap_err().to_string().contains("--certificate"));
}

// covers: REQ-146
#[tokio::test]
async fn nothing_is_overwritten_without_force_and_force_keeps_a_valid_authority() {
    let folder = TempDir::new("cert-force");
    let tls = folder.path().join("tls");
    run(folder.path(), &[]).await.unwrap();
    let files = ["ca.crt", "ca.key", "broker.crt", "broker.key"].map(|name| tls.join(name));
    let [ca, ca_key, crt, key] = &files;
    let before: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    let error = run(folder.path(), &[]).await.unwrap_err().to_string();
    assert!(
        error.contains("--force") && error.contains("ca.crt"),
        "{error}"
    );
    for (file, content) in files.iter().zip(&before) {
        assert_eq!(&std::fs::read(file).unwrap(), content);
    }
    // One file alone is enough to refuse, and no other is created.
    std::fs::remove_file(crt).unwrap();
    assert!(run(folder.path(), &[]).await.is_err());
    assert!(!crt.exists());
    // --force replaces the server pair and keeps the authority.
    let report = run(folder.path(), &["--force", "--name", "other.example"])
        .await
        .unwrap();
    assert!(report.contains("authority: kept"), "{report}");
    assert_eq!(&std::fs::read(ca).unwrap(), &before[0]);
    assert_eq!(&std::fs::read(ca_key).unwrap(), &before[1]);
    assert_ne!(&std::fs::read(key).unwrap(), &before[3]);
    assert!(crt.exists());
    assert_eq!(mode(key), 0o600);
    // The new server certificate names the old authority as its issuer.
    let authority_der = parsed(ca);
    let (_, authority) = x509_parser::parse_x509_certificate(&authority_der).unwrap();
    read_certificate(crt, |server| {
        // The signature itself is checked by the TLS client of the last test.
        assert_eq!(server.issuer(), authority.subject());
    });
    // A key that is not the one of the authority cannot renew it: a new authority is made.
    let (_, other_key) = authority_ending_in(10);
    std::fs::write(ca_key, &other_key).unwrap();
    let report = run(folder.path(), &["--force"]).await.unwrap();
    assert!(
        report.contains("authority: new") && report.contains("must take"),
        "{report}"
    );

    // A certificate that cannot be written takes the files of the run away with it.
    use std::os::unix::fs::PermissionsExt;
    let closed = folder.path().join("closed");
    std::fs::create_dir(&closed).unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o500)).unwrap();
    let [run_ca_key, run_key] = ["run-ca.key", "run.key"].map(|name| folder.path().join(name));
    let (run_ca, run_crt) = (closed.join("run-ca.crt"), closed.join("run.crt"));
    let outcome = run(
        folder.path(),
        &[
            "--ca",
            run_ca.to_str().unwrap(),
            "--ca-key",
            run_ca_key.to_str().unwrap(),
            "--certificate",
            run_crt.to_str().unwrap(),
            "--key",
            run_key.to_str().unwrap(),
        ],
    )
    .await;
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    // An account that ignores the mode (root) writes every file.
    if outcome.is_err() {
        assert!(!run_ca_key.exists() && !run_key.exists() && !run_ca.exists() && !run_crt.exists());
    }
}

/// An authority and its key that end in `days` days (in the past when negative).
fn authority_ending_in(days: i64) -> (String, String) {
    let end = time::OffsetDateTime::now_utc() + time::Duration::days(days);
    contract_broker::transport::local_cert::generate_authority(end - time::Duration::days(30), end)
        .unwrap()
}

/// Subject and public key of a certificate, and the seconds it has left.
fn identity(path: &Path) -> (String, Vec<u8>, i64) {
    read_certificate(path, |certificate| {
        (
            certificate.subject().to_string(),
            certificate.subject_pki.raw.to_vec(),
            left(certificate),
        )
    })
}

/// A real verifier accepts the server certificate with this authority as the only anchor.
fn chains(server: &Path, ca: &Path) {
    use rustls::client::{WebPkiServerVerifier, danger::ServerCertVerifier};

    let mut roots = rustls::RootCertStore::empty();
    roots.add(parsed(ca).into()).unwrap();
    let provider = Arc::new(transport::crypto_provider());
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
        .build()
        .unwrap()
        .verify_server_cert(
            &parsed(server).into(),
            &[],
            &ServerName::try_from("localhost").unwrap(),
            &[],
            rustls::pki_types::UnixTime::now(),
        )
        .unwrap();
}

// covers: REQ-153
#[tokio::test]
async fn an_expired_or_ending_authority_is_issued_again_with_its_key_and_name() {
    let folder = TempDir::new("cert-renew");
    let tls = folder.path().join("tls");
    run(folder.path(), &[]).await.unwrap();
    let [ca, ca_key, crt, key] =
        ["ca.crt", "ca.key", "broker.crt", "broker.key"].map(|name| tls.join(name));
    for days in [-1, 10] {
        let (old_pem, old_key) = authority_ending_in(days);
        std::fs::write(&ca, &old_pem).unwrap();
        std::fs::write(&ca_key, &old_key).unwrap();
        let (subject, public_key, _) = identity(&ca);
        let report = run(folder.path(), &["--force"]).await.unwrap();
        assert!(
            report.contains("authority: renewed with the same key and name")
                && report.contains("caCertificate")
                && report.contains("must take"),
            "{report}"
        );
        let (new_subject, new_public_key, life) = identity(&ca);
        assert_eq!((new_subject, new_public_key), (subject, public_key));
        assert!((3649 * 86_400..=3650 * 86_400).contains(&life), "{life}");
        assert_eq!(std::fs::read_to_string(&ca_key).unwrap(), old_key);
        // The server pair is new, signed by the authority issued again, and loads.
        let authority_der = parsed(&ca);
        let (_, authority) = x509_parser::parse_x509_certificate(&authority_der).unwrap();
        read_certificate(&crt, |server| {
            assert_eq!(server.issuer(), authority.subject());
        });
        chains(&crt, &ca);
        transport::prepare(Some(&crt), Some(&key)).unwrap();
    }
    // Without the key of the authority the page cannot renew it; the command makes another.
    std::fs::remove_file(&ca_key).unwrap();
    let files = transport::issue::SetFiles::in_folder(&tls);
    let now = time::OffsetDateTime::now_utc();
    let before = std::fs::read(&crt).unwrap();
    let error = transport::issue::renew(&files, &[], 30, now).unwrap_err();
    assert!(error.to_string().contains("ca.key"), "{error}");
    assert_eq!(std::fs::read(&crt).unwrap(), before);
    let report = run(folder.path(), &["--force"]).await.unwrap();
    assert!(report.contains("authority: new"), "{report}");
}

/// A TLS 1.3 client whose only trust anchor is the certificate in `ca`.
fn client_trusting(ca: &Path) -> TlsConnector {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(parsed(ca).into()).unwrap();
    let config = ClientConfig::builder_with_provider(Arc::new(transport::crypto_provider()))
        .with_protocol_versions(&[&TLS13])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
}

// covers: REQ-146
#[tokio::test]
async fn a_client_that_trusts_the_authority_connects_by_the_given_names_only() {
    let folder = TempDir::new("cert-trust");
    run(folder.path(), &[]).await.unwrap();
    let tls = folder.path().join("tls");
    let (ca, crt, key) = (
        tls.join("ca.crt"),
        tls.join("broker.crt"),
        tls.join("broker.key"),
    );
    // The server loads the server pair only: the authority files are not given to it.
    let mode = transport::prepare(Some(&crt), Some(&key)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let router = Router::new().route("/", get(async || "hello"));
    let server = tokio::spawn(transport::serve(
        listener,
        router,
        mode,
        Limits::default(),
        async {
            let _ = stopped.await;
        },
    ));
    let connect = async |trust: &Path, name: &str| {
        let tcp = TcpStream::connect(address).await.unwrap();
        let name = ServerName::try_from(name.to_owned()).unwrap();
        client_trusting(trust).connect(name, tcp).await
    };
    for name in ["localhost", "127.0.0.1"] {
        let mut stream = connect(&ca, name)
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let request = "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply).await;
        assert!(String::from_utf8_lossy(&reply).contains("hello"), "{name}");
    }
    // Another name is refused by the real verifier.
    let refused = connect(&ca, "other.example").await;
    assert!(refused.is_err(), "another name must be refused");
    // Another authority is refused too.
    let other = TempDir::new("cert-other");
    run(other.path(), &[]).await.unwrap();
    let refused = connect(&other.path().join("tls/ca.crt"), "localhost").await;
    assert!(refused.is_err(), "another authority must be refused");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}
