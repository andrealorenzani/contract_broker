// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Outage declarations, the two histories, and the choice of the engine over HTTP and from the
//! command line.

use std::{path::Path, time::Duration};

use axum::{
    body::Body,
    http::{Method, StatusCode},
};
use clap::Parser;
use contract_broker::{
    api::{self, AppState, SETUP_HEADER},
    app,
    config::{Cli, Command, DEFAULT_BODY_LIMIT, ServeArgs},
    control::Control,
    launcher::Opener,
    model::Role,
    settings::{Context, load},
    store::{MapStore, backend::Backend, postgres::PgStore},
};
use serde_json::{Value, json};

use crate::support::{App, Browser, TempDir, pool_settings};

fn calls(service: &str, to: &[(&str, &str, Option<&str>)]) -> Value {
    let calls: Vec<Value> = to
        .iter()
        .enumerate()
        .map(|(n, (provider, path, severity))| {
            let mut call = json!({"id": format!("c{n}"), "method": "GET", "path": path,
                                  "provider": provider});
            if let Some(severity) = severity {
                call["severity"] = json!(severity);
            }
            call
        })
        .collect();
    json!({"schemaVersion": 1, "service": service, "version": "1", "calls": calls})
}

/// `web` calls `engine`, `engine` calls `pay`.
async fn world(app: &App) -> (String, String) {
    let (red, _) = app.db.team("red", &["engine", "ghost"]).await;
    let (blue, _) = app.db.team("blue", &["web", "pay"]).await;
    for (token, service, to) in [
        (
            &blue,
            "web",
            vec![
                ("Booking", "/rooms/{id}", Some("CRITICAL")),
                ("engine", "/ping", Some("WARNING")),
            ],
        ),
        (&red, "engine", vec![("pay", "/charges", None)]),
    ] {
        let path = format!("/api/v1/services/{service}/versions/1/clients");
        let reply = app.put(&path, token, &calls(service, &to)).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }
    let alias = app
        .put(
            "/api/v1/services/engine/alias",
            &red,
            &json!({"alias": "Booking"}),
        )
        .await;
    assert_eq!(alias.status, StatusCode::NO_CONTENT, "{}", alias.text);
    app.publish_endpoints(&blue, "pay", "1").await;
    (red, blue)
}

// covers: REQ-065, REQ-066, REQ-067, REQ-068
#[tokio::test]
async fn a_service_declares_its_outage_and_learns_who_is_affected() {
    let app = App::new().await;
    let (red, blue) = world(&app).await;
    let path = "/api/v1/services/engine/outage";
    let declare = async |token: Option<&str>, path: &str, body: &str| {
        app.send(Method::POST, path, token, Body::from(body.to_owned()))
            .await
    };
    for (token, path, body, status) in [
        (None, path, "", StatusCode::UNAUTHORIZED),
        (Some(blue.as_str()), path, "", StatusCode::FORBIDDEN),
        (
            Some(red.as_str()),
            "/api/v1/services/never-registered/outage",
            "",
            StatusCode::NOT_FOUND,
        ),
        (
            Some(red.as_str()),
            path,
            "{\"a\":1}",
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            Some(red.as_str()),
            path,
            &"x".repeat(5000),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ] {
        let reply = declare(token, path, body).await;
        assert_eq!(reply.status, status, "{path}: {}", reply.text);
    }
    assert_eq!(app.get("/api/v1/faults").await.json()["faults"], json!([]));

    for body in ["", "{}"] {
        let reply = declare(Some(&red), path, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        assert_eq!(
            reply.json(),
            json!({"affectedComponents": [
                {"name": "pay", "severity": "WARNING", "affectedFunctionality": [
                    {"type": "producer", "endpoint": "GET /charges"}]},
                {"name": "web", "severity": "CRITICAL", "affectedFunctionality": [
                    {"type": "consumer", "endpoint": "GET /ping"},
                    {"type": "consumer", "endpoint": "GET /rooms/{id}"}]},
            ]})
        );
    }
    let faults = app.get("/api/v1/faults").await.json();
    assert_eq!(faults["faults"][0]["setBy"], "team red");

    // A definition that says nothing about severity counts as HIGH.
    let reply = declare(Some(&blue), "/api/v1/services/pay/outage", "").await;
    assert_eq!(
        reply.json()["affectedComponents"][0]["severity"],
        "HIGH",
        "{}",
        reply.text
    );
    let bad = calls("web", &[("pay", "/x", Some("LOW"))]);
    let refused = app
        .put("/api/v1/services/web/versions/1/clients", &blue, &bad)
        .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Calls recorded before severities were kept are rebuilt at the next start.
    sqlx::query("UPDATE service_calls SET details = NULL, severity = 'HIGH'")
        .execute(app.db.store.pool())
        .await
        .unwrap();
    let again = PgStore::connect(&app.db.url, pool_settings())
        .await
        .unwrap();
    let rebuilt = again.map_data().await.unwrap();
    assert!(rebuilt.calls.iter().all(|call| !call.details.is_empty()));
    again.close().await;
}

// covers: REQ-069, REQ-070, REQ-056, REQ-058
#[tokio::test]
async fn the_histories_are_read_only_paged_and_shown_to_readers() {
    let app = App::new().await;
    let (red, blue) = world(&app).await;
    let writer: Browser = app.signed_in("ada", Role::Writer).await;
    app.post("/api/v1/services/engine/outage", &red, &json!({}))
        .await;
    let fault = "/api/v1/admin/services/engine/fault";
    let cleared = app.browse(&writer, Method::DELETE, fault, None).await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT, "{}", cleared.text);
    app.put("/api/v1/services/engine/fault", &red, &json!({}))
        .await;
    let run = json!({"environment": "prod", "outcome": "fail", "findings": [
        {"check": "broken_contract", "status": "fail", "consumer": "web",
         "provider": "<engine>", "message": "the field is gone"}]});
    for _ in 0..2 {
        let reply = app
            .post("/api/v1/services/web/versions/1/verifications", &blue, &run)
            .await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    }

    let outages = app.get("/api/v1/history/outages").await;
    let entries = outages.json()["outages"].as_array().unwrap().clone();
    let seen: Vec<_> = entries
        .iter()
        .map(|e| {
            (
                e["kind"].as_str().unwrap(),
                e["actorType"].as_str().unwrap(),
                e["actor"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("set", "team", "red"),
            ("clear", "account", "ada"),
            ("outage", "team", "red")
        ]
    );
    assert_eq!(entries[2]["severity"], "CRITICAL");
    assert_eq!(entries[2]["affected"][1]["name"], "web");
    let id = entries[0]["id"].as_str().unwrap();
    let older = app
        .get(&format!(
            "/api/v1/history/outages?service=engine&limit=1&before={id}"
        ))
        .await
        .json();
    assert_eq!(older["outages"].as_array().unwrap().len(), 1);
    assert_eq!(older["outages"][0]["kind"], "clear");

    let broken = app.get("/api/v1/history/broken-contracts?limit=1").await;
    let first = &broken.json()["brokenContracts"][0];
    assert_eq!(first["service"], "web");
    assert_eq!(first["findings"][0]["message"], "the field is gone");
    let next = app
        .get(&format!(
            "/api/v1/history/broken-contracts?limit=9000&before={}",
            first["id"]
        ))
        .await
        .json();
    assert_eq!(next["brokenContracts"].as_array().unwrap().len(), 1);
    for bad in [
        "outages?before=nope",
        "outages?service=a%20b",
        "outages?limit=many",
        "broken-contracts?before=x",
    ] {
        let reply = app.get(&format!("/api/v1/history/{bad}")).await;
        assert!(reply.status.is_client_error(), "{bad}: {}", reply.text);
    }
    // Nothing changes or removes an entry.
    for method in [Method::PUT, Method::PATCH, Method::DELETE, Method::POST] {
        for path in [
            "/api/v1/history/outages",
            "/api/v1/history/broken-contracts",
        ] {
            let reply = app
                .browse(&writer, method.clone(), path, Some(json!({})))
                .await;
            assert_eq!(
                reply.status,
                StatusCode::METHOD_NOT_ALLOWED,
                "{method} {path}"
            );
        }
    }

    let mut page = app
        .browse(&writer, Method::GET, "/history/outages", None)
        .await;
    assert_eq!(page.status, StatusCode::OK);
    let broken = app
        .browse(&writer, Method::GET, "/history/broken", None)
        .await;
    assert_eq!(broken.status, StatusCode::OK);
    page.text.push_str(&broken.text);
    for text in [
        "outage declared",
        "mark cleared",
        "marked faulty",
        "account ada",
        "web (CRITICAL)",
        "the field is gone",
        "&#60;engine&#62;",
    ] {
        assert!(page.text.contains(text), "{text}: {}", page.text);
    }
    assert!(!page.text.contains("<form"));
    let anonymous = app.get("/history/outages").await;
    assert_eq!(anonymous.headers["location"], "/login");
}

async fn command(args: &[&str], settings: &Path, input: &str) -> Result<String, String> {
    let cli = Cli::try_parse_from([&["contract_broker"][..], args].concat()).unwrap();
    let flags = match &cli.command {
        Some(Command::Serve(args)) => args.clone(),
        _ => ServeArgs::default(),
    };
    let context = Context {
        database_allow_unencrypted: false,
        path: Some(settings.to_owned()),
        flags,
        ..Context::default()
    };
    let mut out = Vec::new();
    app::run_with(
        cli.command,
        context,
        &Silent,
        async {},
        &mut input.as_bytes(),
        &mut out,
    )
    .await
    .map_err(|error| error.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

struct Silent;

impl Opener for Silent {
    fn open(&self, _: &str) -> std::io::Result<()> {
        Ok(())
    }
}

// covers: REQ-050, REQ-062, REQ-063, REQ-064
#[tokio::test]
async fn the_command_line_chooses_the_engine() {
    let folder = TempDir::new("engines");
    let file = folder.path().join("settings.toml");
    let data = folder.path().join("broker.db");
    let data_text = data.display().to_string();
    let set = ["config", "database", "set", "--engine"];
    let sqlite = [&set[..], &["sqlite", "--file", &data_text]].concat();
    command(&sqlite, &file, "").await.unwrap();
    let tested = command(&["config", "database", "test"], &file, "").await;
    assert!(tested.unwrap().contains("answers"));
    command(&["admin", "team", "add", "red"], &file, "")
        .await
        .unwrap();
    assert!(data.exists(), "the database is created");
    let shown = command(&["config", "show"], &file, "").await.unwrap();
    assert!(shown.contains("\"engine\": \"sqlite\""), "{shown}");

    let refused = [&set[..], &["dynamodb", "--name", "b"]].concat();
    assert!(
        command(&refused, &file, "")
            .await
            .unwrap_err()
            .contains("region")
    );
    let mysql = [
        &set[..],
        &["mysql", "--host", "h", "--name", "b", "--user", "u"],
    ]
    .concat();
    command(&mysql, &file, "secret-pw\n").await.unwrap();
    assert_eq!(load(&file).unwrap().database.unwrap().password, "secret-pw");

    command(&[&set[..], &["memory"]].concat(), &file, "")
        .await
        .unwrap();
    let error = command(&["admin", "token", "list"], &file, "").await;
    assert!(error.unwrap_err().contains("memory"));
    // Without a certificate the broker does not start.
    let error = command(&["serve", "--listen", "127.0.0.1:0"], &file, "")
        .await
        .unwrap_err();
    assert!(error.contains("contract_broker certificate"), "{error}");
    // A listener that others can reach refuses the memory store.
    let (certificate, key) = crate::support::tls_pair(folder.path());
    let (certificate, key) = (certificate.to_str().unwrap(), key.to_str().unwrap());
    let pair = ["--tls-cert", certificate, "--tls-key", key];
    let error = command(
        &[&["serve", "--listen", "0.0.0.0:0"][..], &pair].concat(),
        &file,
        "",
    )
    .await
    .unwrap_err();
    assert!(error.contains("loopback"), "{error}");
    command(
        &[&["serve", "--listen", "127.0.0.1:0"][..], &pair].concat(),
        &file,
        "",
    )
    .await
    .unwrap();
}

// covers: REQ-047, REQ-062, REQ-063, REQ-064
#[tokio::test]
async fn the_set_up_connects_the_chosen_engine() {
    let folder = TempDir::new("setup-engines");
    let file = folder.path().join("settings.toml");
    let start = |address: &str| {
        let backend = Backend::disconnected("no database is configured");
        let context = Context {
            database_allow_unencrypted: false,
            path: Some(file.clone()),
            ..Context::default()
        };
        let control = Control::new(context, backend.clone(), pool_settings(), Some("cbl_t"))
            .listening_on(address.parse().unwrap());
        let state = AppState {
            control: Some(std::sync::Arc::new(control)),
            ..AppState::new(backend, DEFAULT_BODY_LIMIT)
        };
        api::router(state, Duration::from_secs(30))
    };
    let send = async |router: &axum::Router, method: Method, path: &str, body: Value| {
        use tower::ServiceExt;
        let request = axum::http::Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("host", "localhost:8080")
            .header(SETUP_HEADER, "cbl_t")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    };
    let save = "/api/v1/setup/database";
    let memory = json!({"engine": "memory"});

    let shared = start("0.0.0.0:8443");
    let (status, text) = send(&shared, Method::PUT, save, memory.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{text}");
    assert!(text.contains("loopback"), "{text}");
    let (_, page) = send(&shared, Method::GET, "/setup", json!(null)).await;
    assert!(!page.contains("memory (no database server)"));
    let secret = json!({"engine": "dynamodb", "region": "eu-west-1", "name": "b",
                        "secret_access_key": "k"});
    let (status, _) = send(&shared, Method::PUT, save, secret).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!file.exists());

    for fields in [
        json!({"engine": "sqlite", "file": folder.path().join("b.db")}),
        memory,
    ] {
        let local = start("127.0.0.1:8080");
        let (status, text) = send(&local, Method::PUT, save, fields.clone()).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{fields}: {text}");
        let (status, _) = send(&local, Method::GET, "/api/v1/services", json!(null)).await;
        assert_eq!(status, StatusCode::OK);
        let engine = load(&file).unwrap().database.unwrap().engine;
        assert_eq!(engine.as_str(), fields["engine"]);
    }
}
