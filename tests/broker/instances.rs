// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Two running brokers over one PostgreSQL database.

use std::{net::SocketAddr, time::Duration};

use contract_broker::{
    api::{self, AppState},
    app, auth,
    config::{DEFAULT_BODY_LIMIT, DatabaseUrl},
    control,
    model::TeamName,
    settings::DatabaseConfig,
    store::{AdminStore, AnyStore, provision},
    transport::{self, Limits, Mode},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};

use crate::support::{Db, pool_settings};

/// Opens the database as a starting broker does.
async fn start(config: &DatabaseConfig) -> AnyStore {
    let store = provision::open(config, pool_settings()).await.unwrap();
    app::bootstrap(&store).await.unwrap();
    control::clean(&store).await;
    store
}

async fn send(address: SocketAddr, method: &str, path: &str, token: &str, body: &str) -> String {
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
         Authorization: Bearer {token}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    reply
}

// covers: REQ-101
#[tokio::test]
async fn a_write_through_one_instance_is_read_through_the_other() {
    let db = Db::new().await;
    let config = DatabaseConfig::Url(DatabaseUrl(db.empty_database().await));
    // Both start at once on the empty database.
    let (first, second) = tokio::join!(start(&config), start(&config));
    let team = TeamName::new("red").unwrap();
    first.add_team(&team).await.unwrap();
    let token = auth::generate().unwrap();
    first.add_token(&team, &token.hash).await.unwrap();

    let mut instances = Vec::new();
    for store in [first, second] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let state = AppState::new(store, DEFAULT_BODY_LIMIT);
        let router = api::router(state, Duration::from_secs(30));
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(transport::serve(
            listener,
            router,
            Mode::Plain,
            Limits::default(),
            async {
                let _ = stopped.await;
            },
        ));
        instances.push((address, stop, task));
    }
    let (a, b) = (instances[0].0, instances[1].0);
    for (writer, reader, service) in [(a, b, "shop"), (b, a, "billing")] {
        let path = format!("/api/v1/services/{service}/registration");
        let written = send(writer, "PUT", &path, &token.clear, "{}").await;
        assert!(written.starts_with("HTTP/1.1 2"), "{written}");
        let listed = send(reader, "GET", "/api/v1/services", "", "").await;
        assert!(listed.contains(service), "{listed}");
    }
    for (_, stop, task) in instances {
        stop.send(()).unwrap();
        task.await.unwrap().unwrap();
    }
}
