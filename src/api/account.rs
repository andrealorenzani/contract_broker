// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Registration, sign-in, sign-out and one's own password.

use axum::{
    Extension, Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{post, put},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::{ApiResult, AppState, read_body};
use crate::{
    account::check_password,
    auth,
    error::ApiError,
    model::{Role, Username},
    session::{self, IDLE_TIMEOUT, LIFETIME},
    store::{Broker, NewSession},
    throttle,
    transport::{Peer, client_address},
};
use chrono::Utc;

/// Largest body of registration, sign-in and password change.
const BODY_LIMIT: usize = 4 * 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/accounts", post(register::<S>))
        .route(
            "/session",
            post(sign_in::<S>).get(current::<S>).delete(sign_out::<S>),
        )
        .route("/session/password", put(change_password::<S>))
}

/// Reads a small JSON body into `T`. The message never repeats what was sent: it may hold a
/// password.
pub(super) async fn read_input<T: DeserializeOwned>(body: Body, limit: usize) -> ApiResult<T> {
    let bytes = read_body(body, limit).await?;
    serde_json::from_slice(&bytes)
        .map_err(|_| ApiError::Invalid("the request body is not the expected JSON object".into()))
}

/// No `Debug`: it holds a password.
#[derive(Deserialize)]
struct CredentialsBody {
    username: String,
    password: String,
}

async fn register<S: Broker>(
    State(state): State<AppState<S>>,
    // Set by the listener from the connection; a router that is not served has none.
    peer: Option<Extension<Peer>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Response> {
    session::check_same_site(&headers, &uri)?;
    if let Some(Extension(Peer(peer))) = peer {
        let address = client_address(peer, &headers, &state.proxies);
        let key = format!("register:{address}");
        if !state
            .store
            .attempt(&key, &throttle::REGISTRATION, Utc::now())
            .await?
        {
            tracing::warn!(%address, "too many registrations from this address");
            return Err(ApiError::TooManyRequests);
        }
    }
    let input: CredentialsBody = read_input(body, BODY_LIMIT).await?;
    let username = Username::new(&input.username)?;
    check_password(&username, &input.password)?;
    let hash = state.passwords.hash(input.password).await?;
    state
        .store
        .create_user(&username, &hash, Role::Untrusted)
        .await?;
    tracing::info!(%username, "account registered");
    let account = json!({"username": username, "role": Role::Untrusted});
    Ok((StatusCode::CREATED, Json(account)).into_response())
}

/// The account as sign-in and `GET /session` describe it.
fn describe(
    username: &str,
    role: Role,
    must_change_password: bool,
    csrf_token: &str,
) -> Json<Value> {
    Json(json!({
        "username": username,
        "role": role,
        "must_change_password": must_change_password,
        "csrf_token": csrf_token,
    }))
}

/// Counts a sign-in under `key`; true when there is nothing to count or it is allowed.
async fn attempt<S: Broker>(state: &AppState<S>, key: Option<&str>) -> ApiResult<bool> {
    match key {
        Some(key) => Ok(state
            .store
            .attempt(key, &throttle::SIGN_IN, Utc::now())
            .await?),
        None => Ok(true),
    }
}

async fn sign_in<S: Broker>(
    State(state): State<AppState<S>>,
    peer: Option<Extension<Peer>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Response> {
    session::check_same_site(&headers, &uri)?;
    let input: CredentialsBody = read_input(body, BODY_LIMIT).await?;
    // An invalid name is an unknown user: same answer, same time.
    let username = Username::new(&input.username).ok();
    let found = match &username {
        Some(username) => state.store.credentials(username).await?,
        None => None,
    };
    // Counted before the password is checked, so that parallel guesses cannot pass the
    // limits. Unknown names are counted as well, so a locked name does not show that the
    // account exists. An administrator is not locked by name, which anybody could use to shut
    // every administrator out; the limit of the address holds for everybody.
    let address_key = peer.map(|Extension(Peer(peer))| {
        let address = client_address(peer, &headers, &state.proxies);
        format!("signin-address:{address}")
    });
    let administrator = found
        .as_ref()
        .is_some_and(|account| account.role == Role::Admin);
    let key = username
        .as_ref()
        .filter(|_| !administrator)
        .map(|name| format!("login:{name}"));
    let address_allowed = attempt(&state, address_key.as_deref()).await?;
    // A refused address counts nothing against the account.
    let allowed = address_allowed && attempt(&state, key.as_deref()).await?;
    let stored = found.as_ref().map(|account| account.password_hash.clone());
    let verified = state.passwords.verify(input.password, stored).await?;
    let (Some(username), Some(account)) = (username, found) else {
        return Err(ApiError::InvalidCredentials);
    };
    if !allowed {
        tracing::warn!(%username, "sign-in refused: too many failed sign-ins");
        return Err(ApiError::InvalidCredentials);
    }
    if !verified || account.disabled {
        return Err(ApiError::InvalidCredentials);
    }
    if let Some(key) = &key {
        state.store.forget_attempts(key).await?;
    }
    // The address keeps its earlier failures: a success must not clear the way for guesses at
    // other accounts.
    if let Some(key) = &address_key {
        state.store.forgive_attempt(key, &throttle::SIGN_IN).await?;
    }
    let token = session::generate()?;
    let csrf_token = session::csrf_token(&token.clear);
    let replaced = session::cookie_token(&headers).map(auth::hash);
    state.store.purge_sessions(IDLE_TIMEOUT).await?;
    let created = state
        .store
        .create_session(NewSession {
            user_id: account.user_id,
            password_hash: &account.password_hash,
            token_hash: &token.hash,
            csrf_hash: &auth::hash(&csrf_token),
            lifetime: LIFETIME,
            replaces: replaced.as_ref().map(<[u8; 32]>::as_slice),
        })
        .await?;
    if !created {
        return Err(ApiError::InvalidCredentials);
    }
    tracing::info!(%username, "signed in");
    let cookie = session::set_cookie(&token.clear)?;
    let described = describe(
        username.as_str(),
        account.role,
        account.must_change_password,
        &csrf_token,
    );
    Ok(([(header::SET_COOKIE, cookie)], described).into_response())
}

async fn current<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let session = session::authenticate(state.store.as_ref(), &headers).await?;
    Ok(describe(
        session.username(),
        session.role(),
        session.record.must_change_password,
        &session.csrf_token,
    ))
}

async fn sign_out<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<Response> {
    let session = session::authenticate(state.store.as_ref(), &headers).await?;
    session.check_csrf(&headers, &uri)?;
    state.store.delete_session(session.record.id).await?;
    tracing::info!(username = session.username(), "signed out");
    let cookie = [(header::SET_COOKIE, session::clear_cookie()?)];
    Ok((StatusCode::NO_CONTENT, cookie).into_response())
}

/// No `Debug`: it holds passwords.
#[derive(Deserialize)]
struct PasswordBody {
    current: String,
    new: String,
}

/// Allowed to every signed-in account, also while the change is forced.
async fn change_password<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = session::authenticate(state.store.as_ref(), &headers).await?;
    session.check_csrf(&headers, &uri)?;
    let input: PasswordBody = read_input(body, BODY_LIMIT).await?;
    let username = Username::new(session.username())?;
    let account = state
        .store
        .credentials(&username)
        .await?
        .ok_or(ApiError::Unauthenticated)?;
    let stored = Some(account.password_hash.clone());
    if !state
        .passwords
        .verify(input.current.clone(), stored)
        .await?
    {
        return Err(ApiError::InvalidCredentials);
    }
    check_password(&username, &input.new)?;
    // Keeping a temporary or initial password would defeat the forced change.
    if input.new == input.current {
        return Err(ApiError::Invalid(
            "the new password must differ from the current one".into(),
        ));
    }
    let hash = state.passwords.hash(input.new).await?;
    let changed = state
        .store
        .change_password(
            account.user_id,
            session.record.id,
            &account.password_hash,
            &hash,
        )
        .await?;
    if !changed {
        return Err(ApiError::Conflict(
            "the account changed meanwhile: sign in again".into(),
        ));
    }
    tracing::info!(%username, "changed own password");
    Ok(StatusCode::NO_CONTENT)
}
