// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::*;
use crate::{
    model::{Engine, FaultDetails, ServiceName, TeamName, Version},
    store::{
        Actor, AdminStore, DocumentKind, HistoryStore, MapStore, NewRun, Publication,
        SecurityStore, Store,
    },
};

async fn store() -> KvStore<MemoryBackend> {
    let info = DatabaseInfo {
        engine: Engine::Memory,
        host: String::new(),
        port: 0,
        name: None,
        user: String::new(),
    };
    KvStore::new(MemoryBackend::default(), info).await.unwrap()
}

async fn chunks(store: &KvStore<MemoryBackend>) -> usize {
    store.backend.list(BLOBS).await.unwrap().len()
}

// covers: REQ-062
#[tokio::test]
async fn large_records_are_split_reassembled_and_cleaned_up() {
    let store = store().await;
    for size in [CHUNK - 10, CHUNK, 2 * CHUNK + 5] {
        let text = "x".repeat(size);
        let wanted = text.clone();
        store
            .update::<String, ()>("c", "k", |value| {
                value.clone_from(&wanted);
                Ok((true, ()))
            })
            .await
            .unwrap();
        assert_eq!(store.read::<String>("c", "k").await.unwrap(), text);
        // The chunks of the replaced value are removed.
        let expected = if size + 2 < CHUNK {
            0
        } else {
            (size + 2).div_ceil(CHUNK)
        };
        assert_eq!(chunks(&store).await, expected, "{size}");
    }
    assert_eq!(store.all::<String>("c").await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_replacement_needs_the_version_it_read() {
    let store = store().await;
    let backend = &store.backend;
    assert!(backend.create("c", "k", b"a".to_vec()).await.unwrap());
    assert!(!backend.create("c", "k", b"b".to_vec()).await.unwrap());
    assert!(backend.replace("c", "k", 1, b"c".to_vec()).await.unwrap());
    assert!(!backend.replace("c", "k", 1, b"d".to_vec()).await.unwrap());
    assert!(!backend.replace("c", "no", 1, b"d".to_vec()).await.unwrap());
    let item = backend.get("c", "k").await.unwrap().unwrap();
    assert_eq!((item.value, item.version), (b"c".to_vec(), 2));
    // A refused change writes nothing.
    let refused = store
        .update::<String, ()>("c", "other", |_| Err(StoreError::LastAdmin))
        .await;
    assert!(matches!(refused, Err(StoreError::LastAdmin)));
    assert_eq!(backend.get("c", "other").await.unwrap(), None);
    // A record whose chunks are missing is an error, not an empty value.
    backend
        .put("c", "torn", br#"b{"id":"gone","chunks":1}"#.to_vec())
        .await
        .unwrap();
    assert!(store.read::<String>("c", "torn").await.is_err());
}

// covers: REQ-072
#[tokio::test]
async fn grants_of_earlier_releases_become_ownership_once() {
    let store = store().await;
    // The records as an earlier release wrote them: grants, and services without a team.
    let names = serde_json::json!({
        "shared": {"alias": null, "created": "2026-01-01T00:00:00Z"},
        "nobody": {"alias": null, "created": "2026-01-01T00:00:00Z"},
    });
    let teams = serde_json::json!({"last_token": 0, "teams": {
        "blue": {"removed": false, "grants": ["shared", "unpublished"], "tokens": []},
        "red": {"removed": false, "grants": ["shared"], "tokens": []},
    }});
    for (key, old) in [("names", names), ("teams", teams)] {
        store
            .update::<serde_json::Value, ()>("meta", key, |value| {
                *value = old.clone();
                Ok((true, ()))
            })
            .await
            .unwrap();
    }
    for _ in 0..2 {
        store.adopt_grants().await.unwrap();
        let services = crate::store::Store::services(&store).await.unwrap();
        let owners: Vec<_> = services
            .iter()
            .map(|s| (s.name.as_str(), s.team.as_deref()))
            .collect();
        assert_eq!(owners, [("nobody", None), ("shared", Some("blue"))]);
    }
    let kept: serde_json::Value = store.read("meta", "teams").await.unwrap();
    assert!(!kept.to_string().contains("grants"), "{kept}");
}

/// Memory records that refuse every change after a number of them, as a stopped broker would.
#[derive(Clone, Default)]
struct Stopping {
    records: Arc<MemoryBackend>,
    left: Arc<AtomicUsize>,
}

impl Stopping {
    fn change(&self) -> Result<()> {
        let spent = self
            .left
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            });
        spent
            .map(drop)
            .map_err(|_| StoreError::Backend("stopped".into()))
    }
}

impl KvBackend for Stopping {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        self.records.get(collection, key).await
    }
    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        self.change()?;
        self.records.put(collection, key, value).await
    }
    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        self.change()?;
        self.records.create(collection, key, value).await
    }
    async fn replace(&self, collection: &str, key: &str, at: u64, value: Vec<u8>) -> Result<bool> {
        self.change()?;
        self.records.replace(collection, key, at, value).await
    }
    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        self.change()?;
        self.records.delete(collection, key).await
    }
    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        self.records.list(collection).await
    }
    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        self.records.keys(collection).await
    }
    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        self.change()?;
        self.records.transact(ops).await
    }
}

async fn restarted(backend: &Stopping) -> KvStore<Stopping> {
    backend.left.store(usize::MAX, Ordering::SeqCst);
    let info = store().await.info.clone();
    KvStore::new(backend.clone(), info).await.unwrap()
}

/// Two teams; `red` owns `billing` with a definition, a failed run and a fault.
async fn owned_service(backend: &Stopping) -> (KvStore<Stopping>, i64) {
    let store = restarted(backend).await;
    let mut tokens = Vec::new();
    for (team, hash) in [("red", [1; 32]), ("blue", [2; 32])] {
        let team = TeamName::new(team).unwrap();
        store.add_team(&team).await.unwrap();
        tokens.push(store.add_token(&team, &hash).await.unwrap());
    }
    let (red, billing) = (tokens[0], ServiceName::new("billing").unwrap());
    let v1 = Version::new("1").unwrap();
    store.register(&billing, None, red).await.unwrap();
    let document = serde_json::json!({"openapi": "3.0.3"});
    store
        .publish(&billing, &v1, &Publication::Endpoints, &document, red)
        .await
        .unwrap();
    let run: NewRun = serde_json::from_value(serde_json::json!(
        {"environment": "prod", "outcome": "fail", "findings": []}
    ))
    .unwrap();
    store.add_run(&billing, &v1, &run, red).await.unwrap();
    store
        .set_fault(&billing, &Actor::Operator, &FaultDetails::default())
        .await
        .unwrap();
    (store, red)
}

// covers: REQ-081
#[tokio::test]
async fn a_removal_stopped_at_any_step_is_finished_by_the_next_start() {
    let red = TeamName::new("red").unwrap();
    let billing = ServiceName::new("billing").unwrap();
    for steps in 1.. {
        let backend = Stopping::default();
        let (store, _) = owned_service(&backend).await;
        backend.left.store(steps, Ordering::SeqCst);
        let whole = store.remove_team(&red, &Actor::Operator).await.is_ok();
        let store = restarted(&backend).await;
        assert!(!store.service_exists(&billing).await.unwrap(), "{steps}");
        assert!(
            store.versions(&billing).await.unwrap().is_empty(),
            "{steps}"
        );
        assert!(store.faults().await.unwrap().is_empty(), "{steps}");
        assert!(
            store.runs(&billing, 10).await.unwrap().is_empty(),
            "{steps}"
        );
        let archived = store.failed_runs(None, None, 10).await.unwrap();
        assert_eq!(archived.len(), 1, "{steps}");
        assert!(store.backend.list(BLOBS).await.unwrap().is_empty() || !whole);
        assert_eq!(store.fault_events(None, None, 10).await.unwrap().len(), 1);
        if whole {
            assert!(steps > 5, "{steps}");
            break;
        }
    }
}

/// What another request does between the reads of a write and its transaction.
#[derive(Clone, Copy, Debug)]
enum Meanwhile {
    Revocation,
    Reassignment,
    Removal,
    Clearing,
}

/// Memory records where another request slips in before the next transaction.
#[derive(Clone, Default)]
struct Racing {
    records: Stopping,
    next: Arc<std::sync::Mutex<Option<Meanwhile>>>,
}

impl Racing {
    async fn slip_in(&self) {
        let Some(change) = self.next.lock().unwrap().take() else {
            return;
        };
        let other = restarted(&self.records).await;
        let (red, blue) = (TeamName::new("red"), TeamName::new("blue"));
        let billing = ServiceName::new("billing").unwrap();
        match change {
            Meanwhile::Revocation => {
                assert!(other.revoke_team_token(&red.unwrap()).await.unwrap());
            }
            Meanwhile::Reassignment => {
                let to = blue.unwrap();
                other
                    .assign_service(&billing, &to, &Actor::Operator)
                    .await
                    .unwrap();
            }
            Meanwhile::Removal => other
                .remove_team(&red.unwrap(), &Actor::Operator)
                .await
                .unwrap(),
            Meanwhile::Clearing => {
                let cleared = other.clear_fault(&billing, &Actor::Operator).await;
                assert!(cleared.unwrap());
            }
        }
    }
}

impl KvBackend for Racing {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        self.records.get(collection, key).await
    }
    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        self.records.put(collection, key, value).await
    }
    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        self.records.create(collection, key, value).await
    }
    async fn replace(&self, collection: &str, key: &str, at: u64, value: Vec<u8>) -> Result<bool> {
        self.records.replace(collection, key, at, value).await
    }
    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        self.records.delete(collection, key).await
    }
    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        self.records.list(collection).await
    }
    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        self.records.keys(collection).await
    }
    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        self.slip_in().await;
        self.records.transact(ops).await
    }
}

/// `owned_service` seen through a backend that can be interrupted.
async fn raced() -> (Racing, KvStore<Racing>, i64) {
    let backend = Racing::default();
    let (_, red) = owned_service(&backend.records).await;
    let info = store().await.info.clone();
    let store = KvStore::new(backend.clone(), info).await.unwrap();
    (backend, store, red)
}

// covers: REQ-031, REQ-081, REQ-082
#[tokio::test]
async fn a_change_between_the_check_and_the_write_leaves_nothing_of_the_write() {
    let billing = ServiceName::new("billing").unwrap();
    let (v1, v2) = (Version::new("1").unwrap(), Version::new("2").unwrap());
    let prod = crate::model::Environment::new("prod").unwrap();
    let alias = ServiceName::new("Bills").unwrap();
    let document = serde_json::json!({"openapi": "3.0.3"});
    let run: NewRun = serde_json::from_value(serde_json::json!(
        {"environment": "prod", "outcome": "fail", "findings": []}
    ))
    .unwrap();
    for change in [
        Meanwhile::Revocation,
        Meanwhile::Reassignment,
        Meanwhile::Removal,
    ] {
        for write in 0..8 {
            let (backend, store, red) = raced().await;
            let actor = Actor::Team("red".into(), red);
            let blobs = store.backend.list(BLOBS).await.unwrap().len();
            *backend.next.lock().unwrap() = Some(change);
            let outcome =
                match write {
                    0 => {
                        let kind = Publication::Endpoints;
                        store.publish(&billing, &v2, &kind, &document, red).await
                    }
                    1 => store.deploy(&billing, &prod, &v1, red).await,
                    2 => store.add_run(&billing, &v1, &run, red).await.map(drop),
                    3 => store.set_alias(&billing, Some(&alias), Some(red)).await,
                    4 => {
                        store
                            .set_fault(&billing, &actor, &FaultDetails::default())
                            .await
                    }
                    5 => store.declare_outage(&billing, &actor, &[]).await,
                    6 => store.clear_fault(&billing, &actor).await.map(drop),
                    _ => store
                        .register(&billing, Some(&alias), red)
                        .await
                        .and_then(|done| match done {
                            crate::store::Registration::OtherTeam => Err(StoreError::NotOwner),
                            _ => Ok(()),
                        }),
                };
            let case = format!("{change:?} {write}: {outcome:?}");
            match change {
                Meanwhile::Reassignment => {
                    assert!(matches!(outcome, Err(StoreError::NotOwner)), "{case}");
                }
                _ => assert!(
                    matches!(outcome, Err(StoreError::Unknown("token"))),
                    "{case}"
                ),
            }
            let removed = matches!(change, Meanwhile::Removal);
            let kept = usize::from(!removed);
            assert_eq!(
                store.versions(&billing).await.unwrap().len(),
                kept,
                "{case}"
            );
            assert!(
                store.deployments(&billing).await.unwrap().is_empty(),
                "{case}"
            );
            assert_eq!(
                store.runs(&billing, 10).await.unwrap().len(),
                kept,
                "{case}"
            );
            assert_eq!(store.faults().await.unwrap().len(), kept, "{case}");
            assert_eq!(store.resolve_name(&alias).await.unwrap(), None, "{case}");
            let events = store.fault_events(None, None, 10).await.unwrap();
            assert_eq!(events.len(), 1, "{case}");
            let left = store.backend.list(BLOBS).await.unwrap().len();
            assert_eq!(left, if removed { 0 } else { blobs }, "{case}");
        }
    }
}

// covers: REQ-069, REQ-081, REQ-082
#[tokio::test]
async fn concurrent_changes_of_one_mark_or_team_are_decided_once() {
    let billing = ServiceName::new("billing").unwrap();
    let (backend, store, _) = raced().await;
    *backend.next.lock().unwrap() = Some(Meanwhile::Clearing);
    assert!(!store.clear_fault(&billing, &Actor::Operator).await.unwrap());
    assert_eq!(
        store.fault_events(None, None, 10).await.unwrap().len(),
        2,
        "one set, one clearing"
    );
    // The target team is removed while a service is being given to it.
    let (backend, store, _) = raced().await;
    *backend.next.lock().unwrap() = Some(Meanwhile::Removal);
    let to = TeamName::new("red").unwrap();
    let given = store.assign_service(&billing, &to, &Actor::Operator).await;
    assert!(
        matches!(given, Err(StoreError::Unknown("team"))),
        "{given:?}"
    );
    assert!(!store.service_exists(&billing).await.unwrap());
}

// covers: REQ-082
#[tokio::test]
async fn a_reassignment_that_is_stopped_changes_nothing() {
    let backend = Stopping::default();
    let (store, red) = owned_service(&backend).await;
    let billing = ServiceName::new("billing").unwrap();
    let blue = TeamName::new("blue").unwrap();
    backend.left.store(0, Ordering::SeqCst);
    assert!(
        store
            .assign_service(&billing, &blue, &Actor::Operator)
            .await
            .is_err()
    );
    backend.left.store(usize::MAX, Ordering::SeqCst);
    store.set_alias(&billing, None, Some(red)).await.unwrap();
    store
        .assign_service(&billing, &blue, &Actor::Operator)
        .await
        .unwrap();
    let services = store.services().await.unwrap();
    assert_eq!(services[0].team.as_deref(), Some("blue"));
}

// covers: REQ-087
#[tokio::test]
async fn only_the_chunks_that_nothing_refers_to_are_removed() {
    let store = store().await;
    // A publication that failed after its document was written, and a record in chunks.
    let orphan = store.write_blob(&vec![b'x'; CHUNK + 1]).await.unwrap();
    let other = store.write_blob(b"unused").await.unwrap();
    let (record, blob) = store.pack(&"y".repeat(CHUNK)).await.unwrap();
    store.backend.put("meta", "large", record).await.unwrap();
    let service = ServiceName::new("billing").unwrap();
    let team = TeamName::new("red").unwrap();
    store.add_team(&team).await.unwrap();
    let token = store.add_token(&team, &[1; 32]).await.unwrap();
    store.register(&service, None, token).await.unwrap();
    let version = Version::new("1").unwrap();
    let document = serde_json::json!({"info": {"title": "z".repeat(CHUNK)}});
    store
        .publish(
            &service,
            &version,
            &Publication::Endpoints,
            &document,
            token,
        )
        .await
        .unwrap();
    // The unused blob stands for the one a stop left.
    let before = store.backend.keys(BLOBS).await.unwrap().len();
    // Young chunks may belong to a publication that is being made.
    assert_eq!(store.purge(Duration::from_secs(3600)).await.unwrap(), 0);
    let removed = store.purge(Duration::ZERO).await.unwrap();
    assert_eq!(
        removed,
        u64::try_from(orphan.chunks + other.chunks).unwrap()
    );
    let after = store.backend.keys(BLOBS).await.unwrap();
    assert_eq!(after.len(), before - orphan.chunks - other.chunks);
    assert!(store.read_blob(&blob.unwrap()).await.unwrap().is_some());
    assert_eq!(
        store
            .document(&service, "1", DocumentKind::Endpoints)
            .await
            .unwrap(),
        Some(document)
    );
}

// covers: REQ-159
#[tokio::test]
async fn a_definition_stored_without_a_digest_is_compared_once() {
    let backend = Stopping::default();
    let (store, red) = owned_service(&backend).await;
    let billing = ServiceName::new("billing").unwrap();
    let v1 = Version::new("1").unwrap();
    fn strip(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("endpoints_sha256");
                map.values_mut().for_each(strip);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    // As a record written before the digests were kept.
    let forget = async || {
        store
            .update("services", "billing", |record: &mut serde_json::Value| {
                assert!(record.to_string().contains("endpoints_sha256"), "{record}");
                strip(record);
                Ok((true, ()))
            })
            .await
            .unwrap();
    };
    let count = async || {
        let kind = Some(crate::store::AuditKind::VersionChanged);
        store.audit_events(kind, None, 10).await.unwrap().len()
    };
    for (document, recorded) in [
        (serde_json::json!({"openapi": "3.0.3"}), 0),
        (serde_json::json!({"openapi": "3.1.0"}), 1),
    ] {
        forget().await;
        store
            .publish(&billing, &v1, &Publication::Endpoints, &document, red)
            .await
            .unwrap();
        assert_eq!(count().await, recorded);
    }
}
