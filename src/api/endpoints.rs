// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The endpoint listing: one row for each operation of the endpoint definitions, with filters.

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ApiResult, AppState};
use crate::{
    error::ApiError,
    model::{ServiceName, Version},
    store::{Broker, DocumentKind},
};

/// Most rows of one answer.
const ROW_LIMIT: usize = 1000;
/// The operations of an OpenAPI path item.
const METHODS: [&str; 8] = [
    "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "TRACE",
];

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new().route("/endpoints", get(endpoints::<S>))
}

/// The filters; an empty one counts as absent.
#[derive(Default, Deserialize)]
struct Filters {
    service: Option<String>,
    team: Option<String>,
    method: Option<String>,
    path: Option<String>,
    version: Option<String>,
}

#[derive(Debug, Serialize)]
struct Row {
    service: String,
    team: Option<String>,
    version: String,
    method: &'static str,
    path: String,
    summary: Option<String>,
    document: String,
}

#[derive(Serialize)]
struct Listing {
    endpoints: Vec<Row>,
    truncated: bool,
}

fn given(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

/// The method in capitals, when it is one of an HTTP operation.
fn known_method(name: &str) -> Option<&'static str> {
    METHODS.into_iter().find(|m| m.eq_ignore_ascii_case(name))
}

/// The operations of a definition that pass the filters, by path and method. `wanted_path` is
/// in lower case.
fn operations(
    document: &Value,
    method: Option<&str>,
    wanted_path: Option<&str>,
) -> Vec<(String, &'static str, Option<String>)> {
    let mut found = Vec::new();
    let paths = document.get("paths").and_then(Value::as_object);
    for (path, item) in paths.into_iter().flatten() {
        if wanted_path.is_some_and(|wanted| !path.to_lowercase().contains(wanted)) {
            continue;
        }
        for (name, operation) in item.as_object().into_iter().flatten() {
            let Some(name) = known_method(name).filter(|n| method.is_none_or(|m| m == *n)) else {
                continue;
            };
            let summary = operation.get("summary").and_then(Value::as_str);
            found.push((path.clone(), name, summary.map(str::to_owned)));
        }
    }
    found.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    found
}

/// An unknown service or team gives an empty list.
async fn endpoints<S: Broker>(
    State(state): State<AppState<S>>,
    Query(filters): Query<Filters>,
) -> ApiResult<Json<impl Serialize>> {
    let method = match given(filters.method) {
        Some(name) => Some(
            known_method(&name).ok_or_else(|| ApiError::Invalid("unknown HTTP method".into()))?,
        ),
        None => None,
    };
    let version = given(filters.version).map(Version::new).transpose()?;
    let path = given(filters.path).map(|p| p.to_lowercase());
    let (service, team) = (given(filters.service), given(filters.team));

    let mut rows = Vec::new();
    // The services come by name, so the reading stops as soon as the answer is full.
    for info in state.store.services().await? {
        if service.as_ref().is_some_and(|s| *s != info.name) || team.is_some() && team != info.team
        {
            continue;
        }
        let name = ServiceName::new(info.name)?;
        let chosen = match &version {
            Some(version) => Some(version.to_string()),
            None => state.store.latest_endpoints_version(&name).await?,
        };
        let Some(chosen) = chosen else { continue };
        let Some(document) = state
            .store
            .document(&name, &chosen, DocumentKind::Endpoints)
            .await?
        else {
            continue;
        };
        for (found_path, method, summary) in operations(&document, method, path.as_deref()) {
            rows.push(Row {
                service: name.to_string(),
                team: info.team.clone(),
                version: chosen.clone(),
                method,
                path: found_path,
                summary,
                document: format!("/api/v1/services/{name}/versions/{chosen}/endpoints"),
            });
        }
        if rows.len() > ROW_LIMIT {
            break;
        }
    }
    let truncated = rows.len() > ROW_LIMIT;
    rows.truncate(ROW_LIMIT);
    Ok(Json(Listing {
        endpoints: rows,
        truncated,
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // covers: REQ-076, REQ-077
    #[test]
    fn only_operations_are_listed_and_filters_combine() {
        let document = json!({"paths": {
            "/b": {"get": {"summary": "read b"}, "parameters": [], "post": {}},
            "/a/{id}": {"delete": {}, "x-note": "not an operation"}
        }});
        let all = operations(&document, None, None);
        assert_eq!(
            all.iter().map(|o| (o.0.as_str(), o.1)).collect::<Vec<_>>(),
            [("/a/{id}", "DELETE"), ("/b", "GET"), ("/b", "POST")]
        );
        assert_eq!(all[1].2.as_deref(), Some("read b"));
        assert_eq!(operations(&document, Some("POST"), None).len(), 1);
        assert_eq!(operations(&document, Some("GET"), Some("/a")).len(), 0);
        assert_eq!(operations(&document, None, Some("{id}")).len(), 1);
        assert!(operations(&json!({}), None, None).is_empty());
        assert_eq!(known_method("pAtch"), Some("PATCH"));
        assert_eq!(known_method("CONNECT"), None);
    }
}
