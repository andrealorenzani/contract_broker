// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Wiring of the executable: logging, database, HTTP server and administration.

use std::{
    future::Future,
    io::{Read, Write},
    sync::Arc,
};

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::{
    account::{self, HashError, Passwords},
    admin::{self, AdminError},
    api::{self, AppState},
    config::{Cli, Command, RuntimeSettings, ServeArgs},
    model::{Username, UsernameError},
    store::{AccountStore, Broker, StoreError, postgres::PgStore, postgres::PoolSettings},
    transport::{self, Limits, Mode, TransportError},
};

/// A failure that stops the executable.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// No database was configured.
    #[error("set the environment variable CONTRACTBROKER_DATABASE_URL or pass --database-url")]
    NoDatabase,
    /// The database could not be reached or prepared.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The listener settings, the certificate or the key were refused.
    #[error(transparent)]
    Transport(#[from] TransportError),
    /// The password of the initial administrator could not be hashed.
    #[error(transparent)]
    Hash(#[from] HashError),
    /// The name of the initial administrator was refused.
    #[error(transparent)]
    Username(#[from] UsernameError),
    /// Network failure.
    #[error("cannot serve HTTP: {0}")]
    Io(#[from] std::io::Error),
    /// An administration command failed.
    #[error(transparent)]
    Admin(#[from] AdminError),
}

/// Logs to standard error; `RUST_LOG` changes the level.
pub fn init_logging() {
    // The notices of the database (such as "table already exists") are left out by default.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx::postgres::notice=warn"));
    // A second call (tests) keeps the first subscriber.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();
}

/// Completes on Ctrl-C or, on Unix, on SIGTERM.
pub async fn shutdown_signal() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

/// Creates the first administrator while there is none, and says so without its password.
pub async fn bootstrap<S: AccountStore>(store: &S) -> Result<(), AppError> {
    let username = Username::new(account::INITIAL_USERNAME)?;
    let hash = Passwords::default()
        .hash(account::INITIAL_PASSWORD.to_owned())
        .await?;
    if store.bootstrap_admin(&username, &hash).await? {
        tracing::warn!(
            "created the initial administrator account '{username}': sign in now, as the \
             documentation describes, and change its credentials"
        );
    }
    Ok(())
}

/// Serves the broker on `listener`, in the mode prepared for it, until `shutdown` completes.
pub async fn serve<S: Broker>(
    listener: TcpListener,
    store: S,
    args: &ServeArgs,
    mode: Mode,
    settings: RuntimeSettings,
    shutdown: impl Future<Output = ()> + Send,
) -> Result<(), AppError> {
    let state = AppState {
        settings: Arc::new(settings),
        ..AppState::new(store, args.body_limit)
    };
    let router = api::router(state, args.timeout());
    transport::serve(listener, router, mode, Limits::default(), shutdown).await?;
    Ok(())
}

/// Runs the command line: both modes connect to the database and apply the migrations first. The
/// service checks its transport settings before that, creates the first administrator after it,
/// and only then listens.
pub async fn run(
    cli: Cli,
    shutdown: impl Future<Output = ()> + Send,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let url = cli.database_url.ok_or(AppError::NoDatabase)?;
    match cli.command {
        Command::Serve(args) => {
            let mode = transport::prepare(
                args.listen,
                args.tls_cert.as_deref(),
                args.tls_key.as_deref(),
            )?;
            let settings = RuntimeSettings::new(&args, &url);
            let store = PgStore::connect(&url.0, args.pool()).await?;
            bootstrap(&store).await?;
            let listener = TcpListener::bind(args.listen).await?;
            serve(listener, store, &args, mode, settings, shutdown).await
        }
        Command::Admin { command } => {
            let settings = PoolSettings {
                max_connections: 1,
                ..PoolSettings::default()
            };
            let store = PgStore::connect(&url.0, settings).await?;
            admin::execute(&store, command, input, out).await?;
            store.close().await;
            Ok(())
        }
    }
}
