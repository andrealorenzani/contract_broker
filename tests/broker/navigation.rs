// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The team tree, the table of APIs and the endpoint list (REQ-215 to REQ-217).

use axum::http::{Method, StatusCode};
use contract_broker::{
    model::{Role, ServiceName},
    store::Store,
};
use serde_json::{Value, json};

use crate::support::{App, Browser, Reply};

async fn page(app: &App, browser: &Browser, path: &str) -> Reply {
    app.browse(browser, Method::GET, path, None).await
}

/// An OpenAPI document with the operations `(method, path, tag, summary)`.
fn document(operations: &[(&str, &str, &str, &str)]) -> Value {
    let mut paths = serde_json::Map::new();
    for (method, path, tag, summary) in operations {
        let tags = if tag.is_empty() {
            json!([])
        } else {
            json!([tag])
        };
        paths
            .entry((*path).to_owned())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .unwrap()
            .insert(
                (*method).to_owned(),
                json!({"tags": tags, "summary": summary, "responses": {"200": {"description": "ok"}}}),
            );
    }
    json!({"openapi": "3.0.3", "info": {"title": "t", "version": "1"}, "paths": paths})
}

/// A client definition that calls `GET path` of each `(provider, path)`.
fn calling(service: &str, calls: &[(&str, &str)]) -> Value {
    let calls: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(n, (provider, path))| {
            json!({"id": format!("c{n}"), "library": "restclient", "provider": provider,
                   "providerSource": "annotation", "method": "GET", "path": path})
        })
        .collect();
    json!({"schemaVersion": 1, "service": service, "version": "1", "calls": calls,
           "unresolved": []})
}

struct World {
    app: App,
    reader: Browser,
}

async fn world() -> World {
    let app = App::new().await;
    let (red, _) = app.db.team("red", &["rooms", "billing"]).await;
    let (blue, _) = app.db.team("blue", &["web"]).await;
    let put = async |token: &str, service: &str, version: &str, kind: &str, body: Value| {
        let path = format!("/api/v1/services/{service}/versions/{version}/{kind}");
        let reply = app.put(&path, token, &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    };
    let first = document(&[
        ("get", "/rooms/{id}", "booking", "one room"),
        ("post", "/rooms", "booking", "book"),
        ("get", "/health", "", "alive"),
    ]);
    let second = document(&[
        ("get", "/rooms/{id}", "booking", "one room, changed"),
        ("post", "/rooms", "booking", "book"),
        ("get", "/health", "", "alive"),
    ]);
    put(&red, "rooms", "1", "endpoints", first).await;
    put(&red, "rooms", "2", "endpoints", second).await;
    put(
        &red,
        "billing",
        "1",
        "endpoints",
        document(&[("get", "/invoices", "invoicing", "list")]),
    )
    .await;
    // Two consumers of one endpoint, and one that calls another.
    put(
        &red,
        "billing",
        "1",
        "clients",
        calling("billing", &[("rooms", "/rooms/{roomId}")]),
    )
    .await;
    put(
        &blue,
        "web",
        "1",
        "clients",
        calling("web", &[("rooms", "/rooms/42"), ("billing", "/invoices")]),
    )
    .await;
    // A service of no team, as an import makes it.
    let admin = app.signed_in("ada", Role::Admin).await;
    let imported = app
        .browse(
            &admin,
            Method::PUT,
            "/api/v1/admin/services/stripe/versions/1/import",
            Some(json!({
                "format": "json",
                "document": document(&[("post", "/charges", "payments", "charge")]).to_string()
            })),
        )
        .await;
    assert_eq!(imported.status, StatusCode::OK, "{}", imported.text);
    let reader = app.signed_in("rita", Role::Reader).await;
    World { app, reader }
}

// covers: REQ-215
#[tokio::test]
async fn the_tree_goes_from_teams_to_microservices_to_apis_with_no_team_last() {
    let World { app, reader } = world().await;
    let tree = page(&app, &reader, "/teams").await;
    assert_eq!(tree.status, StatusCode::OK);
    let text = tree.text;
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {text}"))
    };
    // Each level is a `details` of the same page, nested in the level above.
    let (blue, red, none) = (
        at("id=\"team-blue\""),
        at("id=\"team-red\""),
        at("id=\"no-team\""),
    );
    assert!(blue < red && red < none, "teams in order, no team last");
    assert_eq!(text.matches("<details class=\"node\"").count(), 3 + 4);
    let rooms = at("<strong>rooms</strong>");
    assert!(red < rooms && rooms < none);
    // Microservices open to their APIs, which open the endpoint list.
    for link in [
        "href=\"/apis/rooms/booking\"",
        "href=\"/apis/rooms/rooms\"",
        "href=\"/apis/billing/invoicing\"",
        "href=\"/apis/stripe/payments\"",
    ] {
        at(link);
    }
    assert!(at("href=\"/apis/stripe/payments\"") > none);
    assert!(text.contains("<strong>No team</strong>"));
    // The page needs no script for who cannot move services.
    assert!(
        !text.contains("<script src=\"/static/config.js\""),
        "{text}"
    );
}

// covers: REQ-216
#[tokio::test]
async fn the_api_table_has_a_row_for_each_api_with_who_calls_it_and_when_it_changed() {
    let World { app, reader } = world().await;
    let table = page(&app, &reader, "/api").await.text;
    assert_eq!(table.matches("<tr>").count(), 4 + 1, "{table}");
    for header in [
        "<th>Team</th>",
        "<th>Microservice</th>",
        "<th>Called by</th>",
        "<th>Last changed</th>",
    ] {
        assert!(table.contains(header), "{header}");
    }
    for filter in ["name=\"method\"", "name=\"path\"", "api-filters"] {
        assert!(!table.contains(filter), "no filter: {filter}");
    }
    // The microservices that call it.
    let row = |api: &str| {
        let start = table.find(&format!("href=\"/apis/{api}\"")).unwrap();
        let end = table[start..].find("</tr>").unwrap();
        table[start..start + end].to_owned()
    };
    let booking = row("rooms/booking");
    assert!(
        booking.contains("href=\"/services/billing\"")
            && booking.contains("href=\"/services/web\""),
        "{booking}"
    );
    assert!(row("billing/invoicing").contains("href=\"/services/web\""));
    assert!(row("stripe/payments").contains("nobody"));
    // "booking" changed in version 2; "rooms" (the untagged operations) did not.
    let versions = app
        .db
        .store
        .versions(&ServiceName::new("rooms").unwrap())
        .await
        .unwrap();
    let published = |version: &str| {
        versions
            .iter()
            .find(|v| v.version == version)
            .and_then(|v| v.endpoints_published_at)
            .unwrap()
            .format("%Y-%m-%d %H:%M UTC")
            .to_string()
    };
    assert!(booking.contains(&published("2")), "{booking}");
    let untagged = row("rooms/rooms");
    assert!(untagged.contains(&published("1")), "{untagged}");
    // A service in the address narrows the table; an unknown one gives an empty page.
    let one = page(&app, &reader, "/api?service=billing").await.text;
    assert_eq!(one.matches("<tr>").count(), 1 + 1, "{one}");
    assert!(
        page(&app, &reader, "/api?service=nobody")
            .await
            .text
            .contains("No API is published yet.")
    );
}

// covers: REQ-217
#[tokio::test]
async fn an_endpoint_lists_the_microservices_that_call_it_and_no_other_does() {
    let World { app, reader } = world().await;
    let list = page(&app, &reader, "/apis/rooms/booking").await;
    assert_eq!(list.status, StatusCode::OK);
    let text = list.text;
    let row = |path: &str| {
        let start = text.find(&format!("<code>{path}</code>")).unwrap();
        let end = text[start..].find("</tr>").unwrap();
        text[start..start + end].to_owned()
    };
    let one = row("/rooms/{id}");
    assert!(
        one.contains("href=\"/services/billing\"") && one.contains("href=\"/services/web\""),
        "{one}"
    );
    assert!(one.contains("one room, changed"), "{one}");
    let book = row("/rooms");
    assert!(
        book.contains("nobody") && !book.contains("/services/"),
        "{book}"
    );
    assert!(text.contains("class=\"method get\"") && text.contains("class=\"method post\""));
    assert!(text.contains("href=\"/teams?team=red#team-red\""));
    // An unknown API or service is not found; so is a name that is only another service's API.
    for path in [
        "/apis/rooms/nothing",
        "/apis/nobody/booking",
        "/apis/rooms/invoicing",
    ] {
        assert_eq!(
            page(&app, &reader, path).await.status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    assert_eq!(
        app.get("/apis/rooms/booking").await.status,
        StatusCode::SEE_OTHER
    );
}

// covers: REQ-215, REQ-217
#[tokio::test]
async fn a_service_in_the_address_opens_its_team_and_itself_in_the_tree() {
    let World { app, reader } = world().await;
    let text = page(&app, &reader, "/teams?service=rooms").await.text;
    assert!(text.contains("id=\"team-red\" open"), "{text}");
    assert!(text.contains("id=\"service-rooms\" open"), "{text}");
    assert!(!text.contains("id=\"team-blue\" open"), "{text}");
    assert!(!text.contains("id=\"service-billing\" open"), "{text}");
    // An unknown service opens nothing and is not an error.
    let none = page(&app, &reader, "/teams?service=nobody").await;
    assert_eq!(none.status, StatusCode::OK);
    assert!(!none.text.contains(" open>"), "{}", none.text);
}
