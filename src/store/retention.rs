// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The retention of verification runs and audit history (REQ-189, REQ-190): its settings, kept in
//! the database so that every instance reads the same ones, and the deletion of what they cover.
//! When it runs is decided by [`crate::retention`].

use std::future::Future;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::Result;

/// The settings of retention. Off until an administrator switches it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetentionPolicy {
    /// Nothing is deleted while this is false.
    pub enabled: bool,
    /// A verification run older than this many months is deleted.
    pub run_months: u32,
    /// A run with this many newer runs of the same service is deleted.
    pub run_limit: u32,
    /// An entry of the audit histories older than this many months is deleted, failed runs (the
    /// broken-contract history) included, whatever `run_months` says.
    pub history_months: u32,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            run_months: 6,
            run_limit: 200,
            history_months: 6,
        }
    }
}

/// Deletes what retention covers; only [`crate::retention::pass`] calls the two deletions.
pub trait RetentionStore: Send + Sync {
    /// The settings, the default ones when none were saved.
    fn retention_policy(&self) -> impl Future<Output = Result<RetentionPolicy>> + Send;

    /// Saves the settings.
    fn set_retention_policy(
        &self,
        policy: &RetentionPolicy,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Deletes verification runs received before `before`, and those with `keep` newer runs of
    /// the same service, each with its findings and its latest-run summaries. Returns how many;
    /// while that is `batch` or more there may be others left.
    fn prune_runs(
        &self,
        before: DateTime<Utc>,
        keep: u32,
        batch: u32,
    ) -> impl Future<Output = Result<u64>> + Send;

    /// Deletes entries older than `before` of the outage history, of the broken-contract history
    /// (failed runs of live services, with their findings and summaries, and the archive of those
    /// of removed services) and of the audit history. Returns as [`Self::prune_runs`].
    fn prune_history(
        &self,
        before: DateTime<Utc>,
        batch: u32,
    ) -> impl Future<Output = Result<u64>> + Send;
}
