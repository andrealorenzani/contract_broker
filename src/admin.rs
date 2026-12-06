// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Administration: teams, tokens, accounts and faults through the same store as the
//! service, and the local settings.

use std::io::{Read, Write};

use crate::{
    account::{self, HashError, PASSWORD_MAX_BYTES, Passwords, PolicyError},
    auth,
    config::{
        AdminCommand, ConfigCommand, DatabaseArgs, DatabaseCommand, FaultCommand, ServiceCommand,
        TeamCommand, TokenCommand, UserCommand,
    },
    control, map,
    model::{Engine, Username},
    settings::{Context, DatabaseSettings, SettingsError},
    store::{AccountStore, Actor, AdminStore, MapStore, StoreError, TokenInfo, User},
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
    /// The password given is refused.
    #[error(transparent)]
    Policy(#[from] PolicyError),
    /// The password could not be hashed.
    #[error(transparent)]
    Hash(#[from] HashError),
    /// The password could not be read.
    #[error("cannot read the password from standard input: {0}")]
    Input(std::io::Error),
    /// The settings were refused.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// The database did not answer.
    #[error("{0}")]
    Database(String),
    /// The output could not be written.
    #[error("cannot write the output: {0}")]
    Output(#[from] std::io::Error),
}

/// Runs one command and writes its report to `out`. Only `user add` and `user set-password` read `input`.
pub async fn execute<S: AdminStore + AccountStore + MapStore>(
    store: &S,
    command: AdminCommand,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AdminError> {
    let report = match command {
        AdminCommand::Team { command } => team(store, command).await?,
        AdminCommand::Token { command } => token(store, command).await?,
        AdminCommand::Service {
            command: ServiceCommand::Assign { service, team },
        } => {
            store.assign_service(&service, &team).await?;
            format!("{service} now belongs to the team {team}")
        }
        AdminCommand::User { command } => user(store, command, input).await?,
        AdminCommand::Fault { command } => fault(store, command).await?,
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
        TeamCommand::Remove { team } => {
            store.remove_team(&team).await?;
            format!("team {team} removed, with its services")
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

async fn user<S: AccountStore>(
    store: &S,
    command: UserCommand,
    input: &mut dyn Read,
) -> Result<String, AdminError> {
    Ok(match command {
        UserCommand::List => user_table(&store.users().await?),
        UserCommand::Add { username, role } => {
            let password = read_password(&username, input)?;
            let hash = Passwords::default().hash(password).await?;
            store.add_user(&username, &hash, role).await?;
            format!(
                "{username} created with the role {role}: the password must be changed at the first sign-in"
            )
        }
        UserCommand::Role { username, role } => {
            store.set_role(&username, role).await?;
            format!("{username} now has the role {role}")
        }
        UserCommand::Enable { username } => {
            store.set_disabled(&username, false).await?;
            format!("{username} enabled")
        }
        UserCommand::Disable { username } => {
            store.set_disabled(&username, true).await?;
            format!("{username} disabled")
        }
        UserCommand::SetPassword { username } => {
            let password = read_password(&username, input)?;
            let hash = Passwords::default().hash(password).await?;
            store.set_temporary_password(&username, &hash).await?;
            format!("temporary password set for {username}: it must be changed at the next sign-in")
        }
    })
}

async fn fault<S: MapStore>(store: &S, command: FaultCommand) -> Result<String, AdminError> {
    Ok(match command {
        FaultCommand::List => {
            let built = map::build(store.map_data().await?);
            let mut lines = vec!["service\tset by\tset at".to_owned()];
            lines.extend(
                built
                    .services
                    .iter()
                    .filter_map(|s| s.faulty.as_ref())
                    .map(|fault| {
                        format!(
                            "{}\t{}\t{}",
                            fault.service,
                            fault.set_by,
                            fault.set_at.to_rfc3339()
                        )
                    }),
            );
            lines.extend(built.notifications.iter().map(|notification| {
                format!(
                    "{:?} notification for {}: {} is faulty",
                    notification.level, notification.service, notification.fault
                )
            }));
            lines.join("\n")
        }
        FaultCommand::Set { service } => {
            store.set_fault(&service, &Actor::Operator).await?;
            format!("{service} is marked as faulty")
        }
        FaultCommand::Clear { service } => {
            if store.clear_fault(&service, &Actor::Operator).await? {
                format!("{service} is no longer faulty")
            } else {
                format!("{service} was not faulty")
            }
        }
    })
}

/// The `config` commands, which work on the local settings and need no running database
/// (except `database test`).
pub async fn configure(
    context: &Context,
    command: ConfigCommand,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AdminError> {
    let report = match command {
        ConfigCommand::Show => {
            let file = context
                .path
                .as_ref()
                .map_or_else(|| "none".to_owned(), |path| path.display().to_string());
            format!(
                "settings file: {file}\n{:#}",
                context.effective()?.masked_view()
            )
        }
        ConfigCommand::Database {
            command: DatabaseCommand::Set(args),
        } => {
            let DatabaseArgs {
                engine,
                host,
                port,
                name,
                user,
                file,
                contact_points,
                replication_factor,
                data_center,
                region,
                endpoint,
                allow_unencrypted,
            } = *args;
            let has_password = matches!(
                engine,
                Engine::Postgres | Engine::Mysql | Engine::Redis | Engine::Cassandra
            );
            let password = if has_password {
                first_line(input)?
            } else {
                String::new()
            };
            let fields = DatabaseSettings {
                engine,
                host,
                port,
                name,
                user,
                password,
                file,
                contact_points,
                replication_factor,
                data_center,
                region,
                endpoint,
                allow_unencrypted,
            };
            fields.validate()?;
            let mut settings = context.file()?;
            settings.database = Some(fields);
            context.save(&settings)?;
            match context.check_database_editable() {
                Ok(()) => "database saved".to_owned(),
                Err(shadowed) => format!("database saved, but {shadowed}"),
            }
        }
        ConfigCommand::Database {
            command: DatabaseCommand::Test,
        } => {
            let database = context
                .effective()?
                .database
                .ok_or_else(|| AdminError::NotFound("no database is configured".into()))?;
            control::test_database(&database.value)
                .await
                .map_err(AdminError::Database)?;
            "the database answers".to_owned()
        }
    };
    writeln!(out, "{report}")?;
    Ok(())
}

/// The first line of the input, without its end.
fn first_line(input: &mut dyn Read) -> Result<String, AdminError> {
    // Two bytes more than the longest password: its line end.
    let mut bytes = Vec::new();
    input
        .take(PASSWORD_MAX_BYTES as u64 + 2)
        .read_to_end(&mut bytes)
        .map_err(AdminError::Input)?;
    let line = bytes
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.len() > PASSWORD_MAX_BYTES {
        return Err(PolicyError::TooLong.into());
    }
    String::from_utf8(line.to_vec()).map_err(|_| {
        AdminError::Input(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "the password is not valid UTF-8",
        ))
    })
}

/// The first line of the input, checked against the policy.
fn read_password(username: &Username, input: &mut dyn Read) -> Result<String, AdminError> {
    let password = first_line(input)?;
    account::check_password(username, &password)?;
    Ok(password)
}

fn user_table(users: &[User]) -> String {
    let mut lines = vec!["username\trole\tstate\tmust change password".to_owned()];
    lines.extend(users.iter().map(|user| {
        format!(
            "{}\t{}\t{}\t{}",
            user.username,
            user.role,
            if user.disabled { "disabled" } else { "enabled" },
            if user.must_change_password {
                "yes"
            } else {
                "no"
            }
        )
    }));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_is_the_first_line_of_the_input() {
        // covers: REQ-034
        let name = Username::new("ada").unwrap();
        let read = |text: &[u8]| read_password(&name, &mut &text[..]);
        assert_eq!(
            read(b"a long enough one\nignored").unwrap(),
            "a long enough one"
        );
        assert_eq!(read(b"a long enough one\r\n").unwrap(), "a long enough one");
        let longest = format!("{}\r\n", "a".repeat(PASSWORD_MAX_BYTES));
        assert!(read(longest.as_bytes()).is_ok());
        for (input, expected) in [
            (b"short\n".to_vec(), "at least 12"),
            (vec![b'a'; PASSWORD_MAX_BYTES + 100], "longer than 1024"),
            (vec![0xff; 20], "UTF-8"),
        ] {
            let error = read(&input).unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
        }
    }
}
