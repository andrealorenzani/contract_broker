// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The chain of the server certificate file: the certificate of the server first, then the
//! authorities it was issued through, up to a self-issued one. Pure functions over PEM text; the
//! files are written and read elsewhere. Browsers and assistant clients build the path to the
//! root they trust from what the server sends, so the file must hold the whole chain (REQ-212).
//! The same checks serve the upload of a certificate (REQ-214).

use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde::Serialize;
use time::OffsetDateTime;
use x509_parser::{pem::parse_x509_pem, prelude::X509Certificate};

/// Longest text of one uploaded field (certificate, key or chain), in bytes.
pub const MAX_FIELD: usize = 64 * 1024;

const BEGIN: &str = "-----BEGIN ";
const DASHES: &str = "-----";

/// What a certificate file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainStatus {
    /// How many certificates the file holds.
    pub certificates: usize,
    /// Whether the last one is self-issued (a root), so that a client needs nothing else from the
    /// server to reach the authority it trusts.
    pub complete: bool,
    /// The subject of the last certificate, to tell which authority is missing.
    pub last_subject: Option<String>,
}

/// The PEM blocks of one kind (`CERTIFICATE`, or any `... PRIVATE KEY`), as they are written.
fn blocks(text: &str, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(BEGIN) {
        let after = &rest[start + BEGIN.len()..];
        let Some(label_end) = after.find(DASHES) else {
            break;
        };
        let label = &after[..label_end];
        let end_mark = format!("-----END {label}-----");
        let Some(end) = after.find(&end_mark) else {
            break;
        };
        if wanted(label) {
            found.push(format!(
                "{BEGIN}{label}{DASHES}{}{end_mark}\n",
                &after[label_end + DASHES.len()..end]
            ));
        }
        rest = &after[end + end_mark.len()..];
    }
    found
}

/// The certificate blocks of a text, and nothing else (a key in the same file is dropped).
pub fn certificate_blocks(text: &str) -> Vec<String> {
    blocks(text, |label| label == "CERTIFICATE")
}

/// The first private key block of a text.
fn key_block(text: &str) -> Option<String> {
    blocks(text, |label| label.ends_with("PRIVATE KEY"))
        .into_iter()
        .next()
}

fn parse(block: &str) -> Option<Vec<u8>> {
    parse_x509_pem(block.as_bytes())
        .ok()
        .map(|(_, pem)| pem.contents)
        .filter(|der| x509_parser::parse_x509_certificate(der).is_ok())
}

/// What the certificate file holds; `None` when it holds no readable certificate.
pub fn assess(text: &[u8]) -> Option<ChainStatus> {
    let text = std::str::from_utf8(text).ok()?;
    let blocks = certificate_blocks(text);
    let last = parse(blocks.last()?)?;
    let (_, parsed) = x509_parser::parse_x509_certificate(&last).ok()?;
    let readable = blocks.iter().all(|block| parse(block).is_some());
    Some(ChainStatus {
        certificates: blocks.len(),
        complete: readable && parsed.subject().as_raw() == parsed.issuer().as_raw(),
        last_subject: Some(parsed.subject().to_string()),
    })
}

/// Whether `child` names the subject of `parent` as its issuer.
pub fn issued_by(child: &[u8], parent: &[u8]) -> bool {
    match (
        x509_parser::parse_x509_certificate(child),
        x509_parser::parse_x509_certificate(parent),
    ) {
        (Ok((_, child)), Ok((_, parent))) => child.issuer().as_raw() == parent.subject().as_raw(),
        _ => false,
    }
}

/// Why an upload is refused. The messages name the reason and never hold key content.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UploadError {
    /// A field is empty.
    #[error("the {0} is missing")]
    Missing(&'static str),
    /// A field is longer than the limit.
    #[error("the {0} is longer than {MAX_FIELD} bytes")]
    TooLarge(&'static str),
    /// A field holds no certificate, or one that cannot be read.
    #[error("the {0} holds no readable PEM certificate")]
    BadCertificate(&'static str),
    /// The key cannot be read.
    #[error("the private key cannot be read: use an unencrypted PEM key")]
    BadKey,
    /// The key is not the one of the certificate.
    #[error("the private key does not belong to the certificate")]
    Mismatch,
    /// The certificate has ended.
    #[error("the certificate expired on {0}")]
    Expired(String),
}

/// An upload that passed every check, as the files will hold it.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The server certificate followed by the chain, as PEM.
    pub certificate: String,
    /// The private key, as PEM.
    pub key: String,
    /// The end of the server certificate.
    pub ends: OffsetDateTime,
}

fn field(name: &'static str, text: &str) -> Result<(), UploadError> {
    if text.trim().is_empty() {
        Err(UploadError::Missing(name))
    } else if text.len() > MAX_FIELD {
        Err(UploadError::TooLarge(name))
    } else {
        Ok(())
    }
}

fn certificates(name: &'static str, text: &str) -> Result<Vec<(String, Vec<u8>)>, UploadError> {
    let found: Vec<_> = certificate_blocks(text)
        .into_iter()
        .map(|block| parse(&block).map(|der| (block, der)))
        .collect::<Option<_>>()
        .ok_or(UploadError::BadCertificate(name))?;
    if found.is_empty() {
        return Err(UploadError::BadCertificate(name));
    }
    Ok(found)
}

fn ended(certificate: &X509Certificate<'_>) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(certificate.validity().not_after.timestamp())
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Checks an upload in memory: the certificate (it may hold its chain), the key, and the optional
/// chain file. Nothing is written here.
pub fn check_upload(
    certificate: &str,
    key: &str,
    chain: Option<&str>,
    now: OffsetDateTime,
) -> Result<Checked, UploadError> {
    field("certificate", certificate)?;
    field("key", key)?;
    let mut all = certificates("certificate", certificate)?;
    if let Some(chain) = chain.filter(|text| !text.trim().is_empty()) {
        field("chain file", chain)?;
        all.extend(certificates("chain file", chain)?);
    }
    let block = key_block(key).ok_or(UploadError::BadKey)?;
    let private =
        PrivateKeyDer::from_pem_slice(block.as_bytes()).map_err(|_| UploadError::BadKey)?;
    let ders: Vec<CertificateDer<'static>> = all
        .iter()
        .map(|(_, der)| CertificateDer::from(der.clone()))
        .collect();
    let provider = super::crypto_provider();
    // A key that cannot be loaded is unreadable; one that loads but does not fit is a mismatch.
    provider
        .key_provider
        .load_private_key(private.clone_key())
        .map_err(|_| UploadError::BadKey)?;
    rustls::sign::CertifiedKey::from_der(ders, private, &provider)
        .map_err(|_| UploadError::Mismatch)?;
    let (_, leaf) = x509_parser::parse_x509_certificate(&all[0].1)
        .map_err(|_| UploadError::BadCertificate("certificate"))?;
    let ends = ended(&leaf);
    if ends <= now {
        return Err(UploadError::Expired(ends.date().to_string()));
    }
    Ok(Checked {
        certificate: all.iter().map(|(block, _)| block.as_str()).collect(),
        key: block,
        ends,
    })
}

#[cfg(test)]
mod tests {
    use rcgen::{
        BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    };
    use time::Duration;

    use super::*;

    /// A root, an intermediate it signs, and a server certificate the intermediate signs.
    pub(crate) struct Tree {
        pub(crate) root: String,
        pub(crate) intermediate: String,
        pub(crate) leaf: String,
        pub(crate) leaf_key: String,
    }

    pub(crate) fn tree(leaf_days: i64) -> Tree {
        let authority = |name: &str| {
            let mut params = CertificateParams::default();
            params.distinguished_name.push(DnType::CommonName, name);
            params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
            params
        };
        let root_key = KeyPair::generate().unwrap();
        let root_params = authority("test root");
        let root = root_params.clone().self_signed(&root_key).unwrap();
        let root_issuer = Issuer::new(root_params, root_key);
        let middle_key = KeyPair::generate().unwrap();
        let middle_params = authority("test intermediate");
        let middle = middle_params
            .clone()
            .signed_by(&middle_key, &root_issuer)
            .unwrap();
        let middle_issuer = Issuer::new(middle_params, middle_key);
        let leaf_key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        params.not_before = OffsetDateTime::now_utc() - Duration::days(2);
        params.not_after = OffsetDateTime::now_utc() + Duration::days(leaf_days);
        let leaf = params.signed_by(&leaf_key, &middle_issuer).unwrap();
        Tree {
            root: root.pem(),
            intermediate: middle.pem(),
            leaf: leaf.pem(),
            leaf_key: leaf_key.serialize_pem(),
        }
    }

    // covers: REQ-212
    #[test]
    fn a_chain_is_complete_only_when_it_ends_in_a_self_issued_certificate() {
        let tree = tree(30);
        let full = format!("{}{}{}", tree.leaf, tree.intermediate, tree.root);
        let status = assess(full.as_bytes()).unwrap();
        assert_eq!(status.certificates, 3);
        assert!(status.complete);
        assert!(status.last_subject.unwrap().contains("test root"));
        // A server certificate alone, or without the root's own certificate, lacks the authority.
        let alone = assess(tree.leaf.as_bytes()).unwrap();
        assert!(!alone.complete && alone.certificates == 1);
        let partial = format!("{}{}", tree.leaf, tree.intermediate);
        assert!(!assess(partial.as_bytes()).unwrap().complete);
        assert!(assess(b"nothing").is_none());
        assert!(assess(&[0xff, 0xfe]).is_none());
    }

    #[test]
    fn issuers_are_matched_by_name() {
        let tree = tree(30);
        let der = |pem: &str| parse(pem).unwrap();
        assert!(issued_by(&der(&tree.leaf), &der(&tree.intermediate)));
        assert!(!issued_by(&der(&tree.leaf), &der(&tree.root)));
        assert!(!issued_by(b"x", &der(&tree.root)));
    }

    // covers: REQ-152
    #[test]
    fn blocks_are_taken_as_written_and_a_key_in_the_same_text_is_dropped() {
        let tree = tree(30);
        let mixed = format!("{}{}{}", tree.leaf_key, tree.leaf, tree.root);
        assert_eq!(certificate_blocks(&mixed).len(), 2);
        assert!(!certificate_blocks(&mixed).concat().contains("PRIVATE"));
        assert!(key_block(&mixed).unwrap().contains("PRIVATE KEY"));
        assert!(certificate_blocks("-----BEGIN CERTIFICATE-----\nno end").is_empty());
    }

    // covers: REQ-214
    #[test]
    fn a_matching_upload_is_checked_and_each_defect_is_named() {
        let tree = tree(30);
        let now = OffsetDateTime::now_utc();
        let chain = format!("{}{}", tree.intermediate, tree.root);
        let ok = check_upload(&tree.leaf, &tree.leaf_key, Some(&chain), now).unwrap();
        assert_eq!(certificate_blocks(&ok.certificate).len(), 3);
        assert!(ok.ends > now);
        // Only the certificate: accepted, the page shows the chain incomplete.
        assert!(check_upload(&tree.leaf, &tree.leaf_key, None, now).is_ok());
        let other = KeyPair::generate().unwrap().serialize_pem();
        let reason = |result: Result<Checked, UploadError>| result.unwrap_err().to_string();
        assert!(reason(check_upload(&tree.leaf, &other, None, now)).contains("does not belong"));
        assert!(
            reason(check_upload(
                &tree.leaf,
                "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----",
                None,
                now
            ))
            .contains("cannot be read")
        );
        assert!(reason(check_upload(&tree.leaf, "nothing", None, now)).contains("cannot be read"));
        assert!(
            reason(check_upload("", &tree.leaf_key, None, now)).contains("certificate is missing")
        );
        assert!(
            reason(check_upload("not a certificate", &tree.leaf_key, None, now))
                .contains("no readable")
        );
        assert!(
            reason(check_upload(&tree.leaf, &tree.leaf_key, Some("junk"), now))
                .contains("chain file")
        );
        let big = "x".repeat(MAX_FIELD + 1);
        assert!(reason(check_upload(&big, &tree.leaf_key, None, now)).contains("longer than"));
        // An expired certificate names its date.
        let expired = self::tree(-1);
        let message = reason(check_upload(&expired.leaf, &expired.leaf_key, None, now));
        assert!(message.contains("expired on"), "{message}");
        assert!(!message.contains("PRIVATE"));
    }
}
