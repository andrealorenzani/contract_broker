// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Counterpart resolution: the version deployed to the environment, else the latest published.

use serde::Serialize;
use serde_json::Value;

use crate::{
    error::ApiError,
    model::{Environment, ServiceName},
    store::{DocumentKind, Store},
};

/// Where the chosen version comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Recorded as deployed to the environment.
    Deployed,
    /// Nothing recorded for the environment: the latest published version.
    Latest,
}

impl Source {
    /// The source of a version chosen for an environment.
    pub fn of(deployed: bool) -> Self {
        if deployed {
            Self::Deployed
        } else {
            Self::Latest
        }
    }
}

/// A definition with the version it comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolved {
    /// Service.
    pub service: String,
    /// Chosen version.
    pub version: String,
    /// Why this version.
    pub source: Source,
    /// The definition.
    pub definition: Value,
}

/// The endpoint definition of a provider for an environment. When a version is deployed there but
/// published no endpoint definition, nothing else is substituted: the answer is "not found".
pub async fn endpoints<S: Store>(
    store: &S,
    service: &ServiceName,
    environment: &Environment,
) -> Result<Resolved, ApiError> {
    let (version, source) = match store.deployed_version(service, environment).await? {
        Some(version) => (version, Source::Deployed),
        None => (
            store
                .latest_endpoints_version(service)
                .await?
                .ok_or_else(|| {
                    ApiError::NotFound(format!("no endpoint definition for service {service}"))
                })?,
            Source::Latest,
        ),
    };
    let definition = store
        .document(service, &version, DocumentKind::Endpoints)
        .await?
        .ok_or_else(|| {
            ApiError::NotFound(format!(
                "version {version} of {service}, deployed to {environment}, has no endpoint \
                 definition"
            ))
        })?;
    Ok(Resolved {
        service: service.to_string(),
        version,
        source,
        definition,
    })
}

/// The client definitions of the consumers of a provider in an environment.
pub async fn consumers<S: Store>(
    store: &S,
    provider: &ServiceName,
    environment: &Environment,
) -> Result<Vec<Resolved>, ApiError> {
    Ok(store
        .consumers(provider, environment)
        .await?
        .into_iter()
        .map(|consumer| Resolved {
            service: consumer.service,
            version: consumer.version,
            source: Source::of(consumer.deployed),
            definition: consumer.definition,
        })
        .collect())
}
