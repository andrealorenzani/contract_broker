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
    transport::{
        chain,
        issue::{DEFAULT_DAYS, day},
        local_cert::Subject,
    },
};

pub(super) fn routes<S: Broker>() -> Router<AppState<S>> {
    Router::new()
        .route("/admin/certificates", get(status::<S>).post(make::<S>))
        .route("/admin/certificates/renew", post(renew::<S>))
        .route("/admin/certificates/upload", post(upload::<S>))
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
    /// Host names and addresses; the first is the common name. At least one to make a set.
    #[serde(default)]
    names: Vec<String>,
    days: Option<u32>,
    organization: Option<String>,
    unit: Option<String>,
    country: Option<String>,
    state: Option<String>,
    city: Option<String>,
}

async fn write<S: Broker>(
    state: AppState<S>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
    renew: bool,
) -> ApiResult<Json<Value>> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let SetBody {
        names,
        days,
        organization,
        unit,
        country,
        state: province,
        city,
    } = read_input(body, BODY_LIMIT).await?;
    // A new set needs a name to be for; a renewal keeps the current ones when none is given.
    if !renew && names.iter().all(|name| name.trim().is_empty()) {
        return Err(ApiError::Invalid(
            "give at least one host name or IP address the certificate is for".into(),
        ));
    }
    let subject = Subject {
        organization,
        unit,
        country,
        state: province,
        city,
    };
    let written = control(&state)?
        .write_certificates(
            &names,
            &subject,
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

/// An uploaded set: PEM text, no multipart.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UploadBody {
    certificate: String,
    key: String,
    chain: Option<String>,
}

/// Room for the three fields and the JSON around them (REQ-214).
const UPLOAD_LIMIT: usize = 256 * 1024;

/// Replaces the server certificate and key by uploaded ones. The key crosses the wire only on the
/// HTTPS listener: the plain loopback listener refuses this route before it gets here.
async fn upload<S: Broker>(
    State(state): State<AppState<S>>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> ApiResult<Json<Value>> {
    let session = writer(&state, &headers, &uri, Right::ViewSettings).await?;
    let UploadBody {
        certificate,
        key,
        chain: chain_file,
    } = read_input(body, UPLOAD_LIMIT).await?;
    let done = control(&state)?
        .upload_certificate(&certificate, &key, chain_file.as_deref(), &actor(&session))
        .await?;
    tracing::info!(actor = session.username(), "certificate uploaded");
    Ok(Json(json!({
        "validUntil": day(done.ends),
        "chain": done.chain,
    })))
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
    let certificate = chain::certificate_blocks(&pem).concat();
    if certificate.is_empty() {
        return Err(missing());
    }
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
