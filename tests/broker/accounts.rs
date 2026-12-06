// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Registration, sign-in, sessions, passwords and the first administrator.

use std::{
    io::Write,
    sync::{Arc, Mutex},
};

use axum::http::{Method, StatusCode, header};
use contract_broker::{
    app as broker,
    model::{Role, Username},
    store::{AccountStore, NewSession, StoreError},
};
use serde_json::{Value, json};
use sqlx::Row;

use crate::support::{App, Browser, Db, PASSWORD, Reply};

const JSON: (&str, &str) = ("content-type", "application/json");

async fn register(app: &App, body: &Value) -> Reply {
    app.request(Method::POST, "/api/v1/accounts", &[JSON], body.to_string())
        .await
}

async fn session(app: &App, browser: &Browser) -> Reply {
    app.browse(browser, Method::GET, "/api/v1/session", None)
        .await
}

async fn change_password(app: &App, browser: &Browser, current: &str, new: &str) -> Reply {
    let body = json!({"current": current, "new": new});
    app.browse(browser, Method::PUT, "/api/v1/session/password", Some(body))
        .await
}

async fn sql(app: &App, statement: &'static str) {
    sqlx::query(statement)
        .execute(app.db.store.pool())
        .await
        .unwrap();
}

fn assert_error(reply: &Reply, status: StatusCode, code: &str) {
    assert_eq!(reply.status, status, "{}", reply.text);
    assert_eq!(reply.json()["error"], code, "{}", reply.text);
}

// covers: REQ-033, REQ-034, REQ-036
#[tokio::test]
async fn anyone_registers_an_untrusted_account_with_a_unique_name() {
    let app = App::new().await;
    let secret = "my own long password";
    let reply = register(&app, &json!({"username": "Ada", "password": secret})).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    assert_eq!(
        reply.json(),
        json!({"username": "ada", "role": "untrusted"})
    );
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    // Only a salted hash is stored.
    let hash: String = sqlx::query("SELECT password_hash FROM users WHERE username = 'ada'")
        .fetch_one(app.db.store.pool())
        .await
        .unwrap()
        .get(0);
    assert!(
        hash.starts_with("$argon2id$") && !hash.contains(secret),
        "{hash}"
    );

    let taken = register(&app, &json!({"username": "ADA", "password": PASSWORD})).await;
    assert_error(&taken, StatusCode::CONFLICT, "conflict");
    // A role cannot be chosen at registration.
    let greedy = json!({"username": "eve", "password": PASSWORD, "role": "admin"});
    assert_eq!(register(&app, &greedy).await.json()["role"], "untrusted");
    for invalid in [
        json!({"username": "ab", "password": PASSWORD}),
        json!({"username": "a b c", "password": PASSWORD}),
        json!({"username": "bob", "password": "elevenchars"}),
        json!({"username": "long.username", "password": "Long.Username"}),
        json!({"username": "bob"}),
        json!("my own long password"),
    ] {
        let reply = register(&app, &invalid).await;
        assert_error(&reply, StatusCode::UNPROCESSABLE_ENTITY, "invalid");
        // A refusal never repeats what was sent.
        assert!(!reply.text.contains(secret), "{}", reply.text);
    }
    let large = json!({"username": "bob", "password": "x".repeat(5000)});
    assert_error(
        &register(&app, &large).await,
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
    );
    // A form of another site cannot register or sign in.
    let body = json!({"username": "mallory", "password": PASSWORD}).to_string();
    for headers in [
        &[("content-type", "text/plain")][..],
        &[],
        &[JSON, ("origin", "https://evil.example"), ("host", "broker")],
    ] {
        for path in ["/api/v1/accounts", "/api/v1/session"] {
            let reply = app.request(Method::POST, path, headers, body.clone()).await;
            assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
        }
    }
    assert_eq!(app.db.store.users().await.unwrap().len(), 2);

    // The new account sees only itself.
    let browser = Browser::of(&app.sign_in("ada", secret).await);
    let own = session(&app, &browser).await.json();
    assert_eq!(own["username"], "ada");
    assert_eq!(own["role"], "untrusted");
    assert_eq!(own["must_change_password"], false);
    for path in ["/api/v1/admin/users", "/api/v1/admin/teams"] {
        let reply = app.browse(&browser, Method::GET, path, None).await;
        assert_error(&reply, StatusCode::FORBIDDEN, "forbidden");
    }
}

// covers: REQ-033, REQ-035, REQ-045
#[tokio::test]
async fn every_refused_sign_in_looks_the_same() {
    let app = App::new().await;
    app.account("ada", Role::Reader).await;
    let off = app.account("off", Role::Reader).await;
    app.db.store.set_disabled(&off, true).await.unwrap();
    let mut answers = Vec::new();
    for (name, password) in [
        ("ada", "a wrong password!"),
        ("nobody", PASSWORD),
        ("off", PASSWORD),
        ("not a name", PASSWORD),
        ("ada", &"x".repeat(2000)),
    ] {
        let reply = app.sign_in(name, password).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "invalid_credentials");
        assert!(!reply.headers.contains_key(header::SET_COOKIE));
        assert!(!reply.headers.contains_key(header::WWW_AUTHENTICATE));
        answers.push(reply.text);
    }
    answers.dedup();
    assert_eq!(answers.len(), 1, "{answers:?}");

    let reply = app.sign_in("ADA", PASSWORD).await;
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with("cb_session=cbs_"), "{cookie}");
    for attribute in ["; Secure", "; HttpOnly", "; SameSite=Strict", "; Path=/"] {
        assert!(cookie.contains(attribute), "{attribute}: {cookie}");
    }
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    assert!(!reply.text.contains("cbs_"), "{}", reply.text);
    // The database holds digests only.
    let browser = Browser::of(&reply);
    let row = sqlx::query("SELECT token_hash, csrf_hash FROM sessions")
        .fetch_one(app.db.store.pool())
        .await
        .unwrap();
    let token = browser.cookie.trim_start_matches("cb_session=");
    assert_eq!(row.get::<Vec<u8>, _>(0), contract_broker::auth::hash(token));
    assert_eq!(
        row.get::<Vec<u8>, _>(1),
        contract_broker::auth::hash(&browser.csrf)
    );
}

// covers: REQ-034, REQ-035
#[tokio::test]
async fn sessions_end_by_sign_out_new_sign_in_and_time() {
    let app = App::new().await;
    let anonymous = app.get("/api/v1/session").await;
    assert_error(&anonymous, StatusCode::UNAUTHORIZED, "unauthenticated");
    let first = app.signed_in("ada", Role::Reader).await;
    let again = session(&app, &first).await;
    assert_eq!(again.json()["csrf_token"], first.csrf.as_str());

    // Signing in again replaces the session the cookie carried.
    let reply = app
        .request(
            Method::POST,
            "/api/v1/session",
            &[JSON, ("cookie", &first.cookie)],
            json!({"username": "ada", "password": PASSWORD}).to_string(),
        )
        .await;
    let second = Browser::of(&reply);
    assert_ne!(first.cookie, second.cookie);
    assert_eq!(session(&app, &first).await.status, StatusCode::UNAUTHORIZED);

    // Signing out needs the CSRF token of the session.
    let stolen = Browser {
        cookie: second.cookie.clone(),
        csrf: first.csrf.clone(),
    };
    let reply = app
        .browse(&stolen, Method::DELETE, "/api/v1/session", None)
        .await;
    assert_error(&reply, StatusCode::FORBIDDEN, "csrf_failed");
    let reply = app
        .browse(&second, Method::DELETE, "/api/v1/session", None)
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    let cleared = reply.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    assert_eq!(
        session(&app, &second).await.status,
        StatusCode::UNAUTHORIZED
    );

    // Use is recorded, so an active session does not become idle.
    let third = Browser::of(&app.sign_in("ada", PASSWORD).await);
    sql(
        &app,
        "UPDATE sessions SET last_seen_at = now() - interval '29 minutes'",
    )
    .await;
    assert_eq!(session(&app, &third).await.status, StatusCode::OK);
    let recent: bool =
        sqlx::query("SELECT bool_and(last_seen_at > now() - interval '1 minute') FROM sessions")
            .fetch_one(app.db.store.pool())
            .await
            .unwrap()
            .get(0);
    assert!(recent);
    sql(
        &app,
        "UPDATE sessions SET last_seen_at = now() - interval '31 minutes'",
    )
    .await;
    assert_eq!(session(&app, &third).await.status, StatusCode::UNAUTHORIZED);
    // Expired sessions are removed at the next sign-in.
    let fourth = Browser::of(&app.sign_in("ada", PASSWORD).await);
    let count = async || -> i64 {
        sqlx::query("SELECT count(*) FROM sessions")
            .fetch_one(app.db.store.pool())
            .await
            .unwrap()
            .get(0)
    };
    assert_eq!(count().await, 1);
    // The lifetime ends even a busy session; it is 12 hours.
    let hours: bool =
        sqlx::query("SELECT bool_and(expires_at - created_at = interval '12 hours') FROM sessions")
            .fetch_one(app.db.store.pool())
            .await
            .unwrap()
            .get(0);
    assert!(hours);
    sql(&app, "UPDATE sessions SET expires_at = now()").await;
    assert_eq!(
        session(&app, &fourth).await.status,
        StatusCode::UNAUTHORIZED
    );
}

// covers: REQ-034
#[tokio::test]
async fn a_user_changes_the_own_password() {
    let app = App::new().await;
    let here = app.signed_in("ada", Role::Reader).await;
    let elsewhere = Browser::of(&app.sign_in("ada", PASSWORD).await);
    let new = "another long password";
    let wrong = change_password(&app, &here, "not my password", new).await;
    assert_error(&wrong, StatusCode::UNAUTHORIZED, "invalid_credentials");
    for refused in ["short", PASSWORD] {
        let reply = change_password(&app, &here, PASSWORD, refused).await;
        assert_error(&reply, StatusCode::UNPROCESSABLE_ENTITY, "invalid");
    }
    let reply = change_password(&app, &here, PASSWORD, new).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    assert_eq!(session(&app, &here).await.status, StatusCode::OK);
    assert_eq!(
        session(&app, &elsewhere).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.sign_in("ada", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(app.sign_in("ada", new).await.status, StatusCode::OK);
}

// covers: REQ-034, REQ-035
#[tokio::test]
async fn a_reset_password_is_temporary_and_ends_the_sessions() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let user = app.signed_in("ada", Role::Writer).await;
    let temporary = "a temporary password";
    let path = "/api/v1/admin/users/ada/password";
    let short = app
        .browse(
            &admin,
            Method::PUT,
            path,
            Some(json!({"password": "short"})),
        )
        .await;
    assert_error(&short, StatusCode::UNPROCESSABLE_ENTITY, "invalid");
    let reply = app
        .browse(
            &admin,
            Method::PUT,
            path,
            Some(json!({"password": temporary})),
        )
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    assert_eq!(session(&app, &user).await.status, StatusCode::UNAUTHORIZED);

    let forced = app.sign_in("ada", temporary).await;
    assert_eq!(forced.json()["must_change_password"], true);
    let forced = Browser::of(&forced);
    let blocked = app
        .browse(&forced, Method::GET, "/api/v1/admin/teams", None)
        .await;
    assert_error(&blocked, StatusCode::FORBIDDEN, "password_change_required");
    // Keeping the temporary password is not a change.
    let kept = change_password(&app, &forced, temporary, temporary).await;
    assert_error(&kept, StatusCode::UNPROCESSABLE_ENTITY, "invalid");
    let done = change_password(&app, &forced, temporary, "chosen by ada alone").await;
    assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.text);
    let teams = app
        .browse(&forced, Method::GET, "/api/v1/admin/teams", None)
        .await;
    assert_eq!(teams.status, StatusCode::OK, "{}", teams.text);
}

/// Collects the log lines.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// covers: REQ-038
#[tokio::test]
async fn the_initial_administrator_must_change_its_password_first() {
    let app = App::new().await;
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    broker::bootstrap(&app.db.store).await.unwrap();
    drop(guard);
    let written = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        written.contains("initial administrator account 'admin'"),
        "{written}"
    );
    assert!(
        !written.contains("password") && !written.contains("argon2"),
        "{written}"
    );

    let reply = app.sign_in("admin", "password").await;
    assert_eq!(reply.json()["role"], "admin");
    assert_eq!(reply.json()["must_change_password"], true);
    let browser = Browser::of(&reply);
    // Until the change the account can do nothing else.
    for (method, path) in [
        (Method::GET, "/api/v1/admin/users"),
        (Method::GET, "/api/v1/admin/teams"),
        (Method::GET, "/api/v1/admin/settings"),
        (Method::POST, "/api/v1/admin/teams"),
        (Method::POST, "/api/v1/admin/teams/red/token"),
        (Method::PUT, "/api/v1/admin/users/admin/password"),
    ] {
        let reply = app
            .browse(&browser, method, path, Some(json!({"name": "red"})))
            .await;
        assert_error(&reply, StatusCode::FORBIDDEN, "password_change_required");
    }
    let page = app.browse(&browser, Method::GET, "/", None).await;
    assert_eq!(page.headers[header::LOCATION], "/account");
    assert_eq!(session(&app, &browser).await.status, StatusCode::OK);

    let new = "the operator's password";
    let changed = change_password(&app, &browser, "password", new).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.text);
    let users = app
        .browse(&browser, Method::GET, "/api/v1/admin/users", None)
        .await;
    assert_eq!(users.status, StatusCode::OK, "{}", users.text);
    // A restart creates nothing and the public password is gone.
    broker::bootstrap(&app.db.store).await.unwrap();
    assert_eq!(app.db.store.users().await.unwrap().len(), 1);
    assert_eq!(
        app.sign_in("admin", "password").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// covers: REQ-038
#[tokio::test]
async fn the_first_administrator_is_created_once_and_never_takes_over_a_name() {
    let db = Db::new().await;
    let admin: Username = "admin".parse().unwrap();
    // Two instances start together.
    let (first, second) = tokio::join!(
        db.store.bootstrap_admin(&admin, "hash one"),
        db.store.bootstrap_admin(&admin, "hash two")
    );
    assert_ne!(first.unwrap(), second.unwrap());
    assert_eq!(db.store.users().await.unwrap().len(), 1);

    // A database without an administrator but with the name taken keeps that account.
    sqlx::query("UPDATE users SET role = 'reader'")
        .execute(db.store.pool())
        .await
        .unwrap();
    assert!(!db.store.bootstrap_admin(&admin, "hash").await.unwrap());
    assert_eq!(db.store.users().await.unwrap()[0].role, Role::Reader);
}

// covers: REQ-037
#[tokio::test]
async fn the_last_enabled_administrator_cannot_be_demoted_or_disabled() {
    let app = App::new().await;
    let chief = app.signed_in("chief", Role::Admin).await;
    let (first, second): (Username, Username) =
        ("chief".parse().unwrap(), "deputy".parse().unwrap());
    // A disabled administrator does not count.
    app.account("deputy", Role::Admin).await;
    app.db.store.set_disabled(&second, true).await.unwrap();
    for (path, body) in [
        ("/api/v1/admin/users/chief/role", json!({"role": "writer"})),
        (
            "/api/v1/admin/users/chief/disabled",
            json!({"disabled": true}),
        ),
    ] {
        let reply = app.browse(&chief, Method::PUT, path, Some(body)).await;
        assert_error(&reply, StatusCode::CONFLICT, "conflict");
        assert!(reply.text.contains("last enabled administrator"));
    }
    // Changes that keep it an enabled administrator are fine.
    app.db.store.set_role(&first, Role::Admin).await.unwrap();
    app.db.store.set_disabled(&first, false).await.unwrap();
    app.db.store.set_disabled(&second, false).await.unwrap();

    // Two administrators demoting each other at once: one of the two is refused.
    for _ in 0..5 {
        let (a, b) = tokio::join!(
            app.db.store.set_role(&first, Role::Reader),
            app.db.store.set_disabled(&second, true)
        );
        assert!(
            matches!(
                (&a, &b),
                (Ok(()), Err(StoreError::LastAdmin)) | (Err(StoreError::LastAdmin), Ok(()))
            ),
            "{a:?} {b:?}"
        );
        app.db.store.set_role(&first, Role::Admin).await.unwrap();
        app.db.store.set_disabled(&second, false).await.unwrap();
    }
}

// covers: REQ-035
#[tokio::test]
async fn a_session_is_not_created_for_a_changed_or_disabled_account() {
    let app = App::new().await;
    let name = app.account("ada", Role::Reader).await;
    let account = app.db.store.credentials(&name).await.unwrap().unwrap();
    assert_eq!(account.role, Role::Reader);
    assert!(!account.disabled && !account.must_change_password);
    let new = |hash| NewSession {
        user_id: account.user_id,
        password_hash: hash,
        token_hash: b"token",
        csrf_hash: b"csrf",
        lifetime: contract_broker::session::LIFETIME,
        replaces: None,
    };
    // The password changed between the verification and the session.
    assert!(!app.db.store.create_session(new("old hash")).await.unwrap());
    app.db.store.set_disabled(&name, true).await.unwrap();
    assert!(
        !app.db
            .store
            .create_session(new(&account.password_hash))
            .await
            .unwrap()
    );
    assert!(app.db.store.session(b"token").await.unwrap().is_none());
    // A password replaced meanwhile is not overwritten.
    app.db.store.set_disabled(&name, false).await.unwrap();
    assert!(
        !app.db
            .store
            .change_password(account.user_id, 0, "old hash", "new hash")
            .await
            .unwrap()
    );
}
