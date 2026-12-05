// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The administration routes of the configuration page. Every handler first calls [`reader`] or
//! [`writer`]: session, CSRF (writes), forced password change, then the right of the role; only
//! then is the body read. Each change is logged with who did it.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, Uri},
    routing::{delete, get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiResult, AppState, account::read_input};
use crate::{
    account::check_password,
    auth,
    control::Control,
    error::ApiError,
    model::{Role, ServiceName, TeamName, Username},
    rights::Right,
    session::{self, Session},
    settings::{Change, DatabaseSettings},
    store::{Broker, DatabaseStatus, StoreError},
};

/// Largest body of an administration request.
const BODY_LIMIT: usize = 16 * 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/admin/users", get(users::<S>))
        .route("/admin/users/{name}/role", put(set_role::<S>))
        .route("/admin/users/{name}/disabled", put(set_disabled::<S>))
        .route("/admin/users/{name}/password", put(reset_password::<S>))
        .route("/admin/teams", get(teams::<S>).post(add_team::<S>))
        .route("/admin/teams/{team}", delete(remove_team::<S>))
        .route(
            "/admin/teams/{team}/services/{service}",
            put(grant::<S>).delete(remove_grant::<S>),
        )
        .route(
            "/admin/teams/{team}/token",
            post(issue_token::<S>).delete(revoke_token::<S>),
        )
        .route("/admin/settings", get(settings::<S>).put(put_settings::<S>))
        .route("/admin/settings/database", put(put_database::<S>))
}

/// The session of a read that needs `right`.
async fn reader<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
    right: Right,
) -> ApiResult<Session> {
    let session = session::authenticate(state.store.as_ref(), headers).await?;
    session.require(right)?;
    Ok(session)
}

/// The session of a write that needs `right`.
async fn writer<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
    uri: &Uri,
    right: Right,
) -> ApiResult<Session> {
    let session = session::authenticate(state.store.as_ref(), headers).await?;
    session.check_csrf(headers, uri)?;
    session.require(right)?;
    Ok(session)
}

/// A thing named in the path that does not exist is a 404.
fn missing(error: StoreError) -> ApiError {
    match error {
        StoreError::Unknown(what) => ApiError::NotFound(format!("unknown {what}")),
        other => other.into(),
    }
}

async fn users<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    reader(&state, &headers, Right::ManageUsers).await?;
    let users = state.store.users().await?;
    Ok(Json(json!({ "users": users })))
}

#[derive(Deserialize)]
struct RoleBody {
    role: Role,
}

async fn set_role<S: Broker>(
    State(state): State<AppState<S>>,
    Path(name): Path<String>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageUsers).await?;
    let user = Username::new(&name)?;
    let RoleBody { role } = read_input(body, BODY_LIMIT).await?;
    state.store.set_role(&user, role).await.map_err(missing)?;
    tracing::info!(actor = session.username(), %user, %role, "role changed");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct DisabledBody {
    disabled: bool,
}

async fn set_disabled<S: Broker>(
    State(state): State<AppState<S>>,
    Path(name): Path<String>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageUsers).await?;
    let user = Username::new(&name)?;
    let DisabledBody { disabled } = read_input(body, BODY_LIMIT).await?;
    state
        .store
        .set_disabled(&user, disabled)
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %user, disabled, "account state changed");
    Ok(StatusCode::NO_CONTENT)
}

/// No `Debug`: it holds a password.
#[derive(Deserialize)]
struct ResetBody {
    password: String,
}

async fn reset_password<S: Broker>(
    State(state): State<AppState<S>>,
    Path(name): Path<String>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageUsers).await?;
    let user = Username::new(&name)?;
    let ResetBody { password } = read_input(body, BODY_LIMIT).await?;
    check_password(&user, &password)?;
    let hash = state.passwords.hash(password).await?;
    state
        .store
        .set_temporary_password(&user, &hash)
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %user, "temporary password set");
    Ok(StatusCode::NO_CONTENT)
}

async fn teams<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    reader(&state, &headers, Right::ManageTeams).await?;
    let teams = state.store.teams().await?;
    Ok(Json(json!({ "teams": teams })))
}

#[derive(Deserialize)]
struct TeamBody {
    name: TeamName,
}

async fn add_team<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let TeamBody { name } = read_input(body, BODY_LIMIT).await?;
    state.store.add_team(&name).await?;
    tracing::info!(actor = session.username(), team = %name, "team created");
    Ok(StatusCode::CREATED)
}

async fn remove_team<S: Broker>(
    State(state): State<AppState<S>>,
    Path(team): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let team = TeamName::new(team)?;
    state.store.remove_team(&team).await.map_err(missing)?;
    tracing::info!(actor = session.username(), %team, "team removed");
    Ok(StatusCode::NO_CONTENT)
}

async fn grant<S: Broker>(
    State(state): State<AppState<S>>,
    Path((team, service)): Path<(String, String)>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let (team, service) = (TeamName::new(team)?, ServiceName::new(service)?);
    state.store.grant(&team, &service).await.map_err(missing)?;
    tracing::info!(actor = session.username(), %team, %service, "service granted");
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_grant<S: Broker>(
    State(state): State<AppState<S>>,
    Path((team, service)): Path<(String, String)>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let (team, service) = (TeamName::new(team)?, ServiceName::new(service)?);
    let removed = state
        .store
        .remove_grant(&team, &service)
        .await
        .map_err(missing)?;
    if !removed {
        return Err(ApiError::NotFound(format!(
            "team {team} had no grant for {service}"
        )));
    }
    tracing::info!(actor = session.username(), %team, %service, "grant removed");
    Ok(StatusCode::NO_CONTENT)
}

/// Issues a token, replacing the active one in the same transaction. This answer is the only
/// place where the token ever appears.
async fn issue_token<S: Broker>(
    State(state): State<AppState<S>>,
    Path(team): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let team = TeamName::new(team)?;
    let token = auth::generate()?;
    let id = state
        .store
        .replace_token(&team, &token.hash)
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %team, token_id = id, "write token issued");
    Ok((
        StatusCode::CREATED,
        Json(json!({"id": id, "token": token.clear})),
    ))
}

async fn revoke_token<S: Broker>(
    State(state): State<AppState<S>>,
    Path(team): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageTeams).await?;
    let team = TeamName::new(team)?;
    let revoked = state
        .store
        .revoke_team_token(&team)
        .await
        .map_err(missing)?;
    if !revoked {
        return Err(ApiError::NotFound(format!(
            "team {team} has no active token"
        )));
    }
    tracing::info!(actor = session.username(), %team, "write token revoked");
    Ok(StatusCode::NO_CONTENT)
}

/// The settings in force and, when they can be changed, what the next start will use.
async fn settings<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    reader(&state, &headers, Right::ViewSettings).await?;
    let mut running = (*state.settings).clone();
    let mut editable = Value::Null;
    if let Some(control) = &state.control {
        editable = control.context.effective()?.masked_view();
        // The database may have been changed since the start.
        if let DatabaseStatus::Connected(info) = state.store.database_status() {
            running.database_engine = info.engine.to_string();
            running.database_host = info.host;
            running.database_name = info.name;
        }
    }
    Ok(Json(json!({ "settings": running, "editable": editable })))
}

fn control<S>(state: &AppState<S>) -> ApiResult<&Control> {
    state
        .control
        .as_deref()
        .ok_or_else(|| ApiError::Conflict("this broker has no settings to change".into()))
}

async fn put_settings<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let change: Change = read_input(body, BODY_LIMIT).await?;
    control(&state)?.change(change).await?;
    tracing::info!(
        actor = session.username(),
        "settings saved for the next start"
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn put_database<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let fields: DatabaseSettings = read_input(body, BODY_LIMIT).await?;
    control(&state)?.save_database(fields).await?;
    tracing::info!(actor = session.username(), "database changed");
    Ok(StatusCode::NO_CONTENT)
}
