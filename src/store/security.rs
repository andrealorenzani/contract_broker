// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What protects the broker and its data: limits on repeated attempts, the audit history of
//! configuration changes and the removal of data that nothing refers to.

use std::{future::Future, time::Duration};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Actor, Publication, Result};
use crate::throttle::Throttle;

/// Documents of an unfinished publication are removed once they are this old: a younger one
/// may belong to a publication that another instance is making now.
pub const ORPHAN_AGE: Duration = Duration::from_secs(60 * 60);

/// What kind of change an audit entry records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditKind {
    /// A setting, an account, a team or a token.
    Setting,
    /// A service version was published again with another definition.
    VersionChanged,
    /// A team was removed, with its services.
    TeamRemoved,
    /// A service was given to another team.
    ServiceReassigned,
}

impl AuditKind {
    /// Wire and database name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Setting => "setting",
            Self::VersionChanged => "version_changed",
            Self::TeamRemoved => "team_removed",
            Self::ServiceReassigned => "service_reassigned",
        }
    }

    #[cfg(feature = "sql")]
    pub(crate) fn from_db(value: &str) -> Self {
        match value {
            "team_removed" => Self::TeamRemoved,
            "version_changed" => Self::VersionChanged,
            "service_reassigned" => Self::ServiceReassigned,
            _ => Self::Setting,
        }
    }
}

/// One entry of the audit history. It never holds a password, a token or a database address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    /// Time-ordered identifier, also the paging cursor.
    pub id: String,
    /// When.
    pub at: DateTime<Utc>,
    /// `account` or `operator`.
    pub actor_type: String,
    /// Name of the account; empty for the operator.
    pub actor: String,
    /// What kind of change.
    pub kind: AuditKind,
    /// The setting, team or service.
    pub subject: String,
    /// The value before, unless there was none or it is secret.
    pub old: Option<String>,
    /// The value after, unless there is none or it is secret.
    pub new: Option<String>,
}

impl AuditEvent {
    /// The entry of a publication that replaced the definition of a version (REQ-159). The
    /// old and new values are the beginnings of the two digests.
    pub(crate) fn version_changed(
        team: &str,
        token_id: i64,
        service: &str,
        version: &str,
        publication: &Publication,
        old: &str,
        new: &str,
    ) -> Self {
        let what = match publication {
            Publication::Endpoints => "endpoints".to_owned(),
            Publication::Clients => "clients".to_owned(),
            Publication::External(provider) => format!("file for {provider}"),
        };
        let short = |digest: &str| digest.chars().take(12).collect::<String>();
        Self::new(
            &Actor::Team(team.to_owned(), token_id),
            AuditKind::VersionChanged,
            format!("{service} {version} {what}"),
            Some(short(old)),
            Some(short(new)),
        )
    }

    /// A new entry, stamped now.
    pub fn new(
        actor: &Actor,
        kind: AuditKind,
        subject: impl Into<String>,
        old: Option<String>,
        new: Option<String>,
    ) -> Self {
        Self {
            id: uuid::Uuid::now_v7().to_string(),
            at: Utc::now(),
            actor_type: actor.kind().to_owned(),
            actor: actor.name().to_owned(),
            kind,
            subject: subject.into(),
            old,
            new,
        }
    }

    /// An entry about a setting.
    pub fn setting(
        actor: &Actor,
        subject: impl Into<String>,
        old: Option<String>,
        new: Option<String>,
    ) -> Self {
        Self::new(actor, AuditKind::Setting, subject, old, new)
    }
}

/// Limits, audit history and clean-up.
pub trait SecurityStore: Send + Sync {
    /// Counts an attempt for `key` under `rule`, atomically across instances; false when it
    /// is refused.
    fn attempt(
        &self,
        key: &str,
        rule: &Throttle,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool>> + Send;

    /// Takes back the last attempt counted for `key`: see [`crate::throttle::Tally::forgive`].
    fn forgive_attempt(
        &self,
        key: &str,
        rule: &Throttle,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Forgets the attempts of `key`, as after a successful sign-in.
    fn forget_attempts(&self, key: &str) -> impl Future<Output = Result<()>> + Send;

    /// Adds an entry to the audit history; there is no way to change or remove one.
    fn add_audit(&self, event: &AuditEvent) -> impl Future<Output = Result<()>> + Send;

    /// Audit entries, newest first, older than the cursor `before`.
    fn audit_events(
        &self,
        kind: Option<AuditKind>,
        before: Option<&str>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<AuditEvent>>> + Send;

    /// Removes expired attempt records and the documents, older than `min_age`, that no
    /// stored version refers to. Returns how many document parts were removed.
    fn purge(&self, min_age: Duration) -> impl Future<Output = Result<u64>> + Send;
}
