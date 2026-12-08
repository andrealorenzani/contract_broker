// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Read-only web pages: server-rendered HTML, no JavaScript, no forms (but the assignment form an
//! administrator gets on a team page and the faulty mark of the [`service`] page). They are shown to a
//! signed-in account whose role may view the data. The pages with a script are in [`crate::ui`].
//! The top menu and the side menus of every page are made from [`Menu`].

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
use chrono::{DateTime, Utc};

use crate::{
    api::AppState,
    error::ApiError,
    model::{ServiceName, Severity, TeamName},
    rights::Right,
    session::{self, Session},
    splash,
    store::{
        AuditEvent, AuditKind, Broker, DatabaseStatus, DatabaseView, EventKind, FailedRun,
        FaultEvent, HISTORY_DEFAULT, ServiceInfo, Store, StoreError, TeamOverview,
    },
    ui,
};

pub(crate) mod service;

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
    /// The entry of the top menu the page belongs to; empty for none.
    pub section: &'static str,
    /// The areas of that entry, when it has several: the side menu.
    pub side: Vec<Area>,
}

/// A link of a side menu.
#[derive(Debug, Clone)]
pub(crate) struct Area {
    pub href: String,
    pub label: String,
    /// The icon of the sprite, without its `i-` prefix.
    pub icon: &'static str,
    pub current: bool,
}

impl Menu {
    /// Marks the entry of the top menu and sets its side menu.
    pub(crate) fn at(mut self, section: &'static str, side: Vec<Area>) -> Self {
        self.section = section;
        self.side = side;
        self
    }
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
        ..Menu::default()
    }
}

#[derive(Template)]
#[template(path = "teams.html")]
struct TeamsPage {
    database: DatabaseView,
    menu: Menu,
    teams: Vec<TeamOverview>,
}

/// The side menu of the teams: all of them, then each one.
fn team_areas(menu: &Menu, current: Option<&str>) -> Vec<Area> {
    let all = Area {
        href: "/teams".into(),
        label: "All teams".into(),
        icon: "team",
        current: current.is_none(),
    };
    let each = menu.teams.iter().map(|team| Area {
        href: format!("/teams/{team}"),
        label: team.clone(),
        icon: "link",
        current: current == Some(team.as_str()),
    });
    std::iter::once(all).chain(each).collect()
}

/// The menu of a page of the teams, with its side menu.
async fn teams_menu<S: Broker>(store: &S, headers: &HeaderMap, current: Option<&str>) -> Menu {
    let menu = menu(store, headers).await;
    let side = team_areas(&menu, current);
    menu.at("teams", side)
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
                menu: teams_menu(store, &headers, None).await,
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
                menu: teams_menu(store, &headers, Some(&team)).await,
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

/// One line of the outage history.
struct OutageRow {
    at: DateTime<Utc>,
    service: String,
    event: &'static str,
    /// The colour and the icon of the event; the words say the same.
    tone: &'static str,
    icon: &'static str,
    by: String,
    severity: Option<Severity>,
    affected: Vec<String>,
}

impl From<FaultEvent> for OutageRow {
    fn from(event: FaultEvent) -> Self {
        let affected = event
            .affected
            .iter()
            .flatten()
            .map(|component| format!("{} ({})", component.name, component.severity.as_str()));
        let (label, tone, icon) = match event.kind {
            EventKind::Set => ("marked faulty", "warn", "warn"),
            EventKind::Clear => ("mark cleared", "ok", "check"),
            EventKind::Outage => ("outage declared", "fail", "alert"),
        };
        Self {
            at: event.at,
            event: label,
            tone,
            icon,
            by: format!("{} {}", event.actor_type, event.actor),
            severity: event.severity,
            affected: affected.collect(),
            service: event.service,
        }
    }
}

/// The one service a history is narrowed to.
#[derive(serde::Deserialize)]
struct OneService {
    service: Option<String>,
}

impl OneService {
    /// The name asked for; a text that is no service name narrows nothing.
    fn name(self) -> Option<ServiceName> {
        self.service.and_then(|name| ServiceName::new(name).ok())
    }
}

#[derive(Template)]
#[template(path = "history_outages.html")]
struct OutagesPage {
    database: DatabaseView,
    menu: Menu,
    only: Option<String>,
    outages: Vec<OutageRow>,
}

#[derive(Template)]
#[template(path = "history_broken.html")]
struct BrokenPage {
    database: DatabaseView,
    menu: Menu,
    only: Option<String>,
    runs: Vec<FailedRun>,
}

#[derive(Template)]
#[template(path = "history_changes.html")]
struct ChangesPage {
    database: DatabaseView,
    menu: Menu,
    tabs: Vec<Area>,
    changes: Vec<ChangeRow>,
}

/// One line of the audit history.
struct ChangeRow {
    at: DateTime<Utc>,
    by: String,
    kind: &'static str,
    subject: String,
    old: String,
    new: String,
}

impl From<AuditEvent> for ChangeRow {
    fn from(event: AuditEvent) -> Self {
        Self {
            at: event.at,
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

/// The menu of a history area. The configuration changes name accounts and the database: only
/// who may see the settings is offered them.
async fn history_menu<S: Broker>(store: &S, headers: &HeaderMap, current: &str) -> Menu {
    let administrator = session::authenticate(store, headers)
        .await
        .and_then(|session| session.require(Right::ViewSettings))
        .is_ok();
    let areas = [
        ("outages", "Outages", "alert"),
        ("broken", "Broken contracts", "cross"),
        ("changes", "Configuration changes", "gear"),
    ];
    let side = areas
        .into_iter()
        .filter(|(slug, ..)| administrator || *slug != "changes")
        .map(|(slug, label, icon)| Area {
            href: format!("/history/{slug}"),
            label: label.into(),
            icon,
            current: slug == current,
        })
        .collect();
    menu(store, headers).await.at("history", side)
}

async fn outages_page<S: Broker>(
    State(state): State<AppState<S>>,
    Query(one): Query<OneService>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let only = one.name();
    let events = store.fault_events(only.as_ref(), None, HISTORY_DEFAULT);
    private(match events.await {
        Ok(outages) => {
            let found = OutagesPage {
                database: signed_in(store),
                menu: history_menu(store, &headers, "outages").await,
                only: only.map(String::from),
                outages: outages.into_iter().map(OutageRow::from).collect(),
            };
            page(StatusCode::OK, &found)
        }
        Err(error) => failure(store, &error),
    })
}

async fn broken_page<S: Broker>(
    State(state): State<AppState<S>>,
    Query(one): Query<OneService>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let only = one.name();
    let runs = store.failed_runs(only.as_ref(), None, HISTORY_DEFAULT);
    private(match runs.await {
        Ok(runs) => {
            let found = BrokenPage {
                database: signed_in(store),
                menu: history_menu(store, &headers, "broken").await,
                only: only.map(String::from),
                runs,
            };
            page(StatusCode::OK, &found)
        }
        Err(error) => failure(store, &error),
    })
}

/// Which configuration changes are shown.
#[derive(serde::Deserialize)]
struct HistoryFilter {
    kind: Option<String>,
}

/// The kinds the changes can be narrowed to.
fn kind_tabs(chosen: Option<&str>) -> Vec<Area> {
    [
        (None, "all"),
        (Some("setting"), "settings"),
        (Some("team_removed"), "removed teams"),
        (Some("service_reassigned"), "reassigned services"),
        (Some("version_changed"), "changed versions"),
    ]
    .into_iter()
    .map(|(kind, label)| Area {
        href: kind.map_or_else(
            || "/history/changes".into(),
            |kind| format!("/history/changes?kind={kind}"),
        ),
        label: label.into(),
        icon: "gear",
        current: kind == chosen,
    })
    .collect()
}

async fn changes_page<S: Broker>(
    State(state): State<AppState<S>>,
    Query(filter): Query<HistoryFilter>,
    headers: HeaderMap,
) -> Response {
    let forbidden = (StatusCode::FORBIDDEN, "Your role does not allow this area");
    if let Err(refused) = require(&state, &headers, Right::ViewSettings, forbidden).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    // An unknown kind filters nothing.
    let kind: Option<AuditKind> = filter
        .kind
        .as_deref()
        .and_then(|kind| serde_json::from_value(kind.into()).ok());
    let tabs = kind_tabs(kind.and(filter.kind.as_deref()));
    private(
        match store.audit_events(kind, None, HISTORY_DEFAULT).await {
            Ok(changes) => {
                let found = ChangesPage {
                    database: signed_in(store),
                    menu: history_menu(store, &headers, "changes").await,
                    tabs,
                    changes: changes.into_iter().map(ChangeRow::from).collect(),
                };
                page(StatusCode::OK, &found)
            }
            Err(error) => failure(store, &error),
        },
    )
}

/// Routes of the web pages.
pub fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/", get(index::<S>))
        .route("/services/{service}", get(service::service_page::<S>))
        .route("/services/{service}/runs", get(service::runs_page::<S>))
        .route("/history", get(async || Redirect::to("/history/outages")))
        .route("/history/outages", get(outages_page::<S>))
        .route("/history/broken", get(broken_page::<S>))
        .route("/history/changes", get(changes_page::<S>))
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

/// The session of a page that needs `right`, or the answer to someone who may not have it: sign
/// in, change the password, or the `forbidden` page. Without a database the page only says so.
pub(crate) async fn require<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
    right: Right,
    forbidden: (StatusCode, &'static str),
) -> Result<Session, Response> {
    let store = state.store.as_ref();
    if matches!(store.database_status(), DatabaseStatus::NotConnected { .. }) {
        return Err(message(
            DatabaseView::of(store.database_status(), false),
            Menu::default(),
            StatusCode::SERVICE_UNAVAILABLE,
            "No database is connected",
        ));
    }
    let checked = session::authenticate(store, headers)
        .await
        .and_then(|session| session.require(right).map(|()| session));
    let refused = match checked {
        Ok(session) => return Ok(session),
        Err(refused) => refused,
    };
    let menu = menu(store, headers).await;
    Err(match refused {
        ApiError::Unauthenticated => Redirect::to("/login").into_response(),
        ApiError::PasswordChangeRequired => Redirect::to("/account").into_response(),
        ApiError::RoleForbidden => message(signed_in(store), menu, forbidden.0, forbidden.1),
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

/// The answer to someone who may not view the data, if the caller is one.
pub(crate) async fn refusal<S: Broker>(
    state: &AppState<S>,
    headers: &HeaderMap,
) -> Option<Response> {
    let forbidden = (
        StatusCode::FORBIDDEN,
        "Your account has no role yet: ask an administrator",
    );
    require(state, headers, Right::ViewData, forbidden)
        .await
        .err()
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

#[cfg(test)]
mod tests {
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
}
