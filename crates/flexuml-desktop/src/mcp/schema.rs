//! Normalises tool schemas for strict MCP clients.
//!
//! rmcp derives input schemas with schemars for JSON Schema 2020-12. Several
//! hosts (VS Code, Cursor, OpenAI-style function calling and similar) accept
//! only a conservative subset: no `$schema`, `$ref` or `$defs`, no `null` type
//! unions or `anyOf` wrappers for optional fields, no non-standard numeric
//! formats, and a root object that always declares `properties`.
//!
//! [`sanitize_tool`] rewrites every tool into that subset in one place, so the
//! rest of the server keeps using the natural Rust types.

use std::sync::Arc;

use rmcp::model::Tool;
use serde_json::{json, Map, Value};

/// Keywords that carry no meaning for a client and are removed everywhere.
const DROPPED_KEYWORDS: &[&str] = &[
    "$schema",
    "$id",
    "$comment",
    "$defs",
    "definitions",
    "title",
    "nullable",
    "examples",
];

/// Keywords whose value is instance data, not a schema; copied untouched.
const DATA_KEYWORDS: &[&str] = &["enum", "const", "default"];

/// Keywords whose value maps names to schemas.
const SCHEMA_MAP_KEYWORDS: &[&str] = &["properties", "patternProperties"];

/// Keywords whose value is a schema or an array of schemas.
const SCHEMA_KEYWORDS: &[&str] = &[
    "items",
    "additionalProperties",
    "not",
    "contains",
    "propertyNames",
    "anyOf",
    "oneOf",
    "allOf",
    "prefixItems",
];

/// String formats every JSON Schema draft-07 validator knows. Numeric formats
/// such as `uint32`, `int64`, `double` or `float` are dropped.
const STANDARD_FORMATS: &[&str] = &[
    "date-time",
    "date",
    "time",
    "email",
    "hostname",
    "ipv4",
    "ipv6",
    "uri",
    "uri-reference",
    "regex",
];

/// Rewrites a tool so its input schema is draft-07 compatible and self
/// contained, and drops the output schema.
///
/// Output schemas are not emitted: structured results are arbitrary JSON and
/// strict clients validate `structuredContent` against the declared schema, so
/// a mismatch would make them refuse the tool.
pub fn sanitize_tool(tool: &mut Tool) {
    tool.input_schema = Arc::new(sanitize_input_schema(&tool.input_schema));
    tool.output_schema = None;
}

/// Sanitizes a root input schema. The result is always an object schema with
/// `type` and `properties`, and never has an empty `required` list.
pub fn sanitize_input_schema(schema: &Map<String, Value>) -> Map<String, Value> {
    let definitions = collect_definitions(schema);
    let mut root = match clean(
        &Value::Object(schema.clone()),
        &definitions,
        &mut Vec::new(),
    ) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    root.insert("type".to_owned(), json!("object"));
    if !root.get("properties").is_some_and(Value::is_object) {
        root.insert("properties".to_owned(), json!({}));
    }
    if root
        .get("required")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
    {
        root.remove("required");
    }
    root
}

fn collect_definitions(schema: &Map<String, Value>) -> Map<String, Value> {
    let mut definitions = Map::new();
    for key in ["$defs", "definitions"] {
        if let Some(Value::Object(map)) = schema.get(key) {
            definitions.extend(
                map.iter()
                    .map(|(name, value)| (name.clone(), value.clone())),
            );
        }
    }
    definitions
}

fn clean(value: &Value, definitions: &Map<String, Value>, stack: &mut Vec<String>) -> Value {
    match value {
        // `true` means "anything"; some clients reject boolean schemas.
        Value::Bool(true) => json!({}),
        Value::Bool(false) => json!({ "not": {} }),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| clean(item, definitions, stack))
                .collect(),
        ),
        Value::Object(map) => clean_object(map, definitions, stack),
        other => other.clone(),
    }
}

fn clean_object(
    map: &Map<String, Value>,
    definitions: &Map<String, Value>,
    stack: &mut Vec<String>,
) -> Value {
    if let Some(Value::String(reference)) = map.get("$ref") {
        return inline_reference(reference, map, definitions, stack);
    }

    let mut out = Map::new();
    for (key, value) in map {
        if DROPPED_KEYWORDS.contains(&key.as_str()) {
            continue;
        }
        let cleaned = if DATA_KEYWORDS.contains(&key.as_str()) {
            value.clone()
        } else if key == "format" {
            match value.as_str() {
                Some(format) if STANDARD_FORMATS.contains(&format) => value.clone(),
                _ => continue,
            }
        } else if key == "type" {
            clean_type(value)
        } else if key == "required" {
            match value.as_array() {
                Some(names) if names.is_empty() => continue,
                _ => value.clone(),
            }
        } else if SCHEMA_MAP_KEYWORDS.contains(&key.as_str()) {
            match value {
                Value::Object(schemas) => Value::Object(
                    schemas
                        .iter()
                        .map(|(name, schema)| (name.clone(), clean(schema, definitions, stack)))
                        .collect(),
                ),
                other => other.clone(),
            }
        } else if SCHEMA_KEYWORDS.contains(&key.as_str()) {
            clean(value, definitions, stack)
        } else {
            value.clone()
        };
        out.insert(key.clone(), cleaned);
    }
    collapse_optional_branches(&mut out);
    Value::Object(out)
}

fn inline_reference(
    reference: &str,
    map: &Map<String, Value>,
    definitions: &Map<String, Value>,
    stack: &mut Vec<String>,
) -> Value {
    let name = reference.rsplit('/').next().unwrap_or_default();
    let target = match definitions.get(name) {
        Some(target) if !stack.iter().any(|entry| entry == name) => {
            stack.push(name.to_owned());
            let cleaned = clean(target, definitions, stack);
            stack.pop();
            cleaned
        }
        // Unknown or recursive reference: accept any value rather than guess.
        _ => json!({}),
    };
    let Value::Object(mut resolved) = target else {
        return target;
    };
    // Sibling keywords next to `$ref` (such as a description) take precedence.
    for (key, value) in map {
        if key != "$ref" && !DROPPED_KEYWORDS.contains(&key.as_str()) {
            resolved.insert(key.clone(), clean(value, definitions, stack));
        }
    }
    Value::Object(resolved)
}

/// `["string", "null"]` becomes `"string"`: optionality is expressed by the
/// field being absent from `required`, not by a nullable type union.
fn clean_type(value: &Value) -> Value {
    let Value::Array(types) = value else {
        return value.clone();
    };
    let concrete: Vec<&Value> = types
        .iter()
        .filter(|item| item.as_str() != Some("null"))
        .collect();
    match concrete.as_slice() {
        [] => json!("null"),
        [single] => (*single).clone(),
        _ => Value::Array(concrete.into_iter().cloned().collect()),
    }
}

/// `anyOf: [X, {"type": "null"}]` (how schemars encodes `Option<X>` on some
/// paths) becomes `X`. Other unions are kept as they are.
fn collapse_optional_branches(out: &mut Map<String, Value>) {
    for combinator in ["anyOf", "oneOf"] {
        let Some(Value::Array(branches)) = out.get(combinator).cloned() else {
            continue;
        };
        let concrete: Vec<Value> = branches
            .into_iter()
            .filter(|branch| !is_null_schema(branch))
            .collect();
        out.remove(combinator);
        match concrete.len() {
            0 => {}
            1 => {
                if let Value::Object(branch) = &concrete[0] {
                    for (key, value) in branch {
                        out.entry(key.clone()).or_insert_with(|| value.clone());
                    }
                } else {
                    out.insert(combinator.to_owned(), Value::Array(concrete));
                }
            }
            _ => {
                out.insert(combinator.to_owned(), Value::Array(concrete));
            }
        }
    }
}

fn is_null_schema(branch: &Value) -> bool {
    branch.get("type").and_then(Value::as_str) == Some("null")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sanitize(value: Value) -> Value {
        let Value::Object(map) = value else {
            panic!("schema must be an object");
        };
        Value::Object(sanitize_input_schema(&map))
    }

    #[test]
    fn drops_dialect_and_definitions_and_inlines_refs() {
        let schema = sanitize(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$defs": { "Point": { "type": "object", "properties": { "x": { "type": "number", "format": "double" } }, "required": ["x"] } },
            "type": "object",
            "properties": { "at": { "$ref": "#/$defs/Point", "description": "where" } }
        }));
        assert!(schema.get("$schema").is_none());
        assert!(schema.get("$defs").is_none());
        let at = &schema["properties"]["at"];
        assert_eq!(at["type"], "object");
        assert_eq!(at["description"], "where");
        assert_eq!(at["properties"]["x"]["type"], "number");
        assert!(at["properties"]["x"].get("format").is_none());
    }

    #[test]
    fn optional_fields_use_plain_types() {
        let schema = sanitize(json!({
            "type": "object",
            "properties": {
                "name": { "type": ["string", "null"] },
                "options": { "anyOf": [{ "$ref": "#/$defs/Opts" }, { "type": "null" }] }
            },
            "required": [],
            "$defs": { "Opts": { "type": "object", "properties": { "n": { "type": ["integer", "null"], "format": "uint32", "minimum": 0 } } } }
        }));
        assert_eq!(schema["properties"]["name"]["type"], "string");
        assert_eq!(schema["properties"]["options"]["type"], "object");
        assert!(schema["properties"]["options"].get("anyOf").is_none());
        assert_eq!(
            schema["properties"]["options"]["properties"]["n"]["type"],
            "integer"
        );
        assert!(schema["properties"]["options"]["properties"]["n"]
            .get("format")
            .is_none());
        assert_eq!(
            schema["properties"]["options"]["properties"]["n"]["minimum"],
            0
        );
        assert!(schema.get("required").is_none());
    }

    #[test]
    fn boolean_schemas_become_empty_objects() {
        let schema = sanitize(json!({ "type": "object", "properties": { "any": true } }));
        assert_eq!(schema["properties"]["any"], json!({}));
    }

    #[test]
    fn root_always_declares_object_and_properties() {
        let schema = sanitize(json!({}));
        assert_eq!(schema, json!({ "type": "object", "properties": {} }));
    }

    #[test]
    fn property_named_like_a_keyword_is_kept() {
        let schema = sanitize(json!({
            "type": "object",
            "properties": { "title": { "type": "string", "title": "Title" } }
        }));
        assert_eq!(schema["properties"]["title"], json!({ "type": "string" }));
    }
}
