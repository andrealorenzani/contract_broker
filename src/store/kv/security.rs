// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Limits, the audit history and the removal of unused chunks on the key-value engines.
//!
//! - `limits/<key>`: one attempt record per key, changed by compare-and-set;
//! - `audit/<id>`: one audit entry each, named by a time-ordered identifier.

use std::{collections::HashSet, time::Duration};

use chrono::{DateTime, Utc};

use super::{
    Action, BLOBS, Blob, Changes, KvBackend, KvStore, Op,
    retention::PAIRS,
    store::{ARCHIVED, META, SERVICES, Service},
};
use crate::{
    store::{AuditEvent, AuditKind, Result, SecurityStore},
    throttle::{Tally, Throttle},
};

pub(super) const AUDIT: &str = "audit";
const LIMITS: &str = "limits";

/// When a chunk was written: its identifier is a UUID of version 7.
fn written_at(chunk: &str) -> Option<Duration> {
    let id = chunk.split('#').next()?;
    let (seconds, nanos) = uuid::Uuid::parse_str(id).ok()?.get_timestamp()?.to_unix();
    Some(Duration::new(seconds, nanos))
}

fn old_enough(chunk: &str, min_age: Duration) -> bool {
    let now = Utc::now().timestamp_millis().unsigned_abs();
    written_at(chunk).is_some_and(|at| Duration::from_millis(now).saturating_sub(at) >= min_age)
}

impl<B: KvBackend> KvStore<B> {
    /// Adds to `changes` the writing of an audit entry.
    pub(super) async fn audit_step(&self, changes: &mut Changes, event: &AuditEvent) -> Result<()> {
        let (record, blob) = self.pack(event).await?;
        changes
            .ops
            .push(Op::new(AUDIT, &event.id, Action::Put(record)));
        changes.written.extend(blob);
        Ok(())
    }

    /// Notes the chunks that hold the records of a collection.
    async fn note_chunks(&self, collection: &str, used: &mut HashSet<String>) -> Result<()> {
        for (_, record) in self.backend.list(collection).await? {
            used.extend(Self::blob_of(&record)?.map(|blob| blob.id));
        }
        Ok(())
    }

    /// The identifiers of every chunked value that a stored record refers to.
    async fn used_blobs(&self) -> Result<HashSet<String>> {
        let mut used = HashSet::new();
        for collection in [META, SERVICES, "faults", AUDIT, LIMITS, PAIRS] {
            self.note_chunks(collection, &mut used).await?;
        }
        // Every name, also of services being removed or already removed.
        let mut names = self.all_names().await?;
        names.extend(
            self.read::<std::collections::BTreeSet<String>>(META, ARCHIVED)
                .await?,
        );
        for name in names {
            for family in ["events", "runs", "archive", "publications"] {
                self.note_chunks(&format!("{family}/{name}"), &mut used)
                    .await?;
            }
        }
        for (name, _) in self.backend.list(SERVICES).await? {
            let record: Service = self.read(SERVICES, &name).await?;
            for version in record.versions {
                let documents = version.endpoints.iter().chain(&version.clients);
                used.extend(
                    documents
                        .chain(version.externals.values())
                        .map(|blob: &Blob| blob.id.clone()),
                );
            }
        }
        Ok(used)
    }

    /// Removes the chunks, older than `min_age`, that nothing refers to.
    async fn remove_orphans(&self, min_age: Duration) -> Result<u64> {
        // Listed before the references are read: a chunk that is old, listed and then not
        // referred to can no more become used.
        let candidates: Vec<String> = self
            .backend
            .keys(BLOBS)
            .await?
            .into_iter()
            .filter(|key| old_enough(key, min_age))
            .collect();
        if candidates.is_empty() {
            return Ok(0);
        }
        let used = self.used_blobs().await?;
        let mut removed = 0;
        for key in candidates {
            let id = key.split('#').next().unwrap_or_default();
            if !used.contains(id) {
                self.backend.delete(BLOBS, &key).await?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

impl<B: KvBackend> SecurityStore for KvStore<B> {
    async fn attempt(&self, key: &str, rule: &Throttle, now: DateTime<Utc>) -> Result<bool> {
        self.update::<Tally, bool>(LIMITS, key, |tally| {
            let allowed = tally.attempt(rule, now);
            Ok((allowed, allowed))
        })
        .await
    }

    async fn forgive_attempt(&self, key: &str, rule: &Throttle) -> Result<()> {
        self.update::<Tally, ()>(LIMITS, key, |tally| {
            let before = tally.clone();
            tally.forgive(rule);
            Ok((*tally != before, ()))
        })
        .await
    }

    async fn forget_attempts(&self, key: &str) -> Result<()> {
        // Emptied, not deleted: on Cassandra a plain delete may be ordered before the
        // conditional writes of the record.
        self.update::<Tally, ()>(LIMITS, key, |tally| {
            let changed = *tally != Tally::default();
            *tally = Tally::default();
            Ok((changed, ()))
        })
        .await
    }

    async fn add_audit(&self, event: &AuditEvent) -> Result<()> {
        let mut changes = Changes::default();
        self.audit_step(&mut changes, event).await?;
        // A write to a new key has no condition: it can only meet a busy engine.
        for attempt in 0..super::ATTEMPTS {
            if self.backend.transact(changes.ops.clone()).await? {
                return Ok(());
            }
            self.pause(attempt).await;
        }
        Err(Self::contended())
    }

    async fn audit_events(
        &self,
        kind: Option<AuditKind>,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<AuditEvent>> {
        let mut found = Vec::new();
        for (key, record) in self.backend.list(AUDIT).await? {
            if before.is_some_and(|before| key.as_str() >= before) {
                continue;
            }
            if let Some(event) = self.unpack::<AuditEvent>(&record).await?
                && kind.is_none_or(|kind| event.kind == kind)
            {
                found.push(event);
            }
        }
        found.sort_by(|a, b| b.id.cmp(&a.id));
        found.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(found)
    }

    async fn purge(&self, min_age: Duration) -> Result<u64> {
        let now = Utc::now();
        for key in self.backend.keys(LIMITS).await? {
            if self.read::<Tally>(LIMITS, &key).await?.expired(now) {
                self.backend.delete(LIMITS, &key).await?;
            }
        }
        self.remove_orphans(min_age).await
    }
}
