// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The open status route and the first set-up of the database, which needs the launch token and
//! works only while no database is connected.

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::IntoResponse,
    routing::{get, post, put},
};
use serde_json::json;

use super::{ApiResult, AppState, account::read_input};
use crate::{
    control::{Control, UNUSABLE},
    error::ApiError,
    session,
    settings::DatabaseSettings,
    store::{Actor, Broker, DatabaseStatus, DatabaseView, provision},
};

/// Header that carries the launch token.
pub const SETUP_HEADER: &str = "x-setup-token";
/// Largest body of a set-up request.
const BODY_LIMIT: usize = 4 * 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/status", get(status::<S>))
        .route("/setup/database/test", post(test::<S>))
        .route("/setup/database", put(save::<S>))
        .route("/setup/database/reason", get(reason::<S>))
}

/// Open to everyone. An anonymous caller learns only whether a database is connected; a
/// signed-in one also its details and `setupRequired` (ADR-085). No cache keeps the answer.
async fn status<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let signed_in = session::authenticate(state.store.as_ref(), &headers)
        .await
        .is_ok();
    let database = DatabaseView::of(state.store.database_status(), signed_in);
    let setup = !database.connected && state.control.as_ref().is_some_and(|c| c.has_setup());
    let mut answer = json!({ "database": database });
    if signed_in {
        answer["setupRequired"] = setup.into();
    }
    ([(header::CACHE_CONTROL, "no-store")], Json(answer))
}

/// The holder of the launch token.
fn launcher<'a, S>(state: &'a AppState<S>, headers: &HeaderMap) -> ApiResult<&'a Arc<Control>> {
    headers
        .get(SETUP_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(|token| {
            state
                .control
                .as_ref()
                .filter(|control| control.launch_token_matches(token))
        })
        .ok_or(ApiError::SetupToken)
}

/// Why the saved database does not connect, in a few words; null when none was tried.
async fn reason<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    launcher(&state, &headers)?;
    let reason = match state.store.database_status() {
        DatabaseStatus::NotConnected { reason } if reason.starts_with(UNUSABLE) => {
            Some(provision::short_reason(&reason))
        }
        _ => None,
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "reason": reason })),
    ))
}

/// A failed connection as the set-up page tells it.
fn shortened(error: ApiError) -> ApiError {
    match error {
        ApiError::DatabaseUnreachable(detail) => {
            // The detail holds no secret already.
            tracing::debug!(%detail, "the database cannot be used");
            ApiError::DatabaseUnreachable(format!(
                "cannot use the database: {}",
                provision::short_reason(&detail)
            ))
        }
        other => other,
    }
}

/// The checks of a set-up request, then its fields.
async fn request<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
    uri: &Uri,
    body: Body,
) -> ApiResult<(Arc<Control>, DatabaseSettings)> {
    let control = launcher(state, headers)?;
    session::check_same_site(headers, uri)?;
    if matches!(state.store.database_status(), DatabaseStatus::Connected(_)) {
        return Err(ApiError::Conflict(
            "a database is already connected: an administrator changes it on the settings page"
                .into(),
        ));
    }
    let fields = read_input(body, BODY_LIMIT).await?;
    Ok((Arc::clone(control), fields))
}

async fn test<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let (control, fields) = request(&state, &headers, &uri, body).await?;
    control.test(fields).await.map_err(shortened)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn save<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<StatusCode> {
    let (control, fields) = request(&state, &headers, &uri, body).await?;
    control
        .save_database(fields, &Actor::Operator)
        .await
        .map_err(shortened)?;
    tracing::info!("database set up");
    Ok(StatusCode::NO_CONTENT)
}
