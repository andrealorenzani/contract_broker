// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! PostgreSQL implementation. Every query is parameterised.

mod accounts;
mod history;
mod map;
mod retention;
mod security;

use std::{collections::HashMap, str::FromStr};

use serde_json::Value;
use sqlx::{
    ConnectOptions, Connection, PgPool, Postgres, Row, Transaction,
    postgres::{PgConnectOptions, PgPoolOptions, PgRow},
};

pub use super::PoolSettings;
use super::{
    Access, ActiveClients, ActiveToken, Actor, AdminStore, AuditEvent, AuditKind, Check, Consumer,
    DatabaseInfo, DatabaseStatus, Deployment, DocumentKind, Finding, NewRun, Publication,
    Registration, Result, Run, ServiceInfo, Status, Store, StoreError, TeamOverview, TokenInfo,
    VersionInfo,
};
use super::{BadgePair, Writing};
use crate::definitions;
use crate::model::{DatabaseName, Environment, ProviderName, ServiceName, TeamName, Version};
use crate::verification;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/postgres");

/// The latest version with a client definition, and every deployed one, optionally filtered.
const ACTIVE_CLIENTS: &str = "
SELECT v.service, v.version, v.clients,
       v.version = (SELECT l.version FROM service_versions l
                     WHERE l.service = v.service AND l.clients IS NOT NULL
                     ORDER BY l.created_at DESC, l.seq DESC LIMIT 1) AS latest,
       ARRAY(SELECT d.environment FROM deployments d
              WHERE d.service = v.service AND d.version = v.version
              ORDER BY d.environment) AS environments
  FROM service_versions v
 WHERE v.clients IS NOT NULL
   AND ($1::text IS NULL OR v.service = $1)
   AND ($2::text[] IS NULL
        OR EXISTS (SELECT 1 FROM jsonb_array_elements(v.clients -> 'calls') c
                    WHERE c.value ->> 'provider' = ANY($2)))
 ORDER BY v.service, v.created_at DESC, v.seq DESC";

/// Said when the database is missing and the account may not create it.
pub(crate) const NO_CREATE_RIGHT: &str =
    "the account may not create the database: it needs the CREATEDB right";

fn code(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|error| error.code())
        .map(|code| code.into_owned())
}

pub(crate) fn is_missing_database(error: &sqlx::Error) -> bool {
    code(error).as_deref() == Some("3D000")
}

/// Creates the database of the options through the maintenance database `postgres`.
async fn create_database(options: &PgConnectOptions) -> Result<()> {
    let name = options.get_database().unwrap_or(options.get_username());
    let name = DatabaseName::new(name).map_err(|error| StoreError::Backend(error.to_string()))?;
    let mut server = options.clone().database("postgres").connect().await?;
    // `DatabaseName` allows only characters that need no escaping inside the quotes.
    let create = format!("CREATE DATABASE \"{}\"", name.as_str());
    let created = sqlx::query(sqlx::AssertSqlSafe(create))
        .execute(&mut server)
        .await;
    server.close().await?;
    match created {
        Ok(_) => Ok(()),
        // Another instance created it meanwhile.
        Err(error) if matches!(code(&error).as_deref(), Some("42P04" | "23505")) => Ok(()),
        Err(error) if code(&error).as_deref() == Some("42501") => {
            Err(StoreError::Backend(NO_CREATE_RIGHT.into()))
        }
        Err(error) => Err(error.into()),
    }
}

/// Store backed by PostgreSQL.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
    info: DatabaseInfo,
}

impl PgStore {
    /// Connects and applies the embedded migrations.
    pub async fn connect(url: &str, settings: PoolSettings) -> Result<Self> {
        // The parse error is replaced: it could repeat the URL, which holds the password.
        let options = PgConnectOptions::from_str(url).map_err(|_| {
            StoreError::Database(sqlx::Error::Configuration("invalid database URL".into()))
        })?;
        Self::connect_with(options, settings).await
    }

    /// Connects with these options, creating the database if it is missing, and applies the
    /// embedded migrations.
    pub async fn connect_with(options: PgConnectOptions, settings: PoolSettings) -> Result<Self> {
        let info = DatabaseInfo::of(&options);
        let timed = options.clone().options([(
            "statement_timeout",
            settings.statement_timeout.as_millis().to_string(),
        )]);
        let connect = || {
            PgPoolOptions::new()
                .max_connections(settings.max_connections)
                .acquire_timeout(settings.acquire_timeout)
                .connect_with(timed.clone())
        };
        let pool = match connect().await {
            Err(error) if is_missing_database(&error) => {
                create_database(&options).await?;
                connect().await?
            }
            connected => connected?,
        };
        MIGRATOR.run(&pool).await?;
        let store = Self { pool, info };
        store.rebuild_calls().await?;
        Ok(store)
    }

    /// The connection pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Closes every connection.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    async fn service_known(&self, name: &str) -> Result<bool> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM services WHERE name = $1)")
                .bind(name)
                .fetch_one(&self.pool)
                .await?,
        )
    }

    async fn active_clients(
        &self,
        service: Option<&str>,
        provider: Option<&[String]>,
    ) -> Result<Vec<ActiveClients>> {
        let rows = sqlx::query(ACTIVE_CLIENTS)
            .bind(service)
            .bind(provider)
            .fetch_all(&self.pool)
            .await?;
        let mut active = Vec::new();
        for row in rows {
            let entry = ActiveClients {
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                latest: row.try_get("latest")?,
                environments: row.try_get("environments")?,
                definition: row.try_get("clients")?,
            };
            if entry.latest || !entry.environments.is_empty() {
                active.push(entry);
            }
        }
        Ok(active)
    }

    /// Starts a transaction that holds the row of a team which is not removed, so a concurrent
    /// removal cannot leave an active token behind.
    async fn lock_team(&self, team: &TeamName) -> Result<(Transaction<'static, Postgres>, i64)> {
        let mut tx = self.pool.begin().await?;
        let id = sqlx::query_scalar(
            "SELECT id FROM teams WHERE name = $1 AND removed_at IS NULL FOR UPDATE",
        )
        .bind(team.as_str())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Unknown("team"))?;
        Ok((tx, id))
    }
}

/// Locks the team of an active token and then the token, so that neither a removal nor a
/// revocation can pass between this check and the write.
async fn writing(tx: &mut Transaction<'_, Postgres>, token_id: i64) -> Result<i64> {
    let unknown = || StoreError::Unknown("token");
    let team: i64 =
        sqlx::query_scalar("SELECT team_id FROM api_tokens WHERE id = $1 AND revoked_at IS NULL")
            .bind(token_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or_else(unknown)?;
    sqlx::query("SELECT id FROM teams WHERE id = $1 AND removed_at IS NULL FOR UPDATE")
        .bind(team)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(unknown)?;
    sqlx::query("SELECT id FROM api_tokens WHERE id = $1 AND revoked_at IS NULL FOR UPDATE")
        .bind(token_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(unknown)?;
    Ok(team)
}

/// Locks the row of a service and returns its owner.
async fn lock_service(tx: &mut Transaction<'_, Postgres>, service: &str) -> Result<Option<i64>> {
    let owner: Option<Option<i64>> =
        sqlx::query_scalar("SELECT team_id FROM services WHERE name = $1 FOR UPDATE")
            .bind(service)
            .fetch_optional(&mut **tx)
            .await?;
    owner.ok_or(StoreError::Unknown("service"))
}

/// Locks a service that the team must own.
async fn owned(tx: &mut Transaction<'_, Postgres>, service: &str, team: i64) -> Result<()> {
    if lock_service(tx, service).await? == Some(team) {
        Ok(())
    } else {
        Err(StoreError::NotOwner)
    }
}

/// The stored definition a publication would replace, with its digest when it has one.
async fn previous(
    tx: &mut Transaction<'_, Postgres>,
    service: &str,
    version: &str,
    publication: &Publication,
) -> Result<Option<(Option<Value>, Option<String>)>> {
    let statement = match publication {
        Publication::Endpoints => {
            "SELECT endpoints AS document, endpoints_sha256 AS sha256 FROM service_versions
              WHERE service = $1 AND version = $2"
        }
        Publication::Clients => {
            "SELECT clients AS document, clients_sha256 AS sha256 FROM service_versions
              WHERE service = $1 AND version = $2"
        }
        Publication::External(_) => {
            "SELECT document, sha256 FROM external_swaggers
              WHERE service = $1 AND version = $2 AND provider = $3"
        }
    };
    let mut query = sqlx::query(statement).bind(service).bind(version);
    if let Publication::External(provider) = publication {
        query = query.bind(provider.as_str());
    }
    query
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| Ok((row.try_get("document")?, row.try_get("sha256")?)))
        .transpose()
}

async fn set_digest(
    tx: &mut Transaction<'_, Postgres>,
    service: &str,
    version: &str,
    publication: &Publication,
    digest: &str,
) -> Result<()> {
    let statement = match publication {
        Publication::Endpoints => {
            "UPDATE service_versions SET endpoints_sha256 = $3 WHERE service = $1 AND version = $2"
        }
        Publication::Clients => {
            "UPDATE service_versions SET clients_sha256 = $3 WHERE service = $1 AND version = $2"
        }
        Publication::External(_) => {
            "UPDATE external_swaggers SET sha256 = $3
              WHERE service = $1 AND version = $2 AND provider = $4"
        }
    };
    let mut query = sqlx::query(statement)
        .bind(service)
        .bind(version)
        .bind(digest);
    if let Publication::External(provider) = publication {
        query = query.bind(provider.as_str());
    }
    query.execute(&mut **tx).await?;
    Ok(())
}

/// Starts a write to a service by a team token, with everything the write depends on locked.
async fn token_write(
    pool: &PgPool,
    service: &ServiceName,
    token_id: i64,
) -> Result<Transaction<'static, Postgres>> {
    let mut tx = pool.begin().await?;
    let team = writing(&mut tx, token_id).await?;
    owned(&mut tx, service.as_str(), team).await?;
    Ok(tx)
}

/// Archives the failed runs of a service, then deletes it with everything stored for it.
async fn delete_service(
    tx: &mut Transaction<'_, Postgres>,
    service: &str,
    team: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO broken_archive
             (run_id, service, team, version, environment, findings, created_at)
         SELECT r.id, r.service, $2, r.version, r.environment,
                COALESCE((SELECT jsonb_agg(jsonb_build_object(
                             'check', f.check_name, 'status', f.status,
                             'consumer', f.consumer, 'provider', f.provider, 'call', f.call,
                             'counterpartVersion', f.counterpart_version,
                             'message', f.message) ORDER BY f.id)
                            FROM verification_findings f
                           WHERE f.run_id = r.id AND f.status = 'fail'), '[]'::jsonb),
                r.created_at
           FROM verification_runs r
          WHERE r.service = $1 AND r.outcome = 'fail'",
    )
    .bind(service)
    .bind(team)
    .execute(&mut **tx)
    .await?;
    // Children first; the findings and the calls go with their parents.
    for statement in [
        "DELETE FROM verification_latest WHERE run_id IN
             (SELECT id FROM verification_runs WHERE service = $1)",
        "DELETE FROM verification_runs WHERE service = $1",
        "DELETE FROM publications WHERE service = $1",
        "DELETE FROM deployments WHERE service = $1",
        "DELETE FROM external_swaggers WHERE service = $1",
        "DELETE FROM service_versions WHERE service = $1",
        "DELETE FROM faults WHERE service = $1",
        "DELETE FROM services WHERE name = $1",
    ] {
        sqlx::query(statement)
            .bind(service)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Stores a token of a team that has no active one.
async fn insert_token(
    tx: &mut Transaction<'_, Postgres>,
    team_id: i64,
    token_hash: &[u8],
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO api_tokens (team_id, token_hash) VALUES ($1, $2)
         ON CONFLICT (team_id) WHERE revoked_at IS NULL DO NOTHING RETURNING id",
    )
    .bind(team_id)
    .bind(token_hash)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::Exists("active token for this team"))
}

/// Revokes the active token of a team; false when it had none.
async fn revoke_active(tx: &mut Transaction<'_, Postgres>, team_id: i64) -> Result<bool> {
    let done = sqlx::query(
        "UPDATE api_tokens SET revoked_at = now() WHERE team_id = $1 AND revoked_at IS NULL",
    )
    .bind(team_id)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() > 0)
}

fn finding_from_row(row: &PgRow) -> Result<Finding> {
    Ok(Finding {
        check: Check::from_db(row.try_get("check_name")?),
        status: Status::from_db(row.try_get("status")?),
        consumer: row.try_get("consumer")?,
        provider: row.try_get("provider")?,
        call: row.try_get("call")?,
        counterpart_version: row.try_get("counterpart_version")?,
        message: row.try_get("message")?,
    })
}

impl Store for PgStore {
    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    fn database_status(&self) -> DatabaseStatus {
        DatabaseStatus::Connected(self.info.clone())
    }

    async fn access(&self, token_hash: &[u8], service: &str) -> Result<Option<Access>> {
        let row = sqlx::query(
            "SELECT t.id, t.revoked_at IS NOT NULL AS revoked,
                    EXISTS (SELECT 1 FROM services s WHERE s.name = $2) AS known,
                    EXISTS (SELECT 1 FROM services s
                             WHERE s.name = $2 AND s.team_id = t.team_id) AS owned
               FROM api_tokens t WHERE t.token_hash = $1",
        )
        .bind(token_hash)
        .bind(service)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(Access {
                token_id: row.try_get("id")?,
                revoked: row.try_get("revoked")?,
                known: row.try_get("known")?,
                owned: row.try_get("owned")?,
            })
        })
        .transpose()
    }

    async fn register(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: i64,
    ) -> Result<Registration> {
        map::register(&self.pool, service, alias, token_id).await
    }

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        self.store_definition(
            service,
            version,
            publication,
            document,
            Writing::Token(token_id),
        )
        .await
    }

    async fn import_endpoints(
        &self,
        service: &ServiceName,
        version: &Version,
        document: &Value,
        username: &str,
    ) -> Result<()> {
        let writer = Writing::Account(username);
        self.store_definition(service, version, &Publication::Endpoints, document, writer)
            .await
    }

    async fn deploy(
        &self,
        service: &ServiceName,
        environment: &Environment,
        version: &Version,
        token_id: i64,
    ) -> Result<()> {
        let mut tx = token_write(&self.pool, service, token_id).await?;
        // Inserting from the version row makes "the version exists" part of the same statement.
        let done = sqlx::query(
            "INSERT INTO deployments (service, environment, version, token_id)
             SELECT service, $3, version, $4 FROM service_versions
              WHERE service = $1 AND version = $2
             ON CONFLICT (service, environment)
             DO UPDATE SET version = EXCLUDED.version, token_id = EXCLUDED.token_id,
                           deployed_at = now()",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(environment.as_str())
        .bind(token_id)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Unknown("version"));
        }
        tx.commit().await?;
        Ok(())
    }

    async fn services(&self) -> Result<Vec<ServiceInfo>> {
        sqlx::query(
            "SELECT s.name, s.created_at, t.name AS team
               FROM services s LEFT JOIN teams t ON t.id = s.team_id ORDER BY s.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(ServiceInfo {
                name: row.try_get("name")?,
                created_at: row.try_get("created_at")?,
                team: row.try_get("team")?,
            })
        })
        .collect()
    }

    async fn service_exists(&self, service: &ServiceName) -> Result<bool> {
        self.service_known(service.as_str()).await
    }

    async fn versions(&self, service: &ServiceName) -> Result<Vec<VersionInfo>> {
        sqlx::query(
            "SELECT version, created_at, endpoints_at, clients_at FROM service_versions
              WHERE service = $1 ORDER BY created_at DESC, seq DESC",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(VersionInfo {
                version: row.try_get("version")?,
                created_at: row.try_get("created_at")?,
                endpoints_published_at: row.try_get("endpoints_at")?,
                clients_published_at: row.try_get("clients_at")?,
            })
        })
        .collect()
    }

    async fn document(
        &self,
        service: &ServiceName,
        version: &str,
        kind: DocumentKind,
    ) -> Result<Option<Value>> {
        let sql = match kind {
            DocumentKind::Endpoints => {
                "SELECT endpoints FROM service_versions WHERE service = $1 AND version = $2"
            }
            DocumentKind::Clients => {
                "SELECT clients FROM service_versions WHERE service = $1 AND version = $2"
            }
        };
        let found: Option<Option<Value>> = sqlx::query_scalar(sql)
            .bind(service.as_str())
            .bind(version)
            .fetch_optional(&self.pool)
            .await?;
        Ok(found.flatten())
    }

    async fn external(
        &self,
        service: &ServiceName,
        version: &Version,
        provider: &ProviderName,
    ) -> Result<Option<Value>> {
        Ok(sqlx::query_scalar(
            "SELECT document FROM external_swaggers
              WHERE service = $1 AND version = $2 AND provider = $3",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(provider.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn deployments(&self, service: &ServiceName) -> Result<Vec<Deployment>> {
        sqlx::query(
            "SELECT environment, version, deployed_at FROM deployments
              WHERE service = $1 ORDER BY environment",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Deployment {
                environment: row.try_get("environment")?,
                version: row.try_get("version")?,
                deployed_at: row.try_get("deployed_at")?,
            })
        })
        .collect()
    }

    async fn deployed_version(
        &self,
        service: &ServiceName,
        environment: &Environment,
    ) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT version FROM deployments WHERE service = $1 AND environment = $2",
        )
        .bind(service.as_str())
        .bind(environment.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn latest_endpoints_version(&self, service: &ServiceName) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT version FROM service_versions
              WHERE service = $1 AND endpoints IS NOT NULL
              ORDER BY created_at DESC, seq DESC LIMIT 1",
        )
        .bind(service.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn consumers(
        &self,
        provider: &ServiceName,
        environment: &Environment,
    ) -> Result<Vec<Consumer>> {
        let names = self.names_of(provider).await?;
        sqlx::query(
            "WITH chosen AS (
                 SELECT s.name AS service,
                        d.version IS NOT NULL AS deployed,
                        COALESCE(d.version,
                                 (SELECT l.version FROM service_versions l
                                   WHERE l.service = s.name AND l.clients IS NOT NULL
                                   ORDER BY l.created_at DESC, l.seq DESC LIMIT 1)) AS version
                   FROM services s
                   LEFT JOIN deployments d ON d.service = s.name AND d.environment = $2
             )
             SELECT c.service, c.version, c.deployed, v.clients
               FROM chosen c
               JOIN service_versions v ON v.service = c.service AND v.version = c.version
              WHERE EXISTS (SELECT 1 FROM jsonb_array_elements(v.clients -> 'calls') x
                             WHERE x.value ->> 'provider' = ANY($1))
              ORDER BY c.service",
        )
        .bind(&names)
        .bind(environment.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Consumer {
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                deployed: row.try_get("deployed")?,
                definition: row.try_get("clients")?,
            })
        })
        .collect()
    }

    async fn clients_of(&self, service: &ServiceName) -> Result<Vec<ActiveClients>> {
        self.active_clients(Some(service.as_str()), None).await
    }

    async fn callers_of(&self, provider: &ServiceName) -> Result<Vec<ActiveClients>> {
        let names = self.names_of(provider).await?;
        self.active_clients(None, Some(&names)).await
    }

    async fn add_run(
        &self,
        service: &ServiceName,
        version: &Version,
        run: &NewRun,
        token_id: i64,
    ) -> Result<i64> {
        let mut tx = token_write(&self.pool, service, token_id).await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO verification_runs (service, version, environment, outcome, token_id)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(run.environment.as_str())
        .bind(run.outcome.as_str())
        .bind(token_id)
        .fetch_one(&mut *tx)
        .await?;
        let findings = &run.findings;
        let column = |get: fn(&Finding) -> Option<&str>| -> Vec<Option<&str>> {
            findings.iter().map(get).collect()
        };
        // One statement for all findings; WITH ORDINALITY keeps the order they were sent in.
        sqlx::query(
            "INSERT INTO verification_findings
                 (run_id, check_name, status, consumer, provider, call, counterpart_version,
                  message)
             SELECT $1, f.check_name, f.status, f.consumer, f.provider, f.call,
                    f.counterpart_version, f.message
               FROM UNNEST($2::text[], $3::text[], $4::text[], $5::text[], $6::text[],
                           $7::text[], $8::text[])
                    WITH ORDINALITY AS f(check_name, status, consumer, provider, call,
                                         counterpart_version, message, n)
              ORDER BY f.n",
        )
        .bind(id)
        .bind(column(|f| Some(f.check.as_str())))
        .bind(column(|f| Some(f.status.as_str())))
        .bind(column(|f| f.consumer.as_deref()))
        .bind(column(|f| f.provider.as_deref()))
        .bind(column(|f| f.call.as_deref()))
        .bind(column(|f| f.counterpart_version.as_deref()))
        .bind(column(|f| Some(f.message.as_str())))
        .execute(&mut *tx)
        .await?;
        for ((consumer, provider), failed) in verification::pairs(findings) {
            sqlx::query(
                "INSERT INTO verification_latest (consumer, provider, run_id, failed)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (consumer, provider)
                 DO UPDATE SET run_id = EXCLUDED.run_id, failed = EXCLUDED.failed,
                               created_at = now()
                  WHERE verification_latest.run_id < EXCLUDED.run_id",
            )
            .bind(consumer)
            .bind(provider)
            .bind(id)
            .bind(failed)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    async fn runs(&self, service: &ServiceName, limit: i64) -> Result<Vec<Run>> {
        self.run_rows(service, 0, limit).await
    }

    async fn runs_page(
        &self,
        service: &ServiceName,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<Run>, i64)> {
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM verification_runs WHERE service = $1")
                .bind(service.as_str())
                .fetch_one(&self.pool)
                .await?;
        Ok((self.run_rows(service, offset, limit).await?, total))
    }

    async fn badge_pairs(&self, service: &ServiceName) -> Result<Vec<BadgePair>> {
        let names = self.names_of(service).await?;
        let rows = sqlx::query(
            "SELECT consumer, run_id, failed FROM verification_latest
              WHERE provider = ANY($1)",
        )
        .bind(&names)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok((
                row.try_get("consumer")?,
                row.try_get("run_id")?,
                row.try_get("failed")?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
        Ok(verification::latest_per_consumer(rows))
    }
}

impl PgStore {
    /// One publication, whoever makes it.
    async fn store_definition(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        writer: Writing<'_>,
    ) -> Result<()> {
        // The token of a build, or the account of a browser import.
        let (mut tx, token_id, account_id) = match writer {
            Writing::Token(token_id) => {
                let tx = token_write(&self.pool, service, token_id).await?;
                (tx, Some(token_id), None)
            }
            Writing::Account(username) => {
                let mut tx = self.pool.begin().await?;
                map::ensure_service(&mut tx, service.as_str()).await?;
                lock_service(&mut tx, service.as_str()).await?;
                let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(StoreError::Unknown("user"))?;
                (tx, None, Some(id))
            }
        };
        sqlx::query(
            "INSERT INTO service_versions (service, version) VALUES ($1, $2)
             ON CONFLICT (service, version) DO NOTHING",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .execute(&mut *tx)
        .await?;
        let digest = definitions::digest(document);
        let previous = previous(&mut tx, service.as_str(), version.as_str(), publication).await?;
        if let Some((Some(old), None)) = &previous
            && definitions::digest(old) == digest
        {
            // Published before the digests were kept: it gets one now, and nothing else.
            set_digest(
                &mut tx,
                service.as_str(),
                version.as_str(),
                publication,
                &digest,
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        let replaced = match previous {
            Some((_, Some(old))) if old == digest => return Ok(()),
            Some((Some(old), None)) => Some(definitions::digest(&old)),
            Some((_, old)) => old,
            None => None,
        };
        let (kind, provider) = match publication {
            Publication::Endpoints => ("endpoints", None),
            Publication::Clients => ("clients", None),
            Publication::External(provider) => ("external_swagger", Some(provider.as_str())),
        };
        let write = match publication {
            Publication::Endpoints => sqlx::query(
                "UPDATE service_versions SET endpoints = $3, endpoints_at = now()
                  WHERE service = $1 AND version = $2",
            ),
            Publication::Clients => sqlx::query(
                "UPDATE service_versions SET clients = $3, clients_at = now()
                  WHERE service = $1 AND version = $2",
            ),
            Publication::External(_) => sqlx::query(
                "INSERT INTO external_swaggers (service, version, document, provider)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (service, version, provider)
                 DO UPDATE SET document = EXCLUDED.document, updated_at = now()",
            ),
        };
        let mut write = write
            .bind(service.as_str())
            .bind(version.as_str())
            .bind(document);
        if let Some(provider) = provider {
            write = write.bind(provider);
        }
        write.execute(&mut *tx).await?;
        set_digest(
            &mut tx,
            service.as_str(),
            version.as_str(),
            publication,
            &digest,
        )
        .await?;
        if let Some(old) = replaced {
            let actor = match writer {
                Writing::Token(token_id) => {
                    let team: String = sqlx::query_scalar(
                        "SELECT t.name FROM teams t JOIN api_tokens a ON a.team_id = t.id
                          WHERE a.id = $1",
                    )
                    .bind(token_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    Actor::Team(team, token_id)
                }
                Writing::Account(username) => Actor::Account(username.to_owned()),
            };
            let event = AuditEvent::replaced(
                &actor,
                service.as_str(),
                version.as_str(),
                &publication.words(),
                &old,
                &digest,
            );
            security::insert_audit(&mut *tx, &event).await?;
        }
        if *publication == Publication::Clients {
            map::record_calls(&mut tx, service.as_str(), version.as_str(), document).await?;
        }
        sqlx::query(
            "INSERT INTO publications (service, version, kind, provider, token_id, account_id)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(kind)
        .bind(provider)
        .bind(token_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn run_rows(&self, service: &ServiceName, offset: i64, limit: i64) -> Result<Vec<Run>> {
        let runs = sqlx::query(
            "SELECT id, version, environment, outcome, created_at FROM verification_runs
              WHERE service = $1 ORDER BY id DESC LIMIT $2 OFFSET $3",
        )
        .bind(service.as_str())
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        let mut runs: Vec<Run> = runs
            .iter()
            .map(|row| {
                Ok(Run {
                    id: row.try_get("id")?,
                    version: row.try_get("version")?,
                    environment: row.try_get("environment")?,
                    outcome: Status::from_db(row.try_get("outcome")?),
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
               FROM verification_findings WHERE run_id = ANY($1) ORDER BY id",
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
        Ok(runs)
    }
}

impl AdminStore for PgStore {
    async fn add_team(&self, team: &TeamName) -> Result<()> {
        let done =
            sqlx::query("INSERT INTO teams (name) VALUES ($1) ON CONFLICT (name) DO NOTHING")
                .bind(team.as_str())
                .execute(&self.pool)
                .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("team"));
        }
        Ok(())
    }

    async fn add_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        let (mut tx, team_id) = self.lock_team(team).await?;
        let id = insert_token(&mut tx, team_id, token_hash).await?;
        tx.commit().await?;
        Ok(id)
    }

    async fn revoke_token(&self, id: i64) -> Result<bool> {
        let done = sqlx::query(
            "UPDATE api_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    async fn tokens(&self) -> Result<Vec<TokenInfo>> {
        sqlx::query(
            "SELECT a.id, t.name, a.created_at, a.revoked_at
               FROM api_tokens a JOIN teams t ON t.id = a.team_id ORDER BY a.id",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(TokenInfo {
                id: row.try_get("id")?,
                team: row.try_get("name")?,
                created_at: row.try_get("created_at")?,
                revoked_at: row.try_get("revoked_at")?,
            })
        })
        .collect()
    }

    async fn teams(&self) -> Result<Vec<TeamOverview>> {
        sqlx::query(
            "SELECT t.name, t.removed_at IS NOT NULL AS removed,
                    ARRAY(SELECT s.name FROM services s
                           WHERE s.team_id = t.id ORDER BY s.name) AS services,
                    a.id AS token_id, a.created_at AS token_created_at
               FROM teams t
               LEFT JOIN api_tokens a ON a.team_id = t.id AND a.revoked_at IS NULL
              ORDER BY t.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            let id: Option<i64> = row.try_get("token_id")?;
            let created_at = row.try_get("token_created_at")?;
            Ok(TeamOverview {
                name: row.try_get("name")?,
                removed: row.try_get("removed")?,
                services: row.try_get("services")?,
                token: id
                    .zip(created_at)
                    .map(|(id, created_at)| ActiveToken { id, created_at }),
            })
        })
        .collect()
    }

    async fn remove_team(&self, team: &TeamName, actor: &Actor) -> Result<()> {
        let (mut tx, id) = self.lock_team(team).await?;
        revoke_active(&mut tx, id).await?;
        // The names are released: no registration may run in between.
        map::lock_namespace(&mut tx).await?;
        let services: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM services WHERE team_id = $1 ORDER BY name FOR UPDATE",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        for service in &services {
            delete_service(&mut tx, service, team.as_str()).await?;
        }
        sqlx::query("UPDATE teams SET removed_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let removed = Some(services.join(", ")).filter(|list| !list.is_empty());
        let event = AuditEvent::new(actor, AuditKind::TeamRemoved, team.as_str(), removed, None);
        security::insert_audit(&mut *tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn assign_service(
        &self,
        service: &ServiceName,
        team: &TeamName,
        actor: &Actor,
    ) -> Result<()> {
        let (mut tx, id) = self.lock_team(team).await?;
        let old = match lock_service(&mut tx, service.as_str()).await? {
            Some(owner) => {
                sqlx::query_scalar("SELECT name FROM teams WHERE id = $1")
                    .bind(owner)
                    .fetch_optional(&mut *tx)
                    .await?
            }
            None => None,
        };
        sqlx::query("UPDATE services SET team_id = $2 WHERE name = $1")
            .bind(service.as_str())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let event = AuditEvent::new(
            actor,
            AuditKind::ServiceReassigned,
            service.as_str(),
            old,
            Some(team.to_string()),
        );
        security::insert_audit(&mut *tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn replace_token(&self, team: &TeamName, token_hash: &[u8]) -> Result<i64> {
        let (mut tx, team_id) = self.lock_team(team).await?;
        revoke_active(&mut tx, team_id).await?;
        let id = insert_token(&mut tx, team_id, token_hash).await?;
        tx.commit().await?;
        Ok(id)
    }

    async fn team_of_token(&self, token_id: i64) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT t.name FROM api_tokens a JOIN teams t ON t.id = a.team_id WHERE a.id = $1",
        )
        .bind(token_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn revoke_team_token(&self, team: &TeamName) -> Result<bool> {
        let (mut tx, id) = self.lock_team(team).await?;
        let revoked = revoke_active(&mut tx, id).await?;
        tx.commit().await?;
        Ok(revoked)
    }
}
