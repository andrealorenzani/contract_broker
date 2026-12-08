// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The Model Context Protocol endpoint (`/mcp`, Streamable HTTP, stateless): the map and the
//! faults, with the same token rules as the REST API. The token is read from the HTTP header
//! only, so it never appears in arguments or results.

use std::sync::Arc;

use axum::{
    extract::Request,
    http::{header, request::Parts},
    middleware::Next,
    response::Response,
};
use rmcp::{
    ServerHandler,
    handler::server::{tool::Extension, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{api, error::ApiError, session, store::Broker};

/// Largest MCP message.
const BODY_LIMIT: usize = 16 * 1024;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
struct ServiceArgument {
    /// Name of the service.
    service: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
struct FaultArgument {
    /// Name of the service.
    service: String,
    /// What is wrong, at most 500 characters.
    description: Option<String>,
    /// WARNING, HIGH or CRITICAL; HIGH when left out.
    severity: Option<String>,
}

pub(crate) struct Tools<S> {
    store: Arc<S>,
}

/// A refusal is a tool result marked as an error, with the words of the REST API.
fn answer(result: Result<Value, ApiError>) -> CallToolResult {
    match result {
        Ok(value) => CallToolResult::structured(value),
        Err(error) => {
            if let ApiError::Internal(cause) = &error {
                tracing::error!(error = %cause, "tool call failed");
            }
            let (_, code) = error.status();
            CallToolResult::structured_error(json!({"error": code, "message": error.to_string()}))
        }
    }
}

#[tool_router]
impl<S: Broker> Tools<S> {
    #[tool(description = "Services, their aliases, who calls whom, and faulty services")]
    async fn broker_map(&self) -> CallToolResult {
        answer(api::map_value(self.store.as_ref()).await)
    }

    #[tool(description = "Faulty services and the services notified because of them")]
    async fn broker_faults(&self) -> CallToolResult {
        answer(api::faults_value(self.store.as_ref()).await)
    }

    #[tool(
        description = "Mark a service as faulty; needs a team token covering it in the \
                       Authorization header"
    )]
    async fn set_fault(
        &self,
        Parameters(argument): Parameters<FaultArgument>,
        Extension(parts): Extension<Parts>,
    ) -> CallToolResult {
        let input = api::FaultInput {
            description: argument.description,
            severity: argument.severity,
        };
        self.change(&parts, &argument.service, Some(input)).await
    }

    #[tool(
        description = "Declare that a service is down: marks it as faulty and returns the \
                       affected services; needs a team token covering it in the Authorization \
                       header"
    )]
    async fn declare_outage(
        &self,
        Parameters(argument): Parameters<ServiceArgument>,
        Extension(parts): Extension<Parts>,
    ) -> CallToolResult {
        let store = self.store.as_ref();
        answer(api::declare_outage(store, &parts.headers, &argument.service).await)
    }

    #[tool(
        description = "Clear the faulty mark of a service; needs a team token covering it in the \
                       Authorization header"
    )]
    async fn clear_fault(
        &self,
        Parameters(argument): Parameters<ServiceArgument>,
        Extension(parts): Extension<Parts>,
    ) -> CallToolResult {
        self.change(&parts, &argument.service, None).await
    }
}

impl<S: Broker> Tools<S> {
    async fn change(
        &self,
        parts: &Parts,
        service: &str,
        input: Option<api::FaultInput>,
    ) -> CallToolResult {
        let faulty = input.is_some();
        let changed = api::change_fault(self.store.as_ref(), &parts.headers, service, input).await;
        answer(changed.map(|()| json!({"service": service, "faulty": faulty})))
    }
}

#[tool_handler]
impl<S: Broker> ServerHandler for Tools<S> {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")),
        )
    }
}

/// Where the endpoint is mounted.
pub(crate) const PATH: &str = "/mcp";

/// The service mounted at `/mcp`. Host and origin are checked by the broker, not by the library,
/// whose default would refuse a broker served under a public name.
pub(crate) fn service<S: Broker>(
    store: Arc<S>,
) -> StreamableHttpService<Tools<S>, NeverSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(BODY_LIMIT)
        .disable_allowed_hosts();
    StreamableHttpService::new(
        move || {
            Ok(Tools {
                store: Arc::clone(&store),
            })
        },
        Arc::new(NeverSessionManager::default()),
        config,
    )
}

/// Refuses a request sent by a page of another origin; programs send no `Origin`.
pub(crate) async fn check_origin(request: Request, next: Next) -> Result<Response, ApiError> {
    if request.headers().contains_key(header::ORIGIN)
        && !session::same_origin(request.headers(), request.uri())
    {
        return Err(ApiError::ForbiddenHost);
    }
    Ok(next.run(request).await)
}
