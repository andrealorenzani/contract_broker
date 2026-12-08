// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The interaction map and the notifications of faulty services. Pure, no I/O.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{definitions::api_version, model::Severity};

/// A service with its alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Name.
    pub name: String,
    /// Alias.
    pub alias: Option<String>,
    /// The team that owns the service.
    pub team: Option<String>,
}

/// One endpoint a version calls, with the severity of its loss.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CallDetail {
    /// Method and path template, such as `GET /rooms/{id}`.
    pub endpoint: String,
    /// Severity written on the call.
    pub severity: Severity,
}

/// The calls of one client definition to one provider name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallSummary {
    /// Provider as written.
    pub provider: String,
    /// Number of calls.
    pub count: i64,
    /// The highest severity of the calls.
    pub severity: Severity,
    /// The calls.
    pub details: Vec<CallDetail>,
}

/// Groups the calls of a client definition by provider name; calls without a provider are left
/// out, and a missing severity counts as `HIGH`.
pub fn summarize(clients: &Value) -> Vec<CallSummary> {
    let text = |call: &Value, field: &str| {
        call.get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let mut providers: BTreeMap<String, Vec<CallDetail>> = BTreeMap::new();
    let calls = clients.get("calls").and_then(Value::as_array);
    for call in calls.into_iter().flatten() {
        let Some(provider) = call.get("provider").and_then(Value::as_str) else {
            continue;
        };
        providers
            .entry(provider.to_owned())
            .or_default()
            .push(CallDetail {
                endpoint: format!("{} {}", text(call, "method"), text(call, "path")),
                severity: Severity::parse(&text(call, "severity")).unwrap_or_default(),
            });
    }
    providers
        .into_iter()
        .map(|(provider, details)| CallSummary {
            provider,
            count: i64::try_from(details.len()).unwrap_or(i64::MAX),
            severity: details.iter().map(|d| d.severity).max().unwrap_or_default(),
            details,
        })
        .collect()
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
    /// The endpoints called.
    pub details: Vec<CallDetail>,
}

impl RawCall {
    /// The row of one caller and one summary.
    pub fn new(caller: impl Into<String>, summary: CallSummary) -> Self {
        Self {
            caller: caller.into(),
            provider: summary.provider,
            count: summary.count,
            details: summary.details,
        }
    }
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
    /// What was said about it; may be empty.
    pub description: String,
    /// How bad it is.
    pub severity: Severity,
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
    /// The team that owns the service.
    pub team: Option<String>,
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
    /// The endpoints called, in order, each once.
    pub endpoints: Vec<Called>,
}

/// An endpoint of a line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Called {
    /// Method and path template.
    pub endpoint: String,
    /// The API version of the path; absent for an unversioned one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_version: Option<String>,
}

impl Called {
    fn new(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.to_owned(),
            api_version: api_version(endpoint).map(str::to_owned),
        }
    }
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

/// Every name and alias with the service it means; a service name wins over an alias.
pub(crate) fn names(services: &[Node]) -> HashMap<&str, &str> {
    let mut names: HashMap<&str, &str> = services
        .iter()
        .filter_map(|node| Some((node.alias.as_deref()?, node.name.as_str())))
        .collect();
    for node in services {
        names.insert(&node.name, &node.name);
    }
    names
}

/// Which side of the down service an affected component is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The component calls the down service.
    Consumer,
    /// The down service calls the component.
    Producer,
}

/// A call that is lost.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Functionality {
    /// Side of the component.
    #[serde(rename = "type")]
    pub side: Side,
    /// Method and path.
    pub endpoint: String,
}

/// A direct neighbour of a service that is down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectedComponent {
    /// Service name.
    pub name: String,
    /// The worst effect.
    pub severity: Severity,
    /// The calls concerned, sorted.
    pub affected_functionality: Vec<Functionality>,
}

/// The direct neighbours of the service `down`, by name. A caller has the highest severity of
/// its calls to it; a service that `down` calls has `WARNING`.
pub fn affected(down: &str, data: &MapData) -> Vec<AffectedComponent> {
    let names = names(&data.services);
    let mut found: BTreeMap<&str, (Severity, BTreeSet<Functionality>)> = BTreeMap::new();
    for call in &data.calls {
        let Some(callee) = names.get(call.provider.as_str()).copied() else {
            continue;
        };
        let caller = call.caller.as_str();
        let (other, side) = match (caller == down, callee == down) {
            (false, true) => (caller, Side::Consumer),
            (true, false) => (callee, Side::Producer),
            _ => continue,
        };
        let entry = found
            .entry(other)
            .or_insert((Severity::Warning, BTreeSet::new()));
        for detail in &call.details {
            if side == Side::Consumer {
                entry.0 = entry.0.max(detail.severity);
            }
            entry.1.insert(Functionality {
                side,
                endpoint: detail.endpoint.clone(),
            });
        }
    }
    found
        .into_iter()
        .map(|(name, (severity, functionality))| AffectedComponent {
            name: name.to_owned(),
            severity,
            affected_functionality: functionality.into_iter().collect(),
        })
        .collect()
}

/// Connects each provider name to a service (by name or alias), leaves out self-calls and names
/// that match nothing, and notifies the direct neighbours of every fault.
pub fn build(data: MapData) -> Map {
    let names = names(&data.services);
    let mut edges: BTreeMap<(&str, &str), (i64, BTreeSet<Called>)> = BTreeMap::new();
    for call in &data.calls {
        if let Some(callee) = names.get(call.provider.as_str())
            && *callee != call.caller
        {
            let (count, endpoints) = edges.entry((&call.caller, callee)).or_default();
            *count += call.count;
            endpoints.extend(call.details.iter().map(|d| Called::new(&d.endpoint)));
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
        .map(|((caller, callee), (count, endpoints))| Edge {
            caller: caller.to_owned(),
            callee: callee.to_owned(),
            count,
            endpoints: endpoints.into_iter().collect(),
        })
        .collect();
    let mut services: Vec<Service> = data
        .services
        .iter()
        .map(|node| Service {
            name: node.name.clone(),
            alias: node.alias.clone(),
            team: node.team.clone(),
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
            team: None,
        };
        let call = |caller: &str, provider: &str, count| RawCall {
            caller: caller.into(),
            provider: provider.into(),
            count,
            details: Vec::new(),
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
                    description: String::new(),
                    severity: Severity::High,
                })
                .collect(),
        }
    }

    // covers: REQ-157, REQ-158
    #[test]
    fn a_line_lists_its_endpoints_with_their_api_version() {
        let call = |endpoint: &str| CallDetail {
            endpoint: endpoint.into(),
            severity: Severity::default(),
        };
        let mut data = data(&[]);
        let raw = |details: Vec<CallDetail>| RawCall {
            caller: "billing".into(),
            provider: "orders".into(),
            count: 2,
            details,
        };
        data.services = ["billing", "orders"]
            .map(|name| Node {
                name: name.into(),
                alias: None,
                team: None,
            })
            .into();
        data.calls = vec![
            raw(vec![call("GET /v2/orders"), call("GET /health")]),
            raw(vec![call("GET /api/v1/orders"), call("GET /health")]),
        ];
        let map = build(data);
        assert_eq!(map.calls[0].count, 4);
        assert_eq!(
            serde_json::to_value(&map.calls[0].endpoints).unwrap(),
            serde_json::json!([
                {"endpoint": "GET /api/v1/orders", "apiVersion": "v1"},
                {"endpoint": "GET /health"},
                {"endpoint": "GET /v2/orders", "apiVersion": "v2"}
            ])
        );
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

    fn calls(caller: &str, provider: &str, severities: &[&str]) -> Vec<RawCall> {
        let definitions: Vec<Value> = severities
            .iter()
            .enumerate()
            .map(|(n, severity)| {
                let mut call = serde_json::json!(
                    {"provider": provider, "method": "GET", "path": format!("/{n}")});
                if !severity.is_empty() {
                    call["severity"] = (*severity).into();
                }
                call
            })
            .collect();
        summarize(&serde_json::json!({ "calls": definitions }))
            .into_iter()
            .map(|summary| RawCall::new(caller, summary))
            .collect()
    }

    // covers: REQ-065, REQ-066, REQ-067
    #[test]
    fn an_outage_affects_the_direct_neighbours_with_their_severity() {
        let node = |name: &str, alias: Option<&str>| Node {
            name: name.into(),
            alias: alias.map(Into::into),
            team: None,
        };
        let data = MapData {
            services: ["warns", "mixed", "default", "pay", "both", "far"]
                .iter()
                .map(|name| node(name, None))
                .chain([node("down", Some("Engine"))])
                .collect(),
            calls: [
                calls("warns", "down", &["WARNING", "WARNING"]),
                calls("mixed", "Engine", &["WARNING", "CRITICAL", ""]),
                calls("default", "down", &["WARNING", ""]),
                calls("down", "pay", &["CRITICAL"]),
                calls("down", "both", &["CRITICAL"]),
                calls("both", "down", &["HIGH"]),
                calls("down", "Engine", &["CRITICAL"]),
                calls("far", "mixed", &["CRITICAL"]),
                calls("down", "unknown", &["HIGH"]),
            ]
            .concat(),
            faults: Vec::new(),
        };
        let found = affected("down", &data);
        let seen: Vec<_> = found
            .iter()
            .map(|c| (c.name.as_str(), c.severity))
            .collect();
        assert_eq!(
            seen,
            [
                ("both", Severity::High),
                ("default", Severity::High),
                ("mixed", Severity::Critical),
                ("pay", Severity::Warning),
                ("warns", Severity::Warning),
            ]
        );
        assert_eq!(
            serde_json::to_value(&found[0]).unwrap(),
            serde_json::json!({"name": "both", "severity": "HIGH", "affectedFunctionality": [
                {"type": "consumer", "endpoint": "GET /0"},
                {"type": "producer", "endpoint": "GET /0"}]})
        );
        assert!(affected("far", &data).iter().all(|c| c.name == "mixed"));
        assert!(affected("nobody", &data).is_empty());
    }
}
