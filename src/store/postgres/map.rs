// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Aliases, map and faults in PostgreSQL. Every query is parameterised.

use sqlx::{Postgres, Row, Transaction};

use super::PgStore;
use crate::{
    map::{Fault, MapData, Node, RawCall},
    model::ServiceName,
    store::{MapStore, Result, StoreError},
};

/// Key of the advisory lock that guards the shared namespace of names and aliases.
const NAMESPACE_LOCK: i64 = 0x6362_726f_6b65_7202;

/// The service that has a name or alias; a name wins.
const BY_NAME: &str = "SELECT name, alias FROM services WHERE name = $1 OR alias = $1
                        ORDER BY (name = $1) DESC LIMIT 1";

/// The calls of the latest version with a client definition of every service.
const CURRENT_CALLS: &str = "
SELECT c.service, c.provider, c.calls::bigint AS calls
  FROM service_calls c
  JOIN (SELECT DISTINCT ON (service) service, version FROM service_versions
         WHERE clients IS NOT NULL
         ORDER BY service, created_at DESC, seq DESC) l
    ON l.service = c.service AND l.version = c.version";

async fn lock_namespace(tx: &mut Transaction<'_, Postgres>) -> Result<()> {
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

/// Replaces the calls recorded for a version with those of its client definition.
pub(super) async fn record_calls(
    tx: &mut Transaction<'_, Postgres>,
    service: &str,
    version: &str,
) -> Result<()> {
    sqlx::query("DELETE FROM service_calls WHERE service = $1 AND version = $2")
        .bind(service)
        .bind(version)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO service_calls (service, version, provider, calls)
         SELECT v.service, v.version, c.value ->> 'provider', count(*)
           FROM service_versions v
          CROSS JOIN LATERAL jsonb_array_elements(
                    CASE WHEN jsonb_typeof(v.clients -> 'calls') = 'array'
                         THEN v.clients -> 'calls' ELSE '[]'::jsonb END) AS c
          WHERE v.service = $1 AND v.version = $2 AND c.value ->> 'provider' IS NOT NULL
          GROUP BY v.service, v.version, c.value ->> 'provider'",
    )
    .bind(service)
    .bind(version)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

impl PgStore {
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
    async fn set_alias(&self, service: &ServiceName, alias: Option<&ServiceName>) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        lock_namespace(&mut tx).await?;
        if let Some(alias) = alias {
            let taken: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM services
                                 WHERE (name = $1 OR alias = $1) AND name <> $2)",
            )
            .bind(alias.as_str())
            .bind(service.as_str())
            .fetch_one(&mut *tx)
            .await?;
            if taken {
                return Err(StoreError::NameTaken(alias.to_string()));
            }
            ensure_service(&mut tx, service.as_str()).await?;
        }
        sqlx::query("UPDATE services SET alias = $2 WHERE name = $1")
            .bind(service.as_str())
            .bind(alias.map(ServiceName::as_str))
            .execute(&mut *tx)
            .await?;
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
        let services = sqlx::query("SELECT name, alias FROM services ORDER BY name")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                Ok(Node {
                    name: row.try_get("name")?,
                    alias: row.try_get("alias")?,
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
        sqlx::query("SELECT service, set_by, set_at FROM faults ORDER BY service")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|row| {
                Ok(Fault {
                    service: row.try_get("service")?,
                    set_by: row.try_get("set_by")?,
                    set_at: row.try_get("set_at")?,
                })
            })
            .collect()
    }

    async fn set_fault(&self, service: &ServiceName, set_by: &str) -> Result<()> {
        // Inserting from the service row makes "the service exists" part of the statement.
        let done = sqlx::query(
            "INSERT INTO faults (service, set_by) SELECT name, $2 FROM services WHERE name = $1
             ON CONFLICT (service) DO UPDATE SET set_by = EXCLUDED.set_by, set_at = now()",
        )
        .bind(service.as_str())
        .bind(set_by)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Unknown("service"));
        }
        Ok(())
    }

    async fn clear_fault(&self, service: &ServiceName) -> Result<bool> {
        let done = sqlx::query("DELETE FROM faults WHERE service = $1")
            .bind(service.as_str())
            .execute(&self.pool)
            .await?;
        if done.rows_affected() > 0 {
            Ok(true)
        } else if self.service_known(service.as_str()).await? {
            Ok(false)
        } else {
            Err(StoreError::Unknown("service"))
        }
    }
}
