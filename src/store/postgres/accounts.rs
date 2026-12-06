// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Accounts and sessions in PostgreSQL. Every query is parameterised.

use std::time::Duration;

use sqlx::{Postgres, Row, Transaction, postgres::PgRow};

use super::PgStore;
use crate::{
    model::{Role, Username},
    store::{AccountStore, Credentials, NewSession, Result, SessionRecord, StoreError, User},
};

/// Key of the advisory lock held while the first administrator is created.
const BOOTSTRAP_LOCK: i64 = 0x6362_726f_6b65_7201;

fn role(row: &PgRow) -> Result<Role> {
    // The column only accepts the four names; anything else would be corruption and gets the
    // role without rights.
    Ok(row
        .try_get::<&str, _>("role")?
        .parse()
        .unwrap_or(Role::Untrusted))
}

/// What an administrator changes about an account.
#[derive(Clone, Copy)]
enum Change {
    Role(Role),
    Disabled(bool),
}

impl PgStore {
    /// Applies a change unless it would leave no enabled administrator. The enabled
    /// administrators stay locked until the commit, so two changes cannot both pass the check.
    async fn change_account(&self, username: &Username, change: Change) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let admins: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM users WHERE role = 'admin' AND NOT disabled ORDER BY id FOR UPDATE",
        )
        .fetch_all(&mut *tx)
        .await?;
        let id = lock_user(&mut tx, username).await?;
        let removes_admin = match change {
            Change::Role(role) => role != Role::Admin,
            Change::Disabled(disabled) => disabled,
        };
        if removes_admin && admins == [id] {
            return Err(StoreError::LastAdmin);
        }
        let query = match change {
            Change::Role(role) => {
                sqlx::query("UPDATE users SET role = $2, updated_at = now() WHERE id = $1")
                    .bind(id)
                    .bind(role.as_str())
            }
            Change::Disabled(disabled) => {
                sqlx::query("UPDATE users SET disabled = $2, updated_at = now() WHERE id = $1")
                    .bind(id)
                    .bind(disabled)
            }
        };
        query.execute(&mut *tx).await?;
        if matches!(change, Change::Disabled(true)) {
            end_sessions(&mut tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn lock_user(tx: &mut Transaction<'_, Postgres>, username: &Username) -> Result<i64> {
    sqlx::query_scalar("SELECT id FROM users WHERE username = $1 FOR UPDATE")
        .bind(username.as_str())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(StoreError::Unknown("user"))
}

async fn end_sessions(tx: &mut Transaction<'_, Postgres>, user_id: i64) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl AccountStore for PgStore {
    async fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<()> {
        let done = sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES ($1, $2, $3)
             ON CONFLICT (username) DO NOTHING",
        )
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("account"));
        }
        Ok(())
    }

    async fn add_user(&self, username: &Username, password_hash: &str, role: Role) -> Result<()> {
        let done = sqlx::query(
            "INSERT INTO users (username, password_hash, role, must_change_password)
             VALUES ($1, $2, $3, TRUE) ON CONFLICT (username) DO NOTHING",
        )
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("account"));
        }
        Ok(())
    }

    async fn credentials(&self, username: &Username) -> Result<Option<Credentials>> {
        sqlx::query(
            "SELECT id, password_hash, role, disabled, must_change_password
               FROM users WHERE username = $1",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            Ok(Credentials {
                user_id: row.try_get("id")?,
                password_hash: row.try_get("password_hash")?,
                role: role(&row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
            })
        })
        .transpose()
    }

    async fn users(&self) -> Result<Vec<User>> {
        sqlx::query(
            "SELECT username, role, disabled, must_change_password, created_at
               FROM users ORDER BY username",
        )
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|row| {
            Ok(User {
                username: row.try_get("username")?,
                role: role(row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect()
    }

    async fn set_role(&self, username: &Username, role: Role) -> Result<()> {
        self.change_account(username, Change::Role(role)).await
    }

    async fn set_disabled(&self, username: &Username, disabled: bool) -> Result<()> {
        self.change_account(username, Change::Disabled(disabled))
            .await
    }

    async fn set_temporary_password(&self, username: &Username, password_hash: &str) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let id = lock_user(&mut tx, username).await?;
        sqlx::query(
            "UPDATE users SET password_hash = $2, must_change_password = TRUE, updated_at = now()
              WHERE id = $1",
        )
        .bind(id)
        .bind(password_hash)
        .execute(&mut *tx)
        .await?;
        end_sessions(&mut tx, id).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn change_password(
        &self,
        user_id: i64,
        session_id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let done = sqlx::query(
            "UPDATE users SET password_hash = $3, must_change_password = FALSE, updated_at = now()
              WHERE id = $1 AND password_hash = $2 AND NOT disabled",
        )
        .bind(user_id)
        .bind(old_hash)
        .bind(new_hash)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
            .bind(user_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        // The share lock makes a concurrent reset or disabling wait, so that it also ends this
        // session; one that committed first leaves no matching row.
        let current: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM users WHERE id = $1 AND password_hash = $2 AND NOT disabled FOR SHARE",
        )
        .bind(session.user_id)
        .bind(session.password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if current.is_none() {
            return Ok(false);
        }
        if let Some(replaced) = session.replaces {
            sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
                .bind(replaced)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO sessions (user_id, token_hash, csrf_hash, expires_at)
             VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
        )
        .bind(session.user_id)
        .bind(session.token_hash)
        .bind(session.csrf_hash)
        .bind(session.lifetime.as_secs_f64())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn session(&self, token_hash: &[u8]) -> Result<Option<SessionRecord>> {
        sqlx::query(
            "SELECT s.id, s.user_id, s.csrf_hash, s.last_seen_at, s.expires_at, now() AS now,
                    u.username, u.role, u.disabled, u.must_change_password
               FROM sessions s JOIN users u ON u.id = s.user_id
              WHERE s.token_hash = $1",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            Ok(SessionRecord {
                id: row.try_get("id")?,
                user_id: row.try_get("user_id")?,
                username: row.try_get("username")?,
                role: role(&row)?,
                disabled: row.try_get("disabled")?,
                must_change_password: row.try_get("must_change_password")?,
                csrf_hash: row.try_get("csrf_hash")?,
                last_seen_at: row.try_get("last_seen_at")?,
                expires_at: row.try_get("expires_at")?,
                now: row.try_get("now")?,
            })
        })
        .transpose()
    }

    async fn touch_session(&self, id: i64) -> Result<()> {
        sqlx::query("UPDATE sessions SET last_seen_at = now() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_session(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge_sessions(&self, idle: Duration) -> Result<()> {
        sqlx::query(
            "DELETE FROM sessions
              WHERE expires_at <= now() OR last_seen_at <= now() - make_interval(secs => $1)",
        )
        .bind(idle.as_secs_f64())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn bootstrap_admin(&self, username: &Username, password_hash: &str) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(BOOTSTRAP_LOCK)
            .execute(&mut *tx)
            .await?;
        let done = sqlx::query(
            "INSERT INTO users (username, password_hash, role, must_change_password)
             SELECT $1, $2, 'admin', TRUE
              WHERE NOT EXISTS (SELECT 1 FROM users WHERE role = 'admin')
             ON CONFLICT (username) DO NOTHING",
        )
        .bind(username.as_str())
        .bind(password_hash)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(done.rows_affected() > 0)
    }
}
