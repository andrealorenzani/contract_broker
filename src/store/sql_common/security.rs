// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `SecurityStore` of the SQL engines with `?` placeholders: sign-in limits and the audit history.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl SecurityStore for SqlStore {
    async fn attempt(&self, key: &str, rule: &Throttle, now: DateTime<Utc>) -> Result<bool> {
        let mut tx = self.begin().await?;
        // Creates the row, or takes the lock of the one that is there.
        sqlx::query(LOCK_LIMIT).bind(key).execute(&mut *tx).await?;
        let state: String =
            sqlx::query_scalar(sql(&["SELECT state FROM limits WHERE name = ?", FOR_UPDATE]))
                .bind(key)
                .fetch_one(&mut *tx)
                .await?;
        let mut tally: Tally = serde_json::from_str(&state).unwrap_or_default();
        let allowed = tally.attempt(rule, now);
        if allowed {
            sqlx::query("UPDATE limits SET state = ?, expires_at = ? WHERE name = ?")
                .bind(encode(&tally)?)
                .bind(tally.expires(rule))
                .bind(key)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(allowed)
    }

    async fn forgive_attempt(&self, key: &str, rule: &Throttle) -> Result<()> {
        let mut tx = self.begin().await?;
        // Takes the lock of the row, as an attempt does.
        sqlx::query(LOCK_LIMIT).bind(key).execute(&mut *tx).await?;
        let state: String =
            sqlx::query_scalar(sql(&["SELECT state FROM limits WHERE name = ?", FOR_UPDATE]))
                .bind(key)
                .fetch_one(&mut *tx)
                .await?;
        let mut tally: Tally = serde_json::from_str(&state).unwrap_or_default();
        tally.forgive(rule);
        sqlx::query("UPDATE limits SET state = ?, expires_at = ? WHERE name = ?")
            .bind(encode(&tally)?)
            .bind(tally.expires(rule))
            .bind(key)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn forget_attempts(&self, key: &str) -> Result<()> {
        sqlx::query("DELETE FROM limits WHERE name = ?")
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
        let kind = kind.map(AuditKind::as_str);
        sqlx::query(
            "SELECT id, at, actor_type, actor, kind, subject, old_value, new_value
               FROM audit_events
              WHERE (? IS NULL OR kind = ?) AND (? IS NULL OR id < ?)
              ORDER BY id DESC LIMIT ?",
        )
        .bind(kind)
        .bind(kind)
        .bind(before)
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(AuditEvent {
                id: row.try_get("id")?,
                at: at(row, "at")?,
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
        sqlx::query("DELETE FROM limits WHERE expires_at < ?")
            .bind(now())
            .execute(&self.pool)
            .await?;
        Ok(0)
    }
}
