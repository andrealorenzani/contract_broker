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

use super::{
    DEFAULT_CA, DEFAULT_CA_KEY, DEFAULT_CERTIFICATE, DEFAULT_KEY,
    local_cert::{Spec, generate_authority, generate_signed},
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
    #[cfg(not(unix))]
    let _ = secret;
    let mut file = options.open(path).map_err(io_error(path))?;
    file.write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(io_error(path))
}

/// Whether the authority files can sign a server certificate that ends at `ends`: the key loads,
/// the certificate is a CA made for that key, and it is valid beyond `ends`.
fn authority_usable(certificate: &Path, key: &Path, ends: OffsetDateTime) -> bool {
    let (Ok(text), Ok(key_text)) = (std::fs::read(certificate), std::fs::read_to_string(key))
    else {
        return false;
    };
    let Ok(pair) = rcgen::KeyPair::from_pem(&key_text) else {
        return false;
    };
    let Ok((_, pem)) = x509_parser::pem::parse_x509_pem(&text) else {
        return false;
    };
    let Ok(parsed) = pem.parse_x509() else {
        return false;
    };
    let is_ca = parsed
        .basic_constraints()
        .ok()
        .flatten()
        .is_some_and(|constraints| constraints.value.ca);
    is_ca
        && parsed.subject_pki.subject_public_key.data.as_ref() == pair.public_key_raw()
        && parsed.validity().not_after.timestamp() > ends.unix_timestamp()
}

/// The date of a time, as the report writes it.
fn day(time: OffsetDateTime) -> String {
    DateTime::from_timestamp(time.unix_timestamp(), 0)
        .map(|end| end.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Removes the files a run wrote, when it fails half way: no key without its certificate.
fn remove_all(paths: &[&Path]) {
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

/// Makes the authority and the server pair as the arguments say. The default files are `ca.crt`,
/// `ca.key`, `broker.crt` and `broker.key` in the `tls` folder next to the settings file.
pub fn run(
    args: &CertificateArgs,
    settings_file: Option<&Path>,
    now: OffsetDateTime,
    out: &mut dyn Write,
) -> Result<(), IssueError> {
    let names: Vec<String> = if args.names.is_empty() {
        DEFAULT_NAMES.map(str::to_owned).to_vec()
    } else {
        args.names.clone()
    };
    if names.len() > MAX_NAMES {
        return Err(IssueError::TooManyNames);
    }
    let sans = names
        .iter()
        .map(|name| san(name))
        .collect::<Result<Vec<_>, _>>()?;
    let days = args.days.unwrap_or(DEFAULT_DAYS);
    if !(1..=MAX_DAYS).contains(&days) {
        return Err(IssueError::BadDays);
    }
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
    let ca = choose(&args.ca, DEFAULT_CA)?;
    let ca_key = choose(&args.ca_key, DEFAULT_CA_KEY)?;
    let certificate = choose(&args.certificate, DEFAULT_CERTIFICATE)?;
    let key = choose(&args.key, DEFAULT_KEY)?;
    if !args.force {
        for path in [&ca, &ca_key, &certificate, &key] {
            if path.symlink_metadata().is_ok() {
                return Err(IssueError::Exists(path.clone()));
            }
        }
    }
    // An hour back, for a clock that runs a little behind.
    let not_before = now - Duration::hours(1);
    let ends = now + Duration::days(i64::from(days));
    let authority_ends = now + Duration::days(AUTHORITY_DAYS);
    // The authority stays while it is good for longer than the new server certificate.
    let reuse = args.force && authority_usable(&ca, &ca_key, ends);
    let authority = if reuse {
        None
    } else {
        Some(generate_authority(not_before, authority_ends)?)
    };
    let authority_key = match &authority {
        Some((_, key_pem)) => key_pem.clone(),
        None => std::fs::read_to_string(&ca_key).map_err(io_error(&ca_key))?,
    };
    let spec = Spec {
        common_name: names[0].clone(),
        names: sans,
        not_before,
        not_after: ends,
    };
    let (certificate_pem, key_pem) = generate_signed(&spec, &authority_key)?;
    // Files in the order they are written: a key goes before its certificate.
    let mut files: Vec<(&Path, &str, bool)> = Vec::new();
    if let Some((authority_pem, authority_key_pem)) = &authority {
        files.push((&ca_key, authority_key_pem, true));
        files.push((&ca, authority_pem, false));
    }
    files.push((&key, &key_pem, true));
    files.push((&certificate, &certificate_pem, false));
    for (path, _, _) in &files {
        make_folder(path)?;
        if args.force {
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(io_error(path)(error));
                }
                _ => {}
            }
        }
    }
    for (index, (path, content, secret)) in files.iter().enumerate() {
        if let Err(error) = create(path, content, *secret) {
            let written: Vec<&Path> = files[..index].iter().map(|(path, ..)| *path).collect();
            remove_all(&written);
            return Err(error);
        }
    }
    writeln!(out, "ca certificate (trust this file): {}", ca.display())?;
    writeln!(out, "ca key (keep it private): {}", ca_key.display())?;
    writeln!(out, "certificate: {}", certificate.display())?;
    writeln!(out, "key: {}", key.display())?;
    writeln!(out, "names: {}", names.join(", "))?;
    writeln!(out, "valid until: {}", day(ends))?;
    if reuse {
        writeln!(out, "authority: kept, clients need no change")?;
    } else {
        writeln!(
            out,
            "authority: new, valid until {}; clients must take the new ca certificate",
            day(authority_ends)
        )?;
    }
    Ok(())
}
