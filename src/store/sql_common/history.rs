// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `HistoryStore` of the SQL engines with `?` placeholders: deployments and runs over time.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl HistoryStore for SqlStore {
    async fn fault_events(
        &self,
        service: Option<&ServiceName>,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<FaultEvent>> {
        let service = service.map(ServiceName::as_str);
        sqlx::query(
            "SELECT id, service, kind, actor_type, actor, at, severity, affected
               FROM fault_events
              WHERE (? IS NULL OR service = ?) AND (? IS NULL OR id < ?)
              ORDER BY id DESC LIMIT ?",
        )
        .bind(service)
        .bind(service)
        .bind(before)
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(FaultEvent {
                id: row.try_get("id")?,
                service: row.try_get("service")?,
                kind: EventKind::from_db(&row.try_get::<String, _>("kind")?),
                actor_type: row.try_get("actor_type")?,
                actor: row.try_get("actor")?,
                at: at(row, "at")?,
                severity: row
                    .try_get::<Option<String>, _>("severity")?
                    .as_deref()
                    .and_then(Severity::parse),
                affected: row
                    .try_get::<Option<String>, _>("affected")?
                    .map(|text| decode(&text))
                    .transpose()?,
            })
        })
        .collect()
    }

    async fn failed_runs(
        &self,
        service: Option<&ServiceName>,
        before: Option<i64>,
        limit: i64,
    ) -> Result<Vec<FailedRun>> {
        let service = service.map(ServiceName::as_str);
        let mut runs: Vec<FailedRun> = sqlx::query(
            "SELECT id, service, version, environment, created_at FROM verification_runs
              WHERE outcome = 'fail' AND (? IS NULL OR service = ?) AND (? IS NULL OR id < ?)
              ORDER BY id DESC LIMIT ?",
        )
        .bind(service)
        .bind(service)
        .bind(before)
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(FailedRun {
                id: row.try_get("id")?,
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                environment: row.try_get("environment")?,
                created_at: at(row, "created_at")?,
                findings: Vec::new(),
            })
        })
        .collect::<Result<_>>()?;
        let ids: Vec<i64> = runs.iter().map(|run| run.id).collect();
        let mut findings = self.findings(&ids, true).await?;
        for run in &mut runs {
            run.findings = findings.remove(&run.id).unwrap_or_default();
        }
        let archived = sqlx::query(
            "SELECT run_id, service, version, environment, findings, created_at
               FROM broken_archive
              WHERE (? IS NULL OR service = ?) AND (? IS NULL OR run_id < ?)
              ORDER BY run_id DESC LIMIT ?",
        )
        .bind(service)
        .bind(service)
        .bind(before)
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(FailedRun {
                id: row.try_get("run_id")?,
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                environment: row.try_get("environment")?,
                created_at: at(row, "created_at")?,
                findings: decode(&row.try_get::<String, _>("findings")?)?,
            })
        })
        .collect::<Result<_>>()?;
        Ok(merge_runs(runs, archived, limit))
    }
}
