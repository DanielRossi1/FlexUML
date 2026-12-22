//! `list_elements` and `list_relationships`: read-only search over the open
//! document that returns compact rows, so an agent does not have to read the
//! whole document to find ids.

use flexuml_domain::{relationship_points, Diagram, Element, Relationship};
use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::FlexUmlServer;

/// Rows returned when the caller gives no `limit`.
const DEFAULT_LIMIT: usize = 200;
/// Largest `limit` accepted.
const MAX_LIMIT: usize = 1000;

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListElementsRequest {
    #[schemars(description = "Only elements of this kind, e.g. `component`")]
    pub kind: Option<String>,
    #[schemars(description = "Only elements whose name contains this text (case-insensitive)")]
    pub name: Option<String>,
    #[schemars(description = "Only elements whose container (`parent`) has this id")]
    pub parent: Option<String>,
    #[schemars(description = "Only elements with this stereotype (case-insensitive)")]
    pub stereotype: Option<String>,
    #[schemars(description = "Most rows to return (default 200, maximum 1000)")]
    pub limit: Option<usize>,
    #[schemars(
        description = "Add geometry to each row: x, y, width, height and locked (default false keeps rows small)"
    )]
    pub geometry: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListRelationshipsRequest {
    #[schemars(description = "Only relationships of this kind, e.g. `dependency`")]
    pub kind: Option<String>,
    #[schemars(
        description = "Only relationships whose label contains this text (case-insensitive)"
    )]
    pub label: Option<String>,
    #[schemars(description = "Only relationships starting at this element id")]
    pub from: Option<String>,
    #[schemars(description = "Only relationships ending at this element id")]
    pub to: Option<String>,
    #[schemars(description = "Most rows to return (default 200, maximum 1000)")]
    pub limit: Option<usize>,
    #[schemars(
        description = "Add geometry to each row: `points` (the full routed polyline, anchors included), locked, sourceSide and targetSide (default false keeps rows small)"
    )]
    pub geometry: Option<bool>,
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn limit_of(limit: Option<usize>) -> usize {
    limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

fn element_matches(element: &Element, request: &ListElementsRequest) -> bool {
    request
        .kind
        .as_deref()
        .is_none_or(|kind| element.kind.as_str() == kind.trim())
        && request
            .name
            .as_deref()
            .is_none_or(|name| contains_ci(&element.name, name))
        && request
            .parent
            .as_deref()
            .is_none_or(|parent| element.parent.as_deref() == Some(parent.trim()))
        && request.stereotype.as_deref().is_none_or(|stereotype| {
            element
                .stereotype
                .as_deref()
                .is_some_and(|own| own.trim().eq_ignore_ascii_case(stereotype.trim()))
        })
}

fn relationship_matches(rel: &Relationship, request: &ListRelationshipsRequest) -> bool {
    request
        .kind
        .as_deref()
        .is_none_or(|kind| rel.kind.as_str() == kind.trim())
        && request.label.as_deref().is_none_or(|label| {
            rel.label
                .as_deref()
                .is_some_and(|own| contains_ci(own, label))
        })
        && request
            .from
            .as_deref()
            .is_none_or(|from| rel.from == from.trim())
        && request.to.as_deref().is_none_or(|to| rel.to == to.trim())
}

fn element_row(element: &Element, geometry: bool) -> Value {
    let mut row = json!({
        "id": element.id,
        "kind": element.kind.as_str(),
        "name": element.name,
    });
    if let Some(parent) = &element.parent {
        row["parent"] = json!(parent);
    }
    if let Some(stereotype) = &element.stereotype {
        row["stereotype"] = json!(stereotype);
    }
    if geometry {
        row["x"] = json!(element.x);
        row["y"] = json!(element.y);
        row["width"] = json!(element.width);
        row["height"] = json!(element.height);
        row["locked"] = json!(element.locked);
    }
    row
}

fn relationship_row(diagram: &Diagram, rel: &Relationship, geometry: bool) -> Value {
    let mut row = json!({
        "id": rel.id,
        "kind": rel.kind.as_str(),
        "from": rel.from,
        "to": rel.to,
    });
    if let Some(label) = &rel.label {
        row["label"] = json!(label);
    }
    if let Some(stereotype) = &rel.stereotype {
        row["stereotype"] = json!(stereotype);
    }
    if geometry {
        row["locked"] = json!(rel.locked);
        let points: Vec<Value> = relationship_points(diagram, rel)
            .iter()
            .map(|point| json!({"x": point.x, "y": point.y}))
            .collect();
        row["points"] = Value::Array(points);
    } else if rel.locked {
        row["locked"] = json!(true);
    }
    if let Some(side) = rel.source_side {
        row["sourceSide"] = json!(side.as_str());
    }
    if let Some(side) = rel.target_side {
        row["targetSide"] = json!(side.as_str());
    }
    row
}

/// `{count, returned, truncated, <key>: rows}` for the matching `rows`.
fn listing(key: &str, rows: Vec<Value>, limit: usize) -> Value {
    let count = rows.len();
    let returned: Vec<Value> = rows.into_iter().take(limit).collect();
    json!({
        "count": count,
        "returned": returned.len(),
        "truncated": count > returned.len(),
        key: returned,
    })
}

pub(super) fn list_elements(diagram: &Diagram, request: &ListElementsRequest) -> Value {
    let rows = diagram
        .elements
        .iter()
        .filter(|element| element_matches(element, request))
        .map(|element| element_row(element, request.geometry.unwrap_or(false)))
        .collect();
    listing("elements", rows, limit_of(request.limit))
}

pub(super) fn list_relationships(diagram: &Diagram, request: &ListRelationshipsRequest) -> Value {
    let rows = diagram
        .relationships
        .iter()
        .filter(|rel| relationship_matches(rel, request))
        .map(|rel| relationship_row(diagram, rel, request.geometry.unwrap_or(false)))
        .collect();
    listing("relationships", rows, limit_of(request.limit))
}

impl FlexUmlServer {
    pub(super) async fn list_elements_impl(
        &self,
        request: ListElementsRequest,
    ) -> Result<Value, String> {
        let diagram = self.manager.load_document(None).await?.domain()?;
        Ok(list_elements(&diagram, &request))
    }

    pub(super) async fn list_relationships_impl(
        &self,
        request: ListRelationshipsRequest,
    ) -> Result<Value, String> {
        let diagram = self.manager.load_document(None).await?.domain()?;
        Ok(list_relationships(&diagram, &request))
    }
}
