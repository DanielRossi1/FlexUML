# FlexUML

**Desktop UML 2.5 sketches, saved as Markdown.**

FlexUML is a cross-platform desktop application (Linux, Windows, macOS) for drawing all **14 UML 2.5 diagram types** on a modern drag-and-drop canvas. Every diagram lives in a readable `.md` file that you can edit by hand: the Markdown source and the canvas stay in **two-way sync**.

![FlexUML editor](docs/assets/editor-dark.png)

## Features

- **All 14 UML 2.5 diagram types**: class, object, component, composite structure, package, deployment, profile, use case, activity, state machine, sequence, communication, interaction overview, and timing.
- **Complete UML catalog**: 52 elements and 29 relationships, with shapes, defaults, palette entries, and validation generated from a single source of truth in the domain.
- **Interactive canvas**: drag from the palette or onto the canvas, move and resize elements, connect via ports or click-click, pan and zoom, fit to view, contextual inspector, undo/redo, duplicate, and delete.
- **Two-way Markdown**: YAML front matter, a free-form Markdown description, and a ```` ```flexuml ```` block containing the full model (elements, relationships, positions, styles). Edit the file by hand and reopen it, or paste Markdown into the inspector's **Markdown** tab and apply it to the canvas.
- **Mermaid and PlantUML export** for all 14 diagram types, with live preview, clipboard copy, and save to file.
- **Light and dark themes**, a welcome screen with 14 thumbnails and recent documents, built-in complete examples, and English UI and error messages.
- **Hexagonal architecture**: a pure domain with no dependencies, driving and driven ports, and a composition root per executable; the same use cases drive both the Tauri GUI and the CLI.

## Requirements

- **Rust** stable (≥ 1.77.2, required by Tauri 2) with Cargo.
- No Node.js or npm: the frontend is static (HTML, CSS, and ES modules) and is served directly by Tauri.
- System dependencies for Tauri 2:
  - **Linux (Debian/Ubuntu)**: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf`
  - **Linux (Fedora)**: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel` and `sudo dnf group install "c-development"`
  - **Linux (Arch)**: `sudo pacman -S --needed base-devel webkit2gtk-4.1 curl wget file openssl libappindicator-gtk3 librsvg`
  - **Windows**: Microsoft C++ Build Tools and the Rust MSVC toolchain; WebView2 is already available on Windows 10/11.
  - **macOS**: Xcode Command Line Tools.

## Quick Start

```bash
# Run the desktop app in debug mode
cargo run -p flexuml-desktop

# Build an optimized binary: target/release/flexuml-desktop
cargo build --release -p flexuml-desktop
```

The app opens on the welcome screen: pick one of the 14 diagram types to start from scratch or open an existing `.md` file. Every card also includes a complete example that you can customize and save.

![Welcome screen with the 14 diagram types](docs/assets/welcome.png)

### Installers and Bundles

Bundling is enabled in `crates/flexuml-desktop/tauri.conf.json`. To produce local installers (`.deb`/`.rpm`/`.AppImage`, `.msi`/NSIS `.exe`, `.dmg`/`.app`), install the Tauri CLI and run:

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

Cross-platform packaging is automated in GitHub Actions:

- **CI** (`.github/workflows/ci.yml`) runs `cargo clippy`, `cargo test`, and release builds for the CLI and desktop app on Linux, Windows, and macOS, and validates all bundled examples with the CLI.
- **Release** (`.github/workflows/release.yml`) runs on manual dispatch and on tags matching `v*`. It builds:
  - **Linux**: `.deb` and `.AppImage`;
  - **Windows**: standalone `.exe`, NSIS installer `.exe`, and `.msi`;
  - **macOS**: universal `.dmg` and zipped `.app`.
  
  Build artifacts are uploaded to the workflow run; on a version tag they are also attached to the GitHub release.

The cross-platform icons are already in `crates/flexuml-desktop/icons/` (PNG, `.ico`, `.icns`).

## Using the Interface

| Action | How |
| --- | --- |
| Add an element | Click an entry in the **Elements** palette or drag it onto the canvas |
| Move / resize | Drag the element / drag one of the 8 selection handles |
| Create a relationship | Pick a type in the **Relationships** palette, then click the source and target elements (or drag from a port on the selected element to another element) |
| Edit properties | Select an element or relationship: the inspector shows name, stereotype, attributes/methods, color, container, multiplicity, label, order, and more |
| Edit Markdown | **Markdown** tab → edit the text → **Apply** (or **Regenerate** to rewrite it from the model) |
| Export | **Export** button or `Ctrl+E`: Mermaid/PlantUML preview, copy, or save to file |
| Pan the canvas | Drag the empty background, use `Space` + drag, or use the middle mouse button |
| Zoom | `Ctrl` + wheel, `−` / `+` buttons, or `Ctrl+0` to fit the view |

### Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+O` | Open `.md` file |
| `Ctrl+N` | New diagram |
| `Ctrl+E` | Export |
| `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+D` | Duplicate selection |
| `Del` / `Backspace` | Delete selection |
| `Esc` | Cancel connection mode / clear selection |
| Arrow keys (`Shift`: 10 px) | Move selected element by 1 px |
| `Ctrl+0`, `Ctrl++`, `Ctrl+-` | Fit to canvas, zoom in, zoom out |
| `Space` + drag | Pan the canvas |

## Markdown Format

Each document is Markdown with YAML front matter, a free-form description, and a `flexuml` YAML block:

````markdown
---
flexuml: 1
type: usecase
title: Online shopping
---

# Online shopping

Free-form description in Markdown.

```flexuml
id: hand-made
elements:
  - id: customer
    kind: actor
    name: Customer
    x: 40
    y: 120
    width: 90
    height: 120
  - id: buy
    kind: use_case
    name: Buy
    x: 320
    y: 130
    width: 200
    height: 84
relationships:
  - id: r1
    kind: association
    from: customer
    to: buy
```
````

The parser is tolerant (integers or decimals, quoted or unquoted scalars, CRLF/BOM, omitted optional fields) and domain validation ensures the diagram stays consistent. Full specification: [docs/markdown-format.md](docs/markdown-format.md).

All 14 ready-to-use examples live in [`examples/`](examples/).

## CLI

The `flexuml-cli` crate uses the same use cases and adapters as the GUI:

```bash
cargo run -p flexuml-cli -- help
cargo run -p flexuml-cli -- new sequence --title "Checkout" -o checkout.md
cargo run -p flexuml-cli -- new class --sample -o example.md
cargo run -p flexuml-cli -- validate examples/sample-class.md
cargo run -p flexuml-cli -- export examples/sample-class.md --format mermaid -o class.mmd
cargo run -p flexuml-cli -- export examples/sample-class.md --format plantuml -o class.puml
cargo run -p flexuml-cli -- examples examples
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Architecture

FlexUML follows **Hexagonal Architecture (Ports & Adapters)**:

- `flexuml-domain` — UML model, catalog, validation. **Zero dependencies.**
- `flexuml-application` — driving port `DiagramUseCases`, driven ports `MarkdownCodec`, `DocumentStore`, `DiagramExporter`, and the `DiagramService`.
- `flexuml-markdown`, `flexuml-storage`, `flexuml-export` — driven adapters (canonical codec, filesystem, Mermaid/PlantUML exporters).
- `flexuml-samples` — the 14 built-in examples.
- `flexuml-desktop` — Tauri driving adapter, composition root, and static frontend in `crates/flexuml-desktop/ui/`.
- `flexuml-cli` — terminal driving adapter and second composition root.

See [docs/architecture.md](docs/architecture.md) for dependency diagrams, the port table, flows, and extension guide, and [docs/uml-support.md](docs/uml-support.md) for UML coverage and export details.

## Repository Layout

```
crates/
  flexuml-domain/       pure domain: catalog, model, validation
  flexuml-application/  ports and application service
  flexuml-markdown/     FlexUML Markdown codec (two-way)
  flexuml-storage/      filesystem store
  flexuml-export/       Mermaid and PlantUML exporters
  flexuml-samples/      14 example diagrams
  flexuml-cli/          CLI
  flexuml-desktop/      Tauri app (Rust backend + static ui/)
docs/
  architecture.md       hexagonal architecture and extension guide
  markdown-format.md    FlexUML Markdown specification
  uml-support.md        elements, relationships, and exports for the 14 diagrams
examples/               14 sample Markdown files
.github/workflows/      CI and multi-platform release pipelines
```

## Testing

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Tests cover the domain, the application service (with in-memory fakes), the Markdown codec (round-trip, CRLF/BOM, hand-written files, errors), the exporters (all 14 diagram types), storage, and the built-in examples.

## License

MIT — see [LICENSE](LICENSE).
