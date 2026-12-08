// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The administration routes of the configuration page. Every handler first calls [`reader`] or
//! [`writer`]: session, CSRF (writes), forced password change, then the right of the role; only
//! then is the body read. Each change is logged with who did it.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, Uri},
    response::Response,
    routing::{delete, get, post, put},
};
use chrono::Utc;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::{
    ApiResult, AppState,
    account::read_input,
    paging::{self, PageQuery},
};
use crate::{
    account::check_password,
    auth,
    control::{self, Control},
    error::ApiError,
    model::{Role, ServiceName, TeamName, Username},
    retention,
    rights::Right,
    session::{self, Session},
    settings::{Change, DatabaseSettings, RunningChange, StartupChange},
    store::{Actor, AuditEvent, Broker, DatabaseStatus, RetentionPolicy, StoreError, User},
};

/// Largest body of an administration request.
pub(super) const BODY_LIMIT: usize = 16 * 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/admin/users", get(users::<S>).post(add_user::<S>))
        .route("/admin/users/{name}/role", put(set_role::<S>))
        .route("/admin/users/{name}/disabled", put(set_disabled::<S>))
        .route("/admin/users/{name}/password", put(reset_password::<S>))
        .route("/admin/teams", get(teams::<S>).post(add_team::<S>))
        .route("/admin/teams/{team}", delete(remove_team::<S>))
        .route("/admin/services/{service}/team", put(assign_service::<S>))
        .route(
            "/admin/teams/{team}/token",
            post(issue_token::<S>).delete(revoke_token::<S>),
        )
        .route("/admin/settings", get(settings::<S>))
        .route(
            "/admin/settings/retention",
            get(retention_settings::<S>).put(put_retention::<S>),
        )
        .route("/admin/settings/running", put(put_running::<S>))
        .route("/admin/settings/startup", put(put_startup::<S>))
        .route("/admin/settings/database", put(put_database::<S>))
}

/// The session of a read that needs `right`.
pub(super) async fn reader<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
    right: Right,
) -> ApiResult<Session> {
    let session = session::authenticate(state.store.as_ref(), headers).await?;
    session.require(right)?;
    Ok(session)
}

/// The session of a write that needs `right`.
pub(super) async fn writer<S: Broker>(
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

/// The account of the session, as the histories name it.
pub(super) fn actor(session: &Session) -> Actor {
    Actor::Account(session.username().to_owned())
}

/// Enters a configuration change made on the page in the audit history. Passwords and tokens
/// are never given to it.
async fn record<S: Broker>(
    state: &AppState<S>,
    session: &Session,
    subject: String,
    old: Option<String>,
    new: Option<String>,
) {
    let event = AuditEvent::setting(&actor(session), subject, old, new);
    control::audit(state.store.as_ref(), event).await;
}

/// The account of this name, for its values before a change.
async fn account_of<S: Broker>(state: &AppState<S>, name: &Username) -> ApiResult<Option<User>> {
    let users = state.store.users().await?;
    Ok(users
        .into_iter()
        .find(|user| user.username == name.as_str()))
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
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    reader(&state, &headers, Right::ManageUsers).await?;
    let page = query.fixed()?;
    let users = state.store.users().await?;
    Ok(paging::answer(page, "users", users))
}

/// No `Debug`: it holds a password.
#[derive(Deserialize)]
struct UserBody {
    username: String,
    password: String,
    role: Role,
}

/// Creates an account with a temporary password, which must be changed at its first sign-in.
async fn add_user<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ManageUsers).await?;
    let UserBody {
        username,
        password,
        role,
    } = read_input(body, BODY_LIMIT).await?;
    let username = Username::new(&username)?;
    check_password(&username, &password)?;
    let hash = state.passwords.hash(password).await?;
    state.store.add_user(&username, &hash, role).await?;
    tracing::info!(actor = session.username(), user = %username, %role, "account created");
    record(
        &state,
        &session,
        format!("user {username}"),
        None,
        Some(format!("created with the role {role}")),
    )
    .await;
    Ok(StatusCode::CREATED)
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
    let before = account_of(&state, &user).await?;
    state.store.set_role(&user, role).await.map_err(missing)?;
    tracing::info!(actor = session.username(), %user, %role, "role changed");
    let old = before.map(|account| account.role.to_string());
    let subject = format!("role of {user}");
    record(&state, &session, subject, old, Some(role.to_string())).await;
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
    let before = account_of(&state, &user).await?;
    state
        .store
        .set_disabled(&user, disabled)
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %user, disabled, "account state changed");
    let words = |disabled| if disabled { "disabled" } else { "enabled" }.to_owned();
    let old = before.map(|account| words(account.disabled));
    let subject = format!("state of {user}");
    record(&state, &session, subject, old, Some(words(disabled))).await;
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
    let subject = format!("password of {user} (changed)");
    record(&state, &session, subject, None, None).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn teams<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    reader(&state, &headers, Right::ManageTeams).await?;
    let page = query.fixed()?;
    let teams = state.store.teams().await?;
    Ok(paging::answer(page, "teams", teams))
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
    let subject = format!("team {name}");
    record(&state, &session, subject, None, Some("created".into())).await;
    Ok(StatusCode::CREATED)
}

async fn remove_team<S: Broker>(
    State(state): State<AppState<S>>,
    Path(team): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::RemoveTeams).await?;
    let team = TeamName::new(team)?;
    state
        .store
        .remove_team(&team, &actor(&session))
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %team, "team removed");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct AssignBody {
    team: TeamName,
}

/// Gives a service to another team.
async fn assign_service<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::AssignServices).await?;
    let service = ServiceName::new(service)?;
    let AssignBody { team } = read_input(body, BODY_LIMIT).await?;
    state
        .store
        .assign_service(&service, &team, &actor(&session))
        .await
        .map_err(missing)?;
    tracing::info!(actor = session.username(), %service, %team, "service assigned");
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
    let subject = format!("write token of {team} (changed)");
    record(
        &state,
        &session,
        subject,
        None,
        Some(format!("number {id}")),
    )
    .await;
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
    let subject = format!("write token of {team}");
    record(&state, &session, subject, None, Some("revoked".into())).await;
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
    let certificate = state
        .control
        .as_deref()
        .and_then(Control::certificates)
        .and_then(|certificates| certificates.expiry(Utc::now()));
    Ok(Json(json!({
        "settings": running,
        "editable": editable,
        "certificate": certificate,
    })))
}

pub(super) fn control<S>(state: &AppState<S>) -> ApiResult<&Control> {
    state
        .control
        .as_deref()
        .ok_or_else(|| ApiError::Conflict("this broker has no settings to change".into()))
}

async fn retention_settings<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<RetentionPolicy>> {
    reader(&state, &headers, Right::ViewSettings).await?;
    Ok(Json(state.store.retention_policy().await?))
}

/// The settings are in the database: they hold at once for every instance that shares it.
async fn put_retention<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let policy: RetentionPolicy = read_input(body, BODY_LIMIT).await?;
    retention::check(&policy).map_err(ApiError::Invalid)?;
    let before = state.store.retention_policy().await?;
    state.store.set_retention_policy(&policy).await?;
    tracing::info!(actor = session.username(), "retention settings saved");
    let words = |p: RetentionPolicy| {
        let state = if p.enabled { "on" } else { "off" };
        format!(
            "{state}, runs {} months and {} per service, history {} months",
            p.run_months, p.run_limit, p.history_months
        )
    };
    record(
        &state,
        &session,
        "retention".into(),
        Some(words(before)),
        Some(words(policy)),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Saves a part of the start-up settings for the next start.
async fn save_settings<S: Broker, C: DeserializeOwned + Into<Change>>(
    state: AppState<S>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let change: C = read_input(body, BODY_LIMIT).await?;
    control(&state)?
        .change(change.into(), &actor(&session))
        .await?;
    tracing::info!(actor = session.username(), "settings saved");
    Ok(StatusCode::NO_CONTENT)
}

async fn put_running<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    save_settings::<S, RunningChange>(state, headers, uri, body).await
}

async fn put_startup<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    save_settings::<S, StartupChange>(state, headers, uri, body).await
}

async fn put_database<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let fields: DatabaseSettings = read_input(body, BODY_LIMIT).await?;
    control(&state)?
        .save_database(fields, &actor(&session))
        .await?;
    tracing::info!(actor = session.username(), "database changed");
    Ok(StatusCode::NO_CONTENT)
}
