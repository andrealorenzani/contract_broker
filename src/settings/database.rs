// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The database of the settings: the engine and its fields, as the set-up form sends them, as
//! the settings file keeps them (one table per engine) or as an address in a flag or variable.

#[cfg(any(feature = "postgres", feature = "mysql"))]
use std::str::FromStr;
use std::{fmt, net::IpAddr};

use serde::{Deserialize, Serialize};
#[cfg(feature = "mysql")]
use sqlx::mysql::MySqlConnectOptions;
#[cfg(feature = "postgres")]
use sqlx::postgres::PgConnectOptions;

use super::{SettingsError, invalid};
use crate::{
    config::DatabaseUrl,
    model::{DatabaseName, Engine},
    store::DatabaseInfo,
};

/// Longest host, user or database name.
const TEXT_MAX: usize = 253;
/// Longest password.
const PASSWORD_MAX: usize = 1024;

fn is_false(value: &bool) -> bool {
    !value
}

/// The fields of the database. Which ones count depends on the engine. It never prints the
/// password.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DatabaseSettings {
    /// The engine; PostgreSQL when not given, as before 0.3.0.
    pub engine: Engine,
    /// Host name or address (PostgreSQL, MySQL, Redis).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub host: String,
    /// Port; the engine's own when not given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Database, keyspace, table prefix or key namespace.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// User.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub user: String,
    /// Password; written to the file, never shown again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub password: String,
    /// SQLite file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Cassandra nodes, `host:port`, separated by commas.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub contact_points: String,
    /// Replicas of a Cassandra keyspace the broker creates (default 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replication_factor: Option<u32>,
    /// Cassandra data centre of the replicas; without one the simple strategy is used.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub data_center: String,
    /// AWS region (DynamoDB).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub region: String,
    /// DynamoDB endpoint, only for DynamoDB Local and the like.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub endpoint: String,
    /// Allows a connection without TLS to a host that is not on a loopback address.
    #[serde(skip_serializing_if = "is_false")]
    pub allow_unencrypted: bool,
}

impl fmt::Debug for DatabaseSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseSettings")
            .field("engine", &self.engine)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("name", &self.name)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// How a database connection must be made (REQ-071, REQ-085): the one rule of every engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsRule {
    /// A server is on another machine: TLS with a verified certificate.
    Required,
    /// Every server named is the machine itself: a plain connection stays on it. No further
    /// server on another machine may be used.
    LocalOnly,
    /// The operator allowed an unencrypted connection.
    OptedOut,
}

/// The rule for a connection to these servers.
pub fn tls_rule<'a>(hosts: impl IntoIterator<Item = &'a str>, opted_out: bool) -> TlsRule {
    if opted_out {
        TlsRule::OptedOut
    } else if hosts.into_iter().all(is_loopback) {
        TlsRule::LocalOnly
    } else {
        TlsRule::Required
    }
}

/// Whether the host is the machine itself, so a plain connection stays on it.
pub fn is_loopback(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn text(name: &'static str, value: &str, max: usize) -> Result<(), SettingsError> {
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return Err(invalid(
            name,
            &format!("give 1 to {max} printable characters"),
        ));
    }
    Ok(())
}

/// The host of `host:port` or of an `http` address.
fn host_of(authority: &str) -> &str {
    authority
        .rsplit_once(':')
        .map_or(authority, |(host, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                host
            } else {
                authority
            }
        })
}

impl DatabaseSettings {
    /// The port to use.
    pub fn port(&self) -> u16 {
        self.port.unwrap_or_else(|| self.engine.default_port())
    }

    /// The Cassandra nodes.
    pub fn nodes(&self) -> Vec<String> {
        self.contact_points
            .split(',')
            .map(str::trim)
            .filter(|node| !node.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Whether the connection must use TLS: every host that is not the machine itself, unless
    /// the operator allowed a plain connection.
    pub fn requires_tls(&self) -> bool {
        self.tls_rule() == TlsRule::Required
    }

    /// The rule of the connections of this database. DynamoDB is judged by the address of
    /// each request, SQLite and memory have no connection.
    pub fn tls_rule(&self) -> TlsRule {
        let nodes;
        let hosts: Vec<&str> = match self.engine {
            Engine::Cassandra => {
                nodes = self.nodes();
                nodes.iter().map(|node| host_of(node)).collect()
            }
            Engine::Postgres | Engine::Mysql | Engine::Redis => vec![&self.host],
            Engine::Sqlite | Engine::Dynamodb | Engine::Memory => Vec::new(),
        };
        tls_rule(hosts, self.allow_unencrypted)
    }

    /// Refuses a DynamoDB endpoint that would carry requests in clear to another machine
    /// without the opt-out (REQ-174). Checked when the fields are saved and again before every
    /// connection, since the settings file can be edited by hand.
    pub(crate) fn check_endpoint(&self) -> Result<(), SettingsError> {
        let plain = self.endpoint.strip_prefix("http://");
        let local = plain.is_some_and(|rest| {
            let authority = rest.split('/').next().unwrap_or_default();
            !authority.contains('@') && is_loopback(host_of(authority))
        });
        let allowed = self.endpoint.is_empty()
            || self.endpoint.starts_with("https://")
            || local
            || (self.allow_unencrypted && plain.is_some());
        if !allowed {
            return Err(invalid(
                "endpoint",
                "use https://, or http:// on this machine (or allow unencrypted connections)",
            ));
        }
        Ok(())
    }

    /// Refuses missing, oversized or malformed fields of the chosen engine.
    pub fn validate(&self) -> Result<(), SettingsError> {
        let named = || {
            DatabaseName::new(&self.name)
                .map(drop)
                .map_err(|error| invalid("database name", &error.to_string()))
        };
        if !self.engine.compiled() {
            return Err(invalid("engine", &self.engine.not_compiled()));
        }
        if self.port == Some(0) {
            return Err(invalid("port", "use 1 to 65535"));
        }
        if self.password.len() > PASSWORD_MAX || self.password.contains('\0') {
            return Err(invalid("password", "at most 1024 characters"));
        }
        match self.engine {
            Engine::Postgres | Engine::Mysql => {
                text("host", &self.host, TEXT_MAX)?;
                text("user", &self.user, TEXT_MAX)?;
                named()
            }
            Engine::Redis => {
                text("host", &self.host, TEXT_MAX)?;
                if !self.user.is_empty() {
                    text("user", &self.user, TEXT_MAX)?;
                }
                named()
            }
            Engine::Sqlite => text("file", &self.file, 4096),
            Engine::Cassandra => {
                let nodes = self.nodes();
                if nodes.is_empty() || nodes.len() > 32 {
                    return Err(invalid("contact points", "give 1 to 32 'host:port'"));
                }
                for node in &nodes {
                    text("contact point", node, TEXT_MAX)?;
                    if node
                        .rsplit_once(':')
                        .is_none_or(|(_, port)| port.parse::<u16>().is_err())
                    {
                        return Err(invalid("contact point", "use 'host:port'"));
                    }
                }
                if !self.user.is_empty() {
                    text("user", &self.user, TEXT_MAX)?;
                }
                if self
                    .replication_factor
                    .is_some_and(|f| !(1..=10).contains(&f))
                {
                    return Err(invalid("replication factor", "use 1 to 10"));
                }
                // The name is written into a statement.
                let safe = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
                if self.data_center.len() > 48 || !self.data_center.bytes().all(safe) {
                    return Err(invalid("data centre", "use letters, digits, '_' or '-'"));
                }
                named()
            }
            Engine::Dynamodb => {
                let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
                if self.region.is_empty()
                    || self.region.len() > 48
                    || !self.region.bytes().all(plain)
                {
                    return Err(invalid("region", "use an AWS region such as eu-west-1"));
                }
                if !self.endpoint.is_empty() {
                    text("endpoint", &self.endpoint, TEXT_MAX)?;
                    self.check_endpoint()?;
                }
                named()
            }
            Engine::Memory => Ok(()),
        }
    }

    /// The facts that may be shown: never the password.
    pub fn info(&self) -> DatabaseInfo {
        let (host, port, name) = match self.engine {
            Engine::Sqlite => (String::new(), 0, self.file.clone()),
            Engine::Dynamodb => (self.region.clone(), 0, self.name.clone()),
            Engine::Cassandra => {
                let first = self.nodes().into_iter().next().unwrap_or_default();
                let port = first
                    .rsplit_once(':')
                    .and_then(|(_, port)| port.parse().ok())
                    .unwrap_or(9042);
                (host_of(&first).to_owned(), port, self.name.clone())
            }
            Engine::Memory => (String::new(), 0, String::new()),
            Engine::Postgres | Engine::Mysql | Engine::Redis => {
                (self.host.clone(), self.port(), self.name.clone())
            }
        };
        DatabaseInfo {
            engine: self.engine,
            host,
            port,
            name: Some(name).filter(|name| !name.is_empty()),
            user: self.user.clone(),
        }
    }
}

/// How to reach the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabaseConfig {
    /// A URL from a flag or the environment; a host on another machine is reached with TLS.
    Url(DatabaseUrl),
    /// The same, when the operator explicitly allowed a connection without TLS: the URL is
    /// used as written.
    UnencryptedUrl(DatabaseUrl),
    /// The fields of the settings file or of the set-up page.
    Fields(Box<DatabaseSettings>),
}

/// The parts of a `redis://` address.
fn redis_info(url: &str) -> Option<DatabaseInfo> {
    let rest = url
        .strip_prefix("redis://")
        .or_else(|| url.strip_prefix("rediss://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (login, place) = authority.rsplit_once('@').unwrap_or(("", authority));
    let host = host_of(place);
    let port = place
        .strip_prefix(host)
        .and_then(|p| p.strip_prefix(':'))
        .map_or(Some(6379), |p| p.parse().ok())?;
    // Only an address in brackets has colons of its own.
    let valid = !host.is_empty() && (host.starts_with('[') || !host.contains(':'));
    valid.then(|| DatabaseInfo {
        engine: Engine::Redis,
        host: host.to_owned(),
        port,
        name: Some(URL_NAMESPACE.to_owned()),
        user: login.split(':').next().unwrap_or_default().to_owned(),
    })
}

/// Key namespace of a Redis given as an address.
pub(crate) const URL_NAMESPACE: &str = "contract_broker";

/// The file of a `sqlite:` address.
#[cfg(feature = "sqlite")]
pub(crate) fn sqlite_file(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("sqlite:")?;
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    let file = rest.split('?').next().unwrap_or_default();
    (!file.is_empty() && file != ":memory:").then_some(file)
}

impl DatabaseConfig {
    /// The engine; `None` for an address of an unknown kind.
    pub fn engine(&self) -> Option<Engine> {
        match self {
            Self::Fields(fields) => Some(fields.engine),
            Self::Url(url) | Self::UnencryptedUrl(url) => match url.0.split_once(':')?.0 {
                "postgres" | "postgresql" => Some(Engine::Postgres),
                "mysql" => Some(Engine::Mysql),
                "sqlite" => Some(Engine::Sqlite),
                "redis" | "rediss" => Some(Engine::Redis),
                _ => None,
            },
        }
    }

    /// The facts that may be shown: never the password. `None` for a URL that cannot be read.
    pub fn info(&self) -> Option<DatabaseInfo> {
        match self {
            Self::Fields(fields) => Some(fields.info()),
            Self::Url(url) | Self::UnencryptedUrl(url) => match self.engine()? {
                #[cfg(feature = "postgres")]
                Engine::Postgres => PgConnectOptions::from_str(&url.0)
                    .ok()
                    .map(|options| DatabaseInfo::of(&options)),
                #[cfg(feature = "mysql")]
                Engine::Mysql => MySqlConnectOptions::from_str(&url.0)
                    .ok()
                    .map(|options| crate::store::mysql::info(&options)),
                #[cfg(feature = "sqlite")]
                Engine::Sqlite => {
                    sqlite_file(&url.0).map(|f| crate::store::sqlite::info(f.as_ref()))
                }
                Engine::Redis => redis_info(&url.0),
                // An address of a SQL engine this build lacks cannot be read either.
                _ => None,
            },
        }
    }
}

/// The form of the file: `engine` and a table of that name. A file of 0.2.0, with the fields of
/// PostgreSQL directly in `[database]`, is still read, and rewritten at the next save.
pub(super) mod file {
    use serde::{
        Deserialize, Deserializer, Serialize, Serializer, de::Error as _, ser::Error as _,
    };
    use toml::{Table, Value};

    use super::{DatabaseSettings, Engine};

    pub fn serialize<S: Serializer>(
        database: &Option<DatabaseSettings>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let Some(database) = database else {
            return serializer.serialize_none();
        };
        let mut fields = Table::try_from(database).map_err(S::Error::custom)?;
        fields.remove("engine");
        let engine = database.engine.as_str();
        let mut table = Table::new();
        table.insert("engine".into(), Value::String(engine.into()));
        if !fields.is_empty() {
            table.insert(engine.into(), Value::Table(fields));
        }
        table.serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<DatabaseSettings>, D::Error> {
        let mut table = Table::deserialize(deserializer)?;
        let Some(engine) = table.remove("engine") else {
            return DatabaseSettings::deserialize(Value::Table(table))
                .map(Some)
                .map_err(D::Error::custom);
        };
        let engine: Engine = Engine::deserialize(engine).map_err(D::Error::custom)?;
        let fields = table
            .remove(engine.as_str())
            .unwrap_or_else(|| Value::Table(Table::new()));
        if !table.is_empty() {
            return Err(D::Error::custom("a table of another engine"));
        }
        let mut database = DatabaseSettings::deserialize(fields).map_err(D::Error::custom)?;
        database.engine = engine;
        Ok(Some(database))
    }
}
