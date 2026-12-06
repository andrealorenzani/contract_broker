// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! One body of behaviour, run against every engine (Docker is required for all but memory and
//! SQLite). A container that cannot start fails the test: no engine is silently skipped.

mod behaviour;
mod containers;
mod engines;
mod migration;
mod tls;
mod transactions;
