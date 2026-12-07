// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The certificates on the configuration page: their state, making and renewing the set, the
//! download of the authority certificate and the reload of the pair in use. For administrators
//! only, with the checks of the other administration routes. No answer ever holds a key, and no
//! route serves one.

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiResult, AppState,
    account::read_input,
    admin::{BODY_LIMIT, actor, control, reader, writer},
};
use crate::{
    error::ApiError,
    rights::Right,
    store::Broker,
    transport::issue::{DEFAULT_DAYS, day},
};

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/admin/certificates", get(status::<S>).post(make::<S>))
        .route("/admin/certificates/renew", post(renew::<S>))
        .route("/admin/certificates/authority", get(authority::<S>))
        .route("/admin/certificates/reload", post(reload::<S>))
}

/// The certificate set of the settings folder and the end of the certificate in use.
async fn status<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    reader(&state, &headers, Right::ViewSettings).await?;
    let control = control(&state)?;
    let serving = control
        .certificates()
        .and_then(|certificates| certificates.expiry(Utc::now()));
    Ok(Json(json!({
        "set": control.certificate_status()?,
        "serving": serving,
    })))
}

/// What a new set is made of; both fields may be left out.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetBody {
    #[serde(default)]
    names: Vec<String>,
    days: Option<u32>,
}

async fn write<S: Broker>(
    state: AppState<S>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
    renew: bool,
) -> ApiResult<Json<Value>> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let SetBody { names, days } = read_input(body, BODY_LIMIT).await?;
    let written = control(&state)?
        .write_certificates(
            &names,
            days.unwrap_or(DEFAULT_DAYS),
            renew,
            &actor(&session),
        )
        .await?;
    tracing::info!(actor = session.username(), renew, "certificates written");
    Ok(Json(json!({
        "names": written.names,
        "validUntil": day(written.ends),
        "authority": written.authority,
        "advice": written.authority.advice(),
    })))
}

async fn make<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Response> {
    let written = write(state, headers, uri, body, false).await?;
    Ok((StatusCode::CREATED, written).into_response())
}

async fn renew<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Json<Value>> {
    write(state, headers, uri, body, true).await
}

/// The certificate of the authority, which clients trust. Its key has no route.
async fn authority<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    reader(&state, &headers, Right::ViewSettings).await?;
    let files = control(&state)?.certificate_files()?;
    let missing = || ApiError::NotFound("there is no authority certificate yet".into());
    let pem = std::fs::read_to_string(&files.ca).map_err(|_| missing())?;
    // Only certificate blocks leave the broker, even if the file holds more.
    let certificate = certificate_blocks(&pem).ok_or_else(missing)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-pem-file"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"ca.crt\"",
            ),
        ],
        certificate,
    )
        .into_response())
}

fn certificate_blocks(pem: &str) -> Option<String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let blocks: String = pem
        .split(BEGIN)
        .skip(1)
        .filter_map(|part| part.split_once(END))
        .map(|(content, _)| format!("{BEGIN}{content}{END}\n"))
        .collect();
    (!blocks.is_empty()).then_some(blocks)
}

/// Reads the certificate and key from their files again, without a restart. There is no
/// command for it: the exception to the rule that the command line can do what the page does.
async fn reload<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
) -> ApiResult<StatusCode> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    control(&state)?
        .reload_certificate(&actor(&session))
        .await?;
    tracing::info!(actor = session.username(), "certificate reloaded");
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-152
    #[test]
    fn only_certificate_blocks_are_served() {
        let mixed = "-----BEGIN PRIVATE KEY-----\nsecret\n-----END PRIVATE KEY-----\n\
                     -----BEGIN CERTIFICATE-----\nabc\n-----END CERTIFICATE-----\n";
        let served = certificate_blocks(mixed).unwrap();
        assert!(served.contains("abc") && !served.contains("secret"));
        assert!(certificate_blocks("nothing").is_none());
    }
}
