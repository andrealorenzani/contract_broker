// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Structural checks of uploaded documents. The plugin validates OpenAPI files in full; the
//! broker only refuses what it cannot serve back or use.

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::model::{ServiceName, Severity, Version};

/// Why a document is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct DocumentError(pub String);

fn refuse<T>(reason: impl Into<String>) -> Result<T, DocumentError> {
    Err(DocumentError(reason.into()))
}

/// The API version a path carries: its first segment made of `v` and digits.
pub fn api_version(path: &str) -> Option<&str> {
    path.split('/').find(|segment| {
        segment
            .strip_prefix('v')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// SHA-256, in hexadecimal, of the canonical form of a document: compact JSON with the keys
/// of every object in order. Two documents that differ only in layout have the same digest.
pub fn digest(document: &Value) -> String {
    let mut text = Vec::new();
    canonical(document, &mut text);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let hash = Sha256::digest(&text);
    let mut hex = String::with_capacity(hash.len() * 2);
    for byte in hash.iter() {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

/// Writes the canonical form. The depth is that of a parsed document, which is limited.
fn canonical(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
            out.push(b'{');
            for (index, (key, item)) in entries.into_iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                out.extend_from_slice(Value::from(key.as_str()).to_string().as_bytes());
                out.push(b':');
                canonical(item, out);
            }
            out.push(b'}');
        }
        Value::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                canonical(item, out);
            }
            out.push(b']');
        }
        other => out.extend_from_slice(other.to_string().as_bytes()),
    }
}

/// Most arrays and objects inside one another: the limit of the parser when it reads a
/// document back. It is checked again on the parsed value, because the parser expands an object
/// with the key `$serde_json::private::RawValue` and counts what it holds from zero.
const MAX_DEPTH: usize = 127;

/// Parses a JSON body. A document nested deeper than [`MAX_DEPTH`], or holding the NUL
/// character, which PostgreSQL cannot store, is refused.
pub fn parse(body: &[u8]) -> Result<Value, DocumentError> {
    let value: Value = serde_json::from_slice(body)
        .map_err(|error| DocumentError(format!("invalid JSON: {error}")))?;
    check_storable(&value, MAX_DEPTH)?;
    Ok(value)
}

fn check_storable(value: &Value, depth: usize) -> Result<(), DocumentError> {
    let nul = || refuse("the character U+0000 is not accepted");
    let inner = || match depth.checked_sub(1) {
        Some(inner) => Ok(inner),
        None => refuse("the document is nested too deeply"),
    };
    match value {
        Value::String(text) if text.contains('\0') => nul(),
        Value::Array(items) => {
            let inner = inner()?;
            items
                .iter()
                .try_for_each(|item| check_storable(item, inner))
        }
        Value::Object(fields) => {
            let inner = inner()?;
            fields.iter().try_for_each(|(key, value)| {
                if key.contains('\0') {
                    return nul();
                }
                check_storable(value, inner)
            })
        }
        _ => Ok(()),
    }
}

/// An OpenAPI 3.x document: endpoint definitions and external API files.
pub fn check_openapi(document: &Value) -> Result<(), DocumentError> {
    let Some(object) = document.as_object() else {
        return refuse("an OpenAPI document must be a JSON object");
    };
    if object.contains_key("swagger") {
        return refuse(
            "Swagger 2.0 is not accepted by the broker: the Maven plugin converts it to \
             OpenAPI 3.x before the upload (declare the file in externalSwaggers)",
        );
    }
    if !object
        .get("openapi")
        .and_then(Value::as_str)
        .is_some_and(|version| version.starts_with("3."))
    {
        return refuse("the field 'openapi' must name a 3.x version");
    }
    if object.get("paths").is_some_and(|paths| !paths.is_object()) {
        return refuse("the field 'paths' must be an object");
    }
    Ok(())
}

/// A client definition (`schemaVersion` 1) for the service and version of the request path.
pub fn check_clients(
    document: &Value,
    service: &ServiceName,
    version: &Version,
) -> Result<(), DocumentError> {
    if document.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
        return refuse("a client definition must have schemaVersion 1");
    }
    for (field, expected) in [("service", service.as_str()), ("version", version.as_str())] {
        if document.get(field).and_then(Value::as_str) != Some(expected) {
            return refuse(format!(
                "the field '{field}' must be '{expected}', as in the URL"
            ));
        }
    }
    let Some(calls) = document.get("calls").and_then(Value::as_array) else {
        return refuse("the field 'calls' must be an array");
    };
    for (index, call) in calls.iter().enumerate() {
        for field in ["id", "method", "path"] {
            if !call.get(field).is_some_and(Value::is_string) {
                return refuse(format!("calls[{index}].{field} must be a string"));
            }
        }
        if !matches!(
            call.get("provider"),
            None | Some(Value::Null | Value::String(_))
        ) {
            return refuse(format!("calls[{index}].provider must be a string or null"));
        }
        if let Some(severity) = call.get("severity")
            && severity.as_str().and_then(Severity::parse).is_none()
        {
            return refuse(format!(
                "calls[{index}].severity must be WARNING, HIGH or CRITICAL"
            ));
        }
    }
    if document
        .get("unresolved")
        .is_some_and(|unresolved| !unresolved.is_array())
    {
        return refuse("the field 'unresolved' must be an array");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // covers: REQ-157
    #[test]
    fn the_api_version_is_the_first_segment_made_of_v_and_digits() {
        for (path, expected) in [
            ("/v2/orders", Some("v2")),
            ("/api/v1/orders", Some("v1")),
            ("/v2", Some("v2")),
            ("/v2/", Some("v2")),
            ("/v01/a", Some("v01")),
            ("/v1/v2/a", Some("v1")),
            ("/orders", None),
            ("/v2x/a", None),
            ("/v/a", None),
            ("/V1/a", None),
            ("/v1.2/a", None),
            ("", None),
        ] {
            assert_eq!(api_version(path), expected, "{path}");
        }
    }

    // covers: REQ-159
    #[test]
    fn the_digest_ignores_the_order_of_the_keys_and_nothing_else() {
        let one: Value = serde_json::from_str(r#"{"b":[1,{"d":"x","c":2}],"a":1}"#).unwrap();
        let other: Value =
            serde_json::from_str("{ \"a\": 1, \"b\": [1, {\"c\": 2, \"d\": \"x\"}] }").unwrap();
        assert_eq!(digest(&one), digest(&other));
        assert_eq!(digest(&one).len(), 64);
        let reordered: Value = serde_json::from_str(r#"{"a":1,"b":[{"c":2,"d":"x"},1]}"#).unwrap();
        assert_ne!(digest(&one), digest(&reordered));
        let mut text = Vec::new();
        canonical(&one, &mut text);
        assert_eq!(text, br#"{"a":1,"b":[1,{"c":2,"d":"x"}]}"#);
        // Lower-case hexadecimal SHA-256 of the canonical text, as `sha256sum` prints it.
        assert_eq!(
            digest(&serde_json::json!({"a": 1})),
            "015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862"
        );
    }

    use serde_json::json;

    use super::*;

    #[test]
    fn no_accepted_document_is_too_deep_to_be_read_back() {
        let arrays = |levels: usize, inner: &str| {
            format!("{}{inner}{}", "[".repeat(levels), "]".repeat(levels))
        };
        // An object that the parser replaces with the JSON held in its text.
        let held = |text: &str| json!({ "$serde_json::private::RawValue": text }).to_string();

        let deepest = parse(arrays(127, "1").as_bytes()).unwrap();
        assert!(serde_json::from_str::<Value>(&deepest.to_string()).is_ok());
        assert!(parse(arrays(128, "1").as_bytes()).is_err());

        // Each part is within the limit of the parser, the whole is not.
        let joined = arrays(100, &held(&arrays(28, "1")));
        let refused = parse(joined.as_bytes()).unwrap_err();
        assert_eq!(refused.0, "the document is nested too deeply");

        // RUSTSEC-2026-0650: held texts inside held texts once overflowed the stack.
        // Every level escapes the one before, so the text doubles each time: keep them few.
        let mut nested = "1".to_string();
        for _ in 0..10 {
            nested = held(&arrays(120, &nested));
            assert!(nested.len() < 16 * 1024, "the test input grew too large");
        }
        assert!(parse(nested.as_bytes()).is_err());

        // What is held is checked like the rest.
        assert!(parse(held(r#""\u0000""#).as_bytes()).is_err());
    }

    fn names() -> (ServiceName, Version) {
        (
            ServiceName::new("billing").unwrap(),
            Version::new("1.0.0-SNAPSHOT").unwrap(),
        )
    }

    #[test]
    fn parse_refuses_bad_json_nul_and_deep_nesting() {
        assert!(parse(b"{\"a\":[1,true,null,\"x\"]}").is_ok());
        assert!(parse(b"{").is_err());
        assert!(parse(br#"{"a":["\u0000"]}"#).is_err());
        assert!(parse(br#"{"\u0000":1}"#).is_err());
        let deep = "[".repeat(100_000);
        assert!(parse(deep.as_bytes()).is_err());
    }

    #[test]
    fn openapi_must_be_a_3_x_object() {
        // covers: REQ-001
        for version in ["3.0.3", "3.1.0"] {
            assert!(check_openapi(&json!({"openapi": version, "paths": {}})).is_ok());
        }
        for bad in [
            json!([]),
            json!({}),
            json!({"openapi": 3}),
            json!({"openapi": "2.0"}),
            json!({"openapi": "3.0.3", "paths": []}),
        ] {
            assert!(check_openapi(&bad).is_err(), "{bad}");
        }
        let swagger = check_openapi(&json!({"swagger": "2.0"})).unwrap_err();
        assert!(swagger.0.contains("plugin converts"), "{swagger}");
    }

    #[test]
    fn client_definition_matches_the_path() {
        // covers: REQ-002
        let (service, version) = names();
        let good = json!({
            "schemaVersion": 1, "service": "billing", "version": "1.0.0-SNAPSHOT",
            "calls": [{"id": "c1", "method": "GET", "path": "/orders", "provider": null}],
            "unresolved": []
        });
        assert_eq!(check_clients(&good, &service, &version), Ok(()));
        for (pointer, value) in [
            ("/schemaVersion", json!(2)),
            ("/service", json!("other")),
            ("/version", json!("2")),
            ("/calls", json!({})),
            ("/calls/0/id", json!(1)),
            ("/calls/0/method", json!(null)),
            ("/calls/0/path", json!([])),
            ("/calls/0/provider", json!(5)),
            ("/unresolved", json!("x")),
        ] {
            let mut bad = good.clone();
            *bad.pointer_mut(pointer).unwrap() = value;
            assert!(
                check_clients(&bad, &service, &version).is_err(),
                "{pointer}"
            );
        }
    }

    #[test]
    fn accepts_the_definition_written_by_the_plugin() {
        // The same file is the expected output of a test of the Maven plugin.
        let document = parse(include_bytes!(
            "../java/contract-core/src/test/resources/client-definition.json"
        ))
        .unwrap();
        let service = ServiceName::new("billing").unwrap();
        let version = Version::new("1.0.0-SNAPSHOT").unwrap();
        assert_eq!(check_clients(&document, &service, &version), Ok(()));
    }

    // covers: REQ-068
    #[test]
    fn a_call_may_say_how_severe_its_loss_is() {
        let (service, version) = names();
        let with = |severity: serde_json::Value| {
            let document = json!({
                "schemaVersion": 1, "service": "billing", "version": "1.0.0-SNAPSHOT",
                "calls": [{"id": "c", "method": "GET", "path": "/x", "severity": severity}]
            });
            check_clients(&document, &service, &version)
        };
        for good in ["WARNING", "HIGH", "CRITICAL"] {
            assert_eq!(with(json!(good)), Ok(()));
        }
        for bad in [json!("high"), json!("FATAL"), json!(1), json!(null)] {
            assert!(with(bad.clone()).is_err(), "{bad}");
        }
    }
}
