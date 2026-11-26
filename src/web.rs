// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Read-only web pages: server-rendered HTML, no JavaScript, no forms.

use askama::Template;
use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::get,
};
use serde_json::Value;

use crate::{
    api::AppState,
    model::ServiceName,
    store::{ActiveClients, Deployment, Run, ServiceInfo, Store, StoreError, VersionInfo},
};

/// Verification runs shown on a service page.
const RUNS_SHOWN: i64 = 20;

const CSP: &str = "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'; \
                   frame-ancestors 'none'";

const STYLE: &str = include_str!("../templates/style.css");

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    services: Vec<ServiceInfo>,
}

#[derive(Template)]
#[template(path = "service.html")]
struct ServicePage {
    service: String,
    versions: Vec<VersionInfo>,
    deployments: Vec<Deployment>,
    callers: Vec<CallRow>,
    callees: Vec<CallRow>,
    runs: Vec<Run>,
}

#[derive(Template)]
#[template(path = "message.html")]
struct MessagePage {
    title: &'static str,
}

/// One call between two services, made by one active version.
struct CallRow {
    consumer: String,
    version: String,
    provider: String,
    call: String,
    used: String,
}

/// The calls of the definitions, limited to those towards `provider` when given.
fn call_rows(active: &[ActiveClients], provider: Option<&str>) -> Vec<CallRow> {
    let text =
        |value: &Value, field: &str| value.get(field).and_then(Value::as_str).map(str::to_owned);
    let mut rows = Vec::new();
    for clients in active {
        let mut used = clients.environments.clone();
        if clients.latest {
            used.push("latest".into());
        }
        let used = used.join(", ");
        let calls = clients.definition.get("calls").and_then(Value::as_array);
        for call in calls.into_iter().flatten() {
            let target = text(call, "provider");
            if provider.is_some() && target.as_deref() != provider {
                continue;
            }
            rows.push(CallRow {
                consumer: clients.service.clone(),
                version: clients.version.clone(),
                provider: target.unwrap_or_else(|| "(no provider name)".into()),
                call: format!(
                    "{} {}",
                    text(call, "method").unwrap_or_default(),
                    text(call, "path").unwrap_or_default()
                ),
                used: used.clone(),
            });
        }
    }
    rows
}

/// Routes of the web pages.
pub fn routes<S: Store>() -> Router<AppState<S>> {
    Router::new()
        .route("/", get(index::<S>))
        .route("/services/{service}", get(service_page::<S>))
        .route("/style.css", get(style))
        .layer(middleware::map_response(security_headers))
}

async fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

async fn style() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLE)
}

fn page<T: Template>(status: StatusCode, template: &T) -> Response {
    match template.render() {
        Ok(html) => (status, Html(html)).into_response(),
        Err(error) => {
            tracing::error!(%error, "page rendering failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn failure(error: &StoreError) -> Response {
    tracing::error!(%error, "page failed");
    page(
        StatusCode::INTERNAL_SERVER_ERROR,
        &MessagePage {
            title: "Internal error",
        },
    )
}

async fn index<S: Store>(State(state): State<AppState<S>>) -> Response {
    match state.store.services().await {
        Ok(services) => page(StatusCode::OK, &IndexPage { services }),
        Err(error) => failure(&error),
    }
}

async fn load<S: Store>(
    store: &S,
    service: &ServiceName,
) -> Result<Option<ServicePage>, StoreError> {
    if !store.service_exists(service).await? {
        return Ok(None);
    }
    Ok(Some(ServicePage {
        service: service.to_string(),
        versions: store.versions(service).await?,
        deployments: store.deployments(service).await?,
        callers: call_rows(&store.callers_of(service).await?, Some(service.as_str())),
        callees: call_rows(&store.clients_of(service).await?, None),
        runs: store.runs(service, RUNS_SHOWN).await?,
    }))
}

async fn service_page<S: Store>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
) -> Response {
    let loaded = match ServiceName::new(service) {
        Ok(service) => load(state.store.as_ref(), &service).await,
        Err(_) => Ok(None),
    };
    match loaded {
        Ok(Some(found)) => page(StatusCode::OK, &found),
        Ok(None) => page(
            StatusCode::NOT_FOUND,
            &MessagePage {
                title: "Unknown service",
            },
        ),
        Err(error) => failure(&error),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn hostile_text_is_escaped() {
        // covers: REQ-007
        let page = IndexPage {
            services: vec![ServiceInfo {
                name: "<script>alert(1)</script>\"".into(),
                created_at: chrono::Utc::now(),
            }],
        };
        let html = page.render().unwrap();
        assert!(!html.contains("<script>"), "{html}");
        assert!(html.contains("&#60;script&#62;"), "{html}");
    }

    #[test]
    fn call_rows_filter_by_provider() {
        let active = [ActiveClients {
            service: "a".into(),
            version: "1".into(),
            latest: true,
            environments: vec!["prod".into()],
            definition: json!({"calls": [
                {"provider": "b", "method": "GET", "path": "/x"},
                {"provider": null, "method": "POST", "path": "/y"}
            ]}),
        }];
        let all = call_rows(&active, None);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].provider, "(no provider name)");
        let to_b = call_rows(&active, Some("b"));
        assert_eq!(to_b.len(), 1);
        assert_eq!(to_b[0].call, "GET /x");
        assert_eq!(to_b[0].used, "prod, latest");
    }
}
