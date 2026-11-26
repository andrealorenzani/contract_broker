// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Contract broker: stores the endpoint and client definitions of services in PostgreSQL, serves
//! them over a REST API and a read-only web page, and checks a team token on every write.

pub mod admin;
pub mod api;
pub mod app;
pub mod auth;
pub mod config;
pub mod definitions;
pub mod error;
pub mod model;
pub mod resolve;
pub mod store;
pub mod web;
