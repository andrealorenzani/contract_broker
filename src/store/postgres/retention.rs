// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Retention in PostgreSQL. Every query is parameterised.

use chrono::{DateTime, Utc};
use sqlx::Row;

use super::PgStore;
use crate::store::{Result, RetentionPolicy, RetentionStore};

/// Deletes the runs with their summaries; the findings go with them.
async fn delete_runs(tx: &mut sqlx::PgConnection, ids: &[i64]) -> Result<()> {
    for statement in [
        "DELETE FROM verification_latest WHERE run_id = ANY($1)",
        "DELETE FROM verification_runs WHERE id = ANY($1)",
    ] {
        sqlx::query(statement).bind(ids).execute(&mut *tx).await?;
    }
    Ok(())
}

impl RetentionStore for PgStore {
    async fn retention_policy(&self) -> Result<RetentionPolicy> {
        let row = sqlx::query(
            "SELECT enabled, run_months, run_limit, history_months FROM retention WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(RetentionPolicy::default());
        };
        let number = |column: &str| -> Result<u32> {
            Ok(u32::try_from(row.try_get::<i64, _>(column)?).unwrap_or(u32::MAX))
        };
        Ok(RetentionPolicy {
            enabled: row.try_get("enabled")?,
            run_months: number("run_months")?,
            run_limit: number("run_limit")?,
            history_months: number("history_months")?,
        })
    }

    async fn set_retention_policy(&self, policy: &RetentionPolicy) -> Result<()> {
        sqlx::query(
            "INSERT INTO retention (id, enabled, run_months, run_limit, history_months)
             VALUES (1, $1, $2, $3, $4)
             ON CONFLICT (id) DO UPDATE
             SET enabled = EXCLUDED.enabled, run_months = EXCLUDED.run_months,
                 run_limit = EXCLUDED.run_limit, history_months = EXCLUDED.history_months,
                 updated_at = now()",
        )
        .bind(policy.enabled)
        .bind(i64::from(policy.run_months))
        .bind(i64::from(policy.run_limit))
        .bind(i64::from(policy.history_months))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn prune_runs(&self, before: DateTime<Utc>, keep: u32, batch: u32) -> Result<u64> {
        let mut tx = self.pool.begin().await?;
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT r.id FROM
                 (SELECT id, created_at,
                         ROW_NUMBER() OVER (PARTITION BY service ORDER BY id DESC) AS place
                    FROM verification_runs) AS r
              WHERE r.created_at < $1 OR r.place > $2
              ORDER BY r.id LIMIT $3",
        )
        .bind(before)
        .bind(i64::from(keep))
        .bind(i64::from(batch))
        .fetch_all(&mut *tx)
        .await?;
        delete_runs(&mut tx, &ids).await?;
        tx.commit().await?;
        Ok(ids.len() as u64)
    }

    async fn prune_history(&self, before: DateTime<Utc>, batch: u32) -> Result<u64> {
        let batch = i64::from(batch);
        let mut tx = self.pool.begin().await?;
        let failed: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM verification_runs
              WHERE outcome = 'fail' AND created_at < $1 ORDER BY id LIMIT $2",
        )
        .bind(before)
        .bind(batch)
        .fetch_all(&mut *tx)
        .await?;
        delete_runs(&mut tx, &failed).await?;
        tx.commit().await?;
        let mut deleted = failed.len() as u64;
        for statement in [
            "DELETE FROM fault_events WHERE id IN
                 (SELECT id FROM fault_events WHERE at < $1 LIMIT $2)",
            "DELETE FROM broken_archive WHERE run_id IN
                 (SELECT run_id FROM broken_archive WHERE created_at < $1 LIMIT $2)",
        ] {
            let done = sqlx::query(statement)
                .bind(before)
                .bind(batch)
                .execute(&self.pool)
                .await?;
            deleted += done.rows_affected();
        }
        // The audit history counts in microseconds.
        let done = sqlx::query(
            "DELETE FROM audit_events WHERE id IN
                 (SELECT id FROM audit_events WHERE at < $1 LIMIT $2)",
        )
        .bind(before.timestamp_micros())
        .bind(batch)
        .execute(&self.pool)
        .await?;
        Ok(deleted + done.rows_affected())
    }
}
