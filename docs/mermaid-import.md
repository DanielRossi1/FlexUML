# Mermaid import

FlexUML can migrate existing Mermaid diagrams into its Markdown format. The importer is available from the CLI (`flexuml import`), from the desktop app (**Import Mermaid…** in the toolbar) and from the MCP server (`import_mermaid`). It accepts:

- a Mermaid source file (`.mmd`, `.mermaid`): one diagram;
- a Markdown file (`.md`, `.markdown`): every ```` ```mermaid ```` fenced block becomes one diagram. Other code blocks are ignored.

Each imported diagram is laid out with the deterministic auto-layout (left-to-right when the source says `LR`/`RL`, top-to-bottom otherwise) and validated before it is written. Malformed or unsupported blocks are reported with their line number; the other blocks are still imported.

## Supported subset

| Mermaid | FlexUML kind | Status |
| --- | --- | --- |
| `flowchart` / `graph` with `{}` decisions or `(( ))` circles | Activity (`activity`) | Supported |
| `flowchart` / `graph` without decisions or circles | Generic graph (`graph`) | Supported |
| `sequenceDiagram` | Sequence (`sequence`) | Supported |
| `classDiagram` | Class (`class`), or Object (`object`) when every class is `<<object>>` | Supported |
| `stateDiagram` / `stateDiagram-v2` | State machine (`state`) | Supported |
| `C4Context`, `C4Container`, `C4Component` | C4 context, container, component | Supported |
| `erDiagram` | none | Reported as an error (FlexUML has no ER kind) |
| `C4Dynamic`, `C4Deployment`, `pie`, `gantt`, `journey`, `gitGraph`, `mindmap`, ... | none | Reported as an error |

### Flowchart

- Directions `TD`, `TB`, `BT`, `LR`, `RL`. `BT` is laid out like `TB` and `RL` like `LR`: the auto-layout has no reversed flow, so the order along the main axis follows the source order, not the reversed direction. `--direction lr|tb` overrides the source.
- Statements may share a line when separated by `;` (outside quotes). `A:::className` shorthands are accepted and the class is dropped.
- Shapes: `[]`, `()`, `([ ])`, `[[ ]]`, `[( )]`, `(( ))`, `((( )))`, `{}`, `{{ }}`, `>]`, `[/ /]`, `[\ \]`. Shapes map to activity node kinds (`{}` → decision, `(( ))` → initial or final node depending on its edges) or to graph node shapes (`props.shape`).
- Shape data syntax `id@{ shape: rect, label: "text" }`: `label` and the common shape names (`rect`, `rounded`, `stadium`, `diam`, `cyl`, `circle`, `hex`, `lean-r`, ...) are read; unknown shapes become a plain box with a warning, other keys are ignored.
- Edges: `-->`, `---`, `-.->`, `-.-`, `==>`, `===`, `--o`, `--x`, labels `|text|` and `-- text -->` (a quoted label may contain arrows), `-. text .->`, `== text ==>`, chained edges `A --> B --> C`, and `&` groups.
- Edge kinds. Generic graph: arrows (including `--o` and `--x`, whose special heads are lost) become `graph_edge`, headless links `graph_link`. Activity has only directed flows, so every edge becomes `flow`, and a headless link (`---`, `-.-`) is imported as a control flow with a warning. `-.->` / `==>` keep a `style` property (`dotted`, `thick`).
- `A <--> B` becomes one edge with the property `direction: bidirectional` (the convention the exporters and the layout label use), not two edges.
- `A ~~~ B` (invisible link) creates both nodes but no edge, with a warning.
- `subgraph` blocks become partitions (activity) or group elements (graph) with their members as children. A node first written before a subgraph and mentioned inside it moves into the subgraph (Mermaid semantics). An edge to or from a subgraph id connects the group itself; an edge between a subgraph and one of its own members is dropped with a warning.
- Mermaid markdown-string labels (text wrapped in backticks inside the quotes) lose the backticks and the `*` / `_` emphasis markers, in every diagram type.
- Activity-only pseudo nodes written by the Mermaid exporter (`initial_node`, `final_node`, `decision_node`, ...) keep their FlexUML kinds.
- Styling (`classDef`, `class`, `style`, `linkStyle`, `click`) is not imported; each line produces a warning.

### Sequence

- `participant` / `actor` with `as` aliases; the `«boundary»`, `«control»` and `«entity»` prefixes select the lifeline kinds used by the exporter.
- Messages `->>`, `->` (sync), `-->>`, `-->` (reply), `-)`, `--)` (async), `-x`, `--x` (destroy). Labels after `:`. A leading `[guard]` in the label becomes the `guard` property only inside a fragment or when it holds a condition (contains a space); a label such as `[POST] /orders` outside a fragment stays text. The arrow is found after the sender, so participants with hyphens (`X-xray->>DB`) work.
- `+` / `-` activation shorthand and `activate` / `deactivate` become `activate` / `deactivate` message properties. `activate X` right after a message that ends on X is the same bar as `+` (never doubled); otherwise it starts at the next message.
- `alt`, `opt`, `loop`, `par`, `critical`, `break`, `neg`, `ignore`, `consider`, `assert` open fragments; `else`, `and` and `option` add branches; `end` closes. Nested blocks become nested fragments. Messages carry `fragment` and `branch` properties, as the Markdown format defines.
- `Note over`, `Note left of`, `Note right of` become note elements; the anchors are kept in the `placement` and `anchor` properties (sequence diagrams have no note link). Notes are placed by the auto-layout in the free column to the right of the lifelines, stacked in anchor order so that they do not overlap; they are not locked.
- `title` sets the diagram title.
- Ignored with a warning: `autonumber`, `rect`/`box` grouping (contents are kept), `create`, `destroy`, `link`, `properties`.

### Class

- `class Name`, `class Name["Label"]`, `class Name { ... }` blocks, and inline `Name : member` lines.
- Members are kept verbatim (visibility prefix included); a member containing `(` is a method, otherwise an attribute.
- Annotations `<<interface>>`, `<<abstract>>`, `<<enumeration>>`, `<<object>>` select the element kind; other annotations become the stereotype.
- Relations: `<|--`, `--|>` (generalization), `<|..`, `..|>` (realization), `*--`, `--*` (composition), `o--`, `--o` (aggregation), `-->`, `<--` (directed association), `--` (association), `..>`, `<..`, `..` (dependency). Reversed arrows swap source and target so that the UML direction is preserved.
- Cardinalities `"1"`, `"*"` and labels after `:`.
- `class Shape~T~` and `Shape` are the same class; the generic suffix stays in the name.
- `note "text"` becomes a note element; `note for X "text"` becomes a note plus a `dependency` from the note to X (the catalog has no dedicated note link), so it is not isolated.
- `namespace` blocks: class diagrams have no package kind, so their classes are imported without grouping, with a warning.

### State

- `state "Label" as ID`, `state ID`, `state ID <<choice>>`, `<<fork>>`, `<<join>>`.
- Transitions `A --> B : label` and dependencies `A ..> B`. Guards are kept in the label text.
- `[*]` as a source creates one initial pseudo state per scope; `[*]` as a target creates one final state per transition, as FlexUML models them.
- Composite states `state X { ... }` become composite states with their content as children. `--` starts a concurrent region (`state_region`).
- `X : description` adds an attribute line; single-line `note right of X : text` becomes a note.
- Notes `note right of X`, `note left of X`, `note over X` in the single-line (`: text`) and multi-line (`... end note`) forms become a note plus a `dependency` to the state. `hide empty description` and `scale` are ignored; `A:::className` shorthands are accepted.
- `state f <<fork>>` (or `<<join>>`, `<<choice>>`) after `f` was already used in a transition updates its kind.

### C4

- `Person`, `Person_Ext`, `System`, `System_Ext`, `SystemDb`, `Container`, `ContainerDb`, `Container_Ext`, `Component`, `ComponentDb`, `Component_Ext`.
- `*_Boundary` (and the generic `Boundary`) blocks become system boundaries; members are children of the boundary.
- Named arguments (`$techn`, `$descr`) are read; layout and style ones (`$offsetX`, `$tags`, `$sprite`, `$link`, ...) are ignored. A macro the diagram type does not allow (`Component` in `C4Container`) is imported as the nearest allowed kind with a warning.
- `Rel`, `BiRel` and the directional variants become `c4_uses` relationships; `BiRel` sets `direction: bidirectional`, `Rel_Back` swaps source and target. The technology argument is stored in the `technology` property, and the description in the `description` property of elements.
- Style and layout macros (`UpdateElementStyle`, `UpdateLayoutConfig`, ...) are ignored with a warning.

### Comments and front matter

- `%%` comments and `%%{init: ...}%%` directives are ignored.
- A YAML-like front matter block (`---` with `title:`) sets the diagram title.
- Title priority: a `title` directive or front matter, then the nearest Markdown heading above the block, then `<file> diagram N` (or the file stem for a single `.mmd`).

## Round trip with the exporter

`flexuml export --format mermaid` followed by an import keeps:

- all elements and relationships of Class, Object, C4 context, container, component and code diagrams (C4 code exports as a class diagram);
- the element and relationship counts of State and Sequence diagrams, except for what the Mermaid syntax cannot carry (see below);
- element names, relationship labels and multiplicities.

Mermaid cannot carry some FlexUML information, so these are not restored:

- activation bars (`activation` elements) are imported as `activate`/`deactivate` message properties instead of elements;
- concurrent region names (`state_region`) and fragment names are replaced by generic names;
- flowchart-based kinds (use case, component, deployment, DAG, data flow, generic graph) export to flowcharts and come back as activity or generic graph diagrams with the same nodes and edges;
- the timing diagram exports to Mermaid without nodes and is reported as an error on import.

## Commands

```bash
flexuml import process.mmd -o process.flexuml.md
flexuml import docs/architecture.md --out-dir diagrams/ --direction lr
flexuml import docs/architecture.md --out-dir diagrams/ --force
```

- A single diagram goes to `-o` (default `<stem>.flexuml.md`). Several diagrams are written to `--out-dir`, one file per diagram named after its label; blocks that share a label get `-2`, `-3`, ... suffixes.
- `--force` overwrites existing files. Without it, existing files are not touched.
- `--direction lr|tb` overrides the layout direction of the source.
- Warnings and errors are printed to stderr with block name and line number. The command fails only when no diagram could be imported.

## Migrating a repository

```bash
flexuml import docs/ --in-place --dry-run     # preview
flexuml import docs/ --in-place               # migrate every .md under docs/
flexuml import README.md --in-place --diagrams-dir assets/diagrams
```

`--in-place` takes a Markdown file or a directory (searched recursively; `target/`, `.git/`, `node_modules/` and files that are already FlexUML documents are skipped). For every closed ```` ```mermaid ```` block of a supported type it:

1. imports the block to `<diagrams-dir>/<name>.flexuml.md` (default `diagrams/` next to the source file); `<name>` is the slug of the nearest heading, or `<doc-stem>-<n>`, made unique with `-2`, `-3`, ...;
2. exports `<name>.svg` next to it;
3. replaces the block with two lines (the fence's indentation and line endings are kept):

```markdown
![Diagram title](diagrams/name.svg)
<sub>Source: [name.flexuml.md](diagrams/name.flexuml.md) (FlexUML)</sub>
```

Relative paths use forward slashes. Everything else in the file is unchanged byte for byte, CRLF included. Blocks of an unsupported type, blocks that fail to import and unclosed fences are left untouched with a warning. Without `--force`, a block whose target `.flexuml.md` or `.svg` already exists is skipped. `--dry-run` prints what would be written and writes nothing. A re-run finds no Mermaid blocks left and does nothing. The summary reports migrated, skipped and failed block counts; the exit code is non-zero only for I/O errors.

## MCP

`import_mermaid` takes `source` (a Mermaid diagram, or Markdown with mermaid blocks) and an optional `open` flag. It returns each imported diagram as FlexUML Markdown, plus the list of issues. With `open: true` the first diagram is loaded in the live editor, like `create_diagram`.
