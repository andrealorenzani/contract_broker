// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The pages that follow the ownership of the APIs: the team tree (REQ-215), the table of all APIs
//! (REQ-216) and the endpoint list of one API (REQ-217). The logic is in [`crate::navigation`];
//! this module reads the store and renders.

use std::collections::HashMap;

use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Redirect, Response},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::{Area, Menu, failure, menu, message, page, private, refusal, signed_in, teams_menu};
use crate::{
    api::AppState,
    map,
    model::ServiceName,
    navigation::{self, Api, Owned, ServiceNode, segment},
    rights::Right,
    session,
    store::{Broker, DatabaseView, DocumentKind, StoreError},
    ui,
};

/// How many versions of a service are compared to find when an API changed.
const VERSIONS_COMPARED: usize = 10;

/// Everything the three pages are made from.
struct Loaded {
    teams: Vec<(String, Vec<String>)>,
    owners: HashMap<String, Option<String>>,
    nodes: HashMap<String, ServiceNode>,
}

async fn load<S: Broker>(store: &S) -> Result<Loaded, StoreError> {
    let teams: Vec<(String, Vec<String>)> = store
        .teams()
        .await?
        .into_iter()
        .filter(|team| !team.removed)
        .map(|team| (team.name, team.services))
        .collect();
    let data = store.map_data().await?;
    let edges = map::build(data).calls;
    let mut owners = HashMap::new();
    let mut nodes = HashMap::new();
    for info in store.services().await? {
        owners.insert(info.name.clone(), info.team.clone());
        let Ok(name) = ServiceName::new(info.name.as_str()) else {
            continue;
        };
        let latest = store.versions(&name).await?.into_iter().next();
        let document = match store.latest_endpoints_version(&name).await? {
            Some(version) => {
                store
                    .document(&name, &version, DocumentKind::Endpoints)
                    .await?
            }
            None => None,
        };
        let callers = navigation::calls_into(&edges, &info.name);
        let apis = navigation::apis(&info.name, document.as_ref(), &callers);
        nodes.insert(
            info.name.clone(),
            ServiceNode {
                name: info.name,
                latest: latest.map(|version| version.version),
                apis,
            },
        );
    }
    Ok(Loaded {
        teams,
        owners,
        nodes,
    })
}

fn when(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M UTC").to_string()
}

fn service_href(service: &str) -> String {
    format!("/services/{}", segment(service))
}

fn api_href(service: &str, api: &str) -> String {
    format!("/apis/{}/{}", segment(service), segment(api))
}

/// A service name with the address of its page.
pub(crate) struct Named {
    pub(crate) name: String,
    pub(crate) href: String,
}

fn named(service: &str) -> Named {
    Named {
        name: service.to_owned(),
        href: service_href(service),
    }
}

/// An API in the tree.
struct ApiView {
    name: String,
    href: String,
    endpoints: usize,
    callers: Vec<Named>,
}

/// A microservice in the tree.
struct ServiceView {
    id: String,
    open: bool,
    name: String,
    href: String,
    latest: Option<String>,
    apis: Vec<ApiView>,
    /// The teams the service could be given to, for who may assign it.
    teams: Option<Vec<String>>,
}

/// A team, or the group of no team, in the tree.
struct GroupView {
    id: String,
    label: String,
    open: bool,
    services: Vec<ServiceView>,
}

#[derive(Template)]
#[template(path = "teams.html")]
struct TeamsPage {
    database: DatabaseView,
    menu: Menu,
    tree: Vec<GroupView>,
    /// The page has a script: the account may move services between teams.
    scripted: bool,
}

#[derive(Deserialize)]
pub(super) struct Open {
    team: Option<String>,
    /// A microservice to show open, with the team that owns it.
    service: Option<String>,
}

fn view_of(
    tree: Vec<navigation::TeamNode>,
    open: Option<&str>,
    open_service: Option<&str>,
    assign: Option<&[String]>,
) -> Vec<GroupView> {
    tree.into_iter()
        .map(|group| {
            let (id, label) = match &group.team {
                Some(team) => (format!("team-{}", segment(team)), team.clone()),
                None => ("no-team".to_owned(), "No team".to_owned()),
            };
            let services: Vec<ServiceView> = group
                .services
                .into_iter()
                .map(|node| ServiceView {
                    id: format!("service-{}", segment(&node.name)),
                    open: open_service == Some(node.name.as_str()),
                    href: service_href(&node.name),
                    apis: node
                        .apis
                        .iter()
                        .map(|api| ApiView {
                            href: api_href(&node.name, &api.name),
                            name: api.name.clone(),
                            endpoints: api.endpoints.len(),
                            callers: api.callers().iter().map(|c| named(c)).collect(),
                        })
                        .collect(),
                    latest: node.latest,
                    teams: assign.map(|teams| {
                        teams
                            .iter()
                            .filter(|team| group.team.as_deref() != Some(team.as_str()))
                            .cloned()
                            .collect()
                    }),
                    name: node.name,
                })
                .collect();
            GroupView {
                open: open.is_some_and(|wanted| group.team.as_deref() == Some(wanted))
                    || services.iter().any(|service| service.open),
                id,
                label,
                services,
            }
        })
        .collect()
}

/// The teams, each opening to its microservices, which open to their APIs.
pub(super) async fn teams_page<S: Broker>(
    State(state): State<AppState<S>>,
    Query(open): Query<Open>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let assigns = session::authenticate(store, &headers)
        .await
        .is_ok_and(|session| session.require(Right::AssignServices).is_ok());
    private(match load(store).await {
        Ok(loaded) => {
            let owned: Vec<Owned<'_>> = loaded
                .teams
                .iter()
                .map(|(team, services)| Owned { team, services })
                .collect();
            let tree = navigation::tree(&owned, &loaded.nodes);
            let names: Vec<String> = loaded.teams.iter().map(|(team, _)| team.clone()).collect();
            let found = TeamsPage {
                database: signed_in(store),
                menu: teams_menu(store, &headers, None).await,
                tree: view_of(
                    tree,
                    open.team.as_deref(),
                    open.service.as_deref(),
                    assigns.then_some(names.as_slice()),
                ),
                scripted: assigns,
            };
            if assigns {
                ui::scripted(&found)
            } else {
                page(StatusCode::OK, &found)
            }
        }
        Err(error) => failure(store, &error),
    })
}

/// The old page of a team: the tree, with that team open (REQ-073 is superseded).
pub(super) async fn team_redirect(Path(team): Path<String>) -> Redirect {
    let id = segment(&team);
    Redirect::to(&format!("/teams?team={id}#team-{id}"))
}

/// The rows of the table of APIs, those of one service when `only` names it. Each API has the
/// time of the newest of the last versions whose operations of it differ from the version before.
pub(crate) async fn api_rows<S: Broker>(
    store: &S,
    only: Option<&str>,
) -> Result<Vec<ApiRowView>, StoreError> {
    let mut loaded = load(store).await?;
    if let Some(only) = only {
        loaded.nodes.retain(|name, _| name == only);
    }
    let mut changed = HashMap::new();
    for name in loaded.nodes.keys() {
        let Ok(service) = ServiceName::new(name.as_str()) else {
            continue;
        };
        let mut documents = Vec::new();
        for version in store
            .versions(&service)
            .await?
            .into_iter()
            .filter_map(|v| v.endpoints_published_at.map(|at| (v.version, at)))
            .take(VERSIONS_COMPARED)
        {
            if let Some(document) = store
                .document(&service, &version.0, DocumentKind::Endpoints)
                .await?
            {
                documents.push((version.1, document));
            }
        }
        let refs: Vec<(DateTime<Utc>, &Value)> = documents.iter().map(|(at, d)| (*at, d)).collect();
        changed.insert(name.clone(), navigation::changes(name, &refs));
    }
    Ok(navigation::rows(&loaded.owners, &loaded.nodes, &changed)
        .into_iter()
        .map(|row| ApiRowView {
            team: row.team,
            service: named(&row.service),
            api: Named {
                name: row.api.clone(),
                href: api_href(&row.service, &row.api),
            },
            callers: row.callers.iter().map(|c| named(c)).collect(),
            changed: row.changed.map(when),
        })
        .collect())
}

/// A row of the API page.
pub(crate) struct ApiRowView {
    pub(crate) team: Option<String>,
    pub(crate) service: Named,
    pub(crate) api: Named,
    pub(crate) callers: Vec<Named>,
    pub(crate) changed: Option<String>,
}

/// An endpoint of the list of an API.
struct EndpointView {
    method: String,
    path: String,
    summary: String,
    callers: Vec<Named>,
}

#[derive(Template)]
#[template(path = "api_endpoints.html")]
struct EndpointsPage {
    database: DatabaseView,
    menu: Menu,
    service: Named,
    api: String,
    team: Option<String>,
    endpoints: Vec<EndpointView>,
}

/// The endpoints of one API of a service, each with the microservices that call it.
pub(super) async fn endpoints_page<S: Broker>(
    State(state): State<AppState<S>>,
    Path((service, api)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let found: Result<Option<(Option<String>, Api)>, StoreError> = async {
        let loaded = load(store).await?;
        let team = loaded.owners.get(&service).cloned().flatten();
        let found = loaded
            .nodes
            .get(&service)
            .and_then(|node| node.apis.iter().find(|candidate| candidate.name == api))
            .cloned();
        Ok(found.map(|api| (team, api)))
    }
    .await;
    private(match found {
        Ok(Some((team, found))) => {
            let endpoints = found
                .endpoints
                .into_iter()
                .map(|endpoint| EndpointView {
                    callers: endpoint.callers.iter().map(|c| named(c)).collect(),
                    method: endpoint.method,
                    path: endpoint.path,
                    summary: endpoint.summary.unwrap_or_default(),
                })
                .collect();
            let menu = menu(store, &headers).await.at("api", Vec::<Area>::new());
            page(
                StatusCode::OK,
                &EndpointsPage {
                    database: signed_in(store),
                    menu,
                    service: named(&service),
                    api: found.name,
                    team,
                    endpoints,
                },
            )
        }
        Ok(None) => message(
            signed_in(store),
            menu(store, &headers).await,
            StatusCode::NOT_FOUND,
            "Unknown API",
        ),
        Err(error) => failure(store, &error),
    })
}

/// The team tree as an administrator sees it (with a script), for the tests of the scripts.
#[cfg(test)]
pub(crate) fn scripted_sample(database: DatabaseView) -> String {
    let group = GroupView {
        id: "team-red".into(),
        label: "red".into(),
        open: true,
        services: vec![ServiceView {
            id: "service-billing".into(),
            open: false,
            name: "billing".into(),
            href: service_href("billing"),
            latest: Some("1".into()),
            apis: Vec::new(),
            teams: Some(vec!["blue".into()]),
        }],
    };
    TeamsPage {
        database,
        menu: Menu::default(),
        tree: vec![group],
        scripted: true,
    }
    .render()
    .unwrap()
}
