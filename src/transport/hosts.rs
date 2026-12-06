// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The further `Host` names that the administrator accepts, shared with the listeners so that
//! a change applies to the next request.

use std::sync::{Arc, PoisonError, RwLock};

/// Longest host name.
const MAX: usize = 253;

/// The accepted names; clones share one list.
#[derive(Debug, Clone, Default)]
pub struct HostNames(Arc<RwLock<Vec<String>>>);

impl HostNames {
    /// A list with these names.
    pub fn new(names: Vec<String>) -> Self {
        let hosts = Self::default();
        hosts.set(names);
        hosts
    }

    /// Replaces the list.
    pub fn set(&self, names: Vec<String>) {
        // The lock is never held across code that can panic.
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = names;
    }

    /// Whether the value of a `Host` header names one of them, with or without a port.
    pub fn accepts(&self, host: &str) -> bool {
        let name = match host.rsplit_once(':') {
            Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
            _ => host,
        };
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|known| known.eq_ignore_ascii_case(name))
    }
}

/// The names of a comma-separated list: host names or IPv4 addresses, without a port and
/// without wildcards.
pub fn parse_host_names(list: &str) -> Result<Vec<String>, &'static str> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| {
            let plain = name.len() <= MAX
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'));
            if plain {
                Ok(name.to_ascii_lowercase())
            } else {
                Err("host names only, separated by commas: no port, wildcard or address in []")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-093
    #[test]
    fn names_are_validated_and_matched_without_the_port() {
        let names = parse_host_names(" Broker.example , 10.0.0.1,,").unwrap();
        assert_eq!(names, ["broker.example", "10.0.0.1"]);
        for bad in ["*.example", "a.example:80", "[::1]", "a b", "http://x"] {
            assert!(parse_host_names(bad).is_err(), "{bad}");
        }
        assert!(parse_host_names(&"a".repeat(254)).is_err());
        let hosts = HostNames::new(names);
        for accepted in ["broker.example", "BROKER.example:8443", "10.0.0.1:80"] {
            assert!(hosts.accepts(accepted), "{accepted}");
        }
        for refused in ["other.example", "broker.example.evil", "broker.example:x"] {
            assert!(!hosts.accepts(refused), "{refused}");
        }
        hosts.set(Vec::new());
        assert!(!hosts.accepts("broker.example"));
    }
}
