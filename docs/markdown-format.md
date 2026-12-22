# FlexUML Markdown Format

FlexUML saves every diagram as a regular `.md` file: **readable Markdown** with a structured data block. The file is the source of truth for the diagram, and the round-trip is **two-way and lossless**:

- the GUI edits the model and rewrites the file.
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
| `type` | yes | Diagram type: one of the 23 ids listed in [uml-support.md](uml-support.md#summary) (for example `class`, `sequence`, `c4-context`, `dag`, `dfd`, `graph`). |
| `title` | yes | Diagram title (string, may be empty in the file, the domain requires it to be non-empty). |

Optional metadata and export switches (all omitted from the file when empty or at their default):

| Field | Description |
| --- | --- |
| `subtitle` | Second line under the centred title in SVG/PNG/PDF exports. |
| `project`, `author`, `organization`, `version`, `status`, `date` | Rows of the title block. Plain scalars need no quotes (`version: 1.2`, `date: 2026-01-31`). Empty rows are not drawn. |
| `frame` | `false` hides the UML 2.5 frame and its name tag (`cmp Name`, `class Name`, `sd Name`, ...). Default `true`. |
| `showTitle` | `false` hides the centred title. Default `true`. |
| `titleBlock` | `false` hides the title block at the bottom right. Default `true`. |

Layout spacing is a property of the document, so the app, the CLI, MCP and CI checks agree on the same diagram. It is a `layout` mapping in the front matter, written only when set (absent means the defaults). A missing key falls back to its default and values must be numbers between 4 and 200 (anything else is rejected):

```yaml
layout:
  nodeSpacing: 24      # minimum distance between nodes (default 24)
  nodeClearance: 24    # minimum clearance between a route and an unrelated node (default 24)
  edgeClearance: 32    # minimum distance between parallel routes (default 16)
```

Changing the values changes how relationships are routed and checked. Re-run `flexuml route <file> --apply` (or edit them in the app, which re-routes automatically) to refresh the stored waypoints. CLI flags `--node-margin`, `--edge-margin`, `--edge-edge-margin` override the document for one run.

The title block also shows the file name, the file modification date (or the date of export) when `date` is empty, and the FlexUML version. Author, organization and project fall back to the profile saved in the app settings when the diagram leaves them empty. The profile is never written into the file. Front matter fields that FlexUML does not know are ignored when the file is loaded, and they are not kept when the file is saved. To keep your own notes in the file, write them in the free description below the title, which is kept on save.

### 2. Markdown Body

The body contains the title as the first `# Title` heading, then the **free-form description** (any Markdown: paragraphs, lists, links), and finally the ```` ```flexuml ```` block.

- When reading, the first `# ...` heading is removed from the description. All remaining text outside the `flexuml` block becomes the diagram's `description` field (leading and trailing whitespace trimmed).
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
| `waypoints` | no | list of `{x, y}` | Route points for the connector. Empty means automatic routing. The app may recompute the waypoints of an unlocked relationship (moves, re-route, auto-layout, spacing changes). A locked one keeps them. |
| `locked` | no | boolean | `true` freezes the route: moves, settle, re-route, spacing changes and auto-layout never recompute its waypoints (it still keeps other routes away). When an end element moves alone only the first or last waypoint follows it. When both ends move together the whole route travels with them. The checker still reports problems on it. Written only when `true`. |
| `source_side` / `target_side` | no | string | `top`, `right`, `bottom` or `left`: the side of the source element the route leaves from and of the target element it arrives at. Written only when set. Unset means automatic. When no route exists with the requested side the route falls back to automatic ports, the value is kept and `edge_side_ignored` (a warning) reports it. The JSON/MCP fields are `sourceSide` and `targetSide` (also accepted in the file). |
| `line_weight` | no | string | `thin`, `normal` or `bold`: stroke width of the line (arrowheads scale with it). Written only when set. Unset means automatic: `thin` when both ends sit in the same top-level container, `normal` otherwise. The JSON/MCP field is `lineWeight`. |
| `color` | no | string | Hex line color (e.g. `#d97706`): line, arrowhead and label. Without it the relationship uses the effective color of its source element when rendered. Nothing is written to the file. |
| `props` | no | string→string map | Additional properties (e.g. `protocol`, `direction`, `guard`, `branch`). |

#### Colours and abstraction notation

Colour inheritance is a render-time rule (SVG export and canvas): an element without `color` uses the colour of its nearest ancestor (`parent` chain) that has one, and a relationship without `color` uses the effective colour of its source element. Colours set explicitly always win. `flexuml palette <file.md> --name <default|pastel|vivid|colorblind> [--overwrite] [--apply]` (and the GUI palette picker, and the MCP `apply_palette` tool) writes `color` on the top-level containers and on packages nested inside other elements (a lighter or darker shade of the parent's colour, still at least 3:1 on both canvases). Every palette colour keeps at least 3:1 contrast on both the light and the dark canvas. Palettes have 8 base colours. With more top-level containers the palette generates further distinct colours (same base hues, shifted hue and lightness, deterministic), so 20 containers get 20 different colours.

UML 2.5 abstraction: an interface is a rectangle with the keyword «interface» (kind `interface`, allowed in class, component, package and C4 code diagrams). An abstract classifier shows an italic name (kind `abstract_class`, stereotype `abstract`, the `abstract: true` field, or `props: {abstract: 'true'}`). Realization is drawn dashed with a hollow triangle, dependency and usage dashed with an open arrow.

## Lenient Reading

The parser accepts hand-written files without being strict about formatting:

- integer or decimal numbers for `x`, `y`, `width`, `height` (`40` and `40.0` are equivalent).
- numbers, booleans, or strings for optional textual fields (`stereotype`, `color`, `parent`, `label`, `source_multiplicity`, `target_multiplicity`, `props`), converted to strings (`1` → `'1'`).
- `locked` as a boolean or the strings `true`/`false`, and `waypoints` as integer or decimal coordinates.
- `order` as a number or numeric string.
- CRLF, CR, or LF line endings and a leading UTF-8 BOM.
- optional fields omitted or explicitly set to `null`.
- single or double quotes, YAML comments, and arbitrary indentation inside the block.
- the `flexuml` block may appear anywhere in the body (it is still removed from the description).

Errors are reported with descriptive messages: missing or invalid front matter, unsupported version, unknown diagram type, missing or unclosed `flexuml` block, invalid YAML in the block, and missing required fields.

> If you edit the file in the GUI's Markdown tab, `type` must remain the type of the open document: to change diagram type, open a new document.

## Validation

After decoding, the application service always validates the diagram with the domain rules (`Diagram::validate` in `crates/flexuml-domain`):

- diagram title and `id` are non-empty.
- element and relationship `id`s are unique.
- every element and relationship has a known `kind` allowed by the diagram type.
- every element with a default name in the catalog has a non-empty `name` (textless nodes may omit it).
- `parent` chains do not form a cycle, and `dag` diagrams do not contain dependency cycles.
- `width` and `height` are finite and between 8 and 20000.
- `x` and `y` are finite.
- `parent`, `from`, and `to` refer to existing elements. An element cannot be its own child.
- self-connections are allowed only for relationships that support them (`allowSelf` in the catalog).

Layout guardrails are checked separately and never block a file from loading: `flexuml validate` and `flexuml check` report geometric problems (nodes closer than 24 units, edges passing through or closer than 24 units to unrelated nodes, 16 units to other edges, overlapping collinear segments) and isolated elements. Isolated elements fail `--strict` unless `--no-isolated` is passed. A route that runs parallel to the visible border of a container (a package's body starts below its tab) closer than 16 units is reported as `edge_along_border` and blocks like the other edge rules. A terminal segment shorter than 24 units (`edge_short_stub`, except a straight run between facing ports) and a leg shorter than 8 units between two parallel segments (`edge_jog`) a route that ignores a requested `source_side` or `target_side` (`edge_side_ignored`) and a route that crosses the border of a container more often than its ends need (`edge_reenters_container`: it leaves and re-enters a container) are warnings that never fail `--strict`. A route end that does not lie on the outline its element actually draws (ellipse, diamond, circle, port square, actor figure and so on, from below, the name written under a figure counts as part of it) is reported as `edge_end_detached` and blocks. Routes that share a port, interface, round node or actor too small for the usual spacing are fanned out inside the figure and part to the full distance after their first segment. The 16-unit rule is not applied within the node margin of an element both routes attach to, though two of them may never run along one line. Self-loops are routed on a free side of their element and obey the same edge rules. Edge crossings are reported as `edge_crossing` warnings that do not fail `--strict` unless `--count-crossings` is passed. Background layers, children with `parent` and `port` elements are exempt. Text and label checks are blocking: `text_truncated` (a name, stereotype, attribute or operation line would be cut with an ellipsis), `label_overlap` (two relationship labels or multiplicity texts collide), `label_over_node` (a relationship text covers an unrelated element), `label_over_own_endpoint` (a text covers the box of its own source or target), `label_over_title` (a text covers the title band of a container) and `container_too_small` (a child, nested container, internal route or internal label lies outside the container, closer to its border than the padding, or inside its title band). Three warnings never fail `--strict`: `label_over_border` (a relationship label straddles the border of a container or boundary), `edge_over_text` (another relationship's line runs over a label, multiplicity or element name) and `container_too_loose` (a container is much larger than its content needs). Auto-layout lays out containers recursively, bottom-up, sizing each one to its children, internal routes and labels plus padding and a title band, and places every label where it covers no element, title or other text and, when possible, no other line. Text widths use the shared estimate in `flexuml_domain::text`, the same one the SVG exporter uses. See [uml-support.md](uml-support.md) for the exemption list and [mcp.md](mcp.md) for how the editor and AI agents use them.

### Layout issue kinds

Every layout issue has a `kind` id, printed by `validate`, `check` and `check-all` and returned in the JSON reports. The Blocking column shows whether the issue fails `--strict`. The distances in the table are the defaults, which the front matter `layout:` block or the margin flags can change.

| Kind | Blocking | Meaning |
| --- | --- | --- |
| `node_overlap` | yes | Two elements overlap. |
| `node_too_close` | yes | Two elements are closer than the node margin (24 units). |
| `edge_through_node` | yes | A route passes through an unrelated element. |
| `edge_near_node` | yes | A route is closer than the edge margin (24 units) to an unrelated element. |
| `edge_along_border` | yes | A route runs parallel to a container border closer than 16 units. |
| `edge_overlap` | yes | Two relationships share a stretch of their route. |
| `edge_too_close` | yes | Two parallel routes are closer than 16 units. |
| `edge_end_detached` | yes | A route end does not touch the outline its element draws. |
| `isolated_element` | yes | An element has no relationship. Pass `--no-isolated` to skip this check. |
| `text_truncated` | yes | A name, stereotype, attribute or operation line would be cut with an ellipsis. |
| `label_overlap` | yes | Two relationship labels or multiplicity texts collide. |
| `label_over_node` | yes | A relationship text covers an unrelated element. |
| `label_over_own_endpoint` | yes | A text covers the box of its own source or target. |
| `label_over_title` | yes | A text covers the title band of a container. |
| `container_too_small` | yes | Content lies outside a container, closer to its border than the padding, or inside its title band. |
| `edge_crossing` | no | Two routes cross. It blocks only with `--count-crossings`. |
| `edge_short_stub` | no | A terminal segment is shorter than 24 units, except a straight run between facing ports. |
| `edge_jog` | no | A leg shorter than 8 units lies between two parallel segments. |
| `edge_side_ignored` | no | A requested `source_side` or `target_side` is not honoured. |
| `edge_reenters_container` | no | A route leaves and re-enters a container more often than its ends need. |
| `edge_along_band` | no | A route runs lengthwise inside the title band of a container it does not attach to. |
| `edge_over_text` | no | A route runs over a label, multiplicity or element name of another relationship. |
| `label_over_border` | no | A relationship label straddles the border of a container or boundary. |
| `container_too_loose` | no | A container is much larger than its content needs. |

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

`props` is a string-to-string map. Renderers and exporters read the keys below. Unknown keys are preserved across the round-trip.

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
| `style` | relationships (graph) | e.g. `dashed` | Line style. Superseded by `stroke_style` when both are set. |
| `fill`, `stroke`, `shadow`, `radius`, `text_color`, ... | elements and relationships | see [Styles](uml-support.md#styles) | Style keys of every diagram. |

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

## Styles

Style keys go in `props` of any element or relationship, in any diagram. Values are strings. An invalid value is ignored and reported as a design warning. The full list is in [uml-support.md](uml-support.md#styles).

```yaml
elements:
  - id: conv1
    kind: nn_conv
    name: Conv
    props:
      params: 3×3, s=2
      dims: 64×112×112
      fill: '#dbeafe'
      shadow: strong
      shape: pill
relationships:
  - id: skip1
    kind: nn_skip
    from: input
    to: conv1
    props:
      stroke_style: dotted
      arrow_end: diamond
      radius: '20'
```

## Math text

Names, labels, `params` and `dims` accept subscripts with `_{...}`, superscripts with `^{...}` and Greek or math symbols by their LaTeX name. The braces are required, so `user_id` stays as it is. The full rules are in [uml-support.md](uml-support.md#math-text).

```yaml
elements:
  - id: encoder
    kind: nn_module
    name: Encoder h_{t} = \sigma(W^{(t)} x_{t})
    props:
      params: \mathbb{R}^{d_{model}}
```

## Images

Pictures are part of the document. The `images` key sits last in the `flexuml` block and maps an id to a base64 data URI. Nothing reads a path or a URL: a picture is always embedded. An `image` element, or a `nn_tensor`, shows the picture named by its `image` prop. Only the pictures that some element uses are written.

```yaml
elements:
  - id: photo
    kind: image
    name: Sample photo
    x: 0.0
    y: 0.0
    width: 200.0
    height: 150.0
    props:
      image: img1
      fit: cover
images:
  img1: data:image/png;base64,iVBORw0KGgoAAAANSUhEUg...
```

The data is cut short here. Types, size limits and the other picture props are in [uml-support.md](uml-support.md#image-element).
