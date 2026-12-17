// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The pages with a script: sign-in, set-up, account, configuration, map, API and API reference. They are HTML
//! whose scripts call the JSON API and hold no data of the store; what a role may do is enforced
//! by the API, and the configuration areas are also refused here.

use askama::Template;
use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};

use crate::{
    api::AppState,
    model::{Engine, Role},
    rights::{self, Right},
    session, splash,
    store::{Broker, DatabaseStatus, DatabaseView},
    web::{self, Menu},
};

/// Policy of the pages with a script: only the broker's own files and API.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
                   connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The scripts: the shared helpers and one per page that needs more.
const SCRIPTS: [(&str, &str); 7] = [
    ("/static/app.js", include_str!("../static/app.js")),
    ("/static/account.js", include_str!("../static/account.js")),
    ("/static/api.js", include_str!("../static/api.js")),
    ("/static/config.js", include_str!("../static/config.js")),
    ("/static/map.js", include_str!("../static/map.js")),
    (
        "/static/reference.js",
        include_str!("../static/reference.js"),
    ),
    ("/static/service.js", include_str!("../static/service.js")),
];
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
    /// The area shown, as in its address.
    area: &'static str,
    title: &'static str,
    /// The memory store may be chosen: the listener is loopback only.
    memory: bool,
}

/// The areas of the configuration, in the order of the side menu: address, name, icon and the
/// right it needs. The API checks the same rights on every call.
const AREAS: [(&str, &str, &str, Right); 7] = [
    ("teams", "Teams", "team", Right::ManageTeams),
    ("users", "Users", "user", Right::ManageUsers),
    ("running", "Running settings", "gear", Right::ViewSettings),
    ("database", "Database", "db", Right::ViewSettings),
    ("startup", "Start-up settings", "power", Right::ViewSettings),
    ("certificates", "Certificates", "cert", Right::ViewSettings),
    ("retention", "Retention", "history", Right::ViewSettings),
];

/// The side menu of the configuration for a role.
fn config_areas(role: Role, current: &str) -> Vec<web::Area> {
    AREAS
        .iter()
        .filter(|(.., right)| rights::allows(role, *right))
        .map(|(slug, label, icon, _)| web::Area {
            href: format!("/config/{slug}"),
            label: (*label).into(),
            icon,
            current: *slug == current,
        })
        .collect()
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
    /// The account may import API files.
    may_import: bool,
    /// The rows of the table.
    rows: Vec<crate::web::navigation::ApiRowView>,
    /// The one service the table is limited to, from the address.
    only: Option<String>,
}

#[derive(Template)]
#[template(path = "reference.html")]
struct ReferencePage {
    database: DatabaseView,
    menu: Menu,
}

/// Routes of the pages with a script and of the static files.
pub(crate) fn routes<S: Broker>() -> Router<AppState<S>> {
    let scripts = SCRIPTS
        .into_iter()
        .fold(Router::new(), |router, (path, script)| {
            router.route(
                path,
                get(async move || asset("text/javascript; charset=utf-8", script)),
            )
        });
    scripts
        .route("/login", get(login::<S>))
        .route("/config", get(config::<S>))
        .route("/config/{area}", get(config_area::<S>))
        .route("/setup", get(setup::<S>))
        .route("/map", get(map::<S>))
        .route("/api", get(api::<S>))
        .route("/api/reference", get(reference::<S>))
        .route("/account", get(account::<S>))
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

/// The configuration entry: on to the first area the role allows.
async fn config<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    // Every role that configures anything manages the teams, the first area.
    let nothing = (StatusCode::OK, "Your role has nothing to configure.");
    web::private(
        match web::require(&state, &headers, Right::ManageTeams, nothing).await {
            Ok(_) => Redirect::to("/config/teams").into_response(),
            Err(refused) => refused,
        },
    )
}

/// One area of the configuration, for who has its right.
async fn config_area<S: Broker>(
    State(state): State<AppState<S>>,
    Path(area): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(&(area, title, _, right)) = AREAS.iter().find(|(slug, ..)| *slug == area) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let forbidden = (StatusCode::FORBIDDEN, "Your role does not allow this area");
    let session = match web::require(&state, &headers, right, forbidden).await {
        Ok(session) => session,
        Err(refused) => return web::private(refused),
    };
    let store = state.store.as_ref();
    let side = config_areas(session.role(), area);
    scripted(&ConfigPage {
        database: DatabaseView::of(store.database_status(), true),
        menu: web::menu(store, &headers).await.at("config", side),
        area,
        title,
        memory: memory_allowed(&state),
    })
}

/// The engines with a database of their own that this build offers (REQ-178): their setting
/// value and their name, in the order of the form.
pub(crate) fn server_engines() -> impl Iterator<Item = (&'static str, &'static str)> {
    Engine::ALL
        .into_iter()
        .filter(|engine| *engine != Engine::Memory && engine.compiled())
        .map(|engine| {
            let name = match engine {
                Engine::Postgres => "PostgreSQL",
                Engine::Mysql => "MySQL",
                Engine::Sqlite => "SQLite (a file)",
                Engine::Cassandra => "Cassandra",
                Engine::Dynamodb => "DynamoDB",
                Engine::Redis => "Redis",
                Engine::Memory => "memory",
            };
            (engine.as_str(), name)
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
        menu: web::menu(state.store.as_ref(), &headers)
            .await
            .at("map", Vec::new()),
    })
}

/// The service an address limits the table of APIs to.
#[derive(serde::Deserialize)]
struct Only {
    service: Option<String>,
}

/// The table of all APIs (REQ-216): server-rendered; only who may import API files gets a script,
/// for the button that adds an external API.
async fn api<S: Broker>(
    State(state): State<AppState<S>>,
    axum::extract::Query(only): axum::extract::Query<Only>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = web::refusal(&state, &headers).await {
        return web::private(refused);
    }
    let store = state.store.as_ref();
    let may_import = session::authenticate(store, &headers)
        .await
        .is_ok_and(|session| session.require(Right::ImportDefinitions).is_ok());
    let only = only.service.filter(|service| !service.is_empty());
    let rows = match web::navigation::api_rows(store, only.as_deref()).await {
        Ok(rows) => rows,
        Err(error) => return web::private(web::failure(store, &error)),
    };
    let found = ApiPage {
        may_import,
        rows,
        only,
        database: DatabaseView::of(store.database_status(), true),
        menu: web::menu(store, &headers).await.at("api", Vec::new()),
    };
    if may_import {
        scripted(&found)
    } else {
        web::private(web::page(StatusCode::OK, &found))
    }
}

/// The reference of one API: a page for signed-in readers, drawn by the script from the document
/// the open API returns.
async fn reference<S: Broker>(State(state): State<AppState<S>>, headers: HeaderMap) -> Response {
    if let Some(refused) = web::refusal(&state, &headers).await {
        return web::private(refused);
    }
    scripted(&ReferencePage {
        database: DatabaseView::of(state.store.database_status(), true),
        menu: web::menu(state.store.as_ref(), &headers)
            .await
            .at("api", Vec::new()),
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

    fn config_page(area: &'static str, memory: bool) -> String {
        let (_, title, ..) = AREAS.iter().find(|(slug, ..)| *slug == area).unwrap();
        ConfigPage {
            database: connected(),
            menu: Menu::default().at("config", config_areas(Role::Admin, area)),
            area,
            title,
            memory,
        }
        .render()
        .unwrap()
    }

    /// All the scripts together, as one text to search.
    fn script() -> String {
        SCRIPTS.map(|(_, text)| text).concat()
    }

    fn pages() -> Vec<String> {
        let config = AREAS.map(|(area, ..)| config_page(area, true));
        let mut pages = vec![
            crate::web::navigation::scripted_sample(connected()),
            LoginPage {
                database: connected(),
                menu: Menu::default(),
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
                may_import: true,
                rows: Vec::new(),
                only: None,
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
            ReferencePage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
            crate::web::service::tests::marking().render().unwrap(),
            MapPage {
                database: connected(),
                menu: Menu::default(),
            }
            .render()
            .unwrap(),
        ];
        pages.extend(config);
        pages
    }

    // covers: REQ-078, REQ-171
    #[test]
    fn each_area_page_holds_its_content_only_under_its_own_heading() {
        // One element that only that area has.
        let markers = [
            ("teams", "id=\"add-team\""),
            ("users", "id=\"add-user\""),
            ("running", "id=\"running-settings\""),
            ("database", "id=\"database-settings\""),
            ("startup", "id=\"startup-settings\""),
            ("certificates", "id=\"certificate-form\""),
            ("retention", "id=\"retention-settings\""),
        ];
        assert_eq!(markers.map(|(area, _)| area), AREAS.map(|(area, ..)| area));
        for (area, title, ..) in AREAS {
            let html = config_page(area, true);
            for (other, marker) in markers {
                assert_eq!(html.contains(marker), other == area, "{area} {marker}");
            }
            assert!(html.contains(&format!("<h1>{title}</h1>")), "{html}");
            assert_eq!(html.matches("<h1").count(), 1, "{html}");
            assert!(!html.contains(">Configuration</h"), "{html}");
            // The side menu lists every area and marks this one.
            for (slug, ..) in AREAS {
                let current = if slug == area {
                    " aria-current=\"page\""
                } else {
                    ""
                };
                let link = format!("<a href=\"/config/{slug}\"{current}>");
                assert!(html.contains(&link), "{area}: {link}");
            }
        }
        let writer = config_areas(Role::Writer, "teams");
        assert_eq!(writer.len(), 1);
        assert_eq!(writer[0].href, "/config/teams");
        for role in [Role::Reader, Role::Untrusted] {
            assert!(config_areas(role, "teams").is_empty(), "{role}");
        }
    }

    // covers: REQ-171
    #[test]
    fn every_icon_used_is_in_the_sprite_and_sits_beside_a_text() {
        let areas = AREAS.map(|(.., icon, _)| icon);
        let sprite = pages().concat();
        for icon in areas.into_iter().chain([
            "check", "cross", "warn", "alert", "map", "api", "history", "config", "team", "user",
            "link", "lock", "cert",
        ]) {
            assert!(
                sprite.contains(&format!("<symbol id=\"i-{icon}\"")),
                "{icon}"
            );
        }
        for html in pages() {
            for icon in html.split("<use href=\"#").skip(1) {
                let name = icon.split('"').next().unwrap();
                assert!(html.contains(&format!("<symbol id=\"{name}\"")), "{name}");
            }
            let used = html.matches("<use href=").count();
            let hidden = html
                .matches("<svg class=\"icon\" aria-hidden=\"true\">")
                .count();
            assert_eq!(used, hidden, "{html}");
        }
    }

    // covers: REQ-171
    #[test]
    fn the_styles_follow_the_system_theme_and_a_narrow_screen() {
        for text in [
            "color-scheme: light dark;",
            "@media (prefers-color-scheme: dark)",
            "@media (max-width: 720px)",
            "grid-template-columns: 220px minmax(0, 1fr)",
            ":focus-visible",
        ] {
            assert!(STYLE.contains(text), "{text}");
        }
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
        // A configuration page uses the same dialog and the same script as the others.
        let config = config_page("teams", false);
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
        let page = config_page("users", false);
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

    // covers: REQ-051, REQ-062
    #[test]
    fn hidden_database_fields_stay_disabled() {
        // Enabled hidden fields are still checked by the browser, which then sends nothing.
        let script = script();
        assert!(!script.contains("field.disabled = fixed;\n    for"));
        assert!(!script.contains("of target.elements) field.disabled = fixed"));
        assert!(script.contains("of target.elements) field.disabled = true"));
        assert!(STYLE.contains("[hidden] { display: none !important; }"));
    }

    // covers: REQ-081
    #[test]
    fn a_team_is_removed_only_with_its_name_typed_again() {
        for text in [
            "\"type \" + team.name + \" to remove\"",
            "if (typed !== team.name)",
            "form.move-service",
        ] {
            assert!(script().contains(text), "{text}");
        }
        assert!(!script().contains("\"Remove the team "));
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
        assert!(script().contains(r#"fields.allow_unencrypted = true"#));
    }

    #[test]
    fn the_pages_have_no_inline_script_and_the_scripts_write_text_only() {
        // covers: REQ-039
        for html in pages() {
            // Only files of the broker: the splash script, and on a page with more than reading
            // the shared helpers and one script of its own.
            let own = |path: &str| format!("<script src=\"{path}\" defer></script>");
            assert!(html.contains(&own("/static/splash.js")), "{html}");
            let scripts = SCRIPTS.iter().filter(|(path, _)| html.contains(&own(path)));
            let scripts: Vec<&str> = scripts.map(|(path, _)| *path).collect();
            assert_eq!(html.matches("<script").count(), scripts.len() + 1, "{html}");
            let helpers = scripts.first() == Some(&"/static/app.js");
            assert!(
                scripts.is_empty() || (helpers && scripts.len() == 2),
                "{html}"
            );
            // No inline code or style: the content policy would refuse both.
            for inline in [" onclick=", " onsubmit=", " style=", "<style"] {
                assert!(!html.contains(inline), "{inline}: {html}");
            }
        }
        for sink in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "eval(",
            "document.write",
        ] {
            assert!(!script().contains(sink), "{sink}");
        }
    }

    #[test]
    fn every_element_the_scripts_look_up_exists_in_a_page() {
        let pages = pages().concat();
        let script = script();
        let ids: Vec<&str> = script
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
    fn the_scripts_call_every_configuration_route() {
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
            assert!(script().contains(route), "{route}");
        }
    }

    // covers: REQ-167
    #[test]
    fn the_reference_refers_to_no_outside_address_and_writes_text_only() {
        let script = SCRIPTS
            .iter()
            .find(|(path, _)| *path == "/static/reference.js")
            .unwrap()
            .1;
        let page = include_str!("../templates/reference.html");
        for address in ["http://", "https://", "//fonts", "url("] {
            assert!(!script.contains(address), "{address}");
            assert!(!page.contains(address), "{address}");
        }
        // Only the broker's API is read, only references inside the document are followed, and
        // depth and size are bounded.
        for text in [
            "reference.startsWith(\"#/\")",
            "external reference, not loaded: ",
            "const MAX_DEPTH = ",
            "const MAX_ROWS = ",
            "const MAX_OPERATIONS = ",
            "\"/endpoints\"",
        ] {
            assert!(script.contains(text), "{text}");
        }
        assert!(
            !script.contains("fetch("),
            "reads go through the shared call"
        );
        assert!(!STYLE.contains("@import") && !STYLE.contains("url("));
    }

    // covers: REQ-187
    #[test]
    fn the_service_part_of_the_reference_has_four_buttons_and_no_such_link() {
        let page = include_str!("../templates/reference.html");
        let script = include_str!("../static/reference.js");
        let actions = page.split("<template id=\"ref-actions\">").nth(1).unwrap();
        let actions = actions.split("</template>").next().unwrap();
        assert_eq!(
            actions
                .matches("<button type=\"button\" class=\"tile\"")
                .count(),
            4
        );
        assert!(!actions.contains("<a "), "{actions}");
        for (target, label, address) in [
            ("service", "Service page", "service: \"/services/\""),
            ("map", "On the map", "map: \"/map?service=\""),
            (
                "endpoints",
                "Endpoint list",
                "endpoints: \"/teams?service=\"",
            ),
            (
                "document",
                "Full document (JSON)",
                "document: API + \"/services/\"",
            ),
        ] {
            assert!(actions.contains(&format!("data-target=\"{target}\"")));
            assert!(actions.contains(&format!("<strong>{label}</strong>")));
            assert!(script.contains(address), "{address}");
            // No link is made with these words.
            assert!(!script.contains(&format!("\"{label}\"")), "{label}");
        }
    }

    // covers: REQ-169, REQ-170
    #[test]
    fn both_fault_forms_offer_the_severity_with_high_chosen_and_a_description() {
        let map = MapPage {
            database: connected(),
            menu: Menu::default(),
        }
        .render()
        .unwrap();
        for text in [
            "<option selected>HIGH</option>",
            "<option>WARNING</option>",
            "<option>CRITICAL</option>",
            "id=\"fault-description\" name=\"description\" rows=\"3\" maxlength=\"500\"",
            "id=\"faulty-list\"",
        ] {
            assert!(map.contains(text), "{text}: {map}");
        }
        for text in [
            "function severityBadge(fault, place)",
            "fault.description || \"No description was given.\"",
            "badge(fault.severity",
        ] {
            assert!(script().contains(text), "{text}");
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
            "/static/map.js",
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
            assert!(script().contains(text), "{text}");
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
            "\"/teams?service=\"",
            "Filters on: ",
        ] {
            assert!(script().contains(text), "{text}");
        }
    }

    // covers: REQ-178
    #[test]
    fn the_default_build_has_and_offers_every_engine() {
        let manifest = include_str!("../Cargo.toml");
        let line = manifest
            .lines()
            .find(|line| line.starts_with("default = ["))
            .expect("default features");
        let servers: Vec<&str> = server_engines().map(|(value, _)| value).collect();
        assert_eq!(servers.len(), Engine::ALL.len() - 1);
        for engine in Engine::ALL {
            assert!(engine.compiled(), "{engine}");
            if engine != Engine::Memory {
                assert!(line.contains(&format!("\"{engine}\"")), "{engine}");
                assert!(servers.contains(&engine.as_str()), "{engine}");
            }
            // What a build without the engine says names the feature to ask for.
            let missing = engine.not_compiled();
            assert!(
                missing.contains(&format!("feature '{engine}'")),
                "{missing}"
            );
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
        let offered = config_page("database", true);
        assert!(offered.contains("memory (no database server)"));
        assert!(!config_page("database", false).contains("memory (no database server)"));
    }
}
