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

// The methods, one file per trait; the helpers above are shared by all of them.
include!("sql_common/shared.rs");
include!("sql_common/store.rs");
include!("sql_common/admin.rs");
include!("sql_common/account.rs");
include!("sql_common/map.rs");
include!("sql_common/history.rs");
include!("sql_common/security.rs");
include!("sql_common/retention.rs");
