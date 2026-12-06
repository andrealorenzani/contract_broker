// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Storage of accounts and sign-in sessions.

use std::{future::Future, time::Duration};

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::Result;
use crate::model::{Role, Username};

/// An account in a listing. It never carries the password hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct User {
    /// Username.
    pub username: String,
    /// Role.
    pub role: Role,
    /// A disabled account cannot sign in.
    pub disabled: bool,
    /// The password must be changed before anything else.
    pub must_change_password: bool,
    /// Registration time.
    pub created_at: DateTime<Utc>,
}

/// What sign-in and a password change need. It has no `Debug`, so the hash is never logged.
pub struct Credentials {
    /// Identifier of the account.
    pub user_id: i64,
    /// Argon2id hash in PHC format.
    pub password_hash: String,
    /// Role.
    pub role: Role,
    /// A disabled account cannot sign in.
    pub disabled: bool,
    /// The password must be changed before anything else.
    pub must_change_password: bool,
}

/// A session to store. Only digests of its secrets are kept.
pub struct NewSession<'a> {
    /// The account that signed in.
    pub user_id: i64,
    /// The hash that was verified: the session is created only if it is still the current one.
    pub password_hash: &'a str,
    /// Digest of the session token.
    pub token_hash: &'a [u8],
    /// Digest of the CSRF token.
    pub csrf_hash: &'a [u8],
    /// Longest life of the session.
    pub lifetime: Duration,
    /// Digest of the session token this one replaces.
    pub replaces: Option<&'a [u8]>,
}

/// A stored session with the current state of its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// Identifier of the session.
    pub id: i64,
    /// Identifier of the account.
    pub user_id: i64,
    /// Username.
    pub username: String,
    /// Role, as it is now.
    pub role: Role,
    /// The account is disabled now.
    pub disabled: bool,
    /// The password must be changed before anything else.
    pub must_change_password: bool,
    /// Digest of the CSRF token.
    pub csrf_hash: Vec<u8>,
    /// Last request that was recorded.
    pub last_seen_at: DateTime<Utc>,
    /// End of the absolute lifetime.
    pub expires_at: DateTime<Utc>,
    /// Time of the database, which wrote the other two.
    pub now: DateTime<Utc>,
}

/// Accounts and sessions.
pub trait AccountStore: Send + Sync {
    /// Creates an account.
    fn create_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Creates an account whose password is temporary: it must be changed at the first
    /// sign-in.
    fn add_user(
        &self,
        username: &Username,
        password_hash: &str,
        role: Role,
    ) -> impl Future<Output = Result<()>> + Send;

    /// The credentials of an account.
    fn credentials(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<Credentials>>> + Send;

    /// All accounts, by name.
    fn users(&self) -> impl Future<Output = Result<Vec<User>>> + Send;

    /// Changes a role; the last enabled administrator cannot be demoted.
    fn set_role(&self, username: &Username, role: Role) -> impl Future<Output = Result<()>> + Send;

    /// Disables (ending its sessions) or enables an account; the last enabled administrator
    /// cannot be disabled.
    fn set_disabled(
        &self,
        username: &Username,
        disabled: bool,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Sets a temporary password, which must be changed, and ends all sessions of the account.
    fn set_temporary_password(
        &self,
        username: &Username,
        password_hash: &str,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Replaces the password with one the user chose, ends the other sessions and lifts the
    /// forced change. False when `old_hash` is no longer the current hash.
    fn change_password(
        &self,
        user_id: i64,
        session_id: i64,
        old_hash: &str,
        new_hash: &str,
    ) -> impl Future<Output = Result<bool>> + Send;

    /// Stores a session. False when the account was disabled or its password changed meanwhile.
    fn create_session(&self, session: NewSession<'_>) -> impl Future<Output = Result<bool>> + Send;

    /// The session with this token digest, expired or not.
    fn session(
        &self,
        token_hash: &[u8],
    ) -> impl Future<Output = Result<Option<SessionRecord>>> + Send;

    /// Records that the session was used now.
    fn touch_session(&self, id: i64) -> impl Future<Output = Result<()>> + Send;

    /// Ends a session.
    fn delete_session(&self, id: i64) -> impl Future<Output = Result<()>> + Send;

    /// Deletes the sessions past their lifetime or unused for `idle`.
    fn purge_sessions(&self, idle: Duration) -> impl Future<Output = Result<()>> + Send;

    /// Creates the account as an administrator who must change the password, only while no
    /// administrator exists. Safe with several instances. True when it was created.
    fn bootstrap_admin(
        &self,
        username: &Username,
        password_hash: &str,
    ) -> impl Future<Output = Result<bool>> + Send;
}
