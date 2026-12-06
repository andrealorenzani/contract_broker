// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

use std::{env, fs, path::Path};

#[path = "src/splash/changes.rs"]
mod changes;

fn main() {
    // The migrations are embedded in the binary: rebuild when one changes.
    println!("cargo:rerun-if-changed=migrations");
    splash_changes();
}

/// Writes the changes of this version, for the splash screen, into the build directory: from the
/// release notes of the version when a release holds them, else from the changelog.
fn splash_changes() {
    println!("cargo:rerun-if-changed=docs/changelog.md");
    println!("cargo:rerun-if-changed=releases");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let changelog = fs::read_to_string("docs/changelog.md").ok();
    let mut notes = None;
    let mut other_releases = false;
    if let Ok(entries) = fs::read_dir("releases") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((released, _)) = name.split_once(" - ") else {
                continue;
            };
            if released == version {
                notes = fs::read_to_string(entry.path().join("RELEASE_NOTES.md")).ok();
            } else {
                other_releases = true;
            }
        }
    }
    let list = changes::for_version(
        &version,
        notes.as_deref(),
        changelog.as_deref(),
        other_releases,
    );
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    fs::write(
        Path::new(&out).join("splash_changes.rs"),
        changes::source(&list),
    )
    .expect("the build directory is writable");
}
