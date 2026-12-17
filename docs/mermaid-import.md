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

- Directions `TD`, `TB`, `BT`, `LR`, `RL`.
- Shapes: `[]`, `()`, `([ ])`, `[[ ]]`, `[( )]`, `(( ))`, `((( )))`, `{}`, `{{ }}`, `>]`, `[/ /]`, `[\ \]`. Shapes map to activity node kinds (`{}` → decision, `(( ))` → initial or final node depending on its edges) or to graph node shapes (`props.shape`).
- Edges: `-->`, `---`, `-.->`, `-.-`, `==>`, `===`, `--o`, `--x`, labels `|text|`, `-- text -->`, `-. text .->`, `== text ==>`, chained edges `A --> B --> C`, and `&` groups.
- `subgraph` blocks become partitions (activity) or group elements (graph) with their members as children.
- Activity-only pseudo nodes written by the Mermaid exporter (`initial_node`, `final_node`, `decision_node`, ...) keep their FlexUML kinds.
- Styling (`classDef`, `class`, `style`, `linkStyle`, `click`) is not imported; each line produces a warning.

### Sequence

- `participant` / `actor` with `as` aliases; the `«boundary»`, `«control»` and `«entity»` prefixes select the lifeline kinds used by the exporter.
- Messages `->>`, `->` (sync), `-->>`, `-->` (reply), `-)`, `--)` (async), `-x`, `--x` (destroy). Labels after `:`. A leading `[guard]` in the label becomes the `guard` property.
- `+` / `-` activation shorthand and `activate` / `deactivate` become `activate` / `deactivate` message properties.
- `alt`, `opt`, `loop`, `par`, `critical`, `break`, `neg`, `ignore`, `consider`, `assert` open fragments; `else`, `and` and `option` add branches; `end` closes. Nested blocks become nested fragments. Messages carry `fragment` and `branch` properties, as the Markdown format defines.
- `Note over`, `Note left of`, `Note right of` become note elements. Imported notes are placed to the right of the lifelines.
- `title` sets the diagram title.
- Ignored with a warning: `autonumber`, `rect`/`box` grouping (contents are kept), `create`, `destroy`, `link`, `properties`.

### Class

- `class Name`, `class Name["Label"]`, `class Name { ... }` blocks, and inline `Name : member` lines.
- Members are kept verbatim (visibility prefix included); a member containing `(` is a method, otherwise an attribute.
- Annotations `<<interface>>`, `<<abstract>>`, `<<enumeration>>`, `<<object>>` select the element kind; other annotations become the stereotype.
- Relations: `<|--`, `--|>` (generalization), `<|..`, `..|>` (realization), `*--`, `--*` (composition), `o--`, `--o` (aggregation), `-->`, `<--` (directed association), `--` (association), `..>`, `<..`, `..` (dependency). Reversed arrows swap source and target so that the UML direction is preserved.
- Cardinalities `"1"`, `"*"` and labels after `:`.
- `note "text"` and `note for X "text"` become note elements. `namespace` blocks are skipped with a warning.

### State

- `state "Label" as ID`, `state ID`, `state ID <<choice>>`, `<<fork>>`, `<<join>>`.
- Transitions `A --> B : label` and dependencies `A ..> B`. Guards are kept in the label text.
- `[*]` as a source creates one initial pseudo state per scope; `[*]` as a target creates one final state per transition, as FlexUML models them.
- Composite states `state X { ... }` become composite states with their content as children. `--` starts a concurrent region (`state_region`).
- `X : description` adds an attribute line; single-line `note right of X : text` becomes a note.
- Multi-line notes are skipped with a warning.

### C4

- `Person`, `Person_Ext`, `System`, `System_Ext`, `SystemDb`, `Container`, `ContainerDb`, `Container_Ext`, `Component`, `ComponentDb`, `Component_Ext`.
- `*_Boundary` (and the generic `Boundary`) blocks become system boundaries; members are children of the boundary.
- `Rel`, `BiRel` and the directional variants become `c4_uses` relationships. The technology argument is stored in the `technology` property, and the description in the `description` property of elements.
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

- A single diagram goes to `-o` (default `<stem>.flexuml.md`). Several diagrams are written to `--out-dir`, one file per diagram named after its label.
- `--force` overwrites existing files. Without it, existing files are not touched.
- `--direction lr|tb` overrides the layout direction of the source.
- Warnings and errors are printed to stderr with block name and line number. The command fails only when no diagram could be imported.

## MCP

`import_mermaid` takes `source` (a Mermaid diagram, or Markdown with mermaid blocks) and an optional `open` flag. It returns each imported diagram as FlexUML Markdown, plus the list of issues. With `open: true` the first diagram is loaded in the live editor, like `create_diagram`.
