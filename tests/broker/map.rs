// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Aliases, the map, faulty services and the MCP endpoint.

use axum::{
    body::Body,
    http::{Method, StatusCode, header},
};
use contract_broker::{
    model::{Role, ServiceName},
    store::{MapStore, postgres::PgStore},
};
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection, migrate::Migrator};

use crate::support::{App, Db, Reply, TempDir, pool_settings};

async fn alias(app: &App, token: &str, service: &str, alias: Value) -> Reply {
    let path = format!("/api/v1/services/{service}/alias");
    app.put(&path, token, &json!({ "alias": alias })).await
}

async fn fault(app: &App, method: Method, token: Option<&str>, service: &str) -> Reply {
    let path = format!("/api/v1/services/{service}/fault");
    app.send(method, &path, token, Body::empty()).await
}

/// `web` calls `booking` by its alias, `booking` calls `pay`.
async fn world() -> (App, String) {
    let app = App::new().await;
    let (token, _) = app
        .db
        .team("red", &["booking", "web", "pay", "other"])
        .await;
    app.publish_endpoints(&token, "booking", "1").await;
    app.publish_endpoints(&token, "pay", "1").await;
    let reply = alias(&app, &token, "booking", json!("BookingEngine")).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    app.publish_clients(&token, "web", "1", &["BookingEngine", "nobody"])
        .await;
    app.publish_clients(&token, "booking", "1", &["pay"]).await;
    (app, token)
}

// covers: REQ-053, REQ-054
#[tokio::test]
async fn an_alias_is_unique_among_names_and_aliases_and_names_the_service() {
    let (app, token) = world().await;
    for taken in ["BookingEngine", "booking"] {
        let reply = alias(&app, &token, "pay", json!(taken)).await;
        assert_eq!(
            reply.status,
            StatusCode::CONFLICT,
            "{taken}: {}",
            reply.text
        );
    }
    // A service cannot take as its name the alias of another.
    let (other, _) = app.db.team("blue", &[]).await;
    let path = "/api/v1/services/BookingEngine/registration";
    let reply = app.put(path, &other, &json!({})).await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.text);
    // Consumers are found, and the definition resolved, by name or alias.
    for name in ["booking", "BookingEngine"] {
        let consumers = app
            .get(&format!(
                "/api/v1/services/{name}/consumers?environment=test"
            ))
            .await;
        assert!(
            consumers.text.contains("\"web\""),
            "{name}: {}",
            consumers.text
        );
        let path = format!("/api/v1/services/{name}/endpoints/resolve?environment=test");
        let resolved = app.get(&path).await;
        assert_eq!(resolved.status, StatusCode::OK, "{name}: {}", resolved.text);
        assert_eq!(resolved.json()["service"], "booking");
    }
    // The token, a body without the field and a bad name are refused.
    let path = "/api/v1/services/booking/alias";
    let bare = app.send(Method::PUT, path, None, r#"{"alias":null}"#).await;
    assert_eq!(bare.status, StatusCode::UNAUTHORIZED);
    for body in [json!({}), json!({"alias": "a b"})] {
        let reply = app.put(path, &token, &body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    // Removing the alias frees it.
    assert!(
        alias(&app, &token, "booking", Value::Null)
            .await
            .status
            .is_success()
    );
    assert!(
        alias(&app, &token, "pay", json!("BookingEngine"))
            .await
            .status
            .is_success()
    );
}

fn lines(map: &Value) -> Vec<String> {
    map["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{}>{}",
                c["caller"].as_str().unwrap(),
                c["callee"].as_str().unwrap()
            )
        })
        .collect()
}

fn notifications(value: &Value) -> Vec<String> {
    value["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            let text = |key: &str| n[key].as_str().unwrap().to_owned();
            format!("{} {} {}", text("service"), text("level"), text("fault"))
        })
        .collect()
}

// covers: REQ-054, REQ-055, REQ-056, REQ-057, REQ-058
#[tokio::test]
async fn faults_are_set_by_token_or_account_kept_and_notified_to_neighbours() {
    let (app, token) = world().await;
    let map = app.get("/api/v1/map").await.json();
    assert_eq!(lines(&map), ["booking>pay", "web>booking"]);
    assert!(map.to_string().contains("BookingEngine"));
    assert!(notifications(&map).is_empty());

    // Without a token, with a token of other services, for an unknown service: refused.
    let (stranger, _) = app.db.team("blue", &["elsewhere"]).await;
    let none = fault(&app, Method::PUT, None, "booking").await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
    let wrong = fault(&app, Method::PUT, Some(&stranger), "booking").await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);
    let unknown = fault(&app, Method::PUT, Some(&token), "never-registered").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.text);

    let set = fault(&app, Method::PUT, Some(&token), "booking").await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.text);
    let faults = app.get("/api/v1/faults").await.json();
    assert_eq!(faults["faults"][0]["setBy"], "team red");
    // Said nothing: HIGH, with no description.
    assert_eq!(faults["faults"][0]["severity"], "HIGH");
    assert_eq!(faults["faults"][0]["description"], "");
    assert_eq!(
        notifications(&faults),
        ["pay yellow booking", "web red booking"]
    );
    // The mark is in the database, not in the process.
    let again = PgStore::connect(&app.db.url, pool_settings())
        .await
        .unwrap();
    assert_eq!(again.faults().await.unwrap().len(), 1);
    again.close().await;
    let cleared = fault(&app, Method::DELETE, Some(&token), "booking").await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);
    assert!(notifications(&app.get("/api/v1/faults").await.json()).is_empty());

    // From the page: a writer may, a reader may not.
    let reader = app.signed_in("rita", Role::Reader).await;
    let writer = app.signed_in("will", Role::Writer).await;
    let path = "/api/v1/admin/services/pay/fault";
    let refused = app.browse(&reader, Method::PUT, path, None).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let set = app.browse(&writer, Method::PUT, path, None).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.text);
    let map = app.get("/api/v1/map").await.json();
    assert!(map.to_string().contains("account will"), "{map}");
    assert_eq!(notifications(&map), ["booking red pay"]);
    let cleared = app.browse(&writer, Method::DELETE, path, None).await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);
}

// covers: REQ-169, REQ-170
#[tokio::test]
async fn a_fault_carries_a_description_and_a_severity() {
    let (app, token) = world().await;
    let writer = app.signed_in("will", Role::Writer).await;
    let by_token = "/api/v1/services/booking/fault";
    let by_page = "/api/v1/admin/services/booking/fault";
    let put = async |body: String| {
        app.send(Method::PUT, by_token, Some(&token), Body::from(body))
            .await
    };

    // Refused whole, on both routes: nothing is marked.
    for (body, said) in [
        (json!({"description": "a".repeat(501)}), "500 characters"),
        (json!({"description": "bell\u{7}"}), "control characters"),
        (json!({"severity": "high"}), "WARNING, HIGH or CRITICAL"),
        (json!({"severity": 3}), "invalid fault"),
        (json!({"sevrity": "HIGH"}), "invalid fault"),
        (json!(["text", "HIGH"]), "JSON object"),
    ] {
        let page = app
            .browse(&writer, Method::PUT, by_page, Some(body.clone()))
            .await;
        for reply in [put(body.to_string()).await, page] {
            assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert!(reply.text.contains(said), "{said}: {}", reply.text);
        }
    }
    let large = put(format!("{{\"description\": \"{}\"}}", "a".repeat(9000))).await;
    assert_eq!(large.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(app.db.store.faults().await.unwrap().is_empty());

    // 500 characters are accepted; both are returned by every read.
    let description = "\u{e9}".repeat(500);
    let set = put(json!({"description": description}).to_string()).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.text);
    let faults = app.get("/api/v1/faults").await.json();
    assert_eq!(faults["faults"][0]["description"], description.as_str());
    let body = json!({"description": "disk full\nsince noon", "severity": "WARNING"});
    let set = app.browse(&writer, Method::PUT, by_page, Some(body)).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.text);
    let map = app.get("/api/v1/map").await.json();
    let booking = map["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|service| service["name"] == "booking")
        .unwrap();
    assert_eq!(booking["faulty"]["description"], "disk full\nsince noon");
    assert_eq!(booking["faulty"]["severity"], "WARNING");
    assert_eq!(booking["faulty"]["setBy"], "account will");

    // The tool takes the same fields with the same rules.
    let bearer = format!("Bearer {token}");
    let auth = [(header::AUTHORIZATION.as_str(), bearer.as_str())];
    let long = json!({"service": "booking", "description": "a".repeat(501)});
    let refused = tool(&app, &auth, "set_fault", long).await;
    assert_eq!(refused["isError"], true, "{refused}");
    let said = json!({"service": "booking", "description": "tool", "severity": "CRITICAL"});
    let set = tool(&app, &auth, "set_fault", said).await;
    assert_ne!(set["isError"], true, "{set}");
    let faults = tool(&app, &[], "broker_faults", json!({})).await;
    let found = &faults["structuredContent"]["faults"][0];
    assert_eq!(found["description"], "tool");
    assert_eq!(found["severity"], "CRITICAL");

    // Clearing removes both: a new mark starts again.
    let cleared = app.browse(&writer, Method::DELETE, by_page, None).await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);
    assert_eq!(app.get("/api/v1/faults").await.json()["faults"], json!([]));
    put(String::new()).await;
    let faults = app.get("/api/v1/faults").await.json();
    assert_eq!(faults["faults"][0]["description"], "");
    assert_eq!(faults["faults"][0]["severity"], "HIGH");
}

async fn rpc(app: &App, headers: &[(&str, &str)], method: &str, params: Value) -> Reply {
    let mut all = vec![
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
        ("host", "localhost:8080"),
    ];
    all.extend_from_slice(headers);
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    app.request(Method::POST, "/mcp", &all, body.to_string())
        .await
}

async fn tool(app: &App, headers: &[(&str, &str)], name: &str, arguments: Value) -> Value {
    let params = json!({"name": name, "arguments": arguments});
    let reply = rpc(app, headers, "tools/call", params).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    reply.json()["result"].clone()
}

// covers: REQ-059
#[tokio::test]
async fn mcp_offers_the_map_and_the_faults_with_the_token_rules() {
    let (app, token) = world().await;
    let hello = json!({"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "test", "version": "1"}});
    let reply = rpc(&app, &[], "initialize", hello).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert!(reply.json()["result"]["capabilities"]["tools"].is_object());
    let listed = rpc(&app, &[], "tools/list", json!({})).await.json();
    let mut names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "broker_faults",
            "broker_map",
            "clear_fault",
            "declare_outage",
            "set_fault"
        ]
    );

    let map = tool(&app, &[], "broker_map", json!({})).await;
    assert!(map["structuredContent"]["calls"].is_array(), "{map}");
    let booking = json!({"service": "booking"});
    let refused = tool(&app, &[], "set_fault", booking.clone()).await;
    assert_eq!(refused["isError"], true, "{refused}");
    let bearer = format!("Bearer {token}");
    let auth = [(header::AUTHORIZATION.as_str(), bearer.as_str())];
    let set = tool(&app, &auth, "set_fault", booking.clone()).await;
    assert_ne!(set["isError"], true, "{set}");
    assert!(!set.to_string().contains(&token));
    let faults = tool(&app, &[], "broker_faults", json!({})).await;
    assert_eq!(
        faults["structuredContent"]["faults"][0]["service"],
        "booking"
    );
    tool(&app, &auth, "clear_fault", booking).await;
    assert!(app.db.store.faults().await.unwrap().is_empty());

    // A page of another origin is refused.
    let origin = [("origin", "https://evil.example")];
    let foreign = rpc(&app, &origin, "tools/list", json!({})).await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN, "{}", foreign.text);
}

// covers: REQ-166, REQ-065
#[tokio::test]
async fn mcp_declares_an_outage_as_the_rest_route_does() {
    let (app, token) = world().await;
    let (stranger, _) = app.db.team("stranger", &["lonely"]).await;
    let booking = json!({"service": "booking"});
    let bearer = |token: &str| format!("Bearer {token}");
    for headers in [None, Some(bearer(&stranger))] {
        let auth: Vec<(&str, &str)> = headers
            .iter()
            .map(|value| (header::AUTHORIZATION.as_str(), value.as_str()))
            .collect();
        let refused = tool(&app, &auth, "declare_outage", booking.clone()).await;
        assert_eq!(refused["isError"], true, "{refused}");
    }
    assert!(app.db.store.faults().await.unwrap().is_empty());
    let events = async || {
        let all = app.get("/api/v1/history/outages").await.json();
        all["outages"].as_array().unwrap().len()
    };
    let before = events().await;

    let value = bearer(&token);
    let auth = [(header::AUTHORIZATION.as_str(), value.as_str())];
    let declared = tool(&app, &auth, "declare_outage", booking).await;
    assert_ne!(declared["isError"], true, "{declared}");
    assert!(!declared.to_string().contains(&token));
    assert_eq!(app.db.store.faults().await.unwrap()[0].service, "booking");
    assert_eq!(events().await, before + 1);

    let path = "/api/v1/services/booking/outage";
    let rest = app
        .send(Method::POST, path, Some(&token), Body::empty())
        .await;
    assert_eq!(rest.status, StatusCode::OK, "{}", rest.text);
    assert_eq!(declared["structuredContent"], rest.json());
}

// covers: REQ-053, REQ-054, REQ-055
#[tokio::test]
async fn calls_published_before_the_map_are_filled_in_by_the_migration() {
    let db = Db::new().await;
    let url = format!("{}_old", db.url);
    let name = url.rsplit('/').next().unwrap().to_owned();
    let mut admin = PgConnection::connect(&db.url).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .unwrap();
    admin.close().await.unwrap();
    let folder = TempDir::new("migrations");
    for file in ["0001_init.sql", "0002_accounts.sql"] {
        let source = format!("{}/migrations/postgres/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::copy(source, folder.path().join(file)).unwrap();
    }
    let mut old = PgConnection::connect(&url).await.unwrap();
    Migrator::new(folder.path())
        .await
        .unwrap()
        .run(&mut old)
        .await
        .unwrap();
    for statement in [
        "INSERT INTO services (name) VALUES ('web'), ('pay')",
        r#"INSERT INTO service_versions (service, version, clients, clients_at)
           VALUES ('web', '1', '{"calls":[{"provider":"pay"},{"provider":"pay"},{}]}', now())"#,
    ] {
        sqlx::query(statement).execute(&mut old).await.unwrap();
    }
    old.close().await.unwrap();
    let store = PgStore::connect(&url, pool_settings()).await.unwrap();
    let data = store.map_data().await.unwrap();
    assert_eq!(data.calls.len(), 1);
    assert_eq!(
        (data.calls[0].caller.as_str(), data.calls[0].count),
        ("web", 2)
    );
    let pay = ServiceName::new("pay").unwrap();
    assert_eq!(store.resolve_name(&pay).await.unwrap(), Some(pay));
    store.close().await;
}
