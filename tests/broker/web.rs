// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use axum::http::{Method, StatusCode, header};
use contract_broker::{app as broker, model::Role};
use serde_json::{Value, json};

use crate::support::{App, Browser, Reply};

async fn open(app: &App, browser: &Browser, path: &str) -> Reply {
    app.browse(browser, Method::GET, path, None).await
}

// covers: REQ-007, REQ-036, REQ-038, REQ-040
#[tokio::test]
async fn the_data_pages_need_a_signed_in_account_that_may_view_them() {
    let app = App::new().await;
    let pages = ["/", "/services/orders"];
    for path in pages {
        let anonymous = app.get(path).await;
        assert_eq!(anonymous.status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(anonymous.headers[header::LOCATION], "/login");
        let forged = app
            .request(
                Method::GET,
                path,
                &[("cookie", "cb_session=cbs_forged")],
                "",
            )
            .await;
        assert_eq!(forged.headers[header::LOCATION], "/login");
    }
    // The REST API stays open.
    assert_eq!(app.get("/api/v1/services").await.status, StatusCode::OK);
    let untrusted = app.signed_in("newcomer", Role::Untrusted).await;
    for path in pages {
        let reply = open(&app, &untrusted, path).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
        assert!(reply.text.contains("no role yet"), "{}", reply.text);
        assert!(!reply.text.contains("No service"), "{}", reply.text);
    }
    for (name, role) in [
        ("reader", Role::Reader),
        ("writer", Role::Writer),
        ("chief", Role::Admin),
    ] {
        let browser = app.signed_in(name, role).await;
        let reply = open(&app, &browser, "/").await;
        assert_eq!(reply.status, StatusCode::OK, "{name}: {}", reply.text);
        assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    }
    broker::bootstrap(&app.db.store).await.unwrap();
    // An administrator already exists: no initial account appears.
    let refused = app.sign_in("admin", "password").await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
}

// covers: REQ-007, REQ-039, REQ-040
#[tokio::test]
async fn the_sign_in_and_configuration_pages_load_their_own_scripts() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    for (path, marker) in [
        ("/login", "id=\"sign-in\""),
        ("/config/teams", "id=\"team-rows\""),
    ] {
        let page = app.browse(&admin, Method::GET, path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(page.text.contains(marker), "{}", page.text);
        let csp = page.headers[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        for part in [
            "default-src 'none'",
            "script-src 'self';",
            "img-src 'self';",
            "connect-src 'self';",
            "form-action 'none'",
            "frame-ancestors 'none'",
        ] {
            assert!(csp.contains(part), "{part}: {csp}");
        }
        assert!(!csp.contains("unsafe"), "{csp}");
        assert_eq!(page.headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(page.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(page.headers[header::REFERRER_POLICY], "no-referrer");
    }
    for (path, kind) in [
        ("/static/app.js", "text/javascript; charset=utf-8"),
        ("/static/account.js", "text/javascript; charset=utf-8"),
        ("/static/api.js", "text/javascript; charset=utf-8"),
        ("/static/config.js", "text/javascript; charset=utf-8"),
        ("/static/map.js", "text/javascript; charset=utf-8"),
        ("/static/reference.js", "text/javascript; charset=utf-8"),
        ("/static/service.js", "text/javascript; charset=utf-8"),
        ("/static/splash.js", "text/javascript; charset=utf-8"),
        ("/static/style.css", "text/css; charset=utf-8"),
        ("/static/splash_screen.png", "image/png"),
    ] {
        let asset = app.get(path).await;
        assert_eq!(asset.status, StatusCode::OK, "{path}");
        assert_eq!(asset.headers[header::CONTENT_TYPE], kind);
        assert_eq!(asset.headers[header::CACHE_CONTROL], "max-age=3600");
        assert_eq!(asset.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    }
}

// covers: REQ-131, REQ-132, REQ-133
#[tokio::test]
async fn every_page_carries_the_splash_and_the_image_is_the_delivered_file() {
    let app = App::new().await;
    let reader = app.signed_in("reader", Role::Reader).await;
    let version = env!("CARGO_PKG_VERSION");
    let admin = app.signed_in("chief", Role::Admin).await;
    for (path, scripted) in [
        ("/login", true),
        ("/config/certificates", true),
        ("/static/splash.js", false),
    ] {
        let page = app.browse(&admin, Method::GET, path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        if scripted {
            assert!(
                page.text
                    .contains("<script src=\"/static/splash.js\" defer></script>")
            );
            assert!(
                page.text.contains(&format!("data-version=\"{version}\"")),
                "{path}"
            );
            assert!(page.text.contains(&format!("Version {version}")), "{path}");
        }
    }
    let read = open(&app, &reader, "/").await;
    assert!(read.text.contains("<dialog id=\"splash\""), "{}", read.text);
    assert!(read.text.contains(&format!("data-version=\"{version}\"")));
    assert_eq!(read.text.matches("<script").count(), 1, "{}", read.text);
    let image = app.get("/static/splash_screen.png").await;
    let file = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/images/splash_screen.png"
    ))
    .unwrap();
    assert_eq!(image.bytes, file);
}

// covers: REQ-007, REQ-026
#[tokio::test]
async fn the_pages_show_services_callers_deployments_and_results() {
    let app = App::new().await;
    let reader = app.signed_in("reader", Role::Reader).await;
    let empty = open(&app, &reader, "/").await;
    assert!(empty.text.contains("No service has been published yet."));
    let (token, _) = app.db.team("red", &["billing", "orders"]).await;
    app.publish_endpoints(&token, "orders", "7.1").await;
    app.publish_clients(&token, "billing", "3.2", &["orders"])
        .await;
    app.publish_clients(&token, "orders", "7.1", &["mail"])
        .await;
    app.deploy(&token, "orders", "prod", "7.1").await;
    app.deploy(&token, "billing", "test", "3.2").await;
    let run = json!({"environment": "test", "outcome": "fail", "findings": [
        {"check": "broken_contract", "status": "fail", "consumer": "billing",
         "provider": "orders", "call": "GET /to-orders", "counterpartVersion": "7.1",
         "message": "<img src=x onerror=alert(1)>"}]});
    let path = "/api/v1/services/orders/versions/7.1/verifications";
    assert_eq!(
        app.post(path, &token, &run).await.status,
        StatusCode::CREATED
    );

    let index = open(&app, &reader, "/").await;
    assert_eq!(index.status, StatusCode::OK);
    for service in ["billing", "orders"] {
        assert!(
            index
                .text
                .contains(&format!("href=\"/services/{service}\""))
        );
    }
    let page = open(&app, &reader, "/services/orders").await;
    assert_eq!(page.status, StatusCode::OK);
    for expected in [
        "7.1", // version
        "Who calls it",
        "billing",
        "3.2",
        "GET /to-orders", // caller
        "What it calls",
        "mail",
        "GET /to-mail", // callee
        "prod",         // deployment
        "broken contract",
        "failed: version 7.1 in test", // result
        "href=\"/api/reference?service=orders#GET /to-orders\"",
    ] {
        assert!(
            page.text.contains(expected),
            "missing {expected}: {}",
            page.text
        );
    }
    // The only picture and the only script of a reading page belong to the splash screen.
    assert_eq!(page.text.matches("<img").count(), 1, "{}", page.text);
    assert_eq!(page.text.matches("<script").count(), 1, "{}", page.text);
    assert!(!page.text.contains("/static/app.js"));
    assert!(!page.text.contains("<form"));
    for reply in [&index, &page] {
        let csp = reply.headers[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            csp.starts_with(
                "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'"
            ),
            "{csp}"
        );
        assert_eq!(reply.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(reply.headers[header::REFERRER_POLICY], "no-referrer");
    }
    for path in ["/services/nobody", "/services/%3Cscript%3E"] {
        let missing = open(&app, &reader, path).await;
        assert_eq!(missing.status, StatusCode::NOT_FOUND, "{path}");
        assert!(missing.text.contains("Unknown service"));
        assert!(!missing.text.contains("<script>"));
    }
    let published = open(&app, &reader, "/services/billing").await;
    assert!(published.text.contains("No verification result yet."));

    // A failing database gives a page without detail.
    app.db.store.close().await;
    let broken = open(&app, &reader, "/").await;
    assert_eq!(broken.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(broken.text.contains("Internal error"));
    assert!(
        !broken.text.to_lowercase().contains("pool"),
        "{}",
        broken.text
    );
}

// covers: REQ-167
#[tokio::test]
async fn the_reference_page_is_for_readers_and_reads_the_published_document() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders"]).await;
    // The document the browser check renders: two tags and nested references.
    let document: Value = serde_json::from_str(include_str!("../browser/orders-api.json")).unwrap();
    let path = "/api/v1/services/orders/versions/2.4/endpoints";
    let published = app.put(path, &token, &document).await;
    assert_eq!(
        published.status,
        StatusCode::NO_CONTENT,
        "{}",
        published.text
    );
    assert_eq!(app.get(path).await.json(), document);

    let anonymous = app.get("/api/reference?service=orders").await;
    assert_eq!(anonymous.status, StatusCode::SEE_OTHER);
    let newcomer = app.signed_in("newcomer", Role::Untrusted).await;
    let refused = open(&app, &newcomer, "/api/reference").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let reader = app.signed_in("reader", Role::Reader).await;
    let page = open(&app, &reader, "/api/reference?service=orders").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.text);
    assert!(page.text.contains("/static/reference.js"), "{}", page.text);
    assert!(page.text.contains("id=\"reference\""), "{}", page.text);
    // The query is read by the script only: nothing of it is written into the page.
    let hostile = open(&app, &reader, "/api/reference?service=%3Cb%3Ehostile").await;
    assert!(!hostile.text.contains("hostile"), "{}", hostile.text);
    let csp = page.headers[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert!(
        csp.starts_with("default-src 'none'; script-src 'self';"),
        "{csp}"
    );
}

// covers: REQ-168, REQ-169, REQ-170
#[tokio::test]
async fn a_writer_marks_a_service_from_its_page_and_everyone_reads_why() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing", "orders"]).await;
    app.publish_endpoints(&token, "orders", "7.1").await;
    app.publish_clients(&token, "billing", "3.2", &["orders"])
        .await;
    let writer = app.signed_in("walter", Role::Writer).await;
    let reader = app.signed_in("reader", Role::Reader).await;

    let before = open(&app, &writer, "/services/orders").await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.text);
    for text in [
        "<option selected>HIGH</option>",
        "data-service=\"orders\"",
        "/static/service.js",
        "href=\"/map?service=orders\"",
        "href=\"/api/reference?service=orders\"",
        "href=\"/history/outages?service=orders\"",
        "href=\"/history/broken?service=orders\"",
        "href=\"/teams/red\"",
    ] {
        assert!(before.text.contains(text), "{text}: {}", before.text);
    }

    let fault = json!({"severity": "CRITICAL", "description": "Disk <full>\nsince noon"});
    let marked = app
        .browse(
            &writer,
            Method::PUT,
            "/api/v1/admin/services/orders/fault",
            Some(fault),
        )
        .await;
    assert_eq!(marked.status, StatusCode::NO_CONTENT, "{}", marked.text);
    let page = open(&app, &reader, "/services/orders").await.text;
    for text in [
        "Faulty: CRITICAL",
        "Disk &#60;full&#62;\nsince noon",
        "account walter",
        "1 yellow notification",
    ] {
        // `orders` calls nobody, so it has no notification of its own.
        let expected = text != "1 yellow notification";
        assert_eq!(page.contains(text), expected, "{text}: {page}");
    }
    assert!(!page.contains("<form"), "{page}");
    let caller = open(&app, &reader, "/services/billing").await.text;
    assert!(caller.contains("1 red notification"), "{caller}");
    assert!(
        caller.contains("It calls <a href=\"/services/orders\">orders</a>"),
        "{caller}"
    );
    let map = app.get("/api/v1/map").await.json();
    let orders = map["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|service| service["name"] == "orders")
        .unwrap();
    assert_eq!(orders["faulty"]["severity"], "CRITICAL");
    assert_eq!(orders["faulty"]["description"], "Disk <full>\nsince noon");

    // The history narrowed to one service.
    let history = open(&app, &reader, "/history/outages?service=orders")
        .await
        .text;
    assert!(history.contains("marked faulty"), "{history}");
    assert!(history.contains("Show every service"), "{history}");
    let other = open(&app, &reader, "/history/outages?service=billing")
        .await
        .text;
    assert!(other.contains("Nothing was declared."), "{other}");
    let broken = open(&app, &reader, "/history/broken?service=orders")
        .await
        .text;
    assert!(broken.contains("Show every service"), "{broken}");
    let all = open(&app, &reader, "/history/broken?service=a%20b")
        .await
        .text;
    assert!(!all.contains("Show every service"), "{all}");
}
