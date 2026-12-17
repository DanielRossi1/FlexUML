# Architecture

FlexUML follows **Hexagonal Architecture (Ports & Adapters)**: the domain and use cases know nothing about Markdown, the filesystem, Tauri, or SVG; all technology lives in adapters connected to the core through ports (traits) and assembled in a single *composition root*.

```
            DRIVING ADAPTERS                                   DRIVEN ADAPTERS
   ┌────────────────────────────────┐               ┌────────────────────────────────┐
   │ Desktop GUI (Tauri + JS)       │               │ FlexMarkdownCodec              │
   │ CLI (flexuml-cli)              │               │ FileDocumentStore              │
   └───────────────┬────────────────┘               │ CompositeExporter              │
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
   │ UML catalog, validation        │
   │ (zero dependencies)            │
   └────────────────────────────────┘
```

The dependency rule is strict: **compile-time arrows always point inward** (domain ← application ← adapters). The domain depends on no crate; the application depends only on the domain; adapters depend on application and domain (storage only on the application, which exposes the `DocumentStore` trait).

## Crate Map

| Crate | Role | Dependencies | Contents |
| --- | --- | --- | --- |
| `flexuml-domain` | **Core** | none | `DiagramKind` (14 types), catalog (`ELEMENT_SPECS` 52 elements, `RELATIONSHIP_SPECS` 29 relationships, `DIAGRAM_SPECS`), `Diagram`/`Element`/`Relationship` model with builders, `validate()`. |
| `flexuml-application` | **Application** | `flexuml-domain` | Ports (`DiagramUseCases`, `MarkdownCodec`, `DocumentStore`, `DiagramExporter`), errors (`AppError`), `ExportFormat`, `DiagramService`. |
| `flexuml-markdown` | Driven adapter | `flexuml-application`, `flexuml-domain`, `serde`, `serde_yaml` | Canonical FlexUML Markdown codec (`FlexMarkdownCodec`), tolerant decoder, round-trip tests. |
| `flexuml-storage` | Driven adapter | `flexuml-application` | `FileDocumentStore`: filesystem read/write and parent directory creation. |
| `flexuml-export` | Driven adapter | `flexuml-application`, `flexuml-domain` | `CompositeExporter` with `mermaid.rs` and `plantuml.rs` modules for all 14 diagram types. |
| `flexuml-samples` | Support library | `flexuml-domain` | The 14 rich example diagrams used by the GUI and CLI. |
| `flexuml-cli` | **Driving adapter** + composition root | all core crates, `serde_json` | Commands `catalog`, `new`, `validate`, `export`, `examples`. |
| `flexuml-desktop` | Tauri **driving adapter** + composition root | core, `tauri`, `tauri-plugin-dialog`, `serde`, `serde_json` | Tauri commands (`commands.rs`), DTOs (`dto.rs`), window and static frontend (`ui/`). |

## Ports

| Port | Type | Trait | Methods | Implementations |
| --- | --- | --- | --- | --- |
| Use cases | **Driving** | `DiagramUseCases` | `new_diagram`, `validate`, `encode_markdown`, `parse_markdown`, `open`, `save`, `export`, `save_export` | `DiagramService` |
| Markdown codec | Driven | `MarkdownCodec` | `encode(&Diagram)`, `decode(&str)` | `FlexMarkdownCodec` (and the JS codec in the browser mock) |
| Persistence | Driven | `DocumentStore` | `read(location)`, `write(location, contents)` | `FileDocumentStore` (and `localStorage` in the mock) |
| Export | Driven | `DiagramExporter` | `export(&Diagram, ExportFormat)` | `CompositeExporter` (Mermaid, PlantUML) |

Design notes:

- **`location` is opaque** to the application: it can be a path, a key, or a URL. Only the store knows what it means.
- **`AppError`** is a stable vocabulary (`Validation`, `Codec`, `Storage`, `Export`, `InvalidInput`): adapters translate their technology-specific errors into these cases, and the presentation layer displays them as-is.
- **Validation lives in the domain** (`Diagram::validate`); the application calls it before every encode, save, or export and after every decode.
- The **export format** is an application type (`ExportFormat::Mermaid | PlantUml`), not a magic string.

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
- in a plain browser it uses `js/mock.js`, which implements the same commands with a small JavaScript YAML codec, `localStorage` as the store, and a simplified exporter.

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
| `save_export_file(path, diagram, format)` | `DiagramUseCases::save_export` | Exports and saves to a file. |
| `get_example(kind)` | `flexuml-samples` + `encode_markdown` | Built-in example for the requested kind. |

### Frontend State and Rendering

- `js/main.js`: application state (`S`), panel rendering, canvas interactions (selection, dragging, resizing, port or click-click connections, pan/zoom, keyboard nudging), dynamic inspector, two-way Markdown tab, export modal, unsaved changes confirmation, recent files, theme, snapshot undo/redo, and shortcuts.
- `js/shapes.js`: pure SVG renderer. Shapes are drawn in world coordinates inside a `viewBox` that represents the viewport, with separate layers for background elements, relationships, nodes, relationship labels, and the selection overlay. It also contains the automatic layout for sequence and timing diagrams.
- `js/thumbs.js`: SVG thumbnails for the 14 diagram types on the welcome screen.
- `js/icons.js`: inline SVG icon set.
- `styles.css`: design system with CSS variables (light/dark theme).

Client-side validation (`validateDiagramForSave`) intentionally duplicates the main domain checks to give immediate feedback; authoritative validation still lives in the Rust core.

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

**Unsaved changes**

When leaving the document or opening another one, the GUI asks *Cancel / Don't save / Save*; saving goes through the same use case.

## Extending FlexUML

### Adding a Driven Adapter (e.g. a database or cloud store)

1. Create a crate (or module) that depends on `flexuml-application` and implements the trait, for example `DocumentStore`.
2. Translate technology errors into `AppError::Storage`.
3. Replace the corresponding line in the composition root (`build_service` in desktop and `service` in the CLI). No other code changes.

### Adding an Export Format

1. Add a variant to `ExportFormat` in `flexuml-application/src/ports.rs` (id, label, extension) and the matching branch in `DiagramExporter`/`CompositeExporter`.
2. Extend the frontend: button/tab in the export modal and dialog filter in `bridge.js`.
3. Add tests in `flexuml-export` for all 14 diagram types.

### Adding or Changing a Diagram Type, Element, or Relationship

1. Update the catalog in `flexuml-domain/src/catalog.rs` (`DIAGRAM_SPECS`, `ELEMENT_SPECS`, `RELATIONSHIP_SPECS`).
2. Add the shape rendering in `ui/js/shapes.js`, the thumbnail in `ui/js/thumbs.js`, and, if needed, the dedicated inspector section (`ui/js/main.js`).
3. Update the Mermaid/PlantUML exporters and their tests.
4. Regenerate the catalog and examples:
   ```bash
   cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
   cargo run -p flexuml-cli -- examples examples
   cargo run -p flexuml-cli -- examples crates/flexuml-desktop/ui/examples
   ```
5. Update `docs/uml-support.md`.

### Adding a Tauri Command

1. Implement the command in `crates/flexuml-desktop/src/commands.rs`, delegating to the driving port.
2. Register it in `tauri::generate_handler![...]` in `lib.rs`.
3. Add the method to `api` in `ui/js/bridge.js` and the matching command in `ui/js/mock.js`.
4. If it introduces a new permission, update `capabilities/default.json`.

## Testing Strategy

| Level | Crate | What it verifies |
| --- | --- | --- |
| Domain | `flexuml-domain` | coherent catalog (unique specs, valid references), builders, validation rules. |
| Application | `flexuml-application` | use cases with **in-memory fakes** for codec, store, and exporter (no filesystem). |
| Codec | `flexuml-markdown` | lossless round-trip, encoding stability, CRLF/BOM, hand-written YAML, diagnostic errors. |
| Export | `flexuml-export` | Mermaid/PlantUML syntax for all 14 types, message ordering, transitions, timing. |
| Storage | `flexuml-storage` | file read/write and directory creation. |
| Examples | `flexuml-samples` | all 14 examples are valid and cover representative elements/relationships. |
| End-to-end | CLI | `validate` and `export` on the 14 files in `examples/`. |
| UI | headless Firefox + mock bridge | boot, rendering of all 14 examples, palette, drag/resize, connections, inspector, two-way Markdown, export, theme, shortcuts, recent files. |
