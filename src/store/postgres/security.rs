// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Limits and the audit history in PostgreSQL. Every query is parameterised.

use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, Row};

use super::PgStore;
use crate::{
    store::{AuditEvent, AuditKind, Result, SecurityStore},
    throttle::{Tally, Throttle},
};

pub(super) async fn insert_audit<'e>(
    executor: impl PgExecutor<'e>,
    event: &AuditEvent,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit_events
             (id, at, actor_type, actor, kind, subject, old_value, new_value)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&event.id)
    .bind(event.at.timestamp_micros())
    .bind(&event.actor_type)
    .bind(&event.actor)
    .bind(event.kind.as_str())
    .bind(&event.subject)
    .bind(event.old.as_deref())
    .bind(event.new.as_deref())
    .execute(executor)
    .await?;
    Ok(())
}

impl SecurityStore for PgStore {
    async fn attempt(&self, key: &str, rule: &Throttle, now: DateTime<Utc>) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        // Creates the row, or locks the one that is there until the transaction ends.
        let state: String = sqlx::query_scalar(
            "INSERT INTO limits (name, state, expires_at) VALUES ($1, '', 0)
             ON CONFLICT (name) DO UPDATE SET name = excluded.name
             RETURNING state",
        )
        .bind(key)
        .fetch_one(&mut *tx)
        .await?;
        let mut tally: Tally = serde_json::from_str(&state).unwrap_or_default();
        let allowed = tally.attempt(rule, now);
        if allowed {
            sqlx::query("UPDATE limits SET state = $2, expires_at = $3 WHERE name = $1")
                .bind(key)
                .bind(serde_json::to_string(&tally).unwrap_or_default())
                .bind(tally.expires(rule))
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(allowed)
    }

    async fn forgive_attempt(&self, key: &str, rule: &Throttle) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let state: Option<String> =
            sqlx::query_scalar("SELECT state FROM limits WHERE name = $1 FOR UPDATE")
                .bind(key)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(state) = state {
            let mut tally: Tally = serde_json::from_str(&state).unwrap_or_default();
            tally.forgive(rule);
            sqlx::query("UPDATE limits SET state = $2, expires_at = $3 WHERE name = $1")
                .bind(key)
                .bind(serde_json::to_string(&tally).unwrap_or_default())
                .bind(tally.expires(rule))
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn forget_attempts(&self, key: &str) -> Result<()> {
        sqlx::query("DELETE FROM limits WHERE name = $1")
            .bind(key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn add_audit(&self, event: &AuditEvent) -> Result<()> {
        insert_audit(&self.pool, event).await
    }

    async fn audit_events(
        &self,
        kind: Option<AuditKind>,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<AuditEvent>> {
        sqlx::query(
            "SELECT id, at, actor_type, actor, kind, subject, old_value, new_value
               FROM audit_events
              WHERE ($1::text IS NULL OR kind = $1) AND ($2::text IS NULL OR id < $2)
              ORDER BY id DESC LIMIT $3",
        )
        .bind(kind.map(AuditKind::as_str))
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(AuditEvent {
                id: row.try_get("id")?,
                at: DateTime::from_timestamp_micros(row.try_get("at")?).unwrap_or_default(),
                actor_type: row.try_get("actor_type")?,
                actor: row.try_get("actor")?,
                kind: AuditKind::from_db(&row.try_get::<String, _>("kind")?),
                subject: row.try_get("subject")?,
                old: row.try_get("old_value")?,
                new: row.try_get("new_value")?,
            })
        })
        .collect()
    }

    /// Publications are single transactions, so only attempt records can be left over.
    async fn purge(&self, _min_age: Duration) -> Result<u64> {
        sqlx::query("DELETE FROM limits WHERE expires_at < $1")
            .bind(Utc::now().timestamp_micros())
            .execute(&self.pool)
            .await?;
        Ok(0)
    }
}
