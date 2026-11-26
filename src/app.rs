// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Wiring of the executable: logging, database, HTTP server and administration.

use std::{future::Future, io::Write, sync::Arc};

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::{
    admin::{self, AdminError},
    api::{self, AppState},
    config::{Cli, Command, ServeArgs},
    store::{Store, StoreError, postgres::PgStore, postgres::PoolSettings},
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

/// Serves HTTP on `listener` until `shutdown` completes.
pub async fn serve<S: Store>(
    listener: TcpListener,
    store: S,
    args: &ServeArgs,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<(), AppError> {
    let state = AppState {
        store: Arc::new(store),
        body_limit: args.body_limit,
    };
    tracing::info!(address = %listener.local_addr()?, "listening");
    axum::serve(listener, api::router(state, args.timeout()))
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}

/// Runs the command line: both modes connect to the database and apply the migrations first.
pub async fn run(
    cli: Cli,
    shutdown: impl Future<Output = ()> + Send + 'static,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let url = cli.database_url.ok_or(AppError::NoDatabase)?;
    match cli.command {
        Command::Serve(args) => {
            let store = PgStore::connect(&url.0, args.pool()).await?;
            let listener = TcpListener::bind(args.listen).await?;
            serve(listener, store, &args, shutdown).await
        }
        Command::Admin { command } => {
            let settings = PoolSettings {
                max_connections: 1,
                ..PoolSettings::default()
            };
            let store = PgStore::connect(&url.0, settings).await?;
            admin::execute(&store, command, out).await?;
            store.close().await;
            Ok(())
        }
    }
}
