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
    reattach_locked_routes, relationship_allowed, reroute_after_move, reroute_relationships,
    route_relationship, Diagram, DiagramKind, LayoutDirection, LayoutIssue, LayoutOptions, Point,
    DIAGRAM_SPECS,
};
use flexuml_samples::sample_diagram;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, GetPromptRequestParams, GetPromptResponse, Implementation,
    ListPromptsResult, ListResourceTemplatesResult, ListResourcesResult, PaginatedRequestParams,
    ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, ResourceTemplate, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{schemars, tool, tool_handler, tool_router, RoleServer, ServerHandler};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use super::history::Step;
use super::ops::{
    checked_color, checked_line_weight, checked_side, element_default_name, element_from_fields,
    format_geometry_issues, geometry_issues_for, issue_key, issue_keys, next_element_id,
    next_message_order, next_relationship_id, non_empty, place_and_route, relationship_from_fields,
    run_auto_layout, take_legacy_abstract, validation_report, validation_report_from,
    ElementFields, RelationshipFields,
};
use super::pictures;
use super::prompts;
use super::schema::sanitize_tool;
use super::{LiveDocument, McpManager};
use crate::dto::{build_catalog, DiagramDto, ValidationReportDto};
use flexuml_domain::text::note_size;

mod inspect;
mod reply;
mod search;
mod undo;

use inspect::{DiffRequest, RenderRequest};
use reply::{diagram_changed, document_view, reply, reply_validated, validation_value};
use search::{ListElementsRequest, ListRelationshipsRequest};

pub const TOOL_NAMES: &[&str] = &[
    "get_catalog",
    "get_example",
    "get_document",
    "list_elements",
    "list_relationships",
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
    "route_diagram",
    "export_diagram",
    "apply_batch",
    "render_diagram",
    "preview_batch",
    "diff_document",
    "apply_palette",
    "update_document",
    "undo",
    "redo",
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
   and layout warnings (use `summary: true` for counts and a validation summary on large diagrams).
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
   issues without changing anything. `route_diagram` only re-routes the arrows
   (all or some `ids`) without moving elements; `update_element` with
   `fitToContent: true` resizes a container around its children. Pass
   `geometry: true` to `list_elements` / `list_relationships` to read
   positions, sizes, locks and routed points.
6. Use `export_diagram` to generate Mermaid, PlantUML, SVG, PNG or PDF output. Pass
   `path` to write a file: the reply is then compact (path, size, width/height);
   without `path` the content is inline and capped at 32 KB. Use
   `update_document` to change title, subtitle, project, author, version,
   status, date, frame/title switches or the description without re-sending
   the diagram.
7. Use `render_diagram` to look at the result as an image, `preview_batch` to
   dry-run a batch (validation plus a change summary, nothing committed),
   `diff_document` to list what changed since the last save or an earlier
   edit, and `undo` / `redo` to revert or reapply edits made through MCP tools
   (not edits made on the canvas).

## Layout guardrails
- Minimum default margins: 24 units between nodes, 24 units between nodes and
  unrelated edges, 16 units between parallel edges. Edges may not pass through
  unrelated elements; crossings are reported as warnings, not errors, and
  collinear overlap or near-parallel routes closer than the margin are errors.
- The margins are stored in the document (`nodeSpacing`, `nodeClearance`,
  `edgeClearance`) and shared with the editor and the CLI; set them with
  `update_document` (changing them re-routes every relationship; `resetSpacing`
  restores the defaults). Every tool uses the document margins.
- Relationships are auto-routed. `add_relationship` without `waypoints` computes
  a route around elements and away from other relationships. Moving or resizing
  an element always re-routes its attached relationships (once, at the end of
  an `apply_batch`); `override: true` only waives guardrail rejections and
  never suppresses re-routing. Relationships given explicit `waypoints` (on
  creation, or in the same batch) keep them.
- Responses are compact by default: mutating tools return `ok`, `changed`,
  affected ids, `counts`, a validation summary (error count, warning counts by
  kind, first 10 issues) and `synced` (false, with `syncReason`, when the live
  canvas was not updated). Pass `includeDocument: true` for the full document
  and full validation report; `get_document` returns the full document
  (`summary: true` for counts and the validation summary only).
- Background layers (`system_boundary`, `architecture_boundary`, `partition`,
  `fragment`, `graph_group`, `state_region`), child elements with a `parent`
  and `port` elements are exempt from node spacing checks.
- When you omit `x`/`y` on `add_element`, FlexUML places the element in a
  deterministic free spot. Explicit coordinates that violate the guardrails
  are rejected unless you pass `override: true`.
- `apply_batch` and `preview_batch` run the guardrails after FlexUML placed and
  routed everything. Layout issues (overlap, too close, crossing, near node...)
  that involve an element without coordinates or a relationship without
  waypoints do not reject the batch: they come back as `layoutWarnings` (count,
  kinds, examples) with a hint to run `layout_diagram`. Semantic errors and
  issues on explicit coordinates or waypoints still reject the batch unless you
  pass `override: true`.
- Elements with `locked: true` cannot be moved, resized, reparented or deleted
  unless you pass `override: true`. Auto-layout never moves locked elements.
- Relationships take `sourceSide` / `targetSide` (`top`, `right`, `bottom`,
  `left`; empty string on update returns to automatic) to pin the side the
  arrow leaves from or arrives at, and `locked: true` to freeze its route.
  Stored waypoints of an unlocked relationship may be recomputed by the app
  (moves, spacing changes, `layout_diagram`); a locked route is kept, still acts
  as an obstacle for the others and follows its elements. Changing the
  endpoints, waypoints or sides of a locked relationship needs `override: true`.
  Lock a route only after FlexUML routed it.
- Always prefer omitting coordinates and letting FlexUML auto-place elements,
  then run `layout_diagram` for the final arrangement.
- Semantic-only mode: x/y/width/height on elements and waypoints on
  relationships are optional. When they are missing FlexUML decides the
  placement, catalog sizes and automatic arrow routing.

## Diagram kinds
The catalog supports 23 diagram kinds: 14 UML 2.5 diagrams (class, object,
component, composite, package, deployment, profile, usecase, activity, state,
sequence, communication, interaction-overview, timing) plus C4 (C4Context,
C4Container, C4Component, C4Code), DAG, DFD, Generic Graph, AI architecture
(`ai-architecture`) and neural architecture (`neural-architecture`). Use
`get_catalog` for allowed element and relationship kinds per diagram, and read
`flexuml://uml-support` for a compact reference.

## Conventions
- Coordinates and sizes are in world units; the canvas origin is top-left.
- IDs are short kebab-case identifiers. If omitted on creation they are
  generated deterministically (`class-1`, `msg-1`, ...).
  A generated id is one above the highest number already used with that
  prefix: gaps are not refilled, but removing the highest-numbered element frees its number.
- `list_elements` and `list_relationships` search the document (read only)
  and return compact rows; use them instead of `get_document` to find ids.
- A `note` shows its `text` (multi-line, wrapped at word boundaries); the name
  stays the identifier and is shown only when `text` is empty. Without
  width/height the note is sized from the text (max width 280).
- `props` carry adapter metadata such as sequence fragment `operator`, branch
  labels, guard conditions, C4 `technology`, activity `orientation`, styles
  (see Style keys below) and message `activate`/`deactivate`. `props` is a
  string map: `add_element` and `add_relationship` take it, and `update_element`
  or `update_relationship` replace the whole map, so send every key you keep.
- Tool results are structured JSON. Errors are returned as tool errors with an
  explanation and a suggested fix.

## Naming and modelling
- An element's `name` is only its identifier (e.g. `OrderService`). Put file
  paths, modules and short details in the element's `attributes` compartment
  (components and classes support it), e.g. `{file = src/orders/service.py}`,
  or in `props`; put behaviour remarks in a connected note.
- Model one concept per element: do not merge several classes or errors into
  one box; relate them with generalization, realization or dependency.
- Keep relationship labels short verbs (`creates`, `reads`, `notifies`).

## Export decorations
- PDF is a vector file with embedded fonts and selectable text, for all
  diagrams. Its page has the size of the drawing and one page.
- SVG/PNG/PDF exports draw a UML frame with its name tag (`cmp Name`), a centred
  title and a title block. They follow the diagram front matter (`frame`,
  `showTitle`, `titleBlock`, `subtitle`, `project`, `author`, `organization`,
  `version`, `status`, `date`); `export_diagram` and `render_diagram` accept
  `frame`, `showTitle` and `titleBlock` booleans to hide them for one call.

## Colours
- Relationships take `lineWeight` (`thin`, `normal`, `bold`; empty string on
  update returns to automatic). Automatic is thin inside one top-level
  container and normal across containers.
- `color` (hex such as `#d97706`) is accepted on elements and relationships;
  an empty string clears it on update. Invalid values are rejected.
- Inheritance happens at render time and is never written to the file: an
  element without a color uses the color of its nearest container (`parent`)
  that has one; a relationship without a color uses the color of its source
  element. Colour a container and everything inside it and leaving it follows.
- `apply_palette` {palette, overwrite?} assigns a named palette (list in
  `get_catalog` `palettes`: default, pastel, vivid, colorblind) to the
  top-level containers in document order, skipping colors already set unless
  `overwrite` is true. Colors chosen explicitly always win.
  Nested packages (a package inside a package) get their own shade of the
  parent colour, alternating lighter and darker per nesting level; elements
  and relationships keep inheriting from their nearest coloured container.

## Packages (UML 2.5)
- `class` and `package` diagrams both take packages and classifiers
  (`class`, `interface`, `abstract_class`, `enum`) with every structural
  relationship. Put a classifier or a nested package inside a package with
  `parent`.

## Abstraction notation (UML 2.5)
- Interfaces are rectangles with the keyword «interface»: use element kind
  `interface` (class, component, package and C4 code diagrams). In component
  diagrams the lollipop kinds `provided_interface` / `required_interface`
  remain available for ball-and-socket notation.
- Abstract classifiers show an italic name: use kind `abstract_class`, or set
  the boolean `isAbstract: true` on `add_element` / `update_element` / batch
  operations (also accepted: stereotype `abstract`, or the legacy props
  `abstract` / `isAbstract` = "true", which are converted to the field).
- `realization` is a dashed line with a hollow triangle; `dependency` and
  `usage` are dashed lines with an open arrow.

## AI architecture diagrams (`ai-architecture`)
- Run-time view of an LLM application: `ai_agent`, `ai_model`, `ai_tool`,
  `ai_knowledge_store`, `ai_data_source`, `ai_memory`, `ai_guardrail`;
  `actor` is a human, `component` an application or service,
  `architecture_boundary` a trust boundary.
- `ai_invokes` calls a model, agent, service or tool; `ai_retrieves` reads a
  store; `ai_delegates` hands a task from agent to agent; `data_flow` moves
  data; `ai_guards` checks or evaluates its target.
- Vendors and products go in `props` (`provider`, `model`, `protocol`, `role`,
  `sensitivity`), never in the kind. Agents can hold tools and memory through
  `parent`. Validation may return `designWarnings`. They never block. They cover
  invalid style keys, `shape` on a kind that cannot take it, and the design
  rules of AI architecture and neural architecture diagrams.

## Neural architecture diagrams (`neural-architecture`)
- Use it for the model itself, as drawn in a paper. Use `ai-architecture` for
  software that uses AI.
- Layers: `nn_conv`, `nn_pool`, `nn_upsample`, `nn_linear`, `nn_attention`,
  `nn_recurrent`, `nn_norm`, `nn_activation`, `nn_embedding`, `nn_module`. Put
  the text under the name in `props`: `params` (for example `3×3, s=2`) and
  `dims` (for example `64×112×112`). `text_orientation: vertical` turns a layer.
- Data and tensors: `nn_data` (input or output), `nn_tensor` (feature map with
  `look` set to `volume`, `sheets` or `flat`, and `count` for sheets, 2 to 8),
  `nn_tokens` (token row with `cells` as a comma list, or `count`, and
  `orientation`), `nn_neurons` (a fully connected layer with `count` shown and
  `units` as the real size).
- Operators: `nn_op` is a circle. Its symbol comes from `op`: `add` (default),
  `subtract`, `multiply`, `concat`, `dot`, `mean`, `sample`, `wave`, `split`,
  `hadamard`, `sigmoid`, `softmax`, `max` or any text of up to 3 characters.
  `nn_loss` is a hexagon with `\mathcal{L}` by default.
- `nn_matrix` is an attention map with `rows`, `cols` (1 to 24) and `pattern`
  (`none`, `causal`, `diagonal`, `banded`, `random`, `full`).
- `state` (`frozen` or `trainable`) marks a layer, group, tensor or token row.
  `params` may hold up to 4 lines separated by ` | `. The `stereotype` of a
  layer names your own category above the name.
- Skips of a repeated or standalone block start and end inside it. Start them
  from an `nn_op` with `op: split` at the block input.
- Repeated blocks: `nn_group` is a background container. Put layers inside it
  with `parent`, and set `repeat` (for example `6`) to draw `×6`.
- Relationships: `nn_flow` (data flow, the default), `nn_skip` (skip or
  residual, dashed), `nn_condition` (conditioning), `nn_dense` (drawn between
  two `nn_neurons` as all-to-all lines), `nn_shared` (shared weights, dotted),
  `nn_gradient` (gradient, dashed, and `stop: true` in `props` adds a stop bar).
- `shape` applies to the layer kinds, `nn_data` and `nn_loss`. Layer names are
  short: put the detail in `params` and `dims`.
- Design warning: an `op` of `add` whose direct inputs have numeric `dims` that
  are neither equal nor broadcastable is reported in `designWarnings`.

Example: a residual block. Add the input, the convolution and the operator
with `add_element`, then connect them with `add_relationship`. Use
`nn_skip` from the input to the operator for the skip path.

## Style keys
- Set style keys in `props` of an element or a relationship. Values are
  strings. They work on all 23 diagram kinds.
- Elements: `fill` (hex or `none`), `fill_opacity` (0 to 1), `stroke` (hex or
  `none`), `stroke_width` (0 to 12), `stroke_style` (`solid`, `dashed`,
  `dotted`), `shadow` (`none`, `soft`, `strong`), `radius` (0 to 80, for boxes
  with corners), `text_color` (hex), `shape` (shapeable kinds only),
  `depth`, `taper` and `direction` (cuboid and trapezoid).
- Shapes: `box`, `rounded`, `pill`, `ellipse`, `circle`, `diamond`, `hexagon`,
  `parallelogram`, `trapezoid`, `cylinder`, `octagon`, `cuboid`, `polygon`
  (with `points`, 3 to 24 pairs `x,y` from 0 to 1 of the box). Shapeable
  kinds: `graph_node`, `dag_node`, `dag_input`, `dag_output`, `object_node`,
  `action`, the `nn_` layer kinds, `nn_data` and `nn_loss`. UML notation
  shapes stay fixed.
- Relationships: `stroke_style`, `stroke_width` (0.5 to 8), `text_color`,
  `arrow_start` and `arrow_end` (`none`, `open`, `filled`, `triangle`,
  `diamond`, `diamond_filled`, `circle`, `bar`), `radius` (bend radius, 0 to 60,
  default 9). `color` stays the accent colour.
- `fill` replaces the body and `stroke` replaces the border. `color` keeps the
  header tint and the border accent. Children do not inherit style keys.
- `stroke_style` wins over the legacy `style: dashed`. An invalid value is
  ignored when drawing and reported in `designWarnings`.

## Pictures
- Every diagram kind has the `image` element. To add a picture, put its data
  URI (PNG, JPEG, WebP, GIF or SVG, base64, at most 4 MB) in `props.image`.
  FlexUML stores it in the document and keeps its id in the prop. Paths and
  URLs are never read.
- Props: `fit` (`contain`, `cover`, `stretch`), `opacity` (0 to 1) and `alt`.
  An `nn_tensor` with an `image` shows the picture on its front face.
- Replies show picture data shortened, such as
  `data:image/png;base64,... (123 KB)`. Send it back unchanged to keep the
  stored picture.
- The block library (groups of layers, such as a residual block) is not an
  MCP tool. Build the same fragment with `add_element`, `add_relationship` or
  `apply_batch`.

## Math text
- Every name, label and `params` or `dims` text can use math markup.
  `_{...}` is a subscript and `^{...}` a superscript. The braces are required,
  so `user_id` stays as it is.
- Greek letters and symbols use their LaTeX names, for example `\alpha`,
  `\times`, `\rightarrow`, `\sum`, `\mathbb{R}` and `\mathcal{L}`.
- Example: `h_{t} = \sigma(W^{(t)} x_{t})`. An unclosed brace is literal text.
  Mermaid writes the text as plain Unicode, and PlantUML uses `<sub>` and `<sup>`.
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
- Front matter keys: `flexuml` (must be `1`), `type` (one of the 23 diagram
  kinds), `title`.
- The body heading and paragraphs are the diagram description.
- `elements` and `relationships` are YAML lists. Optional fields are omitted
  when empty.
- `text` is the multi-line body of a `note` (YAML block scalar); when empty the
  note shows its `name`. `abstract: true` marks an abstract classifier (italic
  name).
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
    #[schemars(description = "Minimum distance between a node and an unrelated edge (default 24)")]
    pub node_edge: Option<f64>,
    #[schemars(description = "Minimum distance between parallel edges (default 16)")]
    pub edge_edge: Option<f64>,
    #[schemars(description = "Include isolated elements in the report (default true)")]
    pub include_isolated: Option<bool>,
    #[schemars(description = "Treat edge crossings as blocking issues (default false)")]
    pub count_crossings_as_errors: Option<bool>,
}

impl LayoutOptionsInput {
    /// Explicit values win over the document margins, which win over the defaults.
    fn resolve(&self, diagram: &Diagram) -> Result<LayoutOptions, String> {
        let base = LayoutOptions::for_diagram(diagram);
        let pick = |name: &str, value: Option<f64>, base: f64| match value {
            Some(value) => flexuml_domain::check_margin(name, value),
            None => Ok(base),
        };
        Ok(LayoutOptions {
            node_node: pick("nodeNode", self.node_node, base.node_node)?,
            node_edge: pick("nodeEdge", self.node_edge, base.node_edge)?,
            edge_edge: pick("edgeEdge", self.edge_edge, base.edge_edge)?,
            include_isolated: self.include_isolated.unwrap_or(base.include_isolated),
            count_crossings_as_errors: self
                .count_crossings_as_errors
                .unwrap_or(base.count_crossings_as_errors),
        })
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

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetDocumentRequest {
    #[schemars(
        description = "Return only counts, title, kind and the validation summary instead of the full document (default false)"
    )]
    pub summary: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRequest {
    #[schemars(
        description = "Return the full document instead of the compact summary (default false)"
    )]
    pub include_document: Option<bool>,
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
    #[schemars(description = "Optional subtitle")]
    pub subtitle: Option<String>,
    #[schemars(description = "Optional project name (title block)")]
    pub project: Option<String>,
    #[schemars(description = "Optional author (title block)")]
    pub author: Option<String>,
    #[schemars(description = "Optional organization (title block)")]
    pub organization: Option<String>,
    #[schemars(description = "Optional document version (title block)")]
    pub version: Option<String>,
    #[schemars(description = "Optional status, e.g. draft (title block)")]
    pub status: Option<String>,
    #[schemars(description = "Optional date, normally YYYY-MM-DD (title block)")]
    pub date: Option<String>,
    #[schemars(description = "Draw the UML frame in SVG/PNG/PDF exports (default true)")]
    pub frame: Option<bool>,
    #[schemars(description = "Draw the centred title in SVG/PNG/PDF exports (default true)")]
    pub show_title: Option<bool>,
    #[schemars(description = "Draw the title block in SVG/PNG/PDF exports (default true)")]
    pub title_block: Option<bool>,
    #[schemars(
        description = "Document layout spacing: minimum distance between nodes (default 24, range 4-200). Stored in the file and used by every layout, routing and check of this document"
    )]
    pub node_spacing: Option<f64>,
    #[schemars(
        description = "Document layout spacing: minimum clearance between a route and an unrelated node (default 24)"
    )]
    pub node_clearance: Option<f64>,
    #[schemars(
        description = "Document layout spacing: minimum distance between parallel routes (default 16)"
    )]
    pub edge_clearance: Option<f64>,
    #[schemars(description = "Mirror the new document in the live editor (default true)")]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenDocumentRequest {
    #[schemars(description = "Absolute path of a FlexUML Markdown file")]
    pub path: String,
    #[schemars(description = "Load the document in the live editor (default true)")]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentRequest {
    #[schemars(description = "Destination path. Defaults to the current document path")]
    pub path: Option<String>,
    #[schemars(description = "Optional diagram object to save instead of the live document")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyMarkdownRequest {
    #[schemars(description = "Full FlexUML Markdown document")]
    pub markdown: String,
    #[schemars(description = "Mirror the applied document in the live editor (default true)")]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddElementRequest {
    #[schemars(description = "Element kind id allowed by the diagram")]
    pub kind: String,
    #[schemars(description = "Optional id. Generated when omitted")]
    pub id: Option<String>,
    #[schemars(description = "Element name. Defaults to the catalog default name")]
    pub name: Option<String>,
    #[schemars(
        description = "Multi-line body of a note (kind note). The name stays the identifier. Empty falls back to the name. Without width/height the note is sized from the wrapped text (max width 280)"
    )]
    pub text: Option<String>,
    #[schemars(description = "Top-left X; omit x and y for automatic placement")]
    pub x: Option<f64>,
    #[schemars(description = "Top-left Y; omit x and y for automatic placement")]
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub stereotype: Option<String>,
    #[schemars(description = "Abstract classifier: the name is drawn in italic (default false)")]
    pub is_abstract: Option<bool>,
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
    #[schemars(description = "Allow guardrail violations. Use sparingly")]
    pub r#override: Option<bool>,
    #[schemars(description = "Optional full diagram object. Defaults to the live document")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateElementRequest {
    pub id: String,
    pub name: Option<String>,
    #[schemars(
        description = "New note body. Empty string clears it (the name is shown again). Resizes the note when width/height are omitted"
    )]
    pub text: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    #[schemars(description = "New stereotype. Empty string clears it")]
    pub stereotype: Option<String>,
    #[schemars(description = "Abstract classifier flag (italic name)")]
    pub is_abstract: Option<bool>,
    pub attributes: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
    #[schemars(description = "New accent color. Empty string clears it")]
    pub color: Option<String>,
    #[schemars(description = "New parent id. Empty string clears containment")]
    pub parent: Option<String>,
    pub locked: Option<bool>,
    #[schemars(
        description = "Resize the container to its content (children, inner routes, labels) plus padding and title band. The children stay where they are, the container's x, y, width and height change, and its edges are re-routed. Only for containers (elements with children). A locked container needs override:true. Applied after the other fields of the same call"
    )]
    pub fit_to_content: Option<bool>,
    #[schemars(description = "Replaces the props map when provided")]
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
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
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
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
    #[schemars(description = "Sequence message order. Defaults to the next free order")]
    pub order: Option<u32>,
    #[schemars(description = "Optional user-edited orthogonal route points")]
    pub waypoints: Option<Vec<PointInput>>,
    #[schemars(
        description = "Line color as hex (e.g. #d97706). Omit to inherit the source element's color"
    )]
    pub color: Option<String>,
    #[schemars(
        description = "Line weight: thin, normal or bold. Omit for automatic (thin inside one top-level container, normal across containers)"
    )]
    pub line_weight: Option<String>,
    #[schemars(
        description = "Lock the route: it is never re-routed automatically (moves, layout_diagram, spacing changes). Changing the waypoints, sides or endpoints of a locked relationship needs override:true. A locked relationship needs waypoints"
    )]
    pub locked: Option<bool>,
    #[schemars(
        description = "Side of the source element the route leaves from: top, right, bottom or left. Omit for automatic"
    )]
    pub source_side: Option<String>,
    #[schemars(
        description = "Side of the target element the route arrives at: top, right, bottom or left. Omit for automatic"
    )]
    pub target_side: Option<String>,
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRelationshipRequest {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    #[schemars(description = "New label. Empty string clears it")]
    pub label: Option<String>,
    #[schemars(description = "New source multiplicity. Empty string clears it")]
    pub source_multiplicity: Option<String>,
    #[schemars(description = "New target multiplicity. Empty string clears it")]
    pub target_multiplicity: Option<String>,
    #[schemars(description = "New stereotype. Empty string clears it")]
    pub stereotype: Option<String>,
    pub order: Option<u32>,
    #[schemars(description = "Replaces the waypoints list when provided; [] clears it")]
    pub waypoints: Option<Vec<PointInput>>,
    #[schemars(description = "New line color as hex. Empty string clears it (back to inheriting)")]
    pub color: Option<String>,
    #[schemars(
        description = "Line weight: thin, normal or bold. Empty string returns to automatic (thin inside one top-level container, normal across)"
    )]
    pub line_weight: Option<String>,
    #[schemars(
        description = "Lock the route: it is never re-routed automatically (moves, layout_diagram, spacing changes). Changing the waypoints, sides or endpoints of a locked relationship needs override:true. A locked relationship needs waypoints"
    )]
    pub locked: Option<bool>,
    #[schemars(
        description = "Side of the source element the route leaves from: top, right, bottom or left. Empty string returns to automatic"
    )]
    pub source_side: Option<String>,
    #[schemars(
        description = "Side of the target element the route arrives at: top, right, bottom or left. Empty string returns to automatic"
    )]
    pub target_side: Option<String>,
    #[schemars(description = "Replaces the props map when provided")]
    pub props: Option<BTreeMap<String, String>>,
    #[serde(rename = "override")]
    pub r#override: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RemoveRelationshipRequest {
    pub id: String,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyBatchRequest {
    #[schemars(
        description = "Ordered operations. Later ones may reference ids created earlier in the batch"
    )]
    pub operations: Vec<BatchOperation>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
    #[serde(rename = "override")]
    #[schemars(
        description = "Commit even when layout guardrails report issues on explicit coordinates or waypoints (default false). Issues on automatically placed or routed items never reject: they are returned as layoutWarnings"
    )]
    pub r#override: Option<bool>,
}

/// One batch step. `op` selects the operation; the other fields are the same as
/// the matching single tool. Fields that do not apply to `op` are ignored.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
    #[schemars(description = "Note body, multi-line (add_element/update_element)")]
    pub text: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub stereotype: Option<String>,
    #[schemars(description = "Abstract classifier flag (add_element/update_element)")]
    pub is_abstract: Option<bool>,
    pub attributes: Option<Vec<String>>,
    pub methods: Option<Vec<String>>,
    pub color: Option<String>,
    #[schemars(
        description = "Line weight: thin, normal or bold. Empty string returns to automatic (thin inside one top-level container, normal across)"
    )]
    pub line_weight: Option<String>,
    pub parent: Option<String>,
    pub locked: Option<bool>,
    #[schemars(
        description = "Side of the source element the route leaves from: top, right, bottom or left. Empty string is automatic (add_relationship/update_relationship, `locked` also locks a relationship's route)"
    )]
    pub source_side: Option<String>,
    #[schemars(
        description = "Side of the target element the route arrives at: top, right, bottom or left. Empty string is automatic (add_relationship/update_relationship)"
    )]
    pub target_side: Option<String>,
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
    #[schemars(
        description = "Resize the container to its content, as update_element does (update_element only): the children stay where they are and the edges are re-routed. A locked container needs override:true"
    )]
    pub fit_to_content: Option<bool>,
}

/// Partial update of the document layout spacing (`None` keeps the value).
#[derive(Default)]
struct LayoutPatch {
    reset: bool,
    node_spacing: Option<f64>,
    node_clearance: Option<f64>,
    edge_clearance: Option<f64>,
}

impl LayoutPatch {
    /// Applies the patch. Returns true when the effective margins changed.
    fn apply(self, diagram: &mut Diagram) -> Result<bool, String> {
        for (name, value) in [
            ("nodeSpacing", self.node_spacing),
            ("nodeClearance", self.node_clearance),
            ("edgeClearance", self.edge_clearance),
        ] {
            if let Some(value) = value {
                flexuml_domain::check_margin(name, value)?;
            }
        }
        let before = LayoutOptions::for_diagram(diagram);
        if self.reset {
            diagram.layout = None;
        }
        if self.node_spacing.is_some()
            || self.node_clearance.is_some()
            || self.edge_clearance.is_some()
        {
            let current = LayoutOptions::for_diagram(diagram);
            diagram.layout = Some(flexuml_domain::LayoutMargins {
                node_node: self.node_spacing.unwrap_or(current.node_node),
                node_edge: self.node_clearance.unwrap_or(current.node_edge),
                edge_edge: self.edge_clearance.unwrap_or(current.edge_edge),
            });
        }
        diagram.layout = diagram
            .layout
            .and_then(flexuml_domain::LayoutMargins::normalized);
        let after = LayoutOptions::for_diagram(diagram);
        Ok(before.node_node != after.node_node
            || before.node_edge != after.node_edge
            || before.edge_edge != after.edge_edge)
    }
}

/// Partial update of the front matter metadata (`None` keeps the field, an
/// empty string clears it).
#[derive(Default)]
struct MetaPatch {
    subtitle: Option<String>,
    project: Option<String>,
    author: Option<String>,
    organization: Option<String>,
    version: Option<String>,
    status: Option<String>,
    date: Option<String>,
    frame: Option<bool>,
    show_title: Option<bool>,
    title_block: Option<bool>,
}

impl MetaPatch {
    fn apply(self, meta: &mut flexuml_domain::DiagramMeta) {
        let set = |target: &mut String, value: Option<String>| {
            if let Some(value) = value {
                *target = value.trim().to_owned();
            }
        };
        set(&mut meta.subtitle, self.subtitle);
        set(&mut meta.project, self.project);
        set(&mut meta.author, self.author);
        set(&mut meta.organization, self.organization);
        set(&mut meta.version, self.version);
        set(&mut meta.status, self.status);
        set(&mut meta.date, self.date);
        if let Some(value) = self.frame {
            meta.frame = value;
        }
        if let Some(value) = self.show_title {
            meta.show_title = value;
        }
        if let Some(value) = self.title_block {
            meta.title_block = value;
        }
    }
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDocumentRequest {
    #[schemars(
        description = "New diagram title (shown centred above the diagram and in the frame)"
    )]
    pub title: Option<String>,
    #[schemars(description = "Subtitle shown under the title. Empty string clears it")]
    pub subtitle: Option<String>,
    #[schemars(description = "Project name (title block). Empty string clears it")]
    pub project: Option<String>,
    #[schemars(description = "Author (title block). Empty string clears it")]
    pub author: Option<String>,
    #[schemars(description = "Organization (title block). Empty string clears it")]
    pub organization: Option<String>,
    #[schemars(description = "Document version, free text (title block). Empty string clears it")]
    pub version: Option<String>,
    #[schemars(
        description = "Status such as draft or approved (title block). Empty string clears it"
    )]
    pub status: Option<String>,
    #[schemars(
        description = "Date, free text, normally YYYY-MM-DD (title block). Empty string clears it"
    )]
    pub date: Option<String>,
    #[schemars(description = "Draw the UML frame with its name tag in SVG/PNG/PDF exports")]
    pub frame: Option<bool>,
    #[schemars(description = "Draw the centred title above the diagram in SVG/PNG/PDF exports")]
    pub show_title: Option<bool>,
    #[schemars(description = "Draw the title block at the bottom right in SVG/PNG/PDF exports")]
    pub title_block: Option<bool>,
    #[schemars(
        description = "Document layout spacing: minimum distance between nodes (default 24). Stored in the file and used by every layout, routing and check of this document"
    )]
    pub node_spacing: Option<f64>,
    #[schemars(
        description = "Document layout spacing: minimum clearance between a route and an unrelated node (default 24)"
    )]
    pub node_clearance: Option<f64>,
    #[schemars(
        description = "Document layout spacing: minimum distance between parallel routes (default 16)"
    )]
    pub edge_clearance: Option<f64>,
    #[schemars(
        description = "true removes the document's layout spacing (back to the defaults). Applied before the three spacing fields"
    )]
    pub reset_spacing: Option<bool>,
    #[schemars(
        description = "Markdown description body of the document (free text below the front matter). Replaces the current one. Empty string clears it"
    )]
    pub description: Option<String>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyPaletteRequest {
    #[schemars(
        description = "Palette id from get_catalog `palettes`: default, pastel, vivid or colorblind"
    )]
    pub palette: String,
    #[schemars(
        description = "Also replace colors already set on the target elements (default false: colors set by the user are kept)"
    )]
    pub overwrite: Option<bool>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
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
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteRequest {
    #[schemars(
        description = "Relationship ids to re-route (default: all). Locked routes are always kept"
    )]
    pub ids: Option<Vec<String>>,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "Mirror the result in the live editor. Default true, but false when `diagram` is supplied (the supplied diagram is a scratch copy and the canvas is not overwritten). Pass true to force"
    )]
    pub sync: Option<bool>,
    #[schemars(
        description = "Return the full document (markdown, diagram and full validation report) instead of the compact summary (default false, get_document always returns it)"
    )]
    #[serde(default)]
    pub include_document: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    #[schemars(description = "mermaid, plantuml, svg, png or pdf (vector, selectable text)")]
    pub format: String,
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(description = "Optional file path where the export is saved")]
    pub path: Option<String>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the UML frame with its name tag (default: follows the diagram, normally true)"
    )]
    pub frame: Option<bool>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the centred title above the diagram (default: follows the diagram, normally true)"
    )]
    pub show_title: Option<bool>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the title block at the bottom right (default: follows the diagram, normally true)"
    )]
    pub title_block: Option<bool>,
}

/// Largest export returned inline; bigger ones must go to a file (`path`).
const EXPORT_INLINE_LIMIT: usize = 32 * 1024;

/// Size of a PNG (IHDR), of a PDF page or of the root of an SVG.
fn export_dimensions(format: ExportFormat, bytes: &[u8]) -> Option<(u32, u32)> {
    match format {
        ExportFormat::Png if bytes.len() >= 24 => Some((
            u32::from_be_bytes(bytes[16..20].try_into().ok()?),
            u32::from_be_bytes(bytes[20..24].try_into().ok()?),
        )),
        ExportFormat::Pdf => {
            let key = b"/MediaBox[";
            let start = bytes.windows(key.len()).position(|w| w == key)? + key.len();
            let rest = &bytes[start..];
            let rest = std::str::from_utf8(&rest[..rest.iter().position(|b| *b == b']')?]).ok()?;
            let mut values = rest.split_whitespace().skip(2);
            let mut next = || values.next()?.parse::<f64>().ok();
            Some((next()?.round() as u32, next()?.round() as u32))
        }
        ExportFormat::Svg => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).into_owned();
            let root = &head[head.find("<svg")?..];
            let root = &root[..root.find('>')?];
            let attr = |name: &str| -> Option<u32> {
                let key = format!(" {name}=\"");
                let rest = &root[root.find(&key)? + key.len()..];
                let number = rest[..rest.find('"')?].trim_end_matches("px");
                number.parse::<f64>().ok().map(|value| value.round() as u32)
            };
            Some((attr("width")?, attr("height")?))
        }
        _ => None,
    }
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
        Ok(mut value) => {
            pictures::shorten_value(&mut value);
            CallToolResult::structured(value)
        }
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

/// Default for `sync`: mirror to the live editor unless the caller supplied its
/// own `diagram` (a scratch copy that must not overwrite the canvas).
pub(crate) fn effective_sync(sync: Option<bool>, diagram_supplied: bool) -> bool {
    sync.unwrap_or(!diagram_supplied)
}

/// What a mutating tool needs to commit an edit and shape its result.
struct EditContext {
    label: &'static str,
    before: LiveDocument,
    sync: bool,
    include: bool,
}

impl EditContext {
    /// Captures the document as it was before the edit (the undo snapshot).
    fn new(label: &'static str, before: &LiveDocument, sync: bool, include: bool) -> Self {
        Self {
            label,
            before: before.clone(),
            sync,
            include,
        }
    }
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
    /// True when the caller gave no coordinates (placed by FlexUML).
    implicit_position: bool,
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
    let text = request.text.unwrap_or_default();
    // A note with a body is sized from its wrapped text unless the caller sized it.
    let (default_width, default_height) = if kind == "note" && !text.trim().is_empty() {
        note_size(&text)
    } else {
        (spec.width, spec.height)
    };
    let width = request.width.unwrap_or(default_width);
    let height = request.height.unwrap_or(default_height);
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
    let options = LayoutOptions::for_diagram(diagram);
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
    let mut props = request.props.unwrap_or_default();
    let legacy_abstract = take_legacy_abstract(&mut props);
    let mut element = element_from_fields(ElementFields {
        id: id.clone(),
        kind: kind.clone(),
        name,
        text,
        x,
        y,
        width,
        height,
        stereotype: request.stereotype,
        is_abstract: request.is_abstract.or(legacy_abstract).unwrap_or(false),
        attributes: request.attributes.unwrap_or_default(),
        methods: request.methods.unwrap_or_default(),
        color: checked_color(request.color)?,
        parent,
        locked: request.locked.unwrap_or(false),
        props,
    });
    // Without an explicit height, a box grows to show every member.
    if request.height.is_none() {
        let fitted = flexuml_domain::text::content_height(&element, element.width).ceil();
        element.height = element.height.max(fitted);
    }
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
        geometry_issues_for(diagram, &trial, Some(&id), None, &options)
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
        implicit_position: !explicit_position,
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
    let fit_to_content = request.fit_to_content.unwrap_or(false);
    if fit_to_content && current.locked && !override_flag {
        return Err(format!(
            "element `{}` is locked. Pass override:true to fit it to its content",
            request.id
        ));
    }
    if current.locked && !override_flag && (changes_geometry || changes_parent) {
        return Err(format!(
            "element `{}` is locked. Pass override:true to move, resize or reparent it",
            request.id
        ));
    }
    let mut next = current.clone();
    if let Some(name) = request.name {
        next.name = name;
    }
    let text_changed = request.text.is_some();
    if let Some(text) = request.text {
        next.text = text.trim_end().to_owned();
    }
    if let Some(is_abstract) = request.is_abstract {
        next.is_abstract = is_abstract;
    }
    if let Some(stereotype) = request.stereotype {
        next.stereotype = non_empty(Some(stereotype));
    }
    if let Some(color) = request.color {
        next.color = checked_color(Some(color))?;
    }
    if let Some(attributes) = request.attributes {
        next.attributes = attributes;
    }
    if let Some(methods) = request.methods {
        next.methods = methods;
    }
    if let Some(mut props) = request.props {
        if let Some(legacy) = take_legacy_abstract(&mut props) {
            next.is_abstract = request.is_abstract.unwrap_or(legacy);
        }
        next.props = props;
    }
    if request.is_abstract.is_some() {
        // The explicit flag replaces the older props spelling.
        take_legacy_abstract(&mut next.props);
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
    // New note text without an explicit size: fit the note to the wrapped text.
    let sized_by_caller = request.width.is_some() || request.height.is_some();
    // Refitting a note is FlexUML's own resize: its edges are re-routed, but it
    // is never rejected like an explicit move.
    let mut refitted = false;
    if text_changed && next.kind.as_str() == "note" && !sized_by_caller && !current.locked {
        (next.width, next.height) = note_size(next.display_text());
        refitted = next.width != current.width || next.height != current.height;
    }
    let mut trial = diagram.clone();
    trial.elements[index] = next;
    if fit_to_content {
        let options = LayoutOptions::for_diagram(&trial);
        let relock = trial.elements[index].locked;
        trial.elements[index].locked = false;
        let fitted = flexuml_domain::fit_container(&trial, &request.id, &options);
        trial.elements[index].locked = relock;
        let mut fitted = fitted.ok_or_else(|| {
            format!(
                "element `{}` is not a container with children, so it cannot be fitted to its content",
                request.id
            )
        })?;
        fitted.elements[index].locked = relock;
        trial = fitted;
    }
    if !deferred {
        check_semantics(&trial)?;
    }
    // Rerouting is not a guardrail: `override` only waives the rejection below.
    if (changes_geometry || changes_parent || refitted) && !deferred {
        let options = LayoutOptions::for_diagram(&trial);
        reattach_locked_routes(diagram, &mut trial);
        let moved = std::slice::from_ref(&request.id);
        reroute_after_move(diagram, &mut trial, moved, &options);
    }
    if (changes_geometry || changes_parent) && !override_flag && !deferred {
        let options = LayoutOptions::for_diagram(&trial);
        let issues = geometry_issues_for(diagram, &trial, Some(&request.id), None, &options);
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
            "element `{}` is locked. Pass override:true to delete it",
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
        color: checked_color(request.color)?,
        line_weight: checked_line_weight(request.line_weight)?,
        locked: false,
        source_side: checked_side("sourceSide", request.source_side)?,
        target_side: checked_side("targetSide", request.target_side)?,
        props: request.props.unwrap_or_default(),
    });
    let auto_route = relationship.waypoints.is_empty();
    let lock = request.locked.unwrap_or(false);
    if lock && auto_route && deferred {
        return Err(lock_needs_waypoints(&id));
    }
    let mut trial = diagram.clone();
    trial.relationships.push(relationship);
    if !deferred {
        check_semantics(&trial)?;
    }
    let options = LayoutOptions::for_diagram(diagram);
    // Relationships without waypoints are routed by FlexUML before the check,
    // so the guardrail judges the routed path. Batches route at the end instead.
    if auto_route && !deferred {
        if let Some(points) = route_relationship(&trial, &id, None, &options) {
            if let Some(rel) = trial.relationships.iter_mut().find(|rel| rel.id == id) {
                rel.waypoints = points;
            }
        }
    }
    if lock {
        if trial
            .relationships
            .iter()
            .any(|rel| rel.id == id && rel.waypoints.is_empty())
        {
            return Err(lock_needs_waypoints(&id));
        }
        if let Some(rel) = trial.relationships.iter_mut().find(|rel| rel.id == id) {
            rel.locked = true;
        }
    }
    let issues = if deferred {
        Vec::new()
    } else {
        geometry_issues_for(diagram, &trial, None, Some(&id), &options)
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
    let override_flag = request.r#override.unwrap_or(false);
    let changes_route = request.from.is_some()
        || request.to.is_some()
        || request.waypoints.is_some()
        || request.source_side.is_some()
        || request.target_side.is_some();
    if current.locked && changes_route && !override_flag {
        return Err(format!(
            "relationship `{}` is locked. Pass override:true to change its endpoints, waypoints or sides (or unlock it first)",
            request.id
        ));
    }
    if request.source_side.is_some() {
        next.source_side = checked_side("sourceSide", request.source_side.clone())?;
    }
    if request.target_side.is_some() {
        next.target_side = checked_side("targetSide", request.target_side.clone())?;
    }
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
    if let Some(color) = request.color {
        next.color = checked_color(Some(color))?;
    }
    if request.line_weight.is_some() {
        next.line_weight = checked_line_weight(request.line_weight)?;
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
    let sides_changed =
        next.source_side != current.source_side || next.target_side != current.target_side;
    let mut trial = diagram.clone();
    trial.relationships[index] = next;
    if !deferred {
        check_semantics(&trial)?;
    }
    // A new side without explicit waypoints is routed again with it. Locking
    // an unrouted relationship routes it first (the lock keeps that route).
    let lock = request.locked;
    let unlocking = lock == Some(false);
    let wants_lock = lock == Some(true);
    if unlocking {
        trial.relationships[index].locked = false;
    }
    let was_unrouted = trial.relationships[index].waypoints.is_empty();
    if (sides_changed && !waypoints_changed && !trial.relationships[index].locked)
        || (wants_lock && was_unrouted)
    {
        if wants_lock && was_unrouted && deferred {
            return Err(lock_needs_waypoints(&request.id));
        }
        if !deferred {
            let options = LayoutOptions::for_diagram(&trial);
            trial.relationships[index].locked = false;
            if let Some(points) = route_relationship(&trial, &request.id, None, &options) {
                trial.relationships[index].waypoints = points;
            }
        }
    }
    if wants_lock {
        if trial.relationships[index].waypoints.is_empty() {
            return Err(lock_needs_waypoints(&request.id));
        }
        trial.relationships[index].locked = true;
    }
    let routed_explicitly = !trial.relationships[index].waypoints.is_empty()
        || trial.relationships[index].from == trial.relationships[index].to;
    if (endpoints_changed || waypoints_changed)
        && routed_explicitly
        && !deferred
        && !request.r#override.unwrap_or(false)
    {
        let options = LayoutOptions::for_diagram(&trial);
        let issues = geometry_issues_for(diagram, &trial, None, Some(&request.id), &options);
        if !issues.is_empty() {
            return Err(format_geometry_issues(&issues));
        }
    }
    *diagram = trial;
    Ok(request.id)
}

fn lock_needs_waypoints(id: &str) -> String {
    format!(
        "relationship `{id}` has no route to lock: add or update it without `locked`, let FlexUML route it (or give waypoints), then lock it"
    )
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
            if added.implicit_position {
                outcome.elements_implicit.push(added.id.clone());
            }
            outcome.elements_added.push(added.id);
        }
        "update_element" => {
            let request: UpdateElementRequest = batch_request(&operation)?;
            let moves = request.x.is_some()
                || request.y.is_some()
                || request.width.is_some()
                || request.height.is_some()
                || request.parent.is_some()
                || request.fit_to_content.is_some();
            let target = request.id.clone();
            let size_before = diagram.element(&target).map(|el| (el.width, el.height));
            let id = update_element_on(diagram, request, deferred)?;
            let resized = size_before != diagram.element(&target).map(|el| (el.width, el.height));
            if moves || resized {
                outcome.elements_moved.push(id.clone());
            }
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
            } else {
                outcome.relationships_pinned.push(id.clone());
            }
            outcome.relationships_added.push(id);
        }
        "update_relationship" => {
            let request: UpdateRelationshipRequest = batch_request(&operation)?;
            let pinned = request
                .waypoints
                .as_ref()
                .is_some_and(|points| !points.is_empty());
            let sides_before = diagram
                .relationship(&request.id)
                .map(|rel| (rel.source_side, rel.target_side));
            let id = update_relationship_on(diagram, request, deferred)?;
            let sides_after = diagram
                .relationship(&id)
                .map(|rel| (rel.source_side, rel.target_side));
            if sides_before != sides_after {
                outcome.sides_changed.push(id.clone());
            }
            if pinned {
                outcome.relationships_pinned.push(id.clone());
            }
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
    /// Added elements the caller gave no coordinates for (any container).
    elements_implicit: Vec<String>,
    /// Added elements without coordinates, placed by the domain after the batch.
    elements_auto_placed: Vec<String>,
    /// Added relationships without waypoints, routed by the domain after the batch.
    relationships_auto_routed: Vec<String>,
    elements_updated: Vec<String>,
    /// Updated elements whose geometry or parent changed; their relationships
    /// are re-routed once after the batch.
    elements_moved: Vec<String>,
    /// Relationships given explicit waypoints by the batch; never re-routed.
    relationships_pinned: Vec<String>,
    /// Relationships whose source or target side the batch changed. They are
    /// routed once after the batch unless they are pinned or locked.
    sides_changed: Vec<String>,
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

/// Runs CPU-heavy work off the async executor so other MCP requests and the
/// window keep running.
pub(super) async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| format!("background task failed: {error}"))
}

/// Re-routes, once, the relationships attached to elements the batch moved or
/// resized (also under `override`, which only waives guardrail rejections).
/// Relationships the batch gave explicit waypoints keep them.
fn reroute_moved(
    original: &Diagram,
    diagram: &mut Diagram,
    outcome: &BatchOutcome,
    options: &LayoutOptions,
) {
    if outcome.elements_moved.is_empty() {
        return;
    }
    let pinned: Vec<(String, Vec<Point>)> = outcome
        .relationships_pinned
        .iter()
        .filter_map(|id| diagram.relationship(id))
        .map(|rel| (rel.id.clone(), rel.waypoints.clone()))
        .collect();
    reroute_after_move(original, diagram, &outcome.elements_moved, options);
    for (id, waypoints) in pinned {
        if let Some(rel) = diagram.relationships.iter_mut().find(|rel| rel.id == id) {
            rel.waypoints = waypoints;
        }
    }
}

/// Routes, once, the relationships whose sides the batch changed, as the
/// single update does. Pinned relationships keep their explicit waypoints and
/// locked ones are never re-routed (`reroute_relationships` skips them).
fn reroute_side_changed(diagram: &mut Diagram, outcome: &BatchOutcome, options: &LayoutOptions) {
    let ids: Vec<String> = outcome
        .sides_changed
        .iter()
        .filter(|id| !outcome.relationships_pinned.contains(id))
        .cloned()
        .collect();
    if ids.is_empty() {
        return;
    }
    reroute_relationships(diagram, &ids, options);
}

/// A batch applied to a copy of the diagram, ready to be committed or only
/// reported (see `preview_batch`).
pub(super) struct BatchPlan {
    pub(super) diagram: Diagram,
    issues: Vec<LayoutIssue>,
    /// Layout issues on elements/relationships FlexUML placed itself: reported
    /// as warnings (with a hint) instead of rejecting the batch.
    deferred: Vec<LayoutIssue>,
    outcome: BatchOutcome,
    operation_count: usize,
}

impl BatchPlan {
    /// `applied`, `createdIds`, `updatedIds` and `removedIds` fields of the
    /// batch result, plus the validation report of the resulting diagram.
    pub(super) fn result_parts(&self) -> (serde_json::Map<String, Value>, ValidationReportDto) {
        let report = validation_report_from(
            &self.diagram,
            &LayoutOptions::for_diagram(&self.diagram),
            &self.issues,
        );
        let mut fields = serde_json::Map::new();
        fields.insert(
            "applied".to_owned(),
            self.outcome.counts(self.operation_count),
        );
        fields.insert(
            "createdIds".to_owned(),
            json!({
                "elements": self.outcome.elements_added,
                "relationships": self.outcome.relationships_added,
            }),
        );
        fields.insert(
            "updatedIds".to_owned(),
            json!({
                "elements": self.outcome.elements_updated,
                "relationships": self.outcome.relationships_updated,
            }),
        );
        fields.insert(
            "removedIds".to_owned(),
            json!({
                "elements": self.outcome.elements_removed,
                "relationships": self.outcome.relationships_removed,
            }),
        );
        if !self.deferred.is_empty() {
            fields.insert("layoutWarnings".to_owned(), layout_warnings(&self.deferred));
        }
        (fields, report)
    }
}

/// `layoutWarnings` reply field: counts per issue kind and the fix.
fn layout_warnings(issues: &[LayoutIssue]) -> Value {
    let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
    for issue in issues {
        *by_kind.entry(issue.kind.id()).or_default() += 1;
    }
    json!({
        "count": issues.len(),
        "byKind": by_kind,
        "hint": "these issues involve elements or relationships placed and routed automatically. Run layout_diagram to resolve them, or validate_diagram to list them",
        "examples": issues.iter().take(5).map(|issue| format!("[{}] {}", issue.kind.id(), issue.message)).collect::<Vec<_>>(),
    })
}

/// Runs the batch on `diagram` (an owned copy). The shared core of
/// `apply_batch` and `preview_batch`: it never touches the editor or cache.
pub(super) fn plan_batch(
    mut diagram: Diagram,
    operations: Vec<BatchOperation>,
    batch_override: bool,
) -> Result<BatchPlan, String> {
    if operations.is_empty() {
        return Err("operations must contain at least one entry".to_owned());
    }
    let operation_count = operations.len();
    let original = diagram.clone();
    let mut outcome = BatchOutcome::default();
    // Issues the document already had: a batch is judged only on what it adds.
    let baseline = issue_keys(&check_layout(
        &diagram,
        &LayoutOptions::for_diagram(&diagram),
    ));
    for (index, operation) in operations.into_iter().enumerate() {
        let label = operation.op.trim().to_owned();
        apply_batch_operation(&mut diagram, operation, batch_override, true, &mut outcome)
            .map_err(|error| {
                format!("batch not applied. Operation {index} ({label}) failed: {error}")
            })?;
    }
    check_semantics(&diagram).map_err(|error| format!("batch not applied; {error}"))?;
    let options = LayoutOptions::for_diagram(&diagram);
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
    reattach_locked_routes(&original, &mut diagram);
    reroute_relationships(&mut diagram, &remaining_routes, &options);
    reroute_moved(&original, &mut diagram, &outcome, &options);
    reroute_side_changed(&mut diagram, &outcome, &options);
    let mut issues = check_layout(&diagram, &options);
    let scope = BatchScope::of(&outcome);
    let introduced = |list: Vec<LayoutIssue>| -> Vec<LayoutIssue> {
        list.into_iter()
            .filter(|issue| !baseline.contains(&issue_key(issue)))
            .collect()
    };
    let mut relevant = introduced(place_and_route(
        &issues,
        &touched_elements,
        &touched_relationships,
        &options,
    ));
    if !relevant.is_empty() && !batch_override {
        // Automatic routing is FlexUML's job: re-run the auto-layout (locked
        // elements stay put). Only issues on explicit geometry can still fail
        // the batch; the rest is reported as a warning.
        let (laid_out, _, _) = run_auto_layout(&diagram, LayoutDirection::LeftToRight, &options);
        let laid_out_issues = check_layout(&laid_out, &options);
        let laid_out_relevant = introduced(place_and_route(
            &laid_out_issues,
            &touched_elements,
            &touched_relationships,
            &options,
        ));
        let explicit = |list: &[LayoutIssue]| -> Vec<LayoutIssue> {
            list.iter()
                .filter(|issue| !scope.defers(issue))
                .cloned()
                .collect()
        };
        let was_explicit = !explicit(&relevant).is_empty();
        let still_explicit = explicit(&laid_out_relevant);
        if was_explicit && !still_explicit.is_empty() {
            return Err(format!(
                "batch not applied; {}",
                format_geometry_issues(&still_explicit)
            ));
        }
        if still_explicit.is_empty() && (was_explicit || laid_out_relevant.len() <= relevant.len())
        {
            diagram = laid_out;
            issues = laid_out_issues;
            relevant = laid_out_relevant;
        }
    }
    Ok(BatchPlan {
        diagram,
        issues,
        deferred: relevant,
        outcome,
        operation_count,
    })
}

/// Which touched items had their geometry left to FlexUML in a batch.
pub(super) struct BatchScope {
    pub(super) elements: BTreeSet<String>,
    pub(super) relationships: BTreeSet<String>,
}

impl BatchScope {
    fn of(outcome: &BatchOutcome) -> Self {
        Self {
            elements: outcome.elements_implicit.iter().cloned().collect(),
            relationships: outcome.relationships_auto_routed.iter().cloned().collect(),
        }
    }

    /// A layout issue that involves an element without coordinates or a
    /// relationship without waypoints is reported as a warning: the checks ran
    /// against placement FlexUML chose itself, and `layout_diagram` fixes it.
    /// Issues that only involve explicit geometry stay errors.
    pub(super) fn defers(&self, issue: &LayoutIssue) -> bool {
        issue.elements.iter().any(|id| self.elements.contains(id))
            || issue
                .relationships
                .iter()
                .any(|id| self.relationships.contains(id))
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
        description = "Return the FlexUML catalog: 23 diagram kinds with allowed element and relationship kinds",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_catalog(&self) -> CallToolResult {
        match serde_json::to_value(build_catalog()) {
            Ok(value) => into_result(Ok(value)),
            Err(error) => into_result(Err(error.to_string())),
        }
    }

    #[tool(
        description = "Return a complete example diagram of the requested kind as Markdown and JSON",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_example(&self, Parameters(request): Parameters<KindRequest>) -> CallToolResult {
        into_result(self.get_example_impl(request).await)
    }

    #[tool(
        description = "Read the document currently open in the live FlexUML editor, with validation and layout report",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn get_document(
        &self,
        Parameters(request): Parameters<GetDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.get_document_impl(request).await)
    }

    #[tool(
        description = "Search the open document's elements: optional filters kind, name (case-insensitive substring), parent (container id) and stereotype. Returns compact rows (id, kind, name, parent, stereotype) with count and truncated. Use it to find ids instead of reading the whole document",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_elements(
        &self,
        Parameters(request): Parameters<ListElementsRequest>,
    ) -> CallToolResult {
        into_result(self.list_elements_impl(request).await)
    }

    #[tool(
        description = "Search the open document's relationships: optional filters kind, label (case-insensitive substring), from and to (element ids). Returns compact rows (id, kind, label, from, to, stereotype) with count and truncated",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn list_relationships(
        &self,
        Parameters(request): Parameters<ListRelationshipsRequest>,
    ) -> CallToolResult {
        into_result(self.list_relationships_impl(request).await)
    }

    #[tool(
        description = "Create a new empty diagram of the requested kind and load it in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_diagram(
        &self,
        Parameters(request): Parameters<CreateDiagramRequest>,
    ) -> CallToolResult {
        into_result(self.create_diagram_impl(request).await)
    }

    #[tool(
        description = "Import Mermaid (flowchart, sequence, class, state, C4) or Markdown with Mermaid blocks into FlexUML Markdown. Optionally load the first result in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn import_mermaid(
        &self,
        Parameters(request): Parameters<ImportMermaidRequest>,
    ) -> CallToolResult {
        into_result(self.import_mermaid_impl(request).await)
    }

    #[tool(
        description = "Open a FlexUML Markdown file from disk and load it in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn open_document(
        &self,
        Parameters(request): Parameters<OpenDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.open_document_impl(request).await)
    }

    #[tool(
        description = "Save the current or supplied diagram to a FlexUML Markdown file",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn save_document(
        &self,
        Parameters(request): Parameters<SaveDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.save_document_impl(request).await)
    }

    #[tool(
        description = "Parse and apply a full FlexUML Markdown document to the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn apply_markdown(
        &self,
        Parameters(request): Parameters<ApplyMarkdownRequest>,
    ) -> CallToolResult {
        into_result(self.apply_markdown_impl(request).await)
    }

    #[tool(
        description = "Describe semantics only (kind, name, parent): omit x/y, width and height and FlexUML places and sizes the element. The name is only an identifier (e.g. OrderService). Put paths and details in attributes or props, one concept per element. Explicit positions that violate layout guardrails are rejected unless override is true. A note takes its visible, multi-line body from text (name stays the identifier) and is sized from it. IsAbstract: true draws an abstract classifier with an italic name",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn add_element(
        &self,
        Parameters(request): Parameters<AddElementRequest>,
    ) -> CallToolResult {
        into_result(self.add_element_impl(request).await)
    }

    #[tool(
        description = "Update an element by id (name, text for a note body, isAbstract, stereotype, attributes, methods, props, parent). Explicit geometry changes to locked elements or guardrail violations require override:true",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn update_element(
        &self,
        Parameters(request): Parameters<UpdateElementRequest>,
    ) -> CallToolResult {
        into_result(self.update_element_impl(request).await)
    }

    #[tool(
        description = "Remove an element by id together with its relationships",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn remove_element(
        &self,
        Parameters(request): Parameters<RemoveElementRequest>,
    ) -> CallToolResult {
        into_result(self.remove_element_impl(request).await)
    }

    #[tool(
        description = "Add a relationship between two elements with optional label, multiplicities, order and props. Omit waypoints: FlexUML routes the arrow automatically",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn add_relationship(
        &self,
        Parameters(request): Parameters<AddRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.add_relationship_impl(request).await)
    }

    #[tool(
        description = "Update a relationship by id, including endpoints, label, order, waypoints, color, lineWeight and props",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn update_relationship(
        &self,
        Parameters(request): Parameters<UpdateRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.update_relationship_impl(request).await)
    }

    #[tool(
        description = "Remove a relationship by id",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn remove_relationship(
        &self,
        Parameters(request): Parameters<RemoveRelationshipRequest>,
    ) -> CallToolResult {
        into_result(self.remove_relationship_impl(request).await)
    }

    #[tool(
        description = "Apply many semantic changes (add/update/remove elements and relationships) in one atomic call. Operations run in order on one copy. If any operation, semantic check or layout check fails, nothing is changed. Omit x/y, width/height and waypoints: FlexUML places, sizes and routes them, and layout issues on that automatic geometry come back as layoutWarnings (run layout_diagram) instead of rejecting the batch. Semantic errors and violations on explicit coordinates or waypoints still reject it unless override is true. Elements accept text (note body) and isAbstract. Names are only identifiers (e.g. OrderService): put paths and details in attributes or props, one concept per element, short verb labels on relationships. Use this for more than a few changes",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn apply_batch(
        &self,
        Parameters(request): Parameters<ApplyBatchRequest>,
    ) -> CallToolResult {
        into_result(self.apply_batch_impl(request).await)
    }

    #[tool(
        description = "Render the open (or supplied) diagram to an image: PNG (default, returned as image content, bounded by scale and maxDimension) or SVG (returned as text). Use it to check the result visually",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn render_diagram(
        &self,
        Parameters(request): Parameters<RenderRequest>,
    ) -> CallToolResult {
        self.render_diagram_impl(request).await
    }

    #[tool(
        description = "Dry run of apply_batch: same input, applied to a copy, nothing is committed. Returns the resulting validation report, created ids and a compact change summary (added, updated, removed, moved elements and relationships). The sync field is ignored",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn preview_batch(
        &self,
        Parameters(request): Parameters<ApplyBatchRequest>,
    ) -> CallToolResult {
        into_result(self.preview_batch_impl(request).await)
    }

    #[tool(
        description = "Compact list of what changed in the open document compared with the last saved version on disk, or with a history snapshot (snapshotId: the state before an MCP edit)",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn diff_document(&self, Parameters(request): Parameters<DiffRequest>) -> CallToolResult {
        into_result(self.diff_document_impl(request).await)
    }

    #[tool(
        description = "Undo the last edit made through MCP tools (bounded server-side history, not the canvas undo of the editor). The previous document is restored through the normal commit path. Redo reverses it",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn undo(&self, Parameters(request): Parameters<HistoryRequest>) -> CallToolResult {
        into_result(
            self.history_step_impl(Step::Undo, request.include_document)
                .await,
        )
    }

    #[tool(
        description = "Reapply the edit reverted by the last undo. Any new MCP edit drops the redo history",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn redo(&self, Parameters(request): Parameters<HistoryRequest>) -> CallToolResult {
        into_result(
            self.history_step_impl(Step::Redo, request.include_document)
                .await,
        )
    }

    #[tool(
        description = "Validate semantic rules and layout guardrails. Returns errors, warnings and isolated elements",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn validate_diagram(
        &self,
        Parameters(request): Parameters<ValidateDiagramRequest>,
    ) -> CallToolResult {
        into_result(self.validate_diagram_impl(request).await)
    }

    #[tool(
        description = "Run the deterministic auto-layout (respects locked elements) and mirror the result in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn layout_diagram(
        &self,
        Parameters(request): Parameters<LayoutRequest>,
    ) -> CallToolResult {
        into_result(self.layout_diagram_impl(request).await)
    }

    #[tool(
        description = "Re-route the relationships without moving any element: every arrow is routed again around the current element positions (optionally only the relationships in `ids`). Locked routes are kept. Use it after moving elements by hand or when arrows overlap or hug elements, instead of layout_diagram, which also moves elements. Recorded in the undo history and mirrored in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn route_diagram(&self, Parameters(request): Parameters<RouteRequest>) -> CallToolResult {
        into_result(self.route_diagram_impl(request).await)
    }

    #[tool(
        description = "Assign the colors of a named palette (see get_catalog `palettes`) to the top-level containers (or, without containers, the top-level elements) in document order. Contained elements and relationships inherit the color at render time (element from its container, relationship from its source). Colors already set are kept unless overwrite is true",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn apply_palette(
        &self,
        Parameters(request): Parameters<ApplyPaletteRequest>,
    ) -> CallToolResult {
        into_result(self.apply_palette_impl(request).await)
    }

    #[tool(
        description = "Update the document metadata without re-sending the diagram: title, subtitle, project, author, organization, version, status, date (title block), the export switches frame/showTitle/titleBlock, the document layout spacing nodeSpacing/nodeClearance/edgeClearance (stored in the file, changing it re-routes every relationship, resetSpacing clears it), and the Markdown description body. Partial: only the fields you pass change. An empty string clears a text field. Recorded in the undo history and mirrored in the live editor",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn update_document(
        &self,
        Parameters(request): Parameters<UpdateDocumentRequest>,
    ) -> CallToolResult {
        into_result(self.update_document_impl(request).await)
    }

    #[tool(
        description = "Export the diagram to Mermaid, PlantUML, SVG, PNG or PDF. With `path` the file is written and the reply is compact (path, format, byte length, width/height). Without `path` the content is returned inline, up to 32 KB (larger exports are refused: pass `path`)",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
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

    async fn get_document_impl(&self, request: GetDocumentRequest) -> Result<Value, String> {
        let document = self.manager.load_document(None).await?;
        document_view(&document, request.summary.unwrap_or(false))
    }

    async fn create_diagram_impl(&self, request: CreateDiagramRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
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
        MetaPatch {
            subtitle: request.subtitle,
            project: request.project,
            author: request.author,
            organization: request.organization,
            version: request.version,
            status: request.status,
            date: request.date,
            frame: request.frame,
            show_title: request.show_title,
            title_block: request.title_block,
        }
        .apply(&mut diagram.meta);
        LayoutPatch {
            reset: false,
            node_spacing: request.node_spacing,
            node_clearance: request.node_clearance,
            edge_clearance: request.edge_clearance,
        }
        .apply(&mut diagram)?;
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
        let sync = request.sync.unwrap_or(true);
        let outcome = self
            .manager
            .commit_opened_document(&mut document, sync)
            .await?;
        if sync {
            self.manager.reset_history();
        }
        reply_validated(
            &document,
            &outcome,
            request.include_document,
            serde_json::Map::new(),
        )
    }

    async fn import_mermaid_impl(&self, request: ImportMermaidRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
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
            let outcome = self
                .manager
                .commit_opened_document(&mut document, true)
                .await?;
            self.manager.reset_history();
            return reply_validated(&document, &outcome, None, extra);
        }
        Ok(Value::Object(extra))
    }

    async fn open_document_impl(&self, request: OpenDocumentRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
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
        let sync = request.sync.unwrap_or(true);
        let outcome = self
            .manager
            .commit_opened_document(&mut document, sync)
            .await?;
        if sync {
            self.manager.reset_history();
        }
        let mut extra = serde_json::Map::new();
        extra.insert("opened".to_owned(), Value::Bool(true));
        reply_validated(&document, &outcome, request.include_document, extra)
    }

    async fn save_document_impl(&self, request: SaveDocumentRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let provided_is_some = provided.is_some();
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
        let outcome = self
            .manager
            .commit_document(
                &mut document,
                effective_sync(request.sync, provided_is_some),
                false,
            )
            .await?;
        let mut extra = serde_json::Map::new();
        extra.insert("saved".to_owned(), Value::Bool(true));
        reply_validated(&document, &outcome, request.include_document, extra)
    }

    async fn apply_markdown_impl(&self, request: ApplyMarkdownRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let current = self.manager.load_document(None).await.ok();
        let markdown = match &current {
            Some(current) => pictures::restore_markdown(&request.markdown, &current.diagram.images),
            None => request.markdown,
        };
        let diagram = self
            .manager
            .service()
            .parse_markdown(&markdown)
            .map_err(|error| error.to_string())?;
        let mut document = LiveDocument {
            path: current.as_ref().and_then(|current| current.path.clone()),
            markdown,
            diagram: DiagramDto::from(&diagram),
        };
        if let Some(current) = &current {
            pictures::restore(&mut document.diagram, &current.diagram.images);
        }
        let sync = request.sync.unwrap_or(true);
        let outcome = match &current {
            Some(before) => {
                self.manager
                    .commit_edit("apply_markdown", before, &mut document, sync, true)
                    .await?
            }
            None => {
                self.manager
                    .commit_document(&mut document, sync, true)
                    .await?
            }
        };
        reply_validated(
            &document,
            &outcome,
            request.include_document,
            serde_json::Map::new(),
        )
    }

    /// Commits an edit (recording undo history) and builds the tool result.
    /// `report` is reused when the caller already computed the layout issues.
    async fn commit_and_reply(
        &self,
        edit: EditContext,
        document: &mut LiveDocument,
        report: Option<ValidationReportDto>,
        mut extra: serde_json::Map<String, Value>,
    ) -> Result<Value, String> {
        let outcome = self
            .manager
            .commit_edit(edit.label, &edit.before, document, edit.sync, true)
            .await?;
        extra
            .entry("changed".to_owned())
            .or_insert(Value::Bool(diagram_changed(&edit.before, document)));
        match report {
            Some(report) => Ok(reply(document, &report, &outcome, edit.include, extra)),
            None => reply_validated(document, &outcome, Some(edit.include), extra),
        }
    }

    async fn add_element_impl(&self, request: AddElementRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("add_element", &document, sync, include);
        let mut diagram = document.domain()?;
        let added = add_element_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("elementId".to_owned(), Value::String(added.id));
        extra.insert("position".to_owned(), json!({"x": added.x, "y": added.y}));
        extra.insert("autoPlaced".to_owned(), Value::Bool(added.auto_placed));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn update_element_impl(&self, request: UpdateElementRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("update_element", &document, sync, include);
        let mut diagram = document.domain()?;
        let id = update_element_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("elementId".to_owned(), Value::String(id));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn remove_element_impl(&self, request: RemoveElementRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("remove_element", &document, sync, include);
        let mut diagram = document.domain()?;
        let id = remove_element_on(&mut diagram, request)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("removed".to_owned(), Value::String(id));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn add_relationship_impl(
        &self,
        request: AddRelationshipRequest,
    ) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("add_relationship", &document, sync, include);
        let mut diagram = document.domain()?;
        let id = add_relationship_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("relationshipId".to_owned(), Value::String(id));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn update_relationship_impl(
        &self,
        request: UpdateRelationshipRequest,
    ) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("update_relationship", &document, sync, include);
        let mut diagram = document.domain()?;
        let id = update_relationship_on(&mut diagram, request, false)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("relationshipId".to_owned(), Value::String(id));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn remove_relationship_impl(
        &self,
        request: RemoveRelationshipRequest,
    ) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("remove_relationship", &document, sync, include);
        let mut diagram = document.domain()?;
        let id = remove_relationship_on(&mut diagram, request)?;
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("removed".to_owned(), Value::String(id));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    /// Applies every operation to one copy of the document. Nothing is committed
    /// unless all operations, the semantic checks and the layout check pass.
    async fn apply_batch_impl(&self, request: ApplyBatchRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("apply_batch", &document, sync, include);
        let base = document.domain()?;
        let operations = request.operations;
        let batch_override = request.r#override.unwrap_or(false);
        let plan = blocking(move || plan_batch(base, operations, batch_override)).await??;
        document.diagram = DiagramDto::from(&plan.diagram);
        let (extra, report) = plan.result_parts();
        self.commit_and_reply(edit, &mut document, Some(report), extra)
            .await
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
            .map(|options| options.resolve(&diagram))
            .transpose()?
            .unwrap_or_else(|| LayoutOptions::for_diagram(&diagram));
        let report: ValidationReportDto = validation_report(&diagram, &options);
        Ok(validation_value(&report))
    }

    async fn layout_diagram_impl(&self, request: LayoutRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let direction = match request.direction.as_deref() {
            None => LayoutDirection::LeftToRight,
            Some(value) => LayoutDirection::from_id(value)
                .ok_or_else(|| format!("unknown layout direction `{value}`"))?,
        };
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("layout_diagram", &document, sync, include);
        let diagram = document.domain()?;
        let options = request
            .options
            .map(|options| options.resolve(&diagram))
            .transpose()?
            .unwrap_or_else(|| LayoutOptions::for_diagram(&diagram));
        check_semantics(&diagram)?;
        let (laid_out, report, changed) = {
            let diagram = diagram.clone();
            blocking(move || run_auto_layout(&diagram, direction, &options)).await?
        };
        document.diagram = DiagramDto::from(&laid_out);
        let mut extra = serde_json::Map::new();
        extra.insert(
            "direction".to_owned(),
            Value::String(direction.id().to_owned()),
        );
        extra.insert("changed".to_owned(), Value::Bool(changed));
        // The compact result carries counts of the layout issues; the issue
        // list is in `validation` (and in the full document result).
        extra.insert(
            "layoutIssueCount".to_owned(),
            Value::from(report.issues.len()),
        );
        if include {
            extra.insert(
                "report".to_owned(),
                serde_json::to_value(report).map_err(|error| error.to_string())?,
            );
        }
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn route_diagram_impl(&self, request: RouteRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("route_diagram", &document, sync, include);
        let mut diagram = document.domain()?;
        let ids: Vec<String> = match request.ids {
            Some(ids) => {
                for id in &ids {
                    if !diagram.relationships.iter().any(|rel| rel.id == *id) {
                        return Err(format!("relationship `{id}` does not exist"));
                    }
                }
                ids
            }
            None => diagram.relationships.iter().map(|r| r.id.clone()).collect(),
        };
        let kept = ids
            .iter()
            .filter(|id| {
                diagram
                    .relationships
                    .iter()
                    .any(|r| &r.id == *id && r.locked)
            })
            .count();
        let options = LayoutOptions::for_diagram(&diagram);
        let diagram = {
            let ids = ids.clone();
            blocking(move || {
                reroute_relationships(&mut diagram, &ids, &options);
                diagram
            })
            .await?
        };
        document.diagram = DiagramDto::from(&diagram);
        let mut extra = serde_json::Map::new();
        extra.insert("requested".to_owned(), Value::from(ids.len()));
        extra.insert("lockedKept".to_owned(), Value::from(kept));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn update_document_impl(&self, request: UpdateDocumentRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("update_document", &document, sync, include);
        let mut diagram = document.domain()?;
        if let Some(title) = request.title {
            diagram.title = title.trim().to_owned();
        }
        if let Some(description) = request.description {
            diagram.description = description;
        }
        MetaPatch {
            subtitle: request.subtitle,
            project: request.project,
            author: request.author,
            organization: request.organization,
            version: request.version,
            status: request.status,
            date: request.date,
            frame: request.frame,
            show_title: request.show_title,
            title_block: request.title_block,
        }
        .apply(&mut diagram.meta);
        let spacing_changed = LayoutPatch {
            reset: request.reset_spacing.unwrap_or(false),
            node_spacing: request.node_spacing,
            node_clearance: request.node_clearance,
            edge_clearance: request.edge_clearance,
        }
        .apply(&mut diagram)?;
        if spacing_changed {
            // New margins invalidate the old routes: route everything again.
            let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
            let options = LayoutOptions::for_diagram(&diagram);
            reroute_relationships(&mut diagram, &ids, &options);
        }
        document.diagram = DiagramDto::from(&diagram);
        self.commit_and_reply(edit, &mut document, None, serde_json::Map::new())
            .await
    }

    async fn apply_palette_impl(&self, request: ApplyPaletteRequest) -> Result<Value, String> {
        let _edit = self.manager.lock_edit().await;
        let provided = parse_diagram(&request.diagram)?;
        let sync = effective_sync(request.sync, provided.is_some());
        let include = request.include_document.unwrap_or(false);
        let mut document = self.manager.load_document(provided).await?;
        let edit = EditContext::new("apply_palette", &document, sync, include);
        let mut diagram = document.domain()?;
        let plan = flexuml_domain::apply_palette(
            &mut diagram,
            &request.palette,
            request.overwrite.unwrap_or(false),
        )?;
        document.diagram = DiagramDto::from(&diagram);
        let assignments: serde_json::Map<String, Value> = plan
            .into_iter()
            .map(|a| (a.element_id, Value::String(a.color)))
            .collect();
        let mut extra = serde_json::Map::new();
        extra.insert("palette".to_owned(), Value::String(request.palette));
        extra.insert("assignments".to_owned(), Value::Object(assignments));
        self.commit_and_reply(edit, &mut document, None, extra)
            .await
    }

    async fn export_diagram_impl(&self, request: ExportRequest) -> Result<Value, String> {
        let format = ExportFormat::from_id(&request.format)
            .ok_or_else(|| format!("unknown export format `{}`", request.format))?;
        let provided = parse_diagram(&request.diagram)?;
        let document = self.manager.load_document(provided).await?;
        let diagram = document.domain()?;
        check_semantics(&diagram)?;
        let options = self.manager.app_settings().export_options(
            document.path.as_deref(),
            flexuml_export::DecorSwitches {
                frame: request.frame,
                title: request.show_title,
                title_block: request.title_block,
            },
        );
        let service = self.manager.service();
        let bytes = match format {
            ExportFormat::Png | ExportFormat::Pdf | ExportFormat::Svg => {
                let (service, diagram, options) =
                    (service.clone(), diagram.clone(), options.clone());
                blocking(move || service.export_bytes_with(&diagram, format, &options))
                    .await?
                    .map_err(|error| error.to_string())?
            }
            ExportFormat::Mermaid | ExportFormat::PlantUml => service
                .export(&diagram, format)
                .map_err(|error| error.to_string())?
                .into_bytes(),
        };
        let mime = match format {
            ExportFormat::Png => "image/png",
            ExportFormat::Pdf => "application/pdf",
            ExportFormat::Svg => "image/svg+xml",
            ExportFormat::Mermaid | ExportFormat::PlantUml => "text/plain",
        };
        let mut value = serde_json::Map::new();
        value.insert("format".to_owned(), json!(format.id()));
        value.insert("mimeType".to_owned(), json!(mime));
        value.insert("byteLength".to_owned(), json!(bytes.len()));
        if let Some((width, height)) = export_dimensions(format, &bytes) {
            value.insert("width".to_owned(), json!(width));
            value.insert("height".to_owned(), json!(height));
        }
        if let Some(path) = &request.path {
            // Compact reply: the content goes to the file, not to the client.
            let saved = service
                .save_export_with(path, &diagram, format, &options)
                .map_err(|error| error.to_string())?;
            value.insert("savedTo".to_owned(), Value::String(saved));
            return Ok(Value::Object(value));
        }
        if bytes.len() > EXPORT_INLINE_LIMIT {
            return Err(format!(
                "the {} export is {} bytes, above the {} byte inline limit: pass `path` to save it to a file instead",
                format.id(),
                bytes.len(),
                EXPORT_INLINE_LIMIT
            ));
        }
        if format.is_binary() {
            value.insert("encoding".to_owned(), json!("base64"));
            value.insert(
                "base64".to_owned(),
                json!(base64::engine::general_purpose::STANDARD.encode(&bytes)),
            );
        } else {
            value.insert("encoding".to_owned(), json!("text"));
            value.insert(
                "text".to_owned(),
                json!(String::from_utf8_lossy(&bytes).into_owned()),
            );
        }
        Ok(Value::Object(value))
    }

    fn resource_list() -> Vec<Resource> {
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
                .with_description("All 23 diagram kinds with allowed elements and relationships.")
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

    fn support_markdown() -> String {
        let mut out = String::from("# FlexUML supported diagram kinds\n\n");
        out.push_str("FlexUML supports 23 diagram kinds: 14 UML 2.5 diagrams plus C4, DAG, DFD, Generic Graph, AI architecture and neural architecture.\n\n");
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
                .enable_prompts()
                .build(),
        )
        .with_server_info(Implementation::new("flexuml", env!("CARGO_PKG_VERSION")))
        .with_instructions(GUIDE)
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, rmcp::ErrorData> {
        Ok(ListPromptsResult::with_all_items(prompts::list()))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, rmcp::ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        prompts::get(&request.name, &arguments)
            .map(Into::into)
            .map_err(|message| rmcp::ErrorData::invalid_params(message, None))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, rmcp::ErrorData> {
        Ok(ListResourcesResult::with_all_items(Self::resource_list()))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, rmcp::ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new("flexuml://examples/{kind}", "example")
                .with_title("FlexUML example by kind")
                .with_description("Complete example diagram for one of the 23 diagram kinds.")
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
            "flexuml://uml-support" => Ok(Self::support_markdown()),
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
            Ok(text) => Ok(ReadResourceResult::new(vec![ResourceContents::text(
                pictures::shorten(&text).into_owned(),
                uri,
            )
            .with_mime_type("text/markdown")])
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
        .with_sse_keep_alive(Some(std::time::Duration::from_secs(15)))
        .with_legacy_session_mode(true)
        .with_allowed_hosts(allowed_hosts)
        .with_allowed_origins(allowed_origins)
        .enforce_origin_validation()
        // Room for one picture of the largest size in a tool call.
        .with_max_request_body_bytes(8 * 1024 * 1024)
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
        .route_layer(middleware::from_fn_with_state(auth_state, require_bearer))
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
        .and_then(bearer_token)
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

/// Extracts the credentials of an `Authorization: Bearer` header. The scheme is
/// case-insensitive (RFC 7235 section 2.1).
fn bearer_token(value: &str) -> Option<&str> {
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token)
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
