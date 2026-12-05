// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The histories, as open reads. There is no route that changes or removes an entry.

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiResult, AppState};
use crate::{
    error::ApiError,
    model::ServiceName,
    store::{Broker, FailedRun, FaultEvent, HISTORY_DEFAULT, HISTORY_MAX},
};

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/history/outages", get(read_outages::<S>))
        .route("/history/broken-contracts", get(read_broken::<S>))
}

/// Which entries are asked for.
#[derive(Debug, Default, Deserialize)]
struct Page {
    service: Option<String>,
    limit: Option<i64>,
    /// The identifier of the last entry of the previous page.
    before: Option<String>,
}

impl Page {
    fn service(&self) -> ApiResult<Option<ServiceName>> {
        Ok(self.service.as_deref().map(ServiceName::new).transpose()?)
    }

    /// A request beyond the maximum is cut to it.
    fn limit(&self) -> i64 {
        self.limit.unwrap_or(HISTORY_DEFAULT).clamp(1, HISTORY_MAX)
    }
}

fn invalid_cursor() -> ApiError {
    ApiError::Invalid("invalid cursor: use the id of the last entry received".into())
}

/// Declarations about faults, newest first.
async fn outages<S: Broker>(store: &S, page: &Page) -> ApiResult<Vec<FaultEvent>> {
    let service = page.service()?;
    let before = page.before.as_deref();
    if before.is_some_and(|id| uuid::Uuid::parse_str(id).is_err()) {
        return Err(invalid_cursor());
    }
    Ok(store
        .fault_events(service.as_ref(), before, page.limit())
        .await?)
}

/// Failed verification runs, newest first.
async fn broken_contracts<S: Broker>(store: &S, page: &Page) -> ApiResult<Vec<FailedRun>> {
    let service = page.service()?;
    let before = page
        .before
        .as_deref()
        .map(|id| id.parse::<i64>().map_err(|_| invalid_cursor()))
        .transpose()?;
    Ok(store
        .failed_runs(service.as_ref(), before, page.limit())
        .await?)
}

async fn read_outages<S: Broker>(
    State(state): State<AppState<S>>,
    Query(page): Query<Page>,
) -> ApiResult<Json<Value>> {
    let entries = outages(state.store.as_ref(), &page).await?;
    Ok(Json(json!({ "outages": entries })))
}

async fn read_broken<S: Broker>(
    State(state): State<AppState<S>>,
    Query(page): Query<Page>,
) -> ApiResult<Json<Value>> {
    let entries = broken_contracts(state.store.as_ref(), &page).await?;
    Ok(Json(json!({ "brokenContracts": entries })))
}
