//! rmcp server handler, tool definitions and HTTP router for the embedded
//! Model Context Protocol endpoint.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::Router;
use base64::Engine as _;
use flexuml_application::ExportFormat;
use flexuml_domain::{
    check_layout, element_allowed, find_element, find_relationship, place_new_elements,
    relationship_allowed, reroute_attached, reroute_relationships, route_relationship, Diagram,
    DiagramKind, LayoutDirection, LayoutOptions, Point, DIAGRAM_SPECS,
};
use flexuml_samples::sample_diagram;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Implementation, ListResourceTemplatesResult, ListResourcesResult,
    PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult,
    Resource, ResourceContents, ResourceTemplate, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{schemars, tool, tool_handler, tool_router, RoleServer, ServerHandler};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use super::ops::{
    element_default_name, element_from_fields, format_geometry_issues, geometry_issues_for,
    next_element_id, next_message_order, next_relationship_id, non_empty, place_and_route,
    relationship_from_fields, run_auto_layout, validation_report, validation_report_from,
    ElementFields, RelationshipFields,
};
use super::schema::sanitize_tool;
use super::{LiveDocument, McpManager};
use crate::dto::{build_catalog, DiagramDto, LayoutOptionsDto, ValidationReportDto};

pub const TOOL_NAMES: &[&str] = &[
    "get_catalog",
    "get_example",
    "get_document",
    "create_diagram",
    "import_mermaid",
    "open_document",
    "save_document",
    "apply_markdown",
    "add_element",
    "update_element",
    "remove_element",
    "add_relationship",
    "update_relationship",
    "remove_relationship",
    "validate_diagram",
    "layout_diagram",
    "export_diagram",
    "apply_batch",
];

pub const RESOURCE_NAMES: &[&str] = &[
    "flexuml://guide",
    "flexuml://markdown-format",
    "flexuml://uml-support",
    "flexuml://document",
    "flexuml://examples/{kind}",
];

pub const GUIDE: &str = r#"# FlexUML MCP guide

FlexUML is a desktop UML and diagram editor that stores every diagram as a
readable Markdown file (YAML front matter + a ```flexuml YAML block). This MCP
server runs inside the desktop application and edits the document currently
open in the editor live through the frontend bridge.

## Recommended workflow
1. Call `get_document` to inspect the current diagram, its validation report
   and layout warnings.
2. Create or open a document with `create_diagram` / `open_document`, use
   `import_mermaid` to migrate Mermaid sources, or use `apply_markdown` for
   hand-authored Markdown.
3. Describe semantics only (elements, names, relationships). Omit coordinates,
   sizes and waypoints: FlexUML places, sizes and routes them. Use
   `add_element`, `update_element`, `remove_element`, `add_relationship`,
   `update_relationship` and `remove_relationship` for single changes, and
   `apply_batch` for many changes at once.
4. `apply_batch` takes ordered operations (`op` plus the same fields as the
   single tools). Later operations may reference ids created earlier in the
   batch. Nothing is changed unless every operation and every check passes; the
   error names the failing operation index.
5. Call `layout_diagram` to run the deterministic auto-layout when a diagram
   has grown (locks are respected), or `validate_diagram` to inspect guardrail
   issues without changing anything.
6. Use `export_diagram` to generate Mermaid, PlantUML, SVG or PNG output.

## Layout guardrails
- Minimum default margins: 24 units between nodes, 16 units between nodes and
  unrelated edges, 12 units between parallel edges. Edges may not pass through
  unrelated elements; crossings are reported as warnings, not errors, and
  collinear overlap or near-parallel routes closer than the margin are errors.
- Relationships are auto-routed. `add_relationship` without `waypoints` computes
  a route around elements and away from other relationships. Moving or resizing
  an element re-routes its relationships unless you pass `override: true`.
  Explicit `waypoints` are used as given when the relationship is created.
- Background layers (`system_boundary`, `architecture_boundary`, `partition`,
  `fragment`, `graph_group`, `state_region`), child elements with a `parent`
  and `port` elements are exempt from node spacing checks.
- When you omit `x`/`y` on `add_element`, FlexUML places the element in a
  deterministic free spot. Explicit coordinates that violate the guardrails
  are rejected unless you pass `override: true`.
- Elements with `locked: true` cannot be moved, resized, reparented or deleted
  unless you pass `override: true`. Auto-layout never moves locked elements.
- Always prefer omitting coordinates and letting FlexUML auto-place elements,
  then run `layout_diagram` for the final arrangement.
- Semantic-only mode: x/y/width/height on elements and waypoints on
  relationships are optional. When they are missing FlexUML decides the
  placement, catalog sizes and automatic arrow routing.

## Diagram kinds
The catalog supports 21 diagram kinds: 14 UML 2.5 diagrams (class, object,
component, composite, package, deployment, profile, usecase, activity, state,
sequence, communication, interaction-overview, timing) plus C4 (C4Context,
C4Container, C4Component, C4Code), DAG, DFD and Generic Graph. Use
`get_catalog` for allowed element and relationship kinds per diagram, and read
`flexuml://uml-support` for a compact reference.

## Conventions
- Coordinates and sizes are in world units; the canvas origin is top-left.
- IDs are short kebab-case identifiers. If omitted on creation they are
  generated deterministically (`class-1`, `msg-1`, ...).
- `props` carry adapter metadata such as sequence fragment `operator`, branch
  labels, guard conditions, C4 `technology`, activity `orientation`, styles
  (`shape`, `style`, `color`) and message `activate`/`deactivate`.
- Tool results are structured JSON. Errors are returned as tool errors with an
  explanation and a suggested fix.
"#;

pub const MARKDOWN_FORMAT: &str = r#"# FlexUML Markdown format

A FlexUML document is a Markdown file made of three parts:

```markdown
---
flexuml: 1
type: class
title: Order system
---

# Order system

Description in Markdown.

```flexuml
id: diagram-example
elements:
  - id: customer
    kind: class
    name: Customer
    x: 0.0
    y: 0.0
    width: 260.0
    height: 140.0
    stereotype: entity
    attributes:
      - + id: UUID
    methods:
      - + placeOrder(): Order
    color: '#4f46e5'
    parent: package-1
    locked: true
    props:
      operator: alt
relationships:
  - id: rel-1
    kind: association
    from: customer
    to: order
    label: places
    source_multiplicity: '1'
    target_multiplicity: '0..*'
    order: 1
    waypoints:
      - x: 120.0
        y: 80.0
    props:
      protocol: HTTPS
```

## Notes
- Front matter keys: `flexuml` (must be `1`), `type` (one of the 21 diagram
  kinds), `title`.
- The body heading and paragraphs are the diagram description.
- `elements` and `relationships` are YAML lists. Optional fields are omitted
  when empty.
- `parent` expresses containment (parts, nested fragments, regions, lanes,
  activation bars) and unlocks background/layout exemptions.
- `waypoints` store user-edited orthogonal route points. Empty waypoints mean
  automatic routing.
- `props` is a free-form string map used by renderers and exporters.
"#;

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutOptionsInput {
    #[schemars(description = "Minimum distance between two nodes (default 24)")]
    pub node_node: Option<f64>,
    #[schemars(description = "Minimum distance between a node and an unrelated edge (default 16)")]
    pub node_edge: Option<f64>,
    #[schemars(description = "Minimum distance between parallel edges (default 12)")]
    pub edge_edge: Option<f64>,
    #[schemars(description = "Include isolated elements in the report (default true)")]
    pub include_isolated: Option<bool>,
    #[schemars(description = "Treat edge crossings as blocking issues (default false)")]
    pub count_crossings_as_errors: Option<bool>,
}

impl LayoutOptionsInput {
    fn resolve(&self) -> LayoutOptions {
        let base = LayoutOptions::default();
        LayoutOptions {
            node_node: self.node_node.unwrap_or(base.node_node).max(0.0),
            node_edge: self.node_edge.unwrap_or(base.node_edge).max(0.0),
            edge_edge: self.edge_edge.unwrap_or(base.edge_edge).max(0.0),
            include_isolated: self.include_isolated.unwrap_or(base.include_isolated),
            count_crossings_as_errors: self
                .count_crossings_as_errors
                .unwrap_or(base.count_crossings_as_errors),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PointInput {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KindRequest {
    #[schemars(description = "Diagram kind id, e.g. class, sequence, c4-context, dfd")]
    pub kind: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportMermaidRequest {
    #[schemars(
        description = "Mermaid source: one diagram, or a Markdown document with ```mermaid blocks"
    )]
    pub source: String,
    #[schemars(description = "Load the first imported diagram in the live editor (default false)")]
    pub open: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateDiagramRequest {
    #[schemars(description = "Diagram kind id")]
    pub kind: String,
    #[schemars(description = "Optional diagram title")]
    pub title: Option<String>,
    #[schemars(description = "Optional Markdown description")]
    pub description: Option<String>,
    #[schemars(description = "Mirror the new document in the live editor (default true)")]
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenDocumentRequest {
    #[schemars(description = "Absolute path of a FlexUML Markdown file")]
    pub path: String,
    #[schemars(description = "Load the document in the live editor (default true)")]
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentRequest {
    #[schemars(description = "Destination path; defaults to the current document path")]
    pub path: Option<String>,
    #[schemars(description = "Optional diagram object to save instead of the live document")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(description = "Mirror the saved document in the live editor (default true)")]
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyMarkdownRequest {
    #[schemars(description = "Full FlexUML Markdown document")]
    pub markdown: String,
    #[schemars(description = "Mirror the applied document in the live editor (default true)")]
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddElementRequest {
    #[schemars(description = "Element kind id allowed by the diagram")]
    pub kind: String,
    #[schemars(description = "Optional id; generated when omitted")]
    pub id: Option<String>,
    #[schemars(description = "Element name; defaults to the catalog default name")]
    pub name: Option<String>,
    #[schemars(description = "Top-left X; omit x and y for automatic placement")]
    pub x: Option<f64>,
    #[schemars(description = "Top-left Y; omit x and y for automatic placement")]
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub stereotype: Option<String>,
    pub attributes: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
    pub color: Option<String>,
    #[schemars(description = "Container parent element id")]
    pub parent: Option<String>,
    #[schemars(description = "Protect geometry from edits and auto-layout (default false)")]
    pub locked: Option<bool>,
    #[schemars(description = "Free-form adapter properties")]
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    #[schemars(description = "Allow guardrail violations; use sparingly")]
    pub r#override: Option<bool>,
    #[schemars(description = "Optional full diagram object; defaults to the live document")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(description = "Mirror the edit in the live editor (default true)")]
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateElementRequest {
    pub id: String,
    pub name: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    #[schemars(description = "New stereotype; empty string clears it")]
    pub stereotype: Option<String>,
    pub attributes: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
    #[schemars(description = "New accent color; empty string clears it")]
    pub color: Option<String>,
    #[schemars(description = "New parent id; empty string clears containment")]
    pub parent: Option<String>,
    pub locked: Option<bool>,
    #[schemars(description = "Replaces the props map when provided")]
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemoveElementRequest {
    pub id: String,
    #[serde(rename = "override")]
    #[schemars(description = "Required to delete a locked element")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddRelationshipRequest {
    pub kind: String,
    pub from: String,
    pub to: String,
    pub id: Option<String>,
    pub label: Option<String>,
    pub source_multiplicity: Option<String>,
    pub target_multiplicity: Option<String>,
    pub stereotype: Option<String>,
    #[schemars(description = "Sequence message order; defaults to the next free order")]
    pub order: Option<u32>,
    #[schemars(description = "Optional user-edited orthogonal route points")]
    pub waypoints: Option<Vec<PointInput>>,
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRelationshipRequest {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    #[schemars(description = "New label; empty string clears it")]
    pub label: Option<String>,
    #[schemars(description = "New source multiplicity; empty string clears it")]
    pub source_multiplicity: Option<String>,
    #[schemars(description = "New target multiplicity; empty string clears it")]
    pub target_multiplicity: Option<String>,
    #[schemars(description = "New stereotype; empty string clears it")]
    pub stereotype: Option<String>,
    pub order: Option<u32>,
    #[schemars(description = "Replaces the waypoints list when provided; [] clears it")]
    pub waypoints: Option<Vec<PointInput>>,
    #[schemars(description = "Replaces the props map when provided")]
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemoveRelationshipRequest {
    pub id: String,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyBatchRequest {
    #[schemars(
        description = "Ordered operations; later ones may reference ids created earlier in the batch"
    )]
    pub operations: Vec<BatchOperation>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
    #[serde(rename = "override")]
    #[schemars(description = "Commit even when layout guardrails report issues (default false)")]
    pub r#override: Option<bool>,
}

/// One batch step. `op` selects the operation; the other fields are the same as
/// the matching single tool. Fields that do not apply to `op` are ignored.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchOperation {
    #[schemars(
        description = "add_element, update_element, remove_element, add_relationship, update_relationship or remove_relationship"
    )]
    pub op: String,
    #[schemars(description = "Element or relationship id (update/remove, or explicit id on add)")]
    pub id: Option<String>,
    #[schemars(description = "Element kind (add_element)")]
    pub kind: Option<String>,
    pub name: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub stereotype: Option<String>,
    pub attributes: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
    pub color: Option<String>,
    pub parent: Option<String>,
    pub locked: Option<bool>,
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(description = "Source element id (add_relationship)")]
    pub from: Option<String>,
    #[schemars(description = "Target element id (add_relationship)")]
    pub to: Option<String>,
    pub label: Option<String>,
    pub source_multiplicity: Option<String>,
    pub target_multiplicity: Option<String>,
    pub order: Option<u32>,
    pub waypoints: Option<Vec<PointInput>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ValidateDiagramRequest {
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub options: Option<LayoutOptionsInput>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRequest {
    #[schemars(description = "left-to-right (default) or top-to-bottom")]
    pub direction: Option<String>,
    pub options: Option<LayoutOptionsInput>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    pub sync: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    #[schemars(description = "mermaid, plantuml, svg or png")]
    pub format: String,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(description = "Optional file path where the export is saved")]
    pub path: Option<String>,
}

fn parse_diagram(value: &Option<Value>) -> Result<Option<DiagramDto>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value::<DiagramDto>(value.clone())
            .map(Some)
            .map_err(|error| format!("invalid diagram object: {error}")),
    }
}

fn into_result(result: Result<Value, String>) -> CallToolResult {
    match result {
        Ok(value) => CallToolResult::structured(value),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(error)]),
    }
}

fn check_semantics(diagram: &Diagram) -> Result<(), String> {
    diagram.validate().map_err(|issues| {
        let list = issues
            .iter()
            .map(|issue| format!("  - {issue}"))
            .collect::<Vec<_>>()
            .join("\n");
        format!("invalid diagram:\n{list}")
    })
}

fn document_json(document: &LiveDocument) -> Value {
    json!({
        "path": document.path,
        "markdown": document.markdown,
        "diagram": document.diagram,
    })
}

/// Extra tool-result fields reporting that an attached editor did not confirm
/// the update (see `McpManager::commit_document`).
fn sync_fields(warning: Option<String>) -> serde_json::Map<String, Value> {
    let mut fields = serde_json::Map::new();
    if let Some(warning) = warning {
        fields.insert("editorSynced".to_owned(), Value::Bool(false));
        fields.insert("syncWarning".to_owned(), Value::String(warning));
    }
    fields
}

fn with_validation(
    manager: &McpManager,
    document: &LiveDocument,
    extra: serde_json::Map<String, Value>,
) -> Result<Value, String> {
    let domain = document.domain()?;
    let options = LayoutOptionsDto::default();
    let options = LayoutOptions::from(&options);
    let report = validation_report(&domain, &options);
    let mut value = document_json(document);
    if let Some(object) = value.as_object_mut() {
        object.extend(extra);
        object.insert(
            "validation".to_owned(),
            serde_json::to_value(&report).map_err(|error| error.to_string())?,
        );
    }
    let _ = manager;
    Ok(value)
}

fn point_input_to_point(point: PointInput) -> Point {
    Point::new(point.x, point.y)
}

/// Result of adding one element to a diagram.
struct AddedElement {
    id: String,
    x: f64,
    y: f64,
    auto_placed: bool,
}

/// Adds an element to `diagram`. The diagram is only changed when every check passes.
fn add_element_on(
    diagram: &mut Diagram,
    request: AddElementRequest,
    deferred: bool,
) -> Result<AddedElement, String> {
    let kind = request.kind.trim().to_owned();
    if !element_allowed(diagram.kind, &kind) {
        return Err(format!(
            "element kind `{kind}` is not allowed in `{}` diagrams",
            diagram.kind.id()
        ));
    }
    let spec = find_element(&kind).ok_or_else(|| format!("unknown element kind `{kind}`"))?;
    let explicit_id = non_empty(request.id);
    if let Some(existing) = explicit_id.as_deref() {
        if diagram.element(existing).is_some() {
            return Err(format!("element id `{existing}` already exists"));
        }
    }
    let id = next_element_id(diagram, &kind, explicit_id);
    let width = request.width.unwrap_or(spec.width);
    let height = request.height.unwrap_or(spec.height);
    if !width.is_finite() || width < 8.0 || width > 20000.0 {
        return Err("invalid width (minimum 8, maximum 20000)".to_owned());
    }
    if !height.is_finite() || height < 8.0 || height > 20000.0 {
        return Err("invalid height (minimum 8, maximum 20000)".to_owned());
    }
    let name = non_empty(request.name).unwrap_or_else(|| element_default_name(&kind));
    if name.trim().is_empty() && !spec.default_name.is_empty() {
        return Err("element name cannot be empty".to_owned());
    }
    let parent = non_empty(request.parent);
    if let Some(parent_id) = &parent {
        if diagram.element(parent_id).is_none() {
            return Err(format!("parent element `{parent_id}` does not exist"));
        }
    }
    let override_guardrails = request.r#override.unwrap_or(false);
    let options = LayoutOptions::default();
    let explicit_position = matches!((request.x, request.y), (Some(_), Some(_)));
    let (x, y) = if let (Some(x), Some(y)) = (request.x, request.y) {
        if !x.is_finite() || !y.is_finite() {
            return Err("coordinates must be finite numbers".to_owned());
        }
        (x, y)
    } else if let Some(parent_id) = &parent {
        let container = diagram.element(parent_id).expect("checked above");
        (
            request.x.unwrap_or(container.x + 24.0),
            request.y.unwrap_or(container.y + 48.0),
        )
    } else {
        // Batches start each new element from a grid slot so the free-position
        // search stays short; single edits keep the top-left origin.
        let (default_x, default_y) = if deferred {
            let slot = diagram.elements.len();
            (
                60.0 + (slot % 12) as f64 * (width + 96.0),
                60.0 + (slot / 12) as f64 * (height + 96.0),
            )
        } else {
            (60.0, 60.0)
        };
        let preferred_x = request.x.unwrap_or(default_x);
        let preferred_y = request.y.unwrap_or(default_y);
        if !preferred_x.is_finite() || !preferred_y.is_finite() {
            return Err("coordinates must be finite numbers".to_owned());
        }
        // Automatic placement is finished by the domain (`place_new_elements`)
        // once the element is in the diagram; batches do it after all operations.
        (preferred_x, preferred_y)
    };
    let auto_placed = !explicit_position && parent.is_none();
    let element = element_from_fields(ElementFields {
        id: id.clone(),
        kind: kind.clone(),
        name,
        x,
        y,
        width,
        height,
        stereotype: request.stereotype,
        attributes: request.attributes.unwrap_or_default(),
        methods: request.methods.unwrap_or_default(),
        color: request.color,
        parent,
        locked: request.locked.unwrap_or(false),
        props: request.props.unwrap_or_default(),
    });
    let mut trial = diagram.clone();
    trial.elements.push(element);
    if auto_placed && !deferred {
        place_new_elements(&mut trial, std::slice::from_ref(&id), &options);
    }
    if !deferred {
        check_semantics(&trial)?;
    }
    let placed = trial
        .element(&id)
        .expect("the element was just pushed to the trial diagram");
    let (x, y) = (placed.x, placed.y);
    let issues = if deferred {
        Vec::new()
    } else {
        geometry_issues_for(&trial, Some(&id), None, &options)
    };
    if !issues.is_empty() && !override_guardrails {
        return Err(format_geometry_issues(&issues));
    }
    *diagram = trial;
    Ok(AddedElement {
        id,
        x,
        y,
        auto_placed,
    })
}

/// Updates an element in `diagram` and returns its id.
fn update_element_on(
    diagram: &mut Diagram,
    request: UpdateElementRequest,
    deferred: bool,
) -> Result<String, String> {
    let index = diagram
        .elements
        .iter()
        .position(|element| element.id == request.id)
        .ok_or_else(|| format!("element `{}` does not exist", request.id))?;
    let current = diagram.elements[index].clone();
    let override_flag = request.r#override.unwrap_or(false);
    let changes_geometry = request.x.is_some()
        || request.y.is_some()
        || request.width.is_some()
        || request.height.is_some();
    let changes_parent = request.parent.is_some();
    if current.locked && !override_flag && (changes_geometry || changes_parent) {
        return Err(format!(
            "element `{}` is locked; pass override:true to move, resize or reparent it",
            request.id
        ));
    }
    let mut next = current.clone();
    if let Some(name) = request.name {
        next.name = name;
    }
    if let Some(stereotype) = request.stereotype {
        next.stereotype = non_empty(Some(stereotype));
    }
    if let Some(color) = request.color {
        next.color = non_empty(Some(color));
    }
    if let Some(attributes) = request.attributes {
        next.attributes = attributes;
    }
    if let Some(methods) = request.methods {
        next.methods = methods;
    }
    if let Some(props) = request.props {
        next.props = props;
    }
    if let Some(locked) = request.locked {
        next.locked = locked;
    }
    if let Some(parent) = request.parent {
        let parent = non_empty(Some(parent));
        if let Some(parent_id) = &parent {
            if parent_id == &next.id {
                return Err("an element cannot be its own parent".to_owned());
            }
            if diagram.element(parent_id).is_none() {
                return Err(format!("parent element `{parent_id}` does not exist"));
            }
        }
        next.parent = parent;
    }
    if let Some(x) = request.x {
        if !x.is_finite() {
            return Err("x must be a finite number".to_owned());
        }
        next.x = x;
    }
    if let Some(y) = request.y {
        if !y.is_finite() {
            return Err("y must be a finite number".to_owned());
        }
        next.y = y;
    }
    if let Some(width) = request.width {
        if !width.is_finite() || width < 8.0 || width > 20000.0 {
            return Err("invalid width (minimum 8, maximum 20000)".to_owned());
        }
        next.width = width;
    }
    if let Some(height) = request.height {
        if !height.is_finite() || height < 8.0 || height > 20000.0 {
            return Err("invalid height (minimum 8, maximum 20000)".to_owned());
        }
        next.height = height;
    }
    let mut trial = diagram.clone();
    trial.elements[index] = next;
    if !deferred {
        check_semantics(&trial)?;
    }
    if changes_geometry && !override_flag && !deferred {
        reroute_attached(
            &mut trial,
            std::slice::from_ref(&request.id),
            &LayoutOptions::default(),
        );
    }
    if (changes_geometry || changes_parent) && !override_flag && !deferred {
        let options = LayoutOptions::default();
        let issues = geometry_issues_for(&trial, Some(&request.id), None, &options);
        if !issues.is_empty() {
            return Err(format_geometry_issues(&issues));
        }
    }
    *diagram = trial;
    Ok(request.id)
}

/// Removes an element and its relationships from `diagram` and returns its id.
fn remove_element_on(
    diagram: &mut Diagram,
    request: RemoveElementRequest,
) -> Result<String, String> {
    let element = diagram
        .element(&request.id)
        .ok_or_else(|| format!("element `{}` does not exist", request.id))?;
    if element.locked && !request.r#override.unwrap_or(false) {
        return Err(format!(
            "element `{}` is locked; pass override:true to delete it",
            request.id
        ));
    }
    let mut next = diagram.clone();
    next.elements.retain(|item| item.id != request.id);
    next.relationships
        .retain(|rel| rel.from != request.id && rel.to != request.id);
    for item in &mut next.elements {
        if item.parent.as_deref() == Some(request.id.as_str()) {
            item.parent = None;
        }
    }
    check_semantics(&next)?;
    *diagram = next;
    Ok(request.id)
}

/// Adds a relationship to `diagram` and returns its id.
fn add_relationship_on(
    diagram: &mut Diagram,
    request: AddRelationshipRequest,
    deferred: bool,
) -> Result<String, String> {
    let kind = request.kind.trim().to_owned();
    if !relationship_allowed(diagram.kind, &kind) {
        return Err(format!(
            "relationship kind `{kind}` is not allowed in `{}` diagrams",
            diagram.kind.id()
        ));
    }
    let spec =
        find_relationship(&kind).ok_or_else(|| format!("unknown relationship kind `{kind}`"))?;
    if diagram.element(&request.from).is_none() {
        return Err(format!("source element `{}` does not exist", request.from));
    }
    if diagram.element(&request.to).is_none() {
        return Err(format!("target element `{}` does not exist", request.to));
    }
    if request.from == request.to && !spec.allow_self {
        return Err(format!(
            "relationship `{kind}` does not allow self-connections"
        ));
    }
    if let Some(existing) = request.id.as_deref() {
        if diagram.relationship(existing).is_some() {
            return Err(format!("relationship id `{existing}` already exists"));
        }
    }
    let id = next_relationship_id(diagram, &kind, non_empty(request.id));
    let order = if kind.starts_with("message_") {
        Some(request.order.unwrap_or_else(|| next_message_order(diagram)))
    } else {
        request.order
    };
    let waypoints = request
        .waypoints
        .unwrap_or_default()
        .into_iter()
        .map(|point| (point.x, point.y))
        .collect();
    let relationship = relationship_from_fields(RelationshipFields {
        id: id.clone(),
        kind: kind.clone(),
        from: request.from,
        to: request.to,
        label: request.label,
        source_multiplicity: request.source_multiplicity,
        target_multiplicity: request.target_multiplicity,
        stereotype: request.stereotype,
        order,
        waypoints,
        props: request.props.unwrap_or_default(),
    });
    let auto_route = relationship.waypoints.is_empty();
    let mut trial = diagram.clone();
    trial.relationships.push(relationship);
    if !deferred {
        check_semantics(&trial)?;
    }
    let options = LayoutOptions::default();
    // Relationships without waypoints are routed by FlexUML before the check,
    // so the guardrail judges the routed path. Batches route at the end instead.
    if auto_route && !deferred {
        if let Some(points) = route_relationship(&trial, &id, None, &options) {
            if let Some(rel) = trial.relationships.iter_mut().find(|rel| rel.id == id) {
                rel.waypoints = points;
            }
        }
    }
    let issues = if deferred {
        Vec::new()
    } else {
        geometry_issues_for(&trial, None, Some(&id), &options)
    };
    if !issues.is_empty() && !request.r#override.unwrap_or(false) {
        return Err(format_geometry_issues(&issues));
    }
    *diagram = trial;
    Ok(id)
}

/// Updates a relationship in `diagram` and returns its id.
fn update_relationship_on(
    diagram: &mut Diagram,
    request: UpdateRelationshipRequest,
    deferred: bool,
) -> Result<String, String> {
    let index = diagram
        .relationships
        .iter()
        .position(|rel| rel.id == request.id)
        .ok_or_else(|| format!("relationship `{}` does not exist", request.id))?;
    let current = diagram.relationships[index].clone();
    let spec = find_relationship(current.kind.as_str())
        .ok_or_else(|| format!("unknown relationship kind `{}`", current.kind))?;
    let mut next = current.clone();
    if let Some(label) = request.label {
        next.label = non_empty(Some(label));
    }
    if let Some(source) = request.source_multiplicity {
        next.source_multiplicity = non_empty(Some(source));
    }
    if let Some(target) = request.target_multiplicity {
        next.target_multiplicity = non_empty(Some(target));
    }
    if let Some(stereotype) = request.stereotype {
        next.stereotype = non_empty(Some(stereotype));
    }
    if let Some(order) = request.order {
        next.order = Some(order);
    }
    if let Some(props) = request.props {
        next.props = props;
    }
    let endpoints_changed = request.from.is_some() || request.to.is_some();
    if let Some(from) = request.from {
        if diagram.element(&from).is_none() {
            return Err(format!("source element `{from}` does not exist"));
        }
        next.from = from;
    }
    if let Some(to) = request.to {
        if diagram.element(&to).is_none() {
            return Err(format!("target element `{to}` does not exist"));
        }
        next.to = to;
    }
    if next.from == next.to && !spec.allow_self {
        return Err(format!(
            "relationship `{}` does not allow self-connections",
            current.kind
        ));
    }
    let waypoints_changed = request.waypoints.is_some();
    if let Some(waypoints) = request.waypoints {
        next.waypoints = waypoints.into_iter().map(point_input_to_point).collect();
    }
    let mut trial = diagram.clone();
    trial.relationships[index] = next;
    if !deferred {
        check_semantics(&trial)?;
    }
    let routed_explicitly = !trial.relationships[index].waypoints.is_empty()
        || trial.relationships[index].from == trial.relationships[index].to;
    if (endpoints_changed || waypoints_changed)
        && routed_explicitly
        && !deferred
        && !request.r#override.unwrap_or(false)
    {
        let options = LayoutOptions::default();
        let issues = geometry_issues_for(&trial, None, Some(&request.id), &options);
        if !issues.is_empty() {
            return Err(format_geometry_issues(&issues));
        }
    }
    *diagram = trial;
    Ok(request.id)
}

/// Removes a relationship from `diagram` and returns its id.
fn remove_relationship_on(
    diagram: &mut Diagram,
    request: RemoveRelationshipRequest,
) -> Result<String, String> {
    if diagram.relationship(&request.id).is_none() {
        return Err(format!("relationship `{}` does not exist", request.id));
    }
    let mut next = diagram.clone();
    next.relationships.retain(|rel| rel.id != request.id);
    check_semantics(&next)?;
    *diagram = next;
    Ok(request.id)
}

/// Deserializes a batch operation into one of the single-tool request types.
/// Null fields are dropped so missing required fields are reported by name.
fn batch_request<T: serde::de::DeserializeOwned>(operation: &BatchOperation) -> Result<T, String> {
    let mut value = serde_json::to_value(operation).map_err(|error| error.to_string())?;
    if let Value::Object(map) = &mut value {
        map.retain(|key, field| key != "op" && !field.is_null());
    }
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// Applies one batch operation to `diagram`, recording the result in `outcome`.
fn apply_batch_operation(
    diagram: &mut Diagram,
    mut operation: BatchOperation,
    batch_override: bool,
    deferred: bool,
    outcome: &mut BatchOutcome,
) -> Result<(), String> {
    if batch_override && operation.r#override.is_none() {
        operation.r#override = Some(true);
    }
    match operation.op.trim() {
        "add_element" => {
            let added = add_element_on(diagram, batch_request(&operation)?, deferred)?;
            if added.auto_placed {
                outcome.elements_auto_placed.push(added.id.clone());
            }
            outcome.elements_added.push(added.id);
        }
        "update_element" => {
            let id = update_element_on(diagram, batch_request(&operation)?, deferred)?;
            outcome.elements_updated.push(id);
        }
        "remove_element" => {
            let id = remove_element_on(diagram, batch_request(&operation)?)?;
            outcome.elements_removed.push(id);
        }
        "add_relationship" => {
            let request: AddRelationshipRequest = batch_request(&operation)?;
            let auto_route = request
                .waypoints
                .as_ref()
                .is_none_or(|points| points.is_empty());
            let id = add_relationship_on(diagram, request, deferred)?;
            if auto_route {
                outcome.relationships_auto_routed.push(id.clone());
            }
            outcome.relationships_added.push(id);
        }
        "update_relationship" => {
            let id = update_relationship_on(diagram, batch_request(&operation)?, deferred)?;
            outcome.relationships_updated.push(id);
        }
        "remove_relationship" => {
            let id = remove_relationship_on(diagram, batch_request(&operation)?)?;
            outcome.relationships_removed.push(id);
        }
        other => {
            return Err(format!(
                "unknown op `{other}`; use add_element, update_element, remove_element, \
                 add_relationship, update_relationship or remove_relationship"
            ))
        }
    }
    Ok(())
}

/// Ids and counts collected while applying a batch.
#[derive(Default)]
struct BatchOutcome {
    elements_added: Vec<String>,
    /// Added elements without coordinates, placed by the domain after the batch.
    elements_auto_placed: Vec<String>,
    /// Added relationships without waypoints, routed by the domain after the batch.
    relationships_auto_routed: Vec<String>,
    elements_updated: Vec<String>,
    elements_removed: Vec<String>,
    relationships_added: Vec<String>,
    relationships_updated: Vec<String>,
    relationships_removed: Vec<String>,
}

impl BatchOutcome {
    fn touched_elements(&self) -> BTreeSet<String> {
        self.elements_added
            .iter()
            .chain(&self.elements_updated)
            .cloned()
            .collect()
    }

    fn touched_relationships(&self) -> BTreeSet<String> {
        self.relationships_added
            .iter()
            .chain(&self.relationships_updated)
            .cloned()
            .collect()
    }

    fn counts(&self, operations: usize) -> Value {
        json!({
            "operations": operations,
            "elementsAdded": self.elements_added.len(),
            "elementsUpdated": self.elements_updated.len(),
            "elementsRemoved": self.elements_removed.len(),
            "relationshipsAdded": self.relationships_added.len(),
            "relationshipsUpdated": self.relationships_updated.len(),
            "relationshipsRemoved": self.relationships_removed.len(),
        })
    }
}

#[derive(Clone)]
pub struct FlexUmlServer {
    manager: Arc<McpManager>,
    tool_router: ToolRouter<Self>,
}

impl FlexUmlServer {
    pub fn new(manager: Arc<McpManager>) -> Self {
        Self {
            manager,
            tool_router: Self::sanitized_tool_router(),
        }
    }

    /// The generated router with every tool normalised for strict MCP clients.
    /// This is the only place schemas are post-processed.
    pub(crate) fn sanitized_tool_router() -> ToolRouter<Self> {
        let mut router = Self::tool_router();
        for route in router.map.values_mut() {
            sanitize_tool(&mut route.attr);
        }
        router
    }
}

#[tool_router]
impl FlexUmlServer {
    #[tool(
        description = "Return the FlexUML catalog: 21 diagram kinds with allowed element and relationship kinds"
    )]
    async fn get_catalog(&self) -> CallToolResult {
        match serde_json::to_value(build_catalog()) {
            Ok(value) => into_result(Ok(value)),
            Err(error) => into_result(Err(error.to_string())),
        }
    }

    #[tool(
        description = "Return a complete example diagram of the requested kind as Markdown and JSON"
    )]
    async fn get_example(&self, Parameters(request): Parameters<KindRequest>) -> CallToolResult {
        into_result(self.get_example_impl(request).await)
    }

    #[tool(
        description = "Read the document currently open in the live FlexUML editor, with validation and layout report"
    )]
    async fn get_document(&self) -> CallToolResult {
        into_result(self.get_document_impl().await)
    }

    #[tool(
        description = "Create a new empty diagram of the requested kind and load it in the live editor"
    )]
    async fn create_diagram(
        &self,
        Parameters(request): Parameters<CreateDiagramRequest>,
    ) -> CallToolResult {
        into_result(self.create_diagram_impl(request).await)
    }

    #[tool(
        description = "Import Mermaid (flowchart, sequence, class, state, C4) or Markdown with Mermaid blocks into FlexUML Markdown; optionally load the first result in the live editor"
    )]
    async fn import_mermaid(
        &self,
        Parameters(request): Parameters<ImportMermaidRequest>,
    ) -> CallToolResult {
        into_result(self.import_mermaid_impl(request).await)
    }

    #[tool(description = "Open a FlexUML Markdown file from disk and load it in the live editor")]
    async fn open_document(
        &self,
        Parameters(request): Parameters<OpenDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.open_document_impl(request).await)
    }

    #[tool(description = "Save the current or supplied diagram to a FlexUML Markdown file")]
    async fn save_document(
        &self,
        Parameters(request): Parameters<SaveDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.save_document_impl(request).await)
    }

    #[tool(description = "Parse and apply a full FlexUML Markdown document to the live editor")]
    async fn apply_markdown(
        &self,
        Parameters(request): Parameters<ApplyMarkdownRequest>,
    ) -> CallToolResult {
        into_result(self.apply_markdown_impl(request).await)
    }

    #[tool(
        description = "Describe semantics only (kind, name, parent): omit x/y, width and height and FlexUML places and sizes the element. Explicit positions that violate layout guardrails are rejected unless override is true"
    )]
    async fn add_element(
        &self,
        Parameters(request): Parameters<AddElementRequest>,
    ) -> CallToolResult {
        into_result(self.add_element_impl(request).await)
    }

    #[tool(
        description = "Update an element by id (name, stereotype, attributes, methods, props, parent). Explicit geometry changes to locked elements or guardrail violations require override:true"
    )]
    async fn update_element(
        &self,
        Parameters(request): Parameters<UpdateElementRequest>,
    ) -> CallToolResult {
        into_result(self.update_element_impl(request).await)
    }

    #[tool(description = "Remove an element by id together with its relationships")]
    async fn remove_element(
        &self,
        Parameters(request): Parameters<RemoveElementRequest>,
    ) -> CallToolResult {
        into_result(self.remove_element_impl(request).await)
    }

    #[tool(
        description = "Add a relationship between two elements with optional label, multiplicities, order and props. Omit waypoints: FlexUML routes the arrow automatically"
    )]
    async fn add_relationship(
        &self,
        Parameters(request): Parameters<AddRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.add_relationship_impl(request).await)
    }

    #[tool(
        description = "Update a relationship by id, including endpoints, label, order, waypoints and props"
    )]
    async fn update_relationship(
        &self,
        Parameters(request): Parameters<UpdateRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.update_relationship_impl(request).await)
    }

    #[tool(description = "Remove a relationship by id")]
    async fn remove_relationship(
        &self,
        Parameters(request): Parameters<RemoveRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.remove_relationship_impl(request).await)
    }

    #[tool(
        description = "Apply many semantic changes (add/update/remove elements and relationships) in one atomic call. Operations run in order on one copy; if any operation, semantic check or layout check fails, nothing is changed. Omit x/y, width/height and waypoints: FlexUML places, sizes and routes them. Use this for more than a few changes"
    )]
    async fn apply_batch(
        &self,
        Parameters(request): Parameters<ApplyBatchRequest>,
    ) -> CallToolResult {
        into_result(self.apply_batch_impl(request).await)
    }

    #[tool(
        description = "Validate semantic rules and layout guardrails; returns errors, warnings and isolated elements"
    )]
    async fn validate_diagram(
        &self,
        Parameters(request): Parameters<ValidateDiagramRequest>,
    ) -> CallToolResult {
        into_result(self.validate_diagram_impl(request).await)
    }

    #[tool(
        description = "Run the deterministic auto-layout (respects locked elements) and mirror the result in the live editor"
    )]
    async fn layout_diagram(
        &self,
        Parameters(request): Parameters<LayoutRequest>,
    ) -> CallToolResult {
        into_result(self.layout_diagram_impl(request).await)
    }

    #[tool(
        description = "Export the diagram to Mermaid, PlantUML, SVG or PNG; optionally save it to a file"
    )]
    async fn export_diagram(
        &self,
        Parameters(request): Parameters<ExportRequest>,
    ) -> CallToolResult {
        into_result(self.export_diagram_impl(request).await)
    }
}

impl FlexUmlServer {
    async fn get_example_impl(&self, request: KindRequest) -> Result<Value, String> {
        let kind = DiagramKind::from_id(request.kind.trim())
            .ok_or_else(|| format!("unknown diagram kind `{}`", request.kind))?;
        let diagram = sample_diagram(kind);
        let markdown = self
            .manager
            .service()
            .encode_markdown(&diagram)
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "kind": kind.id(),
            "title": diagram.title,
            "markdown": markdown,
            "diagram": DiagramDto::from(&diagram),
        }))
    }

    async fn get_document_impl(&self) -> Result<Value, String> {
        let document = self.manager.load_document(None).await?;
        with_validation(&self.manager, &document, serde_json::Map::new())
    }

    async fn create_diagram_impl(&self, request: CreateDiagramRequest) -> Result<Value, String> {
        let kind = DiagramKind::from_id(request.kind.trim())
            .ok_or_else(|| format!("unknown diagram kind `{}`", request.kind))?;
        let mut diagram = self
            .manager
            .service()
            .new_diagram(kind, request.title)
            .map_err(|error| error.to_string())?;
        if let Some(description) = request.description {
            diagram.description = description;
        }
        check_semantics(&diagram)?;
        let markdown = self
            .manager
            .service()
            .encode_markdown(&diagram)
            .map_err(|error| error.to_string())?;
        let mut document = LiveDocument {
            path: None,
            markdown,
            diagram: DiagramDto::from(&diagram),
        };
        let sync_warning = self
            .manager
            .commit_document(&mut document, request.sync.unwrap_or(true), false)
            .await?;
        with_validation(&self.manager, &document, sync_fields(sync_warning))
    }

    async fn import_mermaid_impl(&self, request: ImportMermaidRequest) -> Result<Value, String> {
        let format = if request.source.contains("```") {
            flexuml_application::ImportFormat::MermaidMarkdown
        } else {
            flexuml_application::ImportFormat::Mermaid
        };
        let report = self
            .manager
            .service()
            .import_mermaid(&request.source, format, "mermaid", None)
            .map_err(|error| error.to_string())?;
        let issues: Vec<Value> = report
            .issues
            .iter()
            .map(|issue| {
                Value::String(format!(
                    "{} (line {}): {}{}",
                    issue.block,
                    issue.line,
                    issue.message,
                    if issue.fatal { " [not imported]" } else { "" }
                ))
            })
            .collect();
        if report.diagrams.is_empty() {
            return Err(format!(
                "no diagram could be imported: {}",
                issues
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        let mut diagrams = Vec::new();
        for imported in &report.diagrams {
            let markdown = self
                .manager
                .service()
                .encode_markdown(&imported.diagram)
                .map_err(|error| error.to_string())?;
            diagrams.push(serde_json::json!({
                "label": imported.label,
                "kind": imported.diagram.kind.id(),
                "markdown": markdown,
            }));
        }
        let mut extra = serde_json::Map::new();
        extra.insert("diagrams".to_owned(), Value::Array(diagrams));
        extra.insert("issues".to_owned(), Value::Array(issues));
        if request.open.unwrap_or(false) {
            let first = &report.diagrams[0].diagram;
            let markdown = self
                .manager
                .service()
                .encode_markdown(first)
                .map_err(|error| error.to_string())?;
            let mut document = LiveDocument {
                path: None,
                markdown,
                diagram: DiagramDto::from(first),
            };
            let sync_warning = self
                .manager
                .commit_document(&mut document, true, false)
                .await?;
            extra.extend(sync_fields(sync_warning));
            return with_validation(&self.manager, &document, extra);
        }
        Ok(Value::Object(extra))
    }

    async fn open_document_impl(&self, request: OpenDocumentRequest) -> Result<Value, String> {
        let opened = self
            .manager
            .service()
            .open(&request.path)
            .map_err(|error| error.to_string())?;
        let mut document = LiveDocument {
            path: Some(opened.location.clone()),
            markdown: opened.markdown,
            diagram: DiagramDto::from(&opened.diagram),
        };
        let sync_warning = self
            .manager
            .commit_document(&mut document, request.sync.unwrap_or(true), false)
            .await?;
        let mut extra = sync_fields(sync_warning);
        extra.insert("opened".to_owned(), Value::Bool(true));
        with_validation(&self.manager, &document, extra)
    }

    async fn save_document_impl(&self, request: SaveDocumentRequest) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let mut document = self.manager.load_document(provided).await?;
        let path = request
            .path
            .or_else(|| document.path.clone())
            .ok_or_else(|| {
                "no file path: pass `path` or save the document once from the FlexUML editor"
                    .to_owned()
            })?;
        let diagram = document.domain()?;
        let saved = self
            .manager
            .service()
            .save(&path, &diagram)
            .map_err(|error| error.to_string())?;
        document.path = Some(saved.location.clone());
        let sync_warning = self
            .manager
            .commit_document(&mut document, request.sync.unwrap_or(true), false)
            .await?;
        let mut extra = sync_fields(sync_warning);
        extra.insert("saved".to_owned(), Value::Bool(true));
        with_validation(&self.manager, &document, extra)
    }

    async fn apply_markdown_impl(&self, request: ApplyMarkdownRequest) -> Result<Value, String> {
        let diagram = self
            .manager
            .service()
            .parse_markdown(&request.markdown)
            .map_err(|error| error.to_string())?;
        let path = match self.manager.load_document(None).await {
            Ok(current) => current.path,
            Err(_) => None,
        };
        let mut document = LiveDocument {
            path,
            markdown: request.markdown,
            diagram: DiagramDto::from(&diagram),
        };
        let sync_warning = self
            .manager
            .commit_document(&mut document, request.sync.unwrap_or(true), true)
            .await?;
        with_validation(&self.manager, &document, sync_fields(sync_warning))
    }

    async fn add_element_impl(&self, request: AddElementRequest) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let added = add_element_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("elementId".to_owned(), Value::String(added.id));
            object.insert("position".to_owned(), json!({"x": added.x, "y": added.y}));
            object.insert("autoPlaced".to_owned(), Value::Bool(added.auto_placed));
        }
        Ok(value)
    }

    async fn update_element_impl(&self, request: UpdateElementRequest) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let id = update_element_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("elementId".to_owned(), Value::String(id));
        }
        Ok(value)
    }

    async fn remove_element_impl(&self, request: RemoveElementRequest) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let id = remove_element_on(&mut diagram, request)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("removed".to_owned(), Value::String(id));
        }
        Ok(value)
    }

    async fn add_relationship_impl(
        &self,
        request: AddRelationshipRequest,
    ) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let id = add_relationship_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("relationshipId".to_owned(), Value::String(id));
        }
        Ok(value)
    }

    async fn update_relationship_impl(
        &self,
        request: UpdateRelationshipRequest,
    ) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let id = update_relationship_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("relationshipId".to_owned(), Value::String(id));
        }
        Ok(value)
    }

    async fn remove_relationship_impl(
        &self,
        request: RemoveRelationshipRequest,
    ) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let id = remove_relationship_on(&mut diagram, request)?;
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("removed".to_owned(), Value::String(id));
        }
        Ok(value)
    }

    /// Applies every operation to one copy of the document. Nothing is committed
    /// unless all operations, the semantic checks and the layout check pass.
    async fn apply_batch_impl(&self, request: ApplyBatchRequest) -> Result<Value, String> {
        if request.operations.is_empty() {
            return Err("operations must contain at least one entry".to_owned());
        }
        let provided = parse_diagram(&request.diagram)?;
        let sync = request.sync.unwrap_or(true);
        let batch_override = request.r#override.unwrap_or(false);
        let operation_count = request.operations.len();
        let mut document = self.manager.load_document(provided).await?;
        let mut diagram = document.domain()?;
        let mut outcome = BatchOutcome::default();
        for (index, operation) in request.operations.into_iter().enumerate() {
            let label = operation.op.trim().to_owned();
            apply_batch_operation(&mut diagram, operation, batch_override, true, &mut outcome)
                .map_err(|error| {
                    format!("batch not applied; operation {index} ({label}) failed: {error}")
                })?;
        }
        check_semantics(&diagram).map_err(|error| format!("batch not applied; {error}"))?;
        let options = LayoutOptions::default();
        let touched_elements = outcome.touched_elements();
        let touched_relationships = outcome.touched_relationships();
        // Placement, sizing and routing are FlexUML's job: place the new elements
        // without coordinates, route the new relationships without waypoints and
        // re-route the edges of moved elements before the guardrails are checked.
        place_new_elements(&mut diagram, &outcome.elements_auto_placed, &options);
        // `place_new_elements` already routes the relationships of the new
        // elements, so only the remaining auto-routed relationships are left.
        let placed: BTreeSet<&String> = outcome.elements_auto_placed.iter().collect();
        let remaining_routes: Vec<String> = outcome
            .relationships_auto_routed
            .iter()
            .filter(|id| {
                diagram
                    .relationship(id)
                    .is_some_and(|rel| !placed.contains(&rel.from) && !placed.contains(&rel.to))
            })
            .cloned()
            .collect();
        reroute_relationships(&mut diagram, &remaining_routes, &options);
        reroute_attached(&mut diagram, &outcome.elements_updated, &options);
        let mut issues = check_layout(&diagram, &options);
        let blocking =
            place_and_route(&issues, &touched_elements, &touched_relationships, &options);
        if !blocking.is_empty() && !batch_override {
            // Automatic routing is FlexUML's job: re-run the auto-layout (locked
            // elements stay put) and only fail if the touched items still clash.
            let (laid_out, _, _) =
                run_auto_layout(&diagram, LayoutDirection::LeftToRight, &options);
            let laid_out_issues = check_layout(&laid_out, &options);
            let remaining = place_and_route(
                &laid_out_issues,
                &touched_elements,
                &touched_relationships,
                &options,
            );
            if !remaining.is_empty() {
                return Err(format!(
                    "batch not applied; {}",
                    format_geometry_issues(&remaining)
                ));
            }
            diagram = laid_out;
            issues = laid_out_issues;
        }
        document.diagram = DiagramDto::from(&diagram);
        let sync_warning = self
            .manager
            .commit_document(&mut document, sync, true)
            .await?;
        let validation = validation_report_from(&diagram, &options, &issues);
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert("applied".to_owned(), outcome.counts(operation_count));
            object.insert(
                "createdIds".to_owned(),
                json!({
                    "elements": outcome.elements_added,
                    "relationships": outcome.relationships_added,
                }),
            );
            object.insert(
                "validation".to_owned(),
                serde_json::to_value(validation).map_err(|error| error.to_string())?,
            );
        }
        Ok(value)
    }

    async fn validate_diagram_impl(
        &self,
        request: ValidateDiagramRequest,
    ) -> Result<Value, String> {
        let provided = parse_diagram(&request.diagram)?;
        let document = self.manager.load_document(provided).await?;
        let diagram = document.domain()?;
        let options = request
            .options
            .map(|options| options.resolve())
            .unwrap_or_default();
        let report: ValidationReportDto = validation_report(&diagram, &options);
        serde_json::to_value(report).map_err(|error| error.to_string())
    }

    async fn layout_diagram_impl(&self, request: LayoutRequest) -> Result<Value, String> {
        let direction = match request.direction.as_deref() {
            None => LayoutDirection::LeftToRight,
            Some(value) => LayoutDirection::from_id(value)
                .ok_or_else(|| format!("unknown layout direction `{value}`"))?,
        };
        let options = request
            .options
            .map(|options| options.resolve())
            .unwrap_or_default();
        let provided = parse_diagram(&request.diagram)?;
        let mut document = self.manager.load_document(provided).await?;
        let diagram = document.domain()?;
        check_semantics(&diagram)?;
        let (laid_out, report, changed) = run_auto_layout(&diagram, direction, &options);
        document.diagram = DiagramDto::from(&laid_out);
        let sync_warning = self
            .manager
            .commit_document(&mut document, request.sync.unwrap_or(true), true)
            .await?;
        let mut value = document_json(&document);
        if let Some(object) = value.as_object_mut() {
            object.extend(sync_fields(sync_warning));
            object.insert(
                "direction".to_owned(),
                Value::String(direction.id().to_owned()),
            );
            object.insert("changed".to_owned(), Value::Bool(changed));
            object.insert(
                "report".to_owned(),
                serde_json::to_value(report).map_err(|error| error.to_string())?,
            );
        }
        Ok(value)
    }

    async fn export_diagram_impl(&self, request: ExportRequest) -> Result<Value, String> {
        let format = ExportFormat::from_id(&request.format)
            .ok_or_else(|| format!("unknown export format `{}`", request.format))?;
        let provided = parse_diagram(&request.diagram)?;
        let document = self.manager.load_document(provided).await?;
        let diagram = document.domain()?;
        check_semantics(&diagram)?;
        let saved_to = match &request.path {
            Some(path) => Some(
                self.manager
                    .service()
                    .save_export_bytes(path, &diagram, format)
                    .map_err(|error| error.to_string())?,
            ),
            None => None,
        };
        let mut value = match format {
            ExportFormat::Png => {
                let bytes = self
                    .manager
                    .service()
                    .export_bytes(&diagram, format)
                    .map_err(|error| error.to_string())?;
                json!({
                    "format": format.id(),
                    "mimeType": "image/png",
                    "encoding": "base64",
                    "base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
                    "byteLength": bytes.len(),
                })
            }
            ExportFormat::Svg => {
                let text = self
                    .manager
                    .service()
                    .export(&diagram, format)
                    .map_err(|error| error.to_string())?;
                json!({
                    "format": format.id(),
                    "mimeType": "image/svg+xml",
                    "encoding": "text",
                    "text": text,
                    "byteLength": text.len(),
                })
            }
            ExportFormat::Mermaid | ExportFormat::PlantUml => {
                let text = self
                    .manager
                    .service()
                    .export(&diagram, format)
                    .map_err(|error| error.to_string())?;
                json!({
                    "format": format.id(),
                    "mimeType": "text/plain",
                    "encoding": "text",
                    "text": text,
                    "byteLength": text.len(),
                })
            }
        };
        if let Some(path) = saved_to {
            if let Some(object) = value.as_object_mut() {
                object.insert("savedTo".to_owned(), Value::String(path));
            }
        }
        Ok(value)
    }

    fn resource_list(&self) -> Vec<Resource> {
        let mut resources = vec![
            Resource::new("flexuml://guide", "guide")
                .with_title("FlexUML MCP guide")
                .with_description("Workflow, layout guardrails and conventions for AI agents.")
                .with_mime_type("text/markdown"),
            Resource::new("flexuml://markdown-format", "markdown-format")
                .with_title("FlexUML Markdown format")
                .with_description("Canonical FlexUML Markdown structure and fields.")
                .with_mime_type("text/markdown"),
            Resource::new("flexuml://uml-support", "uml-support")
                .with_title("Supported diagram kinds")
                .with_description("All 21 diagram kinds with allowed elements and relationships.")
                .with_mime_type("text/markdown"),
            Resource::new("flexuml://document", "document")
                .with_title("Current document")
                .with_description("Markdown of the diagram currently open in FlexUML.")
                .with_mime_type("text/markdown"),
        ];
        for spec in DIAGRAM_SPECS {
            resources.push(
                Resource::new(
                    format!("flexuml://examples/{}", spec.kind.id()),
                    format!("example-{}", spec.kind.id()),
                )
                .with_title(format!("{} example", spec.label))
                .with_description(format!("Complete example: {}", spec.description))
                .with_mime_type("text/markdown"),
            );
        }
        resources
    }

    fn support_markdown(&self) -> String {
        let mut out = String::from("# FlexUML supported diagram kinds\n\n");
        out.push_str("FlexUML supports 21 diagram kinds: 14 UML 2.5 diagrams plus C4, DAG, DFD and Generic Graph.\n\n");
        for spec in DIAGRAM_SPECS {
            out.push_str(&format!(
                "## {} (`{}`)\n\n{}\n\n- Default relationship: `{}`\n- Elements: {}\n- Relationships: {}\n\n",
                spec.label,
                spec.kind.id(),
                spec.description,
                spec.default_relationship,
                spec.elements
                    .iter()
                    .map(|id| format!("`{id}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                spec.relationships
                    .iter()
                    .map(|id| format!("`{id}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }
        out
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for FlexUmlServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("flexuml", env!("CARGO_PKG_VERSION")))
        .with_instructions(GUIDE)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, rmcp::ErrorData> {
        Ok(ListResourcesResult::with_all_items(self.resource_list()))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, rmcp::ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new("flexuml://examples/{kind}", "example")
                .with_title("FlexUML example by kind")
                .with_description("Complete example diagram for one of the 21 diagram kinds.")
                .with_mime_type("text/markdown"),
        ]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, rmcp::ErrorData> {
        let uri = request.uri.clone();
        let text = match uri.as_str() {
            "flexuml://guide" => Ok(GUIDE.to_owned()),
            "flexuml://markdown-format" => Ok(MARKDOWN_FORMAT.to_owned()),
            "flexuml://uml-support" => Ok(self.support_markdown()),
            "flexuml://document" => self.current_markdown().await,
            other => {
                if let Some(kind_id) = other.strip_prefix("flexuml://examples/") {
                    match DiagramKind::from_id(kind_id) {
                        Some(kind) => {
                            let diagram = sample_diagram(kind);
                            self.manager
                                .service()
                                .encode_markdown(&diagram)
                                .map_err(|error| error.to_string())
                        }
                        None => Err(format!("unknown diagram kind `{kind_id}`")),
                    }
                } else {
                    Err(format!("unknown resource `{other}`"))
                }
            }
        };
        match text {
            Ok(text) => Ok(ReadResourceResult::new(vec![
                ResourceContents::text(text, uri).with_mime_type("text/markdown")
            ])
            .into()),
            Err(message) => Err(rmcp::ErrorData::resource_not_found(
                message,
                Some(json!({ "uri": request.uri })),
            )),
        }
    }
}

impl FlexUmlServer {
    async fn current_markdown(&self) -> Result<String, String> {
        let document = self.manager.load_document(None).await?;
        if document.markdown.trim().is_empty() {
            let domain = document.domain()?;
            self.manager
                .service()
                .encode_markdown(&domain)
                .map_err(|error| error.to_string())
        } else {
            Ok(document.markdown)
        }
    }
}

/// Builds the axum router exposing the Streamable HTTP MCP endpoint at `/mcp`
/// protected by a bearer token, loopback Host validation and Origin checks.
pub fn build_router(manager: Arc<McpManager>, port: u16, token: String) -> Router {
    let allowed_origins = vec![
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
    ];
    let allowed_hosts = vec![
        "127.0.0.1".to_owned(),
        "localhost".to_owned(),
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
    ];
    let config = StreamableHttpServerConfig::default()
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_legacy_session_mode(true)
        .with_allowed_hosts(allowed_hosts)
        .with_allowed_origins(allowed_origins)
        .enforce_origin_validation()
        .with_max_request_body_bytes(4 * 1024 * 1024)
        .with_cancellation_token(CancellationToken::new());
    let manager_for_factory = manager.clone();
    let service = StreamableHttpService::new(
        move || Ok(FlexUmlServer::new(manager_for_factory.clone())),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let auth_state = AuthState { token };
    Router::new()
        .route_service("/mcp", service)
        .layer(middleware::from_fn_with_state(auth_state, require_bearer))
}

#[derive(Clone)]
struct AuthState {
    token: String,
}

async fn require_bearer(
    State(state): State<AuthState>,
    headers: HeaderMap,
    request: Request<Body>,
    next: Next,
) -> Response {
    let authorized = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(|token| constant_time_eq(token.trim().as_bytes(), state.token.as_bytes()))
        .unwrap_or(false);
    if !authorized {
        let mut response = (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"error": "missing or invalid bearer token"})),
        )
            .into_response();
        response.headers_mut().insert(
            axum::http::header::WWW_AUTHENTICATE,
            axum::http::HeaderValue::from_static("Bearer"),
        );
        return response;
    }
    next.run(request).await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
