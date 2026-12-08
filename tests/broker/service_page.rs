// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The test badge, the folded sections and the runs of the service page.

use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use contract_broker::{
    model::{Role, ServiceName, Version},
    store::{NewRun, RetentionStore, Store},
};
use serde_json::json;

use crate::support::{App, Browser};

/// Stores a run of `consumer` with one finding about its calls to `orders`, or none.
async fn run(
    app: &App,
    token: i64,
    consumer: &str,
    environment: &str,
    status: Option<&str>,
) -> i64 {
    let findings = status.map_or_else(Vec::new, |status| {
        vec![
            json!({"check": "broken_contract", "status": status, "consumer": consumer,
                    "provider": "orders", "message": format!("{consumer} {status}")}),
        ]
    });
    let run: NewRun = serde_json::from_value(json!({
        "environment": environment,
        "outcome": status.unwrap_or("pass"),
        "findings": findings,
    }))
    .unwrap();
    let service = ServiceName::new(consumer).unwrap();
    let version = Version::new("1").unwrap();
    app.db
        .store
        .add_run(&service, &version, &run, token)
        .await
        .unwrap()
}

async fn page(app: &App, browser: &Browser, path: &str) -> String {
    let reply = app.browse(browser, Method::GET, path, None).await;
    assert_eq!(reply.status, StatusCode::OK, "{path}: {}", reply.text);
    reply.text
}

/// The words of the test badge of `orders`.
async fn badge(app: &App, browser: &Browser) -> String {
    let html = page(app, browser, "/services/orders").await;
    let after = html.split("class=\"badge test-badge ").nth(1).unwrap();
    let badge = after.split("</span>").next().unwrap();
    badge.split("</svg>").nth(1).unwrap().to_owned()
}

// covers: REQ-182
#[tokio::test]
async fn the_test_badge_follows_the_latest_run_of_every_consumer() {
    let app = App::new().await;
    let (_, token) = app.db.team("red", &["orders", "shop", "billing"]).await;
    let reader = app.signed_in("reader", Role::Reader).await;
    assert_eq!(badge(&app, &reader).await, "No test results");
    run(&app, token, "shop", "prod", Some("pass")).await;
    run(&app, token, "billing", "prod", Some("warn")).await;
    assert_eq!(badge(&app, &reader).await, "All tests pass");
    run(&app, token, "billing", "prod", Some("fail")).await;
    assert_eq!(badge(&app, &reader).await, "Not all tests pass");
    run(&app, token, "shop", "prod", Some("fail")).await;
    // Both rules hold: red wins.
    assert_eq!(badge(&app, &reader).await, "All consumers broken");
    // The latest run counts, whatever its environment.
    run(&app, token, "shop", "dev", Some("pass")).await;
    assert_eq!(badge(&app, &reader).await, "Not all tests pass");
    // A removed run counts no more: only the newest run of each service stays.
    let long_ago = Utc::now() - TimeDelta::days(3650);
    app.db.store.prune_runs(long_ago, 1, 100).await.unwrap();
    assert_eq!(badge(&app, &reader).await, "Not all tests pass");
    let ahead = Utc::now() + TimeDelta::days(1);
    app.db.store.prune_runs(ahead, 200, 100).await.unwrap();
    assert_eq!(badge(&app, &reader).await, "No test results");
}

// covers: REQ-184, REQ-185
#[tokio::test]
async fn the_page_shows_five_runs_and_the_runs_page_all_of_them() {
    let app = App::new().await;
    let (_, token) = app.db.team("red", &["orders", "shop"]).await;
    let reader = app.signed_in("reader", Role::Reader).await;
    let disabled = "<button type=\"button\" disabled>See all</button>";
    let active = "href=\"/services/shop/runs\">See all</a>";
    let mut ids = Vec::new();
    for status in [Some("fail"), Some("warn"), Some("pass"), None, Some("fail")] {
        ids.push(run(&app, token, "shop", "prod", status).await);
    }
    let html = page(&app, &reader, "/services/shop").await;
    assert!(html.contains(disabled) && !html.contains(active), "{html}");
    ids.push(run(&app, token, "shop", "prod", Some("warn")).await);
    let html = page(&app, &reader, "/services/shop").await;
    assert!(html.contains(active) && !html.contains(disabled), "{html}");
    ids.push(run(&app, token, "shop", "prod", Some("pass")).await);

    // Seven runs: the five newest, newest first, folded, each with its status in words.
    let html = page(&app, &reader, "/services/shop").await;
    let rows: Vec<&str> = html.split("<details class=\"run ").skip(1).collect();
    assert_eq!(rows.len(), 5, "{html}");
    let newest: Vec<i64> = ids.iter().rev().take(5).copied().collect();
    let words = ["passed", "warning", "failed", "passed", "passed"];
    for ((row, id), word) in rows.iter().zip(&newest).zip(words) {
        let head = row.split("</summary>").next().unwrap();
        assert!(head.contains(&format!("id=\"run-{id}\">")), "{head}");
        assert!(head.contains("<use href=\"#i-"), "{head}");
        assert!(
            head.contains(&format!("<strong>{word}: version 1")),
            "{head}"
        );
    }
    assert!(rows[0].contains("shop pass"), "{}", rows[0]);
    assert!(
        rows[3].contains("The run reported no finding."),
        "{}",
        rows[3]
    );

    for _ in 7..101 {
        run(&app, token, "shop", "prod", Some("pass")).await;
    }
    let first = page(&app, &reader, "/services/shop/runs").await;
    assert_eq!(first.matches("<details class=\"run ").count(), 100);
    assert!(first.contains("101 runs in all"), "{first}");
    assert!(first.contains("page 1 of 2") && first.contains("runs?page=2"));
    let second = page(&app, &reader, "/services/shop/runs?page=2").await;
    assert_eq!(second.matches("<details class=\"run ").count(), 1);
    assert!(second.contains("runs?page=1") && !second.contains("runs?page=3"));
    let past = page(&app, &reader, "/services/shop/runs?page=9").await;
    assert!(past.contains("No verification result on this page."));
    for path in ["/services/nobody/runs", "/services/%3Cb%3E/runs"] {
        let reply = app.browse(&reader, Method::GET, path, None).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}");
    }
    let anonymous = app.get("/services/shop/runs").await;
    assert_ne!(anonymous.status, StatusCode::OK);
}

// covers: REQ-183, REQ-186
#[tokio::test]
async fn the_fault_form_and_the_calls_are_folded_sections() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders", "shop"]).await;
    app.publish_endpoints(&token, "orders", "7").await;
    app.publish_clients(&token, "shop", "1", &["orders"]).await;
    app.publish_clients(&token, "orders", "7", &["mail"]).await;
    app.deploy(&token, "orders", "prod", "7").await;
    let writer = app.signed_in("walter", Role::Writer).await;
    let html = page(&app, &writer, "/services/orders").await;
    // Folded: no section is open.
    assert!(html.contains("<details class=\"report\" id=\"report\">"));
    let report = html.split("id=\"report\">").nth(1).unwrap();
    let report = report.split("</details>").next().unwrap();
    for control in [
        "<summary>Report as faulty</summary>",
        "<select name=\"severity\">",
        "<option selected>HIGH</option>",
        "<textarea id=\"fault-description\" name=\"description\"",
        "<button type=\"submit\" class=\"mark\">Mark as faulty</button>",
    ] {
        assert!(report.contains(control), "{control}: {report}");
    }
    assert!(html.contains("<details class=\"box about\" id=\"about\">"));
    let about = html.split("id=\"about\">").nth(1).unwrap();
    let about = about.split("</details>").next().unwrap();
    let at = |text: &str| {
        about
            .find(text)
            .unwrap_or_else(|| panic!("{text}: {about}"))
    };
    let parts = [
        at("id=\"latest-version\">Latest version <strong>7</strong>"),
        at("id=\"deployments\""),
        at("id=\"callers\""),
        at("href=\"/services/shop\""),
        at("id=\"callees\""),
        at(">mail<"),
    ];
    assert!(parts.is_sorted(), "{about}");

    // What the button of the form sends.
    let fault = json!({"severity": "WARNING", "description": "slow"});
    let path = "/api/v1/admin/services/orders/fault";
    let marked = app.browse(&writer, Method::PUT, path, Some(fault)).await;
    assert_eq!(marked.status, StatusCode::NO_CONTENT, "{}", marked.text);
    let html = page(&app, &writer, "/services/orders").await;
    assert!(html.contains("Faulty: WARNING") && html.contains(">slow</blockquote>"));
}
