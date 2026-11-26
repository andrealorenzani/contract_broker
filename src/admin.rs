// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Administration: teams, grants and tokens, through the same store as the service.

use std::io::Write;

use crate::{
    auth,
    config::{AdminCommand, TeamCommand, TokenCommand},
    store::{AdminStore, StoreError, TokenInfo},
};

/// A failed administration command.
#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    /// The store refused or failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Nothing matched the command.
    #[error("{0}")]
    NotFound(String),
    /// The operating system gave no random bytes.
    #[error("no random numbers from the operating system: {0}")]
    Random(String),
    /// The output could not be written.
    #[error("cannot write the output: {0}")]
    Output(#[from] std::io::Error),
}

/// Runs one command and writes its report to `out`.
pub async fn execute<S: AdminStore>(
    store: &S,
    command: AdminCommand,
    out: &mut dyn Write,
) -> Result<(), AdminError> {
    let report = match command {
        AdminCommand::Team { command } => team(store, command).await?,
        AdminCommand::Token { command } => token(store, command).await?,
    };
    writeln!(out, "{report}")?;
    Ok(())
}

async fn team<S: AdminStore>(store: &S, command: TeamCommand) -> Result<String, AdminError> {
    Ok(match command {
        TeamCommand::Add { team } => {
            store.add_team(&team).await?;
            format!("team {team} created")
        }
        TeamCommand::Grant { team, service } => {
            store.grant(&team, &service).await?;
            format!("team {team} may now write for {service}")
        }
        TeamCommand::Revoke { team, service } => {
            if !store.remove_grant(&team, &service).await? {
                return Err(AdminError::NotFound(format!(
                    "team {team} had no grant for {service}"
                )));
            }
            format!("team {team} may no longer write for {service}")
        }
    })
}

async fn token<S: AdminStore>(store: &S, command: TokenCommand) -> Result<String, AdminError> {
    Ok(match command {
        TokenCommand::Issue { team } => {
            let token = auth::generate().map_err(|error| AdminError::Random(error.to_string()))?;
            let id = store.add_token(&team, &token.hash).await?;
            format!(
                "token {id} for team {team} (shown only now, store it safely):\n{}",
                token.clear
            )
        }
        TokenCommand::Revoke { id } => {
            if !store.revoke_token(id).await? {
                return Err(AdminError::NotFound(format!("no active token {id}")));
            }
            format!("token {id} revoked")
        }
        TokenCommand::List => table(&store.tokens().await?),
    })
}

fn table(tokens: &[TokenInfo]) -> String {
    let mut lines = vec!["id\tteam\tcreated\trevoked".to_owned()];
    lines.extend(tokens.iter().map(|token| {
        format!(
            "{}\t{}\t{}\t{}",
            token.id,
            token.team,
            token.created_at.to_rfc3339(),
            token
                .revoked_at
                .map_or_else(|| "-".to_owned(), |at| at.to_rfc3339())
        )
    }));
    lines.join("\n")
}
