// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use axum::http::StatusCode;
use clap::Parser;
use contract_broker::{
    app::{self, AppError},
    config::{Cli, Command},
    store::{AdminStore, Store, postgres::PgStore},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::support::{Db, pool_settings};

async fn admin(db: &Db, args: &[&str]) -> Result<String, AppError> {
    let fixed = [
        "contract_broker",
        "--database-url",
        db.url.as_str(),
        "admin",
    ];
    let cli = Cli::try_parse_from([&fixed[..], args].concat()).unwrap();
    let mut out = Vec::new();
    app::run(cli, async {}, &mut out).await?;
    Ok(String::from_utf8(out).unwrap())
}

// covers: REQ-030, REQ-031
#[tokio::test]
async fn the_administrator_creates_grants_and_revokes() {
    let db = Db::new().await;
    assert!(
        admin(&db, &["team", "add", "red"])
            .await
            .unwrap()
            .contains("created")
    );
    let again = admin(&db, &["team", "add", "red"]).await.unwrap_err();
    assert_eq!(again.to_string(), "team already exists");
    admin(&db, &["team", "grant", "red", "billing"])
        .await
        .unwrap();
    admin(&db, &["team", "grant", "red", "billing"])
        .await
        .unwrap();
    let report = admin(&db, &["token", "issue", "red"]).await.unwrap();
    let token = report.lines().last().unwrap();
    assert!(token.starts_with("cbt_"), "{report}");
    let hash = contract_broker::auth::hash(token);
    let access = db.store.access(&hash, "billing").await.unwrap().unwrap();
    assert!(access.granted && !access.revoked);
    assert!(
        !db.store
            .access(&hash, "shop")
            .await
            .unwrap()
            .unwrap()
            .granted
    );

    let listed = admin(&db, &["token", "list"]).await.unwrap();
    assert!(listed.contains("red") && listed.contains(&access.token_id.to_string()));
    assert!(!listed.contains("cbt_"), "{listed}");
    let second = admin(&db, &["token", "issue", "red"]).await.unwrap_err();
    assert_eq!(
        second.to_string(),
        "active token for this team already exists"
    );

    admin(&db, &["team", "revoke", "red", "billing"])
        .await
        .unwrap();
    assert!(
        !db.store
            .access(&hash, "billing")
            .await
            .unwrap()
            .unwrap()
            .granted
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
        (&["team", "revoke", "red", "billing"], "had no grant"),
        (&["team", "grant", "blue", "billing"], "unknown team"),
        (&["token", "issue", "blue"], "unknown team"),
    ] {
        let error = admin(&db, args).await.unwrap_err().to_string();
        assert!(error.contains(expected), "{args:?}: {error}");
    }
}

#[tokio::test]
async fn the_service_listens_answers_and_stops() {
    let db = Db::new().await;
    let parse = |args: &[&str]| Cli::try_parse_from(args).unwrap();
    let cli = parse(&["contract_broker", "serve", "--listen", "127.0.0.1:0"]);
    let Command::Serve(args) = cli.command else {
        panic!("serve");
    };
    let listener = TcpListener::bind(args.listen).await.unwrap();
    let address = listener.local_addr().unwrap();
    let store = PgStore::connect(&db.url, pool_settings()).await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        app::serve(listener, store, &args, async {
            let _ = stopped.await;
        })
        .await
    });
    let mut connection = TcpStream::connect(address).await.unwrap();
    connection
        .write_all(b"GET /api/v1/services HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut reply = String::new();
    connection.read_to_string(&mut reply).await.unwrap();
    assert!(
        reply.starts_with(&format!("HTTP/1.1 {}", StatusCode::OK)),
        "{reply}"
    );
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    // The whole command: connect, bind, serve and stop.
    app::init_logging();
    app::init_logging();
    let cli = parse(&[
        "contract_broker",
        "serve",
        "--listen",
        "127.0.0.1:0",
        "--database-url",
        &db.url,
    ]);
    app::run(cli, async {}, &mut Vec::new()).await.unwrap();
    // A port already in use is reported.
    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = taken.local_addr().unwrap().to_string();
    let cli = parse(&[
        "contract_broker",
        "serve",
        "--listen",
        &address,
        "--database-url",
        &db.url,
    ]);
    let error = app::run(cli, async {}, &mut Vec::new()).await.unwrap_err();
    assert!(matches!(error, AppError::Io(_)), "{error}");
}

#[tokio::test]
async fn a_database_must_be_configured() {
    let mut cli = Cli::try_parse_from(["contract_broker", "admin", "token", "list"]).unwrap();
    cli.database_url = None;
    let error = app::run(cli, app::shutdown_signal(), &mut Vec::new())
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("CONTRACTBROKER_DATABASE_URL"),
        "{error}"
    );
}
