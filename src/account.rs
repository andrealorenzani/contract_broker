// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Passwords: the policy, Argon2id hashing and verification, and the first administrator.

use std::sync::Arc;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier},
};
use rand::{TryRng, rngs::SysRng};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::model::Username;

/// Fewest characters of a new password.
pub const PASSWORD_MIN_CHARS: usize = 12;
/// Longest password, in bytes: longer input is never hashed.
pub const PASSWORD_MAX_BYTES: usize = 1024;
/// Most passwords hashed or verified at once; each one takes about 19 MiB of memory.
pub const HASH_PERMITS: usize = 4;
/// Name of the account created while no administrator exists.
pub const INITIAL_USERNAME: &str = "admin";
/// Its public first password. The account can do nothing but change it, and the policy refuses it
/// as a new password.
pub const INITIAL_PASSWORD: &str = "password";

/// Verified when the account does not exist, so that sign-in takes the same time. It is made with
/// the default parameters and an arbitrary output: no password matches it.
const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$\
                          Y29udHJhY3QtYnJva2VyLQ$\
                          bm8gcGFzc3dvcmQgZXZlciBtYXRjaGVzIHRoaXMhISE";

/// A new password that the policy refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    /// Fewer than [`PASSWORD_MIN_CHARS`] characters.
    #[error("the password needs at least 12 characters")]
    TooShort,
    /// More than [`PASSWORD_MAX_BYTES`] bytes.
    #[error("the password is longer than 1024 bytes")]
    TooLong,
    /// The password is the username.
    #[error("the password must not be the username")]
    SameAsUsername,
}

/// Checks a new password.
pub fn check_password(username: &Username, password: &str) -> Result<(), PolicyError> {
    if password.len() > PASSWORD_MAX_BYTES {
        Err(PolicyError::TooLong)
    } else if password.chars().count() < PASSWORD_MIN_CHARS {
        Err(PolicyError::TooShort)
    } else if password.eq_ignore_ascii_case(username.as_str()) {
        Err(PolicyError::SameAsUsername)
    } else {
        Ok(())
    }
}

/// A password could not be hashed. The message never holds the password.
#[derive(Debug, thiserror::Error)]
#[error("password hashing failed: {0}")]
pub struct HashError(String);

/// Hashes and verifies passwords on blocking threads, at most [`HASH_PERMITS`] at a time.
#[derive(Debug, Clone)]
pub struct Passwords {
    permits: Arc<Semaphore>,
}

impl Default for Passwords {
    fn default() -> Self {
        Self {
            permits: Arc::new(Semaphore::new(HASH_PERMITS)),
        }
    }
}

impl Passwords {
    async fn permit(&self) -> Result<OwnedSemaphorePermit, HashError> {
        Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|error| HashError(error.to_string()))
    }

    /// Runs the work on a blocking thread. The permit moves with it, so a request that is
    /// abandoned does not free its place while the hash still runs.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, HashError> {
        let permit = self.permit().await?;
        tokio::task::spawn_blocking(move || {
            let result = work();
            drop(permit);
            result
        })
        .await
        .map_err(|error| HashError(error.to_string()))
    }

    /// The Argon2id hash of a password, with a new random salt, as a PHC string.
    pub async fn hash(&self, password: String) -> Result<String, HashError> {
        self.run(move || {
            let mut salt = [0_u8; 16];
            SysRng
                .try_fill_bytes(&mut salt)
                .map_err(|error| HashError(error.to_string()))?;
            Argon2::default()
                .hash_password_with_salt(password.as_bytes(), &salt)
                .map(|hash| hash.to_string())
                .map_err(|error| HashError(error.to_string()))
        })
        .await?
    }

    /// Whether the password matches the stored hash. Without a hash (unknown account) a dummy
    /// one is verified, which takes as long and never matches.
    pub async fn verify(
        &self,
        password: String,
        stored: Option<String>,
    ) -> Result<bool, HashError> {
        if password.len() > PASSWORD_MAX_BYTES {
            return Ok(false);
        }
        self.run(move || {
            let known = stored.is_some();
            let hash = stored.as_deref().unwrap_or(DUMMY_HASH);
            let matches = Argon2::default()
                .verify_password(password.as_bytes(), hash)
                .is_ok();
            known && matches
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use argon2::password_hash::phc::PasswordHash;

    use super::*;

    #[test]
    fn the_policy_counts_characters_and_bytes() {
        // covers: REQ-034
        let name = Username::new("ada.lovelace").unwrap();
        let check = |password: &str| check_password(&name, password);
        assert_eq!(check("elevenchars"), Err(PolicyError::TooShort));
        // Characters, not bytes: eleven two-byte letters are still too short.
        assert_eq!(check(&"é".repeat(11)), Err(PolicyError::TooShort));
        assert_eq!(check(&"é".repeat(12)), Ok(()));
        assert_eq!(check("twelve chars"), Ok(()));
        assert_eq!(check(&"a".repeat(PASSWORD_MAX_BYTES)), Ok(()));
        assert_eq!(
            check(&"a".repeat(PASSWORD_MAX_BYTES + 1)),
            Err(PolicyError::TooLong)
        );
        assert_eq!(check("Ada.Lovelace"), Err(PolicyError::SameAsUsername));
        assert_eq!(check(INITIAL_PASSWORD), Err(PolicyError::TooShort));
    }

    // covers: REQ-034
    #[tokio::test]
    async fn only_a_salted_argon2id_hash_comes_out_and_verifies() {
        let passwords = Passwords::default();
        let secret = "correct horse battery";
        let first = passwords.hash(secret.into()).await.unwrap();
        let second = passwords.hash(secret.into()).await.unwrap();
        assert!(
            first.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{first}"
        );
        assert!(!first.contains(secret));
        assert_ne!(first, second, "each hash has its own salt");
        let verify = |password: &str, hash: Option<&String>| {
            passwords.verify(password.into(), hash.cloned())
        };
        assert!(verify(secret, Some(&first)).await.unwrap());
        assert!(!verify("correct horse", Some(&first)).await.unwrap());
        assert!(!verify(secret, None).await.unwrap());
        assert!(!verify(secret, Some(&"not a hash".into())).await.unwrap());
        let long = "a".repeat(PASSWORD_MAX_BYTES + 1);
        assert!(!verify(&long, Some(&first)).await.unwrap());
    }

    #[test]
    fn the_dummy_hash_costs_as_much_as_a_real_one() {
        let dummy = PasswordHash::new(DUMMY_HASH).unwrap();
        let real = Argon2::default()
            .hash_password_with_salt(b"x", &[7; 16])
            .unwrap();
        assert_eq!(dummy.algorithm, real.algorithm);
        assert_eq!(dummy.params.to_string(), real.params.to_string());
        assert_eq!(dummy.hash.unwrap().len(), real.hash.unwrap().len());
        // The verification really computes the hash (it does not fail on parsing).
        assert_eq!(
            Argon2::default().verify_password(b"x", DUMMY_HASH),
            Err(argon2::password_hash::Error::PasswordInvalid)
        );
    }

    // covers: REQ-034
    #[tokio::test]
    async fn no_more_than_four_hashes_run_at_once() {
        let passwords = Passwords::default();
        let mut held = Vec::new();
        for _ in 0..HASH_PERMITS {
            held.push(passwords.permit().await.unwrap());
        }
        let waiting = tokio::time::timeout(
            std::time::Duration::from_millis(50),
            passwords.hash("a waiting password".into()),
        )
        .await;
        assert!(waiting.is_err(), "the fifth hash waits");
        held.pop();
        assert!(passwords.hash("a waiting password".into()).await.is_ok());
    }
}
