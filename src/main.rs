// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use std::process::ExitCode;

use clap::Parser;
use contract_broker::{app, config::Cli};

#[tokio::main]
async fn main() -> ExitCode {
    app::init_logging();
    let (mut input, mut out) = (std::io::stdin(), std::io::stdout());
    let run = app::run(Cli::parse(), app::shutdown_signal(), &mut input, &mut out);
    match run.await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
