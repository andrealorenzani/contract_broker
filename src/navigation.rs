// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! How a reader walks the broker: teams own microservices, a microservice exposes APIs, an API has
//! endpoints and each endpoint knows the microservices that call it (REQ-215 to REQ-217). This
//! module is pure: it turns the stored definitions and the map into the trees and rows that
//! [`crate::web::navigation`] renders. An API is the group of operations that share a tag of the
//! service's OpenAPI document (REQ-167); an operation with no tag belongs to the API named after the
//! service.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::{definitions::digest, map::Edge};

/// The methods of an OpenAPI path item, in lower case.
const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

/// One endpoint of an API and the services that call it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// HTTP method in capitals.
    pub method: String,
    /// Path template.
    pub path: String,
    /// The operation summary, when it has one.
    pub summary: Option<String>,
    /// Services that call this endpoint, by name.
    pub callers: Vec<String>,
}

/// A group of the operations of one service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Api {
    /// The tag, or the service name for operations with no tag.
    pub name: String,
    /// Its endpoints, by path and method.
    pub endpoints: Vec<Endpoint>,
}

impl Api {
    /// The services that call any endpoint of the API, by name.
    pub fn callers(&self) -> Vec<String> {
        let all: BTreeSet<&String> = self.endpoints.iter().flat_map(|e| &e.callers).collect();
        all.into_iter().cloned().collect()
    }

    /// The digest of the operations: it changes when any of them changes.
    fn digest(&self, operations: &BTreeMap<(String, String), &Value>) -> String {
        let values: Vec<Value> = self
            .endpoints
            .iter()
            .filter_map(|e| operations.get(&(e.path.clone(), e.method.clone())))
            .map(|operation| (*operation).clone())
            .collect();
        digest(&Value::Array(values))
    }
}

/// A microservice with its APIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceNode {
    /// Service name.
    pub name: String,
    /// Its latest version, when it has one.
    pub latest: Option<String>,
    /// Its APIs.
    pub apis: Vec<Api>,
}

/// A team (or `None` for the services of no team) with its microservices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamNode {
    /// The team name; `None` is the group of the services that belong to no team.
    pub team: Option<String>,
    /// Its microservices.
    pub services: Vec<ServiceNode>,
}

/// One row of the API table (REQ-216).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiRow {
    /// The team of the microservice.
    pub team: Option<String>,
    /// The microservice.
    pub service: String,
    /// The API.
    pub api: String,
    /// The services that call it.
    pub callers: Vec<String>,
    /// When the API last changed.
    pub changed: Option<DateTime<Utc>>,
}

/// Encodes one segment of a path.
pub fn segment(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn is_variable(segment: &str) -> bool {
    segment.len() >= 2
        && segment.starts_with('{')
        && segment.ends_with('}')
        && !segment[1..segment.len() - 1].contains(['{', '}', '/'])
}

/// The segment with every `{name}` replaced by `{}`.
fn shape(segment: &str) -> String {
    let mut shaped = String::with_capacity(segment.len());
    let mut rest = segment;
    while let Some(start) = rest.find('{') {
        match rest[start..].find('}') {
            Some(end) if !rest[start + 1..start + end].contains(['{', '/']) => {
                shaped.push_str(&rest[..start]);
                shaped.push_str("{}");
                rest = &rest[start + end + 1..];
            }
            _ => break,
        }
    }
    shaped.push_str(rest);
    shaped
}

fn parts(path: &str) -> Vec<&str> {
    path.split('/').filter(|part| !part.is_empty()).collect()
}

/// A literal segment may fill a mixed template such as `{name}.json`.
fn accepts(template: &str, literal: &str) -> bool {
    if !template.contains('{') || literal.contains('{') {
        return false;
    }
    let shaped = shape(template);
    let literals: Vec<&str> = shaped.split("{}").collect();
    if literals.len() < 2 {
        return false;
    }
    let (first, last) = (literals[0], literals[literals.len() - 1]);
    let Some(mut rest) = literal.strip_prefix(first) else {
        return false;
    };
    let Some(inner_end) = rest.len().checked_sub(last.len()) else {
        return false;
    };
    if !rest.ends_with(last) {
        return false;
    }
    rest = &rest[..inner_end];
    // Each variable takes at least one character; the pieces between them appear in order.
    let middle = &literals[1..literals.len() - 1];
    let mut taken = 0;
    for piece in middle {
        if rest.len() <= taken {
            return false;
        }
        let Some(found) = rest[taken + 1..].find(piece) else {
            return false;
        };
        taken += 1 + found + piece.len();
    }
    rest.len() > taken
}

/// Whether a provider path accepts a consumer path: the same number of segments, variables
/// compared by position and not by name (the rule of the Java `PathTemplate`).
pub fn matches(consumer: &str, provider: &str) -> bool {
    let (sent, accepted) = (parts(consumer), parts(provider));
    sent.len() == accepted.len()
        && sent.iter().zip(&accepted).all(|(sent, accepted)| {
            shape(sent) == shape(accepted) || is_variable(accepted) || accepts(accepted, sent)
        })
}

/// The path of a server URL, without a trailing slash; empty when the URL has none.
fn base_path(url: &str) -> String {
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    match after.find('/') {
        Some(at) if !after.contains('{') => after[at..].trim_end_matches('/').to_owned(),
        _ => String::new(),
    }
}

/// Whether a call to `path` is served by the operation at `provider`, with or without the base
/// path of a server of the document.
fn served(path: &str, provider: &str, bases: &[String]) -> bool {
    matches(path, provider)
        || bases.iter().any(|base| {
            matches(path, &format!("{base}{provider}"))
                || matches(&format!("{base}{path}"), provider)
        })
}

/// The operations of a document, by path and method.
fn operations(document: &Value) -> BTreeMap<(String, String), &Value> {
    let mut found = BTreeMap::new();
    let paths = document.get("paths").and_then(Value::as_object);
    for (path, item) in paths.into_iter().flatten() {
        for (name, operation) in item.as_object().into_iter().flatten() {
            if METHODS.contains(&name.to_ascii_lowercase().as_str()) && operation.is_object() {
                found.insert((path.clone(), name.to_ascii_uppercase()), operation);
            }
        }
    }
    found
}

/// The first tag of an operation, or the service name.
fn api_name(operation: &Value, service: &str) -> String {
    operation
        .get("tags")
        .and_then(Value::as_array)
        .and_then(|tags| tags.first())
        .and_then(Value::as_str)
        .filter(|tag| !tag.trim().is_empty())
        .unwrap_or(service)
        .to_owned()
}

/// What the callers of a service call: each caller with the endpoints it calls, as
/// `METHOD path`.
pub fn calls_into<'a>(edges: &'a [Edge], service: &str) -> Vec<(&'a str, Vec<&'a str>)> {
    edges
        .iter()
        .filter(|edge| edge.callee == service)
        .map(|edge| {
            (
                edge.caller.as_str(),
                edge.endpoints.iter().map(|c| c.endpoint.as_str()).collect(),
            )
        })
        .collect()
}

/// The APIs of a service with their endpoints and callers (REQ-217). Without a document there
/// is none. `callers` are the services that call it with the endpoints they call.
pub fn apis(service: &str, document: Option<&Value>, callers: &[(&str, Vec<&str>)]) -> Vec<Api> {
    let Some(document) = document else {
        return Vec::new();
    };
    let bases: Vec<String> = document
        .get("servers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|server| server.get("url").and_then(Value::as_str))
        .map(base_path)
        .filter(|base| !base.is_empty())
        .collect();
    let mut groups: BTreeMap<String, Vec<Endpoint>> = BTreeMap::new();
    for ((path, method), operation) in operations(document) {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for (caller, endpoints) in callers {
            let calls = endpoints.iter().any(|endpoint| {
                endpoint
                    .split_once(' ')
                    .is_some_and(|(called_method, called_path)| {
                        called_method.eq_ignore_ascii_case(&method)
                            && served(called_path, &path, &bases)
                    })
            });
            if calls {
                names.insert(caller);
            }
        }
        groups
            .entry(api_name(operation, service))
            .or_default()
            .push(Endpoint {
                method,
                path,
                summary: operation
                    .get("summary")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                callers: names.into_iter().map(str::to_owned).collect(),
            });
    }
    groups
        .into_iter()
        .map(|(name, endpoints)| Api { name, endpoints })
        .collect()
}

/// The time each API last changed: the publication time of the newest version whose operations of
/// that API differ from those of the version before it, or of the oldest version looked at.
/// `versions` is newest first, each with the time of its publication and its document.
pub fn changes(
    service: &str,
    versions: &[(DateTime<Utc>, &Value)],
) -> BTreeMap<String, DateTime<Utc>> {
    let digests = |document: &Value| -> BTreeMap<String, String> {
        let operations = operations(document);
        apis(service, Some(document), &[])
            .iter()
            .map(|api| (api.name.clone(), api.digest(&operations)))
            .collect()
    };
    let mut found = BTreeMap::new();
    let Some(((_, newest), older)) = versions.split_first() else {
        return found;
    };
    let mut open: BTreeMap<String, String> = digests(newest);
    // The time of the version a digest was last seen in, until it differs from the version before.
    let mut since: BTreeMap<String, DateTime<Utc>> = open
        .keys()
        .map(|name| (name.clone(), versions[0].0))
        .collect();
    for (published, document) in older {
        let before = digests(document);
        for (name, digest) in open.clone() {
            if before.get(&name) == Some(&digest) {
                since.insert(name, *published);
            } else {
                found.insert(name.clone(), since[&name]);
                open.remove(&name);
            }
        }
        if open.is_empty() {
            return found;
        }
    }
    // What never differed within the versions looked at changed no later than the oldest.
    for name in open.keys() {
        found.insert(name.clone(), since[name]);
    }
    found
}

/// One team of the tree with the services it owns.
pub struct Owned<'a> {
    /// Team name.
    pub team: &'a str,
    /// Names of its services.
    pub services: &'a [String],
}

/// The tree: the teams in order, then the group of the services that belong to no team.
/// `nodes` has every service by name.
pub fn tree(teams: &[Owned<'_>], nodes: &HashMap<String, ServiceNode>) -> Vec<TeamNode> {
    let mut owned: BTreeSet<&str> = BTreeSet::new();
    let mut result: Vec<TeamNode> = teams
        .iter()
        .map(|owner| {
            let mut services: Vec<ServiceNode> = owner
                .services
                .iter()
                .filter_map(|name| nodes.get(name))
                .cloned()
                .collect();
            owned.extend(owner.services.iter().map(String::as_str));
            services.sort_by(|a, b| a.name.cmp(&b.name));
            TeamNode {
                team: Some(owner.team.to_owned()),
                services,
            }
        })
        .collect();
    let mut free: Vec<ServiceNode> = nodes
        .values()
        .filter(|node| !owned.contains(node.name.as_str()))
        .cloned()
        .collect();
    free.sort_by(|a, b| a.name.cmp(&b.name));
    if !free.is_empty() {
        result.push(TeamNode {
            team: None,
            services: free,
        });
    }
    result
}

/// The rows of the API table, by microservice and API; one row for a service without an API
/// document is not made.
pub fn rows(
    owners: &HashMap<String, Option<String>>,
    nodes: &HashMap<String, ServiceNode>,
    changed: &HashMap<String, BTreeMap<String, DateTime<Utc>>>,
) -> Vec<ApiRow> {
    let mut rows: Vec<ApiRow> = nodes
        .values()
        .flat_map(|node| {
            node.apis.iter().map(|api| ApiRow {
                team: owners.get(&node.name).cloned().flatten(),
                service: node.name.clone(),
                api: api.name.clone(),
                callers: api.callers(),
                changed: changed
                    .get(&node.name)
                    .and_then(|times| times.get(&api.name))
                    .copied(),
            })
        })
        .collect();
    rows.sort_by(|a, b| (&a.team, &a.service, &a.api).cmp(&(&b.team, &b.service, &b.api)));
    rows
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::map::Called;

    fn document(tag: &str, summary: &str) -> Value {
        json!({"paths": {
            "/rooms/{id}": {"get": {"tags": [tag], "summary": summary}},
            "/rooms": {"post": {"tags": [tag]}, "get": {"tags": ["other"]}},
            "/health": {"get": {}},
            "/files/{name}.json": {"get": {"tags": [tag]}}
        }})
    }

    fn at(day: u32) -> DateTime<Utc> {
        DateTime::from_timestamp(i64::from(day) * 86_400, 0).unwrap()
    }

    // covers: REQ-217
    #[test]
    fn each_endpoint_lists_its_own_callers_only() {
        let edges = vec![
            Edge {
                caller: "billing".into(),
                callee: "rooms".into(),
                count: 1,
                endpoints: vec![Called {
                    endpoint: "GET /rooms/{roomId}".into(),
                    api_version: None,
                }],
            },
            Edge {
                caller: "web".into(),
                callee: "rooms".into(),
                count: 2,
                endpoints: vec![
                    Called {
                        endpoint: "GET /rooms/42".into(),
                        api_version: None,
                    },
                    Called {
                        endpoint: "GET /files/a.json".into(),
                        api_version: None,
                    },
                ],
            },
            Edge {
                caller: "web".into(),
                callee: "elsewhere".into(),
                count: 1,
                endpoints: vec![Called {
                    endpoint: "POST /rooms".into(),
                    api_version: None,
                }],
            },
        ];
        let into = calls_into(&edges, "rooms");
        let found = apis("rooms", Some(&document("booking", "one room")), &into);
        let names: Vec<&str> = found.iter().map(|api| api.name.as_str()).collect();
        // Operations with no tag belong to the API named after the service.
        assert_eq!(names, ["booking", "other", "rooms"]);
        let booking = &found[0];
        let callers = |method: &str, path: &str| {
            booking
                .endpoints
                .iter()
                .find(|e| e.method == method && e.path == path)
                .unwrap()
                .callers
                .clone()
        };
        // Two consumers of one endpoint are both listed there, and none on another endpoint.
        assert_eq!(callers("GET", "/rooms/{id}"), ["billing", "web"]);
        assert!(callers("POST", "/rooms").is_empty());
        assert_eq!(callers("GET", "/files/{name}.json"), ["web"]);
        assert_eq!(booking.callers(), ["billing", "web"]);
        assert_eq!(booking.endpoints[2].summary.as_deref(), Some("one room"));
        assert!(apis("rooms", None, &into).is_empty());
    }

    // covers: REQ-217
    #[test]
    fn a_base_path_of_a_server_does_not_hide_a_caller() {
        let document = json!({
            "servers": [{"url": "https://rooms.example/api/"}, {"url": "{scheme}://x"}],
            "paths": {"/rooms": {"get": {}}}
        });
        let calls = [("web", vec!["GET /api/rooms"])];
        assert_eq!(
            apis("rooms", Some(&document), &calls)[0].endpoints[0].callers,
            ["web"]
        );
        let none = [("web", vec!["GET /elsewhere", "malformed"])];
        assert!(
            apis("rooms", Some(&document), &none)[0].endpoints[0]
                .callers
                .is_empty()
        );
    }

    #[test]
    fn path_templates_are_compared_by_position() {
        for (sent, accepted, expected) in [
            ("/a/{x}", "/a/{y}", true),
            ("/a/1", "/a/{y}", true),
            ("/a/{x}/b", "/a/{y}", false),
            ("/a/b", "/a/c", false),
            ("/f/{n}.json", "/f/{m}.json", true),
            ("/f/a.json", "/f/{m}.json", true),
            ("/f/a.txt", "/f/{m}.json", false),
            ("/f/.json", "/f/{m}.json", false),
            ("/f/a-b-c", "/f/{x}-{y}-{z}", true),
            ("/f/a-b", "/f/{x}-{y}-{z}", false),
            ("/f/a{b}", "/f/{x}.json", false),
            ("/", "/", true),
        ] {
            assert_eq!(matches(sent, accepted), expected, "{sent} {accepted}");
        }
    }

    // covers: REQ-216
    #[test]
    fn an_api_changed_in_the_second_version_has_the_time_of_that_version() {
        let first = document("booking", "one");
        let second = document("booking", "two");
        let third = second.clone();
        // Newest first: version 3 repeats version 2, which changed "booking" but not "other".
        let found = changes(
            "rooms",
            &[(at(30), &third), (at(20), &second), (at(10), &first)],
        );
        assert_eq!(found["booking"], at(20));
        assert_eq!(found["other"], at(10));
        assert_eq!(found["rooms"], at(10));
        // One version: the time of its publication. None: nothing.
        assert_eq!(changes("rooms", &[(at(5), &first)])["booking"], at(5));
        assert!(changes("rooms", &[]).is_empty());
        // A new API in the newest version changed when that version came out.
        let grown = json!({"paths": {"/x": {"get": {"tags": ["fresh"]}}}});
        let found = changes("rooms", &[(at(9), &grown), (at(3), &json!({"paths": {}}))]);
        assert_eq!(found["fresh"], at(9));
    }

    // covers: REQ-215
    #[test]
    fn the_tree_lists_teams_then_the_services_of_no_team() {
        let node = |name: &str| ServiceNode {
            name: name.into(),
            latest: Some("1".into()),
            apis: Vec::new(),
        };
        let nodes: HashMap<String, ServiceNode> = ["rooms", "billing", "stripe", "web"]
            .into_iter()
            .map(|name| (name.to_owned(), node(name)))
            .collect();
        let red = ["web".to_owned(), "billing".to_owned()];
        let blue = ["rooms".to_owned()];
        let teams = [
            Owned {
                team: "red",
                services: &red,
            },
            Owned {
                team: "blue",
                services: &blue,
            },
        ];
        let built = tree(&teams, &nodes);
        assert_eq!(built.len(), 3);
        assert_eq!(built[0].team.as_deref(), Some("red"));
        let names: Vec<&str> = built[0].services.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["billing", "web"]);
        assert_eq!(built[2].team, None);
        assert_eq!(built[2].services[0].name, "stripe");
        // Everything is owned: no group of no team.
        let all = [Owned {
            team: "x",
            services: &["a".to_owned()],
        }];
        assert_eq!(
            tree(&all, &HashMap::from([("a".to_owned(), node("a"))])).len(),
            1
        );
    }

    // covers: REQ-216
    #[test]
    fn the_table_has_a_row_for_each_api() {
        let api = |name: &str, callers: &[&str]| Api {
            name: name.into(),
            endpoints: vec![Endpoint {
                method: "GET".into(),
                path: "/x".into(),
                summary: None,
                callers: callers.iter().map(|c| (*c).to_owned()).collect(),
            }],
        };
        let nodes = HashMap::from([
            (
                "rooms".to_owned(),
                ServiceNode {
                    name: "rooms".into(),
                    latest: None,
                    apis: vec![api("booking", &["web"]), api("admin", &[])],
                },
            ),
            (
                "stripe".to_owned(),
                ServiceNode {
                    name: "stripe".into(),
                    latest: None,
                    apis: vec![api("stripe", &["rooms", "web"])],
                },
            ),
        ]);
        let owners = HashMap::from([
            ("rooms".to_owned(), Some("blue".to_owned())),
            ("stripe".to_owned(), None),
        ]);
        let changed = HashMap::from([(
            "rooms".to_owned(),
            BTreeMap::from([("booking".to_owned(), at(2))]),
        )]);
        let table = rows(&owners, &nodes, &changed);
        assert_eq!(table.len(), 3);
        assert_eq!(
            (table[0].team.as_deref(), table[0].api.as_str()),
            (None, "stripe")
        );
        assert_eq!(table[0].callers, ["rooms", "web"]);
        let booking = table.iter().find(|r| r.api == "booking").unwrap();
        assert_eq!(
            (booking.changed, booking.callers.clone()),
            (Some(at(2)), vec!["web".to_owned()])
        );
        assert_eq!(
            table.iter().find(|r| r.api == "admin").unwrap().changed,
            None
        );
        assert_eq!(segment("a b/ü"), "a%20b%2F%C3%BC");
    }
}
