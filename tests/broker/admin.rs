// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use std::time::Duration;

use axum::http::StatusCode;
use clap::Parser;
use contract_broker::{
    api::AppState,
    app::{self, AppError},
    config::{Cli, DEFAULT_BODY_LIMIT},
    model::{Role, Username},
    store::{AccountStore, AdminStore, Store, postgres::PgStore},
    transport::Mode,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::support::{Db, pool_settings};

async fn admin(db: &Db, args: &[&str]) -> Result<String, AppError> {
    admin_with_input(db, args, "").await
}

async fn admin_with_input(db: &Db, args: &[&str], input: &str) -> Result<String, AppError> {
    let fixed = [
        "contract_broker",
        "--database-url",
        db.url.as_str(),
        "admin",
    ];
    let cli = Cli::try_parse_from([&fixed[..], args].concat()).unwrap();
    let mut out = Vec::new();
    app::run(cli, async {}, &mut input.as_bytes(), &mut out).await?;
    Ok(String::from_utf8(out).unwrap())
}

// covers: REQ-030, REQ-031, REQ-050
#[tokio::test]
async fn the_administrator_creates_teams_and_issues_and_revokes_tokens() {
    let db = Db::new().await;
    assert!(
        admin(&db, &["team", "add", "red"])
            .await
            .unwrap()
            .contains("created")
    );
    let again = admin(&db, &["team", "add", "red"]).await.unwrap_err();
    assert_eq!(again.to_string(), "team already exists");
    let report = admin(&db, &["token", "issue", "red"]).await.unwrap();
    let token = report.lines().last().unwrap();
    assert!(token.starts_with("cbt_"), "{report}");
    let hash = contract_broker::auth::hash(token);
    let access = db.store.access(&hash, "billing").await.unwrap().unwrap();
    assert!(!access.known && !access.owned && !access.revoked);

    let listed = admin(&db, &["token", "list"]).await.unwrap();
    assert!(listed.contains("red") && listed.contains(&access.token_id.to_string()));
    assert!(!listed.contains("cbt_"), "{listed}");
    let second = admin(&db, &["token", "issue", "red"]).await.unwrap_err();
    assert_eq!(
        second.to_string(),
        "active token for this team already exists"
    );

    let id = access.token_id.to_string();
    admin(&db, &["token", "revoke", &id]).await.unwrap();
    assert!(
        db.store
            .access(&hash, "billing")
            .await
            .unwrap()
            .unwrap()
            .revoked
    );
    let listed = admin(&db, &["token", "list"]).await.unwrap();
    assert!(!listed.trim_end().ends_with('-'), "{listed}");
    // After a revocation the team can have a new token.
    let renewed = admin(&db, &["token", "issue", "red"]).await.unwrap();
    assert!(!renewed.contains(token), "{renewed}");
    assert_eq!(db.store.tokens().await.unwrap().len(), 2);

    for (args, expected) in [
        (&["token", "revoke", id.as_str()][..], "no active token"),
        (&["team", "remove", "blue"], "unknown team"),
        (&["token", "issue", "blue"], "unknown team"),
    ] {
        let error = admin(&db, args).await.unwrap_err().to_string();
        assert!(error.contains(expected), "{args:?}: {error}");
    }
}

// covers: REQ-035, REQ-037, REQ-039
#[tokio::test]
async fn the_command_line_recovers_accounts_and_removes_teams() {
    let db = Db::new().await;
    app::bootstrap(&db.store).await.unwrap();
    let ada: Username = "ada".parse().unwrap();
    db.store
        .create_user(&ada, "not a real hash", Role::Untrusted)
        .await
        .unwrap();
    let listed = admin(&db, &["user", "list"]).await.unwrap();
    assert!(listed.contains("ada\tuntrusted\tenabled\tno"), "{listed}");
    assert!(listed.contains("admin\tadmin\tenabled\tyes"), "{listed}");
    assert!(
        !listed.contains("hash") && !listed.contains("argon2"),
        "{listed}"
    );

    // The last enabled administrator stays one.
    for args in [
        &["user", "role", "admin", "writer"][..],
        &["user", "disable", "admin"],
    ] {
        let error = admin(&db, args).await.unwrap_err().to_string();
        assert!(error.contains("last enabled administrator"), "{error}");
    }
    admin(&db, &["user", "role", "ADA", "admin"]).await.unwrap();
    admin(&db, &["user", "disable", "admin"]).await.unwrap();
    let listed = admin(&db, &["user", "list"]).await.unwrap();
    assert!(listed.contains("admin\tadmin\tdisabled"), "{listed}");
    admin(&db, &["user", "enable", "admin"]).await.unwrap();

    let secret = "a temporary password";
    let report = admin_with_input(
        &db,
        &["user", "set-password", "ada"],
        &format!("{secret}\n"),
    )
    .await
    .unwrap();
    assert!(
        report.contains("temporary") && !report.contains(secret),
        "{report}"
    );
    let stored = db.store.credentials(&ada).await.unwrap().unwrap();
    assert!(stored.must_change_password);
    assert!(stored.password_hash.starts_with("$argon2id$"));
    for (args, input, expected) in [
        (&["user", "set-password", "ada"][..], "short", "at least 12"),
        (
            &["user", "set-password", "nobody"],
            "a temporary password",
            "unknown user",
        ),
        (&["user", "disable", "nobody"], "", "unknown user"),
        (&["team", "remove", "nobody"], "", "unknown team"),
    ] {
        let error = admin_with_input(&db, args, input)
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{args:?}: {error}");
    }

    // covers: REQ-050, REQ-081, REQ-082
    let (_, _) = db.team("blue", &["shop", "billing"]).await;
    admin(&db, &["team", "add", "green"]).await.unwrap();
    let moved = admin(&db, &["service", "assign", "shop", "green"])
        .await
        .unwrap();
    assert!(
        moved.contains("shop now belongs to the team green"),
        "{moved}"
    );
    for (args, expected) in [
        (["service", "assign", "nothing", "green"], "unknown service"),
        (["service", "assign", "shop", "nobody"], "unknown team"),
    ] {
        let error = admin(&db, &args).await.unwrap_err().to_string();
        assert!(error.contains(expected), "{args:?}: {error}");
    }
    admin(&db, &["team", "remove", "blue"]).await.unwrap();
    let left: Vec<_> = db.store.services().await.unwrap();
    let left: Vec<_> = left
        .iter()
        .map(|s| (s.name.as_str(), s.team.as_deref()))
        .collect();
    assert_eq!(left, [("shop", Some("green"))]);

    admin(&db, &["team", "add", "red"]).await.unwrap();
    admin(&db, &["token", "issue", "red"]).await.unwrap();
    let removed = admin(&db, &["team", "remove", "red"]).await.unwrap();
    assert!(removed.contains("removed"), "{removed}");
    let tokens = db.store.tokens().await.unwrap();
    assert!(tokens.iter().all(|token| token.revoked_at.is_some()));
    let again = admin(&db, &["team", "add", "red"]).await.unwrap_err();
    assert_eq!(again.to_string(), "team already exists");
    let gone = admin(&db, &["token", "issue", "red"]).await.unwrap_err();
    assert_eq!(gone.to_string(), "unknown team");
}

#[tokio::test]
async fn the_service_listens_answers_and_stops() {
    let db = Db::new().await;
    let parse = |args: &[&str]| Cli::try_parse_from(args).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let store = PgStore::connect(&db.url, pool_settings()).await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        let state = AppState::new(store, DEFAULT_BODY_LIMIT);
        let timeout = Duration::from_secs(60);
        app::serve(listener, state, timeout, Mode::Plain, async {
            let _ = stopped.await;
        })
        .await
    });
    let mut connection = TcpStream::connect(address).await.unwrap();
    let request =
        format!("GET /api/v1/services HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    connection.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    connection.read_to_string(&mut reply).await.unwrap();
    assert!(
        reply.starts_with(&format!("HTTP/1.1 {}", StatusCode::OK)),
        "{reply}"
    );
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    // The whole command: connect, bind, serve and stop. The tests' own log subscriber goes first,
    // as there is one per process.
    crate::support::collect_log();
    app::init_logging();
    app::init_logging();
    let folder = crate::support::TempDir::new("admin-serve");
    let (certificate, key) = crate::support::tls_pair(folder.path());
    let cli = parse(&[
        "contract_broker",
        "serve",
        "--listen",
        "127.0.0.1:0",
        "--tls-cert",
        certificate.to_str().unwrap(),
        "--tls-key",
        key.to_str().unwrap(),
        "--database-url",
        &db.url,
    ]);
    app::run(cli, async {}, &mut std::io::empty(), &mut Vec::new())
        .await
        .unwrap();
    // Starting the service created the initial administrator.
    let initial = db.store.users().await.unwrap();
    assert_eq!(initial.len(), 1);
    assert!(initial[0].must_change_password);
    // A port already in use is reported.
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = taken.local_addr().unwrap().to_string();
    let cli = parse(&[
        "contract_broker",
        "serve",
        "--listen",
        &address,
        "--tls-cert",
        certificate.to_str().unwrap(),
        "--tls-key",
        key.to_str().unwrap(),
        "--database-url",
        &db.url,
    ]);
    let error = app::run(cli, async {}, &mut std::io::empty(), &mut Vec::new())
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Bind { .. }), "{error}");
}

#[tokio::test]
async fn a_database_must_be_configured() {
    let nowhere = std::env::temp_dir().join(format!("cb-none-{}.toml", std::process::id()));
    let mut cli = Cli::try_parse_from(["contract_broker", "admin", "token", "list"]).unwrap();
    cli.settings_file = Some(nowhere);
    let error = app::run(
        cli,
        app::shutdown_signal(),
        &mut std::io::empty(),
        &mut Vec::new(),
    )
    .await
    .unwrap_err();
    assert!(
        error.to_string().contains("CONTRACTBROKER_DATABASE_URL"),
        "{error}"
    );
}
