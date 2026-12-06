// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The certificate and key of the HTTPS listener: read from their files, replaceable while the
//! listener runs, and watched for expiry.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
};

use chrono::{DateTime, Utc};
use rustls::{
    crypto::ring,
    server::{ClientHello, ResolvesServerCert},
    sign::CertifiedKey,
};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde::Serialize;

use super::{TransportError, check_private, read};

/// A certificate with less time left is reported.
pub const EXPIRY_WARNING_DAYS: i64 = 30;

/// How near its end a certificate is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExpiryState {
    /// More than 30 days are left.
    Valid,
    /// 30 days or less are left.
    Expiring,
    /// The certificate is past its end.
    Expired,
}

/// The end of the certificate in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Expiry {
    /// The end of its validity.
    pub not_after: DateTime<Utc>,
    /// Whole days left, never negative.
    pub days_left: i64,
    /// What that means.
    pub state: ExpiryState,
}

impl Expiry {
    fn at(not_after: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        let left = not_after.signed_duration_since(now);
        let state = if left <= chrono::TimeDelta::zero() {
            ExpiryState::Expired
        } else if left < chrono::TimeDelta::days(EXPIRY_WARNING_DAYS) {
            ExpiryState::Expiring
        } else {
            ExpiryState::Valid
        };
        Self {
            not_after,
            days_left: left.num_days().max(0),
            state,
        }
    }
}

/// Reads the PEM files and checks that they belong together.
fn load_pair(certificate: &Path, key: &Path) -> Result<CertifiedKey, TransportError> {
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
    CertifiedKey::from_der(chain, private, &ring::default_provider()).map_err(|source| {
        TransportError::Mismatch {
            certificate: certificate.to_owned(),
            key: key.to_owned(),
            source,
        }
    })
}

/// The certificate in use and the files it came from.
#[derive(Debug)]
pub struct Certificates {
    certificate: PathBuf,
    key: PathBuf,
    current: RwLock<Arc<CertifiedKey>>,
}

impl Certificates {
    /// Reads the files.
    pub fn load(certificate: &Path, key: &Path) -> Result<Self, TransportError> {
        Ok(Self {
            current: RwLock::new(Arc::new(load_pair(certificate, key)?)),
            certificate: certificate.to_owned(),
            key: key.to_owned(),
        })
    }

    /// Reads the files again. New connections get the new certificate; on any failure the
    /// current one stays.
    pub fn reload(&self) -> Result<(), TransportError> {
        let pair = Arc::new(load_pair(&self.certificate, &self.key)?);
        // The lock is never held across code that can panic.
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = pair;
        self.report_expiry(Utc::now());
        Ok(())
    }

    fn current(&self) -> Arc<CertifiedKey> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// The end of the certificate in use; `None` when it cannot be read from it.
    pub fn expiry(&self, now: DateTime<Utc>) -> Option<Expiry> {
        let current = self.current();
        let (_, parsed) = x509_parser::parse_x509_certificate(current.cert.first()?).ok()?;
        let end = parsed.validity().not_after.timestamp();
        Some(Expiry::at(DateTime::from_timestamp(end, 0)?, now))
    }

    /// Refuses a certificate that has ended, naming the command that makes a new pair; logs one
    /// that ends within 30 days. Used at start-up: no silent downgrade.
    pub fn check_start(&self, now: DateTime<Utc>) -> Result<(), TransportError> {
        match self.expiry(now) {
            Some(expiry) if expiry.state == ExpiryState::Expired => Err(TransportError::Expired {
                file: self.certificate.clone(),
                ended: expiry.not_after.format("%Y-%m-%d").to_string(),
            }),
            _ => {
                self.report_expiry(now);
                Ok(())
            }
        }
    }

    /// Warns when the certificate ends within 30 days and reports an error when it has ended.
    pub fn report_expiry(&self, now: DateTime<Utc>) {
        let file = self.certificate.display();
        match self.expiry(now) {
            Some(expiry) if expiry.state == ExpiryState::Expired => {
                tracing::error!(%file, ended = %expiry.not_after, "the TLS certificate has expired");
            }
            Some(expiry) if expiry.state == ExpiryState::Expiring => {
                tracing::warn!(
                    %file,
                    ends = %expiry.not_after,
                    days_left = expiry.days_left,
                    "the TLS certificate expires soon"
                );
            }
            _ => {}
        }
    }
}

impl ResolvesServerCert for Certificates {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.current())
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use rcgen::{CertificateParams, KeyPair};

    use super::*;

    fn write(folder: &Path, days: i64) -> (PathBuf, PathBuf) {
        let pair = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        params.not_before = time::OffsetDateTime::now_utc() - time::Duration::days(100);
        params.not_after = time::OffsetDateTime::now_utc() + time::Duration::days(days);
        let certificate = folder.join("tls.crt");
        let key = folder.join("tls.key");
        std::fs::write(&certificate, params.self_signed(&pair).unwrap().pem()).unwrap();
        let _ = std::fs::remove_file(&key);
        crate::settings::write_private(&key, pair.serialize_pem().as_bytes()).unwrap();
        (certificate, key)
    }

    // covers: REQ-091, REQ-092, REQ-147
    #[test]
    fn expiry_is_judged_and_a_failed_reload_keeps_the_certificate() {
        let folder = std::env::temp_dir().join(format!("cb-expiry-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let now = Utc::now();
        for (days, state) in [
            (60, ExpiryState::Valid),
            (10, ExpiryState::Expiring),
            (-1, ExpiryState::Expired),
        ] {
            let (certificate, key) = write(&folder, days);
            let loaded = Certificates::load(&certificate, &key).unwrap();
            let expiry = loaded.expiry(now).unwrap();
            assert_eq!(expiry.state, state, "{days}");
            loaded.report_expiry(now);
        }
        // At start-up a certificate past its end is refused, with the command to renew it.
        let (certificate, key) = write(&folder, -1);
        let expired = Certificates::load(&certificate, &key).unwrap();
        let error = expired.check_start(now).unwrap_err();
        assert!(matches!(error, TransportError::Expired { .. }), "{error}");
        let text = error.to_string();
        assert!(
            text.contains("certificate --force") && text.contains("tls.crt"),
            "{text}"
        );
        let (certificate, key) = write(&folder, 10);
        let soon = Certificates::load(&certificate, &key).unwrap();
        soon.check_start(now).unwrap();
        let loaded = Certificates::load(&certificate, &key).unwrap();
        let before = loaded.current();
        std::fs::write(&certificate, "broken").unwrap();
        let reason = loaded.reload().unwrap_err().to_string();
        assert!(reason.contains("tls.crt"), "{reason}");
        assert!(Arc::ptr_eq(&before, &loaded.current()));
        write(&folder, 90);
        loaded.reload().unwrap();
        assert!(loaded.expiry(now).unwrap().not_after > now + TimeDelta::days(80));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
