// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Wiring of the executable: logging, database, HTTP server and administration.

use std::{
    future::Future,
    io::{Read, Write},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::{
    account::{self, HashError, Passwords},
    admin::{self, AdminError},
    api::{self, AppState},
    config::{Cli, Command, RuntimeSettings, ServeArgs},
    control::{Control, MEMORY_REFUSED},
    launcher::{self, Opener, SystemOpener},
    model::{Engine, Username, UsernameError},
    settings::{self, Context, DatabaseConfig, Env, SettingsError},
    store::{
        AccountStore, AnyStore, Broker, StoreError, backend::Backend, postgres::PoolSettings,
        provision,
    },
    transport::{self, Limits, Mode, TransportError, local_cert::LocalCertError},
};

/// A failure that stops the executable.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// No database was configured.
    #[error(
        "no database is configured: set the environment variable CONTRACTBROKER_DATABASE_URL, \
         pass --database-url or run `config database set`"
    )]
    NoDatabase,
    /// The settings file or a variable is wrong.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// The memory store on a listener that others can reach.
    #[error("{MEMORY_REFUSED}")]
    MemoryNotLoopback,
    /// The command needs data that outlives the process.
    #[error("the memory store holds its data in the running broker only: nothing to administer")]
    NothingToAdminister,
    /// The launcher serves the local machine only.
    #[error("the launcher listens on a loopback address only (127.0.0.1 or ::1), not on {0}")]
    LauncherAddress(SocketAddr),
    /// The port is busy or may not be used.
    #[error("cannot listen on {address}: {source}")]
    Bind {
        /// The address.
        address: SocketAddr,
        /// Why.
        source: std::io::Error,
    },
    /// The local certificate could not be made.
    #[error(transparent)]
    LocalCertificate(#[from] LocalCertError),
    /// The operating system gave no random bytes.
    #[error("no random numbers from the operating system: {0}")]
    Random(#[from] rand::rngs::SysError),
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
    state: AppState<S>,
    request_timeout: Duration,
    mode: Mode,
    shutdown: impl Future<Output = ()> + Send,
) -> Result<(), AppError> {
    let router = api::router(state, request_timeout);
    transport::serve(listener, router, mode, Limits::default(), shutdown).await?;
    Ok(())
}

/// The sources of the settings for this command line and environment.
pub fn context(cli: &Cli, env: Env) -> Context {
    let flags = match &cli.command {
        Some(Command::Serve(args)) => args.clone(),
        _ => ServeArgs::default(),
    };
    Context {
        path: settings::settings_path(cli.settings_file.as_deref(), &env),
        env,
        database_url: cli.database_url.clone(),
        database_allow_unencrypted: cli.database_allow_unencrypted,
        flags,
    }
}

/// Runs the command line with the environment of the process and the system browser.
pub async fn run(
    cli: Cli,
    shutdown: impl Future<Output = ()> + Send,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let context = context(&cli, settings::process_env());
    run_with(cli.command, context, &SystemOpener, shutdown, input, out).await
}

/// Runs one command. `serve` checks its transport settings before it connects and applies the
/// migrations, creates the first administrator after that, and only then listens. Without a
/// command the launcher starts, which also works without a database.
pub async fn run_with(
    command: Option<Command>,
    context: Context,
    opener: &dyn Opener,
    shutdown: impl Future<Output = ()> + Send,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    match command {
        None => launcher::run(context, opener, out, shutdown).await,
        Some(Command::Serve(_)) => run_service(context, shutdown).await,
        Some(Command::Admin { command }) => {
            let database = context.effective()?.database.ok_or(AppError::NoDatabase)?;
            let settings = PoolSettings {
                max_connections: 1,
                ..PoolSettings::default()
            };
            if database.value.engine() == Some(Engine::Memory) {
                return Err(AppError::NothingToAdminister);
            }
            let store = connect(&database.value, settings).await?;
            admin::execute(&store, command, input, out).await?;
            store.close().await;
            Ok(())
        }
        Some(Command::Config { command }) => {
            Ok(admin::configure(&context, command, input, out).await?)
        }
    }
}

async fn run_service(
    context: Context,
    shutdown: impl Future<Output = ()> + Send,
) -> Result<(), AppError> {
    let effective = context.effective()?;
    let database = effective.database.clone().ok_or(AppError::NoDatabase)?;
    let address = effective.listen.value;
    let mode = transport::prepare(effective.certificate(), effective.key())?;
    let memory = database.value.engine() == Some(Engine::Memory);
    // The address that shows how far the broker is reachable: any listener beyond loopback.
    let widest = effective
        .http_listen
        .as_ref()
        .map(|http| http.value)
        .filter(|http| !http.ip().is_loopback())
        .unwrap_or(address);
    if memory && !widest.ip().is_loopback() {
        return Err(AppError::MemoryNotLoopback);
    }
    let store = connect(&database.value, effective.pool()).await?;
    bootstrap(&store).await?;
    if memory {
        tracing::warn!(
            "the memory store keeps nothing after a restart, and the initial administrator is \
             created again at each start"
        );
    }
    let listener = bind(address).await?;
    // The further plain listener for token calls, when one is set.
    let plain = match &effective.http_listen {
        Some(http) => Some(bind(http.value).await?),
        None => None,
    };
    let settings = RuntimeSettings::new(&effective);
    let backend = Backend::connected(store);
    let control =
        Control::new(context, backend.clone(), effective.pool(), None).listening_on(widest);
    let state = AppState {
        settings: Arc::new(settings),
        control: Some(Arc::new(control)),
        ..AppState::new(backend, effective.body_limit.value)
    };
    let Some(plain) = plain else {
        return serve(listener, state, effective.timeout(), mode, shutdown).await;
    };
    let router = api::router(state, effective.timeout());
    let (stop, stopped) = tokio::sync::watch::channel(false);
    // Both listeners end on the one shutdown signal.
    let stopping = |mut stopped: tokio::sync::watch::Receiver<bool>| async move {
        // An error means the sender is gone, which also ends the listener.
        let _ = stopped.wait_for(|stop| *stop).await;
    };
    let signal = async {
        shutdown.await;
        let _ = stop.send(true);
        Ok(())
    };
    tokio::try_join!(
        signal,
        transport::serve(
            listener,
            router.clone(),
            mode,
            Limits::default(),
            stopping(stopped.clone()),
        ),
        transport::serve(
            plain,
            router,
            Mode::Plain,
            Limits::default(),
            stopping(stopped),
        ),
    )?;
    Ok(())
}

async fn bind(address: SocketAddr) -> Result<TcpListener, AppError> {
    TcpListener::bind(address)
        .await
        .map_err(|source| AppError::Bind { address, source })
}

async fn connect(database: &DatabaseConfig, pool: PoolSettings) -> Result<AnyStore, AppError> {
    Ok(provision::open(database, pool)
        .await
        .map_err(StoreError::Backend)?)
}
