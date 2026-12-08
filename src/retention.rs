// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The retention pass (REQ-189, REQ-190): at the start of the service and then every hour it
//! deletes what the saved settings cover, in batches, and writes one audit entry when it deleted
//! something. It is safe on several instances: each deletion can be repeated.

use std::time::Duration;

use chrono::{DateTime, Months, Utc};

use crate::store::{
    Actor, AuditEvent, Result, RetentionPolicy, RetentionStore, SecurityStore, StoreError,
};

/// Rows of one deletion.
pub const BATCH: u32 = 1000;
/// Between two passes of a running broker.
pub const INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Between two batches, so that requests are served meanwhile.
const PAUSE: Duration = Duration::from_millis(50);
/// Largest number of months of a limit.
pub const MONTHS_MAX: u32 = 120;
/// Largest number of runs kept per service.
pub const RUNS_MAX: u32 = 10_000;

/// What one pass deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    /// Verification runs.
    pub runs: u64,
    /// Entries of the audit histories.
    pub history: u64,
}

/// Why settings are refused, if they are.
pub fn check(policy: &RetentionPolicy) -> std::result::Result<(), String> {
    for (name, value, most) in [
        ("runMonths", policy.run_months, MONTHS_MAX),
        ("runLimit", policy.run_limit, RUNS_MAX),
        ("historyMonths", policy.history_months, MONTHS_MAX),
    ] {
        if value == 0 || value > most {
            return Err(format!("{name} must be from 1 to {most}"));
        }
    }
    Ok(())
}

/// The moment `months` before `now`.
fn before(now: DateTime<Utc>, months: u32) -> DateTime<Utc> {
    now.checked_sub_months(Months::new(months))
        .unwrap_or_default()
}

/// Deletes what the settings cover at `now`; nothing while retention is off.
pub async fn pass<S: RetentionStore + SecurityStore>(
    store: &S,
    now: DateTime<Utc>,
) -> Result<Pruned> {
    let policy = store.retention_policy().await?;
    if !policy.enabled || check(&policy).is_err() {
        return Ok(Pruned::default());
    }
    let mut pruned = Pruned::default();
    let outcome = delete(store, &policy, now, &mut pruned).await;
    // Entered even when the pass failed half way: what is gone stays named.
    if pruned != Pruned::default() {
        let counts = format!(
            "deleted {} verification runs and {} history entries",
            pruned.runs, pruned.history
        );
        let event = AuditEvent::setting(&Actor::Operator, "retention pass", None, Some(counts));
        store.add_audit(&event).await?;
    }
    outcome.map(|()| pruned)
}

async fn delete<S: RetentionStore>(
    store: &S,
    policy: &RetentionPolicy,
    now: DateTime<Utc>,
    pruned: &mut Pruned,
) -> Result<()> {
    loop {
        let runs = store
            .prune_runs(before(now, policy.run_months), policy.run_limit, BATCH)
            .await?;
        pruned.runs += runs;
        if runs < u64::from(BATCH) {
            break;
        }
        tokio::time::sleep(PAUSE).await;
    }
    loop {
        let entries = store
            .prune_history(before(now, policy.history_months), BATCH)
            .await?;
        pruned.history += entries;
        if entries < u64::from(BATCH) {
            return Ok(());
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// A pass now and one every `every`, for ever. A failure does not stop the broker.
pub async fn repeat<S: RetentionStore + SecurityStore>(store: &S, every: Duration) {
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        match pass(store, Utc::now()).await {
            Ok(Pruned {
                runs: 0,
                history: 0,
            }) => {}
            Ok(Pruned { runs, history }) => {
                tracing::info!(runs, history, "retention deleted old data");
            }
            // Set-up is not finished: nothing to delete yet.
            Err(StoreError::NoDatabase) => {}
            Err(error) => tracing::warn!(%error, "the retention pass failed"),
        }
    }
}

/// The repeated pass of a running service; it stops when this is dropped.
#[derive(Debug)]
#[must_use]
pub struct Running(tokio::task::JoinHandle<()>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Starts [`repeat`] beside the service.
pub fn spawn<S: RetentionStore + SecurityStore + 'static>(store: S) -> Running {
    Running(tokio::spawn(async move { repeat(&store, INTERVAL).await }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Environment, ServiceName, TeamName, Version},
        store::{
            AdminStore, AuditKind, BadgePair, Check, Finding, HistoryStore, MapStore, NewRun,
            Status, Store,
            backend::Backend,
            kv::{KvStore, MemoryBackend},
        },
    };

    fn run_of(consumer: &str, status: Status) -> NewRun {
        NewRun {
            environment: Environment::new("prod").unwrap(),
            outcome: status,
            findings: vec![Finding {
                check: Check::BrokenContract,
                status,
                consumer: Some(consumer.into()),
                provider: Some("orders".into()),
                call: None,
                counterpart_version: None,
                message: "m".into(),
            }],
        }
    }

    async fn memory() -> (crate::store::AnyStore, i64) {
        let store: crate::store::AnyStore = KvStore::new(
            crate::store::kv::AnyKv::Memory(MemoryBackend::default()),
            crate::store::DatabaseInfo {
                engine: crate::model::Engine::Memory,
                host: String::new(),
                port: 0,
                name: None,
                user: String::new(),
            },
        )
        .await
        .unwrap()
        .into();
        let team = TeamName::new("red").unwrap();
        store.add_team(&team).await.unwrap();
        let token = store.add_token(&team, &[1; 32]).await.unwrap();
        for name in ["shop", "billing", "orders"] {
            let name = ServiceName::new(name).unwrap();
            store.register(&name, None, token).await.unwrap();
        }
        (store, token)
    }

    async fn add(store: &crate::store::AnyStore, token: i64, service: &str, status: Status) {
        let name = ServiceName::new(service).unwrap();
        let version = Version::new("1").unwrap();
        store
            .add_run(&name, &version, &run_of(service, status), token)
            .await
            .unwrap();
    }

    fn policy(enabled: bool, run_limit: u32) -> RetentionPolicy {
        RetentionPolicy {
            enabled,
            run_limit,
            ..RetentionPolicy::default()
        }
    }

    async fn count(store: &crate::store::AnyStore, service: &str) -> i64 {
        let name = ServiceName::new(service).unwrap();
        store.runs_page(&name, 0, 1000).await.unwrap().1
    }

    // covers: REQ-189, REQ-190
    #[tokio::test]
    async fn retention_is_off_until_it_is_switched_on() {
        let (store, token) = memory().await;
        assert_eq!(store.retention_policy().await.unwrap(), policy(false, 200));
        add(&store, token, "shop", Status::Pass).await;
        let later = Utc::now().checked_add_months(Months::new(24)).unwrap();
        assert_eq!(pass(&store, later).await.unwrap(), Pruned::default());
        assert_eq!(count(&store, "shop").await, 1);
        assert!(store.audit_events(None, None, 10).await.unwrap().is_empty());
    }

    // covers: REQ-189, REQ-182
    #[tokio::test]
    async fn runs_beyond_the_limit_or_too_old_go_with_their_summary() {
        let (store, token) = memory().await;
        for _ in 0..202 {
            add(&store, token, "shop", Status::Pass).await;
        }
        add(&store, token, "billing", Status::Fail).await;
        store
            .set_retention_policy(&policy(true, 200))
            .await
            .unwrap();
        let pruned = pass(&store, Utc::now()).await.unwrap();
        assert_eq!(pruned.runs, 2);
        assert_eq!(count(&store, "shop").await, 200);
        assert_eq!(count(&store, "billing").await, 1);
        let orders = ServiceName::new("orders").unwrap();
        assert_eq!(store.badge_pairs(&orders).await.unwrap().len(), 2);
        let audit = store
            .audit_events(Some(AuditKind::Setting), None, 10)
            .await
            .unwrap();
        assert_eq!(
            audit[0].new.as_deref(),
            Some("deleted 2 verification runs and 0 history entries")
        );
        // Seven months later every run is too old, the latest one of each pair included.
        let later = Utc::now().checked_add_months(Months::new(7)).unwrap();
        assert_eq!(pass(&store, later).await.unwrap().runs, 201);
        assert_eq!(count(&store, "shop").await, 0);
        assert!(store.badge_pairs(&orders).await.unwrap().is_empty());
        // The next run brings its consumer back.
        add(&store, token, "billing", Status::Fail).await;
        assert_eq!(
            store.badge_pairs(&orders).await.unwrap(),
            [BadgePair {
                consumer: "billing".into(),
                failed: true
            }]
        );
    }

    // covers: REQ-190
    #[tokio::test]
    async fn old_history_entries_of_every_kind_go_and_newer_ones_stay() {
        let (store, token) = memory().await;
        add(&store, token, "orders", Status::Fail).await;
        let orders = ServiceName::new("orders").unwrap();
        let actor = Actor::Account("ada".into());
        store
            .set_fault(&orders, &actor, &crate::model::FaultDetails::default())
            .await
            .unwrap();
        store.declare_outage(&orders, &actor, &[]).await.unwrap();
        // Removing the team archives the failed run.
        let team = TeamName::new("red").unwrap();
        store.remove_team(&team, &actor).await.unwrap();
        store
            .set_retention_policy(&policy(true, 200))
            .await
            .unwrap();
        assert_eq!(pass(&store, Utc::now()).await.unwrap(), Pruned::default());
        assert_eq!(store.fault_events(None, None, 10).await.unwrap().len(), 2);
        assert_eq!(store.failed_runs(None, None, 10).await.unwrap().len(), 1);
        let later = Utc::now().checked_add_months(Months::new(7)).unwrap();
        // Two outage entries, one archived run and the removal of the team.
        assert_eq!(pass(&store, later).await.unwrap().history, 4);
        assert!(store.fault_events(None, None, 10).await.unwrap().is_empty());
        assert!(store.failed_runs(None, None, 10).await.unwrap().is_empty());
        let left = store.audit_events(None, None, 10).await.unwrap();
        assert_eq!(left.len(), 1, "only the entry of the pass: {left:?}");
    }

    #[test]
    fn settings_out_of_range_are_refused() {
        assert_eq!(check(&RetentionPolicy::default()), Ok(()));
        for wrong in [
            RetentionPolicy {
                run_months: 0,
                ..RetentionPolicy::default()
            },
            RetentionPolicy {
                run_limit: RUNS_MAX + 1,
                ..RetentionPolicy::default()
            },
            RetentionPolicy {
                history_months: MONTHS_MAX + 1,
                ..RetentionPolicy::default()
            },
        ] {
            assert!(check(&wrong).is_err(), "{wrong:?}");
        }
    }

    // covers: REQ-189
    #[tokio::test]
    async fn the_pass_repeats_and_a_missing_database_is_quiet() {
        let backend = Backend::disconnected("not set up");
        let repeating = repeat(&backend, Duration::from_millis(1));
        let stopped = tokio::time::timeout(Duration::from_millis(30), repeating).await;
        assert!(stopped.is_err(), "it never ends");
    }
}
