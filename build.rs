// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

fn main() {
    // The migrations are embedded in the binary: rebuild when one changes.
    println!("cargo:rerun-if-changed=migrations");
}
