# Embedded MCP Server

FlexUML includes a **Model Context Protocol (MCP) server** so that AI agents can read and edit diagrams. The server is part of the desktop application: there is no separate binary or crate to install. When it is enabled, the agent edits the document that is open in the editor, and the canvas updates live.

- **Transport**: Streamable HTTP (JSON responses), bound to the loopback interface only.
- **Endpoint**: `http://127.0.0.1:3927/mcp`
- **Authentication**: bearer token, generated on first run and regeneratable from the app.
- **Scope**: the 18 tools and the resources listed below (4 fixed resources plus the `flexuml://examples/{kind}` template, which `resources/list` expands to 21 example resources, 25 entries in total), plus the built-in guide sent to clients at initialization.

The implementation lives in `crates/flexuml-desktop/src/mcp/`: `mod.rs` (settings, manager, live bridge), `ops.rs` (guardrail-aware helpers), and `server.rs` (tools, resources, HTTP router).

## Starting the Server

The server starts with the application when it is enabled, and it can be turned on or off, moved to another port, or given a new token from the **AI / MCP** panel in the editor. A change to the enabled state, the port or the token restarts the server.

Settings are stored as JSON in the application configuration directory, in a file named `mcp.json` (for the identifier `dev.flexuml.desktop`, for example `~/.config/dev.flexuml.desktop/mcp.json` on Linux):

```json
{
  "enabled": true,
  "port": 3927,
  "token": "9f1c0a6e...64 hexadecimal characters..."
}
```

| Field | Default | Description |
| --- | --- | --- |
| `enabled` | `true` | Starts the MCP server with the application. |
| `port` | `3927` | Loopback port of the endpoint (`0` falls back to the default). |
| `token` | random, 64 hex characters | Bearer token required on every request. Created on first run; an empty value is replaced by a new token. |

On Unix systems `mcp.json` is created with owner-only permissions (`0600`) and is replaced atomically on every save, so the token is not readable by other users.

The token is the only credential: anyone who has it can read and change the open document, so keep `mcp.json` private and regenerate the token if it leaks.

Security note: the MCP tools can read and write any path the user account can access (`open_document`, `save_document` and `export_diagram` accept any path). The bearer token grants that power, so keep it private and regenerate it if it leaks.

## Connecting a Client

Every request must send the header `Authorization: Bearer <token>` and accept both JSON and event streams. Requests without a valid token receive `401 Unauthorized`.

The server accepts only loopback Host names (`127.0.0.1` and `localhost`, with or without the port) and, when an `Origin` header is present, only `http://127.0.0.1:<port>` or `http://localhost:<port>`. Request bodies are limited to 4 MiB.

Example client configuration for a client that supports remote HTTP MCP servers:

```json
{
  "mcpServers": {
    "flexuml": {
      "type": "http",
      "url": "http://127.0.0.1:3927/mcp",
      "headers": {
        "Authorization": "Bearer <token>"
      }
    }
  }
}
```

The **AI / MCP** panel has a **Copy client config** button that copies this JSON with the current endpoint and token filled in, and a **Copy guide** button that copies the agent guide.

Quick check with `curl` (replace the token):

```bash
curl -s http://127.0.0.1:3927/mcp \
  -H "Authorization: Bearer <token>" \
  -H "Accept: application/json, text/event-stream" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"curl","version":"0"}}}'
```

## Live Editing

- The editor keeps the open document in sync with the server through a bridge. Tools that read or change the diagram act on what is on the canvas, and changes made by the agent appear immediately in the editor.
- When the editor is not attached, the server uses its own copy of the last document it saw (cache fallback), so read and write tools keep working.
- Tools that accept `sync` (default `true`) mirror their result in the live editor. Use `sync: false` to work on a document without touching the canvas.
- If an editor is attached but does not confirm the update in time, the tool still succeeds and updates the server copy, but the result carries `editorSynced: false` and a `syncWarning` message. Check these fields and re-read with `get_document` if the canvas may be stale.
- Files changed on disk by another program are picked up by the editor, which offers to reload them.

## Tools

All tools return structured JSON. Errors are returned as tool errors with an explanation and a suggested fix. Unknown tool names return a JSON-RPC error.

Input schemas use a conservative subset of JSON Schema draft-07 so that strict clients (VS Code, Cursor, OpenAI-style function calling and similar) accept every tool: each schema is self-contained (no `$schema`, `$ref` or `$defs`), optional fields are simply absent from `required` (there are no `null` type unions), and numeric formats are omitted. Tools do not declare an output schema; results are returned as structured content only.

| Tool | Description |
| --- | --- |
| `get_catalog` | Return the FlexUML catalog: 21 diagram kinds with allowed element and relationship kinds |
| `get_example` | Return a complete example diagram of the requested kind as Markdown and JSON |
| `get_document` | Read the document currently open in the live FlexUML editor, with validation and layout report |
| `create_diagram` | Create a new empty diagram of the requested kind and load it in the live editor |
| `import_mermaid` | Import Mermaid (flowchart, sequence, class, state, C4) or Markdown with mermaid blocks as FlexUML Markdown; with `open` the first result is loaded in the live editor |
| `open_document` | Open a FlexUML Markdown file from disk and load it in the live editor |
| `save_document` | Save the current or supplied diagram to a FlexUML Markdown file |
| `apply_markdown` | Parse and apply a full FlexUML Markdown document to the live editor |
| `add_element` | Describe semantics only (kind, name, parent): omit x/y, width and height and FlexUML places and sizes the element. Explicit positions that violate layout guardrails are rejected unless override is true |
| `update_element` | Update an element by id (name, stereotype, attributes, methods, props, parent). Geometry changes to locked elements or guardrail violations require override:true; a move or resize re-routes the attached relationships |
| `remove_element` | Remove an element by id together with its relationships |
| `add_relationship` | Add a relationship between two elements with optional label, multiplicities, order, waypoints and props. Omit waypoints: FlexUML routes the arrow automatically |
| `update_relationship` | Update a relationship by id, including endpoints, label, order, waypoints and props |
| `remove_relationship` | Remove a relationship by id |
| `apply_batch` | Apply many semantic changes (add/update/remove elements and relationships) in one atomic call. See [Batch operations](#batch-operations) |
| `validate_diagram` | Validate semantic rules and layout guardrails; returns errors, warnings and isolated elements |
| `layout_diagram` | Run the deterministic auto-layout (respects locked elements) and mirror the result in the live editor |
| `export_diagram` | Export the diagram to Mermaid, PlantUML, SVG or PNG; optionally save it to a file |

Common parameters:

- `add_element`: `kind` (required), `id`, `name`, `x`, `y`, `width`, `height`, `stereotype`, `attributes`, `methods`, `color`, `parent`, `locked`, `props`, `override`.
- `update_element`: `id` (required), any of the element fields, and `override`. An empty `stereotype`, `color` or `parent` clears the field; a provided `props` replaces the whole map.
- `remove_element`: `id` (required); `override: true` is needed to delete a locked element.
- `add_relationship`: `kind`, `from`, `to` (required), `id`, `label`, `source_multiplicity`, `target_multiplicity`, `stereotype`, `order`, `waypoints` (list of `{x, y}`), `props`. Omitting `waypoints` auto-routes the relationship around elements and other relationships.
- `update_relationship`: `id` (required) and any relationship field. A provided `waypoints` list replaces the route; `[]` returns to automatic routing.
- `layout_diagram`: `direction` (`left-to-right`, the default, or `top-to-bottom`) and optional `options` with `nodeNode`, `nodeEdge`, `edgeEdge` and `includeIsolated`.
- `validate_diagram`: optional `options` with the same margin fields.
- `export_diagram`: `format` (`mermaid`, `plantuml`, `svg` or `png`) and optional `path`.
- `create_diagram`: `kind` (required), `title`, `description`, `sync`.
- `import_mermaid`: `source` (required; Mermaid text, or Markdown containing ```` ```mermaid ```` blocks), `open`. See [mermaid-import.md](mermaid-import.md) for the supported syntax.
- `open_document` / `save_document`: `path` (absolute path), `sync`; `save_document` uses the current path when `path` is omitted.
- `get_example`: `kind` (required).
- `apply_batch`: `operations` (required, ordered), optional `diagram`, `sync`, and `override`. See below.

## Semantic-Only Mode

Describe semantics only: elements, names and relationships. Omit coordinates, sizes and waypoints; FlexUML places, sizes and routes them.

- `add_element` without `x`/`y` is placed in a free spot next to the existing diagram. Without `width`/`height` the catalog default size is used.
- `add_relationship` and `update_relationship` without `waypoints` leave the route automatic. Waypoints are only needed to pin a route by hand.
- Self-connections are still checked against the guardrails, because an automatic route cannot describe them.

Use `apply_batch` for many changes.

## Batch operations

`apply_batch` applies an ordered list of operations to one copy of the open document and commits the result once (one editor sync). Later operations may reference ids created earlier in the same batch.

Each operation is an object with `op` plus the same fields as the matching single tool. Fields that do not apply to the chosen `op` are ignored.

| `op` | Fields |
| --- | --- |
| `add_element` | `kind` (required), `id`, `name`, `x`, `y`, `width`, `height`, `stereotype`, `attributes`, `methods`, `color`, `parent`, `locked`, `props` |
| `update_element` | `id` (required), and any element field above except `kind` |
| `remove_element` | `id` (required) |
| `add_relationship` | `kind`, `from`, `to` (required), `id`, `label`, `source_multiplicity`, `target_multiplicity`, `stereotype`, `order`, `waypoints`, `props` |
| `update_relationship` | `id` (required), and any relationship field above except `kind`, `from` and `to` (which may be provided to change endpoints) |
| `remove_relationship` | `id` (required) |

Every operation also accepts `override`. A batch-level `override: true` applies it to every operation and lets the batch commit despite remaining layout issues.

Rules:

- Operations run in order. If any operation fails, a semantic check fails, or a layout issue remains after FlexUML's automatic layout, the whole batch is rejected and the document is left unchanged. The error names the failing operation index, for example `operation 1 (add_relationship) failed: ...`.
- When the batch leaves guardrail issues among the items it touched, FlexUML re-runs the automatic layout (locked elements stay put) before deciding. Items with explicit coordinates can move in that case.
- The success result includes `applied` (counts), `createdIds` (`elements` and `relationships`), `validation` and the usual `path`, `markdown` and `diagram` fields.

Example:

```json
{
  "sync": true,
  "operations": [
    {"op": "add_element", "kind": "class", "id": "customer", "name": "Customer"},
    {"op": "add_element", "kind": "class", "id": "order", "name": "Order"},
    {"op": "add_relationship", "kind": "association", "from": "customer", "to": "order", "label": "places", "sourceMultiplicity": "1", "targetMultiplicity": "0..*"}
  ]
}
```

Note that the JSON uses the camelCase field names the tools expect.

## Layout Guardrails for Agents

Agents should follow the same rules as the editor (see [uml-support.md](uml-support.md) for the exempt layers):

- Default margins are 24 units between nodes, 16 units between a node and an unrelated edge, and 12 units between parallel edges. Edges may not pass through unrelated elements. Crossings are reported as `edge_crossing` warnings and do not block edits or `--strict` checks unless `countCrossingsAsErrors` is set.
- Relationships are auto-routed. `add_relationship` without `waypoints` picks a route that avoids elements and other edges. Moving or resizing an element re-routes its relationships; `override: true` keeps the current routes. Explicit `waypoints` are used as given when the relationship is created.
- Background layers (`system_boundary`, `architecture_boundary`, `partition`, `fragment`, `timing_lifeline`, `graph_group`), elements with a `parent`, and `port` elements are exempt from the node spacing checks.
- Omit `x` and `y` on `add_element` to let FlexUML place the element in a free spot. Explicit positions that break the guardrails are rejected unless you pass `override: true`.
- Elements with `locked: true` cannot be moved, resized, reparented or deleted unless you pass `override: true`. Auto-layout never moves locked elements.
- The recommended workflow is: inspect with `get_document`, describe the change semantically with the element and relationship tools (or `apply_batch` for many changes), run `layout_diagram` when the diagram has grown, and check `validate_diagram` before exporting.

## Resources

| Resource | Content |
| --- | --- |
| `flexuml://guide` | Workflow, layout guardrails, diagram kinds and conventions for AI agents |
| `flexuml://markdown-format` | The FlexUML Markdown format with a complete example |
| `flexuml://uml-support` | Compact reference of the 21 diagram kinds and their elements and relationships |
| `flexuml://document` | The Markdown of the document currently open in the editor |
| `flexuml://examples/{kind}` | Built-in example for a diagram kind (template, `kind` is a diagram id such as `class` or `c4-context`) |

The fixed resources are the first four rows. `resources/list` returns them together with one entry per diagram kind (21), so 25 resources in total; `flexuml://examples/{kind}` is the template that resolves each of those examples.

The guide is also sent to the client at initialization as the server instructions.

## Related Documentation

- [Markdown format](markdown-format.md): the file format read and written by the tools.
- [UML support](uml-support.md): the 21 diagram types, their elements and relationships, and export notes.
- [Architecture](architecture.md): where the MCP adapter sits in the hexagonal design.
