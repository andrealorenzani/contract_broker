// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The administration API behind the configuration page.

use axum::http::{Method, StatusCode, header};
use contract_broker::{
    model::Role,
    store::{AccountStore, AdminStore},
};
use serde_json::{Value, json};

use crate::support::{App, Browser, Reply, openapi};

/// Every administration route, with a body it accepts and the least role that may call it.
fn routes() -> Vec<(Method, &'static str, Option<Value>, Role)> {
    use Method as M;
    use Role::{Admin, Writer};
    vec![
        (M::GET, "users", None, Admin),
        (
            M::PUT,
            "users/target/role",
            Some(json!({"role": "reader"})),
            Admin,
        ),
        (
            M::PUT,
            "users/target/disabled",
            Some(json!({"disabled": true})),
            Admin,
        ),
        (
            M::PUT,
            "users/target/password",
            Some(json!({"password": "a temporary password"})),
            Admin,
        ),
        (M::GET, "settings", None, Admin),
        (M::GET, "teams", None, Writer),
        (M::POST, "teams", Some(json!({"name": "blue"})), Writer),
        (M::POST, "teams/blue/token", None, Writer),
        (M::DELETE, "teams/blue/token", None, Writer),
        (M::DELETE, "teams/blue", None, Writer),
        (
            M::PUT,
            "services/known/team",
            Some(json!({"team": "owners"})),
            Admin,
        ),
        (M::PUT, "services/known/fault", None, Writer),
        (M::DELETE, "services/known/fault", None, Writer),
        // This broker has no settings file: an allowed change answers 409.
        (
            M::POST,
            "users",
            Some(json!({
                "username": "made-here", "password": "a temporary password", "role": "reader"
            })),
            Admin,
        ),
        (M::PUT, "settings/running", Some(json!({})), Admin),
        (M::GET, "certificates", None, Admin),
        (
            M::POST,
            "certificates",
            Some(json!({"names": ["m.example"]})),
            Admin,
        ),
        (
            M::POST,
            "certificates/upload",
            Some(json!({"certificate": "x", "key": "y"})),
            Admin,
        ),
        (M::POST, "certificates/renew", Some(json!({})), Admin),
        (M::GET, "certificates/authority", None, Admin),
        (M::POST, "certificates/reload", Some(json!({})), Admin),
        (M::PUT, "settings/startup", Some(json!({})), Admin),
        (M::GET, "settings/retention", None, Admin),
        (
            M::PUT,
            "services/imported/versions/1/import",
            Some(json!({"format": "json", "document": "{\"openapi\":\"3.0.3\",\"paths\":{}}"})),
            Writer,
        ),
        (
            M::PUT,
            "settings/retention",
            Some(json!({"enabled": false, "runMonths": 6, "runLimit": 200, "historyMonths": 6})),
            Admin,
        ),
        (
            M::PUT,
            "settings/database",
            Some(json!({"host": "h", "port": 1, "name": "n", "user": "u", "password": ""})),
            Admin,
        ),
    ]
}

async fn call(
    app: &App,
    browser: &Browser,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Reply {
    let path = format!("/api/v1/admin/{path}");
    app.browse(browser, method, &path, body).await
}

async fn ok(app: &App, browser: &Browser, method: Method, path: &str, body: Option<Value>) {
    let reply = call(app, browser, method, path, body).await;
    assert!(reply.status.is_success(), "{path}: {}", reply.text);
}

/// Status of a registration made with a team token.
async fn register(app: &App, token: &str, service: &str) -> StatusCode {
    let path = format!("/api/v1/services/{service}/registration");
    app.put(&path, token, &json!({})).await.status
}

/// Status of a publication made with a team token.
async fn publish(app: &App, token: &str, service: &str) -> StatusCode {
    let path = format!("/api/v1/services/{service}/versions/1/endpoints");
    app.put(&path, token, &openapi("x")).await.status
}

// covers: REQ-035, REQ-036, REQ-040, REQ-078, REQ-081, REQ-082
#[tokio::test]
async fn every_role_is_held_to_its_rights() {
    let app = App::new().await;
    app.account("target", Role::Untrusted).await;
    let (token, _) = app.db.team("owners", &["known"]).await;
    app.publish_endpoints(&token, "known", "1").await;
    let allowed_to_writer = |least: Role| least == Role::Writer;
    for (name, role) in [
        ("untrusted1", Role::Untrusted),
        ("reader1", Role::Reader),
        ("writer1", Role::Writer),
        ("admin1", Role::Admin),
    ] {
        let browser = app.signed_in(name, role).await;
        for (method, path, body, least) in routes() {
            let allowed = role == Role::Admin || (role == Role::Writer && allowed_to_writer(least));
            // The writer removes its team at the end; the administrator needs another name.
            let path = if role == Role::Admin {
                path.replace("blue", "green")
            } else {
                path.to_owned()
            };
            let body = body.map(|body| {
                if role == Role::Admin && body == json!({"name": "blue"}) {
                    json!({"name": "green"})
                } else {
                    body
                }
            });
            let reply = call(&app, &browser, method.clone(), &path, body).await;
            if allowed {
                assert!(
                    reply.status.is_success()
                        || ((path.starts_with("settings") || path.starts_with("certificates"))
                            && reply.status == StatusCode::CONFLICT),
                    "{role} {method} {path}: {}",
                    reply.text
                );
                assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
            } else {
                assert_eq!(
                    reply.status,
                    StatusCode::FORBIDDEN,
                    "{role} {method} {path}"
                );
                assert_eq!(reply.json()["error"], "forbidden", "{role} {method} {path}");
            }
        }
    }
}

// covers: REQ-040
#[tokio::test]
async fn writes_are_refused_without_session_or_proof_of_origin() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    app.account("target", Role::Untrusted).await;
    app.db.team("red", &["billing"]).await;
    let forged = Browser {
        cookie: admin.cookie.clone(),
        csrf: "forged".into(),
    };
    let (token, _) = app.db.team("blue", &[]).await;
    for (method, path, body, _) in routes() {
        let full = format!("/api/v1/admin/{path}");
        let text = body.as_ref().map_or_else(String::new, Value::to_string);
        // Neither nothing nor a team token is a session.
        let bearer = format!("Bearer {token}");
        for headers in [&[][..], &[("authorization", bearer.as_str())]] {
            let reply = app
                .request(method.clone(), &full, headers, text.clone())
                .await;
            assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {path}");
            assert_eq!(reply.json()["error"], "unauthenticated");
        }
        if method == Method::GET {
            continue;
        }
        let reply = call(&app, &forged, method.clone(), path, body.clone()).await;
        assert_eq!(reply.json()["error"], "csrf_failed", "{method} {path}");
        for headers in [
            &[("cookie", admin.cookie.as_str())][..],
            &[
                ("cookie", admin.cookie.as_str()),
                ("content-type", "application/json"),
            ],
            &[
                ("cookie", admin.cookie.as_str()),
                ("content-type", "application/json"),
                ("x-csrf-token", admin.csrf.as_str()),
                ("host", "broker.example"),
                ("origin", "https://evil.example"),
            ],
        ] {
            let reply = app
                .request(method.clone(), &full, headers, text.clone())
                .await;
            assert_eq!(reply.status, StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(reply.json()["error"], "csrf_failed", "{method} {path}");
        }
    }
    // Nothing changed.
    let teams = app.db.store.teams().await.unwrap();
    assert_eq!(teams.len(), 2);
    assert!(
        teams
            .iter()
            .all(|team| !team.removed && team.token.is_some())
    );
    let users = app.db.store.users().await.unwrap();
    assert!(users.iter().all(|user| !user.disabled));
    assert_eq!(users[1].role, Role::Untrusted);
}

// covers: REQ-030, REQ-031, REQ-039, REQ-081
#[tokio::test]
async fn a_writer_manages_teams_and_the_one_write_token() {
    let app = App::new().await;
    let writer = app.signed_in("writer", Role::Writer).await;
    let create = Some(json!({"name": "red"}));
    let reply = call(&app, &writer, Method::POST, "teams", create.clone()).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    let again = call(&app, &writer, Method::POST, "teams", create.clone()).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{}", again.text);
    let issued = call(&app, &writer, Method::POST, "teams/red/token", None).await;
    assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text);
    assert_eq!(issued.headers[header::CACHE_CONTROL], "no-store");
    let first = issued.json()["token"].as_str().unwrap().to_owned();
    assert!(first.starts_with("cbt_"));
    // The token identifies the team: the services it registers are the team's.
    assert_eq!(
        publish(&app, &first, "billing").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(register(&app, &first, "billing").await, StatusCode::CREATED);
    app.db.team("blue", &["shop"]).await;
    assert_eq!(
        publish(&app, &first, "billing").await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(publish(&app, &first, "shop").await, StatusCode::FORBIDDEN);

    // The token is shown once: no listing ever holds it.
    let listing = call(&app, &writer, Method::GET, "teams", None).await;
    assert!(!listing.text.contains("cbt_"), "{}", listing.text);
    let team = &listing.json()["teams"][1];
    assert_eq!(team["name"], "red");
    assert_eq!(team["removed"], false);
    assert_eq!(team["services"], json!(["billing"]));
    assert_eq!(team["token"]["id"], issued.json()["id"]);
    assert!(team["token"]["created_at"].is_string());

    // A new token replaces the old one at once.
    let replaced = call(&app, &writer, Method::POST, "teams/red/token", None).await;
    let second = replaced.json()["token"].as_str().unwrap().to_owned();
    assert_eq!(
        publish(&app, &first, "billing").await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        publish(&app, &second, "billing").await,
        StatusCode::NO_CONTENT
    );
    let active = app.db.store.tokens().await.unwrap();
    let live = |team: &str| {
        let active = active.iter().filter(|t| t.revoked_at.is_none());
        active.filter(|t| t.team == team).count()
    };
    assert_eq!((live("red"), live("blue")), (1, 1));

    ok(&app, &writer, Method::DELETE, "teams/red/token", None).await;
    assert_eq!(
        publish(&app, &second, "billing").await,
        StatusCode::UNAUTHORIZED
    );
    let none = call(&app, &writer, Method::DELETE, "teams/red/token", None).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND, "{}", none.text);

    // Removing a team ends its token and deletes its services; the name stays reserved.
    let third = call(&app, &writer, Method::POST, "teams/red/token", None).await;
    let third = third.json()["token"].as_str().unwrap().to_owned();
    ok(&app, &writer, Method::DELETE, "teams/red", None).await;
    assert_eq!(
        publish(&app, &third, "billing").await,
        StatusCode::UNAUTHORIZED
    );
    let listing = call(&app, &writer, Method::GET, "teams", None).await;
    assert_eq!(
        listing.json()["teams"][1],
        json!({"name": "red", "removed": true, "services": [], "token": null})
    );
    let services = app.get("/api/v1/services").await.json();
    assert_eq!(
        services["services"].as_array().unwrap().len(),
        1,
        "{services}"
    );
    let reserved = call(&app, &writer, Method::POST, "teams", create).await;
    assert_eq!(reserved.status, StatusCode::CONFLICT);
    for (method, path) in [
        (Method::POST, "teams/red/token"),
        (Method::DELETE, "teams/red/token"),
        (Method::DELETE, "teams/red"),
        (Method::DELETE, "teams/nobody"),
    ] {
        let reply = call(&app, &writer, method.clone(), path, None).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{method} {path}");
        assert_eq!(reply.json()["error"], "not_found");
    }
    for (method, path, body) in [
        (Method::POST, "teams", Some(json!({"name": "no spaces"}))),
        (Method::DELETE, "teams/%20", None),
    ] {
        let reply = call(&app, &writer, method, path, body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
    }
}

// covers: REQ-035, REQ-039
#[tokio::test]
async fn an_administrator_manages_users_and_reads_the_settings() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let ada = app.signed_in("ada", Role::Untrusted).await;
    let listing = call(&app, &admin, Method::GET, "users", None).await;
    assert!(!listing.text.contains("argon2"), "{}", listing.text);
    let users = listing.json();
    assert_eq!(users["users"][0]["username"], "ada");
    assert_eq!(users["users"][0]["role"], "untrusted");
    assert_eq!(users["users"][0]["disabled"], false);
    assert_eq!(users["users"][0]["must_change_password"], false);

    // A new role and a disabling take effect on the next request of a signed-in user.
    let page = async || app.browse(&ada, Method::GET, "/", None).await.status;
    assert_eq!(page().await, StatusCode::FORBIDDEN);
    for (role, teams) in [
        ("reader", StatusCode::FORBIDDEN),
        ("writer", StatusCode::OK),
        ("untrusted", StatusCode::FORBIDDEN),
    ] {
        let body = Some(json!({"role": role}));
        ok(&app, &admin, Method::PUT, "users/ada/role", body).await;
        let reply = call(&app, &ada, Method::GET, "teams", None).await;
        assert_eq!(reply.status, teams, "{role}");
    }
    let off = Some(json!({"disabled": true}));
    ok(&app, &admin, Method::PUT, "users/ada/disabled", off).await;
    assert_eq!(page().await, StatusCode::SEE_OTHER);
    let on = Some(json!({"disabled": false}));
    ok(&app, &admin, Method::PUT, "users/ada/disabled", on).await;
    // The old session stays ended.
    assert_eq!(page().await, StatusCode::SEE_OTHER);

    for (path, body, status) in [
        ("users/nobody/role", json!({"role": "reader"}), 404),
        ("users/nobody/disabled", json!({"disabled": true}), 404),
        (
            "users/nobody/password",
            json!({"password": "a temporary password"}),
            404,
        ),
        ("users/ada/role", json!({"role": "root"}), 422),
        ("users/a%20b/role", json!({"role": "reader"}), 422),
        ("users/ada/disabled", json!({}), 422),
        (
            "users/ada/role",
            json!({"role": "x".repeat(17 * 1024)}),
            413,
        ),
    ] {
        let reply = call(&app, &admin, Method::PUT, path, Some(body)).await;
        assert_eq!(reply.status.as_u16(), status, "{path}: {}", reply.text);
    }

    let settings = call(&app, &admin, Method::GET, "settings", None).await;
    let shown = &settings.json()["settings"];
    assert_eq!(shown["listen"], "127.0.0.1:8080");
    assert_eq!(shown["transport"], "plain");
    assert_eq!(shown["database_host"], "db.internal");
    assert_eq!(shown["database_name"], "contracts");
    for secret in ["password", "token", "postgres://"] {
        assert!(!settings.text.contains(secret), "{}", settings.text);
    }
}
