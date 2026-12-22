# FlexUML

**Desktop UML 2.5 sketches, saved as Markdown.**

FlexUML is a cross-platform desktop application (Linux, Windows, macOS) for drawing **23 diagram types** on a modern drag-and-drop canvas: the **14 UML 2.5 diagrams**, the **C4 model** (Context, Container, Component, Code), **DAG** pipelines, **data flow diagrams** (DFD), **generic graphs** and **AI architecture** diagrams (LLM apps, RAG, agents), and **neural architecture** diagrams for model architectures as drawn in papers. Every diagram lives in a readable `.md` file that you can edit by hand, or let an AI agent edit through the embedded MCP server: the Markdown source and the canvas stay in **two-way sync**.

![FlexUML editor](docs/assets/editor-dark.png)

## Features

- **23 diagram types**:
  - **14 UML 2.5 diagrams**: class, object, component, composite structure, package, deployment, profile, use case, activity, state machine, sequence, communication, interaction overview, and timing.
  - **C4 model**: context, container, component, and code.
  - **DAG / pipeline**, **data flow diagram** (DFD), and **generic graph**.
  - **AI architecture**: agents, models, tools, knowledge stores, data sources, memory and guardrails.
  - **Neural architecture**: layers, feature maps, token sequences, operators, repeated blocks and skip connections, as drawn in model papers.
- **Complete catalog**: 98 elements and 48 relationships, with shapes, defaults, palette entries, and validation generated from a single source of truth in the domain.
- **Interactive canvas**: drag from the palette or onto the canvas, move and resize elements, connect via ports or click-click, pan and zoom, fit to view, contextual inspector, undo/redo, duplicate, and delete.
- **Editable routes**: relationships can be re-routed by hand. Drag the small handle at a segment midpoint to add a bend, drag a bend to move it, and double-click a bend to remove it. **Reset route** returns the connector to automatic routing.
- **Layout guardrails**: nodes keep at least 24 units from each other, relationships are routed automatically around unrelated nodes and away from other relationships, keep 24 units from unrelated nodes and 16 units from other relationships, and may cross each other (crossings are reported as warnings). Containers, background layers, children, and ports are exempt. New elements are placed in a free spot, and an **auto-layout** arranges the diagram left-to-right or top-to-bottom. Hold `Alt` while dragging to bypass the guardrails.
- **Smart routing**: with the layout constraints setting on (the default), arrows are re-routed when you move or resize a node, when you drop a bend, and when you create a relationship, so they avoid unrelated elements and do not run along each other. Crossings and near-misses are listed in the warnings panel. Turn the setting off to keep every bend exactly where you put it.
- **Colours**: elements and relationships take an optional hex `color`. Children inherit their container's colour and arrows their source's colour at render time. Named palettes (`default`, `pastel`, `vivid`, `colorblind`) colour the top-level containers from the inspector, `flexuml palette` or the MCP `apply_palette` tool. Interfaces show «interface» and abstract classifiers an italic name, following UML 2.5.
- **Locks**: an element can be **locked** to protect its position from moves, resizes, deletion, and auto-layout.
- **Layout warnings**: the toolbar's warnings button opens a panel listing the current layout issues, with a count badge.
- **Two-way Markdown**: YAML front matter, a free-form Markdown description, and a ```` ```flexuml ```` block containing the full model (elements, relationships, positions, styles, locks, waypoints, and properties). Edit the file by hand or in the inspector's **Markdown** tab.
- **Live reload**: when the open file changes on disk, the editor shows a banner. If you have unsaved edits, it asks for confirmation before discarding them and reloading from disk.
- **Export**: Mermaid and PlantUML (text), and SVG, PNG and PDF (images, rendered from the same geometry as the canvas, so they look the same. PDF is vector with embedded fonts and selectable text), with preview, copy (not for PNG or PDF, which are saved to a file), and save to file.
- **Block library**: 108 ready neural fragments (convolution, attention, residual and U-Net levels, LoRA and more) to drop on the canvas. Save your own selection as a block, and export or import block files.
- **Pictures**: an `image` element in every diagram, with the picture embedded in the document (PNG, JPEG, WebP, GIF or SVG, up to 4 MB each). Pictures are never read from a path or a URL.
- **Styles**: every diagram takes style keys in `props` (fill, stroke, shadow, radius, shapes, arrow heads and more) for paper-ready figures. See [docs/uml-support.md](docs/uml-support.md#styles).
- **Math text**: names and labels accept subscripts, superscripts and Greek or math symbols with `_{...}`, `^{...}` and LaTeX names. See [docs/markdown-format.md](docs/markdown-format.md#math-text).
- **Embedded MCP server**: AI agents can read and edit the open diagram, validate it, lay it out, and export it through a local Streamable HTTP endpoint protected by a bearer token. See [docs/mcp.md](docs/mcp.md).
- **CLI**: validate, check layout, check all diagrams in a repository (`check-all`), lay out, export, create new diagrams, generate the examples, and import Mermaid from the terminal.
- **Mermaid import**: migrate existing flowchart, sequence, class, state and C4 Mermaid diagrams (from `.mmd` files, Markdown blocks, the desktop app, or the `import_mermaid` MCP tool). See [docs/mermaid-import.md](docs/mermaid-import.md).
- **Light and dark themes**, a welcome screen with thumbnails and recent documents, built-in complete examples, and English UI and error messages.
- **Hexagonal architecture**: a pure domain with no dependencies, driving and driven ports, and a composition root per executable. The same use cases drive the Tauri GUI, the MCP server, and the CLI.

## Requirements

- **Rust** stable (≥ 1.77.2, required by Tauri 2) with Cargo.
- No Node.js or npm: the frontend is static (HTML, CSS, and ES modules) and is served directly by Tauri.
- System dependencies for Tauri 2:
  - **Linux (Debian/Ubuntu)**: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf`
  - **Linux (Fedora)**: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel` and `sudo dnf group install "c-development"`
  - **Linux (Arch)**: `sudo pacman -S --needed base-devel webkit2gtk-4.1 curl wget file openssl libappindicator-gtk3 librsvg`
  - **Windows**: Microsoft C++ Build Tools and the Rust MSVC toolchain. WebView2 is already available on Windows 10/11.
  - **macOS**: Xcode Command Line Tools.

## Quick Start

```bash
# Run the desktop app in debug mode
cargo run -p flexuml-desktop

# Build an optimized binary: target/release/flexuml-desktop
cargo build --release -p flexuml-desktop
```

The app opens on the welcome screen: pick one of the 23 diagram types to start from scratch or open an existing `.md` file. Every card also includes a complete example that you can customize and save.

![Welcome screen with the diagram types](docs/assets/welcome.png)

### Installers and Bundles

Bundling is enabled in `crates/flexuml-desktop/tauri.conf.json`. To produce local installers (`.deb`/`.AppImage`, `.msi`/NSIS `.exe`, `.dmg`/`.app`), install the Tauri CLI and run:

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

Cross-platform packaging is automated in GitHub Actions:

- **CI** (`.github/workflows/ci.yml`) runs `cargo clippy`, `cargo test`, and release builds for the CLI and desktop app on Linux, Windows, and macOS, validates all bundled examples with the CLI on Linux, and runs the UI JavaScript checks (colour inheritance, palettes).
- **Release** (`.github/workflows/release.yml`) runs on manual dispatch and on tags matching `v*`. It builds:
  - **Linux**: `.deb` and `.AppImage`.
  - **Windows**: standalone `.exe`, NSIS installer `.exe`, and `.msi`.
  - **macOS**: universal `.dmg` and zipped `.app`.

  Build artifacts are uploaded to the workflow run. On a version tag they are also attached to the GitHub release.

The cross-platform icons are already in `crates/flexuml-desktop/icons/` (PNG, `.ico`, `.icns`).

### Snap Package

FlexUML is also packaged as a snap (`snap/snapcraft.yaml`, strict confinement, `amd64`). The **Snap** workflow (`.github/workflows/snap.yml`) builds it on tags matching `v*` and publishes it to the Snap Store **`edge`** channel:

```bash
sudo snap install flexuml --edge
```

The snap provides two apps:

- `flexuml` runs the desktop editor
- `flexuml.cli` runs the command-line tool, for example `flexuml.cli validate diagram.md`.

Because the snap uses strict confinement, it can read and write files in your home directory and on removable media. The desktop app requests the `network-bind` plug so that the embedded MCP server can listen on `127.0.0.1`. The MCP server only accepts loopback connections.

## Using the Interface

| Action | How |
| --- | --- |
| Add an element | Click an entry in the **Elements** palette or drag it onto the canvas |
| Move / resize | Drag the element / drag one of the 8 selection handles |
| Create a relationship | Pick a type in the **Relationships** palette, then click the source and target elements (or drag from a port on the selected element to another element) |
| Edit properties | Select an element or relationship: the inspector shows name, stereotype, attributes/methods, color, container, multiplicity, label, order, properties, and more |
| Edit Markdown | **Markdown** tab → edit the text → **Apply** (or **Regenerate** to rewrite it from the model) |
| Export | **Export** button or `Ctrl+E`: Mermaid/PlantUML/SVG/PNG/PDF preview. Copy (not for PNG or PDF) or save to file |
| Lock an element | Select it and use the lock button in the toolbar or the **Locked** switch in the inspector: a locked element cannot be moved, resized, or deleted by the canvas or by auto-layout |
| Edit a route | Select a relationship, then drag the small handle at a segment midpoint to add a bend, drag a bend to move it, or double-click a bend to remove it. **Reset route** in the inspector returns to automatic routing |
| Auto layout | **Auto layout** button in the toolbar, with a direction selector (**LR** or **TB**). Locked elements stay where they are |
| Layout warnings | Warnings button in the toolbar. The panel lists the current layout issues |
| AI / MCP server | **AI / MCP** button in the toolbar: enable or disable the server, change the port, copy or regenerate the token, copy the client config, and copy the agent guide |
| Pan the canvas | Drag the empty background, use `Space` + drag, or use the middle mouse button |
| Zoom | `Ctrl` + wheel, `−` / `+` buttons, or `Ctrl+0` to fit the view |

### Settings

The gear button in the toolbar opens the settings. They are saved on this device.

| Setting | Default | Effect |
|---|---|---|
| Layout constraints & smart routing | On | Nodes must keep their spacing and arrows are routed around elements and away from each other whenever you move a node, drop a bend, or create a relationship. **Reset route** asks the router for a fresh route. When off, there are no guardrails and no re-routing: bends stay exactly where you put them. |
| Treat arrow crossings as errors | Off | Crossings are always listed as information. Turning this on counts them in the warning badge and in `validate --strict`. |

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
| `Alt` + drag | Bypass the layout guardrails |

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

All 23 ready-to-use examples live in [`examples/`](examples/).

### Privacy

A saved Markdown file contains only the format version, the diagram type, the title, your description, and the diagram itself, plus the optional metadata you type yourself (author, project, and so on). FlexUML does not add author names, user names, or machine details on its own. The profile saved in the app settings is only used to fill the title block of exports. SVG, PNG and PDF exports draw a UML frame, a centred title and a title block (each can be switched off with `frame`, `showTitle` and `titleBlock` in the front matter, `--no-frame`, `--no-title`, `--no-title-block` on the CLI, or the matching MCP options). SVG exports contain the diagram title and a short product note, and PNG files contain no text metadata.

### Saved settings

The desktop app remembers what you set in `settings.json` in its config folder (next to `mcp.json`, for example `~/.config/dev.flexuml.desktop/` on Linux): profile defaults for the title block (author, organization, project), the last export format, PNG scale and folder, preferred palette, theme, auto-layout direction, recent files, open side panel and window size and position. A missing or corrupt file falls back to defaults. Open the profile and preferences dialog from the welcome screen or the editor settings panel.

## CLI

The `flexuml-cli` crate uses the same use cases and adapters as the GUI. From a checkout:

```bash
cargo run -p flexuml-cli -- help
cargo run -p flexuml-cli -- new sequence --title "Checkout" -o checkout.md
cargo run -p flexuml-cli -- new class --sample -o example.md
cargo run -p flexuml-cli -- validate examples/sample-class.md
cargo run -p flexuml-cli -- check examples/sample-class.md --strict --json
cargo run -p flexuml-cli -- layout examples/sample-class.md --direction tb
cargo run -p flexuml-cli -- layout examples/sample-class.md --apply
cargo run -p flexuml-cli -- export examples/sample-class.md --format mermaid -o class.mmd
cargo run -p flexuml-cli -- export examples/sample-class.md --format plantuml -o class.puml
cargo run -p flexuml-cli -- export examples/sample-class.md --format svg -o class.svg
cargo run -p flexuml-cli -- export examples/sample-class.md --format png -o class.png
cargo run -p flexuml-cli -- examples my-examples
cargo run -p flexuml-cli -- check-all examples --strict
cargo run -p flexuml-cli -- check-all . --format json --include-crossings
cargo run -p flexuml-cli -- import process.mmd -o process.flexuml.md
cargo run -p flexuml-cli -- import meeting-notes.md --out-dir diagrams
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

After `cargo build --release -p flexuml-cli` the binary is `target/release/flexuml`. In the snap it is `flexuml.cli`.

| Command | Description |
| --- | --- |
| `help` | Print the usage text. |
| `catalog [--out <file>]` | Export the UML and C4/DAG/DFD/graph catalog as JSON. |
| `new <kind> [--title <title>] [-o <file>] [--sample] [--force]` | Create a new diagram (default file name `<kind>.md`), or a complete example with `--sample`. Refuses to overwrite an existing file unless `--force` is given. |
| `validate <file.md> [--strict] [--json] [--no-isolated] [--count-crossings]` | Check semantic rules and layout guardrails. Exits with an error on semantic errors. With `--strict` it also fails on layout warnings. `--json` prints a machine-readable report. `--no-isolated` (alias `--ignore-isolated`) does not report elements without relationships. Edge crossings are warnings and only fail `--strict` when `--count-crossings` is passed. |
| `check <file.md> [--strict] [--json] [--no-isolated] [--count-crossings]` | Same checks as `validate`, intended for scripts and CI. |
| `layout <file.md> [--apply] [--direction <lr\|tb>] [--json]` | Run the deterministic auto-layout (`lr` by default) and print the resulting Markdown. `--apply` writes it back to the file and lists any remaining layout issues. `--json` prints a report instead. |
| `route <file.md> [--apply] [--json]` | Re-route every relationship around unrelated elements and away from the other relationships, keeping element positions. `--apply` writes the result back and lists any remaining layout issues. |
| `export <file.md> --format <mermaid\|plantuml\|svg\|png\|pdf> [-o <file>]` | Export to stdout (Mermaid, PlantUML, SVG), or to a file with `-o`. PNG and PDF are binary and need `-o`. Mermaid is the default format. Add `--no-frame`, `--no-title` or `--no-title-block` to hide the SVG/PNG/PDF decorations. |
| `examples <directory> [--force]` | Write the 23 built-in examples as Markdown files. Refuses to overwrite existing example files unless `--force` is given. |
| `check-all [dir] [--strict] [--format text\|json\|github] [--fix] [--include-crossings]` | Validate every FlexUML document under `dir` (default `.`) without opening the editor. A file is a document when its front matter has `flexuml: 1`. Other Markdown files and the directories `target/`, `node_modules/`, `.git/` and hidden directories are skipped. Exits with an error on semantic errors, and with `--strict` also on layout warnings. `--format json` prints `documents` (path, kind, `semanticErrors`, `layoutIssues`) and `totals`. `--format github` prints one GitHub Actions annotation per issue (`::error` for blocking issues, `::warning` otherwise). `--fix` re-routes the relationships of each document whose routes change (as `route --apply` does), prints `FIXED <path>`, then checks again. `--include-crossings` also reports pairs of relationships whose routes cross, as `edge_crossing` warnings. |
| `import <file.(mmd\|md)> [-o <file> \| --out-dir <dir>] [--force] [--direction <lr\|tb>]`, `import <file.md\|dir> --in-place [--diagrams-dir <dir>] [--dry-run] [--force]` | Import Mermaid flowchart, sequence, class, state and C4 diagrams (or the ```` ```mermaid ```` blocks of a Markdown file) into FlexUML Markdown. One diagram goes to `-o` (default `<stem>.flexuml.md`). Several go to `--out-dir`. Problems are reported per block with line numbers. `--in-place` replaces the Mermaid blocks of Markdown files by an SVG image and a link to the FlexUML diagram. See [docs/mermaid-import.md](docs/mermaid-import.md). |

Layout margins belong to the document: a `layout:` block in the front matter (`nodeSpacing`, `nodeClearance`, `edgeClearance`, defaults 24, 24 and 16, range 4 to 200) is used by `validate`, `check`, `check-all`, `layout` and `route`, by the desktop app and by MCP, so every tool agrees on the same diagram. `--node-margin`, `--edge-margin` and `--edge-edge-margin` override the document values for one run.

## AI Agents (MCP)

The desktop app embeds a **Model Context Protocol** server. There is no separate binary or crate to install. The agent works on the document open in the editor, and the canvas updates live.

- **Endpoint**: `http://127.0.0.1:3927/mcp` (Streamable HTTP, loopback only)
- **Authentication**: a bearer token, generated on first run
- **Tools and resources**: 28 tools, 3 prompts, and 4 fixed resources plus one example resource per diagram kind (23), 27 in total

To enable it, open the **AI / MCP** panel in the editor. It shows the server status and lets you:

- turn the server on or off (**Server enabled**)
- change the port (a change restarts the server)
- copy the endpoint, copy the bearer token, or regenerate the token (update your MCP clients afterwards)
- press **Copy client config** to copy a ready-to-use client configuration, or **Copy guide** to copy the agent guide.

Settings are stored in `mcp.json` in the application configuration directory, for example `~/.config/dev.flexuml.desktop/mcp.json` on Linux. On Unix systems the file is owner-only (`0600`).

Generic client configuration for a client that supports remote HTTP MCP servers:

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

**Security note:** the bearer token is the only credential. Anyone who holds it can read and change the open document, and the file tools (`open_document`, `save_document`, `export_diagram`) can access any path your user account can access. Keep the token and `mcp.json` private, and regenerate the token if it leaks.

The agent guide, the tool reference, the live editing rules, and the layout guardrails for agents are in [docs/mcp.md](docs/mcp.md).

## Architecture

FlexUML follows **Hexagonal Architecture (Ports & Adapters)**:

- `flexuml-domain`: UML model, catalog, validation. **Zero dependencies.**
- `flexuml-application`: driving port `DiagramUseCases`, driven ports `MarkdownCodec`, `DocumentStore`, `DiagramExporter`, and the `DiagramService`.
- `flexuml-markdown`, `flexuml-storage`, `flexuml-export`: driven adapters (canonical codec, filesystem, Mermaid/PlantUML/SVG/PNG/PDF exporters).
- `flexuml-samples`: the 23 built-in examples.
- `flexuml-desktop`: Tauri driving adapter, embedded MCP server, composition root, and static frontend in `crates/flexuml-desktop/ui/`.
- `flexuml-cli`: terminal driving adapter and second composition root.

See [docs/architecture.md](docs/architecture.md) for dependency diagrams, the port table, flows, and extension guide, and [docs/uml-support.md](docs/uml-support.md) for UML coverage and export details.

## Repository Layout

```
crates/
  flexuml-domain/       pure domain: catalog, model, validation
  flexuml-application/  ports and application service
  flexuml-markdown/     FlexUML Markdown codec (two-way)
  flexuml-storage/      filesystem store
  flexuml-export/       Mermaid, PlantUML, SVG, PNG and PDF exporters
  flexuml-samples/      23 example diagrams
  flexuml-cli/          CLI
  flexuml-desktop/      Tauri app (Rust backend, embedded MCP server in src/mcp/, static ui/)
docs/
  architecture.md       hexagonal architecture and extension guide
  markdown-format.md    FlexUML Markdown specification
  uml-support.md        elements, relationships, and exports for the 23 diagrams
  mcp.md                embedded MCP server: endpoint, settings, tools, resources
examples/               23 sample Markdown files
snap/                   snapcraft.yaml and desktop entry for the Snap package
.github/workflows/      CI, multi-platform release, and Snap pipelines
```

## Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests cover the domain (including layout guardrails and auto-layout), the application service (with in-memory fakes), the Markdown codec (round-trip, CRLF/BOM, hand-written files, errors), the exporters (all 23 diagram types, including SVG, PNG and PDF), storage, the MCP server (authentication and tools over HTTP), and the built-in examples.

CI runs the clippy, test, and release build steps on every push to `main` and on every pull request. It does not run `cargo fmt`, so run the format check locally. The release and Snap workflows run on tags matching `v*`.

## License

MIT, see [LICENSE](LICENSE).
