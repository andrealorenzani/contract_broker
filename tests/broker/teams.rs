// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Registration and ownership, the team and endpoint reads, the new pages, accounts created by
//! an administrator and the rule for plain connections from other machines.

use std::net::SocketAddr;

use axum::{
    body::Body,
    http::{Method, StatusCode, header},
};
use contract_broker::store::Actor;
use contract_broker::{
    model::Role,
    store::AdminStore,
    transport::{self, HostNames},
};
use serde_json::{Value, json};

use crate::support::{App, PASSWORD, Reply, openapi};

async fn register(app: &App, token: &str, service: &str, body: Value) -> Reply {
    let path = format!("/api/v1/services/{service}/registration");
    app.put(&path, token, &body).await
}

async fn page(app: &App, browser: &crate::support::Browser, path: &str) -> Reply {
    app.browse(browser, Method::GET, path, None).await
}

// covers: REQ-004, REQ-031, REQ-053, REQ-072
#[tokio::test]
async fn a_registration_creates_claims_or_refuses() {
    let app = App::new().await;
    let (red, _) = app.db.team("red", &[]).await;
    let (blue, blue_id) = app.db.team("blue", &[]).await;
    for (token, service, body, status) in [
        (&red, "billing", json!({"alias": "Billing"}), 201),
        (&red, "billing", json!({}), 204),
        (&red, "billing", json!({"alias": "Invoices"}), 204),
        (&blue, "billing", json!({}), 403),
        (&blue, "shop", json!({"alias": "Invoices"}), 409),
        (&blue, "shop", json!({"alias": "billing"}), 409),
        (&blue, "Invoices", json!({}), 409),
        (&blue, "a%20b", json!({}), 422),
        (&blue, "shop", json!({"alias": "a b"}), 422),
        (&blue, "shop", json!({"owner": "red"}), 422),
        (&blue, "shop", json!({}), 201),
    ] {
        let reply = register(&app, token, service, body.clone()).await;
        assert_eq!(
            reply.status.as_u16(),
            status,
            "{service} {body}: {}",
            reply.text
        );
    }
    // An empty body is a registration without alias.
    let empty = app
        .send(
            Method::PUT,
            "/api/v1/services/shop/registration",
            Some(&blue),
            Body::empty(),
        )
        .await;
    assert_eq!(empty.status, StatusCode::NO_CONTENT, "{}", empty.text);
    let anonymous = app
        .send(Method::PUT, "/api/v1/services/new/registration", None, "{}")
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert!(app.db.store.revoke_token(blue_id).await.unwrap());
    let revoked = register(&app, &blue, "other", json!({})).await;
    assert_eq!(revoked.status, StatusCode::UNAUTHORIZED);

    // A service made only by an alias has no owner: no write until it is claimed.
    use contract_broker::store::MapStore;
    let name = "loose".parse().unwrap();
    let alias = "Loose".parse().unwrap();
    app.db
        .store
        .set_alias(&name, Some(&alias), None)
        .await
        .unwrap();
    let path = "/api/v1/services/loose/versions/1/endpoints";
    let unowned = app.put(path, &red, &openapi("x")).await;
    assert_eq!(unowned.status, StatusCode::FORBIDDEN, "{}", unowned.text);
    let claimed = register(&app, &red, "loose", json!({})).await;
    assert_eq!(claimed.status, StatusCode::CREATED);
    let written = app.put(path, &red, &openapi("x")).await;
    assert_eq!(written.status, StatusCode::NO_CONTENT);

    let services = app.get("/api/v1/services").await.json();
    let owners: Vec<(&str, &str)> = services["services"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["name"].as_str().unwrap(), s["team"].as_str().unwrap()))
        .collect();
    assert_eq!(
        owners,
        [("billing", "red"), ("loose", "red"), ("shop", "blue")]
    );
    let map = app.get("/api/v1/map").await.json();
    assert_eq!(map["services"][2]["team"], "blue", "{map}");
}

// covers: REQ-006, REQ-073, REQ-215
#[tokio::test]
async fn teams_are_listed_with_their_services_and_have_pages_and_a_menu() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &["billing", "audit"]).await;
    app.db.team("blue", &[]).await;
    app.db.team("gone", &["old"]).await;
    app.db
        .store
        .remove_team(&"gone".parse().unwrap(), &Actor::Operator)
        .await
        .unwrap();
    app.publish_endpoints(&token, "billing", "2.1").await;

    let listed = app.get("/api/v1/teams").await.json();
    assert_eq!(
        listed,
        json!({"teams": [
            {"name": "blue", "services": []},
            {"name": "red", "services": ["audit", "billing"]}
        ]})
    );
    let red = app.get("/api/v1/teams/red").await.json();
    assert_eq!(red["services"], json!(["audit", "billing"]));
    for (path, status) in [
        ("/api/v1/teams/gone", 404),
        ("/api/v1/teams/nobody", 404),
        ("/api/v1/teams/a%20b", 422),
    ] {
        assert_eq!(app.get(path).await.status.as_u16(), status, "{path}");
    }

    for path in ["/teams", "/teams/red", "/api", "/api/reference", "/map"] {
        assert_eq!(app.get(path).await.status, StatusCode::SEE_OTHER, "{path}");
    }
    let reader = app.signed_in("rita", Role::Reader).await;
    let all = page(&app, &reader, "/teams").await;
    assert_eq!(all.status, StatusCode::OK);
    assert!(all.text.contains("href=\"/teams/blue\""), "{}", all.text);
    assert!(!all.text.contains("gone"), "{}", all.text);
    // The team page is the tree with that team open (REQ-215 supersedes REQ-073).
    let moved = page(&app, &reader, "/teams/red").await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER);
    assert_eq!(moved.headers[header::LOCATION], "/teams?team=red#team-red");
    let tree = page(&app, &reader, "/teams?team=red").await;
    for text in [
        "<details class=\"node\" id=\"team-red\" open>",
        "href=\"/services/billing\"",
        "version 2.1",
        "href=\"/services/audit\"",
        "href=\"/apis/billing/billing\"",
    ] {
        assert!(tree.text.contains(text), "{text}: {}", tree.text);
    }
    assert!(
        !tree.text.contains("id=\"team-blue\" open"),
        "{}",
        tree.text
    );

    // The menu: Teams before Map, the team names in it, the user name linking to the account.
    let home = page(&app, &reader, "/").await.text;
    let at = |text: &str| home.find(text).unwrap_or_else(|| panic!("{text}: {home}"));
    assert!(at("#i-team\"/></svg>Teams</summary>") < at("href=\"/map\""));
    assert!(at("href=\"/map\"") < at("href=\"/api\""));
    at("href=\"/teams/red\"");
    at("<a class=\"user\" href=\"/account\">");
    at("#i-user\"/></svg>rita</a>");
    assert!(!home.contains("href=\"/config\""), "{home}");
    let writer = app.signed_in("walter", Role::Writer).await;
    let home = page(&app, &writer, "/").await.text;
    assert!(home.contains("<a href=\"/config\">"), "{home}");
    assert!(home.contains("#i-config\"/></svg>Configuration</a>"));
    assert!(!home.contains("Account and configuration"));

    // An account without a role sees its own account page and no menu entry.
    let nobody = app.signed_in("norole", Role::Untrusted).await;
    let account = page(&app, &nobody, "/account").await;
    assert_eq!(account.status, StatusCode::OK);
    assert!(account.text.contains("#i-user\"/></svg>norole</a>"));
    assert!(!account.text.contains("Teams</summary>"));
    assert_eq!(
        page(&app, &nobody, "/teams").await.status,
        StatusCode::FORBIDDEN
    );
}

// covers: REQ-007, REQ-076
#[tokio::test]
async fn endpoints_are_listed_with_filters_that_combine_and_a_limit() {
    let app = App::new().await;
    let (red, _) = app.db.team("red", &["billing", "silent"]).await;
    let (blue, _) = app.db.team("blue", &["shop"]).await;
    let document = |paths: Value| json!({"openapi": "3.0.3", "info": {"title": "t", "version": "1"}, "paths": paths});
    for (token, service, version, paths) in [
        (&red, "billing", "1", json!({"/old": {"get": {}}})),
        (
            &red,
            "billing",
            "2",
            json!({"/Invoices/{id}": {"get": {"summary": "one invoice"}, "delete": {}}}),
        ),
        (&blue, "shop", "7", json!({"/carts": {"post": {}}})),
    ] {
        let path = format!("/api/v1/services/{service}/versions/{version}/endpoints");
        let reply = app.put(&path, token, &document(paths)).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }
    let list = async |query: &str| {
        let reply = app.get(&format!("/api/v1/endpoints{query}")).await;
        assert_eq!(reply.status, StatusCode::OK, "{query}: {}", reply.text);
        reply.json()
    };
    let rows = |listing: &Value| -> Vec<String> {
        listing["endpoints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let text = |key: &str| row[key].as_str().unwrap().to_owned();
                format!(
                    "{} {} {} {}",
                    text("service"),
                    text("version"),
                    text("method"),
                    text("path")
                )
            })
            .collect()
    };
    let all = list("").await;
    assert_eq!(
        rows(&all),
        [
            "billing 2 DELETE /Invoices/{id}",
            "billing 2 GET /Invoices/{id}",
            "shop 7 POST /carts"
        ]
    );
    assert_eq!(all["truncated"], false);
    let one = &all["endpoints"][1];
    assert_eq!(one["team"], "red");
    assert_eq!(one["summary"], "one invoice");
    assert_eq!(
        one["document"],
        "/api/v1/services/billing/versions/2/endpoints"
    );
    for (query, expected) in [
        ("?service=shop", 1),
        ("?team=red", 2),
        ("?method=get", 1),
        ("?path=INVOICE", 2),
        ("?version=1", 1),
        ("?team=red&method=DELETE&path=invoices", 1),
        ("?team=blue&service=billing", 0),
        ("?service=nobody", 0),
        ("?team=nobody", 0),
        ("?service=&team=&method=&path=&version=", 3),
    ] {
        assert_eq!(rows(&list(query).await).len(), expected, "{query}");
    }
    for query in ["?method=FETCH", "?version=a%20b"] {
        let reply = app.get(&format!("/api/v1/endpoints{query}")).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
    let many: serde_json::Map<String, Value> = (0..1001)
        .map(|n| (format!("/p{n:04}"), json!({"get": {}})))
        .collect();
    let path = "/api/v1/services/silent/versions/1/endpoints";
    let reply = app.put(path, &red, &document(many.into())).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let full = list("").await;
    assert_eq!(full["endpoints"].as_array().unwrap().len(), 1000);
    assert_eq!(full["truncated"], true);

    // The page is a table with no filter (REQ-216 supersedes REQ-077); the rows are in navigation.rs.
    let reader = app.signed_in("rita", Role::Reader).await;
    let shown = page(&app, &reader, "/api?service=billing").await;
    assert_eq!(shown.status, StatusCode::OK);
    assert!(
        shown.text.contains("<th>Last changed</th>"),
        "{}",
        shown.text
    );
    for field in ["service", "team", "method", "path", "version"] {
        assert!(
            !shown.text.contains(&format!("name=\"{field}\"")),
            "{field}"
        );
    }
}

// covers: REQ-036, REQ-039, REQ-078, REQ-079
#[tokio::test]
async fn an_administrator_creates_accounts_with_a_temporary_password() {
    let app = App::new().await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let writer = app.signed_in("walter", Role::Writer).await;
    let body = json!({"username": "nina", "password": PASSWORD, "role": "reader"});
    let create = async |browser, body: Value| {
        app.browse(browser, Method::POST, "/api/v1/admin/users", Some(body))
            .await
    };
    let refused = create(&writer, body.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let made = create(&admin, body.clone()).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.text);
    assert_eq!(made.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(create(&admin, body).await.status, StatusCode::CONFLICT);
    for bad in [
        json!({"username": "a b", "password": PASSWORD, "role": "reader"}),
        json!({"username": "otto", "password": "short", "role": "reader"}),
        json!({"username": "otto", "password": PASSWORD, "role": "root"}),
        json!({"username": "otto", "password": PASSWORD}),
    ] {
        let reply = create(&admin, bad.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
    let nina = app.sign_in("nina", PASSWORD).await;
    assert_eq!(nina.json()["must_change_password"], true, "{}", nina.text);
    // Until it is changed every page leads to the account page.
    let browser = crate::support::Browser::of(&nina);
    let moved = page(&app, &browser, "/map").await;
    assert_eq!(moved.headers[header::LOCATION], "/account");
    let account = page(&app, &browser, "/account").await;
    assert!(account.text.contains("id=\"change-password\""));
}

// covers: REQ-040, REQ-078, REQ-171
#[tokio::test]
async fn each_configuration_area_is_a_page_of_its_own_for_who_may_see_it() {
    let app = App::new().await;
    let areas = [
        ("teams", "Teams"),
        ("users", "Users"),
        ("running", "Running settings"),
        ("database", "Database"),
        ("startup", "Start-up settings"),
        ("certificates", "Certificates"),
    ];
    let admin = app.signed_in("chief", Role::Admin).await;
    let writer = app.signed_in("walter", Role::Writer).await;
    let reader = app.signed_in("rita", Role::Reader).await;
    let nobody = app.signed_in("norole", Role::Untrusted).await;

    for (browser, entry) in [(&admin, "teams"), (&writer, "teams")] {
        let reply = page(&app, browser, "/config").await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER);
        assert_eq!(reply.headers[header::LOCATION], format!("/config/{entry}"));
    }
    for browser in [&reader, &nobody] {
        let reply = page(&app, browser, "/config").await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
        assert!(reply.text.contains("Your role has nothing to configure."));
    }
    for (area, title) in areas {
        let path = format!("/config/{area}");
        let reply = page(&app, &admin, &path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        let heading = format!("<h1>{title}</h1>");
        assert!(reply.text.contains(&heading), "{path}: {}", reply.text);
        assert!(!reply.text.contains(">Configuration</h"), "{path}");
        let marked = format!("<a href=\"{path}\" aria-current=\"page\">");
        assert!(reply.text.contains(&marked), "{path}: {}", reply.text);
        assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");

        // The broker refuses the area itself, not only its link.
        let allowed = area == "teams";
        for (browser, may) in [(&writer, allowed), (&reader, false), (&nobody, false)] {
            let reply = page(&app, browser, &path).await;
            let expected = if may {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            };
            assert_eq!(reply.status, expected, "{path}");
            assert_eq!(reply.text.contains(&heading), may, "{path}");
        }
        let anonymous = app.get(&path).await;
        assert_eq!(anonymous.headers[header::LOCATION], "/login", "{path}");
    }
    // A writer is offered the one area only.
    let seen = page(&app, &writer, "/config/teams").await.text;
    assert!(!seen.contains("href=\"/config/users\""), "{seen}");
    let unknown = page(&app, &admin, "/config/nothing").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

// covers: REQ-171
#[tokio::test]
async fn teams_and_history_list_their_areas_in_a_side_menu() {
    let app = App::new().await;
    app.db.team("red", &["billing"]).await;
    app.db.team("blue", &[]).await;
    let reader = app.signed_in("rita", Role::Reader).await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let current = |path: &str| format!("<a href=\"{path}\" aria-current=\"page\">");

    for path in ["/teams"] {
        let text = page(&app, &reader, path).await.text;
        assert!(text.contains("class=\"side\""), "{path}: {text}");
        assert!(text.contains(&current(path)), "{path}: {text}");
        assert!(text.contains("href=\"/teams/blue\""), "{path}");
    }

    let moved = page(&app, &reader, "/history").await;
    assert_eq!(moved.status, StatusCode::SEE_OTHER);
    assert_eq!(moved.headers[header::LOCATION], "/history/outages");
    let areas = [
        ("/history/outages", "Outages and faulty marks"),
        ("/history/broken", "Broken contracts"),
        ("/history/changes", "Configuration changes"),
    ];
    for (path, title) in areas {
        let reply = page(&app, &admin, path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        assert!(
            reply.text.contains(&current(path)),
            "{path}: {}",
            reply.text
        );
        for (_, other) in areas {
            let heading = format!("<h1>{other}</h1>");
            assert_eq!(
                reply.text.contains(&heading),
                other == title,
                "{path} {other}"
            );
        }
    }
    // The configuration changes are for administrators, whatever the menu shows.
    let outages = page(&app, &reader, "/history/outages").await.text;
    assert!(!outages.contains("href=\"/history/changes\""), "{outages}");
    let refused = page(&app, &reader, "/history/changes").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

// covers: REQ-040
#[tokio::test]
async fn the_grant_routes_are_gone() {
    let app = App::new().await;
    let writer = app.signed_in("walter", Role::Writer).await;
    app.db.team("red", &[]).await;
    for method in [Method::PUT, Method::DELETE] {
        let path = "/api/v1/admin/teams/red/services/billing";
        let reply = app.browse(&writer, method, path, None).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.text);
    }
}

// covers: REQ-044, REQ-045
#[tokio::test]
async fn the_plain_listener_of_this_machine_gives_every_route_and_checks_the_host() {
    let app = App::new().await;
    let (token, _) = app.db.team("red", &[]).await;
    let reader = app.signed_in("rita", Role::Reader).await;
    let address: SocketAddr = "127.0.0.1:8080".parse().unwrap();
    let local = transport::plain_router(app.router.clone(), address, HostNames::default());
    let send = async |method: Method, path: &str, extra: &[(&str, &str)], body: String| {
        use tower::ServiceExt;
        let mut request = axum::http::Request::builder().method(method).uri(path);
        for (name, value) in extra {
            request = request.header(*name, *value);
        }
        let response = local
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    };
    let bearer = format!("Bearer {token}");
    let auth = [
        ("authorization", bearer.as_str()),
        ("host", "127.0.0.1:8080"),
    ];
    let registration = "/api/v1/services/billing/registration";
    let (status, text) = send(Method::PUT, registration, &auth, "{}".into()).await;
    assert_eq!(status, StatusCode::CREATED, "{text}");
    let json = [
        ("content-type", "application/json"),
        ("cookie", reader.cookie.as_str()),
        ("host", "localhost:8080"),
    ];
    let credentials = json!({"username": "rita", "password": PASSWORD}).to_string();
    // The pages, the sign-in and the accounts are all served to this machine.
    let (status, _) = send(Method::GET, "/map", &json, String::new()).await;
    assert_eq!(status, StatusCode::OK);
    let (status, text) = send(Method::POST, "/api/v1/session", &json, credentials).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    let (status, _) = send(Method::GET, "/api/v1/status", &json, String::new()).await;
    assert_eq!(status, StatusCode::OK);
    // A name that is not the listener's own is refused.
    let evil = [("host", "evil.example")];
    let (status, text) = send(Method::GET, "/api/v1/services", &evil, String::new()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(text.contains("forbidden_host"), "{text}");
}

// covers: REQ-036, REQ-069, REQ-070, REQ-081, REQ-082
#[tokio::test]
async fn an_administrator_moves_a_service_and_a_removal_takes_the_services() {
    let app = App::new().await;
    let (red, _) = app.db.team("red", &["billing", "audit"]).await;
    let (blue, _) = app.db.team("blue", &[]).await;
    app.publish_endpoints(&red, "billing", "1").await;
    let run = json!({"environment": "prod", "outcome": "fail", "findings": [
        {"check": "broken_contract", "status": "fail", "message": "gone wrong"}
    ]});
    let path = "/api/v1/services/audit/versions/1/verifications";
    assert_eq!(app.post(path, &red, &run).await.status, StatusCode::CREATED);
    let fault = "/api/v1/services/audit/fault";
    let marked = app
        .send(Method::PUT, fault, Some(&red), Body::empty())
        .await;
    assert_eq!(marked.status, StatusCode::NO_CONTENT, "{}", marked.text);

    let writer = app.signed_in("walter", Role::Writer).await;
    let admin = app.signed_in("chief", Role::Admin).await;
    let assign = async |browser, service: &str, team: &str| {
        let path = format!("/api/v1/admin/services/{service}/team");
        app.browse(browser, Method::PUT, &path, Some(json!({"team": team})))
            .await
    };
    // Only an administrator gets the form in the tree, and only then has the page a script.
    let seen = page(&app, &writer, "/teams").await;
    assert!(!seen.text.contains("move-service"), "{}", seen.text);
    assert!(!seen.text.contains("/static/app.js"), "{}", seen.text);
    let seen = page(&app, &admin, "/teams").await;
    for text in [
        "class=\"move-service\" data-service=\"billing\"",
        "<option>blue</option>",
        "<script src=\"/static/app.js\" defer></script>",
    ] {
        assert!(seen.text.contains(text), "{text}: {}", seen.text);
    }
    let refused = assign(&writer, "billing", "blue").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text);
    for (service, team) in [("nothing", "blue"), ("billing", "nobody")] {
        let reply = assign(&admin, service, team).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{service} {team}");
    }
    let moved = assign(&admin, "billing", "blue").await;
    assert_eq!(moved.status, StatusCode::NO_CONTENT, "{}", moved.text);
    let endpoints = "/api/v1/services/billing/versions/2/endpoints";
    let former = app.put(endpoints, &red, &openapi("x")).await;
    assert_eq!(former.status, StatusCode::FORBIDDEN, "{}", former.text);
    app.publish_endpoints(&blue, "billing", "2").await;
    let versions = app.get("/api/v1/services/billing/versions").await.json();
    assert_eq!(versions["versions"].as_array().unwrap().len(), 2);

    let removed = app
        .browse(&writer, Method::DELETE, "/api/v1/admin/teams/red", None)
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT, "{}", removed.text);
    assert_eq!(
        app.get("/api/v1/teams/red").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get("/api/v1/services/audit/versions").await.status,
        StatusCode::NOT_FOUND
    );
    let dead = app.put(endpoints, &red, &openapi("x")).await;
    assert_eq!(dead.status, StatusCode::UNAUTHORIZED, "{}", dead.text);
    let broken = app
        .get("/api/v1/history/broken-contracts?service=audit")
        .await
        .json();
    assert_eq!(
        broken["brokenContracts"][0]["findings"][0]["message"],
        "gone wrong"
    );
    let outages = app
        .get("/api/v1/history/outages?service=audit")
        .await
        .json();
    assert_eq!(outages["outages"][0]["actor"], "red", "{outages}");
    let history = page(&app, &admin, "/history/broken").await.text;
    assert!(
        history.contains("gone wrong") && history.contains("audit"),
        "{history}"
    );
    // Nothing edits or deletes an entry.
    for path in [
        "/api/v1/history/outages",
        "/api/v1/history/broken-contracts",
    ] {
        let reply = app.browse(&admin, Method::DELETE, path, None).await;
        assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
    }
    // Another team's build registers the name anew, without anything of before.
    let anew = register(&app, &blue, "audit", json!({})).await;
    assert_eq!(anew.status, StatusCode::CREATED, "{}", anew.text);
    let runs = app.get("/api/v1/services/audit/verifications").await.json();
    assert_eq!(runs["verifications"], json!([]));
}
