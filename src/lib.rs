// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Contract broker: stores the endpoint and client definitions of services in PostgreSQL, serves
//! them over a REST API and web pages (HTTPS, or plain HTTP on loopback only), checks a team
//! token on every token write, and gives people accounts with roles to configure it.

pub mod account;
pub mod admin;
pub mod api;
pub mod app;
pub mod auth;
pub mod config;
pub mod definitions;
pub mod error;
pub mod model;
pub mod resolve;
pub mod rights;
pub mod session;
pub mod store;
pub mod transport;
pub mod ui;
pub mod web;
