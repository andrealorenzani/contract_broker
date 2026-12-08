// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Retention and the latest-run summaries on the key-value engines (memory, Redis, DynamoDB and
//! Cassandra).
//!
//! - `pairs/<provider>`: for each consumer its latest run against the provider;
//! - `meta/retention`: the settings.
//!
//! Records are removed one at a time with [`KvBackend::delete`], which on Cassandra is itself a
//! lightweight transaction for the records written by one (`runs/*`, `events/*`, `audit`).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{
    Changes, KvBackend, KvStore,
    security::AUDIT,
    store::{META, StoredRun, archive_of, events_of, runs_of},
};
use crate::{
    store::{AuditEvent, FaultEvent, Finding, Result, RetentionPolicy, RetentionStore, Status},
    verification,
};

/// The collection of the summaries.
pub(super) const PAIRS: &str = "pairs";
/// Summaries changed in the step that stores a run: a step holds at most 100 records.
pub(super) const PAIRS_IN_STEP: usize = 90;
const SETTINGS: &str = "retention";
/// Written once the summaries of the runs stored before 1.2.0 are made.
const BACKFILLED: &str = "pairs";

/// The latest run of one consumer against a provider.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Latest {
    pub(super) run: i64,
    pub(super) failed: bool,
}

/// The consumers of one provider.
pub(super) type Pairs = BTreeMap<String, Latest>;

/// The summaries a run changes: for each provider its consumers and whether they failed.
pub(super) fn by_provider(findings: &[Finding]) -> Vec<(String, Vec<(String, bool)>)> {
    let mut providers: BTreeMap<&str, Vec<(String, bool)>> = BTreeMap::new();
    for ((consumer, provider), failed) in verification::pairs(findings) {
        providers
            .entry(provider)
            .or_default()
            .push((consumer.to_owned(), failed));
    }
    providers
        .into_iter()
        .map(|(provider, consumers)| (provider.to_owned(), consumers))
        .collect()
}

/// Takes the run for the consumers whose stored run is older; false when nothing changed.
fn merge(pairs: &mut Pairs, run: i64, consumers: &[(String, bool)]) -> bool {
    let mut changed = false;
    for (consumer, failed) in consumers {
        if pairs.get(consumer).is_none_or(|latest| latest.run < run) {
            let latest = Latest {
                run,
                failed: *failed,
            };
            pairs.insert(consumer.clone(), latest);
            changed = true;
        }
    }
    changed
}

impl<B: KvBackend> KvStore<B> {
    /// Adds to `changes` the summaries of one provider.
    pub(super) async fn pairs_step(
        &self,
        changes: &mut Changes,
        provider: &str,
        run: i64,
        consumers: &[(String, bool)],
    ) -> Result<()> {
        let mut record = self.latest::<Pairs>(PAIRS, provider).await?;
        if merge(&mut record.value, run, consumers) {
            self.replacing(changes, &record).await?;
        }
        Ok(())
    }

    /// The summaries of one provider, in a step of their own.
    pub(super) async fn add_pairs(
        &self,
        provider: &str,
        run: i64,
        consumers: &[(String, bool)],
    ) -> Result<()> {
        self.update::<Pairs, ()>(PAIRS, provider, |pairs| {
            Ok((merge(pairs, run, consumers), ()))
        })
        .await
    }

    /// Removes the summaries that point at a run that is being deleted.
    pub(super) async fn forget_pairs(&self, run: &StoredRun) -> Result<()> {
        for (provider, consumers) in by_provider(&run.findings) {
            self.update::<Pairs, ()>(PAIRS, &provider, |pairs| {
                let before = pairs.len();
                pairs.retain(|consumer, latest| {
                    latest.run != run.id || !consumers.iter().any(|(c, _)| c == consumer)
                });
                Ok((pairs.len() != before, ()))
            })
            .await?;
        }
        Ok(())
    }

    /// Makes the summaries of the runs stored before they were kept; once.
    pub(super) async fn backfill_pairs(&self) -> Result<()> {
        if self.backend.get(META, BACKFILLED).await?.is_some() {
            return Ok(());
        }
        for name in self.all_names().await? {
            for run in self.stored_runs(&name).await? {
                for (provider, consumers) in by_provider(&run.findings) {
                    self.add_pairs(&provider, run.id, &consumers).await?;
                }
            }
        }
        self.backend.create(META, BACKFILLED, b"1".to_vec()).await?;
        Ok(())
    }

    /// Removes one record with the chunks that hold it.
    async fn discard(&self, collection: &str, key: &str) -> Result<()> {
        let blob = match self.backend.get(collection, key).await? {
            Some(item) => Self::blob_of(&item.value)?,
            None => return Ok(()),
        };
        self.backend.delete(collection, key).await?;
        if let Some(blob) = blob {
            self.delete_blob(&blob).await?;
        }
        Ok(())
    }

    /// Deletes one run of a live service with the summaries that point at it.
    async fn discard_run(&self, service: &str, run: &StoredRun) -> Result<()> {
        // The summary first: a stop here leaves the run for the next pass.
        self.forget_pairs(run).await?;
        self.discard(&runs_of(service), &format!("{:020}", run.id))
            .await
    }

    /// Discards the records of a collection that `old` picks; returns how many.
    async fn discard_old<T>(&self, collection: &str, old: impl Fn(&T) -> bool + Send) -> Result<u64>
    where
        T: serde::de::DeserializeOwned + Send,
    {
        let found: Vec<String> = self
            .all::<T>(collection)
            .await?
            .into_iter()
            .filter(|(_, value)| old(value))
            .map(|(key, _)| key)
            .collect();
        for key in &found {
            self.discard(collection, key).await?;
        }
        Ok(found.len() as u64)
    }
}

impl<B: KvBackend> RetentionStore for KvStore<B> {
    async fn retention_policy(&self) -> Result<RetentionPolicy> {
        Ok(self
            .load(META, SETTINGS)
            .await?
            .map(|(policy, ..)| policy)
            .unwrap_or_default())
    }

    async fn set_retention_policy(&self, policy: &RetentionPolicy) -> Result<()> {
        let policy = *policy;
        // A plain `update` needs a default value: the saved one replaces it.
        self.update::<Option<RetentionPolicy>, ()>(META, SETTINGS, move |saved| {
            *saved = Some(policy);
            Ok((true, ()))
        })
        .await
    }

    // Every matching run is deleted at once: reading the runs again for each batch would cost
    // more than the deletions, which are already one statement each.
    async fn prune_runs(&self, before: DateTime<Utc>, keep: u32, _batch: u32) -> Result<u64> {
        let mut deleted = 0;
        for name in self.all_names().await? {
            let mut runs = self.stored_runs(&name).await?;
            runs.sort_by_key(|run| std::cmp::Reverse(run.id));
            let keep = usize::try_from(keep).unwrap_or(usize::MAX);
            for (place, run) in runs.iter().enumerate() {
                if place < keep && run.created >= before {
                    continue;
                }
                self.discard_run(&name, run).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    async fn prune_history(&self, before: DateTime<Utc>, _batch: u32) -> Result<u64> {
        let services: BTreeSet<String> = self.history_of(None).await?.into_iter().collect();
        let mut deleted = 0;
        for name in services {
            for run in self.stored_runs(&name).await? {
                if run.outcome == Status::Fail && run.created < before {
                    self.discard_run(&name, &run).await?;
                    deleted += 1;
                }
            }
            deleted += self
                .discard_old(&events_of(&name), |event: &FaultEvent| event.at < before)
                .await?;
            deleted += self
                .discard_old(&archive_of(&name), |run: &StoredRun| run.created < before)
                .await?;
        }
        deleted += self
            .discard_old(AUDIT, |event: &AuditEvent| event.at < before)
            .await?;
        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Engine, Environment, ServiceName, TeamName, Version},
        store::{AdminStore, Check, DatabaseInfo, NewRun, Store, kv::MemoryBackend},
    };

    // covers: REQ-182
    #[tokio::test]
    async fn the_summaries_of_runs_stored_before_they_were_kept_are_made_once() {
        let info = DatabaseInfo {
            engine: Engine::Memory,
            host: String::new(),
            port: 0,
            name: None,
            user: String::new(),
        };
        let store = KvStore::new(MemoryBackend::default(), info).await.unwrap();
        let team = TeamName::new("red").unwrap();
        store.add_team(&team).await.unwrap();
        let token = store.add_token(&team, &[1; 32]).await.unwrap();
        let shop = ServiceName::new("shop").unwrap();
        store.register(&shop, None, token).await.unwrap();
        // More providers than one step holds.
        let findings = (0..PAIRS_IN_STEP + 3)
            .map(|n| Finding {
                check: Check::BrokenContract,
                status: Status::Fail,
                consumer: Some("shop".into()),
                provider: Some(format!("p{n:03}")),
                call: None,
                counterpart_version: None,
                message: "m".into(),
            })
            .collect();
        let run = NewRun {
            environment: Environment::new("prod").unwrap(),
            outcome: Status::Fail,
            findings,
        };
        let version = Version::new("1").unwrap();
        store.add_run(&shop, &version, &run, token).await.unwrap();
        let last = ServiceName::new(format!("p{:03}", PAIRS_IN_STEP + 2)).unwrap();
        assert!(store.badge_pairs(&last).await.unwrap()[0].failed);
        for provider in store.backend.keys(PAIRS).await.unwrap() {
            store.backend.delete(PAIRS, &provider).await.unwrap();
        }
        store.backfill_pairs().await.unwrap();
        assert!(store.badge_pairs(&last).await.unwrap().is_empty(), "once");
        store.backend.delete(META, BACKFILLED).await.unwrap();
        store.backfill_pairs().await.unwrap();
        assert!(store.badge_pairs(&last).await.unwrap()[0].failed);
    }
}
