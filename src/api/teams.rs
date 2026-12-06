// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The registration of a service to the team of a token, and the open reads of teams.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiResult, AppState, read_body};
use crate::{
    auth, definitions,
    error::ApiError,
    model::{ServiceName, TeamName},
    store::{Broker, Registration, TeamOverview},
};

/// Largest body of a registration, which holds at most an alias.
const BODY_LIMIT: usize = 4 * 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/services/{service}/registration", put(register::<S>))
        .route("/teams", get(teams::<S>))
        .route("/teams/{team}", get(team::<S>))
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistrationBody {
    alias: Option<ServiceName>,
}

/// 201 when the service becomes the team's, 204 when it already was, 403 when it is another's.
async fn register<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    let writer = auth::registrant(state.store.as_ref(), &headers, &service).await?;
    let body = read_body(body, BODY_LIMIT).await?;
    let RegistrationBody { alias } = if body.trim_ascii().is_empty() {
        RegistrationBody::default()
    } else {
        serde_json::from_value(definitions::parse(&body)?)
            .map_err(|error| ApiError::Invalid(format!("invalid registration: {error}")))?
    };
    let outcome = state
        .store
        .register(&writer.service, alias.as_ref(), writer.token_id)
        .await?;
    match outcome {
        Registration::Registered => {
            tracing::info!(service = %writer.service, token_id = writer.token_id, "service registered");
            Ok(StatusCode::CREATED)
        }
        Registration::Owned => Ok(StatusCode::NO_CONTENT),
        Registration::OtherTeam => Err(ApiError::Forbidden),
    }
}

/// A team as the open reads show it: nothing about its token.
fn view(team: &TeamOverview) -> Value {
    json!({"name": team.name, "services": team.services})
}

async fn teams<S: Broker>(State(state): State<AppState<S>>) -> ApiResult<Json<Value>> {
    let teams = state.store.teams().await?;
    let shown: Vec<Value> = teams.iter().filter(|t| !t.removed).map(view).collect();
    Ok(Json(json!({ "teams": shown })))
}

async fn team<S: Broker>(
    State(state): State<AppState<S>>,
    Path(name): Path<String>,
) -> ApiResult<Json<Value>> {
    let name = TeamName::new(name)?;
    state
        .store
        .teams()
        .await?
        .iter()
        .find(|t| !t.removed && t.name == name.as_str())
        .map(|t| Json(view(t)))
        .ok_or_else(|| ApiError::NotFound(format!("unknown team {name}")))
}
