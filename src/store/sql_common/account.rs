// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

// `AccountStore` of the SQL engines with `?` placeholders: users, passwords and sessions.
// Included by `sql_common.rs`, in the module of `mysql.rs` or `sqlite.rs`.

impl AccountStore for SqlStore {
    async fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> Result<()> {
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, created_at) VALUES (?, ?, ?, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .bind(now())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StoreError::Exists("account"));
        }
        Ok(())
    }

    async fn add_user(&self, username: &Username, password_hash: &str, role: Role) -> Result<()> {
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, must_change_password, created_at)
              VALUES (?, ?, ?, TRUE, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(role.as_str())
        .bind(now())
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
               FROM users WHERE username = ?",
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
                created_at: at(row, "created_at")?,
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
        let mut tx = self.begin().await?;
        let id = lock_user(&mut tx, username).await?;
        sqlx::query(
            "UPDATE users SET password_hash = ?, must_change_password = TRUE WHERE id = ?",
        )
        .bind(password_hash)
        .bind(id)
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
        let mut tx = self.begin().await?;
        let done = sqlx::query(
            "UPDATE users SET password_hash = ?, must_change_password = FALSE
              WHERE id = ? AND password_hash = ? AND disabled = FALSE",
        )
        .bind(new_hash)
        .bind(user_id)
        .bind(old_hash)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id <> ?")
            .bind(user_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn create_session(&self, session: NewSession<'_>) -> Result<bool> {
        let mut tx = self.begin().await?;
        // The row lock makes a concurrent reset or disabling wait, so that it also ends this
        // session.
        let current: Option<i64> = sqlx::query_scalar(sql(&[
            "SELECT id FROM users WHERE id = ? AND password_hash = ? AND disabled = FALSE",
            FOR_UPDATE,
        ]))
        .bind(session.user_id)
        .bind(session.password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if current.is_none() {
            return Ok(false);
        }
        if let Some(replaced) = session.replaces {
            sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
                .bind(replaced)
                .execute(&mut *tx)
                .await?;
        }
        let created = now();
        sqlx::query(
            "INSERT INTO sessions (user_id, token_hash, csrf_hash, last_seen_at, expires_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(session.user_id)
        .bind(session.token_hash)
        .bind(session.csrf_hash)
        .bind(created)
        .bind(created.saturating_add(micros(session.lifetime)))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn session(&self, token_hash: &[u8]) -> Result<Option<SessionRecord>> {
        sqlx::query(
            "SELECT s.id, s.user_id, s.csrf_hash, s.last_seen_at, s.expires_at,
                    u.username, u.role, u.disabled, u.must_change_password
               FROM sessions s JOIN users u ON u.id = s.user_id
              WHERE s.token_hash = ?",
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
                last_seen_at: at(&row, "last_seen_at")?,
                expires_at: at(&row, "expires_at")?,
                now: Utc::now(),
            })
        })
        .transpose()
    }

    async fn touch_session(&self, id: i64) -> Result<()> {
        sqlx::query("UPDATE sessions SET last_seen_at = ? WHERE id = ?")
            .bind(now())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_session(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge_sessions(&self, idle: Duration) -> Result<()> {
        let now = now();
        sqlx::query("DELETE FROM sessions WHERE expires_at <= ? OR last_seen_at <= ?")
            .bind(now)
            .bind(now.saturating_sub(micros(idle)))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn bootstrap_admin(&self, username: &Username, password_hash: &str) -> Result<bool> {
        let mut tx = self.begin().await?;
        lock(&mut tx, "bootstrap").await?;
        let admins: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
            .fetch_one(&mut *tx)
            .await?;
        if admins > 0 {
            return Ok(false);
        }
        let done = sqlx::query(sql(&[
            INSERT_IGNORE,
            " users (username, password_hash, role, must_change_password, created_at)
              VALUES (?, ?, 'admin', TRUE, ?)",
        ]))
        .bind(username.as_str())
        .bind(password_hash)
        .bind(now())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(done.rows_affected() > 0)
    }
}
