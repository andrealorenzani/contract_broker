// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! MySQL implementation. The statements are shared with SQLite (`sql_common.rs`); the few
//! that differ are the constants and the connection below.

use sqlx::{
    ConnectOptions, Connection, Executor,
    mysql::{MySqlConnectOptions, MySqlPoolOptions},
};

use super::{DatabaseInfo, PoolSettings, Result, StoreError};
use crate::model::{DatabaseName, Engine, FaultDetails};

type Db = sqlx::MySql;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/mysql");

const BEGIN: &str = "BEGIN";
const FOR_UPDATE: &str = " FOR UPDATE";
const INSERT_IGNORE: &str = "INSERT IGNORE INTO";
// The upsert takes the exclusive lock at once: no deadlock between two attempts.
const LOCK_LIMIT: &str = "INSERT INTO limits (name, state, expires_at) VALUES (?, '', 0)
    ON DUPLICATE KEY UPDATE name = name";
// `run_id` is assigned last: the other columns are compared with the stored one.
const UPSERT_LATEST: &str = "INSERT INTO verification_latest
        (consumer, provider, run_id, failed, created_at) VALUES (?, ?, ?, ?, ?) AS n
    ON DUPLICATE KEY UPDATE
        failed = IF(verification_latest.run_id < n.run_id, n.failed, verification_latest.failed),
        created_at = IF(verification_latest.run_id < n.run_id,
                        n.created_at, verification_latest.created_at),
        run_id = GREATEST(verification_latest.run_id, n.run_id)";
const UPSERT_EXTERNAL: &str = "INSERT INTO external_swaggers
        (service, version, provider, document, updated_at) VALUES (?, ?, ?, ?, ?) AS n
    ON DUPLICATE KEY UPDATE document = n.document, updated_at = n.updated_at";
const UPSERT_DEPLOYMENT: &str = "INSERT INTO deployments
        (service, environment, version, token_id, deployed_at) VALUES (?, ?, ?, ?, ?) AS n
    ON DUPLICATE KEY UPDATE version = n.version, token_id = n.token_id,
                            deployed_at = n.deployed_at";
const UPSERT_FAULT: &str = "INSERT INTO faults (service, set_by, set_at, description, severity)
        VALUES (?, ?, ?, ?, ?) AS n
    ON DUPLICATE KEY UPDATE set_by = n.set_by, set_at = n.set_at,
                            description = n.description, severity = n.severity";

fn inserted_id(done: &sqlx::mysql::MySqlQueryResult) -> i64 {
    i64::try_from(done.last_insert_id()).unwrap_or(i64::MAX)
}

/// Store backed by MySQL.
#[derive(Debug, Clone)]
pub struct MySqlStore {
    pool: sqlx::Pool<Db>,
    info: DatabaseInfo,
}

/// The facts of these options that may be shown.
pub fn info(options: &MySqlConnectOptions) -> DatabaseInfo {
    // The options expose no getters for everything; the URL form does, and only these parts
    // of it are kept.
    let url = options.to_url_lossy();
    DatabaseInfo {
        engine: Engine::Mysql,
        host: url.host_str().unwrap_or_default().to_owned(),
        port: url.port().unwrap_or(3306),
        name: Some(url.path().trim_start_matches('/').to_owned()).filter(|n| !n.is_empty()),
        user: url.username().to_owned(),
    }
}

/// Creates the database when it does not exist; an existing one needs no right to create.
async fn ensure_database(options: &MySqlConnectOptions) -> Result<()> {
    let Err(error) = options.connect().await.map(drop) else {
        return Ok(());
    };
    let code = |error: &sqlx::Error| {
        error
            .as_database_error()
            .and_then(|e| e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
            .map(sqlx::mysql::MySqlDatabaseError::number)
    };
    // 1049: unknown database. 1044 is also answered for a missing one without rights on it.
    if !matches!(code(&error), Some(1049 | 1044)) {
        return Err(error.into());
    }
    let name = info(options).name.unwrap_or_default();
    let name = DatabaseName::new(&name).map_err(|e| StoreError::Backend(e.to_string()))?;
    // The same options on a schema every account may open. They are not rebuilt from their URL
    // form, which does not keep the path of a certificate authority.
    let mut admin = options
        .clone()
        .database("information_schema")
        .connect()
        .await?;
    // `DatabaseName` allows only characters that need no escaping inside the quotes.
    let create = format!("CREATE DATABASE IF NOT EXISTS `{}`", name.as_str());
    let created = admin.execute(sqlx::AssertSqlSafe(create)).await;
    admin.close().await?;
    match created {
        Ok(_) => Ok(()),
        Err(error) if matches!(code(&error), Some(1044 | 1227)) => Err(StoreError::Backend(
            "the account may not create the database: it needs the CREATE right".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

impl MySqlStore {
    /// Creates the database if it is missing, connects and applies the migrations.
    pub async fn connect_with(
        options: MySqlConnectOptions,
        settings: PoolSettings,
    ) -> Result<Self> {
        let info = info(&options);
        ensure_database(&options).await?;
        let pool = MySqlPoolOptions::new()
            .max_connections(settings.max_connections)
            .acquire_timeout(settings.acquire_timeout)
            .after_connect(|connection, _| {
                Box::pin(async move {
                    connection
                        .execute("SET SESSION TRANSACTION ISOLATION LEVEL READ COMMITTED")
                        .await?;
                    Ok(())
                })
            })
            .connect_with(options)
            .await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool, info })
    }
}

type SqlStore = MySqlStore;

include!("sql_common.rs");
