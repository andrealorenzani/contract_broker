// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The response times of the broker against the quality targets, on a PostgreSQL of this
//! machine: run by `scripts/measure.sh`, never by the test suite.

#[path = "store_conformance/containers.rs"]
mod containers;

use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

use contract_broker::{
    api::{self, AppState},
    config::DEFAULT_BODY_LIMIT,
    model::{ServiceName, TeamName, Version},
    settings::{DatabaseConfig, DatabaseSettings},
    store::{AdminStore, AnyStore, Publication, Store, postgres::PoolSettings, provision},
    transport::{self, Limits, Mode},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

const REQUESTS: usize = 200;

async fn open(server: &containers::Server, name: &str) -> AnyStore {
    let fields: DatabaseSettings = serde_json::from_value(
        json!({"host": server.host, "port": server.port, "name": name,
               "user": "postgres", "password": "measure"}),
    )
    .unwrap();
    let config = DatabaseConfig::Fields(Box::new(fields));
    let start = Instant::now();
    loop {
        match provision::open(&config, PoolSettings::default()).await {
            Ok(store) => return store,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(120), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn token(store: &AnyStore) -> i64 {
    let team = TeamName::new("load").unwrap();
    store.add_team(&team).await.unwrap();
    store.add_token(&team, &[7; 32]).await.unwrap()
}

async fn serve(store: AnyStore) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = api::router(
        AppState::new(store, DEFAULT_BODY_LIMIT),
        Duration::from_secs(30),
    );
    tokio::spawn(transport::serve(
        listener,
        router,
        Mode::Plain,
        Limits::default(),
        std::future::pending::<()>(),
    ));
    address
}

/// The body of a successful answer.
async fn get(address: SocketAddr, path: &str) -> String {
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"), "{path}: {reply}");
    reply
}

/// The 95th percentile of the time of these reads, in milliseconds.
async fn p95(address: SocketAddr, paths: impl Fn(usize) -> String) -> f64 {
    let mut times = Vec::with_capacity(REQUESTS);
    for n in 0..REQUESTS {
        let path = paths(n);
        let start = Instant::now();
        get(address, &path).await;
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    times[REQUESTS * 95 / 100]
}

fn report(name: &str, value: f64) {
    println!("MEASURE {name} {value:.1}");
}

// covers: REQ-114
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run by scripts/measure.sh"]
async fn reads_and_the_map_are_measured() {
    let server = containers::start(
        "postgres",
        "17-alpine",
        5432,
        &[("POSTGRES_PASSWORD", "measure")],
    );
    let document = json!({"openapi": "3.0.1", "info": {"title": "load", "version": "1"},
        "paths": {"/items/{id}": {"get": {"responses": {"200": {"description": "ok"}}}}}});

    // 1,000 services with 10 versions each.
    let store = open(&server, "reads").await;
    let writer = token(&store).await;
    for n in 0..1000 {
        let service = ServiceName::new(format!("service-{n}")).unwrap();
        store.register(&service, None, writer).await.unwrap();
        for v in 0..10 {
            let version = Version::new(format!("1.{v}.0")).unwrap();
            store
                .publish(
                    &service,
                    &version,
                    &Publication::Endpoints,
                    &document,
                    writer,
                )
                .await
                .unwrap();
        }
    }
    let address = serve(store).await;
    let listing = get(address, "/api/v1/services").await;
    assert!(listing.contains("service-999"));
    let list = p95(address, |_| "/api/v1/services".to_owned()).await;
    let versions = p95(address, |n| {
        format!("/api/v1/services/service-{n}/versions")
    })
    .await;
    let one = p95(address, |n| {
        format!("/api/v1/services/service-{n}/versions/1.9.0/endpoints")
    })
    .await;
    report("read_service_list_p95_ms", list);
    report("read_versions_p95_ms", versions);
    report("read_document_p95_ms", one);

    // 500 services and 5,000 calls.
    let store = open(&server, "map").await;
    let writer = token(&store).await;
    let version = Version::new("1.0.0").unwrap();
    for n in 0..500 {
        let service = ServiceName::new(format!("service-{n}")).unwrap();
        store.register(&service, None, writer).await.unwrap();
        let calls: Vec<Value> = (1..=10)
            .map(|k| {
                json!({"provider": format!("service-{}", (n + k) % 500), "method": "GET",
                       "path": "/items/{id}"})
            })
            .collect();
        store
            .publish(
                &service,
                &version,
                &Publication::Clients,
                &json!({ "calls": calls }),
                writer,
            )
            .await
            .unwrap();
    }
    let address = serve(store).await;
    let map = get(address, "/api/v1/map").await;
    // The map holds the calls that are being timed.
    let body = map.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    let body = &body[body.find('{').unwrap()..=body.rfind('}').unwrap()];
    let map: Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        map["calls"].as_array().map(Vec::len),
        Some(5000),
        "{}",
        &body[..400]
    );
    report(
        "map_p95_ms",
        p95(address, |_| "/api/v1/map".to_owned()).await,
    );
}
