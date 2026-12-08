// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! REST routes under `/api/v1`: reads are open and token writes check the token and its scope
//! before the body is read; the account and administration routes use the sign-in session.

mod account;
mod admin;
mod certificates;
mod endpoints;
mod history;
mod import;
mod map;
pub mod paging;
mod setup;
mod teams;

use std::{net::IpAddr, sync::Arc, time::Duration, time::Instant};

use axum::{
    Json, Router,
    body::{Body, Bytes, to_bytes},
    extract::{Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use http_body_util::LengthLimitError;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::timeout::TimeoutLayer;

use crate::{
    account::Passwords,
    auth,
    config::RuntimeSettings,
    control::Control,
    definitions,
    error::ApiError,
    health, mcp,
    model::{Environment, ProviderName, ServiceName, Version},
    resolve,
    store::{Broker, DatabaseStatus, DocumentKind, MapStore, NewRun, Publication, Store},
    web,
};

pub(crate) use map::{FaultInput, change_fault, declare_outage, faults_value, map_value};
use paging::PageQuery;
pub use setup::SETUP_HEADER;

/// Runs returned by the verification listing.
pub const RUN_LIMIT: i64 = 50;

/// State shared by the handlers.
#[derive(Debug)]
pub struct AppState<S> {
    /// Storage.
    pub store: Arc<S>,
    /// Largest accepted request body, in bytes.
    pub body_limit: usize,
    /// Password hashing, shared so that its limit holds for the whole service.
    pub passwords: Passwords,
    /// Start-up settings shown on the configuration page.
    pub settings: Arc<RuntimeSettings>,
    /// Set-up and settings changes; absent when the broker has no settings to change.
    pub control: Option<Arc<Control>>,
    /// Proxies whose forwarded client address is believed.
    pub proxies: Arc<[IpAddr]>,
}

impl<S> AppState<S> {
    /// The state of a service over this store, with empty settings.
    pub fn new(store: S, body_limit: usize) -> Self {
        Self {
            store: Arc::new(store),
            body_limit,
            passwords: Passwords::default(),
            settings: Arc::default(),
            control: None,
            proxies: Arc::from([]),
        }
    }
}

impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            body_limit: self.body_limit,
            passwords: self.passwords.clone(),
            settings: Arc::clone(&self.settings),
            control: self.control.clone(),
            proxies: Arc::clone(&self.proxies),
        }
    }
}

type ApiResult<T> = Result<T, ApiError>;

/// The whole HTTP service: REST API and web pages.
pub fn router<S: Broker>(state: AppState<S>, request_timeout: Duration) -> Router {
    let api = Router::new()
        .route("/services", get(services::<S>))
        .route("/services/{service}/versions", get(versions::<S>))
        .route(
            "/services/{service}/versions/{version}/endpoints",
            get(get_endpoints::<S>).put(put_endpoints::<S>),
        )
        .route(
            "/services/{service}/versions/{version}/clients",
            get(get_clients::<S>).put(put_clients::<S>),
        )
        .route(
            "/services/{service}/versions/{version}/external/{provider}/swagger",
            put(put_external::<S>).get(get_external::<S>),
        )
        .route(
            "/services/{service}/versions/{version}/verifications",
            post(post_verification::<S>),
        )
        .route(
            "/services/{service}/environments/{environment}/deployment",
            put(put_deployment::<S>),
        )
        .route("/services/{service}/deployments", get(deployments::<S>))
        .route("/services/{service}/verifications", get(verifications::<S>))
        .route("/services/{service}/consumers", get(consumers::<S>))
        .route(
            "/services/{service}/endpoints/resolve",
            get(resolve_endpoints::<S>),
        )
        .merge(map::routes::<S>())
        .merge(teams::routes::<S>())
        .merge(endpoints::routes::<S>())
        .merge(history::routes::<S>())
        .merge(setup::routes::<S>())
        .merge(
            account::routes::<S>()
                .merge(admin::routes::<S>())
                .merge(map::admin_routes::<S>())
                .merge(certificates::routes::<S>())
                .merge(import::routes::<S>())
                // These answers carry accounts, session or write tokens.
                .layer(middleware::map_response(no_store)),
        )
        .fallback(unknown_route);
    let mcp = Router::new()
        .route_service(mcp::PATH, mcp::service(Arc::clone(&state.store)))
        .layer(middleware::from_fn(mcp::check_origin));
    let store = Arc::clone(&state.store);
    Router::new()
        .nest("/api/v1", api)
        .merge(web::routes::<S>())
        .route("/health", get(health::route::<S>))
        .with_state(state)
        .merge(mcp)
        .layer(middleware::from_fn_with_state(store, require_database::<S>))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            request_timeout,
        ))
        .layer(middleware::from_fn(log_request))
}

/// Without a database every API and MCP request is answered `no_database`, whatever it asks,
/// except the status and the set-up.
async fn require_database<S: Store>(
    State(store): State<Arc<S>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let path = request.uri().path();
    let needs = path == mcp::PATH
        || path
            .strip_prefix("/api/v1/")
            .is_some_and(|rest| rest != "status" && !rest.starts_with("setup/"));
    if needs && matches!(store.database_status(), DatabaseStatus::NotConnected { .. }) {
        return Err(ApiError::NoDatabase);
    }
    Ok(next.run(request).await)
}

/// Keeps an answer out of every cache.
async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Logs method, path, status and duration; never a header or a body.
async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let start = Instant::now();
    let response = next.run(request).await;
    let status = response.status().as_u16();
    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    if path == "/health" {
        // Asked every few seconds by the container and the load balancer.
        tracing::debug!(%method, path, status, elapsed_ms, "request");
    } else if matches!(status, 401 | 403 | 413 | 422) && method != axum::http::Method::GET {
        tracing::warn!(%method, path, status, elapsed_ms, "write refused");
    } else {
        tracing::info!(%method, path, status, elapsed_ms, "request");
    }
    response
}

async fn unknown_route() -> ApiError {
    ApiError::NotFound("unknown API route".into())
}

/// Reads a body within the limit.
async fn read_body(body: Body, limit: usize) -> ApiResult<Bytes> {
    to_bytes(body, limit).await.map_err(|error| {
        if error.into_inner().is::<LengthLimitError>() {
            ApiError::TooLarge
        } else {
            ApiError::BadBody
        }
    })
}

/// Reads a body within the limit and parses it.
async fn read_json(body: Body, limit: usize) -> ApiResult<Value> {
    Ok(definitions::parse(&read_body(body, limit).await?)?)
}

/// A service that the broker knows, else 404.
async fn known_service<S: Store>(state: &AppState<S>, name: &str) -> ApiResult<ServiceName> {
    let service = ServiceName::new(name)?;
    if state.store.service_exists(&service).await? {
        Ok(service)
    } else {
        Err(ApiError::NotFound(format!("unknown service {service}")))
    }
}

#[derive(Deserialize)]
struct EnvironmentQuery {
    environment: Option<String>,
}

impl EnvironmentQuery {
    fn required(self) -> ApiResult<Environment> {
        let name = self.environment.ok_or_else(|| {
            ApiError::Invalid("the query parameter 'environment' is required".into())
        })?;
        Ok(Environment::new(name)?)
    }
}

async fn publish<S: Store>(
    state: AppState<S>,
    headers: HeaderMap,
    (service, version): (String, String),
    publication: Result<Publication, ApiError>,
    body: Body,
) -> ApiResult<StatusCode> {
    let writer = auth::authorize(state.store.as_ref(), &headers, &service).await?;
    let version = Version::new(version)?;
    let publication = publication?;
    let document = read_json(body, state.body_limit).await?;
    match &publication {
        Publication::Endpoints | Publication::External(_) => {
            definitions::check_openapi(&document)?;
        }
        Publication::Clients => {
            definitions::check_clients(&document, &writer.service, &version)?;
        }
    }
    state
        .store
        .publish(
            &writer.service,
            &version,
            &publication,
            &document,
            writer.token_id,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn put_endpoints<S: Store>(
    State(state): State<AppState<S>>,
    Path(path): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    publish(state, headers, path, Ok(Publication::Endpoints), body).await
}

async fn put_clients<S: Store>(
    State(state): State<AppState<S>>,
    Path(path): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    publish(state, headers, path, Ok(Publication::Clients), body).await
}

async fn put_external<S: Store>(
    State(state): State<AppState<S>>,
    Path((service, version, provider)): Path<(String, String, String)>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    let publication = ProviderName::new(provider)
        .map(Publication::External)
        .map_err(ApiError::from);
    publish(state, headers, (service, version), publication, body).await
}

#[derive(Deserialize)]
struct DeploymentBody {
    version: Version,
}

async fn put_deployment<S: Store>(
    State(state): State<AppState<S>>,
    Path((service, environment)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    let writer = auth::authorize(state.store.as_ref(), &headers, &service).await?;
    let environment = Environment::new(environment)?;
    let body: DeploymentBody = serde_json::from_value(read_json(body, state.body_limit).await?)
        .map_err(|error| ApiError::Invalid(format!("invalid deployment: {error}")))?;
    state
        .store
        .deploy(
            &writer.service,
            &environment,
            &body.version,
            writer.token_id,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn post_verification<S: Store>(
    State(state): State<AppState<S>>,
    Path((service, version)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let writer = auth::authorize(state.store.as_ref(), &headers, &service).await?;
    let version = Version::new(version)?;
    let run: NewRun = serde_json::from_value(read_json(body, state.body_limit).await?)
        .map_err(|error| ApiError::Invalid(format!("invalid verification run: {error}")))?;
    let id = state
        .store
        .add_run(&writer.service, &version, &run, writer.token_id)
        .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

async fn services<S: Store>(
    State(state): State<AppState<S>>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    let page = query.page()?;
    let services = state.store.services().await?;
    Ok(paging::answer(page, "services", services))
}

async fn versions<S: Store>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    let service = known_service(&state, &service).await?;
    let page = query.page()?;
    let versions = state.store.versions(&service).await?;
    Ok(paging::answer(page, "versions", versions))
}

async fn definition<S: Store>(
    state: AppState<S>,
    (service, version): (String, String),
    kind: DocumentKind,
) -> ApiResult<Json<Value>> {
    let service = ServiceName::new(service)?;
    let version = Version::new(version)?;
    state
        .store
        .document(&service, version.as_str(), kind)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("no such definition for {service} {version}")))
}

async fn get_endpoints<S: Store>(
    State(state): State<AppState<S>>,
    Path(path): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    definition(state, path, DocumentKind::Endpoints).await
}

async fn get_clients<S: Store>(
    State(state): State<AppState<S>>,
    Path(path): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let Json(mut document) = definition(state, path, DocumentKind::Clients).await?;
    label_calls(&mut document);
    Ok(Json(document))
}

/// Adds to each call of a client definition the API version of its path, when it has one.
fn label_calls(document: &mut Value) {
    let calls = document.get_mut("calls").and_then(Value::as_array_mut);
    for call in calls.into_iter().flatten() {
        let found = call
            .get("path")
            .and_then(Value::as_str)
            .and_then(definitions::api_version)
            .map(str::to_owned);
        if let (Some(found), Some(call)) = (found, call.as_object_mut()) {
            call.insert("apiVersion".into(), found.into());
        }
    }
}

async fn get_external<S: Store>(
    State(state): State<AppState<S>>,
    Path((service, version, provider)): Path<(String, String, String)>,
) -> ApiResult<Json<Value>> {
    let service = ServiceName::new(service)?;
    let version = Version::new(version)?;
    let provider = ProviderName::new(provider)?;
    state
        .store
        .external(&service, &version, &provider)
        .await?
        .map(Json)
        .ok_or_else(|| {
            ApiError::NotFound(format!(
                "no file attached for {provider} to {service} {version}"
            ))
        })
}

async fn deployments<S: Store>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    let service = known_service(&state, &service).await?;
    let page = query.page()?;
    let deployments = state.store.deployments(&service).await?;
    Ok(paging::answer(page, "deployments", deployments))
}

/// Without paging the latest [`RUN_LIMIT`] runs, as before; with it, any of them.
async fn verifications<S: Store>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Response> {
    let service = known_service(&state, &service).await?;
    let Some(page) = query.page()? else {
        let runs = state.store.runs(&service, RUN_LIMIT).await?;
        return Ok(Json(json!({ "verifications": runs })).into_response());
    };
    let (runs, total) = state
        .store
        .runs_page(&service, page.offset(), i64::from(page.size))
        .await?;
    Ok(paging::counted(json!({ "verifications": runs }), total))
}

/// A service nobody calls yet, even an unpublished one, has an empty list.
async fn consumers<S: Store>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<EnvironmentQuery>,
) -> ApiResult<Json<Value>> {
    let service = ServiceName::new(service)?;
    let environment = query.required()?;
    let consumers = resolve::consumers(state.store.as_ref(), &service, &environment).await?;
    Ok(Json(
        json!({ "environment": environment, "consumers": consumers }),
    ))
}

async fn resolve_endpoints<S: Store + MapStore>(
    State(state): State<AppState<S>>,
    Path(service): Path<String>,
    Query(query): Query<EnvironmentQuery>,
) -> ApiResult<Json<resolve::Resolved>> {
    let service = ServiceName::new(service)?;
    let environment = query.required()?;
    // The provider may be named by its alias.
    let service = state.store.resolve_name(&service).await?.unwrap_or(service);
    Ok(Json(
        resolve::endpoints(state.store.as_ref(), &service, &environment).await?,
    ))
}
