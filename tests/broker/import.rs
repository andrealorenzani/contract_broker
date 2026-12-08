// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The import of API files from the browser.

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use contract_broker::{model::Role, session::CSRF_HEADER, store::SecurityStore};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::{App, Browser, Reply};

const ORDERS: &str =
    r#"{"openapi":"3.1.0","info":{"title":"o","version":"1"},"paths":{"/orders":{"get":{}}}}"#;
const MAIL: &str = "openapi: 3.0.3\ninfo: {title: m, version: '1'}\npaths:\n  /queue:\n    post:\n      responses:\n        200: {description: ok}\n";
const PAY: &str = include_str!("../fixtures/swagger2/simple.swagger.yaml");
const PAY_CONVERTED: &str = include_str!("../fixtures/swagger2/simple.openapi.json");

async fn import(app: &App, who: &Browser, service: &str, format: &str, document: &str) -> Reply {
    let path = format!("/api/v1/admin/services/{service}/versions/2.0/import");
    let body = json!({"format": format, "document": document});
    app.browse(who, Method::PUT, &path, Some(body)).await
}

async fn stored(app: &App, service: &str) -> Option<Value> {
    let path = format!("/api/v1/services/{service}/versions/2.0/endpoints");
    let reply = app.get(&path).await;
    (reply.status == StatusCode::OK).then(|| reply.json())
}

// covers: REQ-193
#[tokio::test]
async fn an_administrator_imports_several_files_and_a_swagger_one_is_converted() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders"]).await;
    app.publish_endpoints(&token, "orders", "2.0").await;
    let admin = app.signed_in("ada", Role::Admin).await;
    // One request for each file, as the page sends them: three files, three definitions.
    for (service, format, document) in [
        ("orders", "json", ORDERS),
        ("mail", "yaml", MAIL),
        ("pay", "yaml", PAY),
    ] {
        let reply = import(&app, &admin, service, format, document).await;
        assert_eq!(reply.status, StatusCode::OK, "{service}: {}", reply.text);
        let answer = reply.json();
        assert_eq!(answer["service"], service);
        let converted = answer["notes"].as_array().unwrap().len();
        assert_eq!(converted, usize::from(service == "pay"), "{answer}");
    }
    // The published definition is replaced, and the others are new services.
    assert!(stored(&app, "orders").await.unwrap()["paths"]["/orders"].is_object());
    assert!(stored(&app, "mail").await.unwrap()["paths"]["/queue"]["post"].is_object());
    let converted: Value = serde_json::from_str(PAY_CONVERTED).unwrap();
    assert_eq!(stored(&app, "pay").await.unwrap(), converted);

    // Who published is the account, and a replaced definition is in the audit history.
    assert_eq!(
        import(&app, &admin, "mail", "json", ORDERS).await.status,
        StatusCode::OK
    );
    let history = app.db.store.audit_events(None, None, 20).await.unwrap();
    let entry = history
        .iter()
        .find(|entry| entry.subject == "mail 2.0 endpoints")
        .unwrap_or_else(|| panic!("{history:?}"));
    assert_eq!(entry.actor, "ada", "{entry:?}");

    let page = app.browse(&admin, Method::GET, "/api", None).await.text;
    assert!(page.contains(">Add external API</button>"), "{page}");
    assert!(page.contains("webkitdirectory") && page.contains("multiple"));
}

// covers: REQ-193
#[tokio::test]
async fn what_is_not_a_definition_and_who_may_not_import_are_refused() {
    let app = App::new().await;
    let admin = app.signed_in("ada", Role::Admin).await;
    for (format, document, reason) in [
        ("json", "{\"name\":\"x\"}", "not a Swagger 2.0 or OpenAPI 3"),
        ("json", "[1]", "not a Swagger 2.0 or OpenAPI 3"),
        ("yaml", "just words", "not a Swagger 2.0 or OpenAPI 3"),
        ("json", "{", "not a readable JSON"),
        ("yaml", "openapi: !secret 3.0.3", "tags are not accepted"),
        ("json", "{\"openapi\":\"4.0\"}", "3.x"),
        ("json", "{\"swagger\":\"2.0\"}", "info"),
    ] {
        let reply = import(&app, &admin, "broken", format, document).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{document}: {}",
            reply.text
        );
        assert!(reply.text.contains(reason), "{reason}: {}", reply.text);
    }
    assert_eq!(
        import(&app, &admin, "%3Cb%3E", "json", ORDERS).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let reader = app.signed_in("reader", Role::Reader).await;
    let reply = import(&app, &reader, "orders", "json", ORDERS).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text);
    let page = app.browse(&reader, Method::GET, "/api", None).await.text;
    // The splash dialog may name the button in the list of changes.
    assert!(!page.contains("id=\"import-open\""), "{page}");
    // What a form of another site could send: the cookie and the token, but no JSON type.
    let request = Request::builder()
        .method(Method::PUT)
        .uri("/api/v1/admin/services/orders/versions/2.0/import")
        .header(header::COOKIE, &admin.cookie)
        .header(CSRF_HEADER, &admin.csrf)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(
            json!({"format": "json", "document": ORDERS}).to_string(),
        ))
        .unwrap();
    let refused = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let anonymous = app
        .get("/api/v1/services/orders/versions/2.0/endpoints")
        .await;
    assert_eq!(anonymous.status, StatusCode::NOT_FOUND);
    assert!(stored(&app, "broken").await.is_none());
}

// covers: REQ-193
#[tokio::test]
async fn a_writer_imports_for_any_service_also_one_a_team_owns() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders"]).await;
    app.publish_endpoints(&token, "orders", "2.0").await;
    let writer = app.signed_in("walter", Role::Writer).await;
    for service in ["orders", "unowned"] {
        let reply = import(&app, &writer, service, "json", ORDERS).await;
        assert_eq!(reply.status, StatusCode::OK, "{service}: {}", reply.text);
        assert!(stored(&app, service).await.unwrap()["paths"]["/orders"].is_object());
    }
    let page = app.browse(&writer, Method::GET, "/api", None).await.text;
    assert!(page.contains(">Add external API</button>"), "{page}");
}
