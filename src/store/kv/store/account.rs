// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! `AccountStore` of the key-value engines: users, passwords and sessions.

use super::*;

impl<B: KvBackend> AccountStore for KvStore<B> {
    async fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<()> {
        self.change_accounts(|record| {
            if record.users.contains_key(username.as_str()) {
                return Err(StoreError::Exists("account"));
            }
            record.add(username, password_hash, role, false);
            Ok((true, ()))
        })
        .await
    }

    async fn add_user(&self, username: &Username, password_hash: &str, role: Role) -> Result<()> {
        self.change_accounts(|record| {
            if record.users.contains_key(username.as_str()) {
                return Err(StoreError::Exists("account"));
            }
            record.add(username, password_hash, role, true);
            Ok((true, ()))
        })
        .await
    }

    async fn credentials(&self, username: &Username) -> Result<Option<Credentials>> {
        let mut record = self.accounts().await?;
        Ok(record
            .users
            .remove(username.as_str())
            .map(|user| Credentials {
                user_id: user.id,
                password_hash: user.password_hash,
                role: user.role,
                disabled: user.disabled,
                must_change_password: user.must_change_password,
            }))
    }

    async fn users(&self) -> Result<Vec<User>> {
        Ok(self
            .accounts()
            .await?
            .users
            .into_iter()
            .map(|(username, user)| User {
                username,
                role: user.role,
                disabled: user.disabled,
                must_change_password: user.must_change_password,
                created_at: user.created,
            })
            .collect())
    }

    async fn set_role(&self, username: &Username, role: Role) -> Result<()> {
        self.change_accounts(|record| {
            record.user(username)?;
            if role != Role::Admin {
                record.keep_an_admin(username)?;
            }
            record.user(username)?.role = role;
            Ok((true, ()))
        })
        .await
    }

    async fn set_disabled(&self, username: &Username, disabled: bool) -> Result<()> {
        self.change_accounts(|record| {
            record.user(username)?;
            if disabled {
                record.keep_an_admin(username)?;
            }
            let user = record.user(username)?;
            user.disabled = disabled;
            let id = user.id;
            if disabled {
                record.end_sessions(id, None);
            }
            Ok((true, ()))
        })
        .await
    }

    async fn set_temporary_password(&self, username: &Username, password_hash: &str) -> Result<()> {
        self.change_accounts(|record| {
            let user = record.user(username)?;
            password_hash.clone_into(&mut user.password_hash);
            user.must_change_password = true;
            let id = user.id;
            record.end_sessions(id, None);
            Ok((true, ()))
        })
        .await
    }

    async fn change_password(
        &self,
        user_id: i64,
        session_id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> Result<bool> {
        self.change_accounts(|record| {
            let user = record.users.values_mut().find(|user| {
                user.id == user_id && user.password_hash == old_hash && !user.disabled
            });
            let Some(user) = user else {
                return Ok((false, false));
            };
            new_hash.clone_into(&mut user.password_hash);
            user.must_change_password = false;
            record.end_sessions(user_id, Some(session_id));
            Ok((true, true))
        })
        .await
    }

    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        let lifetime = chrono::Duration::from_std(session.lifetime)
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        self.change_accounts(|record| {
            let current = record.users.values().any(|user| {
                user.id == session.user_id
                    && user.password_hash == session.password_hash
                    && !user.disabled
            });
            if !current {
                return Ok((false, false));
            }
            if let Some(replaced) = session.replaces {
                record.sessions.retain(|s| s.token_hash != replaced);
            }
            record.last_session += 1;
            let now = Utc::now();
            record.sessions.push(Session {
                id: record.last_session,
                user_id: session.user_id,
                token_hash: session.token_hash.to_vec(),
                csrf_hash: session.csrf_hash.to_vec(),
                last_seen: now,
                expires: now + lifetime,
            });
            Ok((true, true))
        })
        .await
    }

    async fn session(&self, token_hash: &[u8]) -> Result<Option<SessionRecord>> {
        let record = self.accounts().await?;
        Ok(record
            .sessions
            .iter()
            .find(|s| s.token_hash == token_hash)
            .and_then(|s| {
                let (name, user) = record.users.iter().find(|(_, u)| u.id == s.user_id)?;
                Some(SessionRecord {
                    id: s.id,
                    user_id: s.user_id,
                    username: name.clone(),
                    role: user.role,
                    disabled: user.disabled,
                    must_change_password: user.must_change_password,
                    csrf_hash: s.csrf_hash.clone(),
                    last_seen_at: s.last_seen,
                    expires_at: s.expires,
                    now: Utc::now(),
                })
            }))
    }

    async fn touch_session(&self, id: i64) -> Result<()> {
        self.change_accounts(|record| {
            let found = record.sessions.iter_mut().find(|s| s.id == id);
            let changed = found.is_some();
            if let Some(session) = found {
                session.last_seen = Utc::now();
            }
            Ok((changed, ()))
        })
        .await
    }

    async fn delete_session(&self, id: i64) -> Result<()> {
        self.change_accounts(|record| {
            let before = record.sessions.len();
            record.sessions.retain(|s| s.id != id);
            Ok((record.sessions.len() != before, ()))
        })
        .await
    }

    async fn purge_sessions(&self, idle: Duration) -> Result<()> {
        let idle = chrono::Duration::from_std(idle)
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        self.change_accounts(|record| {
            let now = Utc::now();
            let before = record.sessions.len();
            record
                .sessions
                .retain(|s| s.expires > now && s.last_seen > now - idle);
            Ok((record.sessions.len() != before, ()))
        })
        .await
    }

    async fn bootstrap_admin(&self, username: &Username, password_hash: &str) -> Result<bool> {
        self.change_accounts(|record| {
            let taken = record.users.contains_key(username.as_str())
                || record.users.values().any(|user| user.role == Role::Admin);
            if !taken {
                record.add(username, password_hash, Role::Admin, true);
            }
            Ok((!taken, !taken))
        })
        .await
    }
}
