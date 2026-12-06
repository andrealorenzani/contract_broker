// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The health route and the probe of the container check.

use std::time::Duration;

use axum::http::StatusCode;
use contract_broker::{
    api::{self, AppState},
    config::DEFAULT_BODY_LIMIT,
    health::{self, HealthError},
    settings::{DatabaseConfig, DatabaseSettings},
    store::{AnyStore, Store, backend::Backend, postgres::PoolSettings, provision},
    transport::{self, Limits, Mode},
};
use serde_json::json;
use tokio::{net::TcpListener, sync::oneshot};
use tower::ServiceExt;

use crate::support::{App, TempDir};

async fn memory() -> AnyStore {
    let fields: DatabaseSettings = serde_json::from_value(json!({"engine": "memory"})).unwrap();
    provision::open(
        &DatabaseConfig::Fields(Box::new(fields)),
        PoolSettings::default(),
    )
    .await
    .unwrap()
}

fn router(backend: Backend) -> axum::Router {
    api::router(
        AppState::new(backend, DEFAULT_BODY_LIMIT),
        Duration::from_secs(30),
    )
}

async fn health_of(router: axum::Router) -> (StatusCode, String) {
    let request = axum::http::Request::get("/health")
        .body(axum::body::Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 100)
        .await
        .unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

// covers: REQ-095
#[tokio::test]
async fn health_needs_no_sign_in_and_follows_the_store() {
    let ok = health_of(router(Backend::connected(memory().await))).await;
    assert_eq!(ok, (StatusCode::OK, "ok".into()));
    let absent = health_of(router(Backend::disconnected("secret reason"))).await;
    assert_eq!(
        absent,
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable".into())
    );
    // A database that stops answering.
    let app = App::new().await;
    assert_eq!(app.get("/health").await.status, StatusCode::OK);
    app.db.store.close().await;
    let stopped = app.get("/health").await;
    assert_eq!(stopped.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(stopped.text, "unavailable");
}

// covers: REQ-095, REQ-096
#[tokio::test]
async fn the_probe_asks_a_listener_over_http_and_https() {
    let folder = TempDir::new("probe");
    let certificate = |name: &str| {
        let pair = rcgen::generate_simple_self_signed(vec!["broker.example".into()]).unwrap();
        let file = folder.path().join(format!("{name}.crt"));
        let key = folder.path().join(format!("{name}.key"));
        std::fs::write(&file, pair.cert.pem()).unwrap();
        std::fs::write(&key, pair.signing_key.serialize_pem()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o400)).unwrap();
        }
        (file, key)
    };
    let (served, key) = certificate("served");
    let (other, _) = certificate("other");
    let tls = transport::prepare(Some(&served), Some(&key)).unwrap();
    let healthy = Backend::connected(memory().await);
    let broken = Backend::disconnected("none");
    for (mode, trusted, backend) in [
        (Mode::Plain, None, healthy.clone()),
        (tls.clone(), Some(&served), healthy.clone()),
        (Mode::Plain, None, broken),
    ] {
        let expected = backend.database_status();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let server = tokio::spawn(transport::serve(
            listener,
            router(backend),
            mode,
            Limits::default(),
            async {
                let _ = stopped.await;
            },
        ));
        let answer = health::probe(address, trusted.map(|p| p.as_path())).await;
        if matches!(
            expected,
            contract_broker::store::DatabaseStatus::Connected(_)
        ) {
            answer.unwrap();
        } else {
            assert!(matches!(answer, Err(HealthError::Unhealthy(_))));
        }
        if trusted.is_some() {
            // Another certificate than the configured one is not accepted.
            let refused = health::probe(address, Some(&other)).await;
            assert!(matches!(refused, Err(HealthError::Unreachable(_))));
        }
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
    }
}
