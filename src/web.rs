// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Read-only web pages: server-rendered HTML, no JavaScript, no forms (but the assignment form an
//! administrator gets on a team page). They are shown to a
//! signed-in account whose role may view the data. The pages with a script are in [`crate::ui`].
//! The menu of every page is made here.

use askama::Template;
use axum::{
    Router,
    extract::Query,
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
    model::{ServiceName, Severity, TeamName},
    rights::Right,
    session, splash,
    store::{
        ActiveClients, AuditEvent, AuditKind, Broker, DatabaseStatus, DatabaseView, Deployment,
        EventKind, FailedRun, FaultEvent, HISTORY_DEFAULT, Run, ServiceInfo, Store, StoreError,
        TeamOverview, VersionInfo,
    },
    ui,
};

/// Verification runs shown on a service page.
const RUNS_SHOWN: i64 = 20;

/// Policy of the pages that only read: their one script is the splash screen, their one picture
/// the splash image; no inline script is allowed.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
                   base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// What the menu of a page offers to the caller.
#[derive(Debug, Clone, Default)]
pub(crate) struct Menu {
    /// The signed-in username.
    pub user: Option<String>,
    /// The role may view the data.
    pub view: bool,
    /// The role has something to configure.
    pub manage: bool,
    /// Names of the teams, for the dropdown.
    pub teams: Vec<String>,
}

impl Menu {
    /// The version the splash screen announces (every page carries the splash).
    pub(crate) fn splash_version(&self) -> &'static str {
        splash::VERSION
    }

    /// The changes the splash screen lists; empty for the first version.
    pub(crate) fn splash_changes(&self) -> &'static [&'static str] {
        splash::changes()
    }
}

/// The menu of this request: empty without a session or a database.
pub(crate) async fn menu<S: Broker>(store: &S, headers: &HeaderMap) -> Menu {
    let Ok(session) = session::authenticate(store, headers).await else {
        return Menu::default();
    };
    let view = session.require(Right::ViewData).is_ok();
    let teams = if view {
        // The menu is an aid: a failure shows on the page that is asked for.
        let teams = store.teams().await.unwrap_or_default();
        teams
            .into_iter()
            .filter(|team| !team.removed)
            .map(|team| team.name)
            .collect()
    } else {
        Vec::new()
    };
    Menu {
        user: Some(session.username().to_owned()),
        view,
        manage: session.require(Right::ManageTeams).is_ok(),
        teams,
    }
}

#[derive(Template)]
#[template(path = "teams.html")]
struct TeamsPage {
    database: DatabaseView,
    menu: Menu,
    teams: Vec<TeamOverview>,
}

/// A service on the page of its team.
pub(crate) struct TeamService {
    pub(crate) name: String,
    pub(crate) latest: Option<String>,
}

#[derive(Template)]
#[template(path = "team.html")]
pub(crate) struct TeamPage {
    pub(crate) database: DatabaseView,
    pub(crate) menu: Menu,
    pub(crate) team: String,
    pub(crate) services: Vec<TeamService>,
    /// For who may assign services: those of other teams or of none, with their owner.
    pub(crate) others: Option<Vec<(String, Option<String>)>>,
}

async fn teams_page<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    private(match store.teams().await {
        Ok(mut teams) => {
            teams.retain(|team| !team.removed);
            let found = TeamsPage {
                database: signed_in(store),
                menu: menu(store, &headers).await,
                teams,
            };
            page(StatusCode::OK, &found)
        }
        Err(error) => failure(store, &error),
    })
}

/// The services of a team with their latest version; nothing for an unknown or removed team.
async fn team_services<S: Broker>(
    store: &S,
    name: &str,
) -> Result<Option<Vec<TeamService>>, StoreError> {
    let Some(team) = store
        .teams()
        .await?
        .into_iter()
        .find(|team| !team.removed && team.name == name)
    else {
        return Ok(None);
    };
    let mut services = Vec::new();
    for name in team.services {
        let latest = match ServiceName::new(name.as_str()) {
            Ok(service) => store.versions(&service).await?.into_iter().next(),
            Err(_) => None,
        };
        services.push(TeamService {
            name,
            latest: latest.map(|version| version.version),
        });
    }
    Ok(Some(services))
}

async fn team_page<S: Broker>(
    State(state): State<AppState<S>>,
    Path(team): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let loaded = match TeamName::new(team.as_str()) {
        Ok(_) => team_services(store, &team).await,
        Err(_) => Ok(None),
    };
    let assigns = session::authenticate(store, &headers)
        .await
        .is_ok_and(|session| session.require(Right::AssignServices).is_ok());
    let others = match &loaded {
        Ok(Some(_)) if assigns => store.services().await.map(|all| {
            Some(
                all.into_iter()
                    .filter(|service| service.team.as_deref() != Some(team.as_str()))
                    .map(|service| (service.name, service.team))
                    .collect(),
            )
        }),
        _ => Ok(None),
    };
    private(match loaded.and_then(|services| Ok((services, others?))) {
        Ok((Some(services), others)) => {
            let found = TeamPage {
                database: signed_in(store),
                menu: menu(store, &headers).await,
                team,
                services,
                others,
            };
            // Only this page of a team has a script.
            if found.others.is_some() {
                ui::scripted(&found)
            } else {
                page(StatusCode::OK, &found)
            }
        }
        Ok((None, _)) => message(
            signed_in(store),
            menu(store, &headers).await,
            StatusCode::NOT_FOUND,
            "Unknown team",
        ),
        Err(error) => failure(store, &error),
    })
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    database: DatabaseView,
    menu: Menu,
    services: Vec<ServiceInfo>,
}

#[derive(Template)]
#[template(path = "service.html")]
struct ServicePage {
    database: DatabaseView,
    menu: Menu,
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
    menu: Menu,
    title: &'static str,
}

fn message(
    database: DatabaseView,
    menu: Menu,
    status: StatusCode,
    title: &'static str,
) -> Response {
    page(
        status,
        &MessagePage {
            database,
            menu,
            title,
        },
    )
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
    menu: Menu,
    outages: Vec<OutageRow>,
    runs: Vec<FailedRun>,
    /// The audit history, for those who may see the settings; `None` for everyone else.
    changes: Option<Vec<ChangeRow>>,
}

/// One line of the audit history.
struct ChangeRow {
    at: String,
    by: String,
    kind: &'static str,
    subject: String,
    old: String,
    new: String,
}

impl From<AuditEvent> for ChangeRow {
    fn from(event: AuditEvent) -> Self {
        Self {
            at: event.at.to_rfc3339(),
            by: format!("{} {}", event.actor_type, event.actor),
            kind: match event.kind {
                AuditKind::Setting => "setting",
                AuditKind::TeamRemoved => "team removed",
                AuditKind::ServiceReassigned => "service reassigned",
                AuditKind::VersionChanged => "version changed",
            },
            subject: event.subject,
            old: event.old.unwrap_or_else(|| "-".into()),
            new: event.new.unwrap_or_else(|| "-".into()),
        }
    }
}

/// Which configuration changes are shown.
#[derive(serde::Deserialize)]
struct HistoryFilter {
    kind: Option<String>,
}

async fn history_page<S: Broker>(
    State(state): State<AppState<S>>,
    Query(filter): Query<HistoryFilter>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let menu = menu(store, &headers).await;
    // The entries name accounts and the database: administrators only.
    let administrator = session::authenticate(store, &headers)
        .await
        .and_then(|session| session.require(Right::ViewSettings))
        .is_ok();
    // An unknown kind filters nothing.
    let kind = filter
        .kind
        .and_then(|kind| serde_json::from_value(kind.into()).ok());
    let loaded = async {
        let changes = match administrator {
            true => Some(store.audit_events(kind, None, HISTORY_DEFAULT).await?),
            false => None,
        };
        let outages = store.fault_events(None, None, HISTORY_DEFAULT).await?;
        let runs = store.failed_runs(None, None, HISTORY_DEFAULT).await?;
        Ok::<_, StoreError>(HistoryPage {
            database: signed_in(store),
            menu,
            outages: outages.into_iter().map(OutageRow::from).collect(),
            runs,
            changes: changes.map(|found| found.into_iter().map(ChangeRow::from).collect()),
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
        .route("/teams", get(teams_page::<S>))
        .route("/teams/{team}", get(team_page::<S>))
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
        Menu::default(),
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
            Menu::default(),
            StatusCode::SERVICE_UNAVAILABLE,
            "No database is connected",
        ));
    }
    let checked = session::authenticate(store, headers)
        .await
        .and_then(|session| session.require(Right::ViewData));
    let refused = checked.err()?;
    let menu = menu(store, headers).await;
    Some(match refused {
        ApiError::Unauthenticated => Redirect::to("/login").into_response(),
        ApiError::PasswordChangeRequired => Redirect::to("/account").into_response(),
        ApiError::RoleForbidden => message(
            signed_in(store),
            menu,
            StatusCode::FORBIDDEN,
            "Your account has no role yet: ask an administrator",
        ),
        other => {
            // The detail of an internal error is only logged.
            tracing::error!(error = ?other, "page failed");
            // The session was not confirmed, so no database detail.
            message(
                DatabaseView::of(store.database_status(), false),
                Menu::default(),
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
    let menu = menu(store, &headers).await;
    private(match store.services().await {
        Ok(services) => page(
            StatusCode::OK,
            &IndexPage {
                database: signed_in(store),
                menu,
                services,
            },
        ),
        Err(error) => failure(store, &error),
    })
}

async fn load<S: Broker>(
    store: &S,
    menu: Menu,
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
        menu,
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
    let menu = menu(state.store.as_ref(), &headers).await;
    let loaded = match ServiceName::new(service) {
        Ok(service) => load(state.store.as_ref(), menu.clone(), &service).await,
        Err(_) => Ok(None),
    };
    let store = state.store.as_ref();
    private(match loaded {
        Ok(Some(found)) => page(StatusCode::OK, &found),
        Ok(None) => message(
            signed_in(store),
            menu,
            StatusCode::NOT_FOUND,
            "Unknown service",
        ),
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
            menu: Menu::default(),
            services: vec![ServiceInfo {
                team: None,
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
