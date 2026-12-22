# Architecture

FlexUML follows **Hexagonal Architecture (Ports & Adapters)**: the domain and use cases know nothing about Markdown, the filesystem, Tauri, or SVG; all technology lives in adapters connected to the core through ports (traits) and assembled in a single *composition root*.

```
            DRIVING ADAPTERS                                   DRIVEN ADAPTERS
   ┌────────────────────────────────┐               ┌────────────────────────────────┐
   │ Desktop GUI (Tauri + JS)       │               │ FlexMarkdownCodec              │
   │ Embedded MCP server (desktop)  │               │ FileDocumentStore              │
   │ CLI (flexuml-cli)              │               │ CompositeExporter              │
   └───────────────┬────────────────┘               │ (Mermaid, PlantUML, SVG, PNG,  │
                   │                                │ PDF)                           │
                   │ DiagramUseCases                └───────────────▲────────────────┘
                   │                                                │ driven ports:
   ┌───────────────▼────────────────────────────────────────────────┴────────────────┐
   │ APPLICATION — DiagramService                                                   │
   │ implements DiagramUseCases · orchestrates validation and driven ports          │
   └───────────────┬────────────────────────────────────────────────────────────────┘
                   │ uses
   ┌───────────────▼────────────────┐
   │ DOMAIN — flexuml-domain        │
   │ Diagram, Element, Relationship │
   │ catalog (23 diagram kinds),    │
   │ validation, layout guardrails  │
   │ (zero dependencies)            │
   └────────────────────────────────┘
```

The dependency rule is strict: **compile-time arrows always point inward** (domain ← application ← adapters). The domain depends on no crate; the application depends only on the domain; adapters depend on application and domain (storage only on the application, which exposes the `DocumentStore` trait).

## Crate Map

| Crate | Role | Dependencies | Contents |
| --- | --- | --- | --- |
| `flexuml-domain` | **Core** | none | `DiagramKind` (23 kinds), catalog (`ELEMENT_SPECS` 98 elements, `RELATIONSHIP_SPECS` 48 relationships, `DIAGRAM_SPECS`), `Diagram`/`Element`/`Relationship` model with builders, `validate()`, and `layout.rs` (layout guardrails, obstacle-aware orthogonal routing, deterministic `auto_layout`, `find_free_position`). `style.rs` reads the style keys in `props` (colours, shadow, radius, shape library, arrow heads) and their warnings. `neural.rs` holds the geometry of the neural architecture kinds (layers, tensors, tokens, neuron layers, operators, groups and the operator warning). `blocks.rs` is the block library (ready neural fragments, 108 blocks, and the check for own blocks). `images.rs` checks the embedded pictures (data URIs, accepted types, size limits, the `image` and `fit`/`opacity` props). `layout/neural.rs` lays out neural architectures: one main line, skips as brackets. `text/rich.rs` encodes math text (`_{...}`, `^{...}`, Greek and symbols) into runs that the renderers and the measuring code share. |
| `flexuml-application` | **Application** | `flexuml-domain` | Ports (`DiagramUseCases`, `MarkdownCodec`, `DocumentStore`, `DiagramExporter`), errors (`AppError`), `ExportFormat` (`Mermaid`, `PlantUml`, `Svg`, `Png`, `Pdf`), `DiagramService`. |
| `flexuml-markdown` | Driven adapter | `flexuml-application`, `flexuml-domain`, `serde`, `serde_yaml` | Canonical FlexUML Markdown codec (`FlexMarkdownCodec`), tolerant decoder, lossless round-trip of `locked`, `waypoints` and `props`, and of the embedded `images` block (only the pictures in use are written). |
| `flexuml-storage` | Driven adapter | `flexuml-application` | `FileDocumentStore`: filesystem read/write (text and binary) and parent directory creation. |
| `flexuml-export` | Driven adapter | `flexuml-application`, `flexuml-domain`, `resvg`, `krilla`, `krilla-svg` | `CompositeExporter` with `mermaid.rs`, `plantuml.rs`, `svg.rs` (SVG and PNG rendering) and `pdf.rs` (vector PDF with embedded fonts and selectable text, built with `krilla`) modules, for all 23 diagram kinds. `decor.rs` draws the frame and title block shared by SVG, PNG and PDF. |
| `flexuml-import` | Driven adapter | `flexuml-application`, `flexuml-domain` | `MermaidImporter` with one parser per Mermaid family (`flowchart.rs`, `sequence.rs`, `class.rs`, `state.rs`, `c4.rs`), Markdown block extraction and container packing. See [mermaid-import.md](mermaid-import.md). |
| `flexuml-samples` | Support library | `flexuml-domain` | The 23 rich example diagrams used by the GUI and CLI. |
| `flexuml-cli` | **Driving adapter** + composition root | all core crates, `serde_json` | Commands `catalog`, `new`, `validate`, `check`, `check-all`, `layout`, `export`, `examples`. |
| `flexuml-desktop` | Tauri **driving adapter** + composition root | core, `tauri`, `rmcp`, `axum`, `tokio`, `serde`, `serde_json` | Tauri commands (`commands.rs`), DTOs (`dto.rs`), the embedded MCP server (`mcp/`), window and static frontend (`ui/`). |

## Ports

| Port | Type | Trait | Methods | Implementations |
| --- | --- | --- | --- | --- |
| Use cases | **Driving** | `DiagramUseCases` | `new_diagram`, `validate`, `encode_markdown`, `parse_markdown`, `open`, `save`, `export`, `export_bytes`, `save_export`, `save_export_with` | `DiagramService` |
| Markdown codec | Driven | `MarkdownCodec` | `encode(&Diagram)`, `decode(&str)` | `FlexMarkdownCodec` (and the JS codec in the browser mock) |
| Persistence | Driven | `DocumentStore` | `read(location)`, `write(location, contents)`, `write_bytes(location, bytes)` | `FileDocumentStore` (and `localStorage` in the mock) |
| Export | Driven | `DiagramExporter` | `export(&Diagram, ExportFormat)`, `export_bytes(&Diagram, ExportFormat)` | `CompositeExporter` (Mermaid, PlantUML, SVG, PNG, PDF) |
| Import | Driven | `DiagramImporter` | `import(source, ImportFormat, default_title) -> ImportReport` | `MermaidImporter` (Mermaid sources and Markdown Mermaid blocks) |

Design notes:

- **`location` is opaque** to the application: it can be a path, a key, or a URL. Only the store knows what it means.
- **`AppError`** is a stable vocabulary (`Validation`, `Codec`, `Storage`, `Export`, `InvalidInput`): adapters translate their technology-specific errors into these cases, and the presentation layer displays them as-is.
- **Validation lives in the domain** (`Diagram::validate`); the application calls it before every encode, save, or export and after every decode.
- The **export format** is an application type (`ExportFormat::Mermaid | PlantUml | Svg | Png | Pdf`), not a magic string. Text formats use `export`/`save_export`. PNG and PDF are binary and use `export_bytes`. `save_export_with` writes both kinds.
- **Layout** (guardrails, routing, free placement, label anchors, auto-layout) is pure domain code in `flexuml-domain/src/layout.rs` and runs **only in the domain**: there is no second implementation. The adapters call it directly: the CLI `layout`/`validate`/`check` commands, the Tauri layout commands and the MCP tools. The GUI draws routes from the stored waypoints (`js/geometry.js`, render geometry only) and asks the backend for everything else.

## Composition Root

Assembly happens in a single place per executable.

**Desktop** — `crates/flexuml-desktop/src/lib.rs`:

```rust
pub fn build_service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    Arc::new(DiagramService::new(codec, store, exporter))
}
```

`AppState` (in `commands.rs`) holds `Arc<dyn DiagramUseCases>`, and each Tauri command translates the JSON payload into domain types, calls the driving port, and maps the result back into DTOs. **No business logic lives in the commands.**

**CLI** — `crates/flexuml-cli/src/main.rs` builds the same `DiagramService` with the same adapters: concrete proof that the core is independent of the UI.

## The Frontend as a Driving Adapter

The frontend in `crates/flexuml-desktop/ui/` is a static application (HTML, CSS, and ES modules, with no bundler or npm) served by Tauri as `frontendDist`. It talks to the core **only** through `js/bridge.js`:

- on desktop (`withGlobalTauri: true`) it invokes Tauri commands with `window.__TAURI__.core.invoke` and uses `window.__TAURI__.dialog` for file pickers;
- in a plain browser it uses `js/mock.js`, which implements the same commands with a small JavaScript YAML codec, `localStorage` as the store, and a simplified exporter. The mock has no layout engine: positions and waypoints stay as given, the layout checks report nothing and auto layout answers that it needs the desktop app.

The contract between frontend and core is a set of **camelCase** DTOs (defined in `src/dto.rs` and mirrored by `normalizeDiagram` in `js/main.js`).

| Tauri command | Port / source | Description |
| --- | --- | --- |
| `get_catalog` | domain (`DIAGRAM_SPECS`, `ELEMENT_SPECS`, `RELATIONSHIP_SPECS`) | JSON catalog for the palette, defaults, and client-side validation. |
| `new_diagram(kind, title?)` | `DiagramUseCases::new_diagram` | New empty diagram with a generated id. |
| `encode_markdown(diagram)` | `DiagramUseCases::encode_markdown` | Diagram → Markdown (Markdown tab, save). |
| `parse_markdown(markdown)` | `DiagramUseCases::parse_markdown` | Markdown → Diagram (Markdown tab, file open). |
| `open_document(path)` | `DiagramUseCases::open` | Reads and decodes a `.md` file, returning `{path, markdown, diagram}`. |
| `save_document(path, diagram)` | `DiagramUseCases::save` | Validates, encodes, and writes the file. |
| `export_diagram(diagram, format)` | `DiagramUseCases::export` | Mermaid/PlantUML preview. |
| `export_diagram_bytes(diagram, format)` | `DiagramUseCases::export_bytes` | Binary export (SVG/PNG/PDF) as base64 for the preview. |
| `save_export_file(path, diagram, format)` | `DiagramUseCases::save_export_with` | Exports and saves to a file (text or binary). |
| `layout_diagram(diagram, direction, options)` | domain `auto_layout` | Deterministic auto-layout (left-to-right or top-to-bottom) that respects locked elements. |
| `analyze_layout(diagram, options)` | domain `check_layout`, `Diagram::validate`, `relationship_label_anchors` | Layout issues (with their blocking flag), model errors and label anchors in one call; the GUI runs it after a short debounce following each edit. |
| `settle_move(diagram, ids, reroute, options)` | domain `reroute_attached`, `check_layout` | Called when a move, resize or nudge ends: re-routes the attached arrows and reports node spacing conflicts. |
| `route_relationship_command(diagram, relationship_id, hint?, options)` | domain `route_relationship` | Route of one relationship, optionally bent through a dropped point. |
| `find_free_position_command(diagram, kind, width, height, x, y, options)` | domain `find_free_position` | Free spot for a new element near the drop point. |
| `poll_document(path, since_ms)` | filesystem | Modification time check used for live reload of the open file. |
| `mcp_status`, `mcp_attach`, `mcp_detach` | `McpManager` | Status of the embedded server; the frontend attaches as the live editor. |
| `mcp_set_enabled`, `mcp_set_port`, `mcp_regenerate_token`, `mcp_guide` | `McpManager` | Settings of the embedded server and the built-in guide text. |
| `mcp_respond(id, ok, result, error)` | `McpManager` | The frontend answers a bridged MCP request. |
| `import_mermaid(source, markdown)`, `import_mermaid_file(path)` | `DiagramUseCases::import_mermaid` | Imports pasted Mermaid or a `.mmd`/`.md` file as unsaved diagrams (the GUI lets the user pick one). |
| `get_example(kind)` | `flexuml-samples` + `encode_markdown` | Built-in example for the requested kind. |

### Frontend State and Rendering

- `js/main.js`: application state (`S`), panel rendering, canvas interactions (selection, dragging, resizing, port or click-click connections, pan/zoom, keyboard nudging), dynamic inspector, two-way Markdown tab, export modal, unsaved changes confirmation, recent files, theme, snapshot undo/redo, and shortcuts.
- `js/shapes.js`: pure SVG renderer. Shapes are drawn in world coordinates inside a `viewBox` that represents the viewport, with separate layers for background elements, relationships, nodes, relationship labels, and the selection overlay. It renders all 23 diagram kinds and the relationship waypoints.
- `js/thumbs.js`: SVG thumbnails for the 23 diagram types on the welcome screen.
- `js/style.js`: reads the style keys of an element or relationship and turns them into SVG values (fill, stroke, shadow layers, radius, shape outlines). Pure functions, shared with the renderer.
- `js/style-panel.js`: the Style section of the inspector, with the colour, shadow, radius, shape and arrow controls.
- `js/blocks.js`: block validation, insertion with fresh ids, and the block file format (`flexuml-blocks`) for own blocks.
- `js/block-palette.js`: the Library and My blocks sections of the palette, with the search box.
- `js/images.js`: picture checks (type from the first bytes, size limits), reading picture files (large raster pictures are scaled down), and the pictures of a document.
- `js/nn.js`: geometry and drawing of the neural architecture kinds (layers, tensor volumes and sheets, token rows, neuron capsules, operators and groups), used by `shapes.js`.
- `js/icons.js`: inline SVG icon set.
- `styles.css`: design system with CSS variables (light/dark theme).

Client-side validation (`validateDiagramForSave`) intentionally duplicates the main domain checks to give immediate feedback; authoritative validation still lives in the Rust core.

## Embedded MCP Server

The MCP server is a **driving adapter** that lives inside the desktop crate (`crates/flexuml-desktop/src/mcp/`); there is no separate binary. It exposes the same operations as the GUI over Streamable HTTP on `127.0.0.1` with a bearer token. See [mcp.md](mcp.md) for the endpoint, settings, and tool list.

- `mod.rs`: `McpSettings` (`enabled`, `port`, `token`, persisted in `mcp.json` in the app config directory), `McpManager` (start, stop, restart on setting changes, status), and `LiveBridge` (request/response exchange with the frontend).
- `ops.rs`: guardrail-aware helpers shared by the tools (automatic placement with `find_clear_position`, validation and layout reports, ID generation).
- `mcp/pictures.rs`: shortens picture data in replies and restores the stored pictures when a document comes back.
- `server.rs`: the rmcp handler with the 28 tools, 3 prompts and 5 resources (4 fixed plus the `flexuml://examples/{kind}` template), the built-in `GUIDE` and `MARKDOWN_FORMAT` texts, and the axum router with bearer authentication and Host/Origin checks.

Read and write tools use the live document of the editor through the bridge: the server emits a `flexuml-mcp-request` event to the frontend and waits for `mcp_respond`. When no editor is attached, it falls back to its own cached copy of the last document. Mutating tools commit their changes through the same domain and codec as the GUI (`commit_document`), so the Markdown written by an agent is identical to the one written by the editor.

## Main Flows

**Opening a document**

1. The GUI gets a path from the Tauri dialog (`chooseOpenPath`).
2. `open_document(path)` → `DiagramService::open` → `DocumentStore::read` → `MarkdownCodec::decode` → `Diagram::validate`.
3. The `{path, markdown, diagram}` DTO populates the canvas, inspector, Markdown tab, and recent files.

**Saving**

1. The GUI validates the local model (title, id, allowed types, references, dimensions).
2. `save_document(path, diagram)` → DTO → domain types → `DiagramService::save` → `Diagram::validate` → `MarkdownCodec::encode` → `DocumentStore::write`.
3. The GUI updates `dirty`, the current path, the Markdown tab, and recent files with the canonical Markdown returned by the backend.

**Two-way Markdown editing**

- Canvas → text: `encode_markdown` regenerates the document when the Markdown tab is opened or after model changes (if the text has not been edited by hand).
- Text → canvas: **Apply** calls `parse_markdown`; if the type matches the open document, the new diagram replaces the previous one in a single undo step; otherwise an inline error is shown.

**Export**

`export_diagram` produces the preview; `save_export_file` writes the file through `DiagramUseCases::save_export` (which validates, exports, and uses `DocumentStore::write`).

**Live reload**

The editor polls the open file with `poll_document(path, since_ms)`. When the modification time changes, the frontend offers to reload the file from disk.

**Unsaved changes**

When leaving the document or opening another one, the GUI asks *Cancel / Don't save / Save*; saving goes through the same use case.

## Extending FlexUML

### Adding a Driven Adapter (e.g. a database or cloud store)

1. Create a crate (or module) that depends on `flexuml-application` and implements the trait, for example `DocumentStore`.
2. Translate technology errors into `AppError::Storage`.
3. Replace the corresponding line in the composition root (`build_service` in desktop and `service` in the CLI). No other code changes.

### Adding an Export Format

1. Add a variant to `ExportFormat` in `flexuml-application/src/ports.rs` (id, label, extension) and the matching branch in `DiagramExporter`/`CompositeExporter`.
2. Extend the frontend: button/tab in the export modal and dialog filter in `bridge.js`. Binary formats (like PNG) go through `export_diagram_bytes` and `save_export_file`.
3. Add tests in `flexuml-export` for all 23 diagram types, and expose the format through the MCP `export_diagram` tool.

### Adding or Changing a Diagram Type, Element, or Relationship

1. Update the catalog in `flexuml-domain/src/catalog.rs` (`DIAGRAM_SPECS`, `ELEMENT_SPECS`, `RELATIONSHIP_SPECS`).
2. Add the shape rendering in `ui/js/shapes.js`, the thumbnail in `ui/js/thumbs.js`, and, if needed, the dedicated inspector section (`ui/js/main.js`). Add the SVG rendering in `flexuml-export/src/svg.rs` as well.
3. Update the Mermaid/PlantUML exporters and their tests, and add a complete example in `flexuml-samples`.
4. Regenerate the catalog and examples:
   ```bash
   cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
   cargo run -p flexuml-cli -- examples examples --force
   cargo run -p flexuml-cli -- examples crates/flexuml-desktop/ui/examples --force
   ```
5. Update `docs/uml-support.md`.

### Adding a Tauri Command

1. Implement the command in `crates/flexuml-desktop/src/commands.rs`, delegating to the driving port.
2. Register it in `tauri::generate_handler![...]` in `lib.rs`.
3. Add the method to `api` in `ui/js/bridge.js` and the matching command in `ui/js/mock.js`. If an MCP tool needs the new operation, add it in `crates/flexuml-desktop/src/mcp/server.rs` and list it in `TOOL_NAMES`.
4. If it introduces a new permission, update `capabilities/default.json`.

## Testing Strategy

| Level | Crate | What it verifies |
| --- | --- | --- |
| Domain | `flexuml-domain` | coherent catalog (unique specs, valid references), builders, validation rules, layout guardrails and auto-layout. |
| Application | `flexuml-application` | use cases with **in-memory fakes** for codec, store, and exporter (no filesystem). |
| Codec | `flexuml-markdown` | lossless round-trip, encoding stability, CRLF/BOM, hand-written YAML, diagnostic errors. |
| Export | `flexuml-export` | Mermaid/PlantUML syntax for all 23 types, message ordering, fragments, transitions, timing. SVG, PNG and PDF output. |
| Storage | `flexuml-storage` | file read/write and directory creation. |
| Examples | `flexuml-samples` | all 23 examples are valid, have no layout issues after auto-layout, and cover representative elements/relationships. |
| MCP | `flexuml-desktop` (`mcp::tests`) | tool and resource registration, bearer authentication, and HTTP integration with the endpoint. |
| End-to-end | CLI | `validate` and `export` on the 23 files in `examples/`. |
| UI | headless Firefox + mock bridge | boot, rendering of all 23 examples, palette, drag/resize, connections, inspector, two-way Markdown, export, theme, shortcuts, recent files. |
