// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! SQLite implementation: one file. The statements are shared with MySQL (`sql_common.rs`);
//! the few that differ are the constants and the connection below.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

use super::{DatabaseInfo, PoolSettings, Result, StoreError};
use crate::model::{Engine, FaultDetails};

type Db = sqlx::Sqlite;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/sqlite");

// The write lock is taken at the start, so another process cannot slip in between a read and
// the write that depends on it.
const BEGIN: &str = "BEGIN IMMEDIATE";
const FOR_UPDATE: &str = "";
const INSERT_IGNORE: &str = "INSERT OR IGNORE INTO";
const UPSERT_EXTERNAL: &str = "INSERT INTO external_swaggers
        (service, version, provider, document, updated_at) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (service, version, provider)
    DO UPDATE SET document = excluded.document, updated_at = excluded.updated_at";
const UPSERT_DEPLOYMENT: &str = "INSERT INTO deployments
        (service, environment, version, token_id, deployed_at) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (service, environment)
    DO UPDATE SET version = excluded.version, token_id = excluded.token_id,
                  deployed_at = excluded.deployed_at";
const UPSERT_FAULT: &str = "INSERT INTO faults (service, set_by, set_at, description, severity)
        VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (service)
    DO UPDATE SET set_by = excluded.set_by, set_at = excluded.set_at,
                  description = excluded.description, severity = excluded.severity";

const UPSERT_LATEST: &str = "INSERT INTO verification_latest
        (consumer, provider, run_id, failed, created_at) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (consumer, provider)
    DO UPDATE SET run_id = excluded.run_id, failed = excluded.failed,
                  created_at = excluded.created_at
     WHERE verification_latest.run_id < excluded.run_id";

const LOCK_LIMIT: &str = "INSERT INTO limits (name, state, expires_at) VALUES (?, '', 0)
    ON CONFLICT (name) DO UPDATE SET name = excluded.name";

fn inserted_id(done: &sqlx::sqlite::SqliteQueryResult) -> i64 {
    done.last_insert_rowid()
}

/// Store backed by one SQLite file.
#[derive(Debug, Clone)]
pub struct SqliteStore {
    pool: sqlx::Pool<Db>,
    info: DatabaseInfo,
}

/// The facts of this file that may be shown.
pub fn info(file: &Path) -> DatabaseInfo {
    DatabaseInfo {
        engine: Engine::Sqlite,
        host: String::new(),
        port: 0,
        name: Some(file.display().to_string()),
        user: String::new(),
    }
}

impl SqliteStore {
    /// Opens the file, creating it if it is missing, and applies the migrations. Its folder
    /// must exist.
    pub async fn open(file: &Path, settings: PoolSettings) -> Result<Self> {
        let folder = file.parent().filter(|f| !f.as_os_str().is_empty());
        if folder.is_some_and(|folder| !folder.is_dir()) {
            return Err(StoreError::Backend(
                "the folder of the SQLite file does not exist".into(),
            ));
        }
        let options = SqliteConnectOptions::new()
            .filename(file)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(settings.acquire_timeout)
            .foreign_keys(true);
        // One connection: SQLite has one writer anyway.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(settings.acquire_timeout)
            .connect_with(options)
            .await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self {
            pool,
            info: info(file),
        })
    }
}

type SqlStore = SqliteStore;

include!("sql_common.rs");

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    // covers: REQ-159
    #[tokio::test]
    async fn a_definition_stored_without_a_digest_is_compared_once() {
        let file = std::env::temp_dir().join(format!("cb-digest-{}.db", uuid::Uuid::now_v7()));
        let settings = PoolSettings {
            max_connections: 1,
            statement_timeout: Duration::from_secs(5),
            acquire_timeout: Duration::from_secs(5),
        };
        let store = SqliteStore::open(&file, settings).await.unwrap();
        let team = TeamName::new("red").unwrap();
        store.add_team(&team).await.unwrap();
        let token = store.add_token(&team, &[1; 32]).await.unwrap();
        let service = ServiceName::new("billing").unwrap();
        let one = Version::new("1").unwrap();
        store.register(&service, None, token).await.unwrap();
        let publish = async |document: Value| {
            let kind = Publication::Endpoints;
            store
                .publish(&service, &one, &kind, &document, token)
                .await
                .unwrap();
        };
        publish(serde_json::json!({"openapi": "3.0.3"})).await;
        for (document, recorded) in [("3.0.3", 0), ("3.1.0", 1)] {
            sqlx::query("UPDATE service_versions SET endpoints_sha256 = NULL")
                .execute(&store.pool)
                .await
                .unwrap();
            publish(serde_json::json!({"openapi": document})).await;
            let kind = Some(AuditKind::VersionChanged);
            let events = store.audit_events(kind, None, 10).await.unwrap();
            assert_eq!(events.len(), recorded);
        }
        store.pool.close().await;
        let _ = std::fs::remove_file(file);
    }
}
