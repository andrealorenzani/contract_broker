// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The sign-in and configuration pages: static HTML with one script that calls the JSON API. The
//! pages hold no server data; what a role may do is enforced by the API, not by the page.

use askama::Template;
use axum::{
    Router,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

use crate::{api::AppState, store::Broker, web};

/// Policy of the two pages with a script: only the broker's own files and API.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
                   base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const SCRIPT: &str = include_str!("../static/app.js");
const STYLE: &str = include_str!("../static/style.css");

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage;

#[derive(Template)]
#[template(path = "config.html")]
struct ConfigPage;

/// Routes of the two pages and of the static files.
pub(crate) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/login", get(async || scripted(&LoginPage)))
        .route("/config", get(async || scripted(&ConfigPage)))
        .route(
            "/static/app.js",
            get(async || asset("text/javascript; charset=utf-8", SCRIPT)),
        )
        .route(
            "/static/style.css",
            get(async || asset("text/css; charset=utf-8", STYLE)),
        )
}

fn scripted<T: Template>(template: &T) -> Response {
    let headers = [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (headers, web::page(StatusCode::OK, template)).into_response()
}

/// A file embedded in the binary, cached for an hour.
fn asset(content_type: &'static str, content: &'static str) -> Response {
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::CACHE_CONTROL, "max-age=3600"),
    ];
    (headers, content).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_have_no_inline_script_and_the_script_writes_text_only() {
        // covers: REQ-039
        for html in [LoginPage.render().unwrap(), ConfigPage.render().unwrap()] {
            assert_eq!(html.matches("<script").count(), 1, "{html}");
            assert!(html.contains("<script src=\"/static/app.js\" defer></script>"));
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
        let pages = LoginPage.render().unwrap() + &ConfigPage.render().unwrap();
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
            "\"/services/\"",
            "\"/token\"",
            "\"/admin/settings\"",
        ] {
            assert!(SCRIPT.contains(route), "{route}");
        }
    }
}
