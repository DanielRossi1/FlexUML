# FlexUML Markdown Format

FlexUML saves every diagram as a regular `.md` file: **readable Markdown** with a structured data block. The file is the source of truth for the diagram, and the round-trip is **two-way and lossless**:

- the GUI edits the model and rewrites the file;
- the file can be edited by hand (or by an AI agent) and reopened in the GUI, or pasted into the inspector's **Markdown** tab and applied to the canvas.

The canonical codec lives in `crates/flexuml-markdown` (`FlexMarkdownCodec`), and the tolerant browser parser lives in `ui/js/mock.js`.

## Document Structure

````markdown
---
flexuml: 1
type: class
title: Order system
---

# Order system

Domain model for order management.

```flexuml
id: sample-class
elements:
- id: customer
  kind: class
  name: Customer
  x: 50.0
  y: 110.0
  width: 230.0
  height: 150.0
  stereotype: entity
  attributes:
  - '+ id: UUID'
  methods:
  - '+ placeOrder(): Order'
- id: order
  kind: class
  name: Order
  x: 420.0
  y: 90.0
  width: 230.0
  height: 150.0
relationships:
- id: r1
  kind: association
  from: customer
  to: order
  label: places
  source_multiplicity: '1'
  target_multiplicity: 0..*
```
````

### 1. YAML Front Matter

Delimited by two `---` lines at the beginning of the file (after an optional BOM).

| Field | Required | Description |
| --- | --- | --- |
| `flexuml` | yes | Format version. Currently `1`. |
| `type` | yes | Diagram type: one of the 21 ids listed in [uml-support.md](uml-support.md#summary) (for example `class`, `sequence`, `c4-context`, `dag`, `dfd`, `graph`). |
| `title` | yes | Diagram title (string, may be empty in the file; the domain requires it to be non-empty). |

Optional metadata and export switches (all omitted from the file when empty or at their default):

| Field | Description |
| --- | --- |
| `subtitle` | Second line under the centred title in SVG/PNG exports. |
| `project`, `author`, `organization`, `version`, `status`, `date` | Rows of the title block. Plain scalars need no quotes (`version: 1.2`, `date: 2026-01-31`). Empty rows are not drawn. |
| `frame` | `false` hides the UML 2.5 frame and its name tag (`cmp Name`, `class Name`, `sd Name`, ...). Default `true`. |
| `showTitle` | `false` hides the centred title. Default `true`. |
| `titleBlock` | `false` hides the title block at the bottom right. Default `true`. |

The title block also shows the file name, the file modification date (or the date of export) when `date` is empty, and the FlexUML version. Author, organization and project fall back to the profile saved in the app settings when the diagram leaves them empty; the profile is never written into the file. Other unknown front matter fields are ignored, so you can annotate the document with your own metadata.

### 2. Markdown Body

The body contains the title as the first `# Title` heading, then the **free-form description** (any Markdown: paragraphs, lists, links), and finally the ```` ```flexuml ```` block.

- When reading, the first `# ...` heading is removed from the description; all remaining text outside the `flexuml` block becomes the diagram's `description` field (leading and trailing whitespace trimmed).
- When writing, FlexUML generates `# <title>`, the description (if present), and the `flexuml` block.
- The description can be edited from the **Properties** tab of the inspector or from the **Markdown** tab.

### 3. The `flexuml` Block

It is a fenced code block whose language starts with `flexuml` (```` ```flexuml ````). Its content is YAML with three optional keys:

| Key | Default | Description |
| --- | --- | --- |
| `id` | `diagram` | Diagram identifier (automatically generated as `diagram-<hex>-<n>` on creation). |
| `elements` | `[]` | List of elements on the canvas. |
| `relationships` | `[]` | List of relationships between elements. |

#### Elements

| Field | Required | Type | Description |
| --- | --- | --- | --- |
| `id` | yes | string | Unique identifier within the diagram. |
| `kind` | yes | string | UML element type (e.g. `class`, `state`, `lifeline`). Must be allowed by the diagram type. |
| `name` | yes | string | Displayed text. May be `""` for textless nodes (pseudostates, fork/join). |
| `text` | no | string | Multi-line body of a `note` (a YAML block scalar, wrapped at word boundaries when drawn). When empty the note shows its `name` (old files keep working). The note is sized from the wrapped text, at most 280 units wide. |
| `x`, `y` | yes | number | Position in world coordinates (top-left corner). |
| `width`, `height` | yes | number | Dimensions (minimum 8). |
| `stereotype` | no | string | Stereotype displayed as `«...»`. |
| `abstract` | no | boolean | `true` marks an abstract classifier: its name is drawn in italic. Default `false`. The kind `abstract_class`, the stereotype `abstract` and the older `props: {abstract: 'true'}` have the same effect. |
| `attributes` | no | list of strings | Attributes / enum values / object slots / internal notes, one item per line. On `component` and `c4_component` elements they form a details compartment under the name (see below). |
| `methods` | no | list of strings | Methods / operations. |
| `color` | no | string | Hex color (e.g. `#6366f1`). Children (`parent`) without a color inherit it when rendered (not written to the file). |
| `parent` | no | string | `id` of a container element (boundary, partition, composite state, fragment, timing lane, C4 boundary, graph group). |
| `locked` | no | boolean | `true` protects the element from moves, resizes, reparenting, deletion and auto-layout. Default `false`. |
| `props` | no | string→string map | Element-specific properties (e.g. `operator: alt` for a `fragment`). See [Element-Specific Properties](#element-specific-properties-props). |

**Component details.** A `component` (and `c4_component`) with `attributes` shows a details compartment: the name moves to the top of the body, a separator line follows, then one line per attribute (for example a source path or an owner). Without `attributes` the component is drawn as before. Each attribute line is cut with `…` when it does not fit the element width. The height must hold the lines: the minimum is 79 units for one attribute and grows by 15 per extra line (plus 12 when a `stereotype` is set). Provided and required interfaces print their `name` as a label under the circle, wrapped to at most 3 lines.

```yaml
- id: billing
  kind: component
  name: Billing service
  x: 120.0
  y: 80.0
  width: 230.0
  height: 140.0
  attributes:
  - src/billing/invoice.rs
  - owner: payments
```

#### Relationships

| Field | Required | Type | Description |
| --- | --- | --- | --- |
| `id` | yes | string | Unique identifier within the diagram. |
| `kind` | yes | string | Relationship type (e.g. `association`, `transition`, `message_sync`). |
| `from` | yes | string | `id` of the source element. |
| `to` | yes | string | `id` of the target element. |
| `label` | no | string | Label (association name, event/guard, message name, flow guard, …). |
| `source_multiplicity` | no | string | Multiplicity on the `from` side (e.g. `'1'`, `0..*`). |
| `target_multiplicity` | no | string | Multiplicity on the `to` side. |
| `stereotype` | no | string | Relationship stereotype. |
| `order` | no | integer ≥ 0 | Sequential order for messages (sequence, communication) and flows. |
| `waypoints` | no | list of `{x, y}` | User-edited route points for the connector. Empty means automatic routing. |
| `line_weight` | no | string | `thin`, `normal` or `bold`: stroke width of the line (arrowheads scale with it). Written only when set; unset means automatic: `thin` when both ends sit in the same top-level container, `normal` otherwise. The JSON/MCP field is `lineWeight`. |
| `color` | no | string | Hex line color (e.g. `#d97706`): line, arrowhead and label. Without it the relationship uses the effective color of its source element when rendered; nothing is written to the file. |
| `props` | no | string→string map | Additional properties (e.g. `protocol`, `direction`, `guard`, `branch`). |

#### Colours and abstraction notation

Colour inheritance is a render-time rule (SVG export and canvas): an element without `color` uses the colour of its nearest ancestor (`parent` chain) that has one, and a relationship without `color` uses the effective colour of its source element. Colours set explicitly always win. `flexuml palette <file.md> --name <default|pastel|vivid|colorblind> [--overwrite] [--apply]` (and the GUI palette picker, and the MCP `apply_palette` tool) writes `color` on the top-level containers and on packages nested inside other elements (a lighter or darker shade of the parent's colour, still at least 3:1 on both canvases); every palette colour keeps at least 3:1 contrast on both the light and the dark canvas. Palettes have 8 base colours; with more top-level containers the palette generates further distinct colours (same base hues, shifted hue and lightness, deterministic), so 20 containers get 20 different colours.

UML 2.5 abstraction: an interface is a rectangle with the keyword «interface» (kind `interface`, allowed in class, component, package and C4 code diagrams); an abstract classifier shows an italic name (kind `abstract_class`, stereotype `abstract`, the `abstract: true` field, or `props: {abstract: 'true'}`). Realization is drawn dashed with a hollow triangle, dependency and usage dashed with an open arrow.

## Lenient Reading

The parser accepts hand-written files without being strict about formatting:

- integer or decimal numbers for `x`, `y`, `width`, `height` (`40` and `40.0` are equivalent);
- numbers, booleans, or strings for optional textual fields (`stereotype`, `color`, `parent`, `label`, `source_multiplicity`, `target_multiplicity`, `props`), converted to strings (`1` → `'1'`);
- `locked` as a boolean or the strings `true`/`false`, and `waypoints` as integer or decimal coordinates;
- `order` as a number or numeric string;
- CRLF, CR, or LF line endings and a leading UTF-8 BOM;
- optional fields omitted or explicitly set to `null`;
- single or double quotes, YAML comments, and arbitrary indentation inside the block;
- the `flexuml` block may appear anywhere in the body (it is still removed from the description).

Errors are reported with descriptive messages: missing or invalid front matter, unsupported version, unknown diagram type, missing or unclosed `flexuml` block, invalid YAML in the block, and missing required fields.

> If you edit the file in the GUI's Markdown tab, `type` must remain the type of the open document: to change diagram type, open a new document.

## Validation

After decoding, the application service always validates the diagram with the domain rules (`Diagram::validate` in `crates/flexuml-domain`):

- diagram title and `id` are non-empty;
- element and relationship `id`s are unique;
- every element and relationship has a known `kind` allowed by the diagram type;
- every element with a default name in the catalog has a non-empty `name` (textless nodes may omit it);
- `parent` chains do not form a cycle, and `dag` diagrams do not contain dependency cycles;
- `width` and `height` are finite and between 8 and 20000;
- `x` and `y` are finite;
- `parent`, `from`, and `to` refer to existing elements; an element cannot be its own child;
- self-connections are allowed only for relationships that support them (`allowSelf` in the catalog).

Layout guardrails are checked separately and never block a file from loading: `flexuml validate` and `flexuml check` report geometric problems (nodes closer than 24 units, edges passing through or closer than 24 units to unrelated nodes, 16 units to other edges, overlapping collinear segments) and isolated elements as warnings. Edge crossings are reported as `edge_crossing` warnings that do not fail `--strict` unless `--count-crossings` is passed. Background layers, children with `parent` and `port` elements are exempt. Text and label checks are blocking: `text_truncated` (a name, stereotype, attribute or operation line would be cut with an ellipsis), `label_overlap` (two relationship labels or multiplicity texts collide), `label_over_node` (a relationship text covers an unrelated element), `label_over_own_endpoint` (a text covers the box of its own source or target), `label_over_title` (a text covers the title band of a container) and `container_too_small` (a child, nested container, internal route or internal label lies outside the container, closer to its border than the padding, or inside its title band). Two warnings never fail `--strict`: `edge_over_text` (another relationship's line runs over a label, multiplicity or element name) and `container_too_loose` (a container is much larger than its content needs). Auto-layout lays out containers recursively, bottom-up, sizing each one to its children, internal routes and labels plus padding and a title band, and places every label where it covers no element, title or other text and, when possible, no other line. Text widths use the shared estimate in `flexuml_domain::text`, the same one the SVG exporter uses. See [uml-support.md](uml-support.md) for the exemption list and [mcp.md](mcp.md) for how the editor and AI agents use them.

## Minimal Hand-Written Example

````markdown
---
flexuml: 1
type: usecase
title: Online shopping
---

# Online shopping

Edited by hand.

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

Passing this file to `flexuml validate file.md` (or opening it in the GUI) loads the diagram so it can be edited by dragging elements, adding relationships, or changing the description. On save, FlexUML rewrites the document in the canonical form shown above.

## Element-Specific Properties (`props`)

`props` is a string-to-string map. Renderers and exporters read the keys below; unknown keys are preserved across the round-trip.

| Property | Element/Relationship | Values | Notes |
| --- | --- | --- | --- |
| `operator` | `fragment` | `alt` (default), `opt`, `loop`, `par`, `critical`, `neg`, `ref`, `break`, `assert`, `ignore`, `consider`, `strict` | Combined fragment operator in sequence diagrams. |
| `fragment` | message (sequence) | `id` of a `fragment` element | Places the message inside that combined fragment. |
| `branch` | message (sequence) | 0-based integer | Index into the fragment's `attributes` list: the branch (guard label) the message belongs to. |
| `guard` | message (sequence), transition, flow | condition text | Guard condition, exported in square brackets. |
| `activate` / `deactivate` | message (sequence) | lifeline id | Starts or ends an activation bar on the target lifeline. |
| `orientation` | `partition` (activity) | `horizontal` (default) or `vertical` | Orientation of the swimlane. |
| `protocol` | `communication_path` (deployment), relationships | free text, e.g. `HTTPS` | Shown in the label and in exports. |
| `direction` | `communication_path`, relationships | `forward`, `bidirectional` | Arrow direction. |
| `technology` | C4 elements and relationships | free text, e.g. `Rust, Axum` | Technology label of the C4 element. |
| `shape` | graph and DFD elements | e.g. `hexagon`, `rounded`, `box` | Node shape. |
| `style` | relationships (graph) | e.g. `dashed` | Line style. |

A complete example with the `locked` flag, a relationship with `waypoints` and some `props`:

```yaml
# Other elements (for example `customer-db`) are omitted.
elements:
  - id: order-service
    kind: container
    name: Order service
    x: 120.0
    y: 80.0
    width: 220.0
    height: 120.0
    locked: true
    props:
      technology: Rust
relationships:
  - id: r1
    kind: communication_path
    from: order-service
    to: customer-db
    waypoints:
      - x: 340.0
        y: 140.0
      - x: 420.0
        y: 140.0
    props:
      protocol: HTTPS
      direction: bidirectional
```
