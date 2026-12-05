// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Read-only web pages: server-rendered HTML, no JavaScript, no forms. They are shown to a
//! signed-in account whose role may view the data. The sign-in and configuration pages are in
//! [`crate::ui`].

use askama::Template;
use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use serde_json::Value;

use crate::{
    api::AppState,
    error::ApiError,
    model::{ServiceName, Severity},
    rights::Right,
    session,
    store::{
        ActiveClients, Broker, DatabaseStatus, DatabaseView, Deployment, EventKind, FailedRun,
        FaultEvent, HISTORY_DEFAULT, Run, ServiceInfo, Store, StoreError, VersionInfo,
    },
    ui,
};

/// Verification runs shown on a service page.
const RUNS_SHOWN: i64 = 20;

/// Policy of the pages without a script.
const CSP: &str = "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'; \
                   frame-ancestors 'none'";

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    database: DatabaseView,
    services: Vec<ServiceInfo>,
}

#[derive(Template)]
#[template(path = "service.html")]
struct ServicePage {
    database: DatabaseView,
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
    database: DatabaseView,
    title: &'static str,
}

fn message(database: DatabaseView, status: StatusCode, title: &'static str) -> Response {
    page(status, &MessagePage { database, title })
}

/// The view of a reader whose session was already checked.
fn signed_in<S: Store>(store: &S) -> DatabaseView {
    DatabaseView::of(store.database_status(), true)
}

/// One call between two services, made by one active version.
struct CallRow {
    consumer: String,
    version: String,
    provider: String,
    call: String,
    used: String,
}

/// The calls of the definitions, limited to those towards one of the `providers` when given.
fn call_rows(active: &[ActiveClients], providers: Option<&[&str]>) -> Vec<CallRow> {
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
            let wanted = |names: &[&str]| target.as_deref().is_some_and(|t| names.contains(&t));
            if !providers.is_none_or(wanted) {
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

/// One line of the outage history.
struct OutageRow {
    at: String,
    service: String,
    event: &'static str,
    by: String,
    severity: &'static str,
    affected: Vec<String>,
}

impl From<FaultEvent> for OutageRow {
    fn from(event: FaultEvent) -> Self {
        let affected = event
            .affected
            .iter()
            .flatten()
            .map(|component| format!("{} ({})", component.name, component.severity.as_str()));
        Self {
            at: event.at.to_rfc3339(),
            event: match event.kind {
                EventKind::Set => "marked faulty",
                EventKind::Clear => "mark cleared",
                EventKind::Outage => "outage declared",
            },
            by: format!("{} {}", event.actor_type, event.actor),
            severity: event.severity.map_or("-", Severity::as_str),
            affected: affected.collect(),
            service: event.service,
        }
    }
}

#[derive(Template)]
#[template(path = "history.html")]
struct HistoryPage {
    database: DatabaseView,
    outages: Vec<OutageRow>,
    runs: Vec<FailedRun>,
}

async fn history_page<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let loaded = async {
        let outages = store.fault_events(None, None, HISTORY_DEFAULT).await?;
        let runs = store.failed_runs(None, None, HISTORY_DEFAULT).await?;
        Ok::<_, StoreError>(HistoryPage {
            database: signed_in(store),
            outages: outages.into_iter().map(OutageRow::from).collect(),
            runs,
        })
    };
    private(match loaded.await {
        Ok(found) => page(StatusCode::OK, &found),
        Err(error) => failure(store, &error),
    })
}

/// Routes of the web pages.
pub fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/", get(index::<S>))
        .route("/services/{service}", get(service_page::<S>))
        .route("/history", get(history_page::<S>))
        .merge(ui::routes())
        .layer(middleware::map_response(security_headers))
}

/// Headers of every page; a page that set its own content policy keeps it.
async fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(CSP));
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

pub(crate) fn page<T: Template>(status: StatusCode, template: &T) -> Response {
    match template.render() {
        Ok(html) => (status, Html(html)).into_response(),
        Err(error) => {
            tracing::error!(%error, "page rendering failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn failure<S: Store>(store: &S, error: &StoreError) -> Response {
    tracing::error!(%error, "page failed");
    message(
        signed_in(store),
        StatusCode::INTERNAL_SERVER_ERROR,
        "Internal error",
    )
}

/// The answer to someone who may not view the data: sign in, change the password, or wait for a
/// role. Without a database the page only says so.
pub(crate) async fn refusal<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
) -> Option<Response> {
    let store = state.store.as_ref();
    if matches!(store.database_status(), DatabaseStatus::NotConnected { .. }) {
        return Some(message(
            DatabaseView::of(store.database_status(), false),
            StatusCode::SERVICE_UNAVAILABLE,
            "No database is connected",
        ));
    }
    let checked = session::authenticate(store, headers)
        .await
        .and_then(|session| session.require(Right::ViewData));
    Some(match checked.err()? {
        ApiError::Unauthenticated => Redirect::to("/login").into_response(),
        ApiError::PasswordChangeRequired => Redirect::to("/config").into_response(),
        ApiError::RoleForbidden => message(
            signed_in(store),
            StatusCode::FORBIDDEN,
            "Your account has no role yet: ask an administrator",
        ),
        other => {
            // The detail of an internal error is only logged.
            tracing::error!(error = ?other, "page failed");
            // The session was not confirmed, so no database detail.
            message(
                DatabaseView::of(store.database_status(), false),
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal error",
            )
        }
    })
}

/// What a signed-in reader sees stays out of every cache.
pub(crate) fn private(response: Response) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], response).into_response()
}

async fn index<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    // The first start has no database: the set-up page comes first. The browser keeps the
    // fragment of the address, which holds the launch token, across this redirect.
    let store = state.store.as_ref();
    if matches!(store.database_status(), DatabaseStatus::NotConnected { .. })
        && state.control.as_ref().is_some_and(|c| c.has_setup())
    {
        return Redirect::to("/setup").into_response();
    }
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    private(match store.services().await {
        Ok(services) => page(
            StatusCode::OK,
            &IndexPage {
                database: signed_in(store),
                services,
            },
        ),
        Err(error) => failure(store, &error),
    })
}

async fn load<S: Broker>(
    store: &S,
    service: &ServiceName,
) -> Result<Option<ServicePage>, StoreError> {
    if !store.service_exists(service).await? {
        return Ok(None);
    }
    // Calls that use the alias are calls to this service too.
    let alias = store
        .map_data()
        .await?
        .services
        .into_iter()
        .find(|node| node.name == service.as_str())
        .and_then(|node| node.alias);
    let mut names = vec![service.as_str()];
    names.extend(alias.as_deref());
    Ok(Some(ServicePage {
        database: signed_in(store),
        service: service.to_string(),
        versions: store.versions(service).await?,
        deployments: store.deployments(service).await?,
        callers: call_rows(&store.callers_of(service).await?, Some(&names)),
        callees: call_rows(&store.clients_of(service).await?, None),
        runs: store.runs(service, RUNS_SHOWN).await?,
    }))
}

async fn service_page<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let loaded = match ServiceName::new(service) {
        Ok(service) => load(state.store.as_ref(), &service).await,
        Err(_) => Ok(None),
    };
    let store = state.store.as_ref();
    private(match loaded {
        Ok(Some(found)) => page(StatusCode::OK, &found),
        Ok(None) => message(signed_in(store), StatusCode::NOT_FOUND, "Unknown service"),
        Err(error) => failure(store, &error),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::store::DatabaseInfo;

    #[test]
    fn hostile_text_is_escaped() {
        // covers: REQ-007
        let page = IndexPage {
            database: DatabaseView::of(
                DatabaseStatus::Connected(DatabaseInfo {
                    engine: crate::model::Engine::Postgres,
                    host: "<script>".into(),
                    port: 5432,
                    name: None,
                    user: "dbuser".into(),
                }),
                true,
            ),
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
        let to_b = call_rows(&active, Some(&["b", "bee"]));
        assert_eq!(to_b.len(), 1);
        assert_eq!(to_b[0].call, "GET /x");
        assert_eq!(to_b[0].used, "prod, latest");
    }
}
