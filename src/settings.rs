// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The local settings file and the precedence of every setting: command-line flag, then
//! environment variable, then the file, then the built-in default.

use std::{
    collections::BTreeMap,
    io::Write,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    config::{DEFAULT_BODY_LIMIT, DatabaseUrl, ServeArgs, listen_address},
    store::PoolSettings,
    transport::{self, TransportError},
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

/// Environment variable that names another settings file.
pub const SETTINGS_ENV: &str = "CONTRACTBROKER_SETTINGS";
/// Environment variable of the database URL.
pub const DATABASE_URL_ENV: &str = "CONTRACTBROKER_DATABASE_URL";
/// Environment variable of the plain HTTP address (127.0.0.1 only).
pub const HTTP_LISTEN_ENV: &str = "CONTRACTBROKER_HTTP_LISTEN";
/// `true` lets a database URL reach another machine without TLS.
pub const DATABASE_ALLOW_UNENCRYPTED_ENV: &str = "CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED";
/// Default listen address.
pub const DEFAULT_LISTEN: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
/// Default largest number of database connections.
pub const DEFAULT_POOL_SIZE: u32 = 10;
/// Default longest request, in seconds.
pub const DEFAULT_REQUEST_TIMEOUT: u64 = 60;

/// The environment variables of the broker (those starting with `CONTRACTBROKER_`).
pub type Env = BTreeMap<String, String>;

/// The variables of this process that concern the broker.
pub fn process_env() -> Env {
    std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .filter(|(name, _)| name.starts_with("CONTRACTBROKER_"))
        .collect()
}

/// A failure of the settings. No message repeats a value of the file: it may be a password.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The file cannot be read or written.
    #[error("cannot use the settings file {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The file is not valid; it is left untouched.
    #[error("the settings file {path} is not valid at line {line}; fix or remove it")]
    Parse {
        /// The file.
        path: PathBuf,
        /// Line of the first error.
        line: usize,
    },
    /// No place for the file is known.
    #[error("no folder for the settings file: set CONTRACTBROKER_SETTINGS to a path")]
    NoPath,
    /// A value is refused.
    #[error("invalid {name}: {reason}")]
    Invalid {
        /// The setting.
        name: &'static str,
        /// Why.
        reason: String,
    },
    /// The value is given by a flag or a variable, which win over the file.
    #[error("{name} is set by the {origin}, which wins over the settings file")]
    Shadowed {
        /// The setting.
        name: &'static str,
        /// `command-line flag` or `environment`.
        origin: &'static str,
    },
    /// The certificate, key and address do not work together.
    #[error(transparent)]
    Transport(#[from] TransportError),
}

fn invalid(name: &'static str, reason: &str) -> SettingsError {
    SettingsError::Invalid {
        name,
        reason: reason.to_owned(),
    }
}

mod database;
pub use database::{DatabaseConfig, DatabaseSettings, TlsRule, is_loopback, tls_rule};
pub(crate) mod database_address {
    //! The parts of the addresses that name no server.
    #[cfg(feature = "redis")]
    pub(crate) use super::database::URL_NAMESPACE;
    #[cfg(feature = "sqlite")]
    pub(crate) use super::database::sqlite_file;
}

/// Settings of the listener and the service in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSettings {
    /// IP address and port.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// IP address and port of the plain HTTP listener (127.0.0.1 only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_listen: Option<String>,
    /// Largest request body, in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_limit: Option<usize>,
    /// Largest number of database connections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_size: Option<u32>,
    /// Longest request, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_timeout: Option<u64>,
    /// Further `Host` names accepted for plain HTTP and the launcher, separated by commas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_hosts: Option<String>,
    /// IP addresses of the proxies whose forwarded client address is believed, separated by
    /// commas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trusted_proxies: Option<String>,
}

/// Certificate and key paths in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsSettings {
    /// PEM certificate chain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate: Option<PathBuf>,
    /// PEM private key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<PathBuf>,
}

/// The content of `settings.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// `[database]`: the engine and the table of that engine.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "database::file"
    )]
    pub database: Option<DatabaseSettings>,
    /// `[server]`.
    #[serde(default)]
    pub server: ServerSettings,
    /// `[tls]`.
    #[serde(default)]
    pub tls: TlsSettings,
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> SettingsError {
    |source| SettingsError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Reads the file; a missing file is empty settings.
pub fn load(path: &Path) -> Result<Settings, SettingsError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Settings::default());
        }
        Err(error) => return Err(io_error(path)(error)),
    };
    toml::from_str(&text).map_err(|error: toml::de::Error| {
        // Only the line is reported: the parser's message can repeat the value.
        let start = error.span().map_or(0, |span| span.start.min(text.len()));
        let before = &text.as_bytes()[..start];
        SettingsError::Parse {
            path: path.to_owned(),
            line: 1 + before.split(|b| *b == b'\n').count().saturating_sub(1),
        }
    })
}

/// Writes a file so that a crash leaves either the old content or the new one: a temporary file
/// in the same folder, flushed, then renamed. Only the owner can read it.
pub fn write_private(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{:x}.tmp", rand::random::<u64>()));
    let temporary = PathBuf::from(temporary);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options
        .open(&temporary)
        .and_then(|mut file| {
            // On Windows the access list is set before any byte of the content.
            transport::windows_acl::restrict(&temporary)?;
            file.write_all(content)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        // The first error is the one that matters; the temporary file may not exist.
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Saves the settings atomically, readable by the owner only.
pub fn save_atomic(path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    let text = toml::to_string_pretty(settings)
        .map_err(|error| invalid("settings", &error.to_string()))?;
    write_private(path, text.as_bytes()).map_err(io_error(path))
}

/// Where a value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Command-line flag.
    Flag,
    /// Environment variable.
    Environment,
    /// Settings file.
    File,
    /// Built-in default.
    Default,
}

impl Source {
    /// The words for a source that wins over the file.
    fn winning(self) -> Option<&'static str> {
        match self {
            Self::Flag => Some("command-line flag"),
            Self::Environment => Some("environment"),
            Self::File | Self::Default => None,
        }
    }
}

/// A value with its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sourced<T> {
    /// The value in force.
    pub value: T,
    /// Where it comes from.
    pub source: Source,
}

/// Everything that decides the settings of a process.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The settings file, when a place for it is known.
    pub path: Option<PathBuf>,
    /// Broker variables of the environment.
    pub env: Env,
    /// `--database-url`.
    pub database_url: Option<DatabaseUrl>,
    /// `--database-allow-unencrypted`.
    pub database_allow_unencrypted: bool,
    /// Flags of `serve`.
    pub flags: ServeArgs,
}

/// The settings in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effective {
    /// Listen address.
    pub listen: Sourced<SocketAddr>,
    /// Plain HTTP address (127.0.0.1 only), when set.
    pub http_listen: Option<Sourced<SocketAddr>>,
    /// Certificate file.
    pub tls_cert: Option<Sourced<PathBuf>>,
    /// Key file.
    pub tls_key: Option<Sourced<PathBuf>>,
    /// Largest request body, in bytes.
    pub body_limit: Sourced<usize>,
    /// Largest number of database connections.
    pub pool_size: Sourced<u32>,
    /// Longest request, in seconds.
    pub request_timeout: Sourced<u64>,
    /// The database, when one is configured.
    pub database: Option<Sourced<DatabaseConfig>>,
    /// Further accepted `Host` names, from the file only.
    pub allowed_hosts: Vec<String>,
    /// Trusted proxies, from the file only; empty by default.
    pub trusted_proxies: Vec<IpAddr>,
}

fn entry<T: Serialize>(value: Option<(&T, Source)>) -> Value {
    match value {
        Some((value, source)) => json!({"value": value, "source": source}),
        None => json!({"value": null, "source": Source::Default}),
    }
}

fn shown<T: Serialize>(sourced: &Sourced<T>) -> Value {
    entry(Some((&sourced.value, sourced.source)))
}

impl Effective {
    /// Pool settings.
    pub fn pool(&self) -> PoolSettings {
        PoolSettings {
            max_connections: self.pool_size.value,
            ..PoolSettings::default()
        }
    }

    /// The request timeout.
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.request_timeout.value)
    }

    /// Certificate path.
    pub fn certificate(&self) -> Option<&Path> {
        self.tls_cert.as_ref().map(|path| path.value.as_path())
    }

    /// Key path.
    pub fn key(&self) -> Option<&Path> {
        self.tls_key.as_ref().map(|path| path.value.as_path())
    }

    /// What `config show` and the settings page present: values and sources, no secret.
    pub fn masked_view(&self) -> Value {
        let listen = self.listen.value.to_string();
        let http_listen = self
            .http_listen
            .as_ref()
            .map(|address| (address.value.to_string(), address.source));
        let database = self.database.as_ref().map_or(Value::Null, |database| {
            let password_set = match &database.value {
                DatabaseConfig::Fields(fields) => !fields.password.is_empty(),
                DatabaseConfig::Url(url) | DatabaseConfig::UnencryptedUrl(url) => {
                    url.0.contains('@')
                }
            };
            json!({
                "value": database.value.info(),
                "passwordSet": password_set,
                "source": database.source,
            })
        });
        json!({
            "listen": entry(Some((&listen, self.listen.source))),
            "http_listen": entry(
                http_listen.as_ref().map(|(address, source)| (address, *source))
            ),
            "tls_certificate": entry(self.tls_cert.as_ref().map(|p| (&p.value, p.source))),
            "tls_key": entry(self.tls_key.as_ref().map(|p| (&p.value, p.source))),
            "body_limit": shown(&self.body_limit),
            "pool_size": shown(&self.pool_size),
            "request_timeout": shown(&self.request_timeout),
            "database": database,
            "allowed_hosts": entry(
                Some(self.allowed_hosts.join(", "))
                    .filter(|hosts| !hosts.is_empty())
                    .as_ref()
                    .map(|hosts| (hosts, Source::File))
            ),
            "trusted_proxies": entry(
                Some(self.trusted_proxies.iter().map(IpAddr::to_string).collect::<Vec<_>>())
                    .filter(|proxies| !proxies.is_empty())
                    .map(|proxies| proxies.join(", "))
                    .as_ref()
                    .map(|proxies| (proxies, Source::File))
            ),
        })
    }
}

/// A variable of the environment; an empty one counts as unset.
fn variable<'a>(env: &'a Env, name: &str) -> Option<&'a str> {
    env.get(name).map(String::as_str).filter(|v| !v.is_empty())
}

/// The value of the first source that has one: flag, variable, file.
fn pick<T>(
    flag: Option<T>,
    env: &Env,
    name: &'static str,
    parse: impl Fn(&str) -> Option<T>,
    file: Option<T>,
) -> Result<Option<Sourced<T>>, SettingsError> {
    let found = if let Some(value) = flag {
        Some((value, Source::Flag))
    } else if let Some(text) = variable(env, name) {
        // The value is not repeated: a wrong variable may hold anything.
        let value =
            parse(text).ok_or_else(|| invalid(name, "the variable does not hold a valid value"))?;
        Some((value, Source::Environment))
    } else {
        file.map(|value| (value, Source::File))
    };
    Ok(found.map(|(value, source)| Sourced { value, source }))
}

fn or_default<T>(found: Option<Sourced<T>>, value: T) -> Sourced<T> {
    found.unwrap_or(Sourced {
        value,
        source: Source::Default,
    })
}

/// Merges flags, environment, file and defaults.
pub fn resolve(context: &Context, file: &Settings) -> Result<Effective, SettingsError> {
    let (env, flags) = (&context.env, &context.flags);
    // A flag or variable wins even over a broken value in the file.
    let overridden = flags.listen.is_some() || variable(env, "CONTRACTBROKER_LISTEN").is_some();
    let file_listen = match &file.server.listen {
        Some(text) if !overridden => {
            Some(listen_address(text).map_err(|reason| invalid("listen address", &reason))?)
        }
        _ => None,
    };
    let http_overridden = flags.http_listen.is_some() || variable(env, HTTP_LISTEN_ENV).is_some();
    let file_http_listen = match &file.server.http_listen {
        Some(text) if !http_overridden => {
            Some(listen_address(text).map_err(|reason| invalid("plain HTTP address", &reason))?)
        }
        _ => None,
    };
    let path = |text: &str| Some(PathBuf::from(text));
    let allowed_by_env = match variable(env, DATABASE_ALLOW_UNENCRYPTED_ENV) {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => {
            return Err(invalid(DATABASE_ALLOW_UNENCRYPTED_ENV, "use true or false"));
        }
    };
    let address = if context.database_allow_unencrypted || allowed_by_env {
        DatabaseConfig::UnencryptedUrl
    } else {
        DatabaseConfig::Url
    };
    let database = match (&context.database_url, variable(env, DATABASE_URL_ENV)) {
        (Some(url), _) => Some(Sourced {
            value: address(url.clone()),
            source: Source::Flag,
        }),
        (None, Some(url)) => Some(Sourced {
            value: address(DatabaseUrl(url.to_owned())),
            source: Source::Environment,
        }),
        (None, None) => file.database.clone().map(|fields| Sourced {
            value: DatabaseConfig::Fields(Box::new(fields)),
            source: Source::File,
        }),
    };
    let allowed_hosts =
        transport::parse_host_names(file.server.allowed_hosts.as_deref().unwrap_or_default())
            .map_err(|reason| invalid("accepted host names", reason))?;
    let trusted_proxies =
        transport::parse_proxies(file.server.trusted_proxies.as_deref().unwrap_or_default())
            .map_err(|reason| invalid("trusted proxies", reason))?;
    let effective = Effective {
        allowed_hosts,
        trusted_proxies,
        listen: or_default(
            pick(
                flags.listen,
                env,
                "CONTRACTBROKER_LISTEN",
                |text| listen_address(text).ok(),
                file_listen,
            )?,
            DEFAULT_LISTEN,
        ),
        http_listen: pick(
            flags.http_listen,
            env,
            HTTP_LISTEN_ENV,
            |text| listen_address(text).ok(),
            file_http_listen,
        )?,
        tls_cert: pick(
            flags.tls_cert.clone(),
            env,
            "CONTRACTBROKER_TLS_CERT",
            path,
            file.tls.certificate.clone(),
        )?,
        tls_key: pick(
            flags.tls_key.clone(),
            env,
            "CONTRACTBROKER_TLS_KEY",
            path,
            file.tls.key.clone(),
        )?,
        body_limit: or_default(
            pick(
                flags.body_limit,
                env,
                "CONTRACTBROKER_BODY_LIMIT",
                |t| t.parse().ok(),
                file.server.body_limit,
            )?,
            DEFAULT_BODY_LIMIT,
        ),
        pool_size: or_default(
            pick(
                flags.pool_size,
                env,
                "CONTRACTBROKER_POOL_SIZE",
                |t| t.parse().ok(),
                file.server.pool_size,
            )?,
            DEFAULT_POOL_SIZE,
        ),
        request_timeout: or_default(
            pick(
                flags.request_timeout,
                env,
                "CONTRACTBROKER_REQUEST_TIMEOUT",
                |t| t.parse().ok(),
                file.server.request_timeout,
            )?,
            DEFAULT_REQUEST_TIMEOUT,
        ),
        database,
    };
    if effective.pool_size.value == 0 {
        return Err(invalid("pool size", "it must be at least 1"));
    }
    Ok(effective)
}

impl Context {
    /// The settings file's content; empty without a place for it.
    pub fn file(&self) -> Result<Settings, SettingsError> {
        self.path
            .as_deref()
            .map_or_else(|| Ok(Settings::default()), load)
    }

    /// The settings in force now.
    pub fn effective(&self) -> Result<Effective, SettingsError> {
        resolve(self, &self.file()?)
    }

    /// Fills the certificate and the key with the pair that `contract_broker certificate` makes,
    /// when none is set by flag, variable or file and both files are in the `tls` folder next to
    /// the settings file.
    pub fn use_default_pair(&self, effective: &mut Effective) {
        if effective.tls_cert.is_some() || effective.tls_key.is_some() {
            return;
        }
        let Some(folder) = self.path.as_deref().and_then(Path::parent) else {
            return;
        };
        let folder = folder.join("tls");
        let (certificate, key) = (
            folder.join(transport::DEFAULT_CERTIFICATE),
            folder.join(transport::DEFAULT_KEY),
        );
        if certificate.is_file() && key.is_file() {
            let own = |value| {
                Some(Sourced {
                    value,
                    source: Source::Default,
                })
            };
            effective.tls_cert = own(certificate);
            effective.tls_key = own(key);
        }
    }

    /// Saves the file.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        save_atomic(self.path.as_deref().ok_or(SettingsError::NoPath)?, settings)
    }

    /// Refuses to change the database while a flag or the environment gives it.
    pub fn check_database_editable(&self) -> Result<(), SettingsError> {
        let origin = if self.database_url.is_some() {
            "command-line flag"
        } else if variable(&self.env, DATABASE_URL_ENV).is_some() {
            "environment"
        } else {
            return Ok(());
        };
        Err(SettingsError::Shadowed {
            name: "the database",
            origin,
        })
    }
}

/// The settings file: `flag`, else `CONTRACTBROKER_SETTINGS`, else the per-user folder.
pub fn settings_path(flag: Option<&Path>, env: &Env) -> Option<PathBuf> {
    if let Some(path) = flag {
        return Some(path.to_owned());
    }
    if let Some(path) = variable(env, SETTINGS_ENV) {
        return Some(PathBuf::from(path));
    }
    directories::ProjectDirs::from("name", "andrealorenzani", "contract-broker")
        .map(|folders| folders.config_dir().join("settings.toml"))
}

/// Tells an absent field (`None`) from one set to `null` (`Some(None)`).
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// A change of the running settings: an absent field stays, `null` removes it from the file.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningChange {
    /// Largest request body.
    #[serde(default, deserialize_with = "present")]
    pub body_limit: Option<Option<usize>>,
    /// Pool size.
    #[serde(default, deserialize_with = "present")]
    pub pool_size: Option<Option<u32>>,
    /// Request timeout, seconds.
    #[serde(default, deserialize_with = "present")]
    pub request_timeout: Option<Option<u64>>,
    /// Further accepted `Host` names; they apply at once.
    #[serde(default, deserialize_with = "present")]
    pub allowed_hosts: Option<Option<String>>,
}

/// A change of the listeners and certificate: absent and `null` as in [`RunningChange`].
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartupChange {
    /// Listen address.
    #[serde(default, deserialize_with = "present")]
    pub listen: Option<Option<String>>,
    /// Plain HTTP address (127.0.0.1 only).
    #[serde(default, deserialize_with = "present")]
    pub http_listen: Option<Option<String>>,
    /// Certificate file.
    #[serde(default, deserialize_with = "present")]
    pub tls_certificate: Option<Option<PathBuf>>,
    /// Key file.
    #[serde(default, deserialize_with = "present")]
    pub tls_key: Option<Option<PathBuf>>,
    /// Trusted proxies.
    #[serde(default, deserialize_with = "present")]
    pub trusted_proxies: Option<Option<String>>,
}

impl From<RunningChange> for Change {
    fn from(change: RunningChange) -> Self {
        Self {
            body_limit: change.body_limit,
            pool_size: change.pool_size,
            request_timeout: change.request_timeout,
            allowed_hosts: change.allowed_hosts,
            ..Self::default()
        }
    }
}

impl From<StartupChange> for Change {
    fn from(change: StartupChange) -> Self {
        Self {
            listen: change.listen,
            http_listen: change.http_listen,
            tls_certificate: change.tls_certificate,
            tls_key: change.tls_key,
            trusted_proxies: change.trusted_proxies,
            ..Self::default()
        }
    }
}

/// A change of any start-up setting.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// Listen address.
    #[serde(default, deserialize_with = "present")]
    pub listen: Option<Option<String>>,
    /// Plain HTTP address (127.0.0.1 only).
    #[serde(default, deserialize_with = "present")]
    pub http_listen: Option<Option<String>>,
    /// Certificate file.
    #[serde(default, deserialize_with = "present")]
    pub tls_certificate: Option<Option<PathBuf>>,
    /// Key file.
    #[serde(default, deserialize_with = "present")]
    pub tls_key: Option<Option<PathBuf>>,
    /// Largest request body.
    #[serde(default, deserialize_with = "present")]
    pub body_limit: Option<Option<usize>>,
    /// Pool size.
    #[serde(default, deserialize_with = "present")]
    pub pool_size: Option<Option<u32>>,
    /// Request timeout, seconds.
    #[serde(default, deserialize_with = "present")]
    pub request_timeout: Option<Option<u64>>,
    /// Further accepted `Host` names.
    #[serde(default, deserialize_with = "present")]
    pub allowed_hosts: Option<Option<String>>,
    /// Trusted proxies.
    #[serde(default, deserialize_with = "present")]
    pub trusted_proxies: Option<Option<String>>,
}

/// One setting of the file that a change altered. None of them is secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingChange {
    /// Name of the setting.
    pub name: &'static str,
    /// The saved value before.
    pub old: Option<String>,
    /// The saved value after.
    pub new: Option<String>,
}

/// The saved values of the settings that a change may alter.
fn saved(file: &Settings) -> [(&'static str, Option<String>); 9] {
    let path = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string());
    let server = &file.server;
    [
        ("listen", server.listen.clone()),
        ("http_listen", server.http_listen.clone()),
        ("tls_certificate", path(&file.tls.certificate)),
        ("tls_key", path(&file.tls.key)),
        ("body_limit", server.body_limit.map(|v| v.to_string())),
        ("pool_size", server.pool_size.map(|v| v.to_string())),
        (
            "request_timeout",
            server.request_timeout.map(|v| v.to_string()),
        ),
        ("allowed_hosts", server.allowed_hosts.clone()),
        ("trusted_proxies", server.trusted_proxies.clone()),
    ]
}

fn set<T>(target: &mut Option<T>, change: Option<Option<T>>) {
    if let Some(value) = change {
        *target = value;
    }
}

/// Applies a change to the file after the same checks as the start-up. Nothing is saved when any
/// value is refused. The new values take effect at the next start, except the accepted host
/// names, which the caller hands to the listeners. Returns what changed.
pub fn apply(context: &Context, change: Change) -> Result<Vec<SettingChange>, SettingsError> {
    let mut file = context.file()?;
    let previous = saved(&file);
    let before = resolve(context, &file)?;
    for (name, given, source) in [
        (
            "listen",
            change.listen.is_some(),
            Some(before.listen.source),
        ),
        (
            "http_listen",
            change.http_listen.is_some(),
            before.http_listen.as_ref().map(|a| a.source),
        ),
        (
            "tls_certificate",
            change.tls_certificate.is_some(),
            before.tls_cert.as_ref().map(|p| p.source),
        ),
        (
            "tls_key",
            change.tls_key.is_some(),
            before.tls_key.as_ref().map(|p| p.source),
        ),
        (
            "body_limit",
            change.body_limit.is_some(),
            Some(before.body_limit.source),
        ),
        (
            "pool_size",
            change.pool_size.is_some(),
            Some(before.pool_size.source),
        ),
        (
            "request_timeout",
            change.request_timeout.is_some(),
            Some(before.request_timeout.source),
        ),
    ] {
        if let Some(origin) = source.and_then(Source::winning).filter(|_| given) {
            return Err(SettingsError::Shadowed { name, origin });
        }
    }
    set(&mut file.server.listen, change.listen);
    set(&mut file.server.http_listen, change.http_listen);
    set(&mut file.tls.certificate, change.tls_certificate);
    set(&mut file.tls.key, change.tls_key);
    set(&mut file.server.body_limit, change.body_limit);
    set(&mut file.server.pool_size, change.pool_size);
    set(&mut file.server.request_timeout, change.request_timeout);
    set(
        &mut file.server.allowed_hosts,
        change
            .allowed_hosts
            .map(|list| list.filter(|list| !list.trim().is_empty())),
    );
    set(
        &mut file.server.trusted_proxies,
        change
            .trusted_proxies
            .map(|list| list.filter(|list| !list.trim().is_empty())),
    );
    if file.server.body_limit == Some(0) {
        return Err(invalid("body limit", "it must be at least 1"));
    }
    if file.server.request_timeout == Some(0) {
        return Err(invalid("request timeout", "it must be at least 1"));
    }
    let after = resolve(context, &file)?;
    if let Some(http) = &after.http_listen
        && http.value == after.listen.value
        && http.value.port() != 0
    {
        return Err(invalid(
            "plain HTTP address",
            "it must differ from the listen address",
        ));
    }
    if let Some(http) = &after.http_listen {
        transport::check_plain_address(http.value)?;
    }
    transport::check_settings(after.certificate(), after.key())?;
    context.save(&file)?;
    Ok(previous
        .into_iter()
        .zip(saved(&file))
        .filter(|((_, old), (_, new))| old != new)
        .map(|((name, old), (_, new))| SettingChange { name, old, new })
        .collect())
}

#[cfg(test)]
mod tests;
