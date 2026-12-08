// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The audit history: declarations about faults, which are only ever added, and the failed
//! verification runs, which are read where they are stored (nothing is copied).

use std::{fmt, future::Future};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Finding, Result};
use crate::{
    map::AffectedComponent,
    model::{ServiceName, Severity},
};

/// Entries returned when no limit is given.
pub const HISTORY_DEFAULT: i64 = 100;
/// Most entries of one answer.
pub const HISTORY_MAX: i64 = 500;

/// The failed runs of two sources as one page: newest first, one entry per identifier.
#[cfg(feature = "sql")]
pub(crate) fn merge_runs(
    mut runs: Vec<FailedRun>,
    more: Vec<FailedRun>,
    limit: i64,
) -> Vec<FailedRun> {
    runs.extend(more);
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    runs.dedup_by_key(|run| run.id);
    runs.truncate(usize::try_from(limit).unwrap_or(0));
    runs
}

/// Who changed a faulty mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    /// A team, with the identifier of its token: the change is refused unless that team owns
    /// the service.
    Team(String, i64),
    /// A signed-in account.
    Account(String),
    /// The command line.
    Operator,
}

impl Actor {
    /// `team`, `account` or `operator`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Team(..) => "team",
            Self::Account(_) => "account",
            Self::Operator => "operator",
        }
    }

    /// The token a team acts with.
    pub fn token(&self) -> Option<i64> {
        match self {
            Self::Team(_, token) => Some(*token),
            _ => None,
        }
    }

    /// The name of the team or account; empty for the operator.
    pub fn name(&self) -> &str {
        match self {
            Self::Team(name, _) | Self::Account(name) => name,
            Self::Operator => "",
        }
    }
}

/// The words of the faulty mark: `team <name>`, `account <name>` or `operator`.
impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Operator => f.write_str("operator"),
            other => write!(f, "{} {}", other.kind(), other.name()),
        }
    }
}

/// What happened to a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EventKind {
    /// The faulty mark was set.
    Set,
    /// The faulty mark was removed.
    Clear,
    /// An outage was declared.
    Outage,
}

impl EventKind {
    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Set => "set",
            Self::Clear => "clear",
            Self::Outage => "outage",
        }
    }

    #[cfg(feature = "sql")]
    pub(crate) fn from_db(value: &str) -> Self {
        match value {
            "set" => Self::Set,
            "clear" => Self::Clear,
            _ => Self::Outage,
        }
    }
}

/// One entry of the outage history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaultEvent {
    /// Time-ordered identifier, also the paging cursor.
    pub id: String,
    /// The service.
    pub service: String,
    /// What happened.
    pub kind: EventKind,
    /// `team`, `account` or `operator`.
    pub actor_type: String,
    /// Name of the team or account.
    pub actor: String,
    /// When.
    pub at: DateTime<Utc>,
    /// Worst severity of an outage that affects something.
    pub severity: Option<Severity>,
    /// The answer given to an outage declaration.
    pub affected: Option<Vec<AffectedComponent>>,
}

impl FaultEvent {
    /// A new entry, stamped now.
    pub fn new(
        service: &str,
        kind: EventKind,
        actor: &Actor,
        affected: Option<Vec<AffectedComponent>>,
    ) -> Self {
        Self {
            id: uuid::Uuid::now_v7().to_string(),
            service: service.to_owned(),
            kind,
            actor_type: actor.kind().to_owned(),
            actor: actor.name().to_owned(),
            at: Utc::now(),
            severity: affected
                .iter()
                .flatten()
                .map(|component| component.severity)
                .max(),
            affected,
        }
    }
}

/// A verification run that failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedRun {
    /// Identifier, also the paging cursor.
    pub id: i64,
    /// Verified service.
    pub service: String,
    /// Its version.
    pub version: String,
    /// Environment that was checked.
    pub environment: String,
    /// When the broker received it.
    pub created_at: DateTime<Utc>,
    /// The findings that failed, with their consumer and provider.
    pub findings: Vec<Finding>,
}

/// The two histories. There is no way to change an entry, and only retention removes one.
pub trait HistoryStore: Send + Sync {
    /// Fault and outage events, newest first, older than the cursor `before`.
    fn fault_events(
        &self,
        service: Option<&ServiceName>,
        before: Option<&str>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<FaultEvent>>> + Send;

    /// Failed verification runs, newest first, with an identifier below `before`.
    fn failed_runs(
        &self,
        service: Option<&ServiceName>,
        before: Option<i64>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<FailedRun>>> + Send;
}
