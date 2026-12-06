// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Simultaneous writes against Redis and DynamoDB Local, measured: run by
//! `scripts/concurrency.sh`, never by the test suite. There is no pass or fail threshold.

#[path = "store_conformance/containers.rs"]
mod containers;

use std::time::{Duration, Instant};

use aws_sdk_dynamodb::config::{BehaviorVersion, Credentials, Region};
use contract_broker::{
    model::{ServiceName, TeamName, Version},
    settings::DatabaseSettings,
    store::{
        AdminStore, Publication, Store,
        kv::{AnyKv, DynamoBackend, KvStore, RedisBackend},
    },
};
use futures_util::future::join_all;
use serde_json::json;

/// Writers at once; each registers its own service and publishes one document.
const WRITERS: usize = 50;

async fn measure(engine: &str, store: KvStore<AnyKv>) {
    let team = TeamName::new("load").unwrap();
    store.add_team(&team).await.unwrap();
    let token = store.add_token(&team, &[7; 32]).await.unwrap();
    let before = store.retries();
    let version = Version::new("1.0.0").unwrap();
    let document = json!({"openapi": "3.0.1", "paths": {}});
    let outcomes = join_all((0..WRITERS).map(|n| {
        let (store, version, document) = (&store, &version, &document);
        async move {
            let start = Instant::now();
            let service = ServiceName::new(format!("service-{n}")).unwrap();
            store.register(&service, None, token).await?;
            store
                .publish(&service, version, &Publication::Endpoints, document, token)
                .await?;
            Ok::<Duration, contract_broker::store::StoreError>(start.elapsed())
        }
    }))
    .await;
    let failed = outcomes.iter().filter(|outcome| outcome.is_err()).count();
    let mut times: Vec<u128> = outcomes
        .into_iter()
        .filter_map(Result::ok)
        .map(|time| time.as_millis())
        .collect();
    times.sort_unstable();
    let at = |percent: usize| times.get(times.len() * percent / 100).copied().unwrap_or(0);
    println!(
        "MEASURE {}",
        json!({
            "engine": engine,
            "writers": WRITERS,
            "failed": failed,
            "retries": store.retries() - before,
            "median_ms": at(50),
            "p95_ms": at(95),
            "max_ms": times.last(),
        })
    );
}

// covers: REQ-115
#[tokio::test]
#[ignore = "a measurement, run by scripts/concurrency.sh"]
async fn simultaneous_writes_are_measured() {
    let redis = containers::start("redis", "8-alpine", 6379, &[]);
    let url = format!("redis://{}:{}", redis.host, redis.port);
    let fields: DatabaseSettings = serde_json::from_value(
        json!({"engine": "redis", "host": redis.host, "port": redis.port, "name": "load"}),
    )
    .unwrap();
    let start = Instant::now();
    let backend = loop {
        match RedisBackend::connect(url.as_str(), "load").await {
            Ok(backend) => break backend,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(60), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    let store = KvStore::new(AnyKv::Redis(backend), fields.info())
        .await
        .unwrap();
    measure("Redis", store).await;

    let dynamo = containers::start("amazon/dynamodb-local", "latest", 8000, &[]);
    let sdk = aws_sdk_dynamodb::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new("eu-west-1"))
        .endpoint_url(format!("http://{}:{}", dynamo.host, dynamo.port))
        .credentials_provider(Credentials::new("test", "test", None, None, "test"))
        .build();
    let fields: DatabaseSettings = serde_json::from_value(
        json!({"engine": "dynamodb", "region": "eu-west-1", "name": "load"}),
    )
    .unwrap();
    let start = Instant::now();
    let backend = loop {
        match DynamoBackend::connect(sdk.clone(), "load").await {
            Ok(backend) => break backend,
            Err(error) => assert!(start.elapsed() < Duration::from_secs(120), "{error}"),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    let store = KvStore::new(AnyKv::Dynamo(Box::new(backend)), fields.info())
        .await
        .unwrap();
    measure("DynamoDB Local", store).await;
}
