// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! A Flutter app in the broker: a service with clients only. The definition is the one the Dart
//! command line publishes, from the fixtures shared with it.

use axum::http::{Method, StatusCode};
use contract_broker::model::Role;
use serde_json::{Value, json};

use crate::support::App;

/// The client definition of the shared fixture `response-field-removed.json`.
fn app_calls() -> (Value, Value) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/mobile/response-field-removed.json"
    );
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    (fixture["clients"].clone(), fixture["endpoints"].clone())
}

// covers: REQ-198, REQ-199, REQ-205
#[tokio::test]
async fn a_flutter_app_is_a_consumer_under_its_name_and_version() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders"]).await;
    let (mobile, _) = app.db.team("mobile", &[]).await;
    let (clients, endpoints) = app_calls();
    let reply = app
        .put(
            "/api/v1/services/orders/versions/7/endpoints",
            &token,
            &endpoints,
        )
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);

    // What `publish` sends: a registration, then the calls. A pubspec name has underscores.
    let registered = app
        .put(
            "/api/v1/services/shop_app/registration",
            &mobile,
            &json!({}),
        )
        .await;
    assert!(registered.status.is_success(), "{}", registered.text);
    let path = "/api/v1/services/shop_app/versions/1.4.0/clients";
    for _rebuild in 0..2 {
        let published = app.put(path, &mobile, &clients).await;
        assert_eq!(
            published.status,
            StatusCode::NO_CONTENT,
            "{}",
            published.text
        );
    }

    // The service build reads the app among its consumers, once, with what it published.
    let consumers = app
        .get("/api/v1/services/orders/consumers?environment=test")
        .await
        .json();
    assert_eq!(consumers["consumers"].as_array().unwrap().len(), 1);
    let consumer = &consumers["consumers"][0];
    assert_eq!(consumer["service"], "shop_app");
    assert_eq!(consumer["version"], "1.4.0");
    assert_eq!(consumer["definition"], clients);
    assert_eq!(consumer["definition"]["calls"][0]["library"], "dart-http");

    // The map draws it as a caller of the service.
    let map = app.get("/api/v1/map").await.json();
    let call = &map["calls"][0];
    assert_eq!(
        (call["caller"].as_str(), call["callee"].as_str()),
        (Some("shop_app"), Some("orders")),
        "{map}"
    );
    assert!(
        map["services"]
            .as_array()
            .unwrap()
            .iter()
            .any(|service| service["name"] == "shop_app"),
        "{map}"
    );

    // The pages list it, and the service it calls names it as a consumer with its version.
    let reader = app.signed_in("rita", Role::Reader).await;
    let list = app.browse(&reader, Method::GET, "/", None).await.text;
    assert!(list.contains("href=\"/services/shop_app\""), "{list}");
    let page = app
        .browse(&reader, Method::GET, "/services/orders", None)
        .await
        .text;
    assert!(page.contains("shop_app"), "{page}");
    let own = app
        .browse(&reader, Method::GET, "/services/shop_app", None)
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.text);
    assert!(own.text.contains("1.4.0"), "{}", own.text);
}
