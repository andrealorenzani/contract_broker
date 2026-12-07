// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The sign-in and configuration pages: static HTML with one script that calls the JSON API. The
//! pages hold no server data; what a role may do is enforced by the API, not by the page.

use askama::Template;
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};

use crate::{
    api::AppState,
    session, splash,
    store::{Broker, DatabaseStatus, DatabaseView},
    web::{self, Menu},
};

/// Policy of the pages with a script: only the broker's own files and API.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
                   connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const SCRIPT: &str = include_str!("../static/app.js");
const STYLE: &str = include_str!("../static/style.css");

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    database: DatabaseView,
    menu: Menu,
}

#[derive(Template)]
#[template(path = "config.html")]
struct ConfigPage {
    database: DatabaseView,
    menu: Menu,
    /// The memory store may be chosen: the listener is loopback only.
    memory: bool,
}

#[derive(Template)]
#[template(path = "account.html")]
struct AccountPage {
    database: DatabaseView,
    menu: Menu,
}

#[derive(Template)]
#[template(path = "setup.html")]
struct SetupPage {
    database: DatabaseView,
    menu: Menu,
    memory: bool,
}

#[derive(Template)]
#[template(path = "map.html")]
struct MapPage {
    database: DatabaseView,
    menu: Menu,
}

#[derive(Template)]
#[template(path = "api.html")]
struct ApiPage {
    database: DatabaseView,
    menu: Menu,
}

/// Routes of the pages with a script and of the static files.
pub(crate) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/login", get(login::<S>))
        .route("/config", get(config::<S>))
        .route("/setup", get(setup::<S>))
        .route("/map", get(map::<S>))
        .route("/api", get(api::<S>))
        .route("/account", get(account::<S>))
        .route(
            "/static/app.js",
            get(async || asset("text/javascript; charset=utf-8", SCRIPT)),
        )
        .route(
            "/static/splash.js",
            get(async || asset("text/javascript; charset=utf-8", splash::SCRIPT)),
        )
        .route(
            "/static/splash_screen.png",
            get(async || asset("image/png", splash::IMAGE)),
        )
        .route(
            "/static/style.css",
            get(async || asset("text/css; charset=utf-8", STYLE)),
        )
}

async fn login<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    scripted(&LoginPage {
        database: session::database_view(state.store.as_ref(), &headers).await,
        menu: web::menu(state.store.as_ref(), &headers).await,
    })
}

async fn config<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    scripted(&ConfigPage {
        database: session::database_view(state.store.as_ref(), &headers).await,
        menu: web::menu(state.store.as_ref(), &headers).await,
        memory: memory_allowed(&state),
    })
}

fn memory_allowed<S>(state: &AppState<S>) -> bool {
    state
        .control
        .as_ref()
        .is_some_and(|control| control.memory_allowed())
}

/// The account page, for every signed-in account whatever its role; the script sends anyone
/// else to the sign-in page.
async fn account<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    scripted(&AccountPage {
        database: session::database_view(state.store.as_ref(), &headers).await,
        menu: web::menu(state.store.as_ref(), &headers).await,
    })
}

/// The first set-up, shown only while no database is connected.
async fn setup<S: Broker>(State(state): State<AppState<S>>) -> Response {
    match state.store.database_status() {
        DatabaseStatus::Connected(_) => Redirect::to("/config").into_response(),
        status => scripted(&SetupPage {
            database: DatabaseView::of(status, false),
            menu: Menu::default(),
            memory: memory_allowed(&state),
        }),
    }
}

/// The map: a page for signed-in readers, drawn by the script from the open API.
async fn map<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    if let Some(refused) = web::refusal(&state, &headers).await {
        return web::private(refused);
    }
    // `refusal` let only a signed-in reader through.
    scripted(&MapPage {
        database: DatabaseView::of(state.store.database_status(), true),
        menu: web::menu(state.store.as_ref(), &headers).await,
    })
}

/// The endpoint listing: a page for signed-in readers, filled by the script from the open API.
async fn api<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    if let Some(refused) = web::refusal(&state, &headers).await {
        return web::private(refused);
    }
    scripted(&ApiPage {
        database: DatabaseView::of(state.store.database_status(), true),
        menu: web::menu(state.store.as_ref(), &headers).await,
    })
}

pub(crate) fn scripted<T: Template>(template: &T) -> Response {
    let headers = [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (headers, web::page(StatusCode::OK, template)).into_response()
}

/// A file embedded in the binary, cached for an hour.
fn asset(content_type: &'static str, content: impl IntoResponse) -> Response {
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::CACHE_CONTROL, "max-age=3600"),
    ];
    (headers, content).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::DatabaseInfo;

    fn connected() -> DatabaseView {
        view(true)
    }

    fn view(signed_in: bool) -> DatabaseView {
        let info = DatabaseInfo {
            engine: crate::model::Engine::Postgres,
            host: "db.internal".into(),
            port: 5432,
            name: Some("contracts_db".into()),
            user: "dbuser".into(),
        };
        DatabaseView::of(DatabaseStatus::Connected(info), signed_in)
    }

    fn pages() -> Vec<String> {
        vec![
            crate::web::TeamPage {
                database: connected(),
                menu: Menu::default(),
                team: "red".into(),
                services: Vec::new(),
                others: Some(vec![("billing".into(), None)]),
            }
            .render()
            .unwrap(),
            LoginPage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
            ConfigPage {
                database: connected(),
                menu: Menu::default(),
                memory: true,
            }
            .render()
            .unwrap(),
            AccountPage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
            ApiPage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
            SetupPage {
                database: connected(),
                menu: Menu::default(),
                memory: true,
            }
            .render()
            .unwrap(),
            MapPage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
        ]
    }

    // covers: REQ-131, REQ-132, REQ-133
    #[test]
    fn every_page_holds_the_splash_dialog_with_the_version_on_the_picture() {
        for html in pages() {
            for text in [
                "<dialog id=\"splash\"",
                &format!("data-version=\"{}\"", splash::VERSION),
                &format!("Version {}", splash::VERSION),
                "src=\"/static/splash_screen.png\"",
                "loading=\"lazy\"",
                "data-close",
            ] {
                assert!(html.contains(text), "{text}: {html}");
            }
        }
        // The configuration page uses the same dialog and the same script as the others.
        let config = ConfigPage {
            database: connected(),
            menu: Menu::default(),
            memory: false,
        }
        .render()
        .unwrap();
        assert!(config.contains("<dialog id=\"splash\""));
        assert!(config.contains("/static/splash.js"));
        // The text rectangle (66,1341)-(945,1449) of the 1015 x 1511 picture, in percent.
        let percent = |part: f64, whole: f64| format!("{:.2}%", part * 100.0 / whole);
        for (name, value) in [
            ("left", percent(66.0, 1015.0)),
            ("top", percent(1341.0, 1511.0)),
            ("width", percent(945.0 - 66.0, 1015.0)),
            ("height", percent(1449.0 - 1341.0, 1511.0)),
        ] {
            assert!(
                STYLE.contains(&format!("{name}: {value};")),
                "{name} {value}"
            );
        }
        assert!(STYLE.contains("aspect-ratio: 1015 / 1511"));
    }

    // covers: REQ-131, REQ-132
    #[test]
    fn the_splash_lists_the_changes_or_welcomes_the_first_version() {
        let page = ConfigPage {
            database: connected(),
            menu: Menu::default(),
            memory: false,
        }
        .render()
        .unwrap();
        if splash::changes().is_empty() {
            assert!(page.contains("Welcome to the first version."));
            assert!(!page.contains("splash-changes"));
        } else {
            assert!(page.contains("What changed"));
            let escape = |text: &str| {
                text.replace('&', "&#38;")
                    .replace('<', "&#60;")
                    .replace('>', "&#62;")
                    .replace('"', "&#34;")
                    .replace('\'', "&#39;")
            };
            for change in splash::changes() {
                assert!(
                    page.contains(&format!("<li>{}</li>", escape(change))),
                    "{change}"
                );
            }
        }
    }

    // covers: REQ-131
    #[test]
    fn the_splash_script_remembers_the_version_and_shows_nothing_without_storage() {
        for text in [
            "\"contract-broker.splash\"",
            "getItem(KEY) === version",
            "showModal()",
            "addEventListener(\"close\"",
            "dialog.dataset.version",
        ] {
            assert!(splash::SCRIPT.contains(text), "{text}");
        }
        // A browser without usable storage shows nothing.
        assert!(splash::SCRIPT.contains("} catch (error) {\n    return;"));
        for sink in ["innerHTML", "eval(", "document.write", "fetch("] {
            assert!(!splash::SCRIPT.contains(sink), "{sink}");
        }
    }

    // covers: REQ-051, REQ-062, REQ-077
    #[test]
    fn hidden_database_fields_stay_disabled_and_a_refused_filter_empties_the_list() {
        // Enabled hidden fields are still checked by the browser, which then sends nothing.
        assert!(!SCRIPT.contains("field.disabled = fixed;\n    for"));
        assert!(!SCRIPT.contains("of target.elements) field.disabled = fixed"));
        assert!(SCRIPT.contains("of target.elements) field.disabled = true"));
        assert!(SCRIPT.contains("byId(\"api-rows\").replaceChildren();"));
        assert!(STYLE.contains("[hidden] { display: none !important; }"));
    }

    // covers: REQ-081
    #[test]
    fn a_team_is_removed_only_with_its_name_typed_again() {
        for text in [
            "\"type \" + team.name + \" to remove\"",
            "if (typed !== team.name)",
            "byId(\"assign-service\")",
        ] {
            assert!(SCRIPT.contains(text), "{text}");
        }
        assert!(!SCRIPT.contains("\"Remove the team "));
    }

    // covers: REQ-071
    #[test]
    fn the_set_up_screen_offers_the_unencrypted_opt_out() {
        let setup = SetupPage {
            database: connected(),
            menu: Menu::default(),
            memory: true,
        }
        .render()
        .unwrap();
        // Unchecked by default, and sent as the boolean the settings expect.
        assert!(setup.contains(r#"<input name="allow_unencrypted" type="checkbox">"#));
        assert!(SCRIPT.contains(r#"fields.allow_unencrypted = true"#));
    }

    #[test]
    fn the_pages_have_no_inline_script_and_the_script_writes_text_only() {
        // covers: REQ-039
        for html in pages() {
            // The page script and the splash script, both files of the broker.
            assert_eq!(html.matches("<script").count(), 2, "{html}");
            assert!(html.contains("<script src=\"/static/app.js\" defer></script>"));
            assert!(html.contains("<script src=\"/static/splash.js\" defer></script>"));
            assert!(
                !html.contains(" onclick=") && !html.contains(" style="),
                "{html}"
            );
        }
        for sink in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "eval(",
            "document.write",
        ] {
            assert!(!SCRIPT.contains(sink), "{sink}");
        }
    }

    #[test]
    fn every_element_the_script_looks_up_exists_in_a_page() {
        let pages = pages().concat();
        let ids: Vec<&str> = SCRIPT
            .split("byId(\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert!(ids.len() > 10, "{ids:?}");
        for id in ids {
            assert!(pages.contains(&format!("id=\"{id}\"")), "{id}");
        }
    }

    #[test]
    fn the_script_calls_every_configuration_route() {
        // covers: REQ-039
        for route in [
            "\"/session\"",
            "\"/session/password\"",
            "\"/accounts\"",
            "\"/admin/users\"",
            "\"/admin/users/\"",
            "\"/role\"",
            "\"/disabled\"",
            "\"/password\"",
            "\"/admin/teams\"",
            "\"/admin/teams/\"",
            "\"/teams\"",
            "\"/endpoints\"",
            "\"/token\"",
            "\"/admin/settings\"",
            "\"/admin/settings/running\"",
            "\"/admin/settings/startup\"",
            "\"/admin/certificates\"",
            "\"/admin/certificates/renew\"",
            "\"/admin/certificates/reload\"",
            "\"/admin/services/\"",
            "\"/team\"",
        ] {
            assert!(SCRIPT.contains(route), "{route}");
        }
    }

    // covers: REQ-048, REQ-049
    #[test]
    fn the_banner_gives_details_only_when_signed_in_and_warns_without_a_database() {
        for html in pages() {
            assert!(
                html.contains("postgres dbuser@db.internal:5432/contracts_db"),
                "{html}"
            );
        }
        let login = |database| {
            let menu = Menu::default();
            LoginPage { database, menu }.render().unwrap()
        };
        let anonymous = login(view(false));
        assert!(anonymous.contains("Database: connected"), "{anonymous}");
        for detail in ["db.internal", "5432", "contracts_db", "dbuser"] {
            assert!(!anonymous.contains(detail), "{detail}: {anonymous}");
        }
        let status = DatabaseStatus::NotConnected {
            reason: "cannot reach dbuser@db.internal".into(),
        };
        for signed_in in [false, true] {
            let none = login(DatabaseView::of(status.clone(), signed_in));
            assert!(none.contains("class=\"no-database\""), "{none}");
            assert!(none.contains("No database is connected"), "{none}");
            assert_eq!(none.contains("db.internal"), signed_in, "{none}");
        }
    }

    // covers: REQ-047, REQ-055, REQ-056
    #[test]
    fn the_map_page_has_a_legend_and_the_script_draws_the_lines() {
        let html = MapPage {
            database: connected(),
            menu: Menu::default(),
        }
        .render()
        .unwrap();
        for text in [
            "id=\"map\"",
            "Legend",
            "near the caller",
            "near the service called",
            "/static/app.js",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        for text in [
            "createElementNS",
            "\"/map\"",
            "\"/fault\"",
            "#setup=",
            "X-Setup-Token",
            "history.replaceState",
            "\"/setup/database\"",
            "\"/admin/settings/database\"",
        ] {
            assert!(SCRIPT.contains(text), "{text}");
        }
    }

    // covers: REQ-074, REQ-075, REQ-077
    #[test]
    fn the_map_groups_by_team_and_offers_its_filters() {
        let map = MapPage {
            database: connected(),
            menu: Menu::default(),
        }
        .render()
        .unwrap();
        for text in [
            "Faulty",
            "Impacted",
            "Healthy",
            "name=\"faulty\"",
            "name=\"impacted\"",
            "name=\"healthy\"",
            "<select name=\"team\"",
            "name=\"name\" type=\"search\"",
            "id=\"map-state\"",
        ] {
            assert!(map.contains(text), "{text}: {map}");
        }
        for text in [
            "function filterMap(data, filters)",
            "function describeFilters(filters)",
            "function groupByTeam(services)",
            "\"No team\"",
            "\"/api?service=\"",
            "Filters on: ",
        ] {
            assert!(SCRIPT.contains(text), "{text}");
        }
    }

    // covers: REQ-062, REQ-064
    #[test]
    fn the_set_up_offers_every_engine_and_memory_only_on_loopback() {
        let page = |memory| {
            SetupPage {
                database: connected(),
                menu: Menu::default(),
                memory,
            }
            .render()
            .unwrap()
        };
        let offered = page(true);
        for engine in crate::model::Engine::ALL {
            assert!(offered.contains(&format!("value=\"{engine}\"")), "{engine}");
        }
        assert!(offered.contains("memory (no database server)"));
        assert!(!page(false).contains("memory (no database server)"));
        assert!(!offered.contains("secret_access_key"), "{offered}");
    }

    // covers: REQ-098
    #[test]
    fn the_settings_page_offers_memory_only_on_loopback() {
        let page = |memory| {
            ConfigPage {
                database: connected(),
                menu: Menu::default(),
                memory,
            }
            .render()
            .unwrap()
        };
        assert!(page(true).contains("memory (no database server)"));
        assert!(!page(false).contains("memory (no database server)"));
    }
}
