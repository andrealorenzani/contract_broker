// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What the interface may change about the running broker: the database and the settings file.

use std::net::SocketAddr;

use crate::{
    app, auth,
    error::ApiError,
    model::Engine,
    settings::{Change, Context, DatabaseConfig, DatabaseSettings},
    store::{AnyStore, backend::Backend, postgres::PoolSettings, provision},
};

/// Prefix of the launch token.
pub const LAUNCH_PREFIX: &str = "cbl_";
/// Said when the memory store is asked for on a listener that others can reach.
pub const MEMORY_REFUSED: &str = "the memory store works only when the broker listens on a \
     loopback address (127.0.0.1 or ::1): choose a database engine";

/// Connects once, without changing a database that exists.
pub async fn test_database(config: &DatabaseConfig) -> Result<(), String> {
    provision::test(config).await
}

/// Connects, creates the database if it is missing, prepares it and creates the first
/// administrator.
pub async fn open_database(
    config: &DatabaseConfig,
    pool: PoolSettings,
) -> Result<AnyStore, String> {
    let open = async {
        let store = provision::open(config, pool).await?;
        app::bootstrap(&store)
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(store)
    };
    let store = open
        .await
        .map_err(|error| format!("cannot use the database: {error}"))?;
    if config.engine() == Some(Engine::Memory) {
        tracing::warn!(
            "the memory store keeps nothing after a restart, and the initial administrator is \
             created again at each start"
        );
    }
    Ok(store)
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
    /// The listener is a loopback address, so the memory store may be chosen.
    memory_allowed: bool,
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
            memory_allowed: false,
            changes: tokio::sync::Mutex::new(()),
        }
    }

    /// Lets the memory store be chosen when the broker listens on this address only to the
    /// machine itself.
    pub fn listening_on(mut self, address: SocketAddr) -> Self {
        self.memory_allowed = address.ip().is_loopback();
        self
    }

    /// Whether the memory store may be chosen.
    pub fn memory_allowed(&self) -> bool {
        self.memory_allowed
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
        if fields.engine == Engine::Memory && !self.memory_allowed {
            return Err(ApiError::Invalid(MEMORY_REFUSED.into()));
        }
        test_database(&DatabaseConfig::Fields(Box::new(fields)))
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
            && (
                old.engine,
                &old.host,
                old.port(),
                &old.user,
                &old.contact_points,
            ) == (
                fields.engine,
                &fields.host,
                fields.port(),
                &fields.user,
                &fields.contact_points,
            )
        {
            fields.password.clone_from(&old.password);
        }
        self.test(fields.clone()).await?;
        let store = open_database(&DatabaseConfig::Fields(Box::new(fields.clone())), self.pool)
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
