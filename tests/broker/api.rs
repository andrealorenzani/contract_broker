// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use axum::{
    body::Body,
    http::{Method, StatusCode, header},
};
use contract_broker::store::AdminStore;
use serde_json::{Value, json};
use sqlx::Row;

use crate::support::{App, clients, openapi};

/// Every kind of write on a service.
fn writes(service: &str) -> Vec<(Method, String, Value)> {
    let base = format!("/api/v1/services/{service}");
    vec![
        (
            Method::PUT,
            format!("{base}/versions/1/endpoints"),
            openapi("x"),
        ),
        (
            Method::PUT,
            format!("{base}/versions/1/clients"),
            clients(service, "1", &[]),
        ),
        (
            Method::PUT,
            format!("{base}/versions/1/external/pay/swagger"),
            openapi("x"),
        ),
        (
            Method::PUT,
            format!("{base}/environments/test/deployment"),
            json!({"version": "1"}),
        ),
        (
            Method::POST,
            format!("{base}/versions/1/verifications"),
            json!({"environment": "test", "outcome": "pass", "findings": []}),
        ),
    ]
}

// covers: REQ-004, REQ-030, REQ-031
#[tokio::test]
async fn every_write_needs_a_valid_token_that_covers_the_service() {
    let app = App::new().await;
    let (token, id) = app.db.team("red", &["billing"]).await;
    for (method, path, body) in writes("billing") {
        for bad in [None, Some("cbt_unknown")] {
            let reply = app.send(method.clone(), &path, bad, body.to_string()).await;
            assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
            assert_eq!(reply.headers[header::WWW_AUTHENTICATE], "Bearer");
            assert_eq!(reply.json()["error"], "unauthorized");
        }
    }
    // A service the broker does not know is not created by a write.
    for (method, path, body) in writes("shop") {
        let reply = app
            .send(method, &path, Some(&token), body.to_string())
            .await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(reply.json()["error"], "not_found");
    }
    let listed = app.get("/api/v1/services").await.json();
    assert_eq!(listed["services"].as_array().unwrap().len(), 1, "{listed}");
    // Another team's service is refused, whatever the kind of write.
    app.db.team("blue", &["shop"]).await;
    for (method, path, body) in writes("shop") {
        let reply = app
            .send(method, &path, Some(&token), body.to_string())
            .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(reply.json()["error"], "forbidden");
    }
    // In scope: all five kinds are accepted, in order (the deployment needs the version).
    for (method, path, body) in writes("billing") {
        let reply = app
            .send(method, &path, Some(&token), body.to_string())
            .await;
        assert!(reply.status.is_success(), "{path}: {}", reply.text);
    }
    // A revoked token is refused at once.
    let (method, path, body) = writes("billing").remove(0);
    assert!(app.db.store.revoke_token(id).await.unwrap());
    let reply = app
        .send(method, &path, Some(&token), body.to_string())
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

// covers: REQ-004
#[tokio::test]
async fn only_the_hash_of_a_token_is_stored_and_reads_are_open() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing"]).await;
    app.publish_endpoints(&token, "billing", "1").await;
    let secret = token.trim_start_matches("cbt_");
    for table in ["teams", "api_tokens", "publications", "service_versions"] {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT row_to_json(t)::text AS row FROM {table} t"
        )))
        .fetch_all(app.db.store.pool())
        .await
        .unwrap();
        for row in rows {
            assert!(!row.get::<String, _>("row").contains(secret), "{table}");
        }
    }
    for path in [
        "/api/v1/services",
        "/api/v1/services/billing/versions",
        "/api/v1/services/billing/versions/1/endpoints",
    ] {
        assert_eq!(app.get(path).await.status, StatusCode::OK, "{path}");
    }
}

// covers: REQ-001, REQ-002, REQ-006, REQ-009, REQ-008
#[tokio::test]
async fn the_api_lists_and_returns_what_was_published() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing"]).await;
    app.publish_endpoints(&token, "billing", "1.0.0-SNAPSHOT")
        .await;
    app.publish_clients(&token, "billing", "1.0.0-SNAPSHOT", &["shop"])
        .await;
    app.deploy(&token, "billing", "prod", "1.0.0-SNAPSHOT")
        .await;
    let external = "/api/v1/services/billing/versions/1.0.0-SNAPSHOT/external/pay/swagger";
    let reply = app.put(external, &token, &openapi("pay")).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);

    let services = app.get("/api/v1/services").await.json();
    assert_eq!(services["services"][0]["name"], "billing");
    let versions = app.get("/api/v1/services/billing/versions").await.json();
    assert_eq!(versions["versions"][0]["version"], "1.0.0-SNAPSHOT");
    assert!(versions["versions"][0]["endpointsPublishedAt"].is_string());
    assert!(versions["versions"][0]["clientsPublishedAt"].is_string());
    let base = "/api/v1/services/billing/versions/1.0.0-SNAPSHOT";
    let endpoints = app.get(&format!("{base}/endpoints")).await.json();
    assert_eq!(endpoints, openapi("1.0.0-SNAPSHOT"));
    let calls = app.get(&format!("{base}/clients")).await.json();
    assert_eq!(calls, clients("billing", "1.0.0-SNAPSHOT", &["shop"]));
    assert_eq!(app.get(external).await.json(), openapi("pay"));
    let deployments = app.get("/api/v1/services/billing/deployments").await.json();
    assert_eq!(deployments["deployments"][0]["environment"], "prod");
    assert_eq!(deployments["deployments"][0]["version"], "1.0.0-SNAPSHOT");
    let runs = app.get("/api/v1/services/billing/verifications").await;
    assert_eq!(runs.json(), json!({"verifications": []}));

    for path in [
        "/api/v1/services/unknown/versions",
        "/api/v1/services/unknown/deployments",
        "/api/v1/services/unknown/verifications",
        "/api/v1/services/billing/versions/9/endpoints",
        "/api/v1/services/billing/versions/9/clients",
        "/api/v1/services/billing/versions/9/external/pay/swagger",
        "/api/v1/nothing",
    ] {
        let reply = app.get(path).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(reply.json()["error"], "not_found", "{path}");
    }
}

#[tokio::test]
async fn invalid_names_documents_and_sizes_are_refused() {
    let app = App::with_limit(1024).await;
    let (token, _) = app.db.team("red", &["billing"]).await;
    let base = "/api/v1/services/billing/versions/1";
    // covers: REQ-009
    let swagger = app
        .put(
            &format!("{base}/external/pay/swagger"),
            &token,
            &json!({"swagger": "2.0"}),
        )
        .await;
    assert_eq!(swagger.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(swagger.text.contains("plugin converts"), "{}", swagger.text);
    let invalid: Vec<(Method, String, String)> = vec![
        (Method::PUT, format!("{base}/endpoints"), "{".into()),
        (Method::PUT, format!("{base}/endpoints"), json!({"swagger": "2.0"}).to_string()),
        (Method::PUT, format!("{base}/clients"), clients("shop", "1", &[]).to_string()),
        (Method::PUT, format!("{base}/external/a%20b/swagger"), openapi("x").to_string()),
        (Method::PUT, "/api/v1/services/billing/versions/1+2/endpoints".into(), openapi("x").to_string()),
        (Method::PUT, "/api/v1/services/bad%00name/versions/1/endpoints".into(), openapi("x").to_string()),
        (Method::PUT, "/api/v1/services/billing/environments/a%20b/deployment".into(), "{}".into()),
        (Method::PUT, "/api/v1/services/billing/environments/test/deployment".into(), "{}".into()),
        // The version was never published.
        (Method::PUT, "/api/v1/services/billing/environments/test/deployment".into(), json!({"version": "7"}).to_string()),
        (Method::POST, format!("{base}/verifications"), json!({"environment": "test"}).to_string()),
        (
            Method::POST,
            format!("{base}/verifications"),
            json!({"environment": "test", "outcome": "pass", "findings": [{"check": "other", "status": "pass", "message": ""}]}).to_string(),
        ),
    ];
    for (method, path, body) in invalid {
        let reply = app.send(method, &path, Some(&token), body).await;
        assert_eq!(
            reply.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}: {}",
            reply.text
        );
        assert_eq!(reply.json()["error"], "invalid");
    }
    let large = "x".repeat(2000);
    let reply = app
        .send(
            Method::PUT,
            &format!("{base}/endpoints"),
            Some(&token),
            large.clone(),
        )
        .await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    // Without a token the body is not even read.
    let reply = app
        .send(Method::PUT, &format!("{base}/endpoints"), None, large)
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let broken = Body::from_stream(futures_stream_error());
    let reply = app
        .send(
            Method::PUT,
            &format!("{base}/endpoints"),
            Some(&token),
            broken,
        )
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    for path in [
        "/api/v1/services/billing/consumers",
        "/api/v1/services/billing/endpoints/resolve",
        "/api/v1/services/billing/consumers?environment=a%20b",
        "/api/v1/services/a%20b/versions",
    ] {
        assert_eq!(
            app.get(path).await.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{path}"
        );
    }
    // Nothing was written: the registered service is the only one and has no version.
    let services = app.get("/api/v1/services").await.json();
    assert_eq!(
        services["services"].as_array().unwrap().len(),
        1,
        "{services}"
    );
    assert_eq!(
        app.get("/api/v1/services/billing/versions").await.json(),
        json!({"versions": []})
    );
}

/// A body that fails while it is received.
fn futures_stream_error() -> impl futures_core::Stream<Item = Result<Vec<u8>, std::io::Error>> {
    struct Failing(bool);
    impl futures_core::Stream for Failing {
        type Item = Result<Vec<u8>, std::io::Error>;
        fn poll_next(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Self::Item>> {
            let first = !self.0;
            self.0 = true;
            std::task::Poll::Ready(first.then(|| Err(std::io::Error::other("connection lost"))))
        }
    }
    Failing(false)
}

// covers: REQ-157, REQ-158, REQ-159, REQ-160
#[tokio::test]
async fn api_versions_are_labelled_and_a_republication_replaces_the_definition() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing", "orders"]).await;
    let document = |paths: &[&str]| {
        let paths: serde_json::Map<String, Value> = paths
            .iter()
            .map(|path| ((*path).to_owned(), json!({"get": {}})))
            .collect();
        json!({"openapi": "3.0.3", "info": {"title": "o", "version": "1"}, "paths": paths})
    };
    let endpoints = "/api/v1/services/orders/versions/1/endpoints";
    let first = document(&["/v1/orders", "/api/v2/orders", "/health"]);
    let reply = app.put(endpoints, &token, &first).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    app.deploy(&token, "orders", "prod", "1").await;

    let listed = async |query: &str| {
        let reply = app.get(&format!("/api/v1/endpoints{query}")).await.json();
        let rows = reply["endpoints"].as_array().unwrap().clone();
        rows.iter()
            .map(|row| (row["path"].clone(), row["apiVersion"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        listed("").await,
        [
            (json!("/api/v2/orders"), json!("v2")),
            (json!("/health"), Value::Null),
            (json!("/v1/orders"), json!("v1")),
        ]
    );
    assert_eq!(
        listed("?apiVersion=v2&method=GET").await,
        [(json!("/api/v2/orders"), json!("v2"))]
    );
    assert_eq!(
        listed("?apiVersion=unversioned").await,
        [(json!("/health"), Value::Null)]
    );
    let refused = app.get("/api/v1/endpoints?apiVersion=two").await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);

    let mut calls = clients("billing", "1", &["orders"]);
    calls["calls"][0]["path"] = json!("/v1/orders");
    let path = "/api/v1/services/billing/versions/1/clients";
    let reply = app.put(path, &token, &calls).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    assert_eq!(app.get(path).await.json()["calls"][0]["apiVersion"], "v1");

    // The same version again, without /v1: replaced as a whole, still deployed.
    let second = document(&["/api/v2/orders"]);
    let reply = app.put(endpoints, &token, &second).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let resolve = "/api/v1/services/orders/endpoints/resolve?environment=prod";
    let resolved = app.get(resolve).await.json();
    assert_eq!(
        (&resolved["source"], &resolved["definition"]),
        (&json!("deployed"), &second)
    );
}

// covers: REQ-021, REQ-022
#[tokio::test]
async fn resolution_prefers_the_deployed_version_then_the_latest() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["orders"]).await;
    let path = "/api/v1/services/orders/endpoints/resolve?environment=prod";
    assert_eq!(app.get(path).await.status, StatusCode::NOT_FOUND);
    app.publish_endpoints(&token, "orders", "1").await;
    app.publish_endpoints(&token, "orders", "2").await;
    let latest = app.get(path).await.json();
    assert_eq!(
        (&latest["version"], &latest["source"]),
        (&json!("2"), &json!("latest"))
    );
    assert_eq!(latest["definition"], openapi("2"));
    app.deploy(&token, "orders", "prod", "1").await;
    let deployed = app.get(path).await.json();
    assert_eq!(
        (&deployed["version"], &deployed["source"]),
        (&json!("1"), &json!("deployed"))
    );
    assert_eq!(deployed["definition"], openapi("1"));
    // A deployed version without endpoints is not silently replaced by another one.
    app.publish_clients(&token, "orders", "3", &[]).await;
    app.deploy(&token, "orders", "prod", "3").await;
    let missing = app.get(path).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert!(
        missing.text.contains("deployed to prod"),
        "{}",
        missing.text
    );
}

// covers: REQ-020, REQ-022
#[tokio::test]
async fn consumers_are_listed_at_the_version_of_the_environment() {
    let app = App::new().await;
    let (token, _) = app
        .db
        .team("red", &["billing", "shop", "mail", "idle"])
        .await;
    // billing: deployed 1 calls orders, later 2 does too; shop: latest 2 calls orders;
    // mail: the deployed version no longer calls orders; idle: never calls it.
    app.publish_clients(&token, "billing", "1", &["orders"])
        .await;
    app.publish_clients(&token, "billing", "2", &["orders", "x"])
        .await;
    app.deploy(&token, "billing", "prod", "1").await;
    app.publish_clients(&token, "shop", "1", &["x"]).await;
    app.publish_clients(&token, "shop", "2", &["orders"]).await;
    app.publish_clients(&token, "mail", "1", &["x"]).await;
    app.publish_clients(&token, "mail", "2", &["orders"]).await;
    app.deploy(&token, "mail", "prod", "1").await;
    app.publish_clients(&token, "idle", "1", &["x"]).await;
    let reply = app
        .get("/api/v1/services/orders/consumers?environment=prod")
        .await
        .json();
    assert_eq!(reply["environment"], "prod");
    let found: Vec<(&str, &str, &str)> = reply["consumers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["service"].as_str().unwrap(),
                c["version"].as_str().unwrap(),
                c["source"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [("billing", "1", "deployed"), ("shop", "2", "latest")]
    );
    assert_eq!(
        reply["consumers"][0]["definition"],
        clients("billing", "1", &["orders"])
    );
}

// covers: REQ-026
#[tokio::test]
async fn verification_runs_are_stored_with_their_findings() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing"]).await;
    // A build is verified before it is ever published.
    let path = "/api/v1/services/billing/versions/3/verifications";
    let findings = json!([
        {"check": "broken_contract", "status": "fail", "consumer": "billing",
         "provider": "orders", "call": "GET /orders/{id}", "counterpartVersion": "2",
         "message": "response field 'total' was removed"},
        {"check": "broken_contract", "status": "pass", "consumer": "billing",
         "provider": "orders", "call": "GET /orders", "counterpartVersion": "2",
         "message": "matches"},
        {"check": "unannotated_call", "status": "warn", "consumer": "billing",
         "provider": null, "call": null, "counterpartVersion": null, "message": "no name"},
        {"check": "unresolved_call", "status": "warn", "message": "computed URL"},
        {"check": "undeclared_provider", "status": "warn", "message": "who"},
        {"check": "unreachable_broker", "status": "warn", "message": "late"},
        {"check": "provider_not_defined", "status": "warn", "consumer": "billing",
         "provider": "ledger", "message": "no definition"}
    ]);
    let run = json!({"environment": "test", "outcome": "fail", "findings": findings});
    let first = app.post(path, &token, &run).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text);
    let empty = json!({"environment": "prod", "outcome": "pass", "findings": []});
    assert_eq!(
        app.post(path, &token, &empty).await.status,
        StatusCode::CREATED
    );
    let listed = app
        .get("/api/v1/services/billing/verifications")
        .await
        .json();
    let runs = listed["verifications"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["outcome"], "pass");
    assert_eq!(runs[1]["id"], first.json()["id"]);
    assert_eq!(runs[1]["version"], "3");
    assert_eq!(runs[1]["environment"], "test");
    let stored = runs[1]["findings"].as_array().unwrap();
    assert_eq!(stored.len(), 7);
    assert_eq!(stored[0], run["findings"][0]);
    assert_eq!(stored[3]["check"], "unresolved_call");
    assert_eq!(stored[4]["check"], "undeclared_provider");
    assert_eq!(stored[5]["check"], "unreachable_broker");
    // covers: REQ-207
    assert_eq!(stored[6]["check"], "provider_not_defined");
    assert_eq!(stored[6]["status"], "warn");
    assert_eq!(stored[3]["consumer"], Value::Null);
}

#[tokio::test]
async fn a_database_failure_gives_500_without_detail() {
    let app = App::new().await;
    app.db.store.close().await;
    for reply in [
        app.get("/api/v1/services").await,
        app.put(
            "/api/v1/services/a/versions/1/endpoints",
            "t",
            &openapi("x"),
        )
        .await,
    ] {
        assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            reply.json(),
            json!({"error": "internal", "message": "internal error"})
        );
    }
    for path in ["/", "/services/billing"] {
        // A session cookie makes the page ask the database.
        let cookie = [("cookie", "cb_session=cbs_x")];
        let page = app.request(Method::GET, path, &cookie, "").await;
        assert_eq!(page.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(page.text.contains("Internal error"));
        assert!(!page.text.contains("pool"), "{}", page.text);
    }
}
