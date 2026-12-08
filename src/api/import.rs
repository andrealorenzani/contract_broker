// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The import of one API file from the browser: it becomes the endpoint definition of the service
//! in the version, as a publication of the build does, with the account as its publisher. The
//! document is never logged.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, Uri},
    routing::put,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiResult, AppState, account::read_input, admin::writer};
use crate::{
    definitions,
    document::{self, Format},
    error::ApiError,
    model::{ServiceName, Version},
    rights::Right,
    store::Broker,
    swagger,
};

/// Largest body of the route: the text is a JSON string, so its escapes need room.
const BODY_LIMIT: usize = 2 * document::TEXT_MAX + 1024;

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new().route(
        "/admin/services/{service}/versions/{version}/import",
        put(import::<S>),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    format: Format,
    document: String,
}

fn invalid(error: impl std::fmt::Display) -> ApiError {
    ApiError::Invalid(error.to_string())
}

/// The OpenAPI document of the file, with the notes of its conversion. A converted document is
/// held to the size limit of a published one.
fn read(upload: &Upload, limit: usize) -> Result<(Value, Vec<String>), ApiError> {
    let tree = document::parse(upload.format, &upload.document).map_err(invalid)?;
    let version = tree.get("swagger");
    let (document, notes) = match version {
        // YAML reads `swagger: 2.0` as a number.
        Some(version)
            if version.as_str().is_some_and(|v| v.starts_with('2'))
                || version.as_f64() == Some(2.0) =>
        {
            let converted = swagger::convert(&tree).map_err(invalid)?;
            (converted.document, converted.notes)
        }
        _ => (tree, Vec::new()),
    };
    if !document
        .get("openapi")
        .is_some_and(|version| version.is_string())
    {
        return Err(ApiError::Invalid(
            "not a Swagger 2.0 or OpenAPI 3 definition".into(),
        ));
    }
    definitions::check_openapi(&document)?;
    let size = serde_json::to_vec(&document).map_err(invalid)?.len();
    if size > limit {
        return Err(ApiError::TooLarge);
    }
    Ok((document, notes))
}

async fn import<S: Broker>(
    State(state): State<AppState<S>>,
    Path((service, version)): Path<(String, String)>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Json<Value>> {
    let session = writer(&state, &headers, &uri, Right::ImportDefinitions).await?;
    let service = ServiceName::new(service)?;
    let version = Version::new(version)?;
    let upload: Upload = read_input(body, BODY_LIMIT).await?;
    let limit = state.body_limit;
    // Reading and converting a large file takes time that other requests do not wait for.
    let (document, notes) = tokio::task::spawn_blocking(move || read(&upload, limit))
        .await
        .map_err(|_| invalid("the file could not be read"))??;
    state
        .store
        .import_endpoints(&service, &version, &document, session.username())
        .await?;
    tracing::info!(actor = session.username(), %service, %version, "definition imported");
    Ok(Json(json!({
        "service": service.as_str(),
        "version": version.as_str(),
        "notes": notes,
    })))
}
