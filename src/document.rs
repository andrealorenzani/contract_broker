// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The text of an imported API file, JSON or YAML, as one JSON tree. YAML is read with limits that
//! hold while it is read: an alias is expanded as it is met, so a small file cannot become a large
//! tree. Tags are refused; no object of any kind is ever created from one.

use std::{cell::Cell, fmt};

use serde::{
    Deserialize,
    de::{DeserializeSeed, EnumAccess, Error, MapAccess, SeqAccess, VariantAccess, Visitor},
};
use serde_json::{Map, Number, Value};

/// Largest text of one document.
pub const TEXT_MAX: usize = 10 * 1024 * 1024;
/// Most values of a YAML document, aliases expanded.
const VALUES_MAX: usize = 1_000_000;
/// Most bytes of text of a YAML document, aliases expanded.
const BYTES_MAX: usize = 2 * TEXT_MAX;

/// How the text is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// JSON.
    Json,
    /// YAML.
    Yaml,
}

/// Why the text is not a document.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Unreadable(String);

/// What is left of the budget of a YAML document.
struct Budget {
    values: Cell<usize>,
    bytes: Cell<usize>,
}

impl Budget {
    fn take<E: Error>(&self, text: usize) -> Result<(), E> {
        let values = self.values.get().checked_sub(1);
        let bytes = self.bytes.get().checked_sub(text);
        let (Some(values), Some(bytes)) = (values, bytes) else {
            return Err(E::custom(
                "the document is too large once its aliases are expanded",
            ));
        };
        self.values.set(values);
        self.bytes.set(bytes);
        Ok(())
    }
}

/// Reads one value of the YAML tree.
#[derive(Clone, Copy)]
struct Tree<'a>(&'a Budget);

impl<'de> DeserializeSeed<'de> for Tree<'_> {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Tree<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML value")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        self.0.take(0)?;
        Ok(value.into())
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        self.0.take(0)?;
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        self.0.take(0)?;
        Ok(value.into())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        self.0.take(0)?;
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("a number that JSON cannot hold"))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        self.0.take(value.len())?;
        Ok(value.into())
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        self.0.take(0)?;
        Ok(Value::Null)
    }

    fn visit_none<E: Error>(self) -> Result<Value, E> {
        self.visit_unit()
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        self.0.take(0)?;
        let mut list = Vec::new();
        while let Some(item) = items.next_element_seed(self)? {
            list.push(item);
        }
        Ok(Value::Array(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        self.0.take(0)?;
        let mut map = Map::new();
        while let Some(key) = entries.next_key_seed(self)? {
            // `200:` is a number to YAML and a name in a document.
            let key = match key {
                Value::String(text) => text,
                Value::Number(number) => number.to_string(),
                Value::Bool(flag) => flag.to_string(),
                _ => return Err(A::Error::custom("a key that is not a single value")),
            };
            let value = entries.next_value_seed(self)?;
            if map.insert(key, value).is_some() {
                return Err(A::Error::custom("a key written twice"));
            }
        }
        Ok(Value::Object(map))
    }

    /// The only enum of YAML is a tagged value.
    fn visit_enum<A: EnumAccess<'de>>(self, tagged: A) -> Result<Value, A::Error> {
        let (tag, value) = tagged.variant::<String>()?;
        value.unit_variant().ok();
        let tag: String = tag.chars().take(60).collect();
        Err(A::Error::custom(format!(
            "YAML tags are not accepted: !{tag}"
        )))
    }
}

fn yaml(text: &str) -> Result<Value, Unreadable> {
    let budget = Budget {
        values: Cell::new(VALUES_MAX),
        bytes: Cell::new(BYTES_MAX),
    };
    Tree(&budget)
        .deserialize(serde_yaml_ng::Deserializer::from_str(text))
        .map_err(|error| Unreadable(format!("not a readable YAML document: {error}")))
}

/// The tree of the text.
pub fn parse(format: Format, text: &str) -> Result<Value, Unreadable> {
    if text.len() > TEXT_MAX {
        return Err(Unreadable("the file is larger than 10 MiB".into()));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match format {
        Format::Yaml => yaml(text),
        Format::Json => serde_json::from_str(text)
            .map_err(|error| Unreadable(format!("not a readable JSON document: {error}"))),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // covers: REQ-193
    #[test]
    fn yaml_and_json_become_the_same_tree() {
        let tree = parse(
            Format::Yaml,
            "\u{feff}a: &x [1, 2.5, true, null, text]\nb: *x\n200: ok\n",
        )
        .unwrap();
        let expected = json!({"a": [1, 2.5, true, null, "text"],
                              "b": [1, 2.5, true, null, "text"], "200": "ok"});
        assert_eq!(tree, expected);
        assert_eq!(
            parse(Format::Json, &expected.to_string()).unwrap(),
            expected
        );
    }

    // covers: REQ-193
    #[test]
    fn tags_aliases_that_explode_and_other_traps_are_refused() {
        let mut laughs = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for level in 1..10 {
            let below = format!("*a{}", level - 1);
            let list = vec![below; 10].join(", ");
            laughs.push_str(&format!("a{level}: &a{level} [{list}]\n"));
        }
        let long = format!(
            "a: &a {}\nb: [{}]\n",
            "y".repeat(1_000_000),
            vec!["*a"; 40].join(",")
        );
        let deep = "[".repeat(10_000);
        for (text, named) in [
            ("a: !secret value", "tags are not accepted: !secret"),
            ("!Thing {a: 1}", "tags are not accepted: !Thing"),
            (laughs.as_str(), ""),
            (long.as_str(), "too large once its aliases"),
            (deep.as_str(), ""),
            ("a: .nan", "JSON cannot hold"),
            ("{[1]: 2}", "not a single value"),
            ("a: 1\na: 2", "written twice"),
            ("a: 1\n---\nb: 2", "more than one document"),
        ] {
            let error = parse(Format::Yaml, text).unwrap_err().to_string();
            assert!(error.contains(named), "{named}: {error}");
        }
        assert!(parse(Format::Json, &deep).is_err());
        let large = " ".repeat(TEXT_MAX + 1);
        assert!(parse(Format::Json, &large).is_err());
    }
}
