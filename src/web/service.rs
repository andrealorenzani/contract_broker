// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The page of one service: its state and test badge, links to what is related, the faulty mark,
//! the latest verification results and, folded, its versions and calls; and the page of all its
//! verification runs. A reader gets a page without a script; who may mark faults gets the form,
//! which calls the JSON API.

use std::collections::{BTreeSet, HashMap};

use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde_json::Value;

use super::{Menu, failure, menu, message, page, private, refusal, signed_in};
use crate::{
    api::AppState,
    map::{self, Fault, Level},
    model::{ServiceName, Severity, Version},
    rights::Right,
    session,
    store::{
        ActiveClients, Broker, Check as Kind, DatabaseView, Deployment, Finding, Run, Status,
        StoreError, VersionInfo,
    },
    ui,
    verification::{self, Badge},
};

/// Verification runs shown on a service page.
const RUNS_SHOWN: i64 = 5;
/// Verification runs of one page of all of them.
const RUNS_PER_PAGE: i64 = 100;

/// Every name and alias of a known service, with the service it means.
type Known<'a> = HashMap<&'a str, &'a str>;

/// One call between two services, made by one active version.
struct CallRow {
    consumer: String,
    version: String,
    /// The provider as the call names it.
    provider: String,
    /// The service that name means, when the broker knows one.
    target: Option<String>,
    call: String,
    used: String,
}

/// The calls of the definitions, limited to those towards one of the `providers` when given.
fn call_rows(active: &[ActiveClients], providers: Option<&[&str]>, known: &Known) -> Vec<CallRow> {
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
            let provider = text(call, "provider");
            let wanted = |names: &[&str]| provider.as_deref().is_some_and(|p| names.contains(&p));
            if !providers.is_none_or(wanted) {
                continue;
            }
            let target = provider.as_deref().and_then(|name| known.get(name));
            rows.push(CallRow {
                consumer: clients.service.clone(),
                version: clients.version.clone(),
                target: target.map(|name| (*name).to_owned()),
                provider: provider.unwrap_or_else(|| "(no provider name)".into()),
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

/// How a status looks: the word, the colour and the icon. The word says it without the others.
#[derive(Clone, Copy)]
struct Look {
    word: &'static str,
    tone: &'static str,
    icon: &'static str,
}

fn look(status: Status) -> Look {
    let (word, tone, icon) = match status {
        Status::Pass => ("passed", "ok", "check"),
        Status::Warn => ("warning", "warn", "warn"),
        Status::Fail => ("failed", "fail", "cross"),
    };
    Look { word, tone, icon }
}

/// What a row is about. The wire name of the contract check says what it looks for, so only a
/// failed one may be read as a finding of it.
fn subject(kind: Kind, status: Status) -> &'static str {
    match kind {
        Kind::BrokenContract if status == Status::Fail => "broken contract",
        Kind::BrokenContract => "contract check",
        Kind::UnannotatedCall => "unannotated call",
        Kind::UnresolvedCall => "unresolved call",
        Kind::UndeclaredProvider => "undeclared provider",
        Kind::UnreachableBroker => "unreachable broker",
        Kind::ProviderNotDefined => "provider not defined",
    }
}

/// A name in a finding, with the service it means when the broker knows one.
struct Party {
    name: String,
    service: Option<String>,
}

/// One check of a run.
struct Check {
    look: Look,
    check: &'static str,
    consumer: Option<Party>,
    provider: Option<Party>,
    call: Option<String>,
    /// The reference of the call, when its provider is a known service.
    reference: Option<String>,
    counterpart: Option<String>,
    /// What the broker holds of that version of the counterpart.
    definition: Option<String>,
    message: String,
}

/// The check of a finding of a run of `service`. A finding is what a client sent: only names of
/// known services and well-formed versions become part of a link.
fn check(finding: Finding, service: &str, known: &Known) -> Check {
    let party = |name: Option<String>| {
        name.map(|name| Party {
            service: known.get(name.as_str()).map(|found| (*found).to_owned()),
            name,
        })
    };
    let consumer = party(finding.consumer);
    let provider = party(finding.provider);
    let version = finding
        .counterpart_version
        .as_deref()
        .filter(|version| Version::new(*version).is_ok());
    let of = |party: &Option<Party>| party.as_ref().and_then(|party| party.service.clone());
    let called = of(&provider);
    // The call is only the fragment of the address.
    let reference = called
        .as_ref()
        .zip(finding.call.as_deref())
        .map(|(provider, call)| format!("/api/reference?service={provider}#{call}"));
    let verifies_provider = called.as_deref() == Some(service);
    let definition = version.and_then(|version| {
        if verifies_provider {
            of(&consumer).map(|name| format!("/api/v1/services/{name}/versions/{version}/clients"))
        } else {
            called.map(|name| format!("/api/reference?service={name}&version={version}"))
        }
    });
    Check {
        look: look(finding.status),
        check: subject(finding.check, finding.status),
        consumer,
        provider,
        call: finding.call,
        reference,
        counterpart: finding.counterpart_version,
        definition,
        message: finding.message,
    }
}

/// One verification run.
struct Results {
    id: i64,
    look: Look,
    version: String,
    environment: String,
    at: String,
    failed: usize,
    warnings: usize,
    passed: usize,
    checks: Vec<Check>,
}

/// The runs, newest first.
fn results(runs: Vec<Run>, service: &str, known: &Known) -> Vec<Results> {
    runs.into_iter()
        .map(|run| {
            let count = |status| run.findings.iter().filter(|f| f.status == status).count();
            Results {
                id: run.id,
                look: look(run.outcome),
                failed: count(Status::Fail),
                warnings: count(Status::Warn),
                passed: count(Status::Pass),
                at: run.created_at.format("%Y-%m-%d %H:%M UTC").to_string(),
                version: run.version,
                environment: run.environment,
                checks: run
                    .findings
                    .into_iter()
                    .map(|finding| check(finding, service, known))
                    .collect(),
            }
        })
        .collect()
}

/// A choice of the severity dropdown.
struct Choice {
    value: &'static str,
    chosen: bool,
}

#[derive(Template)]
#[template(path = "service.html")]
pub(crate) struct ServicePage {
    database: DatabaseView,
    menu: Menu,
    service: String,
    team: Option<String>,
    alias: Option<String>,
    /// The newest version.
    latest: Option<String>,
    /// The newest version with a published API document.
    documented: Option<String>,
    fault: Option<Fault>,
    /// Faulty services this one calls (a red notification each).
    red: Vec<String>,
    /// Faulty services that call this one (a yellow notification each).
    yellow: Vec<String>,
    /// The caller may mark the service as faulty.
    may_mark: bool,
    versions: Vec<VersionInfo>,
    deployments: Vec<Deployment>,
    callers: Vec<CallRow>,
    callees: Vec<CallRow>,
    consumers: usize,
    providers: usize,
    results: Vec<Results>,
    /// How many runs the service has in all.
    total: i64,
    /// The state of the test badge.
    tests: Badge,
}

impl ServicePage {
    /// The severities of the dropdown: that of the fault, or `HIGH`.
    fn severities(&self) -> [Choice; 3] {
        let chosen = self.fault.as_ref().map(|fault| fault.severity);
        [Severity::Warning, Severity::High, Severity::Critical].map(|severity| Choice {
            value: severity.as_str(),
            chosen: severity == chosen.unwrap_or_default(),
        })
    }

    fn description(&self) -> &str {
        self.fault.as_ref().map_or("", |fault| &fault.description)
    }
}

async fn load<S: Broker>(
    store: &S,
    menu: Menu,
    service: &ServiceName,
    may_mark: bool,
) -> Result<Option<ServicePage>, StoreError> {
    if !store.service_exists(service).await? {
        return Ok(None);
    }
    let data = store.map_data().await?;
    let name = service.as_str();
    let node = data.services.iter().find(|node| node.name == name);
    let team = node.and_then(|node| node.team.clone());
    let alias = node.and_then(|node| node.alias.clone());
    let fault = data.faults.iter().find(|fault| fault.service == name);
    let fault = fault.cloned();
    let known = map::names(&data.services);
    // Calls that use the alias are calls to this service too.
    let mut names = vec![name];
    names.extend(alias.as_deref());
    let callers = call_rows(&store.callers_of(service).await?, Some(&names), &known);
    let callees = call_rows(&store.clients_of(service).await?, None, &known);
    let (runs, total) = store.runs_page(service, 0, RUNS_SHOWN).await?;
    let tests = verification::badge(&store.badge_pairs(service).await?);
    let results = results(runs, name, &known);
    let consumers: BTreeSet<&str> = callers.iter().map(|row| row.consumer.as_str()).collect();
    let consumers = consumers.len();
    let providers: BTreeSet<&str> = callees
        .iter()
        .map(|row| row.target.as_deref().unwrap_or(&row.provider))
        .collect();
    let providers = providers.len();
    let notified = map::build(data.clone()).notifications;
    let at = |level| {
        notified
            .iter()
            .filter(|n| n.service == name && n.level == level)
            .map(|n| n.fault.clone())
            .collect()
    };
    let versions = store.versions(service).await?;
    let documented = versions.iter().find(|v| v.endpoints_published_at.is_some());
    Ok(Some(ServicePage {
        database: signed_in(store),
        menu,
        service: service.to_string(),
        team,
        alias,
        latest: versions.first().map(|v| v.version.clone()),
        documented: documented.map(|v| v.version.clone()),
        fault,
        red: at(Level::Red),
        yellow: at(Level::Yellow),
        may_mark,
        deployments: store.deployments(service).await?,
        versions,
        callers,
        callees,
        consumers,
        providers,
        results,
        total,
        tests,
    }))
}

pub(super) async fn service_page<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let menu = menu(store, &headers).await;
    let may_mark = session::authenticate(store, &headers)
        .await
        .is_ok_and(|session| session.require(Right::MarkFaults).is_ok());
    let loaded = match ServiceName::new(service) {
        Ok(service) => load(store, menu.clone(), &service, may_mark).await,
        Err(_) => Ok(None),
    };
    private(match loaded {
        // Only who may change the mark gets a script.
        Ok(Some(found)) if found.may_mark => ui::scripted(&found),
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

#[derive(Template)]
#[template(path = "service_runs.html")]
struct RunsPage {
    database: DatabaseView,
    menu: Menu,
    service: String,
    results: Vec<Results>,
    total: i64,
    number: i64,
    pages: i64,
    previous: Option<i64>,
    next: Option<i64>,
}

#[derive(serde::Deserialize)]
pub(super) struct PageNumber {
    page: Option<String>,
}

async fn load_runs<S: Broker>(
    store: &S,
    menu: Menu,
    service: &ServiceName,
    number: i64,
) -> Result<Option<RunsPage>, StoreError> {
    if !store.service_exists(service).await? {
        return Ok(None);
    }
    let data = store.map_data().await?;
    let known = map::names(&data.services);
    let offset = (number - 1).saturating_mul(RUNS_PER_PAGE);
    let (runs, total) = store.runs_page(service, offset, RUNS_PER_PAGE).await?;
    let pages = ((total + RUNS_PER_PAGE - 1) / RUNS_PER_PAGE).max(1);
    Ok(Some(RunsPage {
        database: signed_in(store),
        menu,
        service: service.to_string(),
        results: results(runs, service.as_str(), &known),
        total,
        number,
        pages,
        previous: (number > 1).then(|| (number - 1).min(pages)),
        next: (number < pages).then(|| number + 1),
    }))
}

/// Every verification run of a service, 100 to a page.
pub(super) async fn runs_page<S: Broker>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<PageNumber>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refusal(&state, &headers).await {
        return private(refused);
    }
    let store = state.store.as_ref();
    let menu = menu(store, &headers).await;
    // An address that names no page shows the first one.
    let number = query.page.and_then(|text| text.parse::<u32>().ok());
    let number = i64::from(number.unwrap_or(1).max(1));
    let loaded = match ServiceName::new(service) {
        Ok(service) => load_runs(store, menu.clone(), &service, number).await,
        Err(_) => Ok(None),
    };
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
pub(crate) mod tests {
    use chrono::Utc;
    use serde_json::json;

    use super::*;
    use crate::store::{DatabaseInfo, DatabaseStatus};

    /// The page a writer gets for a faulty service with every part filled.
    pub(crate) fn marking() -> ServicePage {
        let info = DatabaseInfo {
            engine: crate::model::Engine::Postgres,
            host: "db.internal".into(),
            port: 5432,
            name: Some("contracts_db".into()),
            user: "dbuser".into(),
        };
        let known = Known::from([("orders", "orders"), ("billing", "billing")]);
        let finding = |status| Finding {
            check: Kind::BrokenContract,
            status,
            consumer: Some("billing".into()),
            provider: Some("orders".into()),
            call: Some("GET /orders/{id}".into()),
            counterpart_version: Some("3.2".into()),
            message: "a message".into(),
        };
        let run = Run {
            id: 7,
            version: "7.1".into(),
            environment: "test".into(),
            outcome: Status::Fail,
            created_at: Utc::now(),
            findings: [Status::Fail, Status::Warn, Status::Pass]
                .map(finding)
                .into(),
        };
        ServicePage {
            database: DatabaseView::of(DatabaseStatus::Connected(info), true),
            menu: Menu::default(),
            service: "orders".into(),
            team: Some("red".into()),
            alias: Some("OrderDesk".into()),
            latest: Some("7.1".into()),
            documented: Some("7.1".into()),
            fault: Some(Fault {
                service: "orders".into(),
                set_by: "account chief".into(),
                set_at: Utc::now(),
                description: "<b>disk</b> full".into(),
                severity: Severity::Critical,
            }),
            red: vec!["billing".into()],
            yellow: Vec::new(),
            may_mark: true,
            versions: Vec::new(),
            deployments: Vec::new(),
            callers: Vec::new(),
            callees: Vec::new(),
            consumers: 0,
            providers: 0,
            results: results(vec![run], "orders", &known),
            total: 1,
            tests: Badge::SomeFail,
        }
    }

    // covers: REQ-168, REQ-169
    #[test]
    fn the_page_links_what_is_related_and_says_every_status_in_words() {
        let mut found = marking();
        let html = found.render().unwrap();
        let tiles = [
            "href=\"/map?service=orders\"",
            "href=\"/api/reference?service=orders\"",
            "href=\"/history/outages?service=orders\"",
            "href=\"/history/broken?service=orders\"",
            "href=\"/teams/red\"",
        ];
        for tile in tiles {
            assert!(html.contains(tile), "{tile}: {html}");
        }
        // The order of the areas.
        let at = |text: &str| html.find(text).unwrap_or_else(|| panic!("{text}: {html}"));
        let areas = [
            "<h1>orders</h1>",
            "class=\"tiles\"",
            "id=\"fault-form\"",
            "id=\"verification\"",
            "id=\"versions\"",
            "id=\"deployments\"",
            "id=\"callers\"",
            "id=\"callees\"",
        ];
        assert!(areas.map(at).is_sorted(), "{html}");
        for (tone, icon, word) in [
            ("fail", "cross", "failed"),
            ("warn", "warn", "warning"),
            ("ok", "check", "passed"),
        ] {
            let mark = format!(
                "<span class=\"badge {tone}\"><svg class=\"icon\" aria-hidden=\"true\">\
                 <use href=\"#i-{icon}\"/></svg>{word}</span>"
            );
            assert!(html.contains(&mark), "{mark}: {html}");
        }
        assert!(html.contains("Faulty: CRITICAL"), "{html}");
        assert!(
            html.contains("<option selected>CRITICAL</option>"),
            "{html}"
        );
        assert!(html.contains("&#60;b&#62;disk&#60;/b&#62; full"), "{html}");
        assert!(!html.contains("<b>disk"), "{html}");

        // Without a fault the dropdown stands at HIGH; a reader gets no form.
        found.fault = None;
        let html = found.render().unwrap();
        assert!(html.contains("<option selected>HIGH</option>"), "{html}");
        assert!(!html.contains("id=\"fault-clear\""), "{html}");
        found.may_mark = false;
        let html = found.render().unwrap();
        assert!(!html.contains("<form"), "{html}");
        assert!(!html.contains("/static/service.js"), "{html}");
    }

    // covers: REQ-168
    #[test]
    fn only_a_failed_check_is_called_a_broken_contract() {
        let found = marking();
        let titles: Vec<_> = found.results[0].checks.iter().map(|c| c.check).collect();
        assert_eq!(
            titles,
            ["broken contract", "contract check", "contract check"]
        );
        let html = found.render().unwrap();
        // Once in the title of the failed row; the tile of the history is spelt otherwise.
        assert_eq!(html.matches("<strong>broken contract</strong>").count(), 1);
        assert_eq!(html.matches("<strong>contract check</strong>").count(), 2);
    }

    // covers: REQ-168
    #[test]
    fn only_known_services_and_well_formed_versions_become_links() {
        let known = Known::from([("orders", "orders"), ("Desk", "orders"), ("web", "web")]);
        let finding = |provider: &str, version: &str| Finding {
            check: Kind::UnresolvedCall,
            status: Status::Warn,
            consumer: Some("web".into()),
            provider: Some(provider.into()),
            call: Some("GET /a".into()),
            counterpart_version: Some(version.into()),
            message: String::new(),
        };
        let consumer_side = check(finding("Desk", "2.0"), "web", &known);
        assert_eq!(consumer_side.check, "unresolved call");
        assert_eq!(
            consumer_side.reference.as_deref(),
            Some("/api/reference?service=orders#GET /a")
        );
        assert_eq!(
            consumer_side.definition.as_deref(),
            Some("/api/reference?service=orders&version=2.0")
        );
        let provider_side = check(finding("orders", "5"), "orders", &known);
        assert_eq!(
            provider_side.definition.as_deref(),
            Some("/api/v1/services/web/versions/5/clients")
        );
        let hostile = check(finding("orders", "../../admin?x"), "web", &known);
        assert_eq!(hostile.definition, None);
        let unknown = check(finding("javascript:alert(1)", "1"), "web", &known);
        assert_eq!((unknown.reference, unknown.definition), (None, None));
        assert!(unknown.provider.unwrap().service.is_none());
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
        let known = Known::from([("b", "bee")]);
        let all = call_rows(&active, None, &known);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].target.as_deref(), Some("bee"));
        assert_eq!(all[1].provider, "(no provider name)");
        assert_eq!(all[1].target, None);
        let to_b = call_rows(&active, Some(&["b", "bee"]), &known);
        assert_eq!(to_b.len(), 1);
        assert_eq!(to_b[0].call, "GET /x");
        assert_eq!(to_b[0].used, "prod, latest");
    }
}
