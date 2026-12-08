// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Validated names. Invalid input never reaches the store.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Longest service, environment, team or provider name.
pub const NAME_MAX: usize = 100;
/// Longest version.
pub const VERSION_MAX: usize = 128;

/// A rejected name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "invalid {kind}: use 1 to {max} letters, digits, '.', '_' or '-', starting with a letter or digit"
)]
pub struct NameError {
    /// What the name was meant to be.
    pub kind: &'static str,
    /// Longest accepted length.
    pub max: usize,
}

fn is_valid(value: &str, max: usize) -> bool {
    // Starting with a letter or digit excludes "." and "..", which are path segments in URLs.
    value.len() <= max
        && value
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

macro_rules! name_type {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $max:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Validates the value.
            pub fn new(value: impl Into<String>) -> Result<Self, NameError> {
                let value = value.into();
                if is_valid(&value, $max) {
                    Ok(Self(value))
                } else {
                    Err(NameError { kind: $kind, max: $max })
                }
            }

            /// The name as text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = NameError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl std::str::FromStr for $name {
            type Err = NameError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

name_type!(
    /// A service name.
    ServiceName,
    "service name",
    NAME_MAX
);
name_type!(
    /// A version of a service, as the build names it (`1.0.0-SNAPSHOT` is accepted).
    Version,
    "version",
    VERSION_MAX
);
name_type!(
    /// An environment, such as `test` or `prod`.
    Environment,
    "environment name",
    NAME_MAX
);
name_type!(
    /// A team that holds write tokens.
    TeamName,
    "team name",
    NAME_MAX
);
name_type!(
    /// A provider of an external API.
    ProviderName,
    "provider name",
    NAME_MAX
);

/// Shortest username.
pub const USERNAME_MIN: usize = 3;
/// Longest username.
pub const USERNAME_MAX: usize = 64;

/// A rejected username.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "invalid username: use 3 to 64 letters, digits, '.', '_' or '-', starting with a letter or digit"
)]
pub struct UsernameError;

/// The name of an account. Upper-case ASCII letters are folded to lower case, so two names that
/// differ only by case are the same account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Username(String);

impl Username {
    /// Folds and validates the value.
    pub fn new(value: &str) -> Result<Self, UsernameError> {
        let name = value.to_ascii_lowercase();
        if name.len() >= USERNAME_MIN && is_valid(&name, USERNAME_MAX) {
            Ok(Self(name))
        } else {
            Err(UsernameError)
        }
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for Username {
    type Err = UsernameError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl fmt::Display for Username {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A rejected role name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid role: use 'untrusted', 'reader', 'writer' or 'admin'")]
pub struct RoleError;

/// The role of an account. What each role may do is decided by [`crate::rights::allows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Sees only its own account: the role of every new account.
    Untrusted,
    /// Views the broker data.
    Reader,
    /// Also manages teams and write tokens.
    Writer,
    /// Also manages users and roles.
    Admin,
}

impl Role {
    /// Every role, from the least to the most trusted.
    pub const ALL: [Self; 4] = [Self::Untrusted, Self::Reader, Self::Writer, Self::Admin];

    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Untrusted => "untrusted",
            Self::Reader => "reader",
            Self::Writer => "writer",
            Self::Admin => "admin",
        }
    }
}

impl std::str::FromStr for Role {
    type Err = RoleError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|role| role.as_str() == value)
            .ok_or(RoleError)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The database engine that holds the data of the broker.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    /// PostgreSQL.
    #[default]
    Postgres,
    /// MySQL.
    Mysql,
    /// SQLite, one file.
    Sqlite,
    /// Cassandra: the database is a keyspace.
    Cassandra,
    /// Amazon DynamoDB: the database is a table name prefix.
    Dynamodb,
    /// Redis: the database is a key namespace.
    Redis,
    /// In the memory of the broker: nothing survives a restart.
    Memory,
}

impl Engine {
    /// Every engine.
    pub const ALL: [Self; 7] = [
        Self::Postgres,
        Self::Mysql,
        Self::Sqlite,
        Self::Cassandra,
        Self::Dynamodb,
        Self::Redis,
        Self::Memory,
    ];

    /// Whether this build of the broker has the engine (REQ-178): each one is a cargo
    /// feature of the same name; the memory store is always there.
    pub fn compiled(self) -> bool {
        match self {
            Self::Postgres => cfg!(feature = "postgres"),
            Self::Mysql => cfg!(feature = "mysql"),
            Self::Sqlite => cfg!(feature = "sqlite"),
            Self::Cassandra => cfg!(feature = "cassandra"),
            Self::Dynamodb => cfg!(feature = "dynamodb"),
            Self::Redis => cfg!(feature = "redis"),
            Self::Memory => true,
        }
    }

    /// What is said when the settings name an engine this build does not have.
    pub fn not_compiled(self) -> String {
        format!(
            "this build of the broker has no {self} engine: use a build with the cargo \
             feature '{self}' (the default build has every engine)"
        )
    }

    /// Name used in settings, forms and the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Sqlite => "sqlite",
            Self::Cassandra => "cassandra",
            Self::Dynamodb => "dynamodb",
            Self::Redis => "redis",
            Self::Memory => "memory",
        }
    }

    /// The port used when none is given; 0 for an engine without a port.
    pub fn default_port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::Mysql => 3306,
            Self::Cassandra => 9042,
            Self::Redis => 6379,
            Self::Sqlite | Self::Dynamodb | Self::Memory => 0,
        }
    }
}

impl std::str::FromStr for Engine {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|engine| engine.as_str() == value)
            .ok_or_else(|| {
                "use postgres, mysql, sqlite, cassandra, dynamodb, redis or memory".to_owned()
            })
    }
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A rejected database name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid database name: use a letter, then at most 47 letters, digits or '_'")]
pub struct DatabaseNameError;

/// The name of a database, keyspace, table prefix or key namespace: valid for every engine, so
/// it can be quoted into a statement that creates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseName(String);

impl DatabaseName {
    /// Validates the value.
    pub fn new(value: &str) -> Result<Self, DatabaseNameError> {
        let mut bytes = value.bytes();
        let first = bytes.next().is_some_and(|b| b.is_ascii_alphabetic());
        if first && value.len() <= 48 && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            Ok(Self(value.to_owned()))
        } else {
            Err(DatabaseNameError)
        }
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How bad it is for a caller that a provider is unavailable, from the least to the worst.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    /// The caller keeps working.
    Warning,
    /// The default.
    #[default]
    High,
    /// The caller cannot work.
    Critical,
}

impl Severity {
    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "WARNING",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
        }
    }

    /// The severity of this name.
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Warning, Self::High, Self::Critical]
            .into_iter()
            .find(|severity| severity.as_str() == value)
    }
}

/// Longest description of a faulty service, in characters (Unicode scalar values).
pub const FAULT_DESCRIPTION_MAX: usize = 500;

/// What is said about a faulty service.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaultDetails {
    /// Free text; may be empty.
    pub description: String,
    /// How bad it is; `HIGH` unless said otherwise.
    pub severity: Severity,
}

/// Rejected details of a fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FaultError {
    /// The description is too long.
    #[error("the description has more than {FAULT_DESCRIPTION_MAX} characters")]
    TooLong,
    /// The description holds a control character.
    #[error("the description may not hold control characters, except new lines and tabs")]
    Control,
    /// Not one of the three severities.
    #[error("the severity is WARNING, HIGH or CRITICAL")]
    Severity,
}

impl FaultDetails {
    /// The one validation of what REST, MCP and the command line accept: both parts may be
    /// left out.
    pub fn new(description: Option<String>, severity: Option<&str>) -> Result<Self, FaultError> {
        let description = description.unwrap_or_default();
        // Counted only as far as needed to refuse.
        if description.chars().nth(FAULT_DESCRIPTION_MAX).is_some() {
            return Err(FaultError::TooLong);
        }
        if description
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(FaultError::Control);
        }
        let severity = match severity {
            Some(name) => Severity::parse(name).ok_or(FaultError::Severity)?,
            None => Severity::default(),
        };
        Ok(Self {
            description,
            severity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-169
    #[test]
    fn a_fault_is_high_unless_said_and_its_description_is_bounded() {
        let plain = FaultDetails::new(None, None).unwrap();
        assert_eq!(plain, FaultDetails::default());
        assert_eq!(plain.severity, Severity::High);
        let said = |text: &str| FaultDetails::new(Some(text.into()), Some("CRITICAL"));
        // Characters are counted, not bytes.
        let longest = "\u{1F525}".repeat(FAULT_DESCRIPTION_MAX);
        assert_eq!(said(&longest).unwrap().description, longest);
        assert_eq!(said(&"a".repeat(501)), Err(FaultError::TooLong));
        assert!(said("two\nlines\tand a tab").is_ok());
        for control in ["a\0", "a\r\n", "a\u{1b}[31m", "a\u{7f}", "a\u{85}"] {
            assert_eq!(said(control), Err(FaultError::Control), "{control:?}");
        }
        for severity in ["high", "", "FATAL"] {
            let refused = FaultDetails::new(None, Some(severity));
            assert_eq!(refused, Err(FaultError::Severity), "{severity}");
        }
    }

    #[test]
    fn accepts_ordinary_names() {
        for name in ["a", "order-service", "Order_Service.v2", "9lives"] {
            assert_eq!(ServiceName::new(name).unwrap().as_str(), name);
        }
        // covers: REQ-032
        assert!(Version::new("1.0.0-SNAPSHOT").is_ok());
    }

    #[test]
    fn refuses_unsafe_names() {
        let long = "a".repeat(NAME_MAX + 1);
        for name in [
            "", ".", "..", "-a", "a b", "a/b", "a%b", "a?b", "<b>", "é", "a\0", &long,
        ] {
            assert!(ServiceName::new(name).is_err(), "{name:?}");
        }
        assert!(Version::new("1.0+build").is_err());
        assert!(Version::new("a".repeat(VERSION_MAX)).is_ok());
        assert!(Version::new("a".repeat(VERSION_MAX + 1)).is_err());
    }

    #[test]
    fn serde_validates_names() {
        assert!(serde_json::from_str::<Version>("\"1.2\"").is_ok());
        assert!(serde_json::from_str::<Version>("\"../x\"").is_err());
        let team: TeamName = "a-team".parse().unwrap();
        assert_eq!(serde_json::to_string(&team).unwrap(), "\"a-team\"");
        assert_eq!(String::from(team.clone()), team.to_string());
    }

    #[test]
    fn usernames_are_folded_and_validated() {
        // covers: REQ-033
        assert_eq!(Username::new("Ada.L_2-x").unwrap().as_str(), "ada.l_2-x");
        assert_eq!("BOB".parse::<Username>().unwrap().to_string(), "bob");
        assert!(Username::new(&"a".repeat(USERNAME_MAX)).is_ok());
        let long = "a".repeat(USERNAME_MAX + 1);
        for name in [
            "", "ab", "...", "-ab", "a b c", "a/bc", "abé", "ab\0", "<ab>", &long,
        ] {
            assert_eq!(Username::new(name), Err(UsernameError), "{name:?}");
        }
    }

    #[test]
    fn roles_have_one_name() {
        // covers: REQ-035
        for role in Role::ALL {
            assert_eq!(role.to_string().parse::<Role>(), Ok(role));
            assert_eq!(serde_json::to_value(role).unwrap(), role.as_str());
        }
        for name in ["", "Admin", "root"] {
            assert_eq!(name.parse::<Role>(), Err(RoleError), "{name:?}");
        }
    }

    // covers: REQ-062, REQ-063
    #[test]
    fn engines_and_database_names_are_checked() {
        for engine in Engine::ALL {
            assert_eq!(engine.to_string().parse::<Engine>(), Ok(engine));
            assert_eq!(serde_json::to_value(engine).unwrap(), engine.as_str());
        }
        assert!("oracle".parse::<Engine>().is_err());
        for good in ["a", "contracts_2", &"a".repeat(48)] {
            assert_eq!(DatabaseName::new(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "1a",
            "_a",
            "a-b",
            "a b",
            "a\"b",
            "a`b",
            "é",
            &"a".repeat(49),
        ] {
            assert_eq!(DatabaseName::new(bad), Err(DatabaseNameError), "{bad}");
        }
    }

    // covers: REQ-067
    #[test]
    fn severities_are_ordered_and_high_by_default() {
        assert!(Severity::Warning < Severity::High && Severity::High < Severity::Critical);
        assert_eq!(Severity::default(), Severity::High);
        for severity in [Severity::Warning, Severity::High, Severity::Critical] {
            assert_eq!(Severity::parse(severity.as_str()), Some(severity));
            assert_eq!(serde_json::to_value(severity).unwrap(), severity.as_str());
        }
        assert_eq!(Severity::parse("high"), None);
    }
}
