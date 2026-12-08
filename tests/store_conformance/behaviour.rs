// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What every engine must do.

use std::time::Duration;

use chrono::{TimeDelta, Utc};

use contract_broker::{
    map,
    model::{
        Environment, FaultDetails, ProviderName, Role, ServiceName, Severity, TeamName, Username,
        Version,
    },
    store::{
        AccountStore, Actor, AdminStore, AnyStore, AuditEvent, AuditKind, BadgePair, DocumentKind,
        EventKind, HistoryStore, MapStore, NewRun, NewSession, Publication, Registration,
        RetentionPolicy, RetentionStore, SecurityStore, Store, StoreError,
    },
    throttle,
};
use futures_util::future::join_all;
use serde_json::{Value, json};

fn service(name: &str) -> ServiceName {
    ServiceName::new(name).unwrap()
}

fn version(name: &str) -> Version {
    Version::new(name).unwrap()
}

fn env(name: &str) -> Environment {
    Environment::new(name).unwrap()
}

fn clients(calls: &[(&str, &str, &str)]) -> Value {
    let calls: Vec<Value> = calls
        .iter()
        .map(|(provider, path, severity)| {
            json!({"provider": provider, "method": "GET", "path": path, "severity": severity})
        })
        .collect();
    json!({ "calls": calls })
}

/// Everything, on an empty database.
pub async fn run(store: &AnyStore) {
    let token = teams_and_tokens(store).await;
    publications(store, token).await;
    names_and_aliases(store, token).await;
    runs_and_history(store, token).await;
    faults_and_outages(store, token).await;
    accounts(store).await;
    ownership(store).await;
    removal_and_reassignment(store).await;
    races(store).await;
    security(store).await;
    republication(store).await;
}

/// The same definition writes nothing; a changed one replaces, is recorded and keeps what
/// hangs on the version.
// covers: REQ-159, REQ-160
async fn republication(store: &AnyStore) {
    let token = team_with_token(store, "repeat", 201).await;
    let name = service("again");
    store.register(&name, None, token).await.unwrap();
    let one = version("1");
    let mail = ProviderName::new("mail").unwrap();
    let recorded = async || {
        let events = store
            .audit_events(Some(AuditKind::VersionChanged), None, 100)
            .await
            .unwrap();
        events
            .into_iter()
            .filter(|e| e.subject.starts_with("again "))
            .collect::<Vec<_>>()
    };
    let publish = async |kind: &Publication, document: &Value| {
        store
            .publish(&name, &one, kind, document, token)
            .await
            .unwrap();
    };
    let kinds = [
        Publication::Endpoints,
        Publication::Clients,
        Publication::External(mail.clone()),
    ];
    let first: Value = serde_json::from_str(r#"{"calls":[],"x":{"a":1,"b":2}}"#).unwrap();
    let reordered: Value = serde_json::from_str(r#"{"x":{"b":2,"a":1},"calls":[]}"#).unwrap();
    for kind in &kinds {
        publish(kind, &first).await;
    }
    store
        .deploy(&name, &env("prod"), &one, token)
        .await
        .unwrap();
    let before = store.versions(&name).await.unwrap();
    for kind in &kinds {
        publish(kind, &reordered).await;
    }
    assert!(recorded().await.is_empty());
    let after = store.versions(&name).await.unwrap();
    assert_eq!(
        (
            after[0].endpoints_published_at,
            after[0].clients_published_at
        ),
        (
            before[0].endpoints_published_at,
            before[0].clients_published_at
        )
    );

    let changed = json!({"calls": [], "x": 3});
    for kind in &kinds {
        publish(kind, &changed).await;
        // A second time: nothing more is recorded.
        publish(kind, &changed).await;
    }
    let events = recorded().await;
    let mut subjects: Vec<&str> = events.iter().map(|e| e.subject.as_str()).collect();
    subjects.sort_unstable();
    assert_eq!(
        subjects,
        [
            "again 1 clients",
            "again 1 endpoints",
            "again 1 file for mail"
        ]
    );
    assert!(
        events
            .iter()
            .all(|e| e.actor_type == "team" && e.actor == "repeat" && e.old != e.new)
    );
    for kind in [DocumentKind::Endpoints, DocumentKind::Clients] {
        let stored = store.document(&name, "1", kind).await.unwrap();
        assert_eq!(stored.as_ref(), Some(&changed));
    }
    let external = store.external(&name, &one, &mail).await.unwrap();
    assert_eq!(external, Some(changed));
    let deployed = store.deployed_version(&name, &env("prod")).await.unwrap();
    assert_eq!(deployed.as_deref(), Some("1"));
}

/// Every stored endpoint document.
async fn documents(store: &AnyStore) -> Vec<Value> {
    let mut found = Vec::new();
    for listed in store.services().await.unwrap() {
        let name = service(&listed.name);
        for entry in store.versions(&name).await.unwrap() {
            for kind in [DocumentKind::Endpoints, DocumentKind::Clients] {
                found.extend(store.document(&name, &entry.version, kind).await.unwrap());
            }
        }
    }
    found
}

/// Limits counted atomically, the audit history and a purge that keeps what is used.
// covers: REQ-084, REQ-087, REQ-090, REQ-094
async fn security(store: &AnyStore) {
    let start = Utc::now();
    let key = "login:someone";
    // Eight attempts at once: exactly five pass, on every engine.
    let outcomes = join_all((0..8).map(|_| store.attempt(key, &throttle::SIGN_IN, start))).await;
    let allowed = outcomes.into_iter().map(Result::unwrap).filter(|a| *a);
    assert_eq!(allowed.count(), 5);
    let later = start + TimeDelta::minutes(14);
    assert!(!store.attempt(key, &throttle::SIGN_IN, later).await.unwrap());
    store.forget_attempts(key).await.unwrap();
    assert!(store.attempt(key, &throttle::SIGN_IN, later).await.unwrap());
    let register = "register:2001:db8::1";
    for n in 0..11 {
        let allowed = store
            .attempt(register, &throttle::REGISTRATION, start)
            .await;
        assert_eq!(allowed.unwrap(), n < 10, "{n}");
    }

    // The removals and reassignments made above are in the history, newest first.
    let removed = store
        .audit_events(Some(AuditKind::TeamRemoved), None, 100)
        .await
        .unwrap();
    let olive = removed.iter().find(|e| e.subject == "olive").unwrap();
    assert_eq!((olive.actor_type.as_str(), &olive.new), ("operator", &None));
    assert!(olive.old.as_deref().unwrap().contains("gone"), "{olive:?}");
    let moved = store
        .audit_events(Some(AuditKind::ServiceReassigned), None, 100)
        .await
        .unwrap();
    assert!(
        moved.iter().any(|e| e.subject == "moved"
            && e.old.as_deref() == Some("olive")
            && e.new.as_deref() == Some("teal")),
        "{moved:?}"
    );
    let ada = Actor::Account("ada".into());
    let event = AuditEvent::setting(&ada, "pool_size", None, Some("4".into()));
    store.add_audit(&event).await.unwrap();
    let latest = store.audit_events(None, None, 1).await.unwrap();
    assert_eq!(latest[0].id, event.id);
    assert_eq!(latest[0].new.as_deref(), Some("4"));
    assert_eq!(latest[0].old, None);
    let older = store
        .audit_events(None, Some(&event.id), 100)
        .await
        .unwrap();
    assert!(older.iter().all(|e| e.id < event.id));

    let before = documents(store).await;
    assert!(!before.is_empty());
    store.purge(Duration::ZERO).await.unwrap();
    assert_eq!(documents(store).await, before);
}

/// Who owns what: one winner of a race, no taking, aliases unique, unowned services claimed,
/// and the services of a removed team free to be registered anew.
// covers: REQ-031, REQ-072, REQ-081
async fn ownership(store: &AnyStore) {
    let mut tokens = Vec::new();
    for (team, hash) in [("amber", [40; 32]), ("green", [41; 32])] {
        let team = TeamName::new(team).unwrap();
        store.add_team(&team).await.unwrap();
        tokens.push(store.add_token(&team, &hash).await.unwrap());
    }
    let (amber, green) = (tokens[0], tokens[1]);
    // Two teams register the same new name at once: one wins.
    let contested = service("contested");
    let outcomes: Vec<_> = join_all([
        store.register(&contested, None, amber),
        store.register(&contested, None, green),
    ])
    .await
    .into_iter()
    .map(Result::unwrap)
    .collect();
    assert!(outcomes.contains(&Registration::Registered), "{outcomes:?}");
    assert!(outcomes.contains(&Registration::OtherTeam), "{outcomes:?}");

    let alias = service("GreenAlias");
    let only = service("green-only");
    store.register(&only, Some(&alias), green).await.unwrap();
    // An alias or a name that another service holds is refused, and nothing is created.
    for (name, taken) in [
        ("newcomer", Some(&alias)),
        ("newcomer", Some(&only)),
        ("GreenAlias", None),
    ] {
        let refused = store.register(&service(name), taken, amber).await;
        assert!(
            matches!(refused, Err(StoreError::NameTaken(_))),
            "{name}: {refused:?}"
        );
    }
    assert!(!store.service_exists(&service("newcomer")).await.unwrap());
    // Registering again without an alias keeps it.
    assert_eq!(
        store.register(&only, None, green).await.unwrap(),
        Registration::Owned
    );
    assert_eq!(
        store.resolve_name(&alias).await.unwrap(),
        Some(only.clone())
    );
    // A service without a team is claimed.
    let claimed = service("claimed");
    store
        .set_alias(&claimed, Some(&service("Claimed")), None)
        .await
        .unwrap();
    let before = store.access(&[40; 32], "claimed").await.unwrap().unwrap();
    assert!(before.known && !before.owned);
    assert_eq!(
        store.register(&claimed, None, amber).await.unwrap(),
        Registration::Registered
    );
    let listed = store.services().await.unwrap();
    let owner = |name: &str| {
        listed
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| s.team.clone())
    };
    assert_eq!(owner("claimed").as_deref(), Some("amber"));
    assert_eq!(owner("green-only").as_deref(), Some("green"));
    let map = store.map_data().await.unwrap();
    let node = map
        .services
        .iter()
        .find(|n| n.name == "green-only")
        .unwrap();
    assert_eq!(node.team.as_deref(), Some("green"));

    let removed = TeamName::new("green").unwrap();
    store.remove_team(&removed, &Actor::Operator).await.unwrap();
    assert!(matches!(
        store.register(&only, None, green).await,
        Err(StoreError::Unknown("token"))
    ));
    assert!(!store.service_exists(&only).await.unwrap());
    let teams = store.teams().await.unwrap();
    let kept = teams.iter().find(|t| t.name == "green").unwrap();
    assert!(kept.removed && kept.services.is_empty());
    // Another team registers them anew; `contested` may have been either team's.
    for name in [&only, &contested] {
        store.register(name, None, amber).await.unwrap();
    }
}

async fn team_with_token(store: &AnyStore, name: &str, seed: u8) -> i64 {
    let team = TeamName::new(name).unwrap();
    store.add_team(&team).await.unwrap();
    store.add_token(&team, &[seed; 32]).await.unwrap()
}

fn failing_run() -> NewRun {
    serde_json::from_value(
        json!({"environment": "prod", "outcome": "fail", "findings": [
            {"check": "broken_contract", "status": "pass", "message": "fine"},
            {"check": "broken_contract", "status": "fail", "consumer": "gone", "provider": "pay",
             "call": "GET /a", "counterpartVersion": "3", "message": "broken"}
        ]}),
    )
    .unwrap()
}

// covers: REQ-069, REQ-070, REQ-081, REQ-082, REQ-036
async fn removal_and_reassignment(store: &AnyStore) {
    let olive = team_with_token(store, "olive", 50).await;
    let teal = team_with_token(store, "teal", 51).await;
    let team = |name: &str| TeamName::new(name).unwrap();
    let (gone, moved) = (service("gone"), service("moved"));
    let alias = service("GoneAlias");
    store.register(&gone, Some(&alias), olive).await.unwrap();
    store.register(&moved, None, olive).await.unwrap();
    let (v1, prod) = (version("1"), env("prod"));
    let mail = ProviderName::new("mail").unwrap();
    for name in [&gone, &moved] {
        for (kind, document) in [
            (Publication::Endpoints, json!({"openapi": "3.0.3"})),
            (Publication::Clients, clients(&[("pay", "/a", "HIGH")])),
            (Publication::External(mail.clone()), json!({"a": 1})),
        ] {
            store
                .publish(name, &v1, &kind, &document, olive)
                .await
                .unwrap();
        }
        store.deploy(name, &prod, &v1, olive).await.unwrap();
        store
            .add_run(name, &v1, &failing_run(), olive)
            .await
            .unwrap();
    }
    let actor = Actor::Team("olive".into(), olive);
    store
        .set_fault(&gone, &actor, &FaultDetails::default())
        .await
        .unwrap();
    store
        .set_fault(&moved, &actor, &FaultDetails::default())
        .await
        .unwrap();

    // Reassignment: refusals first, then the former token is refused at once.
    assert!(matches!(
        store
            .assign_service(&moved, &team("nobody"), &Actor::Operator)
            .await,
        Err(StoreError::Unknown("team"))
    ));
    assert!(matches!(
        store
            .assign_service(&service("ghost"), &team("teal"), &Actor::Operator)
            .await,
        Err(StoreError::Unknown("service"))
    ));
    store
        .assign_service(&moved, &team("teal"), &Actor::Operator)
        .await
        .unwrap();
    let refused = [
        store
            .publish(&moved, &v1, &Publication::Endpoints, &json!({}), olive)
            .await,
        store.deploy(&moved, &prod, &v1, olive).await,
        store
            .add_run(&moved, &v1, &failing_run(), olive)
            .await
            .map(drop),
        store
            .set_alias(&moved, Some(&service("Mine")), Some(olive))
            .await,
        store
            .set_fault(&moved, &actor, &FaultDetails::default())
            .await,
        store.clear_fault(&moved, &actor).await.map(drop),
        store.declare_outage(&moved, &actor, &[]).await,
    ];
    for outcome in refused {
        assert!(matches!(outcome, Err(StoreError::NotOwner)), "{outcome:?}");
    }
    assert_eq!(
        store.register(&moved, None, olive).await.unwrap(),
        Registration::OtherTeam
    );
    store.deploy(&moved, &prod, &v1, teal).await.unwrap();
    assert_eq!(store.versions(&moved).await.unwrap().len(), 1);
    assert_eq!(store.runs(&moved, 10).await.unwrap().len(), 1);
    assert!(
        store
            .faults()
            .await
            .unwrap()
            .iter()
            .any(|f| f.service == "moved")
    );
    let owner = async |name: &str| {
        let services = store.services().await.unwrap();
        services
            .into_iter()
            .find(|s| s.name == name)
            .and_then(|s| s.team)
    };
    assert_eq!(owner("moved").await.as_deref(), Some("teal"));
    // A service without a team can be assigned too.
    let orphan = service("orphan");
    store
        .set_alias(&orphan, Some(&service("Orphan")), None)
        .await
        .unwrap();
    store
        .assign_service(&orphan, &team("teal"), &Actor::Operator)
        .await
        .unwrap();
    assert_eq!(owner("orphan").await.as_deref(), Some("teal"));
    // A write with a token never creates a service.
    assert!(matches!(
        store
            .add_run(&service("ghost"), &v1, &failing_run(), teal)
            .await,
        Err(StoreError::Unknown("service"))
    ));

    // Removal: the services go with everything; the histories stay.
    let before = store.failed_runs(Some(&gone), None, 10).await.unwrap();
    assert_eq!(before.len(), 1);
    let events = store.fault_events(Some(&gone), None, 10).await.unwrap();
    store
        .remove_team(&team("olive"), &Actor::Operator)
        .await
        .unwrap();
    assert!(!store.service_exists(&gone).await.unwrap());
    assert!(store.versions(&gone).await.unwrap().is_empty());
    assert!(store.deployments(&gone).await.unwrap().is_empty());
    assert!(store.runs(&gone, 10).await.unwrap().is_empty());
    assert_eq!(store.external(&gone, &v1, &mail).await.unwrap(), None);
    assert_eq!(
        store
            .document(&gone, "1", DocumentKind::Endpoints)
            .await
            .unwrap(),
        None
    );
    assert_eq!(store.resolve_name(&alias).await.unwrap(), None);
    let map = store.map_data().await.unwrap();
    assert!(map.services.iter().all(|n| n.name != "gone"));
    assert!(map.calls.iter().all(|c| c.caller != "gone"));
    assert!(map.faults.iter().all(|f| f.service != "gone"));
    assert!(store.service_exists(&moved).await.unwrap());
    let mut archived = before.clone();
    archived[0].findings.retain(|f| f.message == "broken");
    assert_eq!(
        store.failed_runs(Some(&gone), None, 10).await.unwrap(),
        archived
    );
    assert_eq!(
        archived[0].findings[0].counterpart_version.as_deref(),
        Some("3")
    );
    assert_eq!(
        store.fault_events(Some(&gone), None, 10).await.unwrap(),
        events
    );
    // One list and one cursor over the archive and the live runs.
    let all = store.failed_runs(None, None, 100).await.unwrap();
    assert!(all.iter().any(|r| r.service == "gone"));
    assert!(all.windows(2).all(|pair| pair[0].id > pair[1].id));
    let page = store.failed_runs(None, Some(all[0].id), 1).await.unwrap();
    assert_eq!(page, all[1..2]);
    assert!(
        store
            .fault_events(None, None, 100)
            .await
            .unwrap()
            .iter()
            .any(|e| e.service == "gone")
    );
    // The token is dead, the name stays reserved, nothing can be given to the team.
    assert!(matches!(
        store.register(&service("newer"), None, olive).await,
        Err(StoreError::Unknown("token"))
    ));
    assert!(
        store
            .access(&[50; 32], "moved")
            .await
            .unwrap()
            .unwrap()
            .revoked
    );
    assert!(matches!(
        store.add_team(&team("olive")).await,
        Err(StoreError::Exists("team"))
    ));
    assert!(matches!(
        store
            .assign_service(&moved, &team("olive"), &Actor::Operator)
            .await,
        Err(StoreError::Unknown("team"))
    ));
    // The names are free and the new service starts empty.
    assert_eq!(
        store.register(&gone, Some(&alias), teal).await.unwrap(),
        Registration::Registered
    );
    assert!(store.versions(&gone).await.unwrap().is_empty());
    assert!(store.runs(&gone, 10).await.unwrap().is_empty());
}

/// A revoked token writes nothing, and of two clearings of one mark only one counts.
// covers: REQ-031, REQ-069
async fn revocation_and_clearing(store: &AnyStore, keeper: i64) {
    let (target, v1) = (service("revoked"), version("1"));
    for round in 0..3_u8 {
        let name = format!("revoked-{round}");
        let token = team_with_token(store, &name, 80 + round).await;
        let target = service(&format!("{target}-{round}"));
        store.register(&target, None, token).await.unwrap();
        let actor = Actor::Team(name.clone(), token);
        let run = failing_run();
        let details = FaultDetails::default();
        let (a, revoked, b) = tokio::join!(
            store.add_run(&target, &v1, &run, token),
            store.revoke_token(token),
            store.set_fault(&target, &actor, &details),
        );
        assert!(revoked.unwrap());
        let events = store.fault_events(Some(&target), None, 10).await.unwrap();
        assert_eq!(events.len(), usize::from(b.is_ok()));
        let runs = store.runs(&target, 10).await.unwrap();
        assert_eq!(runs.len(), usize::from(a.is_ok()));
        for outcome in [a.map(drop), b] {
            assert!(
                matches!(outcome, Ok(()) | Err(StoreError::Unknown("token"))),
                "{outcome:?}"
            );
        }
        assert!(
            store
                .set_fault(&target, &actor, &FaultDetails::default())
                .await
                .is_err()
        );
    }
    let target = service("cleared");
    store.register(&target, None, keeper).await.unwrap();
    store
        .set_fault(&target, &Actor::Operator, &FaultDetails::default())
        .await
        .unwrap();
    let (first, second) = tokio::join!(
        store.clear_fault(&target, &Actor::Operator),
        store.clear_fault(&target, &Actor::Operator),
    );
    // SQL engines and the key-value engines alike record one clearing.
    assert!(first.unwrap() ^ second.unwrap());
    let events = store.fault_events(Some(&target), None, 10).await.unwrap();
    assert_eq!(events.len(), 2);
}

/// Writes racing a reassignment or a removal: each lands before the change or is refused.
// covers: REQ-031, REQ-081, REQ-082
async fn races(store: &AnyStore) {
    let keeper = team_with_token(store, "keeper", 60).await;
    revocation_and_clearing(store, keeper).await;
    let v1 = version("1");
    for round in 0..4_u8 {
        let name = format!("racer-{round}");
        let racing = team_with_token(store, &name, 61 + round).await;
        let target = service(&format!("raced-{round}"));
        store.register(&target, None, racing).await.unwrap();
        let actor = Actor::Team(name.clone(), racing);
        let removal = round % 2 == 1;
        let team = TeamName::new(if removal { name.as_str() } else { "keeper" }).unwrap();
        let change = async {
            if removal {
                store.remove_team(&team, &Actor::Operator).await
            } else {
                store.assign_service(&target, &team, &Actor::Operator).await
            }
        };
        let document = json!({"openapi": "3.0.3"});
        let alias = service(&format!("Raced-{round}"));
        let run = failing_run();
        let details = FaultDetails::default();
        let (a, changed, b, c, d) = tokio::join!(
            store.publish(&target, &v1, &Publication::Endpoints, &document, racing),
            change,
            store.add_run(&target, &v1, &run, racing),
            store.set_alias(&target, Some(&alias), Some(racing)),
            store.set_fault(&target, &actor, &details),
        );
        changed.unwrap();
        // A write is whole or absent: what is stored matches what was accepted.
        let accepted = [a.is_ok(), b.is_ok(), c.is_ok(), d.is_ok()].map(usize::from);
        let events = store.fault_events(Some(&target), None, 10).await.unwrap();
        assert_eq!(events.len(), accepted[3], "{events:?}");
        let failed = store.failed_runs(Some(&target), None, 10).await.unwrap();
        assert_eq!(failed.len(), accepted[1], "{failed:?}");
        if !removal {
            let versions = store.versions(&target).await.unwrap();
            assert_eq!(versions.len(), accepted[0]);
            let named = store.resolve_name(&alias).await.unwrap();
            assert_eq!(usize::from(named.is_some()), accepted[2]);
            let faults = store.faults().await.unwrap();
            let marked = faults.iter().filter(|f| f.service == target.as_str());
            assert_eq!(marked.count(), accepted[3]);
        }
        for outcome in [a, b.map(drop), c, d] {
            assert!(
                matches!(
                    outcome,
                    Ok(()) | Err(StoreError::NotOwner | StoreError::Unknown("token" | "service"))
                ),
                "{outcome:?}"
            );
        }
        let after = store
            .set_fault(&target, &actor, &FaultDetails::default())
            .await;
        assert!(after.is_err(), "{after:?}");
        if removal {
            assert!(!store.service_exists(&target).await.unwrap());
            assert!(store.versions(&target).await.unwrap().is_empty());
            assert!(store.runs(&target, 10).await.unwrap().is_empty());
            assert_eq!(store.resolve_name(&alias).await.unwrap(), None);
            assert!(
                store
                    .faults()
                    .await
                    .unwrap()
                    .iter()
                    .all(|f| f.service != target.as_str())
            );
            // Registered anew, it starts empty.
            store.register(&target, None, keeper).await.unwrap();
            assert!(store.versions(&target).await.unwrap().is_empty());
        }
    }
}

// covers: REQ-062
async fn teams_and_tokens(store: &AnyStore) -> i64 {
    let red = TeamName::new("red").unwrap();
    store.add_team(&red).await.unwrap();
    assert!(matches!(
        store.add_team(&red).await,
        Err(StoreError::Exists(_))
    ));
    let first = store.add_token(&red, &[1; 32]).await.unwrap();
    assert!(matches!(
        store.add_token(&red, &[2; 32]).await,
        Err(StoreError::Exists(_))
    ));
    assert_eq!(
        store.register(&service("shop"), None, first).await.unwrap(),
        Registration::Registered
    );
    assert_eq!(
        store.register(&service("shop"), None, first).await.unwrap(),
        Registration::Owned
    );
    let access = store.access(&[1; 32], "shop").await.unwrap().unwrap();
    assert!(access.known && access.owned && !access.revoked && access.token_id == first);
    let unknown = store.access(&[1; 32], "old").await.unwrap().unwrap();
    assert!(!unknown.known && !unknown.owned);
    assert!(store.access(&[9; 32], "shop").await.unwrap().is_none());
    assert_eq!(
        store.team_of_token(first).await.unwrap().as_deref(),
        Some("red")
    );
    assert_eq!(store.team_of_token(999_999).await.unwrap(), None);

    // Concurrent replacements leave exactly one active token.
    let hashes: Vec<[u8; 32]> = (10..26).map(|n| [n; 32]).collect();
    let replaced = join_all(hashes.iter().map(|hash| store.replace_token(&red, hash))).await;
    assert!(replaced.iter().all(Result::is_ok), "{replaced:?}");
    let tokens = store.tokens().await.unwrap();
    let active: Vec<_> = tokens.iter().filter(|t| t.revoked_at.is_none()).collect();
    assert_eq!((tokens.len(), active.len()), (17, 1));
    assert!(tokens.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert!(store.revoke_token(active[0].id).await.unwrap());
    assert!(!store.revoke_token(active[0].id).await.unwrap());
    assert!(!store.revoke_team_token(&red).await.unwrap());
    assert!(
        store
            .access(&[1; 32], "shop")
            .await
            .unwrap()
            .unwrap()
            .revoked
    );
    let live = store.replace_token(&red, &[3; 32]).await.unwrap();

    let blue = TeamName::new("blue").unwrap();
    store.add_team(&blue).await.unwrap();
    store.add_token(&blue, &[4; 32]).await.unwrap();
    store.remove_team(&blue, &Actor::Operator).await.unwrap();
    assert!(matches!(
        store.remove_team(&blue, &Actor::Operator).await,
        Err(StoreError::Unknown("team"))
    ));
    let teams = store.teams().await.unwrap();
    assert_eq!(teams[0].name, "blue");
    assert!(teams[0].removed && teams[0].services.is_empty() && teams[0].token.is_none());
    assert_eq!(teams[1].services, ["shop"]);
    assert_eq!(teams[1].token.as_ref().unwrap().id, live);
    live
}

// covers: REQ-062
async fn publications(store: &AnyStore, token: i64) {
    let shop = service("shop");
    let publish = async |version_name: &str, kind: &Publication, document: &Value| {
        store
            .publish(&shop, &version(version_name), kind, document, token)
            .await
            .unwrap();
    };
    // Larger than one item of the key-value engines.
    let large = json!({"openapi": "3.0.3", "x": "é".repeat(350_000)});
    publish("1", &Publication::Endpoints, &large).await;
    publish(
        "1",
        &Publication::Clients,
        &clients(&[("pay", "/a", "HIGH")]),
    )
    .await;
    publish(
        "2",
        &Publication::Clients,
        &clients(&[("pay", "/b", "HIGH")]),
    )
    .await;
    let mail = ProviderName::new("mail").unwrap();
    publish("1", &Publication::External(mail.clone()), &json!({"a": 1})).await;
    publish("1", &Publication::External(mail.clone()), &json!({"a": 2})).await;

    let read = async |v: &str, kind| store.document(&shop, v, kind).await.unwrap();
    assert_eq!(read("1", DocumentKind::Endpoints).await, Some(large));
    assert_eq!(read("2", DocumentKind::Endpoints).await, None);
    assert_eq!(read("3", DocumentKind::Clients).await, None);
    assert_eq!(
        store.external(&shop, &version("1"), &mail).await.unwrap(),
        Some(json!({"a": 2}))
    );
    assert_eq!(
        store.external(&shop, &version("2"), &mail).await.unwrap(),
        None
    );
    publish("1", &Publication::Endpoints, &json!({"openapi": "3.1.0"})).await;
    assert_eq!(
        read("1", DocumentKind::Endpoints).await,
        Some(json!({"openapi": "3.1.0"}))
    );

    let versions = store.versions(&shop).await.unwrap();
    let names: Vec<&str> = versions.iter().map(|v| v.version.as_str()).collect();
    assert_eq!(names, ["2", "1"]);
    assert!(versions[0].endpoints_published_at.is_none());
    assert!(versions[1].clients_published_at.is_some());
    assert_eq!(
        store
            .latest_endpoints_version(&shop)
            .await
            .unwrap()
            .as_deref(),
        Some("1")
    );

    let prod = env("prod");
    assert!(matches!(
        store.deploy(&shop, &prod, &version("9"), token).await,
        Err(StoreError::Unknown("version"))
    ));
    store
        .deploy(&shop, &prod, &version("2"), token)
        .await
        .unwrap();
    store
        .deploy(&shop, &prod, &version("1"), token)
        .await
        .unwrap();
    assert_eq!(
        store
            .deployed_version(&shop, &prod)
            .await
            .unwrap()
            .as_deref(),
        Some("1")
    );
    assert_eq!(
        store.deployed_version(&shop, &env("test")).await.unwrap(),
        None
    );
    let deployments = store.deployments(&shop).await.unwrap();
    assert_eq!(deployments.len(), 1);
    assert_eq!(deployments[0].version, "1");

    let pay = service("pay");
    let consumers = store.consumers(&pay, &prod).await.unwrap();
    assert_eq!(consumers.len(), 1);
    assert!(consumers[0].deployed && consumers[0].version == "1");
    let latest = store.consumers(&pay, &env("test")).await.unwrap();
    assert!(!latest[0].deployed && latest[0].version == "2");
    let active = store.clients_of(&shop).await.unwrap();
    let seen: Vec<_> = active
        .iter()
        .map(|a| (a.version.as_str(), a.latest, a.environments.len()))
        .collect();
    assert_eq!(seen, [("2", true, 0), ("1", false, 1)]);
    assert_eq!(store.callers_of(&pay).await.unwrap().len(), 2);
    assert!(store.callers_of(&shop).await.unwrap().is_empty());
}

// covers: REQ-062
async fn names_and_aliases(store: &AnyStore, token: i64) {
    let (pay, payments, upper) = (service("pay"), service("Payments"), service("Shop"));
    let shop = service("shop");
    store.set_alias(&pay, Some(&payments), None).await.unwrap();
    // Names are case sensitive: `Shop` is not `shop`.
    store.set_alias(&upper, None, None).await.unwrap();
    assert!(!store.service_exists(&upper).await.unwrap());
    // A write never creates a service; a registration does.
    store.register(&upper, None, token).await.unwrap();
    let names: Vec<String> = store
        .services()
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, ["Shop", "pay", "shop"]);
    for taken in [&payments, &shop] {
        assert!(matches!(
            store.set_alias(&upper, Some(taken), None).await,
            Err(StoreError::NameTaken(_))
        ));
    }
    assert!(matches!(
        store.register(&payments, None, token).await,
        Err(StoreError::NameTaken(_))
    ));
    assert_eq!(
        store.resolve_name(&payments).await.unwrap(),
        Some(pay.clone())
    );
    assert_eq!(store.resolve_name(&shop).await.unwrap(), Some(shop.clone()));
    assert_eq!(store.resolve_name(&service("nobody")).await.unwrap(), None);
    let moved = service("Money");
    store.set_alias(&pay, Some(&moved), None).await.unwrap();
    assert_eq!(store.resolve_name(&payments).await.unwrap(), None);
    // A free alias can be used by another service.
    store
        .set_alias(&upper, Some(&payments), None)
        .await
        .unwrap();
    store.set_alias(&upper, None, None).await.unwrap();
    // Calls by alias are calls to the service.
    store
        .publish(
            &upper,
            &version("1"),
            &Publication::Clients,
            &clients(&[("Money", "/m", "WARNING")]),
            token,
        )
        .await
        .unwrap();
    assert_eq!(store.consumers(&pay, &env("test")).await.unwrap().len(), 2);
}

// covers: REQ-070
async fn runs_and_history(store: &AnyStore, token: i64) {
    let shop = service("shop");
    let finding = |status: &str, message: &str| {
        json!({"check": "broken_contract", "status": status, "consumer": "shop",
               "provider": "pay", "call": "GET /a", "message": message})
    };
    let run = |outcome: &str| -> NewRun {
        serde_json::from_value(json!({
            "environment": "prod", "outcome": outcome,
            "findings": [finding("pass", "fine"), finding(outcome, "second")]
        }))
        .unwrap()
    };
    let mut ids = Vec::new();
    for outcome in ["fail", "pass", "fail"] {
        let id = store
            .add_run(&shop, &version("1"), &run(outcome), token)
            .await
            .unwrap();
        ids.push(id);
    }
    let runs = store.runs(&shop, 2).await.unwrap();
    assert_eq!(
        runs.iter().map(|r| r.id).collect::<Vec<_>>(),
        [ids[2], ids[1]]
    );
    assert_eq!(runs[0].findings[0].message, "fine");
    assert_eq!(runs[0].findings.len(), 2);

    let failed = store.failed_runs(None, None, 10).await.unwrap();
    assert_eq!(
        failed.iter().map(|r| r.id).collect::<Vec<_>>(),
        [ids[2], ids[0]]
    );
    assert_eq!(failed[0].service, "shop");
    assert_eq!(failed[0].environment, "prod");
    assert_eq!(failed[0].findings.len(), 1);
    assert_eq!(failed[0].findings[0].provider.as_deref(), Some("pay"));
    let next = store
        .failed_runs(Some(&shop), Some(ids[2]), 10)
        .await
        .unwrap();
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].id, ids[0]);
    assert!(
        store
            .failed_runs(Some(&service("pay")), None, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

/// The longest description there may be, in characters of several bytes, on several lines.
fn long_details() -> FaultDetails {
    let description = format!("down:\n\t{}", "\u{1F525}".repeat(493));
    FaultDetails::new(Some(description), Some("CRITICAL")).unwrap()
}

// covers: REQ-065, REQ-066, REQ-067, REQ-069, REQ-169
async fn faults_and_outages(store: &AnyStore, token: i64) {
    let (pay, ghost) = (service("pay"), service("ghost"));
    store.register(&pay, None, token).await.unwrap();
    let team = Actor::Team("red".into(), token);
    assert!(matches!(
        store
            .set_fault(&ghost, &team, &FaultDetails::default())
            .await,
        Err(StoreError::Unknown("service"))
    ));
    assert!(matches!(
        store.clear_fault(&ghost, &team).await,
        Err(StoreError::Unknown("service"))
    ));
    assert!(!store.clear_fault(&pay, &team).await.unwrap());
    assert!(store.fault_events(None, None, 10).await.unwrap().is_empty());

    let data = store.map_data().await.unwrap();
    let affected = map::affected("pay", &data);
    let seen: Vec<_> = affected
        .iter()
        .map(|c| (c.name.as_str(), c.severity))
        .collect();
    // `shop` calls it by its name; `Shop` by its alias.
    assert_eq!(
        seen,
        [("Shop", Severity::Warning), ("shop", Severity::High)]
    );

    let details = long_details();
    store
        .set_fault(&pay, &Actor::Operator, &details)
        .await
        .unwrap();
    let marked = store.faults().await.unwrap().remove(0);
    assert_eq!(marked.description, details.description);
    assert_eq!(marked.severity, Severity::Critical);
    // A declaration says nothing: the mark is as if just made.
    store.declare_outage(&pay, &team, &affected).await.unwrap();
    let faults = store.faults().await.unwrap();
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].set_by, "team red");
    assert_eq!(faults[0].description, "");
    assert_eq!(faults[0].severity, Severity::High);
    assert_eq!(store.map_data().await.unwrap().faults, faults);
    let account = Actor::Account("ada".into());
    assert!(store.clear_fault(&pay, &account).await.unwrap());
    assert!(store.faults().await.unwrap().is_empty());
    store
        .set_fault(&service("shop"), &account, &long_details())
        .await
        .unwrap();

    let events = store.fault_events(Some(&pay), None, 10).await.unwrap();
    let seen: Vec<_> = events
        .iter()
        .map(|e| (e.kind, e.actor_type.as_str(), e.actor.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (EventKind::Clear, "account", "ada"),
            (EventKind::Outage, "team", "red"),
            (EventKind::Set, "operator", ""),
        ]
    );
    assert_eq!(events[1].affected.as_deref(), Some(&affected[..]));
    assert_eq!(events[1].severity, Some(Severity::High));
    assert_eq!(events[0].severity, None);
    let all = store.fault_events(None, None, 2).await.unwrap();
    assert_eq!(all[0].service, "shop");
    assert_eq!(all.len(), 2);
    let older = store
        .fault_events(None, Some(&all[1].id), 10)
        .await
        .unwrap();
    assert_eq!(older.len(), 2);
}

// covers: REQ-062
async fn accounts(store: &AnyStore) {
    let name = |text: &str| Username::new(text).unwrap();
    // Exactly one initial administrator under concurrent starts.
    let admin = name("admin");
    let started = join_all((0..8).map(|_| store.bootstrap_admin(&admin, "h0"))).await;
    let created = started.into_iter().filter(|r| *r.as_ref().unwrap()).count();
    assert_eq!(created, 1);

    let bob = name("bob");
    store.create_user(&bob, "h1", Role::Reader).await.unwrap();
    assert!(matches!(
        store.create_user(&bob, "h1", Role::Reader).await,
        Err(StoreError::Exists("account"))
    ));
    let users = store.users().await.unwrap();
    assert_eq!(users.len(), 2);
    assert!(users[0].must_change_password && users[0].role == Role::Admin);
    assert!(store.credentials(&name("nobody")).await.unwrap().is_none());
    let found = store.credentials(&bob).await.unwrap().unwrap();
    assert_eq!(found.password_hash, "h1");
    assert_eq!(found.role, Role::Reader);

    assert!(matches!(
        store.set_role(&admin, Role::Reader).await,
        Err(StoreError::LastAdmin)
    ));
    assert!(matches!(
        store.set_disabled(&admin, true).await,
        Err(StoreError::LastAdmin)
    ));
    assert!(matches!(
        store.set_role(&name("nobody"), Role::Reader).await,
        Err(StoreError::Unknown("user"))
    ));
    store.set_role(&admin, Role::Admin).await.unwrap();

    let open = async |token: u8, hash: &str, replaces: Option<&[u8]>| {
        store
            .create_session(NewSession {
                user_id: found.user_id,
                password_hash: hash,
                token_hash: &[token; 32],
                csrf_hash: &[7; 32],
                lifetime: Duration::from_secs(3600),
                replaces,
            })
            .await
            .unwrap()
    };
    assert!(!open(1, "stale", None).await);
    assert!(open(1, "h1", None).await);
    assert!(open(2, "h1", Some(&[1; 32])).await);
    assert!(open(3, "h1", None).await);
    assert!(store.session(&[1; 32]).await.unwrap().is_none());
    let session = store.session(&[2; 32]).await.unwrap().unwrap();
    assert_eq!(session.username, "bob");
    assert_eq!(session.csrf_hash, [7; 32]);
    assert!(session.expires_at > session.now);
    store.touch_session(session.id).await.unwrap();

    assert!(
        !store
            .change_password(found.user_id, session.id, "stale", "h2")
            .await
            .unwrap()
    );
    assert!(
        store
            .change_password(found.user_id, session.id, "h1", "h2")
            .await
            .unwrap()
    );
    assert!(store.session(&[3; 32]).await.unwrap().is_none());
    assert!(store.session(&[2; 32]).await.unwrap().is_some());
    store.set_disabled(&bob, true).await.unwrap();
    assert!(store.session(&[2; 32]).await.unwrap().is_none());
    assert!(!open(4, "h2", None).await);
    store.set_disabled(&bob, false).await.unwrap();
    assert!(open(4, "h2", None).await);
    store.set_temporary_password(&bob, "h3").await.unwrap();
    assert!(store.session(&[4; 32]).await.unwrap().is_none());
    assert!(
        store
            .credentials(&bob)
            .await
            .unwrap()
            .unwrap()
            .must_change_password
    );

    assert!(open(5, "h3", None).await);
    let id = store.session(&[5; 32]).await.unwrap().unwrap().id;
    store.delete_session(id).await.unwrap();
    assert!(store.session(&[5; 32]).await.unwrap().is_none());
    assert!(open(6, "h3", None).await);
    store
        .purge_sessions(Duration::from_secs(3600))
        .await
        .unwrap();
    assert!(store.session(&[6; 32]).await.unwrap().is_some());
    store.purge_sessions(Duration::ZERO).await.unwrap();
    assert!(store.session(&[6; 32]).await.unwrap().is_none());
}

/// What a second connection to the same database must find.
pub async fn survived(store: &AnyStore) {
    // Six of the first part, three of the removal, one for each racing round, four of the
    // revocations and clearings and one of the republication.
    assert_eq!(store.services().await.unwrap().len(), 18);
    assert_eq!(store.users().await.unwrap().len(), 2);
    let faults = store.faults().await.unwrap();
    let shop = faults.iter().find(|fault| fault.service == "shop").unwrap();
    assert_eq!(shop.description, long_details().description);
    assert_eq!(shop.severity, Severity::Critical);
    for (name, events, failed) in [("pay", 3, 0), ("shop", 1, 2), ("gone", 1, 1)] {
        let name = service(name);
        let found = store.fault_events(Some(&name), None, 100).await.unwrap();
        assert_eq!(found.len(), events, "{name}");
        let found = store.failed_runs(Some(&name), None, 100).await.unwrap();
        assert_eq!(found.len(), failed, "{name}");
    }
}

/// The summaries behind the test badge, pages of runs, a browser import and the deletions of
/// retention. It empties the histories, so it runs after [`survived`].
// covers: REQ-182, REQ-185, REQ-189, REQ-190, REQ-193
pub async fn retention(store: &AnyStore) {
    assert_eq!(
        store.retention_policy().await.unwrap(),
        RetentionPolicy::default()
    );
    let policy = RetentionPolicy {
        enabled: true,
        run_months: 3,
        run_limit: 2,
        history_months: 4,
    };
    for saved in [RetentionPolicy::default(), policy] {
        store.set_retention_policy(&saved).await.unwrap();
        assert_eq!(store.retention_policy().await.unwrap(), saved);
    }
    summaries(store).await;
    imports(store).await;
    deletions(store).await;
    old_failures(store).await;
    many_at_once(store).await;
}

/// One call of each deletion removes more records than a single transaction of any engine holds
/// (DynamoDB: 100).
async fn many_at_once(store: &AnyStore) {
    const MANY: usize = 101;
    let token = team_with_token(store, "crowd", 230).await;
    let caller = service("crowd");
    store.register(&caller, None, token).await.unwrap();
    let long_ago = Utc::now() - TimeDelta::days(3650);
    let ahead = Utc::now() + TimeDelta::days(1);
    for status in ["fail", "pass"] {
        // The first run names as many providers, so it has as many summaries.
        for number in 0..MANY {
            let named = if number == 0 { MANY } else { 1 };
            let findings: Vec<_> = (0..named)
                .map(|provider| {
                    json!({"check": "broken_contract", "status": status, "consumer": "crowd",
                           "provider": format!("wanted-{provider}"), "message": "m"})
                })
                .collect();
            let run: NewRun = serde_json::from_value(json!({
                "environment": "dev", "outcome": status, "findings": findings
            }))
            .unwrap();
            store
                .add_run(&caller, &version("1"), &run, token)
                .await
                .unwrap();
        }
        let deleted = if status == "fail" {
            store.prune_history(ahead, 1000).await.unwrap()
        } else {
            store.prune_runs(long_ago, 0, 1000).await.unwrap()
        };
        assert!(deleted >= MANY as u64, "{status}: {deleted}");
        assert!(store.runs(&caller, 5).await.unwrap().is_empty(), "{status}");
        let last = service(&format!("wanted-{}", MANY - 1));
        store.register(&last, None, token).await.unwrap();
        assert!(store.badge_pairs(&last).await.unwrap().is_empty());
    }
}

async fn summaries(store: &AnyStore) {
    let token = team_with_token(store, "summary", 210).await;
    let (caller, provider, alias) = (service("caller"), service("answers"), service("Answers"));
    store.register(&caller, None, token).await.unwrap();
    store
        .register(&provider, Some(&alias), token)
        .await
        .unwrap();
    assert!(store.badge_pairs(&provider).await.unwrap().is_empty());
    // The latest run of the consumer counts, whether it names the service or its alias.
    for (named, status, failed) in [
        ("answers", "pass", false),
        ("answers", "fail", true),
        ("Answers", "pass", false),
        ("Answers", "warn", false),
        ("answers", "fail", true),
    ] {
        let run: NewRun = serde_json::from_value(json!({
            "environment": "dev", "outcome": status,
            "findings": [{"check": "broken_contract", "status": status,
                          "consumer": "caller", "provider": named, "message": "m"}]
        }))
        .unwrap();
        store
            .add_run(&caller, &version("1"), &run, token)
            .await
            .unwrap();
        let expected = BadgePair {
            consumer: "caller".into(),
            failed,
        };
        assert_eq!(
            store.badge_pairs(&provider).await.unwrap(),
            [expected],
            "{named} {status}"
        );
    }
    let all = store.runs(&caller, 10).await.unwrap();
    let (rows, total) = store.runs_page(&caller, 2, 2).await.unwrap();
    assert_eq!((rows.len(), total), (2, 5));
    assert_eq!(rows[..], all[2..4]);
    assert!(store.runs_page(&caller, 5, 2).await.unwrap().0.is_empty());
}

async fn imports(store: &AnyStore) {
    let (name, one) = (service("imported"), version("1"));
    for release in ["1", "2"] {
        let document = json!({"openapi": "3.0.3", "info": {"version": release}});
        store
            .import_endpoints(&name, &one, &document, "admin")
            .await
            .unwrap();
        let stored = store
            .document(&name, "1", DocumentKind::Endpoints)
            .await
            .unwrap();
        assert_eq!(stored, Some(document));
    }
    let listed = store.services().await.unwrap();
    let imported = listed.iter().find(|s| s.name == "imported").unwrap();
    assert_eq!(imported.team, None);
    let changes = store
        .audit_events(Some(AuditKind::VersionChanged), None, 1)
        .await
        .unwrap();
    assert_eq!(
        (changes[0].actor_type.as_str(), changes[0].actor.as_str()),
        ("account", "admin")
    );
}

/// The history age deletes the failed runs of a live service, whatever the run rules keep; the
/// other runs stay.
async fn old_failures(store: &AnyStore) {
    let token = team_with_token(store, "ageing", 220).await;
    let (caller, provider) = (service("ageing"), service("aged"));
    for name in [&caller, &provider] {
        store.register(name, None, token).await.unwrap();
    }
    for status in ["pass", "warn", "fail", "fail"] {
        let run: NewRun = serde_json::from_value(json!({
            "environment": "dev", "outcome": status,
            "findings": [{"check": "broken_contract", "status": status,
                          "consumer": "ageing", "provider": "aged", "message": "m"}]
        }))
        .unwrap();
        store
            .add_run(&caller, &version("1"), &run, token)
            .await
            .unwrap();
    }
    let failures = async || {
        let found = store.failed_runs(Some(&caller), None, 10).await.unwrap();
        found.len()
    };
    let long_ago = Utc::now() - TimeDelta::days(3650);
    drain(|| store.prune_history(long_ago, 3)).await;
    assert_eq!(failures().await, 2);
    let ahead = Utc::now() + TimeDelta::days(1);
    drain(|| store.prune_history(ahead, 3)).await;
    assert_eq!(failures().await, 0);
    let left = store.runs(&caller, 10).await.unwrap();
    assert_eq!(left.len(), 2, "{left:?}");
    // The summary pointed at a deleted run: the consumer drops out until its next run.
    assert!(store.badge_pairs(&provider).await.unwrap().is_empty());
}

/// Calls a deletion until nothing is left, as the retention pass does.
async fn drain<F: Future<Output = Result<u64, StoreError>>>(mut delete: impl FnMut() -> F) -> u64 {
    let mut total = 0;
    loop {
        let deleted = delete().await.unwrap();
        total += deleted;
        if deleted < 3 {
            return total;
        }
    }
}

async fn deletions(store: &AnyStore) {
    let (caller, provider) = (service("caller"), service("answers"));
    let long_ago = Utc::now() - TimeDelta::days(3650);
    let ahead = Utc::now() + TimeDelta::days(1);
    // Only the limit applies: two runs of each service stay, with the summary of the latest.
    assert!(drain(|| store.prune_runs(long_ago, 2, 3)).await >= 3);
    assert_eq!(store.runs_page(&caller, 0, 10).await.unwrap().1, 2);
    assert_eq!(store.badge_pairs(&provider).await.unwrap().len(), 1);
    // Nothing is old enough yet.
    assert_eq!(drain(|| store.prune_history(long_ago, 3)).await, 0);
    assert!(!store.fault_events(None, None, 5).await.unwrap().is_empty());
    assert!(!store.audit_events(None, None, 5).await.unwrap().is_empty());
    // Everything is: the latest run of a pair goes too.
    assert!(drain(|| store.prune_runs(ahead, 2, 3)).await >= 2);
    assert!(store.runs(&caller, 10).await.unwrap().is_empty());
    assert!(store.badge_pairs(&provider).await.unwrap().is_empty());
    assert!(drain(|| store.prune_history(ahead, 3)).await > 3);
    assert!(store.fault_events(None, None, 5).await.unwrap().is_empty());
    assert!(store.audit_events(None, None, 5).await.unwrap().is_empty());
    assert!(store.failed_runs(None, None, 5).await.unwrap().is_empty());
}
