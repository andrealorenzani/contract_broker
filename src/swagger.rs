// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! Swagger 2.0 to OpenAPI 3 for the files imported in the browser, with the result of the build's
//! converter (`swagger-parser-v2-converter`, used by the Java plugins): both are tested against the
//! files of `tests/fixtures/swagger2/`. That converter has its own habits, which are kept: a schema
//! nested in another loses some keywords that a top-level one keeps. What this port does not handle
//! is refused by name, never converted in its own way. Nothing outside the document is read.

use serde_json::{Map, Value, json};

/// Most media types or schemes of one list: each repeats a schema in the result.
const LIST_MAX: usize = 10;
const ANY: &str = "*/*";
const FORM_TYPES: [&str; 2] = ["multipart/form-data", "application/x-www-form-urlencoded"];
const BASE64: &str = "^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$";
const METHODS: [&str; 7] = ["get", "put", "post", "delete", "options", "head", "patch"];

/// A converted document with what the user has to know about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    /// The OpenAPI 3 document.
    pub document: Value,
    /// The notes of the build's conversion.
    pub notes: Vec<String>,
}

/// Why a document is not converted. It names the part, never its content beyond that name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("this Swagger 2.0 document is not converted by the broker: {0}")]
pub struct Unsupported(String);

type Result<T> = std::result::Result<T, Unsupported>;
type Object = Map<String, Value>;

fn refuse<T>(what: impl Into<String>) -> Result<T> {
    Err(Unsupported(what.into()))
}

/// A name from the document, shortened for a message.
fn short(name: &str) -> String {
    name.chars().take(60).collect()
}

fn object<'a>(value: &'a Value, what: &str) -> Result<&'a Object> {
    value
        .as_object()
        .map_or_else(|| refuse(format!("{what} is not an object")), Ok)
}

fn text<'a>(value: Option<&'a Value>, what: &str) -> Result<&'a str> {
    value
        .and_then(Value::as_str)
        .map_or_else(|| refuse(format!("{what} is not a text")), Ok)
}

/// Puts the field unless it is absent or an empty text.
fn copy(from: &Object, to: &mut Object, key: &str) {
    match from.get(key) {
        None => {}
        Some(Value::String(text)) if text.is_empty() => {}
        Some(value) => {
            to.insert(key.into(), value.clone());
        }
    }
}

fn extensions(from: &Object, to: &mut Object) {
    for (key, value) in from {
        if key.starts_with("x-") {
            to.insert(key.clone(), value.clone());
        }
    }
}

/// Refuses a field that is neither known nor an extension.
fn only(from: &Object, known: &[&str], what: &str) -> Result<()> {
    match from
        .keys()
        .find(|key| !key.starts_with("x-") && !known.contains(&key.as_str()))
    {
        Some(key) => refuse(format!("'{}' of {what}", short(key))),
        None => Ok(()),
    }
}

/// A list of media types or schemes; an absent or empty one is `None`.
fn list(value: Option<&Value>, what: &str) -> Result<Option<Vec<String>>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let Some(items) = value.as_array() else {
        return refuse(format!("{what} is not a list"));
    };
    if items.len() > LIST_MAX {
        return refuse(format!("more than {LIST_MAX} entries in {what}"));
    }
    let items = items
        .iter()
        .map(|item| text(Some(item), what).map(str::to_owned))
        .collect::<Result<Vec<_>>>()?;
    Ok((!items.is_empty()).then_some(items))
}

/// Rewrites a reference to one of the three places a Swagger document may point to.
fn reference<'a>(value: &'a Value, prefix: &str) -> Result<&'a str> {
    let target = text(Some(value), "a $ref")?;
    target.strip_prefix(prefix).map_or_else(
        || {
            refuse(format!(
                "the reference '{}': only references to {prefix} are followed here",
                short(target)
            ))
        },
        Ok,
    )
}

fn pointer(section: &str, name: &str) -> Value {
    json!({ "$ref": format!("#/components/{section}/{name}") })
}

/// Where a schema stands: alone (a definition, a body, a response) or inside another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Top,
    Inside,
}

/// Number formats whose value the build's converter keeps inside a schema.
fn sized(format: Option<&str>) -> bool {
    matches!(format, Some("int32" | "int64" | "float" | "double"))
}

/// Whether `default` or `enum` of this type survives; `None` when the habit is not ported.
fn kept(keyword: &str, kind: &str, format: Option<&str>, at: At) -> Option<bool> {
    // A default of a list is lost everywhere.
    if kind == "array" && keyword == "default" {
        return Some(false);
    }
    if !matches!(kind, "string" | "integer" | "number" | "boolean") {
        return None;
    }
    if at == At::Top {
        return Some(true);
    }
    match (kind, format) {
        ("integer" | "number", None) => Some(false),
        ("integer" | "number", format) => sized(format).then_some(true),
        ("boolean", _) => Some(keyword == "default"),
        (_, Some("date" | "date-time")) => Some(keyword == "enum"),
        (_, Some("binary")) => Some(false),
        (_, Some("byte")) => Some(keyword == "default"),
        _ => Some(true),
    }
}

fn example(value: &Value, kind: &str) -> Result<Value> {
    let parsed = match (kind, value) {
        ("string", Value::Number(number)) => Some(Value::String(number.to_string())),
        ("string", Value::Bool(flag)) => Some(Value::String(flag.to_string())),
        ("integer" | "number", Value::String(text)) => serde_json::from_str(text)
            .ok()
            .filter(|v: &Value| v.is_number()),
        ("boolean", Value::String(text)) => text.parse().ok().map(Value::Bool),
        _ => Some(value.clone()),
    };
    parsed.map_or_else(
        || refuse(format!("an example that is not of the type {kind}")),
        Ok,
    )
}

fn schema(value: &Value, at: At) -> Result<Value> {
    let from = object(value, "a schema")?;
    if let Some(target) = from.get("$ref") {
        // As the build's converter, which drops what stands beside a reference.
        return Ok(pointer("schemas", reference(target, "#/definitions/")?));
    }
    let given = from.get("type").map(|v| text(Some(v), "a type"));
    let given = given.transpose()?;
    let format = from.get("format").and_then(Value::as_str);
    let kind = match given {
        Some(kind @ ("string" | "integer" | "number" | "boolean" | "object" | "array")) => kind,
        Some(other) => return refuse(format!("the type '{}' inside a schema", short(other))),
        None if from.contains_key("items") => return refuse("items without the type 'array'"),
        None => "object",
    };
    let mut to = Object::new();
    for (key, value) in from {
        match key.as_str() {
            "type" | "format" | "title" | "description" | "pattern" | "minimum" | "maximum"
            | "exclusiveMinimum" | "exclusiveMaximum" | "minLength" | "maxLength" | "minItems"
            | "maxItems" | "uniqueItems" | "multipleOf" | "xml" => {
                to.insert(key.clone(), value.clone());
            }
            // The build's converter keeps these on a map only.
            "minProperties" | "maxProperties" => {
                if from.contains_key("additionalProperties") {
                    to.insert(key.clone(), value.clone());
                }
            }
            // It loses what is required beside a combination.
            "required" => {
                if !from.contains_key("allOf") && !value.as_array().is_some_and(Vec::is_empty) {
                    to.insert(key.clone(), value.clone());
                }
            }
            "readOnly" => {
                if value == &Value::Bool(true) {
                    if at == At::Top {
                        return refuse("readOnly on a whole definition");
                    }
                    to.insert(key.clone(), value.clone());
                }
            }
            "default" | "enum" => match kept(key, kind, format, at) {
                Some(true) => {
                    to.insert(key.clone(), value.clone());
                }
                Some(false) => {}
                None => return refuse(format!("'{key}' on the type {kind}")),
            },
            "example" => {
                to.insert(key.clone(), example(value, kind)?);
            }
            "properties" => {
                let mut properties = Object::new();
                for (name, property) in object(value, "properties")? {
                    properties.insert(name.clone(), schema(property, At::Inside)?);
                }
                if at == At::Inside || !properties.is_empty() {
                    to.insert(key.clone(), Value::Object(properties));
                }
            }
            "additionalProperties" => {
                let additional = match value {
                    Value::Bool(_) => value.clone(),
                    other => schema(other, At::Inside)?,
                };
                to.insert(key.clone(), additional);
            }
            "items" => {
                to.insert(key.clone(), schema(value, At::Inside)?);
            }
            "allOf" => {
                let Some(parts) = value.as_array() else {
                    return refuse("allOf is not a list");
                };
                let parts = parts.iter().map(|part| schema(part, at));
                to.insert(key.clone(), Value::Array(parts.collect::<Result<_>>()?));
            }
            "discriminator" => {
                let property = text(Some(value), "a discriminator")?;
                if at == At::Top {
                    to.insert(key.clone(), json!({ "propertyName": property }));
                }
            }
            "externalDocs" => {
                if at == At::Top {
                    to.insert(key.clone(), value.clone());
                }
            }
            "x-nullable" => {
                if value == &Value::Bool(true) {
                    to.insert("nullable".into(), Value::Bool(true));
                }
                if at == At::Top {
                    to.insert(key.clone(), value.clone());
                }
            }
            "x-example" => {
                if at == At::Top {
                    to.insert(key.clone(), value.clone());
                }
            }
            extension if extension.starts_with("x-") => {
                to.insert(key.clone(), value.clone());
            }
            other => return refuse(format!("the schema keyword '{}'", short(other))),
        }
    }
    if given.is_none() {
        // A combination alone keeps no type of its own, except inside another schema.
        if !from.contains_key("allOf") || at == At::Inside {
            to.insert("type".into(), "object".into());
        }
    } else if at == At::Inside
        && kind == "object"
        && !["properties", "additionalProperties", "allOf"]
            .iter()
            .any(|key| from.contains_key(*key))
    {
        to.insert("properties".into(), json!({}));
    }
    if at == At::Inside && kind == "string" && format == Some("byte") {
        to.entry("pattern").or_insert_with(|| BASE64.into());
    }
    Ok(Value::Object(to))
}

/// The keywords of a parameter that describe its value.
const VALUE_KEYS: [&str; 17] = [
    "type",
    "format",
    "items",
    "default",
    "enum",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "minLength",
    "maxLength",
    "pattern",
    "minItems",
    "maxItems",
    "uniqueItems",
    "multipleOf",
    // An example of a parameter is lost by the build's converter.
    "example",
];

/// The schema of a parameter that is not a body: its value keywords and its extensions.
fn value_schema(from: &Object) -> Result<Object> {
    let kind = text(from.get("type"), "the type of a parameter")?;
    if !matches!(kind, "string" | "integer" | "number" | "boolean" | "array") {
        return refuse(format!("a parameter of type '{}'", short(kind)));
    }
    let binary = matches!(
        from.get("format").and_then(Value::as_str),
        Some("byte" | "binary")
    );
    let mut to = Object::new();
    for key in VALUE_KEYS {
        let Some(value) = from.get(key) else { continue };
        let value = match key {
            "example" => continue,
            "items" => schema(value, At::Inside)?,
            "default" | "enum" if binary || (kind == "array" && key == "default") => {
                return refuse(format!("'{key}' on a binary or list parameter"));
            }
            _ => value.clone(),
        };
        to.insert(key.into(), value);
    }
    extensions(from, &mut to);
    Ok(to)
}

/// How the values of a list are written in a request.
fn style(from: &Object, place: &str, to: &mut Object) -> Result<()> {
    if from.get("type").and_then(Value::as_str) != Some("array") {
        return Ok(());
    }
    let format = from.get("collectionFormat").and_then(Value::as_str);
    let (style, explode) = match (format.unwrap_or("csv"), place) {
        ("csv", "query") => ("form", Some(false)),
        ("csv", _) => ("simple", Some(false)),
        ("multi", "query") => ("form", Some(true)),
        ("pipes", "query") => ("pipeDelimited", None),
        ("ssv", "query") => ("spaceDelimited", None),
        (other, _) => {
            return refuse(format!(
                "collectionFormat '{}' in the {place}",
                short(other)
            ));
        }
    };
    to.insert("style".into(), style.into());
    if let Some(explode) = explode {
        to.insert("explode".into(), explode.into());
    }
    Ok(())
}

const PARAMETER_KEYS: [&str; 6] = [
    "name",
    "in",
    "description",
    "required",
    "allowEmptyValue",
    "collectionFormat",
];

fn parameter_keys(from: &Object) -> Result<()> {
    match from.keys().find(|key| {
        !key.starts_with("x-")
            && !PARAMETER_KEYS.contains(&key.as_str())
            && !VALUE_KEYS.contains(&key.as_str())
    }) {
        Some(key) => refuse(format!("'{}' of a parameter", short(key))),
        None => Ok(()),
    }
}

/// A parameter in the path, the query or a header.
fn parameter(from: &Object) -> Result<Value> {
    let place = text(from.get("in"), "the place of a parameter")?;
    if !matches!(place, "query" | "header" | "path") {
        return refuse(format!("a parameter in '{}' here", short(place)));
    }
    parameter_keys(from)?;
    let mut to = Object::new();
    for key in ["name", "in", "description", "allowEmptyValue"] {
        copy(from, &mut to, key);
    }
    if from.get("required") == Some(&Value::Bool(true)) {
        to.insert("required".into(), true.into());
    }
    style(from, place, &mut to)?;
    extensions(from, &mut to);
    to.insert("schema".into(), Value::Object(value_schema(from)?));
    Ok(Value::Object(to))
}

/// The request body of a `body` parameter.
fn body(from: &Object, consumes: Option<&[String]>) -> Result<Value> {
    only(
        from,
        &["name", "in", "description", "required", "schema"],
        "a body parameter",
    )?;
    let Some(content) = from.get("schema") else {
        return refuse("a body parameter without a schema");
    };
    let content = schema(content, At::Top)?;
    let mut types = Object::new();
    match consumes {
        Some(consumes) => {
            for media in consumes {
                types.insert(media.clone(), json!({ "schema": content }));
            }
        }
        None => {
            types.insert(ANY.into(), json!({ "schema": content }));
        }
    }
    let mut to = Object::new();
    copy(from, &mut to, "description");
    to.insert("content".into(), Value::Object(types));
    let required = from.get("required") == Some(&Value::Bool(true));
    to.insert("required".into(), required.into());
    extensions(from, &mut to);
    Ok(Value::Object(to))
}

/// The request body of the `formData` parameters.
fn form(parameters: &[&Object], consumes: Option<&[String]>) -> Result<Value> {
    let mut properties = Object::new();
    let mut required = Vec::new();
    for from in parameters {
        parameter_keys(from)?;
        let name = text(from.get("name"), "the name of a parameter")?;
        let mut to = if from.get("type").and_then(Value::as_str) == Some("file") {
            let mut to = Object::from_iter([
                ("type".to_owned(), Value::from("string")),
                ("format".to_owned(), Value::from("binary")),
            ]);
            extensions(from, &mut to);
            to
        } else {
            value_schema(from)?
        };
        copy(from, &mut to, "description");
        if from.get("required") == Some(&Value::Bool(true)) {
            required.push(Value::from(name));
        }
        properties.insert(name.into(), Value::Object(to));
    }
    let mut content = json!({ "type": "object", "properties": properties });
    let any = !required.is_empty();
    if any {
        content["required"] = Value::Array(required);
    }
    let mut types = Object::new();
    match consumes {
        Some(consumes) => {
            for media in consumes {
                if !FORM_TYPES.contains(&media.as_str()) {
                    return refuse(format!("form data sent as '{}'", short(media)));
                }
                types.insert(media.clone(), json!({ "schema": content }));
            }
        }
        None => {
            types.insert(FORM_TYPES[0].into(), json!({ "schema": content }));
        }
    }
    let mut to = json!({ "content": types });
    if any {
        to["required"] = true.into();
    }
    Ok(to)
}

fn header(value: &Value) -> Result<Value> {
    let from = object(value, "a response header")?;
    let kind = text(from.get("type"), "the type of a header")?;
    if !matches!(kind, "string" | "integer" | "number" | "boolean" | "array") {
        return refuse(format!("a header of type '{}'", short(kind)));
    }
    if let Some(key) = from
        .keys()
        .find(|key| *key != "description" && !VALUE_KEYS.contains(&key.as_str()))
    {
        return refuse(format!("'{}' of a header", short(key)));
    }
    let mut inner = from.clone();
    inner.remove("description");
    let mut to = Object::new();
    copy(from, &mut to, "description");
    to.insert("schema".into(), schema(&Value::Object(inner), At::Inside)?);
    Ok(Value::Object(to))
}

fn response(value: &Value, produces: Option<&[String]>) -> Result<Value> {
    let from = object(value, "a response")?;
    if let Some(target) = from.get("$ref") {
        return Ok(pointer("responses", reference(target, "#/responses/")?));
    }
    only(
        from,
        &["description", "schema", "headers", "examples"],
        "a response",
    )?;
    let mut content = Object::new();
    if let Some(given) = from.get("schema") {
        let of_type = given.get("type").and_then(Value::as_str);
        let converted = if of_type == Some("file") {
            json!({ "type": "string", "format": "binary" })
        } else if given.get("default").is_some()
            && sized(given.get("format").and_then(Value::as_str))
        {
            // The build's converter fails on this one.
            return refuse("a default on the number a response returns");
        } else {
            schema(given, At::Top)?
        };
        let any = [ANY.to_owned()];
        for media in produces.unwrap_or(&any) {
            content.insert(media.clone(), json!({ "schema": converted }));
        }
    }
    if let Some(examples) = from.get("examples") {
        for (media, example) in object(examples, "the examples of a response")? {
            let entry = content.entry(media.clone()).or_insert_with(|| json!({}));
            entry["example"] = example.clone();
        }
    }
    let mut to = Object::new();
    let description = text(from.get("description"), "the description of a response")?;
    to.insert("description".into(), description.into());
    to.insert("content".into(), Value::Object(content));
    if let Some(headers) = from.get("headers") {
        let mut converted = Object::new();
        for (name, value) in object(headers, "the headers of a response")? {
            converted.insert(name.clone(), header(value)?);
        }
        if !converted.is_empty() {
            to.insert("headers".into(), Value::Object(converted));
        }
    }
    extensions(from, &mut to);
    Ok(Value::Object(to))
}

/// What the operations share of the whole document.
struct Document<'a> {
    parameters: Option<&'a Object>,
    consumes: Option<Vec<String>>,
    produces: Option<Vec<String>>,
}

impl Document<'_> {
    /// Whether the shared parameter that is referred to is the body.
    fn shared_body(&self, name: &str) -> Result<bool> {
        let Some(found) = self.parameters.and_then(|all| all.get(name)) else {
            return refuse(format!("the unknown parameter '{}'", short(name)));
        };
        Ok(found.get("in").and_then(Value::as_str) == Some("body"))
    }

    fn operation(&self, value: &Value) -> Result<Value> {
        let from = object(value, "an operation")?;
        only(
            from,
            &[
                "tags",
                "summary",
                "description",
                "externalDocs",
                "operationId",
                "consumes",
                "produces",
                "parameters",
                "responses",
                "deprecated",
                "security",
            ],
            "an operation",
        )?;
        let own = list(from.get("consumes"), "consumes")?;
        let consumes = own.as_deref().or(self.consumes.as_deref());
        let own = list(from.get("produces"), "produces")?;
        let produces = own.as_deref().or(self.produces.as_deref());

        let mut to = Object::new();
        for key in [
            "tags",
            "summary",
            "description",
            "externalDocs",
            "operationId",
            "deprecated",
            "security",
        ] {
            copy(from, &mut to, key);
        }
        extensions(from, &mut to);
        let mut parameters = Vec::new();
        let mut request = None;
        let mut fields = Vec::new();
        let given = from.get("parameters").and_then(Value::as_array);
        for value in given.into_iter().flatten() {
            let one = object(value, "a parameter")?;
            let place = one.get("in").and_then(Value::as_str);
            let converted = if let Some(target) = one.get("$ref") {
                let name = reference(target, "#/parameters/")?;
                if !self.shared_body(name)? {
                    parameters.push(pointer("parameters", name));
                    continue;
                }
                pointer("requestBodies", name)
            } else if place == Some("body") {
                if let Some(name) = one.get("name") {
                    to.insert("x-codegen-request-body-name".into(), name.clone());
                }
                body(one, consumes)?
            } else if place == Some("formData") {
                fields.push(one);
                continue;
            } else {
                parameters.push(parameter(one)?);
                continue;
            };
            if request.replace(converted).is_some() {
                return refuse("two body parameters in one operation");
            }
        }
        if !fields.is_empty() && request.replace(form(&fields, consumes)?).is_some() {
            return refuse("a body and form data in one operation");
        }
        if !parameters.is_empty() {
            to.insert("parameters".into(), Value::Array(parameters));
        }
        if let Some(request) = request {
            to.insert("requestBody".into(), request);
        }
        let mut responses = Object::new();
        let given = from
            .get("responses")
            .map_or_else(|| refuse("an operation without responses"), Ok)?;
        for (code, value) in object(given, "the responses")? {
            let converted = if code.starts_with("x-") {
                value.clone()
            } else {
                response(value, produces)?
            };
            responses.insert(code.clone(), converted);
        }
        to.insert("responses".into(), Value::Object(responses));
        Ok(Value::Object(to))
    }

    fn path(&self, value: &Value) -> Result<Value> {
        let from = object(value, "a path")?;
        only(
            from,
            &[
                "get",
                "put",
                "post",
                "delete",
                "options",
                "head",
                "patch",
                "parameters",
            ],
            "a path",
        )?;
        let mut to = Object::new();
        extensions(from, &mut to);
        for method in METHODS {
            if let Some(operation) = from.get(method) {
                to.insert(method.into(), self.operation(operation)?);
            }
        }
        let mut parameters = Vec::new();
        let given = from.get("parameters").and_then(Value::as_array);
        for value in given.into_iter().flatten() {
            let one = object(value, "a parameter")?;
            if let Some(target) = one.get("$ref") {
                let name = reference(target, "#/parameters/")?;
                if self.shared_body(name)? {
                    return refuse("a body parameter shared by a whole path");
                }
                parameters.push(pointer("parameters", name));
            } else {
                parameters.push(parameter(one)?);
            }
        }
        if !parameters.is_empty() {
            to.insert("parameters".into(), Value::Array(parameters));
        }
        Ok(Value::Object(to))
    }
}

fn servers(from: &Object) -> Result<Value> {
    let base = match from.get("basePath") {
        Some(base) => text(Some(base), "basePath")?,
        None => "/",
    };
    let Some(host) = from.get("host") else {
        return Ok(json!([{ "url": base }]));
    };
    let host = text(Some(host), "host")?;
    if !base.starts_with('/') {
        return refuse("a basePath that does not start with '/'");
    }
    let servers = match list(from.get("schemes"), "schemes")? {
        None => vec![json!({ "url": format!("//{host}{base}") })],
        Some(schemes) => schemes
            .iter()
            .map(|scheme| json!({ "url": format!("{scheme}://{host}{base}") }))
            .collect(),
    };
    Ok(Value::Array(servers))
}

fn security_scheme(value: &Value) -> Result<Value> {
    let from = object(value, "a security definition")?;
    only(
        from,
        &[
            "type",
            "description",
            "name",
            "in",
            "flow",
            "authorizationUrl",
            "tokenUrl",
            "scopes",
        ],
        "a security definition",
    )?;
    let mut to = Object::new();
    copy(from, &mut to, "description");
    extensions(from, &mut to);
    match text(from.get("type"), "the type of a security definition")? {
        "basic" => {
            to.insert("type".into(), "http".into());
            to.insert("scheme".into(), "basic".into());
        }
        "apiKey" => {
            for key in ["type", "name", "in"] {
                copy(from, &mut to, key);
            }
        }
        "oauth2" => {
            let flow = match text(from.get("flow"), "an oauth2 flow")? {
                "implicit" => "implicit",
                "password" => "password",
                "application" => "clientCredentials",
                "accessCode" => "authorizationCode",
                other => return refuse(format!("the oauth2 flow '{}'", short(other))),
            };
            let mut details = Object::new();
            copy(from, &mut details, "authorizationUrl");
            copy(from, &mut details, "tokenUrl");
            let scopes = from.get("scopes").cloned().unwrap_or_else(|| json!({}));
            details.insert("scopes".into(), scopes);
            let flows = Object::from_iter([(flow.to_owned(), Value::Object(details))]);
            to.insert("flows".into(), Value::Object(flows));
            to.insert("type".into(), "oauth2".into());
        }
        other => return refuse(format!("a security definition of type '{}'", short(other))),
    }
    Ok(Value::Object(to))
}

/// Converts every entry of a section of the document.
fn section(
    from: &Object,
    name: &str,
    mut one: impl FnMut(&Value) -> Result<Option<Value>>,
) -> Result<Object> {
    let mut to = Object::new();
    if let Some(entries) = from.get(name) {
        for (key, value) in object(entries, name)? {
            if let Some(converted) = one(value)? {
                to.insert(key.clone(), converted);
            }
        }
    }
    Ok(to)
}

/// Whether any object of the tree has the field, with that text when one is given.
fn contains(value: &Value, field: &str, wanted: Option<&str>) -> bool {
    match value {
        Value::Object(map) => {
            map.get(field)
                .is_some_and(|found| wanted.is_none_or(|text| found.as_str() == Some(text)))
                || map.values().any(|child| contains(child, field, wanted))
        }
        Value::Array(items) => items.iter().any(|child| contains(child, field, wanted)),
        _ => false,
    }
}

fn notes(swagger: &Value) -> Vec<String> {
    let mut notes = vec![
        "Swagger 2.0 was converted to OpenAPI 3: types or names may differ; references to \
         #/definitions/ now point to #/components/schemas/"
            .to_owned(),
    ];
    if contains(swagger, "type", Some("file")) {
        notes.push("parameters of type 'file' became binary strings in a request body".into());
    }
    if contains(swagger, "collectionFormat", None) {
        notes.push("'collectionFormat' became a parameter style".into());
    }
    notes
}

/// Converts a Swagger 2.0 document.
pub fn convert(swagger: &Value) -> Result<Converted> {
    let from = object(swagger, "the document")?;
    only(
        from,
        &[
            "swagger",
            "info",
            "host",
            "basePath",
            "schemes",
            "consumes",
            "produces",
            "paths",
            "definitions",
            "parameters",
            "responses",
            "securityDefinitions",
            "security",
            "tags",
            "externalDocs",
        ],
        "the document",
    )?;
    let mut info = object(from.get("info").unwrap_or(&Value::Null), "info")?.clone();
    for key in ["title", "version"] {
        // YAML reads `version: 1.0` as a number.
        if let Some(Value::Number(number)) = info.get(key) {
            let number = number.to_string();
            info.insert(key.into(), number.into());
        }
    }
    let document = Document {
        parameters: from.get("parameters").and_then(Value::as_object),
        consumes: list(from.get("consumes"), "consumes")?,
        produces: list(from.get("produces"), "produces")?,
    };

    let mut to = Object::new();
    to.insert("openapi".into(), "3.0.1".into());
    to.insert("info".into(), Value::Object(info));
    to.insert("x-original-swagger-version".into(), "2.0".into());
    extensions(from, &mut to);
    copy(from, &mut to, "tags");
    copy(from, &mut to, "externalDocs");
    if from.get("security").and_then(Value::as_array) != Some(&Vec::new()) {
        copy(from, &mut to, "security");
    }
    to.insert("servers".into(), servers(from)?);

    let mut paths = Object::new();
    if let Some(given) = from.get("paths") {
        for (path, value) in object(given, "paths")? {
            if path.starts_with('/') {
                paths.insert(path.clone(), document.path(value)?);
            }
        }
    }
    to.insert("paths".into(), Value::Object(paths));

    let mut bodies = Object::new();
    let mut parameters = Object::new();
    for (name, value) in document.parameters.into_iter().flatten() {
        let one = object(value, "a parameter")?;
        if one.get("in").and_then(Value::as_str) == Some("body") {
            bodies.insert(name.clone(), body(one, document.consumes.as_deref())?);
        } else {
            parameters.insert(name.clone(), parameter(one)?);
        }
    }
    let mut components = Object::new();
    for (name, entries) in [
        (
            "schemas",
            section(from, "definitions", |value| {
                schema(value, At::Top).map(Some)
            })?,
        ),
        ("parameters", parameters),
        ("requestBodies", bodies),
        (
            "responses",
            section(from, "responses", |value| {
                response(value, document.produces.as_deref()).map(Some)
            })?,
        ),
        (
            "securitySchemes",
            section(from, "securityDefinitions", |value| {
                security_scheme(value).map(Some)
            })?,
        ),
    ] {
        if !entries.is_empty() {
            components.insert(name.into(), Value::Object(entries));
        }
    }
    to.insert("components".into(), Value::Object(components));
    Ok(Converted {
        document: Value::Object(to),
        notes: notes(swagger),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal(extra: Value) -> Value {
        let mut document = json!({"swagger": "2.0", "info": {"title": "t", "version": 1}});
        for (key, value) in extra.as_object().unwrap() {
            document[key] = value.clone();
        }
        document
    }

    fn operation(operation: Value) -> Value {
        minimal(json!({"paths": {"/a": {"post": operation}}}))
    }

    // covers: REQ-193
    #[test]
    fn what_is_not_ported_is_refused_by_name_and_references_are_not_followed() {
        let ok = json!({"200": {"description": "ok"}});
        let answer = |schema: Value| {
            operation(json!({"responses": {"200": {"description": "d", "schema": schema}}}))
        };
        let parameter = |parameter: Value| {
            operation(json!({"parameters": [parameter], "responses": ok.clone()}))
        };
        for (document, named) in [
            (answer(json!({"anyOf": []})), "'anyOf'"),
            (
                answer(json!({"$ref": "other.json#/definitions/A"})),
                "other.json#/definitions/A",
            ),
            (
                answer(json!({"$ref": "http://example.org/a"})),
                "http://example.org/a",
            ),
            (
                answer(json!({"type": "integer", "format": "int64", "default": 1})),
                "a default on the number",
            ),
            (answer(json!({"type": "null"})), "the type 'null'"),
            (
                parameter(json!({"name": "q", "in": "query", "type": "array",
                                 "items": {"type": "string"}, "collectionFormat": "tsv"})),
                "collectionFormat 'tsv'",
            ),
            (
                parameter(json!({"name": "q", "in": "cookie", "type": "string"})),
                "in 'cookie'",
            ),
            (
                parameter(json!({"$ref": "#/parameters/Gone"})),
                "unknown parameter 'Gone'",
            ),
            (
                parameter(json!({"name": "b", "in": "body"})),
                "without a schema",
            ),
            (minimal(json!({"webhooks": {}})), "'webhooks'"),
            (
                minimal(json!({"paths": {"/a": {"$ref": "a.yaml"}}})),
                "'$ref' of a path",
            ),
            (
                operation(json!({"schemes": ["ws"], "responses": ok.clone()})),
                "'schemes'",
            ),
            (
                minimal(json!({"produces": vec!["a/b"; LIST_MAX + 1]})),
                "more than 10",
            ),
            (json!({"swagger": "2.0"}), "info is not an object"),
        ] {
            let error = convert(&document).unwrap_err().to_string();
            assert!(error.contains(named), "{named}: {error}");
        }
    }

    // covers: REQ-193
    #[test]
    fn a_number_as_title_or_version_becomes_text() {
        let converted = convert(&minimal(json!({}))).unwrap();
        assert_eq!(converted.document["info"]["version"], "1");
        assert_eq!(converted.document["openapi"], "3.0.1");
        assert_eq!(converted.notes.len(), 1);
    }
}
