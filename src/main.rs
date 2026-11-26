// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use std::process::ExitCode;

use clap::Parser;
use contract_broker::{app, config::Cli};

#[tokio::main]
async fn main() -> ExitCode {
    app::init_logging();
    match app::run(Cli::parse(), app::shutdown_signal(), &mut std::io::stdout()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
