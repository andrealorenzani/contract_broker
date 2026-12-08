// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Storage of aliases, of the calls shown on the map and of faulty services.

use std::future::Future;

use super::{Actor, Result};
use crate::{
    map::{AffectedComponent, Fault, MapData},
    model::{FaultDetails, ServiceName},
};

/// Aliases, map and faults.
pub trait MapStore: Send + Sync {
    /// Sets or removes the alias of a service. A new alias creates the service if needed; it is
    /// refused when it is the alias or the name of another service.
    fn set_alias(
        &self,
        service: &ServiceName,
        alias: Option<&ServiceName>,
        token_id: Option<i64>,
    ) -> impl Future<Output = Result<()>> + Send;

    /// The service that has this name or alias.
    fn resolve_name(
        &self,
        name: &ServiceName,
    ) -> impl Future<Output = Result<Option<ServiceName>>> + Send;

    /// Services, the calls of their current version and the faults.
    fn map_data(&self) -> impl Future<Output = Result<MapData>> + Send;

    /// The faulty services, by name.
    fn faults(&self) -> impl Future<Output = Result<Vec<Fault>>> + Send;

    /// Marks a service as faulty with these details and records it; the service must exist.
    fn set_fault(
        &self,
        service: &ServiceName,
        actor: &Actor,
        details: &FaultDetails,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Marks a service as faulty and records an outage declaration with its effects; the
    /// service must exist. The mark gets the default details.
    fn declare_outage(
        &self,
        service: &ServiceName,
        actor: &Actor,
        affected: &[AffectedComponent],
    ) -> impl Future<Output = Result<()>> + Send;

    /// Removes the mark and records it; false when there was none. The service must exist.
    fn clear_fault(
        &self,
        service: &ServiceName,
        actor: &Actor,
    ) -> impl Future<Output = Result<bool>> + Send;
}
