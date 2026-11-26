// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use axum::http::{StatusCode, header};
use serde_json::json;

use crate::support::App;

// covers: REQ-007, REQ-026
#[tokio::test]
async fn the_pages_show_services_callers_deployments_and_results() {
    let app = App::new().await;
    let empty = app.get("/").await;
    assert!(empty.text.contains("No service has been published yet."));
    let (token, _) = app.db.team("red", &["billing", "orders"]).await;
    app.publish_endpoints(&token, "orders", "7.1").await;
    app.publish_clients(&token, "billing", "3.2", &["orders"])
        .await;
    app.publish_clients(&token, "orders", "7.1", &["mail"])
        .await;
    app.deploy(&token, "orders", "prod", "7.1").await;
    app.deploy(&token, "billing", "test", "3.2").await;
    let run = json!({"environment": "test", "outcome": "fail", "findings": [
        {"check": "broken_contract", "status": "fail", "consumer": "billing",
         "provider": "orders", "call": "GET /to-orders", "counterpartVersion": "7.1",
         "message": "<img src=x onerror=alert(1)>"}]});
    let path = "/api/v1/services/orders/versions/7.1/verifications";
    assert_eq!(
        app.post(path, &token, &run).await.status,
        StatusCode::CREATED
    );

    let index = app.get("/").await;
    assert_eq!(index.status, StatusCode::OK);
    for service in ["billing", "orders"] {
        assert!(
            index
                .text
                .contains(&format!("href=\"/services/{service}\""))
        );
    }
    let page = app.get("/services/orders").await;
    assert_eq!(page.status, StatusCode::OK);
    for expected in [
        "7.1", // version
        "Who calls it",
        "billing",
        "3.2",
        "GET /to-orders", // caller
        "What it calls",
        "mail",
        "GET /to-mail", // callee
        "prod",         // deployment
        "broken_contract",
        "fail: version 7.1 in test", // result
    ] {
        assert!(
            page.text.contains(expected),
            "missing {expected}: {}",
            page.text
        );
    }
    assert!(!page.text.contains("<img"), "{}", page.text);
    assert!(!page.text.contains("<script"));
    assert!(!page.text.contains("<form"));
    for reply in [&index, &page] {
        let csp = reply.headers[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            csp.starts_with("default-src 'none'; style-src 'self'"),
            "{csp}"
        );
        assert_eq!(reply.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(reply.headers[header::REFERRER_POLICY], "no-referrer");
    }
    let style = app.get("/style.css").await;
    assert_eq!(
        style.headers[header::CONTENT_TYPE],
        "text/css; charset=utf-8"
    );
    for path in ["/services/nobody", "/services/%3Cscript%3E"] {
        let missing = app.get(path).await;
        assert_eq!(missing.status, StatusCode::NOT_FOUND, "{path}");
        assert!(missing.text.contains("Unknown service"));
        assert!(!missing.text.contains("<script>"));
    }
    let published = app.get("/services/billing").await;
    assert!(published.text.contains("No verification result yet."));
}
