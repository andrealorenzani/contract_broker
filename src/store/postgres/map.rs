// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Aliases, map and faults in PostgreSQL. Every query is parameterised.

use serde_json::Value;
use sqlx::{PgPool, Postgres, Row, Transaction, types::Json};

use super::{PgStore, lock_service, owned, writing};
use crate::{
    map::{self, AffectedComponent, CallDetail, Fault, MapData, Node, RawCall},
    model::{FaultDetails, ServiceName, Severity},
    store::{Actor, EventKind, FaultEvent, MapStore, Registration, Result, StoreError},
};

/// Key of the advisory lock that guards the shared namespace of names and aliases.
const NAMESPACE_LOCK: i64 = 0x6362_726f_6b65_7202;

/// The service that has a name or alias; a name wins.
const BY_NAME: &str = "SELECT name, alias FROM services WHERE name = $1 OR alias = $1
                        ORDER BY (name = $1) DESC LIMIT 1";

/// The calls of the latest version with a client definition of every service.
const CURRENT_CALLS: &str = "
SELECT c.service, c.provider, c.calls::bigint AS calls, c.details
  FROM service_calls c
  JOIN (SELECT DISTINCT ON (service) service, version FROM service_versions
         WHERE clients IS NOT NULL
         ORDER BY service, created_at DESC, seq DESC) l
    ON l.service = c.service AND l.version = c.version";

pub(super) async fn lock_namespace(tx: &mut Transaction<'_, Postgres>) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(NAMESPACE_LOCK)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn exists(tx: &mut Transaction<'_, Postgres>, name: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM services WHERE name = $1)")
            .bind(name)
            .fetch_one(&mut **tx)
            .await?,
    )
}

/// Creates the service if it is new, unless its name is already the alias of another one.
pub(super) async fn ensure_service(tx: &mut Transaction<'_, Postgres>, name: &str) -> Result<()> {
    if exists(tx, name).await? {
        return Ok(());
    }
    lock_namespace(tx).await?;
    let aliased: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM services WHERE alias = $1 AND name <> $1)",
    )
    .bind(name)
    .fetch_one(&mut **tx)
    .await?;
    if aliased {
        return Err(StoreError::NameTaken(name.to_owned()));
    }
    sqlx::query("INSERT INTO services (name) VALUES ($1) ON CONFLICT (name) DO NOTHING")
        .bind(name)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Gives a service an alias that is neither the name nor the alias of another one. The caller
/// holds the namespace lock.
async fn give_alias(
    tx: &mut Transaction<'_, Postgres>,
    service: &ServiceName,
    alias: &ServiceName,
) -> Result<()> {
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM services
                         WHERE (name = $1 OR alias = $1) AND name <> $2)",
    )
    .bind(alias.as_str())
    .bind(service.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if taken {
        return Err(StoreError::NameTaken(alias.to_string()));
    }
    sqlx::query("UPDATE services SET alias = $2 WHERE name = $1")
        .bind(service.as_str())
        .bind(alias.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// [`crate::store::Store::register`], under the namespace lock.
pub(super) async fn register(
    pool: &PgPool,
    service: &ServiceName,
    alias: Option<&ServiceName>,
    token_id: i64,
) -> Result<Registration> {
    let mut tx = pool.begin().await?;
    let team = writing(&mut tx, token_id).await?;
    lock_namespace(&mut tx).await?;
    ensure_service(&mut tx, service.as_str()).await?;
    let owner: Option<i64> = sqlx::query_scalar("SELECT team_id FROM services WHERE name = $1")
        .bind(service.as_str())
        .fetch_one(&mut *tx)
        .await?;
    let outcome = match owner {
        Some(owner) if owner != team => return Ok(Registration::OtherTeam),
        Some(_) => Registration::Owned,
        None => {
            sqlx::query("UPDATE services SET team_id = $2 WHERE name = $1")
                .bind(service.as_str())
                .bind(team)
                .execute(&mut *tx)
                .await?;
            Registration::Registered
        }
    };
    if let Some(alias) = alias {
        give_alias(&mut tx, service, alias).await?;
    }
    tx.commit().await?;
    Ok(outcome)
}

/// Replaces the calls recorded for a version with those of its client definition.
pub(super) async fn record_calls(
    tx: &mut Transaction<'_, Postgres>,
    service: &str,
    version: &str,
    clients: &Value,
) -> Result<()> {
    sqlx::query("DELETE FROM service_calls WHERE service = $1 AND version = $2")
        .bind(service)
        .bind(version)
        .execute(&mut **tx)
        .await?;
    for summary in map::summarize(clients) {
        sqlx::query(
            "INSERT INTO service_calls (service, version, provider, calls, severity, details)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(service)
        .bind(version)
        .bind(&summary.provider)
        .bind(i32::try_from(summary.count).unwrap_or(i32::MAX))
        .bind(summary.severity.as_str())
        .bind(Json(&summary.details))
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn add_event(tx: &mut Transaction<'_, Postgres>, event: &FaultEvent) -> Result<()> {
    sqlx::query(
        "INSERT INTO fault_events
             (id, service, kind, actor_type, actor, at, severity, affected)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&event.id)
    .bind(&event.service)
    .bind(event.kind.as_str())
    .bind(&event.actor_type)
    .bind(&event.actor)
    .bind(event.at)
    .bind(event.severity.map(Severity::as_str))
    .bind(event.affected.as_ref().map(Json))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

impl PgStore {
    /// Records the endpoints of the calls published before they were kept. Idempotent.
    pub(super) async fn rebuild_calls(&self) -> Result<()> {
        let stale = sqlx::query(
            "SELECT service, version, clients FROM service_versions v
              WHERE clients IS NOT NULL
                AND EXISTS (SELECT 1 FROM service_calls c WHERE c.service = v.service
                             AND c.version = v.version AND c.details IS NULL)",
        )
        .fetch_all(&self.pool)
        .await?;
        for row in stale {
            let mut tx = self.pool.begin().await?;
            record_calls(
                &mut tx,
                row.try_get("service")?,
                row.try_get("version")?,
                &row.try_get("clients")?,
            )
            .await?;
            tx.commit().await?;
        }
        Ok(())
    }

    async fn mark(
        &self,
        service: &ServiceName,
        event: FaultEvent,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        match actor.token() {
            Some(token) => {
                let team = writing(&mut tx, token).await?;
                owned(&mut tx, service.as_str(), team).await?;
            }
            None => {
                lock_service(&mut tx, service.as_str()).await?;
            }
        }
        sqlx::query(
            "INSERT INTO faults (service, set_by, description, severity) VALUES ($1, $2, $3, $4)
             ON CONFLICT (service) DO UPDATE SET set_by = EXCLUDED.set_by, set_at = now(),
                 description = EXCLUDED.description, severity = EXCLUDED.severity",
        )
        .bind(service.as_str())
        .bind(actor.to_string())
        .bind(&details.description)
        .bind(details.severity.as_str())
        .execute(&mut *tx)
        .await?;
        add_event(&mut tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The names a call may use to mean this service: its name and its alias.
    pub(super) async fn names_of(&self, name: &ServiceName) -> Result<Vec<String>> {
        let found = sqlx::query(BY_NAME)
            .bind(name.as_str())
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = found else {
            return Ok(vec![name.to_string()]);
        };
        let mut names = vec![row.try_get::<String, _>("name")?];
        names.extend(row.try_get::<Option<String>, _>("alias")?);
        Ok(names)
    }
}

impl MapStore for PgStore {
    async fn set_alias(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: Option<i64>,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let team = match token_id {
            Some(token) => Some(writing(&mut tx, token).await?),
            None => None,
        };
        lock_namespace(&mut tx).await?;
        if let Some(team) = team {
            owned(&mut tx, service.as_str(), team).await?;
        }
        if let Some(alias) = alias {
            ensure_service(&mut tx, service.as_str()).await?;
            give_alias(&mut tx, service, alias).await?;
        } else {
            sqlx::query("UPDATE services SET alias = NULL WHERE name = $1")
                .bind(service.as_str())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn resolve_name(&self, name: &ServiceName) -> Result<Option<ServiceName>> {
        let names = self.names_of(name).await?;
        let known = self.service_known(&names[0]).await?;
        Ok(names
            .into_iter()
            .next()
            .filter(|_| known)
            .and_then(|name| ServiceName::new(name).ok()))
    }

    async fn map_data(&self) -> Result<MapData> {
        let services = sqlx::query(
            "SELECT s.name, s.alias, t.name AS team
               FROM services s LEFT JOIN teams t ON t.id = s.team_id ORDER BY s.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Node {
                name: row.try_get("name")?,
                alias: row.try_get("alias")?,
                team: row.try_get("team")?,
            })
        })
        .collect::<Result<_>>()?;
        let calls = sqlx::query(CURRENT_CALLS)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                Ok(RawCall {
                    caller: row.try_get("service")?,
                    provider: row.try_get("provider")?,
                    count: row.try_get("calls")?,
                    details: row
                        .try_get::<Option<Json<Vec<CallDetail>>>, _>("details")?
                        .map(|details| details.0)
                        .unwrap_or_default(),
                })
            })
            .collect::<Result<_>>()?;
        Ok(MapData {
            services,
            calls,
            faults: self.faults().await?,
        })
    }

    async fn faults(&self) -> Result<Vec<Fault>> {
        sqlx::query(
            "SELECT service, set_by, set_at, description, severity FROM faults ORDER BY service",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Fault {
                service: row.try_get("service")?,
                set_by: row.try_get("set_by")?,
                set_at: row.try_get("set_at")?,
                description: row.try_get("description")?,
                severity: Severity::parse(&row.try_get::<String, _>("severity")?)
                    .unwrap_or_default(),
            })
        })
        .collect()
    }

    async fn set_fault(
        &self,
        service: &ServiceName,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let event = FaultEvent::new(service.as_str(), EventKind::Set, actor, None);
        self.mark(service, event, actor, details).await
    }

    async fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> Result<()> {
        let affected = Some(affected.to_vec());
        let event = FaultEvent::new(service.as_str(), EventKind::Outage, actor, affected);
        self.mark(service, event, actor, &FaultDetails::default())
            .await
    }

    async fn clear_fault(&self, service: &ServiceName, actor: &Actor) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        if let Some(token) = actor.token() {
            let team = writing(&mut tx, token).await?;
            owned(&mut tx, service.as_str(), team).await?;
        }
        let done = sqlx::query("DELETE FROM faults WHERE service = $1")
            .bind(service.as_str())
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() > 0 {
            let event = FaultEvent::new(service.as_str(), EventKind::Clear, actor, None);
            add_event(&mut tx, &event).await?;
            tx.commit().await?;
            Ok(true)
        } else if self.service_known(service.as_str()).await? {
            Ok(false)
        } else {
            Err(StoreError::Unknown("service"))
        }
    }
}
