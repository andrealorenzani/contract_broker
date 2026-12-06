// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The histories in PostgreSQL. Every query is parameterised and only reads.

use std::collections::HashMap;

use sqlx::{Row, types::Json};

use super::{PgStore, finding_from_row};
use crate::{
    map::AffectedComponent,
    model::{ServiceName, Severity},
    store::{EventKind, FailedRun, FaultEvent, Finding, HistoryStore, Result, history::merge_runs},
};

impl HistoryStore for PgStore {
    async fn fault_events(
        &self,
        service: Option<&ServiceName>,
        before: Option<&str>,
        limit: i64,
    ) -> Result<Vec<FaultEvent>> {
        sqlx::query(
            "SELECT id, service, kind, actor_type, actor, at, severity, affected
               FROM fault_events
              WHERE ($1::text IS NULL OR service = $1) AND ($2::text IS NULL OR id < $2)
              ORDER BY id DESC LIMIT $3",
        )
        .bind(service.map(ServiceName::as_str))
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(FaultEvent {
                id: row.try_get("id")?,
                service: row.try_get("service")?,
                kind: EventKind::from_db(row.try_get("kind")?),
                actor_type: row.try_get("actor_type")?,
                actor: row.try_get("actor")?,
                at: row.try_get("at")?,
                severity: row
                    .try_get::<Option<&str>, _>("severity")?
                    .and_then(Severity::parse),
                affected: row
                    .try_get::<Option<Json<Vec<AffectedComponent>>>, _>("affected")?
                    .map(|affected| affected.0),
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
        let mut runs: Vec<FailedRun> = sqlx::query(
            "SELECT id, service, version, environment, created_at FROM verification_runs
              WHERE outcome = 'fail' AND ($1::text IS NULL OR service = $1)
                AND ($2::bigint IS NULL OR id < $2)
              ORDER BY id DESC LIMIT $3",
        )
        .bind(service.map(ServiceName::as_str))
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
                created_at: row.try_get("created_at")?,
                findings: Vec::new(),
            })
        })
        .collect::<Result<_>>()?;
        let ids: Vec<i64> = runs.iter().map(|run| run.id).collect();
        let mut findings: HashMap<i64, Vec<Finding>> = HashMap::new();
        for row in sqlx::query(
            "SELECT run_id, check_name, status, consumer, provider, call, counterpart_version,
                    message
               FROM verification_findings
              WHERE run_id = ANY($1) AND status = 'fail' ORDER BY id",
        )
        .bind(&ids)
        .fetch_all(&self.pool)
        .await?
        {
            findings
                .entry(row.try_get("run_id")?)
                .or_default()
                .push(finding_from_row(&row)?);
        }
        for run in &mut runs {
            run.findings = findings.remove(&run.id).unwrap_or_default();
        }
        let archived = sqlx::query(
            "SELECT run_id, service, version, environment, findings, created_at
               FROM broken_archive
              WHERE ($1::text IS NULL OR service = $1) AND ($2::bigint IS NULL OR run_id < $2)
              ORDER BY run_id DESC LIMIT $3",
        )
        .bind(service.map(ServiceName::as_str))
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
                created_at: row.try_get("created_at")?,
                findings: row.try_get::<Json<Vec<Finding>>, _>("findings")?.0,
            })
        })
        .collect::<Result<_>>()?;
        Ok(merge_runs(runs, archived, limit))
    }
}
