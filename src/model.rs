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

#[cfg(test)]
mod tests {
    use super::*;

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
}
