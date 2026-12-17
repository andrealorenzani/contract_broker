// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `contract_broker certificate`: makes the certificate and key that `serve` needs. The pair is a
//! a certificate authority (what clients trust) and a server certificate for the given names
//! signed by it; the keys are created new with the mode `0600`, nothing is overwritten without
//! `--force`, and nothing is added to a trust store.

use std::{
    io::Write,
    net::IpAddr,
    path::{Path, PathBuf},
};

use chrono::DateTime;
use rcgen::SanType;
use time::{Duration, OffsetDateTime};

use serde::Serialize;
use x509_parser::extensions::GeneralName;

use super::{
    DEFAULT_CA, DEFAULT_CA_KEY, DEFAULT_CERTIFICATE, DEFAULT_KEY, EXPIRY_WARNING_DAYS,
    chain::{self, ChainStatus, UploadError},
    local_cert::{
        AUTHORITY_NAME, Spec, Subject, generate_authority, generate_signed, reissue_authority,
    },
    windows_acl,
};
use crate::config::CertificateArgs;

/// Names of a certificate made without `--name`.
pub const DEFAULT_NAMES: [&str; 2] = ["localhost", "127.0.0.1"];
/// Most names in one certificate.
pub const MAX_NAMES: usize = 20;
/// Validity when `--days` is not given.
pub const DEFAULT_DAYS: u32 = 365;
/// Longest validity: browsers refuse longer ones for most certificates.
pub const MAX_DAYS: u32 = 825;
/// Validity of the authority (an assumption of the design).
pub const AUTHORITY_DAYS: i64 = 3650;

/// Why no pair was made. Messages never hold key content.
#[derive(Debug, thiserror::Error)]
pub enum IssueError {
    /// A name is neither a host name nor an IP address.
    #[error(
        "'{0}' is not a host name (letters, digits and '-', at most 63 per part) or an IP address"
    )]
    BadName(String),
    /// More names than the limit.
    #[error("at most {MAX_NAMES} names are accepted")]
    TooManyNames,
    /// The validity is out of range.
    #[error("--days must be between 1 and {MAX_DAYS}")]
    BadDays,
    /// A file is already there.
    #[error("{0} exists already: pass --force to replace it")]
    Exists(PathBuf),
    /// The default place needs the settings folder.
    #[error("no place for the settings is known: give --certificate and --key")]
    NoFolder,
    /// The certificate could not be generated.
    #[error("cannot make the certificate: {0}")]
    Generate(#[from] rcgen::Error),
    /// A file or folder could not be written.
    #[error("cannot write {path}: {source}")]
    Write {
        /// The file or folder.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// There is no authority to renew.
    #[error("there is no authority certificate {0}: make the certificates first")]
    NoAuthority(PathBuf),
    /// The authority cannot be renewed without its own key.
    #[error(
        "the authority cannot be renewed: {0} is missing or is not the key of the authority. \
         `contract_broker certificate --force` makes a new authority, which every client must take"
    )]
    NoAuthorityKey(PathBuf),
    /// A field of the subject is not acceptable.
    #[error("{0}")]
    BadField(String),
    /// An uploaded certificate or key is refused.
    #[error("{0}")]
    Upload(#[from] UploadError),
    /// The new files could not be loaded, so the old ones were put back.
    #[error("the uploaded files cannot be loaded ({0}); the previous certificate is back in place")]
    Reload(String),
    /// The report could not be written.
    #[error("cannot write the report: {0}")]
    Report(#[from] std::io::Error),
}

/// A DNS name or an IP address as a certificate name.
fn san(name: &str) -> Result<SanType, IssueError> {
    if let Ok(address) = name.parse::<IpAddr>() {
        return Ok(SanType::IpAddress(address));
    }
    let label = |part: &str| {
        (1..=63).contains(&part.len())
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if name.len() > 253 || !name.split('.').all(label) {
        return Err(IssueError::BadName(name.to_owned()));
    }
    let dns = name
        .to_owned()
        .try_into()
        .map_err(|_| IssueError::BadName(name.to_owned()))?;
    Ok(SanType::DnsName(dns))
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> IssueError {
    |source| IssueError::Write {
        path: path.to_owned(),
        source,
    }
}

/// Creates the folder of a file, private to the owner where it is new.
fn make_folder(path: &Path) -> Result<(), IssueError> {
    let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) else {
        return Ok(());
    };
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder).map_err(io_error(folder))
}

/// Writes a new file; the key is private to the owner from its first byte.
fn create(path: &Path, content: &str, secret: bool) -> Result<(), IssueError> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if secret { 0o600 } else { 0o644 });
    }
    let mut file = options.open(path).map_err(io_error(path))?;
    if secret {
        // Before any key byte is written.
        windows_acl::restrict(path).map_err(io_error(path))?;
    }
    file.write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(io_error(path))
}

/// The four files of a certificate set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFiles {
    /// Certificate of the authority, which clients trust.
    pub ca: PathBuf,
    /// Key of the authority.
    pub ca_key: PathBuf,
    /// Server certificate.
    pub certificate: PathBuf,
    /// Key of the server certificate.
    pub key: PathBuf,
}

impl SetFiles {
    /// The default files in the `tls` folder next to the settings file.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            ca: folder.join(DEFAULT_CA),
            ca_key: folder.join(DEFAULT_CA_KEY),
            certificate: folder.join(DEFAULT_CERTIFICATE),
            key: folder.join(DEFAULT_KEY),
        }
    }
}

/// What a run did with the authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Authority {
    /// A new authority: clients must take the new file.
    New,
    /// The same key and name with a new validity: clients must take the new file.
    Renewed,
    /// Unchanged: clients need no change.
    Kept,
}

impl Authority {
    /// What the run says about the clients.
    pub fn advice(self) -> &'static str {
        match self {
            Self::Kept => "kept, clients need no change",
            Self::New => "new, clients must take the new ca certificate",
            Self::Renewed => {
                "renewed with the same key and name; every client that holds ca.crt (the \
                 plugin's caCertificate, browsers, tools) must take the new ca certificate"
            }
        }
    }
}

/// What a run wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The names of the server certificate.
    pub names: Vec<String>,
    /// The end of the server certificate.
    pub ends: OffsetDateTime,
    /// What happened to the authority.
    pub authority: Authority,
    /// The end of a new or renewed authority.
    pub authority_ends: Option<OffsetDateTime>,
}

/// An authority that can sign: its key loads, the certificate is a CA made for that key.
struct Signer {
    name: String,
    key: String,
    /// The certificate blocks of the authority file.
    pem: String,
    ends: i64,
}

fn signer(certificate: &Path, key: &Path) -> Option<Signer> {
    let text = std::fs::read(certificate).ok()?;
    let key = std::fs::read_to_string(key).ok()?;
    let pair = rcgen::KeyPair::from_pem(&key).ok()?;
    let (_, pem) = x509_parser::pem::parse_x509_pem(&text).ok()?;
    let parsed = pem.parse_x509().ok()?;
    let is_ca = parsed
        .basic_constraints()
        .ok()
        .flatten()
        .is_some_and(|constraints| constraints.value.ca);
    if !is_ca || parsed.subject_pki.subject_public_key.data.as_ref() != pair.public_key_raw() {
        return None;
    }
    let name = parsed
        .subject()
        .iter_common_name()
        .next()
        .and_then(|name| name.as_str().ok())
        .unwrap_or(AUTHORITY_NAME)
        .to_owned();
    let ends = parsed.validity().not_after.timestamp();
    let pem = chain::certificate_blocks(std::str::from_utf8(&text).ok()?).concat();
    Some(Signer {
        name,
        key,
        pem,
        ends,
    })
}

/// What is said of one certificate file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CertificateStatus {
    /// The end of its validity.
    pub not_after: DateTime<chrono::Utc>,
    /// Whole days left, never negative.
    pub days_left: i64,
    /// The names of a server certificate.
    pub names: Vec<String>,
}

fn status(path: &Path, now: OffsetDateTime) -> Option<CertificateStatus> {
    let text = std::fs::read(path).ok()?;
    let (_, pem) = x509_parser::pem::parse_x509_pem(&text).ok()?;
    let parsed = pem.parse_x509().ok()?;
    let ends = parsed.validity().not_after.timestamp();
    let names = parsed
        .subject_alternative_name()
        .ok()
        .flatten()
        .map(|extension| {
            extension
                .value
                .general_names
                .iter()
                .filter_map(|name| match name {
                    GeneralName::DNSName(name) => Some((*name).to_owned()),
                    GeneralName::IPAddress(bytes) => address(bytes),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    Some(CertificateStatus {
        not_after: DateTime::from_timestamp(ends, 0)?,
        // From the exact time: a part of a second of `now` already counts against the last day.
        days_left: (OffsetDateTime::from_unix_timestamp(ends).ok()? - now)
            .whole_days()
            .max(0),
        names,
    })
}

fn address(bytes: &[u8]) -> Option<String> {
    if let Ok(v4) = <[u8; 4]>::try_from(bytes) {
        return Some(IpAddr::from(v4).to_string());
    }
    <[u8; 16]>::try_from(bytes)
        .ok()
        .map(|v6| IpAddr::from(v6).to_string())
}

/// The state of a certificate set. It holds no key content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetStatus {
    /// The authority certificate, when it is there and readable.
    pub authority: Option<CertificateStatus>,
    /// The server certificate, when it is there and readable.
    pub server: Option<CertificateStatus>,
    /// Whether the authority certificate file exists.
    pub authority_file: bool,
    /// Whether the key of the authority exists.
    pub authority_key: bool,
    /// Whether the key of the server certificate exists.
    pub server_key: bool,
    /// What the server certificate file holds: how many certificates and whether the chain ends
    /// in a root (REQ-212); `None` when there is no readable file.
    pub chain: Option<ChainStatus>,
    /// Whether the server certificate was issued by the authority of the set, which is then the
    /// file clients take; an uploaded certificate has its own authority.
    pub authority_signs_server: bool,
}

/// What is in the files now.
pub fn inspect(files: &SetFiles, now: OffsetDateTime) -> SetStatus {
    let signs = match (first_der(&files.certificate), first_der(&files.ca)) {
        (Some(server), Some(authority)) => chain::issued_by(&server, &authority),
        _ => false,
    };
    SetStatus {
        chain: std::fs::read(&files.certificate)
            .ok()
            .and_then(|text| chain::assess(&text)),
        authority_signs_server: signs,
        authority: status(&files.ca, now),
        server: status(&files.certificate, now),
        authority_file: files.ca.symlink_metadata().is_ok(),
        authority_key: files.ca_key.is_file(),
        server_key: files.key.is_file(),
    }
}

/// The date of a time, as the report writes it.
pub fn day(time: OffsetDateTime) -> String {
    DateTime::from_timestamp(time.unix_timestamp(), 0)
        .map(|end| end.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// A file to write: where, what, and whether it is a key.
type Output<'a> = (&'a Path, &'a str, bool);

/// Writes every file beside its place, then renames them all, so that a failure to write leaves
/// the old files as they were. Without `force` a failure also removes what was already renamed.
fn store(files: &[Output<'_>], force: bool) -> Result<(), IssueError> {
    let suffix = format!(".{:x}.tmp", rand::random::<u64>());
    let temporary: Vec<PathBuf> = files
        .iter()
        .map(|(path, ..)| {
            let mut name = path.as_os_str().to_owned();
            name.push(&suffix);
            PathBuf::from(name)
        })
        .collect();
    let remove = |paths: &mut dyn Iterator<Item = &Path>| {
        for path in paths {
            // The first error is the one that matters.
            let _ = std::fs::remove_file(path);
        }
    };
    for ((path, content, secret), beside) in files.iter().zip(&temporary) {
        if let Err(error) = make_folder(path).and_then(|()| create(beside, content, *secret)) {
            remove(&mut temporary.iter().map(PathBuf::as_path));
            return Err(error);
        }
    }
    for (index, ((path, ..), from)) in files.iter().zip(&temporary).enumerate() {
        if let Err(error) = std::fs::rename(from, path) {
            remove(&mut temporary.iter().map(PathBuf::as_path));
            if !force {
                remove(&mut files[..index].iter().map(|(path, ..)| *path));
            }
            return Err(io_error(path)(error));
        }
    }
    Ok(())
}

/// Checks the names and the days.
fn checked(names: &[String], days: u32) -> Result<Vec<SanType>, IssueError> {
    if names.len() > MAX_NAMES {
        return Err(IssueError::TooManyNames);
    }
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(IssueError::BadDays);
    }
    names.iter().map(|name| san(name)).collect()
}

/// Longest value of an optional subject field.
const MAX_FIELD: usize = 64;

/// Checks the optional subject fields: blanks mean "not given", the country is two letters.
pub fn checked_subject(given: &Subject) -> Result<Subject, IssueError> {
    let clean = |label: &str, value: &Option<String>| -> Result<Option<String>, IssueError> {
        let Some(text) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
            return Ok(None);
        };
        if text.chars().count() > MAX_FIELD || text.chars().any(char::is_control) {
            return Err(IssueError::BadField(format!(
                "the {label} has at most {MAX_FIELD} characters and no control characters"
            )));
        }
        Ok(Some(text.to_owned()))
    };
    let country = clean("country", &given.country)?
        .map(|code| {
            if code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic()) {
                Ok(code.to_ascii_uppercase())
            } else {
                Err(IssueError::BadField(
                    "the country is a two-letter code such as IT".to_owned(),
                ))
            }
        })
        .transpose()?;
    Ok(Subject {
        organization: clean("organisation", &given.organization)?,
        unit: clean("organisational unit", &given.unit)?,
        country,
        state: clean("state", &given.state)?,
        city: clean("city", &given.city)?,
    })
}

/// The first certificate of a PEM file, as DER.
fn first_der(path: &Path) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(path).ok()?;
    let block = chain::certificate_blocks(&text).into_iter().next()?;
    x509_parser::pem::parse_x509_pem(block.as_bytes())
        .ok()
        .map(|(_, pem)| pem.contents)
}

/// The optional subject fields of the certificate in a file.
fn current_subject(path: &Path) -> Subject {
    let der = first_der(path);
    let Some(der) = der else {
        return Subject::default();
    };
    let Ok((_, parsed)) = x509_parser::parse_x509_certificate(&der) else {
        return Subject::default();
    };
    let subject = parsed.subject();
    let first = |found: Option<&str>| found.map(str::to_owned);
    Subject {
        organization: first(
            subject
                .iter_organization()
                .next()
                .and_then(|v| v.as_str().ok()),
        ),
        unit: first(
            subject
                .iter_organizational_unit()
                .next()
                .and_then(|v| v.as_str().ok()),
        ),
        country: first(subject.iter_country().next().and_then(|v| v.as_str().ok())),
        state: first(
            subject
                .iter_state_or_province()
                .next()
                .and_then(|v| v.as_str().ok()),
        ),
        city: first(subject.iter_locality().next().and_then(|v| v.as_str().ok())),
    }
}

/// Makes the server pair and, as needed, the authority, with no optional subject field. Without `force` nothing may exist. With
/// it, an authority that has its key is kept while it stays good for longer than the new server
/// certificate and for more than 30 days, and is otherwise issued again with the same key and
/// name; without a usable key a new authority is made.
pub fn write_set(
    files: &SetFiles,
    names: &[String],
    days: u32,
    now: OffsetDateTime,
    force: bool,
) -> Result<Written, IssueError> {
    write_set_with(files, names, &Subject::default(), days, now, force)
}

/// As [`write_set`], with the optional subject fields of the server certificate (REQ-213).
pub fn write_set_with(
    files: &SetFiles,
    names: &[String],
    subject: &Subject,
    days: u32,
    now: OffsetDateTime,
    force: bool,
) -> Result<Written, IssueError> {
    let subject = checked_subject(subject)?;
    let names: Vec<String> = if names.is_empty() {
        DEFAULT_NAMES.map(str::to_owned).to_vec()
    } else {
        names.to_vec()
    };
    let sans = checked(&names, days)?;
    if !force {
        for path in [&files.ca, &files.ca_key, &files.certificate, &files.key] {
            if path.symlink_metadata().is_ok() {
                return Err(IssueError::Exists(path.clone()));
            }
        }
    }
    // An hour back, for a clock that runs a little behind.
    let not_before = now - Duration::hours(1);
    let ends = now + Duration::days(i64::from(days));
    let authority_ends = now + Duration::days(AUTHORITY_DAYS);
    let old = force.then(|| signer(&files.ca, &files.ca_key)).flatten();
    let kept_pem = old.as_ref().map(|old| old.pem.clone());
    let good_until = ends.max(now + Duration::days(EXPIRY_WARNING_DAYS));
    let (authority, name, authority_key, certificate_of_authority, key_of_authority) = match old {
        Some(old) if old.ends > good_until.unix_timestamp() => {
            (Authority::Kept, old.name, old.key, None, None)
        }
        Some(old) => {
            let pem = reissue_authority(&old.name, &old.key, not_before, authority_ends)?;
            (Authority::Renewed, old.name, old.key, Some(pem), None)
        }
        None => {
            let (pem, key) = generate_authority(not_before, authority_ends)?;
            let name = AUTHORITY_NAME.to_owned();
            (Authority::New, name, key.clone(), Some(pem), Some(key))
        }
    };
    let spec = Spec {
        common_name: names[0].clone(),
        names: sans,
        not_before,
        not_after: ends,
        subject,
    };
    let (leaf_pem, key_pem) = generate_signed(&spec, &name, &authority_key)?;
    // The server file holds the server certificate and then its authority, so that a client that
    // trusts only the authority builds the path from what the server sends (REQ-212).
    let authority_pem = certificate_of_authority
        .clone()
        .or(kept_pem)
        .unwrap_or_default();
    let certificate_pem = format!("{leaf_pem}{authority_pem}");
    // Files in the order they appear: a key goes before its certificate.
    let mut outputs: Vec<Output<'_>> = Vec::new();
    if let Some(key) = &key_of_authority {
        outputs.push((&files.ca_key, key, true));
    }
    if let Some(pem) = &certificate_of_authority {
        outputs.push((&files.ca, pem, false));
    }
    outputs.push((&files.key, &key_pem, true));
    outputs.push((&files.certificate, &certificate_pem, false));
    store(&outputs, force)?;
    Ok(Written {
        names,
        ends,
        authority,
        authority_ends: (authority != Authority::Kept).then_some(authority_ends),
    })
}

/// Renews the set in place: the server pair is made again and an authority that has expired or is
/// about to is issued again with the same key and name. Refused without the authority and its
/// key. Without names, those of the current server certificate are kept.
pub fn renew(
    files: &SetFiles,
    names: &[String],
    days: u32,
    now: OffsetDateTime,
) -> Result<Written, IssueError> {
    renew_with(files, names, &Subject::default(), days, now)
}

/// As [`renew`]; the optional subject fields of the current certificate are kept unless some are
/// given.
pub fn renew_with(
    files: &SetFiles,
    names: &[String],
    subject: &Subject,
    days: u32,
    now: OffsetDateTime,
) -> Result<Written, IssueError> {
    if !files.ca.is_file() {
        return Err(IssueError::NoAuthority(files.ca.clone()));
    }
    if signer(&files.ca, &files.ca_key).is_none() {
        return Err(IssueError::NoAuthorityKey(files.ca_key.clone()));
    }
    let current = match status(&files.certificate, now) {
        Some(status) if names.is_empty() => status.names,
        _ => names.to_vec(),
    };
    let subject = if *subject == Subject::default() {
        current_subject(&files.certificate)
    } else {
        subject.clone()
    };
    write_set_with(files, &current, &subject, days, now, true)
}

/// What an upload did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uploaded {
    /// The end of the server certificate.
    pub ends: OffsetDateTime,
    /// What the new file holds (REQ-212).
    pub chain: Option<ChainStatus>,
}

/// Replaces the server certificate and its key with uploaded ones (REQ-214). They are checked in
/// memory first (the key matches, nothing has ended), written beside their places and renamed,
/// then `reload` runs; when it fails the previous files are put back and the reason is returned.
pub fn upload(
    files: &SetFiles,
    certificate: &str,
    key: &str,
    chain_file: Option<&str>,
    now: OffsetDateTime,
    reload: impl FnOnce() -> Result<(), String>,
) -> Result<Uploaded, IssueError> {
    let checked = chain::check_upload(certificate, key, chain_file, now)?;
    let before = |path: &Path| std::fs::read_to_string(path).ok();
    let (old_certificate, old_key) = (before(&files.certificate), before(&files.key));
    store(
        &[
            (&files.key, &checked.key, true),
            (&files.certificate, &checked.certificate, false),
        ],
        true,
    )?;
    if let Err(reason) = reload() {
        let restore = |path: &Path, old: Option<String>, secret: bool| match old {
            Some(content) => store(&[(path, &content, secret)], true).is_ok(),
            None => std::fs::remove_file(path).is_ok(),
        };
        restore(&files.key, old_key, true);
        restore(&files.certificate, old_certificate, false);
        return Err(IssueError::Reload(reason));
    }
    Ok(Uploaded {
        ends: checked.ends,
        chain: chain::assess(checked.certificate.as_bytes()),
    })
}

/// Makes the authority and the server pair as the arguments say. The default files are `ca.crt`,
/// `ca.key`, `broker.crt` and `broker.key` in the `tls` folder next to the settings file.
pub fn run(
    args: &CertificateArgs,
    settings_file: Option<&Path>,
    now: OffsetDateTime,
    out: &mut dyn Write,
) -> Result<(), IssueError> {
    let folder = || {
        settings_file
            .and_then(Path::parent)
            .map(|folder| folder.join("tls"))
            .ok_or(IssueError::NoFolder)
    };
    let choose = |given: &Option<PathBuf>, default: &str| match given {
        Some(path) => Ok(path.clone()),
        None => folder().map(|folder| folder.join(default)),
    };
    let files = SetFiles {
        ca: choose(&args.ca, DEFAULT_CA)?,
        ca_key: choose(&args.ca_key, DEFAULT_CA_KEY)?,
        certificate: choose(&args.certificate, DEFAULT_CERTIFICATE)?,
        key: choose(&args.key, DEFAULT_KEY)?,
    };
    let days = args.days.unwrap_or(DEFAULT_DAYS);
    let written = write_set(&files, &args.names, days, now, args.force)?;
    writeln!(
        out,
        "ca certificate (trust this file): {}",
        files.ca.display()
    )?;
    writeln!(out, "ca key (keep it private): {}", files.ca_key.display())?;
    writeln!(out, "certificate: {}", files.certificate.display())?;
    writeln!(out, "key: {}", files.key.display())?;
    writeln!(out, "names: {}", written.names.join(", "))?;
    writeln!(out, "valid until: {}", day(written.ends))?;
    write!(out, "authority: {}", written.authority.advice())?;
    match written.authority_ends {
        Some(ends) => writeln!(out, " (valid until {})", day(ends))?,
        None => writeln!(out)?,
    }
    Ok(())
}
