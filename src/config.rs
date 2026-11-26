// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Command line and environment settings.

use std::{fmt, net::SocketAddr, time::Duration};

use clap::{Args, Parser, Subcommand};

use crate::{
    model::{ServiceName, TeamName},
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
    /// Administer teams, grants and tokens.
    Admin {
        /// Administration command.
        #[command(subcommand)]
        command: AdminCommand,
    },
}

/// Settings of the HTTP service.
#[derive(Debug, Clone, Args)]
pub struct ServeArgs {
    /// Address to listen on.
    #[arg(long, env = "CONTRACTBROKER_LISTEN", default_value = "127.0.0.1:8080")]
    pub listen: SocketAddr,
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
}
