// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Paging of the REST lists and of the lists of the configuration page, and the retention
//! settings.

use axum::http::{Method, StatusCode};
use contract_broker::{
    model::{Role, Username},
    store::{AccountStore, AdminStore, SecurityStore},
};
use serde_json::{Value, json};

use crate::support::{App, Reply, openapi};

/// The number of rows of the list `name` and the total the answer states.
fn page_of(reply: &Reply, name: &str) -> (usize, Option<String>) {
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let rows = reply.json()[name].as_array().map(Vec::len).unwrap();
    let total = reply.headers.get("x-total-count");
    (rows, total.map(|v| v.to_str().unwrap().to_owned()))
}

// covers: REQ-191
#[tokio::test]
async fn a_list_of_250_services_is_read_whole_or_in_pages() {
    let app = App::new().await;
    let names: Vec<String> = (0..250).map(|n| format!("service-{n:03}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    app.db.team("red", &names).await;
    let get = async |query: &str| app.get(&format!("/api/v1/services{query}")).await;
    assert_eq!(page_of(&get("").await, "services"), (250, None));
    for (query, rows) in [
        ("?page=3&size=100", 50),
        ("?page=4&size=100", 0),
        ("?page=1", 100),
        ("?size=7", 7),
        ("?page=1&size=9999", 250),
    ] {
        let expected = (rows, Some("250".to_owned()));
        assert_eq!(page_of(&get(query).await, "services"), expected, "{query}");
    }
    let third = get("?page=3&size=100").await.json();
    assert_eq!(third["services"][0]["name"], "service-200");
    for wrong in ["?page=0", "?size=no", "?page=-1"] {
        let status = get(wrong).await.status;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}");
    }
}

// covers: REQ-191
#[tokio::test]
async fn versions_deployments_and_verification_results_are_paged_too() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["shop"]).await;
    for version in ["1", "2", "3"] {
        app.publish_endpoints(&token, "shop", version).await;
    }
    for environment in ["dev", "prod"] {
        let path = format!("/api/v1/services/shop/environments/{environment}/deployment");
        let reply = app.put(&path, &token, &json!({"version": "1"})).await;
        assert!(reply.status.is_success(), "{}", reply.text);
    }
    let run = json!({"environment": "prod", "outcome": "pass", "findings": []});
    for _ in 0..52 {
        let path = "/api/v1/services/shop/versions/1/verifications";
        let reply = app.post(path, &token, &run).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    }
    for (list, all, total) in [("versions", 3, 3), ("deployments", 2, 2)] {
        let path = format!("/api/v1/services/shop/{list}");
        assert_eq!(page_of(&app.get(&path).await, list), (all, None));
        let second = app.get(&format!("{path}?page=2&size=1")).await;
        assert_eq!(page_of(&second, list), (1, Some(total.to_string())));
    }
    let path = "/api/v1/services/shop/verifications";
    // As before without paging: the latest 50.
    let whole = app.get(path).await;
    assert_eq!(page_of(&whole, "verifications"), (50, None));
    let second = app.get(&format!("{path}?page=2&size=50")).await;
    assert_eq!(page_of(&second, "verifications"), (2, Some("52".into())));
    assert_eq!(
        second.json()["verifications"][1]["id"],
        whole.json()["verifications"][49]["id"].as_i64().unwrap() - 2
    );
}

// covers: REQ-192
#[tokio::test]
async fn users_and_teams_come_100_to_a_page() {
    let app = App::new().await;
    let admin = app.signed_in("ada", Role::Admin).await;
    for n in 0..100 {
        let name = Username::new(&format!("user-{n:03}")).unwrap();
        app.db
            .store
            .add_user(&name, "not a hash", Role::Reader)
            .await
            .unwrap();
    }
    for n in 0..101 {
        app.db.team(&format!("team-{n:03}"), &[]).await;
    }
    // `ada` and 100 more.
    let total = app.db.store.users().await.unwrap().len();
    assert_eq!(total, 101);
    assert_eq!(app.db.store.teams().await.unwrap().len(), 101);
    for list in ["users", "teams"] {
        let get = async |query: &str| {
            let path = format!("/api/v1/admin/{list}{query}");
            app.browse(&admin, Method::GET, &path, None).await
        };
        assert_eq!(page_of(&get("").await, list), (101, None));
        let stated = Some("101".to_owned());
        assert_eq!(page_of(&get("?page=1").await, list), (100, stated.clone()));
        assert_eq!(page_of(&get("?page=2").await, list), (1, stated));
    }
}

// covers: REQ-189, REQ-190
#[tokio::test]
async fn an_administrator_switches_retention_on_and_the_change_is_audited() {
    let app = App::new().await;
    let admin = app.signed_in("ada", Role::Admin).await;
    let path = "/api/v1/admin/settings/retention";
    let get = async || app.browse(&admin, Method::GET, path, None).await.json();
    let defaults = json!({"enabled": false, "runMonths": 6, "runLimit": 200, "historyMonths": 6});
    assert_eq!(get().await, defaults);
    let put = async |body: Value| app.browse(&admin, Method::PUT, path, Some(body)).await;
    for wrong in [
        json!({"enabled": true, "runMonths": 0, "runLimit": 200, "historyMonths": 6}),
        json!({"enabled": true, "runMonths": 6, "runLimit": 20000, "historyMonths": 6}),
        json!({"enabled": true}),
    ] {
        let reply = put(wrong).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(get().await, defaults);
    let on = json!({"enabled": true, "runMonths": 3, "runLimit": 20, "historyMonths": 12});
    assert_eq!(put(on.clone()).await.status, StatusCode::NO_CONTENT);
    assert_eq!(get().await, on);
    let page = app
        .browse(&admin, Method::GET, "/config/retention", None)
        .await;
    assert!(
        page.text.contains("id=\"retention-settings\""),
        "{}",
        page.text
    );
    let history = app.db.store.audit_events(None, None, 10).await.unwrap();
    let entry = history.iter().find(|e| e.subject == "retention").unwrap();
    assert_eq!(entry.actor, "ada");
    assert!(
        entry.new.as_deref().unwrap().starts_with("on, "),
        "{entry:?}"
    );
    // A token publishes nothing here and the lists stay as they were.
    let (token, _) = app.db.team("red", &["shop"]).await;
    let publish = "/api/v1/services/shop/versions/1/endpoints";
    let reply = app.put(publish, &token, &openapi("shop")).await;
    assert!(reply.status.is_success());
}
