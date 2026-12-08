// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Command line and environment settings.

use std::{fmt, net::SocketAddr, path::PathBuf};

use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use crate::{
    model::{Engine, Role, ServiceName, TeamName, Username},
    settings::Effective,
};

/// Default largest request body: 10 MiB.
pub const DEFAULT_BODY_LIMIT: usize = 10 * 1024 * 1024;

/// A database URL. It holds a password, so it is never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(pub String);

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DatabaseUrl(<redacted>)")
    }
}

impl std::str::FromStr for DatabaseUrl {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self(value.to_owned()))
    }
}

/// A numeric address: the loopback rule must not depend on name resolution.
pub fn listen_address(value: &str) -> Result<SocketAddr, String> {
    value.parse().map_err(|_| {
        "use an IP address and a port, such as 127.0.0.1:8080 or [::1]:8080 (host names such as \
         'localhost' are not accepted)"
            .to_owned()
    })
}

/// The broker command line. Without a command the broker starts its interface in the browser.
#[derive(Debug, Parser)]
#[command(name = "contract_broker", version, about)]
pub struct Cli {
    /// Database URL (postgres://, mysql://, sqlite: or redis://); prefer the variable CONTRACTBROKER_DATABASE_URL, which other users cannot
    /// see.
    #[arg(long, global = true)]
    pub database_url: Option<DatabaseUrl>,
    /// Allow the database URL to reach another machine without TLS
    /// (CONTRACTBROKER_DATABASE_ALLOW_UNENCRYPTED=true).
    #[arg(long, global = true)]
    pub database_allow_unencrypted: bool,
    /// Settings file (default: CONTRACTBROKER_SETTINGS, else the per-user configuration folder).
    #[arg(long, global = true)]
    pub settings_file: Option<PathBuf>,
    /// What to do.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Modes of the executable.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the HTTP service.
    Serve(ServeArgs),
    /// Make the certificate and key that `serve` needs (HTTPS is the only way to the broker).
    Certificate(CertificateArgs),
    /// Ask the running broker of this machine whether it is healthy (the container check).
    Health,
    /// Administer teams, tokens, accounts and faulty services.
    Admin {
        /// Administration command.
        #[command(subcommand)]
        command: AdminCommand,
    },
    /// Show or change the local settings.
    Config {
        /// Settings command.
        #[command(subcommand)]
        command: ConfigCommand,
    },
}

/// Flags of the `certificate` command.
#[derive(Debug, Clone, Default, Args)]
pub struct CertificateArgs {
    /// A name the certificate is valid for: a host name or an IP address; repeat for more (default:
    /// localhost and 127.0.0.1, at most 20).
    #[arg(long = "name")]
    pub names: Vec<String>,
    /// Days of validity of the server certificate, from 1 to 825 (default 365).
    #[arg(long)]
    pub days: Option<u32>,
    /// Where to write the certificate of the authority that clients trust (default: ca.crt in the
    /// `tls` folder of the settings).
    #[arg(long)]
    pub ca: Option<PathBuf>,
    /// Where to write the private key of the authority, created readable by its owner only
    /// (default: ca.key in the `tls` folder of the settings).
    #[arg(long)]
    pub ca_key: Option<PathBuf>,
    /// Where to write the server certificate (default: broker.crt in the `tls` folder of the
    /// settings).
    #[arg(long)]
    pub certificate: Option<PathBuf>,
    /// Where to write the server private key, created readable by its owner only (default: broker.key in
    /// the `tls` folder of the settings).
    #[arg(long)]
    pub key: Option<PathBuf>,
    /// Replace the server pair that exists. The authority is kept while it stays valid; one that
    /// has expired or is about to is issued again with the same key and name.
    #[arg(long)]
    pub force: bool,
}

/// Flags of the HTTP service. Each one wins over its environment variable, which wins over the
/// settings file.
#[derive(Debug, Clone, Default, Args)]
pub struct ServeArgs {
    /// IP address and port to listen on, always HTTPS (CONTRACTBROKER_LISTEN, default
    /// 127.0.0.1:8080); the certificate and key are required.
    #[arg(long, value_parser = listen_address)]
    pub listen: Option<SocketAddr>,
    /// Further plain HTTP listener (CONTRACTBROKER_HTTP_LISTEN, off by default), for 127.0.0.1
    /// only, such as 127.0.0.1:8081; connections from other machines are closed.
    #[arg(long, value_parser = listen_address)]
    pub http_listen: Option<SocketAddr>,
    /// PEM file of the TLS certificate chain, leaf first (CONTRACTBROKER_TLS_CERT); default
    /// broker.crt in the `tls` folder of the settings, as `contract_broker certificate` writes it.
    #[arg(long)]
    pub tls_cert: Option<PathBuf>,
    /// PEM file of the TLS private key, readable by the broker's user only
    /// (CONTRACTBROKER_TLS_KEY).
    #[arg(long)]
    pub tls_key: Option<PathBuf>,
    /// Largest accepted request body, in bytes (CONTRACTBROKER_BODY_LIMIT, default 10 MiB).
    #[arg(long)]
    pub body_limit: Option<usize>,
    /// Largest number of database connections (CONTRACTBROKER_POOL_SIZE, default 10).
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub pool_size: Option<u32>,
    /// Longest time a request may take, in seconds (CONTRACTBROKER_REQUEST_TIMEOUT, default 60).
    #[arg(long)]
    pub request_timeout: Option<u64>,
}

/// Local settings commands.
#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Show the settings in force and where each comes from (never a password).
    Show,
    /// The database of the settings file.
    Database {
        /// Database command.
        #[command(subcommand)]
        command: DatabaseCommand,
    },
}

/// Database settings commands.
#[derive(Debug, Subcommand)]
pub enum DatabaseCommand {
    /// Save the database; the password, when the engine has one, is read from the first line of
    /// standard input.
    Set(Box<DatabaseArgs>),
    /// Check that the configured database answers.
    Test,
}

/// The fields of `config database set`. No flag takes a password.
#[derive(Debug, Args)]
pub struct DatabaseArgs {
    /// postgres, mysql, sqlite, cassandra, dynamodb, redis or memory.
    #[arg(long, default_value = "postgres")]
    pub engine: Engine,
    /// Host name or address (postgres, mysql, redis).
    #[arg(long, default_value = "")]
    pub host: String,
    /// Port (default: the engine's own).
    #[arg(long)]
    pub port: Option<u16>,
    /// Database, keyspace, table prefix or key namespace.
    #[arg(long, default_value = "")]
    pub name: String,
    /// User.
    #[arg(long, default_value = "")]
    pub user: String,
    /// SQLite file.
    #[arg(long, default_value = "")]
    pub file: String,
    /// Cassandra nodes, 'host:port', separated by commas.
    #[arg(long, default_value = "")]
    pub contact_points: String,
    /// Replicas of a Cassandra keyspace the broker creates.
    #[arg(long)]
    pub replication_factor: Option<u32>,
    /// Cassandra data centre of the replicas.
    #[arg(long, default_value = "")]
    pub data_center: String,
    /// AWS region (dynamodb); credentials come from the AWS default chain only.
    #[arg(long, default_value = "")]
    pub region: String,
    /// DynamoDB endpoint, for DynamoDB Local.
    #[arg(long, default_value = "")]
    pub endpoint: String,
    /// Allow a connection without TLS to another machine.
    #[arg(long)]
    pub allow_unencrypted: bool,
}

impl DatabaseArgs {
    /// Whether the engine takes a password, read from standard input.
    pub fn has_password(&self) -> bool {
        matches!(
            self.engine,
            Engine::Postgres | Engine::Mysql | Engine::Redis | Engine::Cassandra
        )
    }
}

/// Start-up settings as the configuration page shows them: no secret and no database user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RuntimeSettings {
    /// Listen address.
    pub listen: String,
    /// Plain HTTP address (127.0.0.1 only).
    pub http_listen: Option<String>,
    /// `https` or `plain`.
    pub transport: &'static str,
    /// Path of the certificate file; the key is not shown.
    pub tls_certificate: Option<String>,
    /// Largest request body, in bytes.
    pub body_limit: usize,
    /// Largest number of database connections.
    pub pool_size: u32,
    /// Longest request, in seconds.
    pub request_timeout_seconds: u64,
    /// Engine of the database.
    pub database_engine: String,
    /// Host of the database.
    pub database_host: String,
    /// Name of the database.
    pub database_name: Option<String>,
}

impl RuntimeSettings {
    /// The settings of a running service.
    pub fn new(effective: &Effective) -> Self {
        let database = effective
            .database
            .as_ref()
            .and_then(|database| database.value.info());
        Self {
            listen: effective.listen.value.to_string(),
            http_listen: effective
                .http_listen
                .as_ref()
                .map(|address| address.value.to_string()),
            transport: "https",
            tls_certificate: effective
                .certificate()
                .map(|path| path.display().to_string()),
            body_limit: effective.body_limit.value,
            pool_size: effective.pool_size.value,
            request_timeout_seconds: effective.request_timeout.value,
            database_engine: database
                .as_ref()
                .map(|info| info.engine.to_string())
                .unwrap_or_default(),
            database_host: database
                .as_ref()
                .map(|info| info.host.clone())
                .unwrap_or_default(),
            database_name: database.and_then(|info| info.name),
        }
    }
}

/// Administration commands.
#[derive(Debug, Subcommand)]
pub enum AdminCommand {
    /// Teams.
    Team {
        /// Team command.
        #[command(subcommand)]
        command: TeamCommand,
    },
    /// Write tokens.
    Token {
        /// Token command.
        #[command(subcommand)]
        command: TokenCommand,
    },
    /// Services and their owners.
    Service {
        /// Service command.
        #[command(subcommand)]
        command: ServiceCommand,
    },
    /// Accounts of the web page, for recovery.
    User {
        /// Account command.
        #[command(subcommand)]
        command: UserCommand,
    },
    /// Services marked as faulty.
    Fault {
        /// Fault command.
        #[command(subcommand)]
        command: FaultCommand,
    },
}

/// Fault commands.
#[derive(Debug, Subcommand)]
pub enum FaultCommand {
    /// List the faulty services and who they affect.
    List,
    /// Mark a service as faulty.
    Set {
        /// Service name.
        service: ServiceName,
        /// What is wrong, at most 500 characters.
        #[arg(long)]
        description: Option<String>,
        /// WARNING, HIGH or CRITICAL (HIGH when left out).
        #[arg(long)]
        severity: Option<String>,
    },
    /// Remove the mark.
    Clear {
        /// Service name.
        service: ServiceName,
    },
}

/// Account commands.
#[derive(Debug, Subcommand)]
pub enum UserCommand {
    /// List the accounts.
    List,
    /// Create an account with a temporary password, read from the first line of standard input.
    Add {
        /// Username.
        username: Username,
        /// untrusted, reader, writer or admin.
        role: Role,
    },
    /// Set the role of an account.
    Role {
        /// Username.
        username: Username,
        /// untrusted, reader, writer or admin.
        role: Role,
    },
    /// Let an account sign in again.
    Enable {
        /// Username.
        username: Username,
    },
    /// Stop an account from signing in.
    Disable {
        /// Username.
        username: Username,
    },
    /// Set a temporary password, read from the first line of standard input.
    SetPassword {
        /// Username.
        username: Username,
    },
}

/// Team commands.
#[derive(Debug, Subcommand)]
pub enum TeamCommand {
    /// Create a team.
    Add {
        /// Team name.
        team: TeamName,
    },
    /// Remove a team and its services with everything stored for them; the outage and
    /// broken-contract histories are kept and the team name stays reserved.
    Remove {
        /// Team name.
        team: TeamName,
    },
}

/// Service commands.
#[derive(Debug, Subcommand)]
pub enum ServiceCommand {
    /// Give a service to another team, which is then the only one that may write it.
    Assign {
        /// Service name.
        service: ServiceName,
        /// The team that gets it.
        team: TeamName,
    },
}

/// Token commands.
#[derive(Debug, Subcommand)]
pub enum TokenCommand {
    /// Create a token for a team and print it once.
    Issue {
        /// Team name.
        team: TeamName,
    },
    /// Revoke a token.
    Revoke {
        /// Token identifier, as shown by `token list`.
        id: i64,
    },
    /// List tokens (never their values).
    List,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;
    use crate::settings::{Context, Settings, resolve};

    fn serve(args: &[&str]) -> Result<ServeArgs, clap::Error> {
        let cli = Cli::try_parse_from([&["contract_broker", "serve"], args].concat())?;
        let Some(Command::Serve(args)) = cli.command else {
            panic!("expected serve");
        };
        Ok(args)
    }

    #[test]
    fn command_line_is_consistent_and_parses() {
        // covers: REQ-046, REQ-050
        Cli::command().debug_assert();
        let cli = Cli::try_parse_from([
            "contract_broker",
            "serve",
            "--database-url",
            "postgres://u:secret@localhost/db",
            "--pool-size",
            "3",
        ])
        .unwrap();
        assert!(!format!("{cli:?}").contains("secret"), "{cli:?}");
        let bare = Cli::try_parse_from(["contract_broker"]).unwrap();
        assert!(bare.command.is_none());
        assert!(serve(&["--pool-size", "0"]).is_err());
        let parse =
            |args: &[&str]| Cli::try_parse_from([&["contract_broker"], args].concat()).map(drop);
        assert!(parse(&["config", "show"]).is_ok());
        assert!(parse(&["config", "database", "test"]).is_ok());
        let set = [
            "config", "database", "set", "--host", "h", "--name", "n", "--user", "u",
        ];
        assert!(parse(&set).is_ok());
        // No command takes a password as an argument.
        assert!(parse(&[&set[..], &["--password", "p"]].concat()).is_err());
        assert!(parse(&["admin", "fault", "set", "billing"]).is_ok());
    }

    #[test]
    fn admin_names_are_validated() {
        let parse = |args: &[&str]| {
            Cli::try_parse_from([&["contract_broker", "admin"], args].concat()).map(drop)
        };
        assert!(parse(&["team", "add", "red"]).is_ok());
        assert!(parse(&["team", "grant", "red", "billing"]).is_err());
        // covers: REQ-050, REQ-082
        assert!(parse(&["team", "revoke", "red", "billing"]).is_err());
        assert!(parse(&["service", "assign", "billing", "red"]).is_ok());
        assert!(parse(&["user", "add", "ada", "reader"]).is_ok());
        assert!(parse(&["token", "revoke", "7"]).is_ok());
        assert!(parse(&["team", "add", "no spaces"]).is_err());
        assert!(parse(&["token", "revoke", "x"]).is_err());
        assert!(parse(&["fault", "clear", "no spaces"]).is_err());
    }

    #[test]
    fn the_listen_address_is_numeric_and_the_tls_files_are_paths() {
        // covers: REQ-043, REQ-044
        for refused in ["localhost:8080", "broker.example:443", "127.0.0.1"] {
            let error = serve(&["--listen", refused]).unwrap_err().to_string();
            assert!(error.contains("IP address and a port"), "{error}");
        }
        let args = serve(&[
            "--listen",
            "[::]:8443",
            "--tls-cert",
            "/tls/tls.crt",
            "--tls-key",
            "/tls/tls.key",
        ])
        .unwrap();
        assert_eq!(args.tls_key, Some(PathBuf::from("/tls/tls.key")));
    }

    // covers: REQ-146
    #[test]
    fn the_certificate_command_takes_names_days_paths_and_force() {
        let parse = |args: &[&str]| {
            Cli::try_parse_from([&["contract_broker", "certificate"], args].concat())
                .unwrap()
                .command
        };
        let Some(Command::Certificate(none)) = parse(&[]) else {
            panic!("the certificate command");
        };
        assert!(none.names.is_empty() && none.days.is_none() && !none.force);
        let Some(Command::Certificate(all)) = parse(&[
            "--name",
            "a.example",
            "--name",
            "10.0.0.5",
            "--days",
            "30",
            "--certificate",
            "c.crt",
            "--key",
            "c.key",
            "--force",
        ]) else {
            panic!("the certificate command");
        };
        assert_eq!(all.names, ["a.example", "10.0.0.5"]);
        assert_eq!(all.days, Some(30));
        assert_eq!(all.key, Some(PathBuf::from("c.key")));
        assert!(all.force);
    }

    #[test]
    fn the_settings_shown_hold_no_secret() {
        // covers: REQ-039
        let mut context = Context {
            database_allow_unencrypted: false,
            flags: serve(&["--tls-cert", "/tls/tls.crt", "--tls-key", "/tls/secret.key"]).unwrap(),
            database_url: Some(DatabaseUrl(
                "postgres://dbuser:s3cret@db.internal:5432/contracts".into(),
            )),
            ..Context::default()
        };
        let shown_for = |context: &Context| {
            RuntimeSettings::new(&resolve(context, &Settings::default()).unwrap())
        };
        let settings = shown_for(&context);
        assert_eq!(settings.database_host, "db.internal");
        assert_eq!(settings.database_name.as_deref(), Some("contracts"));
        assert_eq!(settings.transport, "https");
        let shown = serde_json::to_string(&settings).unwrap();
        for secret in ["s3cret", "dbuser", "postgres://", "secret.key"] {
            assert!(!shown.contains(secret), "{shown}");
        }
        context.database_url = Some(DatabaseUrl("nonsense".into()));
        assert_eq!(shown_for(&context).database_host, "");
    }
}
