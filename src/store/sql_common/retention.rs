// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `RetentionStore` of the SQL engines with `?` placeholders: deleting old runs and history.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl RetentionStore for SqlStore {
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
        let mut tx = self.begin().await?;
        sqlx::query("DELETE FROM retention").execute(&mut *tx).await?;
        sqlx::query(
            "INSERT INTO retention
                 (id, enabled, run_months, run_limit, history_months, updated_at)
             VALUES (1, ?, ?, ?, ?, ?)",
        )
        .bind(policy.enabled)
        .bind(i64::from(policy.run_months))
        .bind(i64::from(policy.run_limit))
        .bind(i64::from(policy.history_months))
        .bind(now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn prune_runs(&self, before: DateTime<Utc>, keep: u32, batch: u32) -> Result<u64> {
        let mut tx = self.begin().await?;
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT r.id FROM
                 (SELECT id, created_at,
                         ROW_NUMBER() OVER (PARTITION BY service ORDER BY id DESC) AS place
                    FROM verification_runs) AS r
              WHERE r.created_at < ? OR r.place > ?
              ORDER BY r.id LIMIT ?",
        )
        .bind(before.timestamp_micros())
        .bind(i64::from(keep))
        .bind(i64::from(batch))
        .fetch_all(&mut *tx)
        .await?;
        delete_runs(&mut tx, &ids).await?;
        tx.commit().await?;
        Ok(ids.len() as u64)
    }

    async fn prune_history(&self, before: DateTime<Utc>, batch: u32) -> Result<u64> {
        let before = before.timestamp_micros();
        let mut tx = self.begin().await?;
        let failed: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM verification_runs
              WHERE outcome = 'fail' AND created_at < ? ORDER BY id LIMIT ?",
        )
        .bind(before)
        .bind(i64::from(batch))
        .fetch_all(&mut *tx)
        .await?;
        delete_runs(&mut tx, &failed).await?;
        let events: Vec<String> =
            sqlx::query_scalar("SELECT id FROM fault_events WHERE at < ? LIMIT ?")
                .bind(before)
                .bind(i64::from(batch))
                .fetch_all(&mut *tx)
                .await?;
        delete_listed(&mut tx, "DELETE FROM fault_events WHERE id IN (", &events).await?;
        let archived: Vec<i64> =
            sqlx::query_scalar("SELECT run_id FROM broken_archive WHERE created_at < ? LIMIT ?")
                .bind(before)
                .bind(i64::from(batch))
                .fetch_all(&mut *tx)
                .await?;
        delete_listed(
            &mut tx,
            "DELETE FROM broken_archive WHERE run_id IN (",
            &archived,
        )
        .await?;
        let audit: Vec<String> =
            sqlx::query_scalar("SELECT id FROM audit_events WHERE at < ? LIMIT ?")
                .bind(before)
                .bind(i64::from(batch))
                .fetch_all(&mut *tx)
                .await?;
        delete_listed(&mut tx, "DELETE FROM audit_events WHERE id IN (", &audit).await?;
        tx.commit().await?;
        Ok((failed.len() + events.len() + archived.len() + audit.len()) as u64)
    }
}

/// Deletes the runs with their summaries and findings.
async fn delete_runs(tx: &mut Tx, ids: &[i64]) -> Result<()> {
    for statement in [
        "DELETE FROM verification_latest WHERE run_id IN (",
        "DELETE FROM verification_findings WHERE run_id IN (",
        "DELETE FROM verification_runs WHERE id IN (",
    ] {
        delete_listed(tx, statement, ids).await?;
    }
    Ok(())
}

/// Deletes the rows of the listed keys; `statement` ends with `IN (`.
async fn delete_listed<K>(tx: &mut Tx, statement: &'static str, keys: &[K]) -> Result<()>
where
    K: for<'q> sqlx::Encode<'q, Db> + sqlx::Type<Db> + Clone + Send,
{
    if keys.is_empty() {
        return Ok(());
    }
    let mut query = QueryBuilder::<Db>::new(statement);
    let mut list = query.separated(", ");
    for key in keys {
        list.push_bind(key.clone());
    }
    query.push(")");
    query.build().execute(&mut **tx).await?;
    Ok(())
}
