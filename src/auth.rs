// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Write tokens: generation, hashing and the check made on every write.

use axum::http::{HeaderMap, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{TryRng, rngs::SysRng};
use sha2::{Digest, Sha256};

use crate::{
    error::ApiError,
    model::ServiceName,
    store::{Access, Store},
};

/// Prefix of every token, so that secret scanners can find leaked ones.
pub const TOKEN_PREFIX: &str = "cbt_";

/// A freshly generated token. It has no `Debug`, so it cannot be logged by accident.
pub struct NewToken {
    /// The value shown once to the administrator.
    pub clear: String,
    /// The only thing the broker keeps.
    pub hash: [u8; 32],
}

/// Generates 256 random bits from the operating system.
pub fn generate() -> Result<NewToken, rand::rngs::SysError> {
    let mut bytes = [0_u8; 32];
    SysRng.try_fill_bytes(&mut bytes)?;
    let clear = format!("{TOKEN_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
    let hash = hash(&clear);
    Ok(NewToken { clear, hash })
}

/// SHA-256 of a token. A random 256-bit token needs no slow password hash.
pub fn hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// The token of an `Authorization: Bearer` header.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// Who is writing, once checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    /// The service written to.
    pub service: ServiceName,
    /// The token used.
    pub token_id: i64,
}

/// The active token of the request and whether its team owns `service`: 401 for a missing,
/// unknown or revoked token, then 422 for an invalid name. Revocations are read on every call, so
/// they take effect at once.
async fn identify<S: Store>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
) -> Result<(ServiceName, Access), ApiError> {
    let token = bearer(headers).ok_or(ApiError::Unauthorized)?;
    let name = ServiceName::new(service);
    let scope = name.as_ref().map_or("", ServiceName::as_str);
    let access = store
        .access(&hash(token), scope)
        .await?
        .filter(|access| !access.revoked)
        .ok_or(ApiError::Unauthorized)?;
    Ok((name?, access))
}

/// The caller of a registration: any active token, for a valid name that may not exist yet.
pub async fn registrant<S: Store>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
) -> Result<Writer, ApiError> {
    let (service, access) = identify(store, headers, service).await?;
    Ok(Writer {
        service,
        token_id: access.token_id,
    })
}

/// Refuses a write to `service` before its body is read: after [`registrant`]'s checks, 404 for
/// a service that is not in the broker (only a registration creates one), then 403 for a service
/// of another team or of no team. This is an early answer only: the owner may change while the
/// body arrives, so the store checks token and owner again in the step that writes.
pub async fn authorize<S: Store>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
) -> Result<Writer, ApiError> {
    let (service, access) = identify(store, headers, service).await?;
    if !access.known {
        return Err(ApiError::NotFound(format!(
            "unknown service {service}: register it first"
        )));
    }
    if !access.owned {
        return Err(ApiError::Forbidden);
    }
    Ok(Writer {
        service,
        token_id: access.token_id,
    })
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn tokens_are_random_prefixed_and_hashed() {
        let first = generate().unwrap();
        let second = generate().unwrap();
        assert!(first.clear.starts_with(TOKEN_PREFIX));
        assert_eq!(first.clear.len(), TOKEN_PREFIX.len() + 43);
        assert_ne!(first.clear, second.clear);
        assert_eq!(first.hash, hash(&first.clear));
        assert_ne!(first.hash, second.hash);
    }

    #[test]
    fn reads_only_bearer_headers() {
        let with = |value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, HeaderValue::from_static(value));
            headers
        };
        assert_eq!(bearer(&with("Bearer abc")), Some("abc"));
        assert_eq!(bearer(&with("bearer  abc ")), Some("abc"));
        for value in ["abc", "Basic abc", "Bearer ", "Bearer"] {
            assert_eq!(bearer(&with(value)), None, "{value}");
        }
        assert_eq!(bearer(&HeaderMap::new()), None);
    }
}
