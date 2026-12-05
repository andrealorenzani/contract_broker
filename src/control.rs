// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What the interface may change about the running broker: the database and the settings file.

use std::time::Duration;

use sqlx::{Connection, PgConnection};

use crate::{
    app, auth,
    error::ApiError,
    settings::{Change, Context, DatabaseConfig, DatabaseSettings},
    store::{backend::Backend, postgres::PgStore, postgres::PoolSettings},
};

/// Prefix of the launch token.
pub const LAUNCH_PREFIX: &str = "cbl_";
/// Longest connection test.
const TEST_TIMEOUT: Duration = Duration::from_secs(5);

/// The error text of a failed connection, without the password.
fn describe(config: &DatabaseConfig, error: String) -> String {
    match config {
        DatabaseConfig::Fields(fields) if !fields.password.is_empty() => {
            error.replace(&fields.password, "<password>")
        }
        _ => error,
    }
}

/// Connects once and runs `SELECT 1`.
pub async fn test_database(config: &DatabaseConfig) -> Result<(), String> {
    let options = config.options().ok_or("invalid database URL")?;
    let attempt = async {
        let mut connection = PgConnection::connect_with(&options).await?;
        sqlx::query("SELECT 1").execute(&mut connection).await?;
        connection.close().await
    };
    match tokio::time::timeout(TEST_TIMEOUT, attempt).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(describe(
            config,
            format!("cannot connect to the database: {error}"),
        )),
        Err(_) => Err("the database did not answer in 5 seconds".to_owned()),
    }
}

/// Connects, applies the migrations and creates the first administrator.
pub async fn open_database(config: &DatabaseConfig, pool: PoolSettings) -> Result<PgStore, String> {
    let options = config.options().ok_or("invalid database URL")?;
    let open = async {
        let store = PgStore::connect_with(options, pool)
            .await
            .map_err(|error| error.to_string())?;
        app::bootstrap(&store)
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(store)
    };
    open.await
        .map_err(|error| describe(config, format!("cannot use the database: {error}")))
}

/// The handle of the running broker given to the set-up and settings routes.
#[derive(Debug)]
pub struct Control {
    /// Sources of the settings.
    pub context: Context,
    /// The store that is replaced when the database changes.
    pub backend: Backend,
    /// Digest of the launch token; only the launcher has one.
    launch: Option<[u8; 32]>,
    pool: PoolSettings,
    /// One change at a time.
    changes: tokio::sync::Mutex<()>,
}

impl Control {
    /// A handle; `launch_token` enables the set-up routes.
    pub fn new(
        context: Context,
        backend: Backend,
        pool: PoolSettings,
        launch_token: Option<&str>,
    ) -> Self {
        Self {
            context,
            backend,
            launch: launch_token.map(auth::hash),
            pool,
            changes: tokio::sync::Mutex::new(()),
        }
    }

    /// Whether the set-up page can be used.
    pub fn has_setup(&self) -> bool {
        self.launch.is_some()
    }

    /// Whether `token` is the launch token. Digests are compared, so the time tells nothing.
    pub fn launch_token_matches(&self, token: &str) -> bool {
        self.launch == Some(auth::hash(token))
    }

    /// Checks the fields without saving anything.
    pub async fn test(&self, fields: DatabaseSettings) -> Result<(), ApiError> {
        fields.validate()?;
        test_database(&DatabaseConfig::Fields(fields))
            .await
            .map_err(ApiError::DatabaseUnreachable)
    }

    /// Tests, connects, saves and replaces the store; nothing is saved when a step fails.
    pub async fn save_database(&self, mut fields: DatabaseSettings) -> Result<(), ApiError> {
        self.context.check_database_editable()?;
        let _one = self.changes.lock().await;
        let mut file = self.context.file()?;
        // An empty password keeps the saved one only for the same server and user, so it is
        // never sent anywhere else.
        if fields.password.is_empty()
            && let Some(old) = &file.database
            && (&old.host, old.port, &old.user) == (&fields.host, fields.port, &fields.user)
        {
            fields.password.clone_from(&old.password);
        }
        self.test(fields.clone()).await?;
        let store = open_database(&DatabaseConfig::Fields(fields.clone()), self.pool)
            .await
            .map_err(ApiError::DatabaseUnreachable)?;
        file.database = Some(fields);
        self.context.save(&file)?;
        self.backend.install(store);
        Ok(())
    }

    /// Saves start-up settings for the next start.
    pub async fn change(&self, change: Change) -> Result<(), ApiError> {
        let _one = self.changes.lock().await;
        Ok(crate::settings::apply(&self.context, change)?)
    }
}
