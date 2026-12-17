// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Contract broker: stores the endpoint and client definitions of services in a database, serves
//! them over a REST API, MCP and web pages (HTTPS, and plain HTTP on 127.0.0.1 only when asked), checks a
//! team token on every token write, gives people accounts with roles to configure it, draws who
//! calls whom, and starts from a double click.

pub mod account;
pub mod admin;
pub mod api;
pub mod app;
pub mod auth;
pub mod config;
pub mod control;
pub mod definitions;
pub mod document;
pub mod error;
pub mod health;
pub mod launcher;
pub mod map;
pub mod mcp;
pub mod model;
pub mod navigation;
pub mod resolve;
pub mod retention;
pub mod rights;
pub mod session;
pub mod settings;
mod splash;
pub mod store;
pub mod swagger;
pub mod throttle;
pub mod transport;
pub mod ui;
pub mod verification;
pub mod web;
