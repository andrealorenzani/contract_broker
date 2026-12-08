// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The broker's Swagger 2.0 conversion against the files the build's converter wrote
//! (`contract-core` checks the same files).

use contract_broker::{
    definitions,
    document::{self, Format},
    swagger,
};
use serde_json::Value;

// covers: REQ-193
#[test]
fn every_fixture_converts_as_the_build_does() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/swagger2");
    let mut compared = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let Some((stem, format)) = name.split_once(".swagger.") else {
            continue;
        };
        let format = if format == "json" {
            Format::Json
        } else {
            Format::Yaml
        };
        let source = document::parse(format, &std::fs::read_to_string(&path).unwrap()).unwrap();
        let expected = std::fs::read_to_string(format!("{folder}/{stem}.openapi.json")).unwrap();
        let expected: Value = serde_json::from_str(&expected).unwrap();
        let converted = swagger::convert(&source).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            converted.document,
            expected,
            "{name}: {}",
            serde_json::to_string_pretty(&converted.document).unwrap()
        );
        definitions::check_openapi(&converted.document).unwrap();
        let file = converted.notes.iter().any(|note| note.contains("'file'"));
        assert_eq!(file, stem == "upload" || stem == "edges", "{name}");
        compared += 1;
    }
    assert_eq!(compared, 6, "every fixture of the folder");
}
