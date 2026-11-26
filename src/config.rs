// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Command line and environment settings.

use std::{fmt, net::SocketAddr, path::PathBuf, time::Duration};

use clap::{Args, Parser, Subcommand};
use serde::Serialize;
use sqlx::postgres::PgConnectOptions;

use crate::{
    model::{Role, ServiceName, TeamName, Username},
    store::postgres::PoolSettings,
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
fn listen_address(value: &str) -> Result<SocketAddr, String> {
    value.parse().map_err(|_| {
        "use an IP address and a port, such as 127.0.0.1:8080 or [::1]:8080 (host names such as \
         'localhost' are not accepted)"
            .to_owned()
    })
}

/// The broker command line.
#[derive(Debug, Parser)]
#[command(name = "contract_broker", version, about)]
pub struct Cli {
    /// PostgreSQL URL; prefer the environment variable, which other users cannot see.
    #[arg(
        long,
        env = "CONTRACTBROKER_DATABASE_URL",
        hide_env_values = true,
        global = true
    )]
    pub database_url: Option<DatabaseUrl>,
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// Modes of the executable.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the HTTP service.
    Serve(ServeArgs),
    /// Administer teams, grants, tokens and accounts.
    Admin {
        /// Administration command.
        #[command(subcommand)]
        command: AdminCommand,
    },
}

/// Settings of the HTTP service.
#[derive(Debug, Clone, Args)]
pub struct ServeArgs {
    /// IP address and port to listen on; without a certificate and key it must be a loopback
    /// address.
    #[arg(
        long,
        env = "CONTRACTBROKER_LISTEN",
        default_value = "127.0.0.1:8080",
        value_parser = listen_address
    )]
    pub listen: SocketAddr,
    /// PEM file of the TLS certificate chain, leaf first; with the key, the broker serves HTTPS.
    #[arg(long, env = "CONTRACTBROKER_TLS_CERT")]
    pub tls_cert: Option<PathBuf>,
    /// PEM file of the TLS private key, readable by the broker's user only.
    #[arg(long, env = "CONTRACTBROKER_TLS_KEY")]
    pub tls_key: Option<PathBuf>,
    /// Largest accepted request body, in bytes.
    #[arg(long, env = "CONTRACTBROKER_BODY_LIMIT", default_value_t = DEFAULT_BODY_LIMIT)]
    pub body_limit: usize,
    /// Largest number of database connections.
    #[arg(
        long,
        env = "CONTRACTBROKER_POOL_SIZE",
        default_value_t = 10,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub pool_size: u32,
    /// Longest time a request may take, in seconds.
    #[arg(long, env = "CONTRACTBROKER_REQUEST_TIMEOUT", default_value_t = 60)]
    pub request_timeout: u64,
}

impl ServeArgs {
    /// Pool settings for these arguments.
    pub fn pool(&self) -> PoolSettings {
        PoolSettings {
            max_connections: self.pool_size,
            ..PoolSettings::default()
        }
    }

    /// The request timeout.
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.request_timeout)
    }
}

/// Start-up settings as the configuration page shows them: no secret and no database user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RuntimeSettings {
    /// Listen address.
    pub listen: String,
    /// `https` or `plain_loopback`.
    pub transport: &'static str,
    /// Path of the certificate file; the key is not shown.
    pub tls_certificate: Option<String>,
    /// Largest request body, in bytes.
    pub body_limit: usize,
    /// Largest number of database connections.
    pub pool_size: u32,
    /// Longest request, in seconds.
    pub request_timeout_seconds: u64,
    /// Host of the database.
    pub database_host: String,
    /// Name of the database.
    pub database_name: Option<String>,
}

impl RuntimeSettings {
    /// The settings of a service with these arguments and this database.
    pub fn new(args: &ServeArgs, database: &DatabaseUrl) -> Self {
        // An invalid URL stops the connection with its own error; here it just shows nothing.
        let options = database.0.parse::<PgConnectOptions>().ok();
        Self {
            listen: args.listen.to_string(),
            transport: if args.tls_cert.is_some() {
                "https"
            } else {
                "plain_loopback"
            },
            tls_certificate: args
                .tls_cert
                .as_ref()
                .map(|path| path.display().to_string()),
            body_limit: args.body_limit,
            pool_size: args.pool_size,
            request_timeout_seconds: args.request_timeout,
            database_host: options
                .as_ref()
                .map(|options| options.get_host().to_owned())
                .unwrap_or_default(),
            database_name: options
                .as_ref()
                .and_then(|options| options.get_database().map(str::to_owned)),
        }
    }
}

/// Administration commands.
#[derive(Debug, Subcommand)]
pub enum AdminCommand {
    /// Teams and the services they may write for.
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
    /// Accounts of the web page, for recovery.
    User {
        /// Account command.
        #[command(subcommand)]
        command: UserCommand,
    },
}

/// Account commands.
#[derive(Debug, Subcommand)]
pub enum UserCommand {
    /// List the accounts.
    List,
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
    /// Let a team write for a service.
    Grant {
        /// Team name.
        team: TeamName,
        /// Service name.
        service: ServiceName,
    },
    /// Stop a team from writing for a service.
    Revoke {
        /// Team name.
        team: TeamName,
        /// Service name.
        service: ServiceName,
    },
    /// Remove a team: its token is revoked and its grants are deleted; the name stays reserved.
    Remove {
        /// Team name.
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

    #[test]
    fn command_line_is_consistent_and_parses() {
        Cli::command().debug_assert();
        let cli = Cli::try_parse_from([
            "contract_broker",
            "serve",
            "--database-url",
            "postgres://u:secret@localhost/db",
            "--pool-size",
            "3",
            "--request-timeout",
            "5",
        ])
        .unwrap();
        assert!(!format!("{cli:?}").contains("secret"), "{cli:?}");
        let Command::Serve(args) = cli.command else {
            panic!("expected serve");
        };
        assert_eq!(args.body_limit, DEFAULT_BODY_LIMIT);
        assert_eq!(args.pool().max_connections, 3);
        assert_eq!(args.timeout(), Duration::from_secs(5));
        assert!(Cli::try_parse_from(["contract_broker", "serve", "--pool-size", "0"]).is_err());
    }

    #[test]
    fn admin_names_are_validated() {
        let parse = |args: &[&str]| {
            Cli::try_parse_from([&["contract_broker", "admin"], args].concat()).map(drop)
        };
        assert!(parse(&["team", "grant", "red", "billing"]).is_ok());
        assert!(parse(&["token", "revoke", "7"]).is_ok());
        assert!(parse(&["team", "add", "no spaces"]).is_err());
        assert!(parse(&["token", "revoke", "x"]).is_err());
    }

    #[test]
    fn the_listen_address_is_numeric_and_the_tls_files_are_paths() {
        // covers: REQ-043, REQ-044
        let parse =
            |args: &[&str]| Cli::try_parse_from([&["contract_broker", "serve"], args].concat());
        for refused in ["localhost:8080", "broker.example:443", "127.0.0.1"] {
            let error = parse(&["--listen", refused]).unwrap_err().to_string();
            assert!(error.contains("IP address and a port"), "{error}");
        }
        let cli = parse(&[
            "--listen",
            "[::]:8443",
            "--tls-cert",
            "/tls/tls.crt",
            "--tls-key",
            "/tls/tls.key",
        ])
        .unwrap();
        let Command::Serve(args) = cli.command else {
            panic!("expected serve");
        };
        assert_eq!(args.tls_key, Some(PathBuf::from("/tls/tls.key")));
    }

    #[test]
    fn the_settings_shown_hold_no_secret() {
        // covers: REQ-039
        let cli = Cli::try_parse_from([
            "contract_broker",
            "serve",
            "--tls-cert",
            "/tls/tls.crt",
            "--tls-key",
            "/tls/secret.key",
        ])
        .unwrap();
        let Command::Serve(args) = cli.command else {
            panic!("expected serve");
        };
        let url = DatabaseUrl("postgres://dbuser:s3cret@db.internal:5432/contracts".into());
        let settings = RuntimeSettings::new(&args, &url);
        assert_eq!(settings.database_host, "db.internal");
        assert_eq!(settings.database_name.as_deref(), Some("contracts"));
        assert_eq!(settings.transport, "https");
        let shown = serde_json::to_string(&settings).unwrap();
        for secret in ["s3cret", "dbuser", "postgres://", "secret.key"] {
            assert!(!shown.contains(secret), "{shown}");
        }
        let none = RuntimeSettings::new(&args, &DatabaseUrl("nonsense".into()));
        assert_eq!(none.database_host, "");
    }
}
