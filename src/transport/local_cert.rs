// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The one generator of self-signed certificates: the launcher's own certificate (loopback names
//! only, kept on disk) and the authority and the server certificate of the `certificate` command. Nothing here adds a certificate
//! to a trust store.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
};

use rand::TryRng;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, SanType, SerialNumber,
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

/// The optional parts of the subject of a server certificate (REQ-213).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subject {
    /// Organisation (O).
    pub organization: Option<String>,
    /// Organisational unit (OU).
    pub unit: Option<String>,
    /// Country, two letters (C).
    pub country: Option<String>,
    /// State or province (ST).
    pub state: Option<String>,
    /// City (L).
    pub city: Option<String>,
}

/// What a generated certificate says.
#[derive(Debug, Clone)]
pub struct Spec {
    /// The common name of its subject.
    pub common_name: String,
    /// Its subject alternative names.
    pub names: Vec<SanType>,
    /// The start of its validity.
    pub not_before: OffsetDateTime,
    /// The end of its validity.
    pub not_after: OffsetDateTime,
    /// The optional parts of its subject.
    pub subject: Subject,
}

/// Common name of the authority of the `certificate` command.
pub const AUTHORITY_NAME: &str = "contract_broker local CA";

/// A random 16-byte positive serial number, without a leading zero byte. Without random bytes the
/// serial stays rcgen's own random one.
fn serial() -> Option<SerialNumber> {
    let mut serial = [0_u8; 16];
    rand::rngs::SysRng.try_fill_bytes(&mut serial).ok()?;
    serial[0] = (serial[0] & 0x7f) | 0x40;
    Some(SerialNumber::from_slice(&serial))
}

/// The parameters of a certificate that names hosts: not a CA, digital signature, server
/// authentication.
fn server_params(spec: &Spec) -> CertificateParams {
    let mut params = CertificateParams::default();
    params
        .distinguished_name
        .push(DnType::CommonName, spec.common_name.as_str());
    let subject = &spec.subject;
    for (kind, value) in [
        (DnType::OrganizationName, &subject.organization),
        (DnType::OrganizationalUnitName, &subject.unit),
        (DnType::CountryName, &subject.country),
        (DnType::StateOrProvinceName, &subject.state),
        (DnType::LocalityName, &subject.city),
    ] {
        if let Some(value) = value {
            params.distinguished_name.push(kind, value.as_str());
        }
    }
    params.subject_alt_names.clone_from(&spec.names);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.serial_number = serial();
    params.not_before = spec.not_before;
    params.not_after = spec.not_after;
    params
}

/// The parameters of the authority: a CA (basic constraints, critical) that signs certificates
/// and revocation lists, with no names.
fn authority_params(
    name: &str,
    not_before: OffsetDateTime,
    not_after: OffsetDateTime,
) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.serial_number = serial();
    params.not_before = not_before;
    params.not_after = not_after;
    params
}

/// Makes a self-signed certificate that names hosts (not a CA) and its ECDSA P-256 key, both as
/// PEM text (the key as PKCS#8).
pub fn generate(spec: &Spec) -> Result<(String, String), rcgen::Error> {
    let pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let signed = server_params(spec).self_signed(&pair)?;
    Ok((signed.pem(), pair.serialize_pem()))
}

/// Makes the authority and its key, as PEM text (the key as PKCS#8).
pub fn generate_authority(
    not_before: OffsetDateTime,
    not_after: OffsetDateTime,
) -> Result<(String, String), rcgen::Error> {
    let pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let key = pair.serialize_pem();
    let signed = authority_params(AUTHORITY_NAME, not_before, not_after).self_signed(&pair)?;
    Ok((signed.pem(), key))
}

/// Issues the authority again with the same key and name and a new validity (REQ-153).
pub fn reissue_authority(
    name: &str,
    authority_key: &str,
    not_before: OffsetDateTime,
    not_after: OffsetDateTime,
) -> Result<String, rcgen::Error> {
    let pair = KeyPair::from_pem(authority_key)?;
    Ok(authority_params(name, not_before, not_after)
        .self_signed(&pair)?
        .pem())
}

/// Makes a server certificate (not a CA) and its key, signed by the authority of the common name
/// `authority` whose key (PEM) is `authority_key`.
pub fn generate_signed(
    spec: &Spec,
    authority: &str,
    authority_key: &str,
) -> Result<(String, String), rcgen::Error> {
    let ca_key = KeyPair::from_pem(authority_key)?;
    // The issuer is described by what the authority certificate holds: its name and key usages.
    let params = authority_params(authority, spec.not_before, spec.not_after);
    let issuer = Issuer::new(params, ca_key);
    let pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
    let signed = server_params(spec).signed_by(&pair, &issuer)?;
    Ok((signed.pem(), pair.serialize_pem()))
}

/// The files of the certificate and the key in `folder`, made anew unless the ones there are
/// still good for more than 30 days, for the same names, and usable.
pub fn ensure(folder: &Path, now: OffsetDateTime) -> Result<(PathBuf, PathBuf), LocalCertError> {
    let certificate = folder.join("launcher.crt");
    let key = folder.join("launcher.key");
    if usable(&certificate, &key, now) {
        return Ok((certificate, key));
    }
    let spec = Spec {
        common_name: "contract_broker on this machine".to_owned(),
        names: vec![
            SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            SanType::IpAddress(IpAddr::V6(Ipv6Addr::LOCALHOST)),
            SanType::DnsName("localhost".try_into()?),
        ],
        // A day in the past, for a clock that runs a little behind.
        not_before: now - Duration::days(1),
        not_after: now - Duration::days(1) + VALIDITY,
        subject: Subject::default(),
    };
    let (certificate_pem, key_pem) = generate(&spec)?;
    let write = |path: &Path, content: String| {
        write_private(path, content.as_bytes()).map_err(|source| LocalCertError::Write {
            path: path.to_owned(),
            source,
        })
    };
    write(&key, key_pem)?;
    write(&certificate, certificate_pem)?;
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
    loopback_only && super::prepare(Some(certificate), Some(key)).is_ok()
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
