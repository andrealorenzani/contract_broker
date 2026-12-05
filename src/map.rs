// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The interaction map and the notifications of faulty services. Pure, no I/O.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::Serialize;

/// A service with its alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Name.
    pub name: String,
    /// Alias.
    pub alias: Option<String>,
}

/// Calls of the current version of a service to a provider name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCall {
    /// Service that calls.
    pub caller: String,
    /// Provider as written: a name, an alias or neither.
    pub provider: String,
    /// Number of calls.
    pub count: i64,
}

/// A service marked as faulty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fault {
    /// The service.
    pub service: String,
    /// `team <name>`, `account <username>` or `operator`.
    pub set_by: String,
    /// When.
    pub set_at: DateTime<Utc>,
}

/// What the store knows.
#[derive(Debug, Clone, Default)]
pub struct MapData {
    /// Every service.
    pub services: Vec<Node>,
    /// Calls of the current versions.
    pub calls: Vec<RawCall>,
    /// Faulty services.
    pub faults: Vec<Fault>,
}

/// A service on the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Service {
    /// Name.
    pub name: String,
    /// Alias.
    pub alias: Option<String>,
    /// The mark, when the service is faulty.
    pub faulty: Option<Fault>,
}

/// A line of the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edge {
    /// Service that calls.
    pub caller: String,
    /// Service that is called.
    pub callee: String,
    /// Number of calls.
    pub count: i64,
}

/// Colour of a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The service calls a faulty one.
    Red,
    /// A faulty service calls this one.
    Yellow,
}

/// A direct neighbour of a faulty service.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Notification {
    /// Who is notified.
    pub service: String,
    /// Red for a caller, yellow for a callee.
    pub level: Level,
    /// The faulty service.
    pub fault: String,
}

/// The map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Map {
    /// Services, by name.
    pub services: Vec<Service>,
    /// Lines.
    pub calls: Vec<Edge>,
    /// Notifications of the faults.
    pub notifications: Vec<Notification>,
}

/// Connects each provider name to a service (by name or alias), leaves out self-calls and names
/// that match nothing, and notifies the direct neighbours of every fault.
pub fn build(data: MapData) -> Map {
    // Aliases first, so that a service name wins over an alias.
    let mut names: HashMap<&str, &str> = data
        .services
        .iter()
        .filter_map(|node| Some((node.alias.as_deref()?, node.name.as_str())))
        .collect();
    for node in &data.services {
        names.insert(&node.name, &node.name);
    }
    let mut edges: BTreeMap<(&str, &str), i64> = BTreeMap::new();
    for call in &data.calls {
        if let Some(callee) = names.get(call.provider.as_str())
            && *callee != call.caller
        {
            *edges.entry((&call.caller, callee)).or_default() += call.count;
        }
    }
    let faults: HashMap<&str, &Fault> = data
        .faults
        .iter()
        .map(|fault| (fault.service.as_str(), fault))
        .collect();
    let mut notifications = BTreeSet::new();
    let mut notify = |service: &str, level, fault: &str| {
        notifications.insert(Notification {
            service: service.to_owned(),
            level,
            fault: fault.to_owned(),
        });
    };
    for (caller, callee) in edges.keys() {
        if faults.contains_key(callee) {
            notify(caller, Level::Red, callee);
        }
        if faults.contains_key(caller) {
            notify(callee, Level::Yellow, caller);
        }
    }
    let calls = edges
        .into_iter()
        .map(|((caller, callee), count)| Edge {
            caller: caller.to_owned(),
            callee: callee.to_owned(),
            count,
        })
        .collect();
    let mut services: Vec<Service> = data
        .services
        .iter()
        .map(|node| Service {
            name: node.name.clone(),
            alias: node.alias.clone(),
            faulty: faults.get(node.name.as_str()).map(|fault| (*fault).clone()),
        })
        .collect();
    services.sort_by(|a, b| a.name.cmp(&b.name));
    Map {
        services,
        calls,
        notifications: notifications.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(faulty: &[&str]) -> MapData {
        let node = |name: &str, alias: Option<&str>| Node {
            name: name.into(),
            alias: alias.map(Into::into),
        };
        let call = |caller: &str, provider: &str, count| RawCall {
            caller: caller.into(),
            provider: provider.into(),
            count,
        };
        MapData {
            services: vec![
                node("web", None),
                node("booking", Some("BookingEngine")),
                node("pay", None),
                node("far", None),
            ],
            calls: vec![
                call("web", "BookingEngine", 2),
                call("web", "booking", 1),
                call("booking", "pay", 1),
                call("pay", "booking", 4),
                call("booking", "booking", 9),
                call("booking", "BookingEngine", 9),
                call("far", "web", 1),
                call("web", "nobody", 1),
            ],
            faults: faulty
                .iter()
                .map(|service| Fault {
                    service: (*service).into(),
                    set_by: "operator".into(),
                    set_at: Utc::now(),
                })
                .collect(),
        }
    }

    // covers: REQ-054, REQ-055
    #[test]
    fn lines_go_from_caller_to_callee_by_name_or_alias() {
        let map = build(data(&[]));
        let lines: Vec<_> = map
            .calls
            .iter()
            .map(|e| (e.caller.as_str(), e.callee.as_str(), e.count))
            .collect();
        assert_eq!(
            lines,
            [
                ("booking", "pay", 1),
                ("far", "web", 1),
                ("pay", "booking", 4),
                ("web", "booking", 3)
            ]
        );
        assert_eq!(map.services[0].name, "booking");
        assert!(map.notifications.is_empty());
    }

    // covers: REQ-057
    #[test]
    fn only_direct_neighbours_are_notified_while_the_fault_lasts() {
        let map = build(data(&["booking"]));
        let seen: Vec<_> = map
            .notifications
            .iter()
            .map(|n| (n.service.as_str(), n.level, n.fault.as_str()))
            .collect();
        // `pay` calls it and is called by it: both. `far` is two steps away: nothing.
        assert_eq!(
            seen,
            [
                ("pay", Level::Red, "booking"),
                ("pay", Level::Yellow, "booking"),
                ("web", Level::Red, "booking"),
            ]
        );
        assert!(map.services[0].faulty.is_some());
        assert!(build(data(&[])).notifications.is_empty());
    }
}
