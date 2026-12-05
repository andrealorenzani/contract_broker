// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The launcher's own certificate: self-signed, for the loopback names only, kept on disk and
//! added to no trust store. `serve` never calls this module.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Path, PathBuf},
};

use rcgen::{
    CertificateParams, DnType, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose, SanType,
};
use time::{Duration, OffsetDateTime};
use x509_parser::{extensions::GeneralName, pem::parse_x509_pem};

use crate::settings::write_private;

/// Validity of a new certificate.
const VALIDITY: Duration = Duration::days(365);
/// A certificate with less time left is replaced.
const RENEW_BELOW: Duration = Duration::days(30);

/// A failure to make the certificate.
#[derive(Debug, thiserror::Error)]
pub enum LocalCertError {
    /// It could not be generated.
    #[error("cannot make the local certificate: {0}")]
    Generate(#[from] rcgen::Error),
    /// It could not be stored.
    #[error("cannot write the local certificate file {path}: {source}")]
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
}

/// The files of the certificate and the key in `folder`, made anew unless the ones there are
/// still good for more than 30 days, for the same names, and usable.
pub fn ensure(folder: &Path, now: OffsetDateTime) -> Result<(PathBuf, PathBuf), LocalCertError> {
    let certificate = folder.join("launcher.crt");
    let key = folder.join("launcher.key");
    if usable(&certificate, &key, now) {
        return Ok((certificate, key));
    }
    let pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let mut params = CertificateParams::default();
    params
        .distinguished_name
        .push(DnType::CommonName, "contract_broker on this machine");
    params.subject_alt_names = vec![
        SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        SanType::IpAddress(IpAddr::V6(Ipv6Addr::LOCALHOST)),
        SanType::DnsName("localhost".try_into()?),
    ];
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    // A day in the past, for a clock that runs a little behind.
    params.not_before = now - Duration::days(1);
    params.not_after = now - Duration::days(1) + VALIDITY;
    let signed = params.self_signed(&pair)?;
    let write = |path: &Path, content: String| {
        write_private(path, content.as_bytes()).map_err(|source| LocalCertError::Write {
            path: path.to_owned(),
            source,
        })
    };
    write(&key, pair.serialize_pem())?;
    write(&certificate, signed.pem())?;
    tracing::info!("made a new local certificate: {}", certificate.display());
    Ok((certificate, key))
}

fn usable(certificate: &Path, key: &Path, now: OffsetDateTime) -> bool {
    let Ok(text) = std::fs::read(certificate) else {
        return false;
    };
    let Ok((_, pem)) = parse_x509_pem(&text) else {
        return false;
    };
    let Ok(parsed) = pem.parse_x509() else {
        return false;
    };
    let ends = parsed.validity().not_after.timestamp();
    if ends - now.unix_timestamp() <= RENEW_BELOW.whole_seconds() {
        return false;
    }
    let Ok(Some(names)) = parsed.subject_alternative_name() else {
        return false;
    };
    let v4 = Ipv4Addr::LOCALHOST.octets();
    let v6 = Ipv6Addr::LOCALHOST.octets();
    let loopback_only = names.value.general_names.len() == 3
        && names.value.general_names.iter().all(|name| match name {
            GeneralName::DNSName(name) => *name == "localhost",
            GeneralName::IPAddress(bytes) => *bytes == v4.as_slice() || *bytes == v6.as_slice(),
            _ => false,
        });
    // The pair must also load: a key of another certificate or one that others can read is not.
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    loopback_only && super::prepare(address, Some(certificate), Some(key)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-044, REQ-046
    #[test]
    fn the_certificate_names_loopback_only_and_is_kept_until_it_nears_expiry() {
        let folder = std::env::temp_dir().join(format!("cb-cert-{}", std::process::id()));
        let now = OffsetDateTime::now_utc();
        let (certificate, key) = ensure(&folder, now).unwrap();
        let first = std::fs::read(&certificate).unwrap();
        let (_, pem) = parse_x509_pem(&first).unwrap();
        let parsed = pem.parse_x509().unwrap();
        let names = parsed.subject_alternative_name().unwrap().unwrap();
        assert_eq!(names.value.general_names.len(), 3);
        let validity = parsed.validity();
        let life = validity.not_after.timestamp() - validity.not_before.timestamp();
        assert_eq!(life, VALIDITY.whole_seconds());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&key).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        ensure(&folder, now + Duration::days(300)).unwrap();
        assert_eq!(std::fs::read(&certificate).unwrap(), first, "reused");
        ensure(&folder, now + Duration::days(340)).unwrap();
        let renewed = std::fs::read(&certificate).unwrap();
        assert_ne!(renewed, first, "renewed near expiry");
        // A certificate for other names is replaced.
        let other = rcgen::generate_simple_self_signed(vec!["broker.example".into()]).unwrap();
        std::fs::write(&certificate, other.cert.pem()).unwrap();
        std::fs::write(&key, other.signing_key.serialize_pem()).unwrap();
        ensure(&folder, now).unwrap();
        let replaced = std::fs::read_to_string(&certificate).unwrap();
        assert_ne!(replaced, other.cert.pem());
        // So is one whose key is gone.
        std::fs::remove_file(&key).unwrap();
        ensure(&folder, now).unwrap();
        assert!(key.is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
