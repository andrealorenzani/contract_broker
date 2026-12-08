// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Wiring of the executable: logging, database, HTTP server and administration.

use std::{
    future::Future,
    io::{IsTerminal, Read, Write},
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
    config::{
        AdminCommand, Cli, Command, ConfigCommand, DatabaseCommand, RuntimeSettings, ServeArgs,
        UserCommand,
    },
    control::{self, Control, MEMORY_REFUSED},
    health::{self, HealthError},
    launcher::{self, Opener, SystemOpener},
    model::{Engine, Username, UsernameError},
    retention,
    settings::{self, Context, DatabaseConfig, Env, SettingsError},
    store::{
        AccountStore, AnyStore, Broker, PoolSettings, StoreError, backend::Backend, provision,
    },
    transport::{self, HostNames, Limits, Mode, TransportError, local_cert::LocalCertError},
};
use chrono::Utc;
use time::OffsetDateTime;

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
    /// The certificate command failed.
    #[error(transparent)]
    Issue(#[from] transport::issue::IssueError),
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
    /// The running broker did not answer that it is healthy.
    #[error(transparent)]
    Health(#[from] HealthError),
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
    let colour = std::io::stderr().is_terminal();
    let _ = logger(filter, colour, std::io::stderr).try_init();
}

/// The log writer; colour codes only for a terminal.
fn logger<W>(
    filter: EnvFilter,
    colour: bool,
    writer: W,
) -> tracing_subscriber::fmt::SubscriberBuilder<
    tracing_subscriber::fmt::format::DefaultFields,
    tracing_subscriber::fmt::format::Format,
    EnvFilter,
    W,
>
where
    W: for<'a> tracing_subscriber::fmt::MakeWriter<'a> + 'static,
{
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(colour)
        .with_writer(writer)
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
    let typed = typed_password(
        cli.command.as_ref(),
        std::io::stdin().is_terminal(),
        |prompt| rpassword::prompt_password(prompt),
    )?;
    let mut line = typed.as_deref().map(str::as_bytes);
    let input: &mut dyn Read = match &mut line {
        Some(bytes) => bytes,
        None => input,
    };
    run_with(cli.command, context, &SystemOpener, shutdown, input, out).await
}

/// The password of a command that needs one, asked without showing it when standard input is a
/// terminal. `None`: the command reads the first line of its input, as when it is piped.
fn typed_password(
    command: Option<&Command>,
    terminal: bool,
    prompt: impl FnOnce(&str) -> std::io::Result<String>,
) -> std::io::Result<Option<String>> {
    let label = match command {
        Some(Command::Admin {
            command:
                AdminCommand::User {
                    command: UserCommand::Add { .. } | UserCommand::SetPassword { .. },
                },
        }) => "Password: ",
        Some(Command::Config {
            command:
                ConfigCommand::Database {
                    command: DatabaseCommand::Set(args),
                },
        }) if args.has_password() => "Database password: ",
        _ => return Ok(None),
    };
    if terminal {
        prompt(label).map(Some)
    } else {
        Ok(None)
    }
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
        // On the heap: the service and the drivers under it are too large for a small stack.
        Some(Command::Serve(_)) => Box::pin(run_service(context, shutdown)).await,
        Some(Command::Certificate(args)) => {
            let path = context.path.as_deref();
            Ok(transport::issue::run(
                &args,
                path,
                OffsetDateTime::now_utc(),
                out,
            )?)
        }
        Some(Command::Health) => {
            let mut effective = context.effective()?;
            context.use_default_pair(&mut effective);
            health::probe(effective.listen.value, effective.certificate()).await?;
            Ok(writeln!(out, "healthy")?)
        }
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
    let mut effective = context.effective()?;
    context.use_default_pair(&mut effective);
    let database = effective.database.clone().ok_or(AppError::NoDatabase)?;
    let address = effective.listen.value;
    // The plain listener is for this machine only; an old setting for another address stops here.
    if let Some(http) = &effective.http_listen {
        transport::check_plain_address(http.value)?;
    }
    let (mode, certificates) =
        transport::prepare_reloadable(effective.certificate(), effective.key())?;
    if let Some(certificates) = &certificates {
        certificates.check_start(Utc::now())?;
    }
    let memory = database.value.engine() == Some(Engine::Memory);
    // The main listener shows how far the broker is reachable: the plain one is loopback only.
    if memory && !address.ip().is_loopback() {
        return Err(AppError::MemoryNotLoopback);
    }
    let store = connect(&database.value, effective.pool()).await?;
    bootstrap(&store).await?;
    control::clean(&store).await;
    if memory {
        tracing::warn!(
            "the memory store keeps nothing after a restart, and the initial administrator is \
             created again at each start"
        );
    }
    let listener = bind(address).await?;
    // The further plain listener (127.0.0.1 only), when one is set.
    let plain = match &effective.http_listen {
        Some(http) => Some(bind(http.value).await?),
        None => None,
    };
    let settings = RuntimeSettings::new(&effective);
    let backend = Backend::connected(store);
    let _retention = retention::spawn(backend.clone());
    let hosts = HostNames::new(effective.allowed_hosts.clone());
    let control = Control::new(context, backend.clone(), effective.pool(), None)
        .listening_on(address)
        .with_hosts(hosts.clone())
        .with_certificates(certificates);
    let state = AppState {
        settings: Arc::new(settings),
        control: Some(Arc::new(control)),
        proxies: effective.trusted_proxies.clone().into(),
        ..AppState::new(backend, effective.body_limit.value)
    };
    let router = api::router(state, effective.timeout());
    let Some(plain) = plain else {
        let limits = Limits::default();
        transport::serve_with(listener, router, mode, limits, hosts, shutdown).await?;
        return Ok(());
    };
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
        transport::serve_with(
            listener,
            router.clone(),
            mode,
            Limits::default(),
            hosts.clone(),
            stopping(stopped.clone()),
        ),
        transport::serve_with(
            plain,
            router,
            Mode::Plain,
            Limits::default(),
            hosts,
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

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    // covers: REQ-083
    #[test]
    fn a_terminal_is_asked_for_the_password_and_a_pipe_is_not() {
        let command = |words: &[&str]| {
            Cli::try_parse_from([&["contract_broker"], words].concat())
                .unwrap()
                .command
        };
        let hidden = |label: &str| Ok(format!("typed at {label}"));
        for words in [
            &["admin", "user", "set-password", "ada"][..],
            &["admin", "user", "add", "ada", "reader"],
            &["config", "database", "set", "--host", "h"],
        ] {
            let command = command(words);
            let typed = typed_password(command.as_ref(), true, hidden).unwrap();
            assert!(typed.unwrap().contains("assword"), "{words:?}");
            // Piped input is left for the command to read.
            let piped = typed_password(command.as_ref(), false, hidden).unwrap();
            assert_eq!(piped, None, "{words:?}");
        }
        for words in [
            &["admin", "user", "list"][..],
            &[
                "config", "database", "set", "--engine", "sqlite", "--file", "f",
            ],
        ] {
            let typed = typed_password(command(words).as_ref(), true, hidden).unwrap();
            assert_eq!(typed, None, "{words:?}");
        }
    }

    #[derive(Clone, Default)]
    struct Written(Arc<std::sync::Mutex<Vec<u8>>>);

    impl Write for Written {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // covers: REQ-103
    #[test]
    fn log_lines_have_colour_codes_on_a_terminal_only() {
        for colour in [false, true] {
            let written = Written::default();
            let writer = written.clone();
            let subscriber =
                logger(EnvFilter::new("info"), colour, move || writer.clone()).finish();
            tracing::subscriber::with_default(subscriber, || tracing::info!("a line"));
            let text = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
            assert!(text.contains("a line"), "{text}");
            assert_eq!(text.contains('\u{1b}'), colour, "{text:?}");
        }
    }
}
