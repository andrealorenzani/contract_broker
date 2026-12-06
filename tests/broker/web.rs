// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use axum::http::{Method, StatusCode, header};
use contract_broker::{app as broker, model::Role};
use serde_json::json;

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
async fn the_sign_in_and_configuration_pages_load_one_own_script() {
    let app = App::new().await;
    for (path, marker) in [
        ("/login", "id=\"sign-in\""),
        ("/config", "id=\"team-rows\""),
    ] {
        let page = app.get(path).await;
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
    for (path, scripted) in [
        ("/login", true),
        ("/config", true),
        ("/static/splash.js", false),
    ] {
        let page = app.get(path).await;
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
        "broken_contract",
        "fail: version 7.1 in test", // result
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
