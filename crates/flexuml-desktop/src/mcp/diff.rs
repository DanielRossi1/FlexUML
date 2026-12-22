//! Compact change list between two diagrams, used by `diff_document` and
//! `preview_batch`. Pure function over the DTOs: no editor or disk access.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::dto::{DiagramDto, LayoutMarginsDto};

/// Entries listed per category; the summary counts are always complete.
const MAX_LISTED: usize = 100;

/// Numbers closer than this are considered equal (Markdown round trips).
const EPSILON: f64 = 1e-6;

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < EPSILON,
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| values_equal(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, x)| y.get(key).is_some_and(|y| values_equal(x, y)))
        }
        _ => a == b,
    }
}

/// Names of the fields whose values differ, in alphabetical order.
fn changed_fields(before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<String> {
    let mut keys: Vec<&String> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| match (before.get(*key), after.get(*key)) {
            (Some(a), Some(b)) => !values_equal(a, b),
            (None, None) => false,
            // An absent optional field equals an explicit null.
            (Some(a), None) | (None, Some(a)) => !a.is_null(),
        })
        .cloned()
        .collect()
}

/// Items keyed by id, as JSON objects.
fn index<T: serde::Serialize>(
    items: &[T],
    id_of: impl Fn(&T) -> &str,
) -> BTreeMap<String, Map<String, Value>> {
    items
        .iter()
        .filter_map(|item| match serde_json::to_value(item) {
            Ok(Value::Object(map)) => Some((id_of(item).to_owned(), map)),
            _ => None,
        })
        .collect()
}

fn capped<T>(mut list: Vec<T>, truncated: &mut bool) -> Vec<T> {
    if list.len() > MAX_LISTED {
        list.truncate(MAX_LISTED);
        *truncated = true;
    }
    list
}

fn position(map: &Map<String, Value>) -> Value {
    json!({"x": map.get("x"), "y": map.get("y")})
}

/// Compares `before` with `after`; every category is sorted by id.
pub fn diff_diagrams(before: &DiagramDto, after: &DiagramDto) -> Value {
    let old_elements = index(&before.elements, |e| &e.id);
    let new_elements = index(&after.elements, |e| &e.id);
    let old_relationships = index(&before.relationships, |r| &r.id);
    let new_relationships = index(&after.relationships, |r| &r.id);

    let mut elements_added = Vec::new();
    let mut elements_removed = Vec::new();
    let mut elements_updated = Vec::new();
    let mut elements_moved = Vec::new();
    for (id, new) in &new_elements {
        let Some(old) = old_elements.get(id) else {
            elements_added.push(id.clone());
            continue;
        };
        let fields = changed_fields(old, new);
        let moved = fields.iter().any(|field| field == "x" || field == "y");
        let other: Vec<String> = fields
            .into_iter()
            .filter(|field| field != "x" && field != "y")
            .collect();
        if moved {
            elements_moved.push(json!({"id": id, "from": position(old), "to": position(new)}));
        }
        if !other.is_empty() {
            elements_updated.push(json!({"id": id, "fields": other}));
        }
    }
    elements_removed.extend(
        old_elements
            .keys()
            .filter(|id| !new_elements.contains_key(*id))
            .cloned(),
    );

    let mut relationships_added = Vec::new();
    let mut relationships_removed = Vec::new();
    let mut relationships_updated = Vec::new();
    let mut relationships_rerouted = Vec::new();
    for (id, new) in &new_relationships {
        let Some(old) = old_relationships.get(id) else {
            relationships_added.push(id.clone());
            continue;
        };
        let fields = changed_fields(old, new);
        if fields.iter().any(|field| field == "waypoints") {
            relationships_rerouted.push(id.clone());
        }
        let other: Vec<String> = fields
            .into_iter()
            .filter(|field| field != "waypoints")
            .collect();
        if !other.is_empty() {
            relationships_updated.push(json!({"id": id, "fields": other}));
        }
    }
    relationships_removed.extend(
        old_relationships
            .keys()
            .filter(|id| !new_relationships.contains_key(*id))
            .cloned(),
    );

    let mut diagram_fields = Vec::new();
    if before.title != after.title {
        diagram_fields.push("title");
    }
    if before.kind != after.kind {
        diagram_fields.push("kind");
    }
    if before.description != after.description {
        diagram_fields.push("description");
    }
    // Absent and default margins both mean the defaults, so compare the
    // normalised values.
    let effective = |layout: Option<LayoutMarginsDto>| {
        layout
            .map(flexuml_domain::LayoutMargins::from)
            .and_then(flexuml_domain::LayoutMargins::normalized)
    };
    if effective(before.layout) != effective(after.layout) {
        diagram_fields.push("layout");
    }
    let meta_pairs = [
        ("subtitle", &before.meta.subtitle, &after.meta.subtitle),
        ("project", &before.meta.project, &after.meta.project),
        ("author", &before.meta.author, &after.meta.author),
        (
            "organization",
            &before.meta.organization,
            &after.meta.organization,
        ),
        ("version", &before.meta.version, &after.meta.version),
        ("status", &before.meta.status, &after.meta.status),
        ("date", &before.meta.date, &after.meta.date),
    ];
    for (name, old, new) in meta_pairs {
        if old != new {
            diagram_fields.push(name);
        }
    }
    let meta_flags = [
        ("frame", before.meta.frame, after.meta.frame),
        ("showTitle", before.meta.show_title, after.meta.show_title),
        (
            "titleBlock",
            before.meta.title_block,
            after.meta.title_block,
        ),
    ];
    for (name, old, new) in meta_flags {
        if old != new {
            diagram_fields.push(name);
        }
    }

    let summary = json!({
        "elementsAdded": elements_added.len(),
        "elementsRemoved": elements_removed.len(),
        "elementsUpdated": elements_updated.len(),
        "elementsMoved": elements_moved.len(),
        "relationshipsAdded": relationships_added.len(),
        "relationshipsRemoved": relationships_removed.len(),
        "relationshipsUpdated": relationships_updated.len(),
        "relationshipsRerouted": relationships_rerouted.len(),
    });
    let changed = !diagram_fields.is_empty()
        || summary
            .as_object()
            .is_some_and(|counts| counts.values().any(|count| count.as_u64() != Some(0)));
    let mut truncated = false;
    json!({
        "changed": changed,
        "summary": summary,
        "diagram": {"fields": diagram_fields},
        "elements": {
            "added": capped(elements_added, &mut truncated),
            "removed": capped(elements_removed, &mut truncated),
            "updated": capped(elements_updated, &mut truncated),
            "moved": capped(elements_moved, &mut truncated),
        },
        "relationships": {
            "added": capped(relationships_added, &mut truncated),
            "removed": capped(relationships_removed, &mut truncated),
            "updated": capped(relationships_updated, &mut truncated),
            "rerouted": capped(relationships_rerouted, &mut truncated),
        },
        "truncated": truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::{Diagram, DiagramKind};

    fn dto(build: impl FnOnce(&mut Diagram)) -> DiagramDto {
        let mut diagram = flexuml_samples::sample_diagram(DiagramKind::Class);
        build(&mut diagram);
        DiagramDto::from(&diagram)
    }

    #[test]
    fn identical_diagrams_have_no_changes() {
        let a = dto(|_| {});
        let result = diff_diagrams(&a, &a.clone());
        assert_eq!(result["changed"], json!(false));
    }

    #[test]
    fn layout_change_alone_is_reported() {
        let before = dto(|_| {});
        let after = dto(|diagram| {
            diagram.layout = Some(flexuml_domain::LayoutMargins {
                node_node: 99.0,
                node_edge: 12.0,
                edge_edge: 8.0,
            });
        });
        let result = diff_diagrams(&before, &after);
        assert_eq!(result["changed"], json!(true));
        assert_eq!(result["diagram"]["fields"], json!(["layout"]));
    }

    #[test]
    fn metadata_changes_alone_are_reported() {
        let before = dto(|_| {});
        let fields = [
            ("subtitle", "Sub"),
            ("project", "Proj"),
            ("author", "Someone"),
            ("organization", "Org"),
            ("version", "2.0"),
            ("status", "Draft"),
            ("date", "2026-01-02"),
        ];
        for (field, value) in fields {
            let after = dto(|diagram| match field {
                "subtitle" => diagram.meta.subtitle = value.to_owned(),
                "project" => diagram.meta.project = value.to_owned(),
                "author" => diagram.meta.author = value.to_owned(),
                "organization" => diagram.meta.organization = value.to_owned(),
                "version" => diagram.meta.version = value.to_owned(),
                "status" => diagram.meta.status = value.to_owned(),
                _ => diagram.meta.date = value.to_owned(),
            });
            let result = diff_diagrams(&before, &after);
            assert_eq!(result["changed"], json!(true), "{field} should count");
            assert_eq!(result["diagram"]["fields"], json!([field]));
        }
        let flags = ["frame", "showTitle", "titleBlock"];
        for flag in flags {
            let after = dto(|diagram| match flag {
                "frame" => diagram.meta.frame = !diagram.meta.frame,
                "showTitle" => diagram.meta.show_title = !diagram.meta.show_title,
                _ => diagram.meta.title_block = !diagram.meta.title_block,
            });
            let result = diff_diagrams(&before, &after);
            assert_eq!(result["changed"], json!(true), "{flag} should count");
        }
    }

    #[test]
    fn reports_added_removed_updated_and_moved() {
        let before = dto(|_| {});
        let first = before.elements[0].id.clone();
        let second = before.elements[1].id.clone();
        let after = dto(|diagram| {
            diagram.elements[0].x += 40.0;
            diagram.elements[1].name = "Renamed".to_owned();
            let mut extra = diagram.elements[0].clone();
            extra.id = "extra-one".to_owned();
            diagram.elements.push(extra);
        });
        let result = diff_diagrams(&before, &after);
        assert_eq!(result["changed"], json!(true));
        assert_eq!(result["elements"]["added"], json!(["extra-one"]));
        assert_eq!(result["elements"]["moved"][0]["id"], json!(first));
        assert_eq!(result["elements"]["updated"][0]["id"], json!(second));
        assert_eq!(result["elements"]["updated"][0]["fields"], json!(["name"]));
        let reverse = diff_diagrams(&after, &before);
        assert_eq!(reverse["elements"]["removed"], json!(["extra-one"]));
    }
}
