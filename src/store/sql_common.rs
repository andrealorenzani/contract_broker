// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// The store of the SQL engines that use `?` placeholders. This file is included by
// `mysql.rs` and `sqlite.rs`, which define `Db`, `SqlStore` and the constants of their dialect.
// Times are microseconds since 1970 (UTC), documents are JSON text. A method never uses the
// pool while it holds a transaction: SQLite has one connection.

use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, Utc};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::{AssertSqlSafe, QueryBuilder, Row, Transaction};

use super::{
    Access, AccountStore, ActiveClients, ActiveToken, Actor, AdminStore, Check, Consumer,
    Credentials, DatabaseStatus, Deployment, DocumentKind, EventKind, FailedRun, FaultEvent,
    Finding, HistoryStore, MapStore, NewRun, NewSession, Publication, Registration, Run, ServiceInfo,
    SessionRecord, Status, Store, TeamOverview, TokenInfo, User, VersionInfo, history::merge_runs,
    AuditEvent, AuditKind, BadgePair, RetentionPolicy, RetentionStore, SecurityStore, Writing,
};
use crate::{
    definitions,
    map::{self, AffectedComponent, Fault, MapData, Node, RawCall},
    model::{
        Environment, NAME_MAX, ProviderName, Role, ServiceName, Severity, TeamName, Username,
        Version,
    },
    throttle::{Tally, Throttle},
    verification,
};

type Tx = Transaction<'static, Db>;
type DbRow = <Db as sqlx::Database>::Row;

fn now() -> i64 {
    Utc::now().timestamp_micros()
}

fn micros(span: Duration) -> i64 {
    i64::try_from(span.as_micros()).unwrap_or(i64::MAX)
}

fn instant(value: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_micros(value).unwrap_or_default()
}

fn at(row: &DbRow, column: &str) -> Result<DateTime<Utc>> {
    Ok(instant(row.try_get(column)?))
}

fn maybe_at(row: &DbRow, column: &str) -> Result<Option<DateTime<Utc>>> {
    Ok(row.try_get::<Option<i64>, _>(column)?.map(instant))
}

fn encode<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|error| StoreError::Backend(error.to_string()))
}

fn decode<T: DeserializeOwned>(text: &str) -> Result<T> {
    serde_json::from_str(text).map_err(|error| StoreError::Backend(error.to_string()))
}

fn role(row: &DbRow) -> Result<Role> {
    // Anything unexpected gets the role without rights.
    Ok(row
        .try_get::<String, _>("role")?
        .parse()
        .unwrap_or(Role::Untrusted))
}

fn finding(row: &DbRow) -> Result<Finding> {
    Ok(Finding {
        check: Check::from_db(&row.try_get::<String, _>("check_name")?),
        status: Status::from_db(&row.try_get::<String, _>("status")?),
        consumer: row.try_get("consumer")?,
        provider: row.try_get("provider")?,
        call: row.try_get("call_text")?,
        counterpart_version: row.try_get("counterpart_version")?,
        message: row.try_get("message")?,
    })
}

/// A statement made of constant parts of this crate only.
fn sql(parts: &[&str]) -> AssertSqlSafe<String> {
    AssertSqlSafe(parts.concat())
}

async fn count(tx: &mut Tx, statement: &'static str, value: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(statement)
        .bind(value)
        .fetch_one(&mut **tx)
        .await?)
}

/// Takes the lock of this name until the transaction ends.
async fn lock(tx: &mut Tx, name: &'static str) -> Result<()> {
    sqlx::query(sql(&["SELECT name FROM locks WHERE name = ?", FOR_UPDATE]))
        .bind(name)
        .fetch_one(&mut **tx)
        .await?;
    Ok(())
}

/// Locks the team of an active token and then the token, so that neither a removal nor a
/// revocation can pass between this check and the write.
async fn writing(tx: &mut Tx, token_id: i64) -> Result<i64> {
    const ACTIVE: &str = "SELECT team_id FROM api_tokens WHERE id = ? AND revoked_at IS NULL";
    let unknown = || StoreError::Unknown("token");
    let team: i64 = sqlx::query_scalar(ACTIVE)
        .bind(token_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(unknown)?;
    sqlx::query(sql(&[
        "SELECT id FROM teams WHERE id = ? AND removed_at IS NULL",
        FOR_UPDATE,
    ]))
    .bind(team)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(unknown)?;
    sqlx::query(sql(&[ACTIVE, FOR_UPDATE]))
        .bind(token_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(unknown)?;
    Ok(team)
}

/// Locks the row of a service and returns its owner.
async fn lock_service(tx: &mut Tx, service: &str) -> Result<Option<i64>> {
    let owner: Option<Option<i64>> = sqlx::query_scalar(sql(&[
        "SELECT team_id FROM services WHERE name = ?",
        FOR_UPDATE,
    ]))
    .bind(service)
    .fetch_optional(&mut **tx)
    .await?;
    owner.ok_or(StoreError::Unknown("service"))
}

/// The stored definition a publication would replace, with its digest when it has one.
async fn previous(
    tx: &mut Tx,
    service: &str,
    version: &str,
    publication: &Publication,
) -> Result<Option<(Option<String>, Option<String>)>> {
    let statement = match publication {
        Publication::Endpoints => {
            "SELECT endpoints AS document, endpoints_sha256 AS sha256 FROM service_versions
              WHERE service = ? AND version = ?"
        }
        Publication::Clients => {
            "SELECT clients AS document, clients_sha256 AS sha256 FROM service_versions
              WHERE service = ? AND version = ?"
        }
        Publication::External(_) => {
            "SELECT document, sha256 FROM external_swaggers
              WHERE service = ? AND version = ? AND provider = ?"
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
    tx: &mut Tx,
    service: &str,
    version: &str,
    publication: &Publication,
    digest: &str,
) -> Result<()> {
    let statement = match publication {
        Publication::Endpoints => {
            "UPDATE service_versions SET endpoints_sha256 = ? WHERE service = ? AND version = ?"
        }
        Publication::Clients => {
            "UPDATE service_versions SET clients_sha256 = ? WHERE service = ? AND version = ?"
        }
        Publication::External(_) => {
            "UPDATE external_swaggers SET sha256 = ?
              WHERE service = ? AND version = ? AND provider = ?"
        }
    };
    let mut query = sqlx::query(statement)
        .bind(digest)
        .bind(service)
        .bind(version);
    if let Publication::External(provider) = publication {
        query = query.bind(provider.as_str());
    }
    query.execute(&mut **tx).await?;
    Ok(())
}

/// Locks a service that the team must own.
async fn owned(tx: &mut Tx, service: &str, team: i64) -> Result<()> {
    if lock_service(tx, service).await? == Some(team) {
        Ok(())
    } else {
        Err(StoreError::NotOwner)
    }
}

/// Copies the failed runs of a service to the archive.
async fn archive_runs(tx: &mut Tx, service: &str, team: &str) -> Result<()> {
    let rows = sqlx::query(
        "SELECT id, version, environment, created_at FROM verification_runs
          WHERE service = ? AND outcome = 'fail'",
    )
    .bind(service)
    .fetch_all(&mut **tx)
    .await?;
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let findings: Vec<Finding> = sqlx::query(
            "SELECT run_id, check_name, status, consumer, provider, call_text,
                    counterpart_version, message
               FROM verification_findings WHERE run_id = ? AND status = 'fail' ORDER BY id",
        )
        .bind(id)
        .fetch_all(&mut **tx)
        .await?
        .iter()
        .map(finding)
        .collect::<Result<_>>()?;
        sqlx::query(
            "INSERT INTO broken_archive
                 (run_id, service, team, version, environment, findings, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(service)
        .bind(team)
        .bind(row.try_get::<String, _>("version")?)
        .bind(row.try_get::<String, _>("environment")?)
        .bind(encode(&findings)?)
        .bind(row.try_get::<i64, _>("created_at")?)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// Deletes a service and everything stored for it, children first.
async fn delete_service(tx: &mut Tx, service: &str) -> Result<()> {
    for statement in [
        "DELETE FROM verification_latest WHERE run_id IN
             (SELECT id FROM verification_runs WHERE service = ?)",
        "DELETE FROM verification_findings WHERE run_id IN
             (SELECT id FROM verification_runs WHERE service = ?)",
        "DELETE FROM verification_runs WHERE service = ?",
        "DELETE FROM publications WHERE service = ?",
        "DELETE FROM deployments WHERE service = ?",
        "DELETE FROM external_swaggers WHERE service = ?",
        "DELETE FROM service_calls WHERE service = ?",
        "DELETE FROM service_versions WHERE service = ?",
        "DELETE FROM faults WHERE service = ?",
        "DELETE FROM services WHERE name = ?",
    ] {
        sqlx::query(statement)
            .bind(service)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Creates the service if it is new, unless its name is already the alias of another one.
async fn ensure_service(tx: &mut Tx, name: &str) -> Result<()> {
    const EXISTS: &str = "SELECT COUNT(*) FROM services WHERE name = ?";
    if count(tx, EXISTS, name).await? > 0 {
        return Ok(());
    }
    lock(tx, "namespace").await?;
    if count(tx, EXISTS, name).await? > 0 {
        return Ok(());
    }
    if count(tx, "SELECT COUNT(*) FROM services WHERE alias = ?", name).await? > 0 {
        return Err(StoreError::NameTaken(name.to_owned()));
    }
    sqlx::query("INSERT INTO services (name, created_at) VALUES (?, ?)")
        .bind(name)
        .bind(now())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Gives a service an alias that is neither the name nor the alias of another one. The caller
/// holds the namespace lock.
async fn give_alias(tx: &mut Tx, service: &ServiceName, alias: &ServiceName) -> Result<()> {
    let taken: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM services WHERE (name = ? OR alias = ?) AND name <> ?",
    )
    .bind(alias.as_str())
    .bind(alias.as_str())
    .bind(service.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if taken > 0 {
        return Err(StoreError::NameTaken(alias.to_string()));
    }
    sqlx::query("UPDATE services SET alias = ? WHERE name = ?")
        .bind(alias.as_str())
        .bind(service.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn record_calls(tx: &mut Tx, service: &str, version: &str, clients: &Value) -> Result<()> {
    sqlx::query("DELETE FROM service_calls WHERE service = ? AND version = ?")
        .bind(service)
        .bind(version)
        .execute(&mut **tx)
        .await?;
    // A longer provider name can match no service.
    for summary in map::summarize(clients)
        .into_iter()
        .filter(|summary| summary.provider.len() <= NAME_MAX)
    {
        sqlx::query(
            "INSERT INTO service_calls (service, version, provider, calls, severity, details)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(service)
        .bind(version)
        .bind(&summary.provider)
        .bind(summary.count)
        .bind(summary.severity.as_str())
        .bind(encode(&summary.details)?)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn add_event(tx: &mut Tx, event: &FaultEvent) -> Result<()> {
    sqlx::query(
        "INSERT INTO fault_events
             (id, service, kind, actor_type, actor, at, severity, affected)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&event.id)
    .bind(&event.service)
    .bind(event.kind.as_str())
    .bind(&event.actor_type)
    .bind(&event.actor)
    .bind(event.at.timestamp_micros())
    .bind(event.severity.map(Severity::as_str))
    .bind(event.affected.as_ref().map(encode).transpose()?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

const INSERT_AUDIT: &str = "INSERT INTO audit_events
        (id, at, actor_type, actor, kind, subject, old_value, new_value)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?)";

async fn insert_audit<'e>(
    executor: impl sqlx::Executor<'e, Database = Db>,
    event: &AuditEvent,
) -> Result<()> {
    sqlx::query(INSERT_AUDIT)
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

async fn revoke_active(tx: &mut Tx, team_id: i64) -> Result<bool> {
    let done =
        sqlx::query("UPDATE api_tokens SET revoked_at = ? WHERE team_id = ? AND revoked_at IS NULL")
            .bind(now())
            .bind(team_id)
            .execute(&mut **tx)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// Stores a token of a team that has no active one. The team row is locked by the caller.
async fn insert_token(tx: &mut Tx, team_id: i64, token_hash: &[u8]) -> Result<i64> {
    let active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM api_tokens WHERE team_id = ? AND revoked_at IS NULL",
    )
    .bind(team_id)
    .fetch_one(&mut **tx)
    .await?;
    if active > 0 {
        return Err(StoreError::Exists("active token for this team"));
    }
    let done =
        sqlx::query("INSERT INTO api_tokens (team_id, token_hash, created_at) VALUES (?, ?, ?)")
            .bind(team_id)
            .bind(token_hash)
            .bind(now())
            .execute(&mut **tx)
            .await?;
    Ok(inserted_id(&done))
}

async fn lock_user(tx: &mut Tx, username: &Username) -> Result<i64> {
    sqlx::query_scalar(sql(&["SELECT id FROM users WHERE username = ?", FOR_UPDATE]))
        .bind(username.as_str())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(StoreError::Unknown("user"))
}

async fn end_sessions(tx: &mut Tx, user_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Clone, Copy)]
enum Change {
    Role(Role),
    Disabled(bool),
}

impl SqlStore {
    async fn begin(&self) -> Result<Tx> {
        Ok(self.pool.begin_with(BEGIN).await?)
    }

    /// Closes every connection.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Starts a transaction that holds the row of a team which is not removed.
    async fn lock_team(&self, team: &TeamName) -> Result<(Tx, i64)> {
        let mut tx = self.begin().await?;
        let id = sqlx::query_scalar(sql(&[
            "SELECT id FROM teams WHERE name = ? AND removed_at IS NULL",
            FOR_UPDATE,
        ]))
        .bind(team.as_str())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::Unknown("team"))?;
        Ok((tx, id))
    }

    async fn service_known(&self, name: &str) -> Result<bool> {
        let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services WHERE name = ?")
            .bind(name)
            .fetch_one(&self.pool)
            .await?;
        Ok(found > 0)
    }

    /// The name of the service with this name or alias (a name wins) and its alias.
    async fn names_of(&self, name: &ServiceName) -> Result<(String, String)> {
        let row = sqlx::query(
            "SELECT name, alias FROM services WHERE name = ? OR alias = ?
              ORDER BY (name = ?) DESC LIMIT 1",
        )
        .bind(name.as_str())
        .bind(name.as_str())
        .bind(name.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok((name.to_string(), name.to_string()));
        };
        let found: String = row.try_get("name")?;
        let alias: Option<String> = row.try_get("alias")?;
        let alias = alias.unwrap_or_else(|| found.clone());
        Ok((found, alias))
    }

    async fn change_account(&self, username: &Username, change: Change) -> Result<()> {
        let mut tx = self.begin().await?;
        let admins: Vec<i64> = sqlx::query_scalar(sql(&[
            "SELECT id FROM users WHERE role = 'admin' AND disabled = FALSE ORDER BY id",
            FOR_UPDATE,
        ]))
        .fetch_all(&mut *tx)
        .await?;
        let id = lock_user(&mut tx, username).await?;
        let removes_admin = match change {
            Change::Role(role) => role != Role::Admin,
            Change::Disabled(disabled) => disabled,
        };
        if removes_admin && admins == [id] {
            return Err(StoreError::LastAdmin);
        }
        let query = match change {
            Change::Role(role) => {
                sqlx::query("UPDATE users SET role = ? WHERE id = ?").bind(role.as_str())
            }
            Change::Disabled(disabled) => {
                sqlx::query("UPDATE users SET disabled = ? WHERE id = ?").bind(disabled)
            }
        };
        query.bind(id).execute(&mut *tx).await?;
        if matches!(change, Change::Disabled(true)) {
            end_sessions(&mut tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn active_clients(
        &self,
        service: Option<&str>,
        provider: Option<&(String, String)>,
    ) -> Result<Vec<ActiveClients>> {
        let (first, second) = provider.map(|(a, b)| (a.as_str(), b.as_str())).unzip();
        let rows = sqlx::query(
            "SELECT v.service, v.version, v.clients,
                    (SELECT COUNT(*) FROM service_versions l
                      WHERE l.service = v.service AND l.clients IS NOT NULL
                        AND (l.created_at > v.created_at
                             OR (l.created_at = v.created_at AND l.seq > v.seq))) AS newer
               FROM service_versions v
              WHERE v.clients IS NOT NULL
                AND (? IS NULL OR v.service = ?)
                AND (? IS NULL OR EXISTS (SELECT 1 FROM service_calls c
                      WHERE c.service = v.service AND c.version = v.version
                        AND (c.provider = ? OR c.provider = ?)))
              ORDER BY v.service, v.created_at DESC, v.seq DESC",
        )
        .bind(service)
        .bind(service)
        .bind(first)
        .bind(first)
        .bind(second)
        .fetch_all(&self.pool)
        .await?;
        let mut environments: HashMap<(String, String), Vec<String>> = HashMap::new();
        for row in sqlx::query(
            "SELECT service, version, environment FROM deployments ORDER BY environment",
        )
        .fetch_all(&self.pool)
        .await?
        {
            environments
                .entry((row.try_get("service")?, row.try_get("version")?))
                .or_default()
                .push(row.try_get("environment")?);
        }
        let mut active = Vec::new();
        for row in rows {
            let key: (String, String) = (row.try_get("service")?, row.try_get("version")?);
            let environments = environments.remove(&key).unwrap_or_default();
            let latest = row.try_get::<i64, _>("newer")? == 0;
            if latest || !environments.is_empty() {
                active.push(ActiveClients {
                    service: key.0,
                    version: key.1,
                    latest,
                    environments,
                    definition: decode(&row.try_get::<String, _>("clients")?)?,
                });
            }
        }
        Ok(active)
    }

    async fn findings(
        &self,
        ids: &[i64],
        failed_only: bool,
    ) -> Result<HashMap<i64, Vec<Finding>>> {
        let mut found: HashMap<i64, Vec<Finding>> = HashMap::new();
        if ids.is_empty() {
            return Ok(found);
        }
        let mut query = QueryBuilder::<Db>::new(
            "SELECT run_id, check_name, status, consumer, provider, call_text,
                    counterpart_version, message
               FROM verification_findings WHERE run_id IN (",
        );
        let mut list = query.separated(", ");
        for id in ids {
            list.push_bind(*id);
        }
        query.push(if failed_only {
            ") AND status = 'fail' ORDER BY id"
        } else {
            ") ORDER BY id"
        });
        for row in query.build().fetch_all(&self.pool).await? {
            found
                .entry(row.try_get("run_id")?)
                .or_default()
                .push(finding(&row)?);
        }
        Ok(found)
    }

    /// One publication, whoever makes it.
    async fn store_definition(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        writer: Writing<'_>,
    ) -> Result<()> {
        let text = encode(document)?;
        let digest = definitions::digest(document);
        let mut tx = self.begin().await?;
        // The team and the token of a build, or the account of a browser import.
        let (team, token_id, account_id) = match writer {
            Writing::Token(token_id) => {
                let team = writing(&mut tx, token_id).await?;
                owned(&mut tx, service.as_str(), team).await?;
                (Some(team), Some(token_id), None)
            }
            Writing::Account(username) => {
                ensure_service(&mut tx, service.as_str()).await?;
                lock_service(&mut tx, service.as_str()).await?;
                let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(StoreError::Unknown("user"))?;
                (None, None, Some(id))
            }
        };
        sqlx::query(sql(&[
            INSERT_IGNORE,
            " service_versions (service, version, created_at) VALUES (?, ?, ?)",
        ]))
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(now())
        .execute(&mut *tx)
        .await?;
        let previous = previous(&mut tx, service.as_str(), version.as_str(), publication).await?;
        if let Some((Some(old), None)) = &previous
            && definitions::digest(&decode(old)?) == digest
        {
            // Published before the digests were kept: it gets one now, and nothing else.
            set_digest(&mut tx, service.as_str(), version.as_str(), publication, &digest).await?;
            tx.commit().await?;
            return Ok(());
        }
        let replaced = match previous {
            Some((_, Some(old))) if old == digest => return Ok(()),
            Some((Some(old), None)) => Some(definitions::digest(&decode(&old)?)),
            Some((_, old)) => old,
            None => None,
        };
        let (kind, provider) = match publication {
            Publication::Endpoints => ("endpoints", None),
            Publication::Clients => ("clients", None),
            Publication::External(provider) => ("external_swagger", Some(provider.as_str())),
        };
        let column = match publication {
            Publication::Endpoints => Some(
                "UPDATE service_versions SET endpoints = ?, endpoints_at = ?
                  WHERE service = ? AND version = ?",
            ),
            Publication::Clients => Some(
                "UPDATE service_versions SET clients = ?, clients_at = ?
                  WHERE service = ? AND version = ?",
            ),
            Publication::External(_) => None,
        };
        if let Some(update) = column {
            sqlx::query(update)
                .bind(&text)
                .bind(now())
                .bind(service.as_str())
                .bind(version.as_str())
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(UPSERT_EXTERNAL)
                .bind(service.as_str())
                .bind(version.as_str())
                .bind(provider)
                .bind(&text)
                .bind(now())
                .execute(&mut *tx)
                .await?;
        }
        set_digest(&mut tx, service.as_str(), version.as_str(), publication, &digest).await?;
        if let Some(old) = replaced {
            let actor = match (writer, team, token_id) {
                (Writing::Token(_), Some(team), Some(token_id)) => {
                    let name: String = sqlx::query_scalar("SELECT name FROM teams WHERE id = ?")
                        .bind(team)
                        .fetch_one(&mut *tx)
                        .await?;
                    Actor::Team(name, token_id)
                }
                (Writing::Account(username), ..) => Actor::Account(username.to_owned()),
                _ => Actor::Operator,
            };
            let event = AuditEvent::replaced(
                &actor,
                service.as_str(),
                version.as_str(),
                &publication.words(),
                &old,
                &digest,
            );
            insert_audit(&mut *tx, &event).await?;
        }
        if *publication == Publication::Clients {
            record_calls(&mut tx, service.as_str(), version.as_str(), document).await?;
        }
        sqlx::query(
            "INSERT INTO publications
                 (service, version, kind, provider, token_id, account_id, published_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(kind)
        .bind(provider)
        .bind(token_id)
        .bind(account_id)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn run_rows(&self, service: &ServiceName, offset: i64, limit: i64) -> Result<Vec<Run>> {
        let mut runs: Vec<Run> = sqlx::query(
            "SELECT id, version, environment, outcome, created_at FROM verification_runs
              WHERE service = ? ORDER BY id DESC LIMIT ? OFFSET ?",
        )
        .bind(service.as_str())
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Run {
                id: row.try_get("id")?,
                version: row.try_get("version")?,
                environment: row.try_get("environment")?,
                outcome: Status::from_db(&row.try_get::<String, _>("outcome")?),
                created_at: at(row, "created_at")?,
                findings: Vec::new(),
            })
        })
        .collect::<Result<_>>()?;
        let ids: Vec<i64> = runs.iter().map(|run| run.id).collect();
        let mut findings = self.findings(&ids, false).await?;
        for run in &mut runs {
            run.findings = findings.remove(&run.id).unwrap_or_default();
        }
        Ok(runs)
    }

    async fn mark(
        &self,
        service: &ServiceName,
        event: FaultEvent,
        actor: &Actor,
        details: &FaultDetails,
    ) -> Result<()> {
        let mut tx = self.begin().await?;
        match actor.token() {
            Some(token) => {
                let team = writing(&mut tx, token).await?;
                owned(&mut tx, service.as_str(), team).await?;
            }
            None => {
                lock_service(&mut tx, service.as_str()).await?;
            }
        }
        sqlx::query(UPSERT_FAULT)
            .bind(service.as_str())
            .bind(actor.to_string())
            .bind(event.at.timestamp_micros())
            .bind(&details.description)
            .bind(details.severity.as_str())
            .execute(&mut *tx)
            .await?;
        add_event(&mut tx, &event).await?;
        tx.commit().await?;
        Ok(())
    }
}

impl Store for SqlStore {
    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    fn database_status(&self) -> DatabaseStatus {
        DatabaseStatus::Connected(self.info.clone())
    }

    async fn access(&self, token_hash: &[u8], service: &str) -> Result<Option<Access>> {
        let row = sqlx::query(
            "SELECT t.id, t.revoked_at,
                    (SELECT COUNT(*) FROM services s WHERE s.name = ?) AS known,
                    (SELECT COUNT(*) FROM services s
                      WHERE s.name = ? AND s.team_id = t.team_id) AS owned
               FROM api_tokens t WHERE t.token_hash = ?",
        )
        .bind(service)
        .bind(service)
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(Access {
                token_id: row.try_get("id")?,
                revoked: row.try_get::<Option<i64>, _>("revoked_at")?.is_some(),
                known: row.try_get::<i64, _>("known")? > 0,
                owned: row.try_get::<i64, _>("owned")? > 0,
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
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        lock(&mut tx, "namespace").await?;
        let owner: Option<Option<i64>> =
            sqlx::query_scalar("SELECT team_id FROM services WHERE name = ?")
                .bind(service.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let outcome = match owner {
            Some(Some(owner)) if owner != team => return Ok(Registration::OtherTeam),
            Some(Some(_)) => Registration::Owned,
            Some(None) => {
                sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
                    .bind(team)
                    .bind(service.as_str())
                    .execute(&mut *tx)
                    .await?;
                Registration::Registered
            }
            None => {
                ensure_service(&mut tx, service.as_str()).await?;
                sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
                    .bind(team)
                    .bind(service.as_str())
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

    async fn publish(
        &self,
        service: &ServiceName,
        version: &Version,
        publication: &Publication,
        document: &Value,
        token_id: i64,
    ) -> Result<()> {
        self.store_definition(service, version, publication, document, Writing::Token(token_id))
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
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        owned(&mut tx, service.as_str(), team).await?;
        let published: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM service_versions WHERE service = ? AND version = ?",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .fetch_one(&mut *tx)
        .await?;
        if published == 0 {
            return Err(StoreError::Unknown("version"));
        }
        sqlx::query(UPSERT_DEPLOYMENT)
            .bind(service.as_str())
            .bind(environment.as_str())
            .bind(version.as_str())
            .bind(token_id)
            .bind(now())
            .execute(&mut *tx)
            .await?;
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
                created_at: at(row, "created_at")?,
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
              WHERE service = ? ORDER BY created_at DESC, seq DESC",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(VersionInfo {
                version: row.try_get("version")?,
                created_at: at(row, "created_at")?,
                endpoints_published_at: maybe_at(row, "endpoints_at")?,
                clients_published_at: maybe_at(row, "clients_at")?,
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
        let statement = match kind {
            DocumentKind::Endpoints => {
                "SELECT endpoints FROM service_versions WHERE service = ? AND version = ?"
            }
            DocumentKind::Clients => {
                "SELECT clients FROM service_versions WHERE service = ? AND version = ?"
            }
        };
        let found: Option<Option<String>> = sqlx::query_scalar(statement)
            .bind(service.as_str())
            .bind(version)
            .fetch_optional(&self.pool)
            .await?;
        found.flatten().map(|text| decode(&text)).transpose()
    }

    async fn external(
        &self,
        service: &ServiceName,
        version: &Version,
        provider: &ProviderName,
    ) -> Result<Option<Value>> {
        let found: Option<String> = sqlx::query_scalar(
            "SELECT document FROM external_swaggers
              WHERE service = ? AND version = ? AND provider = ?",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(provider.as_str())
        .fetch_optional(&self.pool)
        .await?;
        found.map(|text| decode(&text)).transpose()
    }

    async fn deployments(&self, service: &ServiceName) -> Result<Vec<Deployment>> {
        sqlx::query(
            "SELECT environment, version, deployed_at FROM deployments
              WHERE service = ? ORDER BY environment",
        )
        .bind(service.as_str())
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Deployment {
                environment: row.try_get("environment")?,
                version: row.try_get("version")?,
                deployed_at: at(row, "deployed_at")?,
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
            "SELECT version FROM deployments WHERE service = ? AND environment = ?",
        )
        .bind(service.as_str())
        .bind(environment.as_str())
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn latest_endpoints_version(&self, service: &ServiceName) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT version FROM service_versions
              WHERE service = ? AND endpoints IS NOT NULL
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
            "SELECT s.name AS service, v.version, d.version IS NOT NULL AS deployed, v.clients
               FROM services s
               LEFT JOIN deployments d ON d.service = s.name AND d.environment = ?
               JOIN service_versions v ON v.service = s.name AND v.version = COALESCE(d.version,
                    (SELECT l.version FROM service_versions l
                      WHERE l.service = s.name AND l.clients IS NOT NULL
                      ORDER BY l.created_at DESC, l.seq DESC LIMIT 1))
              WHERE EXISTS (SELECT 1 FROM service_calls c
                             WHERE c.service = v.service AND c.version = v.version
                               AND (c.provider = ? OR c.provider = ?))
              ORDER BY s.name",
        )
        .bind(environment.as_str())
        .bind(&names.0)
        .bind(&names.1)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(Consumer {
                service: row.try_get("service")?,
                version: row.try_get("version")?,
                deployed: row.try_get::<i64, _>("deployed")? != 0,
                definition: decode(&row.try_get::<String, _>("clients")?)?,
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
        let mut tx = self.begin().await?;
        let team = writing(&mut tx, token_id).await?;
        owned(&mut tx, service.as_str(), team).await?;
        let done = sqlx::query(
            "INSERT INTO verification_runs
                 (service, version, environment, outcome, token_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(service.as_str())
        .bind(version.as_str())
        .bind(run.environment.as_str())
        .bind(run.outcome.as_str())
        .bind(token_id)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        let id = inserted_id(&done);
        for finding in &run.findings {
            sqlx::query(
                "INSERT INTO verification_findings
                     (run_id, check_name, status, consumer, provider, call_text,
                      counterpart_version, message)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(finding.check.as_str())
            .bind(finding.status.as_str())
            .bind(&finding.consumer)
            .bind(&finding.provider)
            .bind(&finding.call)
            .bind(&finding.counterpart_version)
            .bind(&finding.message)
            .execute(&mut *tx)
            .await?;
        }
        for ((consumer, provider), failed) in verification::pairs(&run.findings) {
            sqlx::query(UPSERT_LATEST)
                .bind(consumer)
                .bind(provider)
                .bind(id)
                .bind(failed)
                .bind(now())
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
            sqlx::query_scalar("SELECT COUNT(*) FROM verification_runs WHERE service = ?")
                .bind(service.as_str())
                .fetch_one(&self.pool)
                .await?;
        Ok((self.run_rows(service, offset, limit).await?, total))
    }

    async fn badge_pairs(&self, service: &ServiceName) -> Result<Vec<BadgePair>> {
        let (name, alias) = self.names_of(service).await?;
        let rows = sqlx::query(
            "SELECT consumer, run_id, failed FROM verification_latest
              WHERE provider = ? OR provider = ?",
        )
        .bind(name)
        .bind(alias)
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

impl AdminStore for SqlStore {
    async fn add_team(&self, team: &TeamName) -> Result<()> {
        let done = sqlx::query(sql(&[INSERT_IGNORE, " teams (name) VALUES (?)"]))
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
        let done =
            sqlx::query("UPDATE api_tokens SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL")
                .bind(now())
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
                created_at: at(row, "created_at")?,
                revoked_at: maybe_at(row, "revoked_at")?,
            })
        })
        .collect()
    }

    async fn teams(&self) -> Result<Vec<TeamOverview>> {
        let mut services: HashMap<i64, Vec<String>> = HashMap::new();
        for row in sqlx::query(
            "SELECT team_id, name FROM services WHERE team_id IS NOT NULL ORDER BY name",
        )
        .fetch_all(&self.pool)
            .await?
        {
            services
                .entry(row.try_get("team_id")?)
                .or_default()
                .push(row.try_get("name")?);
        }
        sqlx::query(
            "SELECT t.id, t.name, t.removed_at, a.id AS token_id,
                    a.created_at AS token_created_at
               FROM teams t
               LEFT JOIN api_tokens a ON a.team_id = t.id AND a.revoked_at IS NULL
              ORDER BY t.name",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            let id: Option<i64> = row.try_get("token_id")?;
            let created_at = maybe_at(row, "token_created_at")?;
            Ok(TeamOverview {
                name: row.try_get("name")?,
                removed: row.try_get::<Option<i64>, _>("removed_at")?.is_some(),
                services: services.remove(&row.try_get("id")?).unwrap_or_default(),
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
        lock(&mut tx, "namespace").await?;
        let services: Vec<String> = sqlx::query_scalar(sql(&[
            "SELECT name FROM services WHERE team_id = ? ORDER BY name",
            FOR_UPDATE,
        ]))
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        for service in &services {
            archive_runs(&mut tx, service, team.as_str()).await?;
            delete_service(&mut tx, service).await?;
        }
        sqlx::query("UPDATE teams SET removed_at = ? WHERE id = ?")
            .bind(now())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let removed = Some(services.join(", ")).filter(|list| !list.is_empty());
        let event = AuditEvent::new(actor, AuditKind::TeamRemoved, team.as_str(), removed, None);
        insert_audit(&mut *tx, &event).await?;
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
            Some(owner) => sqlx::query_scalar("SELECT name FROM teams WHERE id = ?")
                .bind(owner)
                .fetch_optional(&mut *tx)
                .await?,
            None => None,
        };
        sqlx::query("UPDATE services SET team_id = ? WHERE name = ?")
            .bind(id)
            .bind(service.as_str())
            .execute(&mut *tx)
            .await?;
        let event = AuditEvent::new(
            actor,
            AuditKind::ServiceReassigned,
            service.as_str(),
            old,
            Some(team.to_string()),
        );
        insert_audit(&mut *tx, &event).await?;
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
            "SELECT t.name FROM api_tokens a JOIN teams t ON t.id = a.team_id WHERE a.id = ?",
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

impl AccountStore for SqlStore {
    async fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<()> {
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, created_at) VALUES (?, ?, ?, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .bind(now())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("account"));
        }
        Ok(())
    }

    async fn add_user(&self, username: &Username, password_hash: &str, role: Role) -> Result<()> {
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, must_change_password, created_at)
              VALUES (?, ?, ?, TRUE, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .bind(now())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("account"));
        }
        Ok(())
    }

    async fn credentials(&self, username: &Username) -> Result<Option<Credentials>> {
        sqlx::query(
            "SELECT id, password_hash, role, disabled, must_change_password
               FROM users WHERE username = ?",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            Ok(Credentials {
                user_id: row.try_get("id")?,
                password_hash: row.try_get("password_hash")?,
                role: role(&row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
            })
        })
        .transpose()
    }

    async fn users(&self) -> Result<Vec<User>> {
        sqlx::query(
            "SELECT username, role, disabled, must_change_password, created_at
               FROM users ORDER BY username",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(User {
                username: row.try_get("username")?,
                role: role(row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
                created_at: at(row, "created_at")?,
            })
        })
        .collect()
    }

    async fn set_role(&self, username: &Username, role: Role) -> Result<()> {
        self.change_account(username, Change::Role(role)).await
    }

    async fn set_disabled(&self, username: &Username, disabled: bool) -> Result<()> {
        self.change_account(username, Change::Disabled(disabled))
            .await
    }

    async fn set_temporary_password(&self, username: &Username, password_hash: &str) -> Result<()> {
        let mut tx = self.begin().await?;
        let id = lock_user(&mut tx, username).await?;
        sqlx::query(
            "UPDATE users SET password_hash = ?, must_change_password = TRUE WHERE id = ?",
        )
        .bind(password_hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        end_sessions(&mut tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn change_password(
        &self,
        user_id: i64,
        session_id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> Result<bool> {
        let mut tx = self.begin().await?;
        let done = sqlx::query(
            "UPDATE users SET password_hash = ?, must_change_password = FALSE
              WHERE id = ? AND password_hash = ? AND disabled = FALSE",
        )
        .bind(new_hash)
        .bind(user_id)
        .bind(old_hash)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id <> ?")
            .bind(user_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        let mut tx = self.begin().await?;
        // The row lock makes a concurrent reset or disabling wait, so that it also ends this
        // session.
        let current: Option<i64> = sqlx::query_scalar(sql(&[
            "SELECT id FROM users WHERE id = ? AND password_hash = ? AND disabled = FALSE",
            FOR_UPDATE,
        ]))
        .bind(session.user_id)
        .bind(session.password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if current.is_none() {
            return Ok(false);
        }
        if let Some(replaced) = session.replaces {
            sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
                .bind(replaced)
                .execute(&mut *tx)
                .await?;
        }
        let created = now();
        sqlx::query(
            "INSERT INTO sessions (user_id, token_hash, csrf_hash, last_seen_at, expires_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(session.user_id)
        .bind(session.token_hash)
        .bind(session.csrf_hash)
        .bind(created)
        .bind(created.saturating_add(micros(session.lifetime)))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn session(&self, token_hash: &[u8]) -> Result<Option<SessionRecord>> {
        sqlx::query(
            "SELECT s.id, s.user_id, s.csrf_hash, s.last_seen_at, s.expires_at,
                    u.username, u.role, u.disabled, u.must_change_password
               FROM sessions s JOIN users u ON u.id = s.user_id
              WHERE s.token_hash = ?",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            Ok(SessionRecord {
                id: row.try_get("id")?,
                user_id: row.try_get("user_id")?,
                username: row.try_get("username")?,
                role: role(&row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
                csrf_hash: row.try_get("csrf_hash")?,
                last_seen_at: at(&row, "last_seen_at")?,
                expires_at: at(&row, "expires_at")?,
                now: Utc::now(),
            })
        })
        .transpose()
    }

    async fn touch_session(&self, id: i64) -> Result<()> {
        sqlx::query("UPDATE sessions SET last_seen_at = ? WHERE id = ?")
            .bind(now())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_session(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge_sessions(&self, idle: Duration) -> Result<()> {
        let now = now();
        sqlx::query("DELETE FROM sessions WHERE expires_at <= ? OR last_seen_at <= ?")
            .bind(now)
            .bind(now.saturating_sub(micros(idle)))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn bootstrap_admin(&self, username: &Username, password_hash: &str) -> Result<bool> {
        let mut tx = self.begin().await?;
        lock(&mut tx, "bootstrap").await?;
        let admins: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
            .fetch_one(&mut *tx)
            .await?;
        if admins > 0 {
            return Ok(false);
        }
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, must_change_password, created_at)
              VALUES (?, ?, 'admin', TRUE, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(done.rows_affected() > 0)
    }
}

impl MapStore for SqlStore {
    async fn set_alias(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: Option<i64>,
    ) -> Result<()> {
        let mut tx = self.begin().await?;
        let team = match token_id {
            Some(token) => Some(writing(&mut tx, token).await?),
            None => None,
        };
        lock(&mut tx, "namespace").await?;
        if let Some(team) = team {
            owned(&mut tx, service.as_str(), team).await?;
        }
        if let Some(alias) = alias {
            ensure_service(&mut tx, service.as_str()).await?;
            give_alias(&mut tx, service, alias).await?;
        } else {
            sqlx::query("UPDATE services SET alias = NULL WHERE name = ?")
                .bind(service.as_str())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn resolve_name(&self, name: &ServiceName) -> Result<Option<ServiceName>> {
        let (found, _) = self.names_of(name).await?;
        let known = self.service_known(&found).await?;
        Ok(ServiceName::new(found).ok().filter(|_| known))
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
        let calls = sqlx::query(
            "SELECT c.service, c.provider, c.calls, c.details
               FROM service_calls c
               JOIN service_versions v ON v.service = c.service AND v.version = c.version
              WHERE NOT EXISTS (SELECT 1 FROM service_versions l
                     WHERE l.service = v.service AND l.clients IS NOT NULL
                       AND (l.created_at > v.created_at
                            OR (l.created_at = v.created_at AND l.seq > v.seq)))
              ORDER BY c.service, c.provider",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(RawCall {
                caller: row.try_get("service")?,
                provider: row.try_get("provider")?,
                count: row.try_get("calls")?,
                details: decode(&row.try_get::<String, _>("details")?)?,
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
                    set_at: at(row, "set_at")?,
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
        let mut tx = self.begin().await?;
        if let Some(token) = actor.token() {
            let team = writing(&mut tx, token).await?;
            owned(&mut tx, service.as_str(), team).await?;
        }
        let done = sqlx::query("DELETE FROM faults WHERE service = ?")
            .bind(service.as_str())
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() > 0 {
            let event = FaultEvent::new(service.as_str(), EventKind::Clear, actor, None);
            add_event(&mut tx, &event).await?;
            tx.commit().await?;
            return Ok(true);
        }
        drop(tx);
        if self.service_known(service.as_str()).await? {
            Ok(false)
        } else {
            Err(StoreError::Unknown("service"))
        }
    }
}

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
