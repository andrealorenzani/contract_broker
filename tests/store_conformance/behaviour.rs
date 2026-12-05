// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What every engine must do.

use std::time::Duration;

use contract_broker::{
    map,
    model::{Environment, ProviderName, Role, ServiceName, Severity, TeamName, Username, Version},
    store::{
        AccountStore, Actor, AdminStore, AnyStore, DocumentKind, EventKind, HistoryStore, MapStore,
        NewRun, NewSession, Publication, Store, StoreError,
    },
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
    faults_and_outages(store).await;
    accounts(store).await;
}

// covers: REQ-062
async fn teams_and_tokens(store: &AnyStore) -> i64 {
    let red = TeamName::new("red").unwrap();
    let ghost = TeamName::new("ghost").unwrap();
    store.add_team(&red).await.unwrap();
    assert!(matches!(
        store.add_team(&red).await,
        Err(StoreError::Exists(_))
    ));
    assert!(matches!(
        store.grant(&ghost, &service("a")).await,
        Err(StoreError::Unknown("team"))
    ));
    store.grant(&red, &service("shop")).await.unwrap();
    store.grant(&red, &service("shop")).await.unwrap();
    store.grant(&red, &service("old")).await.unwrap();
    assert!(store.remove_grant(&red, &service("old")).await.unwrap());
    assert!(!store.remove_grant(&red, &service("old")).await.unwrap());

    let first = store.add_token(&red, &[1; 32]).await.unwrap();
    assert!(matches!(
        store.add_token(&red, &[2; 32]).await,
        Err(StoreError::Exists(_))
    ));
    let access = store.access(&[1; 32], "shop").await.unwrap().unwrap();
    assert!(access.granted && !access.revoked && access.token_id == first);
    assert!(
        !store
            .access(&[1; 32], "old")
            .await
            .unwrap()
            .unwrap()
            .granted
    );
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
    store.grant(&blue, &service("shop")).await.unwrap();
    store.add_token(&blue, &[4; 32]).await.unwrap();
    store.remove_team(&blue).await.unwrap();
    assert!(matches!(
        store.remove_team(&blue).await,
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
    store.set_alias(&pay, Some(&payments)).await.unwrap();
    // Names are case sensitive: `Shop` is not `shop`.
    store.set_alias(&upper, None).await.unwrap();
    assert!(!store.service_exists(&upper).await.unwrap());
    store
        .publish(
            &upper,
            &version("1"),
            &Publication::Endpoints,
            &json!({}),
            token,
        )
        .await
        .unwrap();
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
            store.set_alias(&upper, Some(taken)).await,
            Err(StoreError::NameTaken(_))
        ));
    }
    assert!(matches!(
        store
            .publish(
                &payments,
                &version("1"),
                &Publication::Endpoints,
                &json!({}),
                token
            )
            .await,
        Err(StoreError::NameTaken(_))
    ));
    assert_eq!(
        store.resolve_name(&payments).await.unwrap(),
        Some(pay.clone())
    );
    assert_eq!(store.resolve_name(&shop).await.unwrap(), Some(shop.clone()));
    assert_eq!(store.resolve_name(&service("nobody")).await.unwrap(), None);
    let moved = service("Money");
    store.set_alias(&pay, Some(&moved)).await.unwrap();
    assert_eq!(store.resolve_name(&payments).await.unwrap(), None);
    // A free alias can be used by another service.
    store.set_alias(&upper, Some(&payments)).await.unwrap();
    store.set_alias(&upper, None).await.unwrap();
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

// covers: REQ-065, REQ-066, REQ-067, REQ-069
async fn faults_and_outages(store: &AnyStore) {
    let (pay, ghost) = (service("pay"), service("ghost"));
    let team = Actor::Team("red".into());
    assert!(matches!(
        store.set_fault(&ghost, &team).await,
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

    store.set_fault(&pay, &Actor::Operator).await.unwrap();
    store.declare_outage(&pay, &team, &affected).await.unwrap();
    let faults = store.faults().await.unwrap();
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].set_by, "team red");
    assert_eq!(store.map_data().await.unwrap().faults, faults);
    let account = Actor::Account("ada".into());
    assert!(store.clear_fault(&pay, &account).await.unwrap());
    assert!(store.faults().await.unwrap().is_empty());
    store.set_fault(&service("shop"), &account).await.unwrap();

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
    assert_eq!(store.services().await.unwrap().len(), 3);
    assert_eq!(store.users().await.unwrap().len(), 2);
    assert_eq!(store.fault_events(None, None, 100).await.unwrap().len(), 4);
    assert_eq!(store.failed_runs(None, None, 100).await.unwrap().len(), 2);
}
