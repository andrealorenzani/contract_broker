// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use contract_broker::{
    model::{Environment, ProviderName, ServiceName, Version},
    store::{DocumentKind, Publication, Store, StoreError, postgres::PgStore},
};
use serde_json::json;
use sqlx::{Connection, PgConnection, Row};

use crate::support::{Db, openapi, pool_settings};

fn service(name: &str) -> ServiceName {
    ServiceName::new(name).unwrap()
}

fn version(name: &str) -> Version {
    Version::new(name).unwrap()
}

// covers: REQ-072
#[tokio::test]
async fn grants_of_earlier_releases_become_ownership() {
    let db = Db::new().await;
    let url = db.empty_database().await;
    let mut old = PgConnection::connect(&url).await.unwrap();
    for script in [
        include_str!("../../migrations/postgres/0001_init.sql"),
        include_str!("../../migrations/postgres/0002_accounts.sql"),
        include_str!("../../migrations/postgres/0003_map.sql"),
        include_str!("../../migrations/postgres/0004_severity_history.sql"),
        "INSERT INTO teams (name) VALUES ('first'), ('second');
         INSERT INTO services (name) VALUES ('shared'), ('alone'), ('nobody');
         INSERT INTO team_services (team_id, service)
         VALUES (2, 'shared'), (1, 'shared'), (2, 'alone');",
        include_str!("../../migrations/postgres/0005_owners.sql"),
    ] {
        sqlx::raw_sql(script).execute(&mut old).await.unwrap();
    }
    let owners: Vec<(String, Option<i64>)> =
        sqlx::query_as("SELECT name, team_id FROM services ORDER BY name")
            .fetch_all(&mut old)
            .await
            .unwrap();
    assert_eq!(
        owners,
        [
            ("alone".to_owned(), Some(2)),
            ("nobody".to_owned(), None),
            ("shared".to_owned(), Some(1)),
        ]
    );
}

// covers: REQ-001, REQ-002, REQ-008
#[tokio::test]
async fn publishing_again_replaces_the_document_and_keeps_every_publish_time() {
    let db = Db::new().await;
    let (_, token) = db.team("red", &["billing"]).await;
    let (billing, v1) = (service("billing"), version("1.0.0-SNAPSHOT"));
    for title in ["first", "second"] {
        db.store
            .publish(
                &billing,
                &v1,
                &Publication::Endpoints,
                &openapi(title),
                token,
            )
            .await
            .unwrap();
    }
    let calls = json!({"calls": []});
    db.store
        .publish(&billing, &v1, &Publication::Clients, &calls, token)
        .await
        .unwrap();
    let endpoints = db
        .store
        .document(&billing, v1.as_str(), DocumentKind::Endpoints)
        .await
        .unwrap();
    assert_eq!(endpoints, Some(openapi("second")));
    let clients = db
        .store
        .document(&billing, v1.as_str(), DocumentKind::Clients)
        .await
        .unwrap();
    assert_eq!(clients, Some(calls));
    let publications =
        sqlx::query("SELECT kind, token_id, published_at FROM publications ORDER BY id")
            .fetch_all(db.store.pool())
            .await
            .unwrap();
    let kinds: Vec<String> = publications.iter().map(|r| r.get("kind")).collect();
    assert_eq!(kinds, ["endpoints", "endpoints", "clients"]);
    assert!(
        publications
            .iter()
            .all(|r| r.get::<i64, _>("token_id") == token)
    );
    let versions = db.store.versions(&billing).await.unwrap();
    assert_eq!(versions.len(), 1);
    assert!(versions[0].endpoints_published_at.unwrap() >= versions[0].created_at);
    assert!(versions[0].clients_published_at.is_some());
}

// covers: REQ-003, REQ-022
#[tokio::test]
async fn a_deployment_replaces_the_previous_one_and_needs_a_published_version() {
    let db = Db::new().await;
    let (_, token) = db.team("red", &["billing"]).await;
    let billing = service("billing");
    let (test, prod) = (
        Environment::new("test").unwrap(),
        Environment::new("prod").unwrap(),
    );
    let unknown = db.store.deploy(&billing, &test, &version("1"), token).await;
    assert!(
        matches!(unknown, Err(StoreError::Unknown("version"))),
        "{unknown:?}"
    );
    for v in ["2", "1"] {
        db.store
            .publish(
                &billing,
                &version(v),
                &Publication::Endpoints,
                &openapi(v),
                token,
            )
            .await
            .unwrap();
    }
    // Latest is the most recent first publication, whatever the numbers and later re-publications.
    db.store
        .publish(
            &billing,
            &version("2"),
            &Publication::Endpoints,
            &openapi("2b"),
            token,
        )
        .await
        .unwrap();
    let latest = db.store.latest_endpoints_version(&billing).await.unwrap();
    assert_eq!(latest.as_deref(), Some("1"));
    // One version in two environments, then replaced in one of them.
    for (environment, v) in [(&test, "1"), (&prod, "1"), (&test, "2")] {
        db.store
            .deploy(&billing, environment, &version(v), token)
            .await
            .unwrap();
    }
    let deployed: Vec<(String, String)> = db
        .store
        .deployments(&billing)
        .await
        .unwrap()
        .into_iter()
        .map(|d| (d.environment, d.version))
        .collect();
    assert_eq!(
        deployed,
        [("prod".into(), "1".into()), ("test".into(), "2".into())]
    );
    let in_test = db.store.deployed_version(&billing, &test).await.unwrap();
    assert_eq!(in_test.as_deref(), Some("2"));
}

// covers: REQ-005
#[tokio::test]
async fn data_survives_a_restart_of_the_broker() {
    let db = Db::new().await;
    let (_, token) = db.team("red", &["billing"]).await;
    let billing = service("billing");
    db.store
        .publish(
            &billing,
            &version("1"),
            &Publication::Endpoints,
            &openapi("kept"),
            token,
        )
        .await
        .unwrap();
    db.store.close().await;
    // A second start applies no migration twice and finds the data.
    let restarted = PgStore::connect(&db.url, pool_settings()).await.unwrap();
    let kept = restarted
        .document(&billing, "1", DocumentKind::Endpoints)
        .await
        .unwrap();
    assert_eq!(kept, Some(openapi("kept")));
    assert_eq!(restarted.services().await.unwrap()[0].name, "billing");
}

// covers: REQ-009
#[tokio::test]
async fn an_external_file_belongs_to_one_consumer_version_and_provider() {
    let db = Db::new().await;
    let (_, token) = db.team("red", &["billing", "shop"]).await;
    let payments = ProviderName::new("payments").unwrap();
    let publication = Publication::External(payments.clone());
    for (consumer, v, title) in [
        ("billing", "1", "a"),
        ("billing", "1", "b"),
        ("billing", "2", "c"),
        ("shop", "1", "d"),
    ] {
        db.store
            .publish(
                &service(consumer),
                &version(v),
                &publication,
                &openapi(title),
                token,
            )
            .await
            .unwrap();
    }
    let read = |consumer: &'static str, v: &'static str, provider: ProviderName| {
        let store = db.store.clone();
        async move {
            store
                .external(&service(consumer), &version(v), &provider)
                .await
                .unwrap()
        }
    };
    assert_eq!(
        read("billing", "1", payments.clone()).await,
        Some(openapi("b"))
    );
    assert_eq!(
        read("billing", "2", payments.clone()).await,
        Some(openapi("c"))
    );
    assert_eq!(
        read("shop", "1", payments.clone()).await,
        Some(openapi("d"))
    );
    let other = ProviderName::new("mail").unwrap();
    assert_eq!(read("billing", "1", other).await, None);
    // An external file alone is no endpoint definition of the consumer.
    let latest = db.store.latest_endpoints_version(&service("billing")).await;
    assert_eq!(latest.unwrap(), None);
}

#[tokio::test]
async fn connection_failures_do_not_repeat_the_password() {
    for url in [
        "not a url secret-pw",
        "postgres://u:secret-pw@127.0.0.1:1/db",
    ] {
        let mut settings = pool_settings();
        settings.acquire_timeout = std::time::Duration::from_millis(200);
        let error = PgStore::connect(url, settings).await.unwrap_err();
        let text = format!("{error} {error:?}");
        assert!(!text.contains("secret-pw"), "{text}");
    }
}
