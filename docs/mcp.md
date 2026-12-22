# Embedded MCP Server

FlexUML includes a **Model Context Protocol (MCP) server** so that AI agents can read and edit diagrams. The server is part of the desktop application: there is no separate binary or crate to install. When it is enabled, the agent edits the document that is open in the editor, and the canvas updates live.

- **Transport**: Streamable HTTP (JSON responses), bound to the loopback interface only.
- **Endpoint**: `http://127.0.0.1:3927/mcp`
- **Authentication**: bearer token, generated on first run and regeneratable from the app.
- **Scope**: the 28 tools, the 3 prompts and the resources listed below (4 fixed resources plus the `flexuml://examples/{kind}` template, which `resources/list` expands to 23 example resources, 27 entries in total), plus the built-in guide sent to clients at initialization.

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
| `token` | random, 64 hex characters | Bearer token required on every request. Created on first run. An empty value is replaced by a new token. |

On Unix systems `mcp.json` is created with owner-only permissions (`0600`) and is replaced atomically on every save, so the token is not readable by other users.

The token is the only credential: anyone who has it can read and change the open document, so keep `mcp.json` private and regenerate the token if it leaks.

Security note: the MCP tools can read and write any path the user account can access (`open_document`, `save_document` and `export_diagram` accept any path). The bearer token grants that power, so keep it private and regenerate it if it leaks.

## Connecting a Client

Every request to `/mcp` must send the header `Authorization: Bearer <token>` (the scheme name is case-insensitive) and accept both JSON and event streams. Requests without a valid token receive `401 Unauthorized` with a JSON error body. Every other path (including `/.well-known/*`) answers a plain `404`, so clients do not mistake the server for an OAuth-protected one.

Always use `127.0.0.1` in the URL, not `localhost`: the server binds IPv4 loopback only, and `localhost` may resolve to `::1` first on some systems.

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

### VS Code

Create `.vscode/mcp.json` in the workspace (the top-level key is `servers`):

```json
{
  "servers": {
    "flexuml": {
      "type": "http",
      "url": "http://127.0.0.1:3927/mcp",
      "headers": { "Authorization": "Bearer <token>" }
    }
  }
}
```

### Cursor

Add the server to `.cursor/mcp.json` (project) or `~/.cursor/mcp.json` (global):

```json
{
  "mcpServers": {
    "flexuml": {
      "url": "http://127.0.0.1:3927/mcp",
      "headers": { "Authorization": "Bearer <token>" }
    }
  }
}
```

Client configuration formats change between releases. If a snippet above is rejected, check the client's current MCP documentation. The server itself only needs a Streamable HTTP client that can send a custom `Authorization` header.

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
- When the editor is not attached, the server uses its own copy of the last document it saw (cache fallback), so read and write tools keep working. When an editor is attached but does not answer in time, tools fail with an error instead of editing a possibly stale copy. Retry. The editor sends a heartbeat every 5 seconds while the window is alive, also on the welcome screen (there `create_diagram`, `open_document`, `import_mermaid` with `open` and `apply_markdown` open the document in the editor), so a reloaded or crashed webview counts as detached after about 20 seconds.
- Mutating tool calls are serialized on the server, so concurrent calls do not overwrite each other's changes.
- Tools that accept `sync` mirror their result in the live editor. The default is `true`, except when the call supplies its own `diagram`: that diagram is treated as a scratch copy and `sync` defaults to `false`, so the canvas is not overwritten. Pass `sync: true` explicitly to push a supplied diagram to the editor.
- Every tool carries MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`). `get_catalog`, `get_example`, `get_document`, `list_elements`, `list_relationships` and `validate_diagram` are read-only.
- Every mutating result carries `synced`: `true` when the editor confirmed the update, otherwise `false` with a `syncReason` (`sync: false`, a scratch `diagram`, no editor attached, or no confirmation in time).
- If an editor is attached but does not confirm the update in time, the tool still succeeds and updates the server copy, but the result carries `editorSynced: false` and a `syncWarning` message. Check these fields and re-read with `get_document` if the canvas may be stale.
- Files changed on disk by another program are picked up by the editor, which offers to reload them.

## Compact results

Mutating tools (`create_diagram`, `open_document`, `save_document`, `apply_markdown`, `add_element`, `update_element`, `remove_element`, `add_relationship`, `update_relationship`, `remove_relationship`, `apply_batch`, `layout_diagram`, `route_diagram`, `apply_palette`, `update_document`, `undo`, `redo`) return a compact result by default, so large diagrams stay under agent tool-result limits:

```json
{
  "ok": true,
  "changed": true,
  "path": null,
  "counts": {"elements": 74, "relationships": 91},
  "applied": {"operations": 3, "elementsAdded": 1, "relationshipsAdded": 2},
  "createdIds": {"elements": ["api"], "relationships": ["r91", "r92"]},
  "validation": {
    "semanticValid": true, "errorCount": 0, "warningCount": 4, "isolatedCount": 0,
    "byKind": {"edge_crossing": 4}, "errors": [], "issues": [], "truncated": false
  },
  "documentIncluded": false,
  "synced": true
}
```

- `includeDocument: true` returns the full `markdown`, `diagram` and the full validation report instead. `get_document` always returns the full document. `get_document` with `summary: true` returns only title, kind, `counts` and the validation summary.
- `validation.issues` lists the first 10 warnings (crossings last) and `validation.errors` the first 10 errors. `truncated` tells when more exist. Call `validate_diagram` for the complete list.
- `preview_batch` is compact too (validation summary). `includeDocument: true` gives the full validation report.
- `layout_diagram` returns `layoutIssueCount`. The full `report` comes only with `includeDocument: true`.
- `validate_diagram` and the full validation report list each layout issue once, in `layoutIssues` (the former duplicate `warnings` list is removed), plus `counts` (`errors`, `warnings`, `isolated`, and `byKind` for crossings, overlaps, isolated elements and so on).

## Tools

All tools return structured JSON. Errors are returned as tool errors with an explanation and a suggested fix. Unknown tool names return a JSON-RPC error.

Input schemas use a conservative subset of JSON Schema draft-07 so that strict clients (VS Code, Cursor, OpenAI-style function calling and similar) accept every tool: each schema is self-contained (no `$schema`, `$ref` or `$defs`), optional fields are simply absent from `required` (there are no `null` type unions), and numeric formats are omitted. Tools do not declare an output schema. Results are returned as structured content only.

| Tool | Description |
| --- | --- |
| `get_catalog` | Return the FlexUML catalog: 23 diagram kinds with allowed element and relationship kinds |
| `get_example` | Return a complete example diagram of the requested kind as Markdown and JSON |
| `get_document` | Read the document currently open in the live FlexUML editor, with validation and layout report |
| `list_elements` | Search the elements of the open document. Read-only. Optional filters: `kind`, `name` (case-insensitive substring), `parent` (container id), `stereotype`. `limit` (default 200, maximum 1000). `geometry: true` adds `x`, `y`, `width`, `height` and `locked` to every row. Returns compact rows `{id, kind, name, parent, stereotype}` with `count`, `returned` and `truncated` |
| `list_relationships` | Search the relationships of the open document. Read-only. Optional filters: `kind`, `label` (case-insensitive substring), `from`, `to`. `limit`. `geometry: true` adds `points` (the full routed polyline, anchors included), `locked`, `sourceSide` and `targetSide`. Returns rows `{id, kind, label, from, to, stereotype}` with `count`, `returned` and `truncated` |
| `create_diagram` | Create a new empty diagram of the requested kind and load it in the live editor |
| `import_mermaid` | Import Mermaid (flowchart, sequence, class, state, C4) or Markdown with mermaid blocks as FlexUML Markdown. With `open` the first result is loaded in the live editor |
| `open_document` | Open a FlexUML Markdown file from disk and load it in the live editor |
| `save_document` | Save the current or supplied diagram to a FlexUML Markdown file |
| `apply_markdown` | Parse and apply a full FlexUML Markdown document to the live editor |
| `add_element` | Describe semantics only (kind, name, parent): omit x/y, width and height and FlexUML places and sizes the element. Explicit positions that violate layout guardrails are rejected unless override is true |
| `update_element` | Update an element by id (name, stereotype, attributes, methods, props, parent). Geometry changes to locked elements or guardrail violations require override:true. A move or resize always re-routes the attached relationships, also with override:true |
| `remove_element` | Remove an element by id together with its relationships |
| `add_relationship` | Add a relationship between two elements with optional label, multiplicities, order, waypoints and props. Omit waypoints: FlexUML routes the arrow automatically |
| `update_relationship` | Update a relationship by id, including endpoints, label, order, waypoints and props |
| `remove_relationship` | Remove a relationship by id |
| `apply_batch` | Apply many semantic changes (add/update/remove elements and relationships) in one atomic call. See [Batch operations](#batch-operations) |
| `validate_diagram` | Validate semantic rules and layout guardrails. Returns errors, layout issues (each listed once) with aggregate counts, and isolated elements |
| `layout_diagram` | Run the deterministic auto-layout (respects locked elements) and mirror the result in the live editor |
| `route_diagram` | Re-route the arrows without moving any element: all of them, or only the relationship `ids`. Locked routes are kept. Returns `requested` and `lockedKept`. Undoable |
| `export_diagram` | Export the diagram to Mermaid, PlantUML, SVG, PNG or PDF. With `path` the file is written and the reply is compact. Without it the content is returned inline (max 32 KB) |
| `update_document` | Set title, subtitle, project, author, organization, version, status, date, the `frame`/`showTitle`/`titleBlock` switches, the layout spacing (`nodeSpacing`/`nodeClearance`/`edgeClearance`) and the Markdown description without re-sending the diagram. Partial update. An empty string clears a field |
| `render_diagram` | Render the open (or supplied) diagram to a PNG image (default) or SVG text, bounded in size. Read-only |
| `preview_batch` | Dry run of `apply_batch`: same input, applied to a copy and not committed. Read-only |
| `diff_document` | Compact change list against the last saved version on disk or a history snapshot. Read-only |
| `apply_palette` | Assign a named color palette (`get_catalog` lists `palettes`) to the top-level containers, and packages nested in other elements get a lighter or darker shade of their parent's colour. Colors already set are kept unless `overwrite` |
| `undo` | Undo the last edit made through MCP tools |
| `redo` | Reapply the edit reverted by the last `undo` |

Common parameters:

- `add_element`: `kind` (required), `id`, `name`, `text`, `isAbstract`, `x`, `y`, `width`, `height`, `stereotype`, `attributes`, `methods`, `color`, `parent`, `locked`, `props`, `override`.
- `update_element`: `id` (required), any of the element fields, `fitToContent` (containers only: resize the container to its children, inner routes and labels plus padding and title band, keeping the children in place and re-routing its arrows, a locked container needs `override`), and `override`. An empty `stereotype`, `color` or `parent` clears the field. A provided `props` replaces the whole map.
- `remove_element`: `id` (required). `override: true` is needed to delete a locked element.
- `add_relationship`: `kind`, `from`, `to` (required), `id`, `label`, `source_multiplicity`, `target_multiplicity`, `stereotype`, `order`, `waypoints` (list of `{x, y}`), `color` (hex), `lineWeight` (`thin`, `normal` or `bold`, automatic when omitted: thin inside one top-level container, normal across containers), `locked`, `sourceSide`, `targetSide` (`top`, `right`, `bottom`, `left`, the side the arrow leaves from / arrives at, automatic when omitted), `props`. Omitting `waypoints` auto-routes the relationship around elements and other relationships.
- `update_relationship`: `id` (required) and any relationship field. A provided `waypoints` list replaces the route. `[]` returns to automatic routing. An empty `color` clears the line colour (back to inheriting the source element's colour). An empty `lineWeight`, `sourceSide` or `targetSide` returns to automatic. Setting a side re-routes the arrow with it. `locked: true` freezes the route (it needs an existing route: let FlexUML route the arrow, then lock it, a batch cannot lock an arrow it has not routed yet). Changing the endpoints, `waypoints` or sides of a locked relationship needs `override: true`, like moving a locked element. `locked: false` unlocks it.
- `apply_palette`: `palette` (required: `default`, `pastel`, `vivid` or `colorblind`), `overwrite` (default `false`), `diagram`, `sync`, `includeDocument`. Returns `assignments` as `{elementId: color}`.
- `layout_diagram`: `direction` (`left-to-right`, the default, or `top-to-bottom`) and optional `options` with `nodeNode`, `nodeEdge`, `edgeEdge` and `includeIsolated`. Margins not given in `options` come from the document.
- `validate_diagram`: optional `options` with the same margin fields.
- `export_diagram`: `format` (`mermaid`, `plantuml`, `svg`, `png` or `pdf`) and optional `path`. PDF is a vector file with embedded fonts and selectable text. With `path` the reply is compact: `savedTo`, `format`, `mimeType`, `byteLength` and, for SVG/PNG, `width` and `height` (no content). Without `path` the content is inline (`text`, or `base64` for PNG). An export over 32 KB is refused with a hint to pass `path`.
- `create_diagram`: `kind` (required), `title`, `description`, `subtitle`, `project`, `author`, `organization`, `version`, `status`, `date`, `frame`, `showTitle`, `titleBlock`, `nodeSpacing`, `nodeClearance`, `edgeClearance`, `sync`.
  A new diagram never inherits the file path of the previous document: it has no path until you pass one to `save_document` or save it from the editor.
- Generated ids are one above the highest number already used with the same prefix (`class-1`, `class-2`, `class-4` makes the next `class-5`), so gaps left by removed elements are not refilled (removing the highest-numbered element does free its number).
- `note` elements: `name` is the identifier and `text` is the visible multi-line body (word-wrapped, at most 280 units wide). Without `width`/`height` the note is sized from the text. With an empty `text` the name is shown.
- `update_document`: any of `title`, `subtitle`, `project`, `author`, `organization`, `version`, `status`, `date`, `frame`, `showTitle`, `titleBlock`, `nodeSpacing`, `nodeClearance`, `edgeClearance`, `resetSpacing`, `description` (Markdown body), plus `diagram`, `sync`, `includeDocument`. Only the fields you pass change. An empty string clears a text field. It goes through the edit lock and the undo history.
- `get_document`: optional `summary: true` returns counts and the validation summary only (use it for large documents).
- `import_mermaid`: `source` (required, Mermaid text, or Markdown containing ```` ```mermaid ```` blocks), `open`. See [mermaid-import.md](mermaid-import.md) for the supported syntax.
- `open_document` / `save_document`: `path` (absolute path), `sync`. `save_document` uses the current path when `path` is omitted.
- `get_example`: `kind` (required).
- `apply_batch`: `operations` (required, ordered), optional `diagram`, `sync`, and `override`. See below.
- `render_diagram`: optional `format` (`png`, the default, or `svg`), `scale` (0.25 to 4, default 1), `maxDimension` (128 to 4096 pixels, default 2048) and `diagram`. See [Rendering, preview and history](#rendering-preview-and-history).
- `preview_batch`: the same fields as `apply_batch` (`sync` is ignored).
- `diff_document`: optional `snapshotId`.
- `undo` / `redo`: no parameters.

## Semantic-Only Mode

Describe semantics only: elements, names and relationships. Omit coordinates, sizes and waypoints. FlexUML places, sizes and routes them.

- `add_element` without `x`/`y` is placed in a free spot next to the existing diagram. Without `width`/`height` the catalog default size is used.
- `add_relationship` and `update_relationship` without `waypoints` leave the route automatic. Waypoints are only needed to pin a route by hand.
- Self-connections are still checked against the guardrails, because an automatic route cannot describe them.

Use `apply_batch` for many changes.

## Batch operations

`apply_batch` applies an ordered list of operations to one copy of the open document and commits the result once (one editor sync). Later operations may reference ids created earlier in the same batch.

Each operation is an object with `op` plus the same fields as the matching single tool. Fields of another `op` are ignored. A field that no operation knows, such as a typo, is rejected with an error.

| `op` | Fields |
| --- | --- |
| `add_element` | `kind` (required), `id`, `name`, `text`, `isAbstract`, `x`, `y`, `width`, `height`, `stereotype`, `attributes`, `methods`, `color`, `parent`, `locked`, `props` |
| `update_element` | `id` (required), `fitToContent`, and any element field above except `kind` |
| `remove_element` | `id` (required) |
| `add_relationship` | `kind`, `from`, `to` (required), `id`, `label`, `source_multiplicity`, `target_multiplicity`, `stereotype`, `order`, `waypoints`, `color`, `lineWeight`, `locked`, `sourceSide`, `targetSide`, `props` |
| `update_relationship` | `id` (required), and any relationship field above except `kind`, `from` and `to` (which may be provided to change endpoints) |
| `remove_relationship` | `id` (required) |

Every operation also accepts `override`. A batch-level `override: true` applies it to every operation and lets the batch commit despite remaining layout issues.

Rules:

- Operations run in order. If any operation fails, a semantic check fails, or a layout issue remains after FlexUML's automatic layout, the whole batch is rejected and the document is left unchanged. The error names the failing operation index, for example `operation 1 (add_relationship) failed: ...`.
- When the batch leaves guardrail issues among the items it touched, FlexUML re-runs the automatic layout (locked elements stay put) before deciding. Items with explicit coordinates can move in that case.
- Layout checks run after FlexUML has placed, sized and routed everything. Layout issues (overlap, too close, near node, edge overlap, crossing...) on elements added without coordinates or relationships added without waypoints never reject the batch: they come back as `layoutWarnings` (`count`, `byKind`, `examples`, `hint`) and `layout_diagram` resolves them. Semantic errors always reject, and so do layout issues that involve only explicit coordinates or waypoints, unless `override: true` is passed (`override` keeps its meaning for explicit geometry).
- The success result is compact: `applied` (counts), `createdIds`, `updatedIds`, `removedIds`, `counts`, a `validation` summary and `synced`. See Compact results below. Add `includeDocument: true` for the full document.
- Elements that the batch moves or resizes get their attached relationships re-routed once, after all operations. So do relationships whose `sourceSide` or `targetSide` changes, unless they are locked. This happens also with `override: true` (override only waives guardrail rejections). Relationships that the batch gives explicit `waypoints` keep them.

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

## Naming and modelling

- An element's name is only its identifier (for example `OrderService`). Put
  file paths, modules and short details in the element's `attributes`
  compartment (components and classes support it), for example
  `{file = src/orders/service.py}`, or in `props`. Put behaviour remarks in a
  connected note.
- Model one concept per element: do not merge several classes or errors into
  one box. Relate them with generalization, realization or dependency.
- Keep relationship labels short verbs.

## Pictures

Every diagram kind has the `image` element. A picture is stored in the document, and only in the document: FlexUML never reads a path or a URL.

- To add a picture, set `props.image` of an `image` element (or of an `nn_tensor`) to a base64 data URI, for example `data:image/png;base64,...`. Use `add_element`, `update_element` or a batch. FlexUML moves the data into the document's pictures and keeps an id such as `img1` in the prop.
- Accepted: PNG, JPEG, WebP, GIF and SVG, at most 4 MB each and 24 MB for all pictures of a document. Other props: `fit` (`contain`, `cover`, `stretch`), `opacity` (0 to 1) and `alt`.
- Replies never carry the picture data. Every data URI is shortened, for example `data:image/png;base64,... (123 KB)`. Send the document back with the shortened text unchanged: FlexUML keeps the stored picture of that id.
- The block library is not an MCP tool. Build the same fragment with `add_element`, `add_relationship` or `apply_batch`.

## Export decorations

`export_diagram` and `render_diagram` (SVG, PNG and PDF) draw a UML 2.5 frame with
its name tag, a centred title and a title block. They follow the diagram front
matter (see `markdown-format.md`). Each call can hide them with the optional
booleans `frame`, `showTitle` and `titleBlock` (set to `false`). The title
block falls back to the profile saved in the app settings for author,
organization and project, and shows the document file name and its date.

## Layout spacing

The margins of a document (`nodeSpacing` between nodes, `nodeClearance` between a route and an unrelated node, `edgeClearance` between parallel routes, defaults 24, 24, 16, each between 4 and 200) are stored in its front matter, so the editor, the CLI and CI checks use the same values. Every MCP tool (guardrails of `add_element`/`update_element`/..., batch routing, `layout_diagram`, `validate_diagram`) uses the document margins. Set them with `update_document` (or `create_diagram`). Changing them re-routes every relationship, and `resetSpacing: true` goes back to the defaults. Explicit `options` on `layout_diagram` and `validate_diagram` override them for one call.

## Layout Guardrails for Agents

Agents should follow the same rules as the editor (see [uml-support.md](uml-support.md) for the exempt layers):

- Default margins are 24 units between nodes, 24 units between a node and an unrelated edge, and 16 units between parallel edges. Edges may not pass through unrelated elements. Crossings are reported as `edge_crossing` warnings and do not block edits or `--strict` checks unless `countCrossingsAsErrors` is set.
- Relationships are auto-routed. `add_relationship` without `waypoints` picks a route that avoids elements and other edges. Moving or resizing an element always re-routes its relationships (once at the end of a batch). `override: true` only waives guardrail rejections. Relationships with explicit `waypoints` in the same batch keep them. Explicit `waypoints` are used as given when the relationship is created, but the app may recompute the stored waypoints of an unlocked relationship later (moves, spacing changes, `layout_diagram`). Only a relationship with `locked: true` keeps its route. Locked routes still act as obstacles for the other routes, follow their elements when both ends move together (only the end waypoint follows when one end moves) and are still reported by the checker. A side that cannot be honoured falls back to automatic ports and is reported as `edge_side_ignored`.
- Background layers (`system_boundary`, `architecture_boundary`, `partition`, `fragment`, `timing_lifeline`, `graph_group`), elements with a `parent`, and `port` elements are exempt from the node spacing checks.
- Omit `x` and `y` on `add_element` to let FlexUML place the element in a free spot. Explicit positions that break the guardrails are rejected unless you pass `override: true`.
- Elements with `locked: true` cannot be moved, resized, reparented or deleted unless you pass `override: true`. Auto-layout never moves locked elements.
- The recommended workflow is: inspect with `get_document`, describe the change semantically with the element and relationship tools (or `apply_batch` for many changes), run `layout_diagram` when the diagram has grown, and check `validate_diagram` before exporting.

### Layout issue kinds

Each issue in `layoutIssues` and `byKind` has one of these kinds. The distances and the full meaning of each kind are in [markdown-format.md](markdown-format.md#layout-issue-kinds).

- Blocking: `node_overlap`, `node_too_close`, `edge_through_node`, `edge_near_node`, `edge_along_border`, `edge_overlap`, `edge_too_close`, `edge_end_detached`, `isolated_element`, `text_truncated`, `label_overlap`, `label_over_node`, `label_over_own_endpoint`, `label_over_title`, `container_too_small`.
- Warnings: `edge_crossing` (blocking only when `countCrossingsAsErrors` is set), `edge_short_stub`, `edge_jog`, `edge_side_ignored`, `edge_reenters_container`, `edge_along_band`, `edge_over_text`, `label_over_border`, `container_too_loose`.

## Resources

| Resource | Content |
| --- | --- |
| `flexuml://guide` | Workflow, layout guardrails, diagram kinds and conventions for AI agents |
| `flexuml://markdown-format` | The FlexUML Markdown format with a complete example |
| `flexuml://uml-support` | Compact reference of the 23 diagram kinds and their elements and relationships |
| `flexuml://document` | The Markdown of the document currently open in the editor |
| `flexuml://examples/{kind}` | Built-in example for a diagram kind (template, `kind` is a diagram id such as `class` or `c4-context`) |

The fixed resources are the first four rows. `resources/list` returns them together with one entry per diagram kind (23), so 27 resources in total. `flexuml://examples/{kind}` is the template that resolves each of those examples.

The guide is also sent to the client at initialization as the server instructions.

## Rendering, preview and history

**`render_diagram`** returns the diagram as MCP content. PNG is an `image` block (base64, `image/png`) followed by a text block with `width`, `height`, `scale` and `byteLength`. SVG is returned as a text block (the SVG source) plus the same kind of metadata block. Output is bounded: the scale is capped at 4, the scale is lowered automatically so neither side exceeds `maxDimension` (at most 4096 pixels), a PNG over 8 MiB and an SVG over 2 MiB are rejected with a hint. Use `export_diagram` with a `path` for larger files. The tool never changes the document.

**`preview_batch`** runs the same code as `apply_batch` on a copy of the document and stops before the commit: nothing is written to the editor, the cache or the history. The result has `preview: true`, `committed: false`, `applied`, `createdIds`, the resulting `validation` report and `changes`, a compact change list:

```json
{
  "changed": true,
  "summary": {"elementsAdded": 1, "elementsMoved": 2, "relationshipsAdded": 1, "...": 0},
  "elements": {"added": ["beta"], "removed": [], "updated": [{"id": "alpha", "fields": ["name"]}],
               "moved": [{"id": "gamma", "from": {"x": 0, "y": 0}, "to": {"x": 120, "y": 0}}]},
  "relationships": {"added": ["assoc-1"], "removed": [], "updated": [], "rerouted": []},
  "truncated": false
}
```

Each list is capped at 100 entries (`truncated` tells). The `summary` counts are always complete. A batch that would fail returns the same error as `apply_batch`.

**`diff_document`** returns the same change list between a baseline and the open document. Changes to the title block fields, the export switches and the layout spacing are listed under `diagram`. The baseline is the last saved version on disk (the document needs a path) or, with `snapshotId`, the document as it was before an MCP edit. The result also has `baseline` and `availableSnapshots` (`{id, label}`, newest first).

**Style keys.** Elements and relationships take style keys in `props` (`fill`, `stroke`, `stroke_style`, `shadow`, `radius`, `text_color`, `shape`, and for relationships `arrow_start`, `arrow_end`, `stroke_width`). Values are strings. An invalid value is ignored when drawing and reported in `designWarnings`. The full list is in [uml-support.md](uml-support.md#styles). A provided `props` replaces the whole map, so send every key that should stay.

**Colours and abstraction.** `color` is a hex string on elements and relationships (invalid values are rejected, an empty string clears it on update). Inheritance is applied at render time and never written to the file: an element without a colour uses the colour of its nearest container (`parent`) that has one, and a relationship without a colour uses the colour of its source element. `apply_palette` colours the top-level containers (or the top-level elements when there are no containers) in document order and skips colours the user set unless `overwrite` is true. Abstraction follows UML 2.5: interfaces are rectangles with the keyword «interface» (element kind `interface`, available in class, component, package and C4 code diagrams), abstract classifiers have an italic name (kind `abstract_class`, stereotype `abstract`, or the boolean `isAbstract` on `add_element`, `update_element` and batch operations, the older props `abstract` / `isAbstract` = "true" are still accepted and converted to the field). Realization is a dashed line with a hollow triangle, dependency and usage a dashed line with an open arrow.

**`undo` / `redo`** use a server-side history:

- Every successful MCP edit that changes the document (`add_element`, `update_element`, `remove_element`, `add_relationship`, `update_relationship`, `remove_relationship`, `apply_batch`, `layout_diagram`, `route_diagram`, `apply_palette`, `update_document`, `apply_markdown`) stores the document as it was before the edit. The history keeps the last 50 edits, in memory only.
- `undo` restores the previous document through the same commit path as every other edit, under the same edit lock, so the editor is updated and a concurrent edit cannot interleave. `redo` reapplies it. A new edit drops the redo branch. The saved file path is kept.
- The history only covers changes made through MCP tools. Edits made on the canvas are not recorded, and an undo restores the document as the MCP tool saw it, which includes earlier canvas edits but not later ones. Scratch edits (a supplied `diagram` without `sync: true`) are not recorded. The history is cleared when the open document is replaced as a whole (`create_diagram`, `open_document`, `import_mermaid` with `open`) or when the document open in the editor is no longer the one that was edited.
- Why server-side: the editor has its own undo stack (Ctrl+Z also reverts an MCP edit), but it is not reachable through the bridge, and the bridge only has `get_document` and `apply_document`. The server history keeps the agent loop self-contained.
- Annotations: `undo` and `redo` are not read-only and are marked non-destructive, because each one is reversed by the other until a new edit is made.

## Prompts

The server advertises the `prompts` capability. Prompts are instruction templates a client can offer to the user or insert into a conversation. They do not read or change the document.

| Prompt | Arguments | Purpose |
| --- | --- | --- |
| `model_codebase_c4` | `scope` (required), `description` | Explore a codebase and model it as C4 context, container and component diagrams |
| `fix_validation_issues` | `focus` | Work through the validation and layout issues of the open diagram, previewing changes and re-validating |
| `import_mermaid_docs` | `path` (required), `outputDir` | Find Mermaid blocks in Markdown documentation, import them and save them as FlexUML files |

## Related Documentation

- [Markdown format](markdown-format.md): the file format read and written by the tools.
- [UML support](uml-support.md): the 23 diagram types, their elements and relationships, and export notes.
- [Architecture](architecture.md): where the MCP adapter sits in the hexagonal design.
