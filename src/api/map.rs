// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Map and faults (open reads), aliases and faults written with a team token, and faults written
//! from the page with a session.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, Uri},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiResult, AppState, read_body, read_json};
use crate::{
    auth,
    error::ApiError,
    map,
    model::ServiceName,
    rights::Right,
    session,
    store::{Actor, Broker, StoreError},
};

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/map", get(read_map::<S>))
        .route("/faults", get(read_faults::<S>))
        .route("/services/{service}/alias", put(put_alias::<S>))
        .route("/services/{service}/outage", post(outage::<S>))
        .route(
            "/services/{service}/fault",
            put(token_set::<S>).delete(token_clear::<S>),
        )
}

/// The fault routes of the page, added to the routes that no cache may keep.
pub(super) fn admin_routes<S: Broker>() -> Router<AppState<S>> {
    Router::new().route(
        "/admin/services/{service}/fault",
        put(session_set::<S>).delete(session_clear::<S>),
    )
}

/// The map as the REST API and MCP return it.
pub(crate) async fn map_value<S: Broker>(store: &S) -> ApiResult<Value> {
    let built = map::build(store.map_data().await?);
    serde_json::to_value(built).map_err(|error| ApiError::Internal(Box::new(error)))
}

/// The faults and their notifications.
pub(crate) async fn faults_value<S: Broker>(store: &S) -> ApiResult<Value> {
    let data = store.map_data().await?;
    let faults = data.faults.clone();
    let built = map::build(data);
    Ok(json!({ "faults": faults, "notifications": built.notifications }))
}

/// A fault of a service the broker does not know is a 404.
fn missing(error: StoreError) -> ApiError {
    match error {
        StoreError::Unknown(what) => ApiError::NotFound(format!("unknown {what}")),
        other => other.into(),
    }
}

/// The team of a token that covers the service, with the service it may write for.
async fn team_writer<S: Broker>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
) -> ApiResult<(auth::Writer, Actor)> {
    let writer = auth::authorize(store, headers, service).await?;
    let team = store
        .team_of_token(writer.token_id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    let actor = Actor::Team(team, writer.token_id);
    Ok((writer, actor))
}

/// Sets or clears a fault with a team token that covers the service.
pub(crate) async fn change_fault<S: Broker>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
    faulty: bool,
) -> ApiResult<()> {
    let (writer, actor) = team_writer(store, headers, service).await?;
    if faulty {
        store
            .set_fault(&writer.service, &actor)
            .await
            .map_err(missing)?;
    } else {
        store
            .clear_fault(&writer.service, &actor)
            .await
            .map_err(missing)?;
    }
    tracing::info!(service = %writer.service, faulty, token_id = writer.token_id, "fault changed");
    Ok(())
}

/// Largest body of an outage declaration, which carries nothing.
const OUTAGE_LIMIT: usize = 4 * 1024;

/// A service declares that it is down: it is marked as faulty and its neighbours are named.
/// The one operation of the REST route and of the MCP tool.
pub(crate) async fn declare_outage<S: Broker>(
    store: &S,
    headers: &HeaderMap,
    service: &str,
) -> ApiResult<Value> {
    let (writer, actor) = team_writer(store, headers, service).await?;
    declare(store, writer, actor).await
}

async fn declare<S: Broker>(store: &S, writer: auth::Writer, actor: Actor) -> ApiResult<Value> {
    // Computed before the mark is written, then both are written.
    let data = store.map_data().await?;
    if !data
        .services
        .iter()
        .any(|node| node.name == writer.service.as_str())
    {
        return Err(missing(StoreError::Unknown("service")));
    }
    let affected = map::affected(writer.service.as_str(), &data);
    store
        .declare_outage(&writer.service, &actor, &affected)
        .await
        .map_err(missing)?;
    tracing::info!(service = %writer.service, token_id = writer.token_id, "outage declared");
    Ok(json!({ "affectedComponents": affected }))
}

async fn outage<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<Json<Value>> {
    let store = state.store.as_ref();
    let (writer, actor) = team_writer(store, &headers, &service).await?;
    let body = read_body(body, OUTAGE_LIMIT).await?;
    let text = body.trim_ascii();
    if !text.is_empty() && text != b"{}" {
        return Err(ApiError::Invalid("the body must be empty or {}".into()));
    }
    declare(store, writer, actor).await.map(Json)
}

async fn read_map<S: Broker>(State(state): State<AppState<S>>) -> ApiResult<Json<Value>> {
    map_value(state.store.as_ref()).await.map(Json)
}

async fn read_faults<S: Broker>(State(state): State<AppState<S>>) -> ApiResult<Json<Value>> {
    faults_value(state.store.as_ref()).await.map(Json)
}

#[derive(Deserialize)]
struct AliasBody {
    alias: Option<ServiceName>,
}

async fn put_alias<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    let writer = auth::authorize(state.store.as_ref(), &headers, &service).await?;
    let value = read_json(body, state.body_limit).await?;
    // An absent field must not remove an alias by mistake.
    if value.get("alias").is_none() {
        return Err(ApiError::Invalid("the field 'alias' is required".into()));
    }
    let AliasBody { alias } = serde_json::from_value(value)
        .map_err(|error| ApiError::Invalid(format!("invalid alias: {error}")))?;
    state
        .store
        .set_alias(&writer.service, alias.as_ref(), Some(writer.token_id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn token_set<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    change_fault(state.store.as_ref(), &headers, &service, true).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn token_clear<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    change_fault(state.store.as_ref(), &headers, &service, false).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn session_change<S: Broker>(
    state: AppState<S>,
    service: String,
    headers: HeaderMap,
    uri: Uri,
    faulty: bool,
) -> ApiResult<StatusCode> {
    let session = session::authenticate(state.store.as_ref(), &headers).await?;
    session.check_csrf(&headers, &uri)?;
    session.require(Right::MarkFaults)?;
    let service = ServiceName::new(service)?;
    let actor = Actor::Account(session.username().to_owned());
    if faulty {
        state
            .store
            .set_fault(&service, &actor)
            .await
            .map_err(missing)?;
    } else {
        state
            .store
            .clear_fault(&service, &actor)
            .await
            .map_err(missing)?;
    }
    tracing::info!(actor = session.username(), %service, faulty, "fault changed");
    Ok(StatusCode::NO_CONTENT)
}

async fn session_set<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    session_change(state, service, headers, uri, true).await
}

async fn session_clear<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    session_change(state, service, headers, uri, false).await
}
