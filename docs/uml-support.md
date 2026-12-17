# UML 2.5 Support

FlexUML covers **all 14 UML 2.5 diagram types** with **52 elements** and **29 relationships** defined in the domain (`crates/flexuml-domain/src/catalog.rs`). The catalog is the **single source of truth**: the UI palette, creation defaults, validation, and `ui/catalog.json` are all derived from it.

To regenerate the JSON catalog from the domain:

```bash
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Summary

| Diagram | `type` | Elements | Relationships | Mermaid export | PlantUML export |
| --- | --- | --- | --- | --- | --- |
| Class diagram | `class` | 5 | 8 | native `classDiagram` | native class diagram |
| Object diagram | `object` | 2 | 2 | `classDiagram` (objects as classes with stereotype/instance) | class diagram with objects |
| Component diagram | `component` | 6 | 6 | `flowchart LR` with component shape | component diagram (`package`/`component`) |
| Composite structure | `composite` | 4 | 4 | `flowchart LR` | component/object diagram with connectors |
| Package diagram | `package` | 3 | 7 | `flowchart LR` with subgraphs for packages | component diagram with `package` |
| Deployment diagram | `deployment` | 6 | 5 | `flowchart LR` with 3D nodes | deployment diagram with `node`/`artifact` |
| Profile diagram | `profile` | 6 | 5 | `classDiagram` with stereotypes | class diagram with profiles/stereotypes |
| Use case diagram | `usecase` | 4 | 5 | `flowchart LR` with actors and use cases | use case diagram with actors and ovals |
| Activity diagram | `activity` | 13 | 2 | `flowchart TD` | activity diagram with partitions and actions |
| State machine | `state` | 9 | 2 | native `stateDiagram-v2` | native state diagram |
| Sequence diagram | `sequence` | 7 | 5 | native `sequenceDiagram` | native sequence diagram |
| Communication diagram | `communication` | 3 | 1 | `flowchart LR` with numbered messages on links | communication/object diagram |
| Interaction overview | `interaction-overview` | 8 | 1 | `flowchart TD` with `ref` nodes | activity diagram with `ref` |
| Timing diagram | `timing` | 3 | 1 | `flowchart LR` (lifelines as subgraphs) | simplified native timing diagram (`robust` + `is`) |

Total: **52 distinct elements** and **29 distinct relationships**, reusable across multiple diagram types.

## Details by Diagram Type

### Class diagram (`class`)

Classes, interfaces, enums and structural relationships.

Default relationship in the palette: `association`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `class` | Class | `NewClass` | 230×150 | yes | foreground |
| `interface` | Interface | `Interface` | 220×130 | yes | foreground |
| `abstract_class` | Abstract class | `AbstractClass` | 230×150 | yes | foreground |
| `enum` | Enumeration | `Enumeration` | 220×140 | yes | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `directed_association` | Directed association | — | yes |
| `aggregation` | Aggregation | — | yes |
| `composition` | Composition | — | yes |
| `generalization` | Generalization | — | no |
| `realization` | Realization | — | no |
| `dependency` | Dependency | — | yes |
| `usage` | Usage | `«use»` | yes |

> **On canvas:** Classes, interfaces, abstract classes, and enums show compartments for stereotype, attributes, and methods. Notes are connected with dependencies or associations.

### Object diagram (`object`)

Instances and links at a specific point in time.

Default relationship in the palette: `link`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `object` | Object | `newObject` | 230×140 | yes | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `link` | Link | — | yes |
| `dependency` | Dependency | — | yes |

> **On canvas:** Objects show their name and slots (`attributes` values); links can have multiplicities and direction.

### Component diagram (`component`)

Components, provided/required interfaces and dependencies.

Default relationship in the palette: `association`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `component` | Component | `Component` | 230×100 | no | foreground |
| `provided_interface` | Provided interface | `Interface` | 110×96 | no | foreground |
| `required_interface` | Required interface | `Interface` | 110×96 | no | foreground |
| `port` | Port | `port` | 54×54 | no | foreground |
| `artifact` | Artifact | `Artifact` | 180×90 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `composition` | Composition | — | yes |
| `dependency` | Dependency | — | yes |
| `realization` | Realization | — | no |
| `usage` | Usage | `«use»` | yes |
| `connector` | Connector | — | yes |

> **On canvas:** Components with ports and provided/required interfaces; connectors link ports or components.

### Composite structure (`composite`)

Structured classifiers, parts, ports and connectors.

Default relationship in the palette: `connector`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `structured_classifier` | Structured classifier | `Classifier` | 300×200 | yes | foreground |
| `part` | Part | `part` | 190×110 | yes | foreground |
| `port` | Port | `port` | 54×54 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `connector` | Connector | — | yes |
| `association` | Association | — | yes |
| `dependency` | Dependency | — | yes |
| `usage` | Usage | `«use»` | yes |

> **On canvas:** Structured classifier with internal parts and ports on the border, connected by connectors.

### Package diagram (`package`)

Packages and dependencies between groups of elements.

Default relationship in the palette: `dependency`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `package` | Package | `Package` | 200×120 | no | foreground |
| `class` | Class | `NewClass` | 230×150 | yes | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `dependency` | Dependency | — | yes |
| `import` | Import | `«import»` | no |
| `access` | Access | `«access»` | no |
| `merge` | Merge | `«merge»` | no |
| `realization` | Realization | — | no |
| `generalization` | Generalization | — | no |
| `association` | Association | — | yes |

> **On canvas:** Packages can contain child elements via `parent`; dependencies can be `import`, `access`, `merge`, or `realization`.

### Deployment diagram (`deployment`)

Nodes, devices, artifacts and communication paths.

Default relationship in the palette: `association`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `node` | Node | `Node` | 220×130 | no | foreground |
| `device` | Device | `Device` | 220×140 | no | foreground |
| `execution_environment` | Execution environment | `Environment` | 220×130 | no | foreground |
| `artifact` | Artifact | `Artifact` | 180×90 | no | foreground |
| `component` | Component | `Component` | 230×100 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `communication_path` | Communication path | — | no |
| `deployment` | Deployment | `«deploy»` | no |
| `dependency` | Dependency | — | yes |
| `manifest` | Manifest | `«manifest»` | no |

> **On canvas:** Nodes, devices, and execution environments can contain artifacts (`parent`); communication paths connect nodes.

### Profile diagram (`profile`)

Profiles, stereotypes and metaclasses to extend UML.

Default relationship in the palette: `extension`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `profile` | Profile | `Profile` | 200×110 | no | foreground |
| `stereotype` | Stereotype | `Stereotype` | 230×140 | yes | foreground |
| `metaclass` | Metaclass | `Metaclass` | 220×120 | yes | foreground |
| `class` | Class | `NewClass` | 230×150 | yes | foreground |
| `package` | Package | `Package` | 200×120 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `extension` | Extension | — | no |
| `generalization` | Generalization | — | no |
| `dependency` | Dependency | — | yes |
| `association` | Association | — | yes |
| `composition` | Composition | — | yes |

> **On canvas:** Profiles with stereotypes and metaclasses; the `extension` relationship means a stereotype extends a metaclass.

### Use case diagram (`usecase`)

Actors, use cases and system boundary.

Default relationship in the palette: `association`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `actor` | Actor | `Actor` | 90×120 | no | foreground |
| `use_case` | Use case | `Use case` | 200×84 | no | foreground |
| `system_boundary` | System boundary | `System` | 480×340 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `include` | Include | `«include»` | no |
| `extend` | Extend | `«extend»` | no |
| `generalization` | Generalization | — | no |
| `dependency` | Dependency | — | yes |

> **On canvas:** The system boundary (`system_boundary`) is a background element; actors and use cases are placed freely on the canvas.

### Activity diagram (`activity`)

Actions, decisions, fork/join, partitions and flows.

Default relationship in the palette: `flow`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `action` | Action | `Action` | 190×70 | no | foreground |
| `initial_node` | Initial node | — | 34×34 | no | foreground |
| `final_node` | Final node | — | 40×40 | no | foreground |
| `flow_final_node` | Flow final | — | 40×40 | no | foreground |
| `decision_node` | Decision | — | 70×70 | no | foreground |
| `merge_node` | Merge | — | 70×70 | no | foreground |
| `fork_node` | Fork | — | 120×12 | no | foreground |
| `join_node` | Join | — | 120×12 | no | foreground |
| `object_node` | Object node | `Object` | 190×70 | no | foreground |
| `partition` | Partition | `Partition` | 420×320 | no | background |
| `send_signal` | Send signal | `Signal` | 190×70 | no | foreground |
| `accept_event` | Accept event | `Event` | 190×70 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `flow` | Control flow | — | yes |
| `object_flow` | Object flow | — | yes |

> **On canvas:** Control nodes (initial/final, decision, fork/join, merge) have no name; partitions are background elements that contain the other elements.

### State machine diagram (`state`)

States, pseudostates and transitions with guards.

Default relationship in the palette: `transition`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `state` | State | `State` | 200×92 | yes | foreground |
| `composite_state` | Composite state | `CompositeState` | 240×130 | yes | foreground |
| `initial_pseudo` | Initial state | — | 32×32 | no | foreground |
| `final_state` | Final state | — | 40×40 | no | foreground |
| `choice_pseudo` | Choice | — | 66×66 | no | foreground |
| `fork_bar` | Fork | — | 120×12 | no | foreground |
| `join_bar` | Join | — | 120×12 | no | foreground |
| `history_pseudo` | History | `H` | 40×40 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `transition` | Transition | — | yes |
| `dependency` | Dependency | — | yes |

> **On canvas:** Pseudostates have no name; composite states and notes are regular elements. Transitions can have a label (event/guard/action).

### Sequence diagram (`sequence`)

Lifelines and messages ordered in time.

Default relationship in the palette: `message_sync`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `lifeline` | Lifeline | `Object` | 170×420 | no | foreground |
| `actor_lifeline` | Actor | `Actor` | 110×420 | no | foreground |
| `boundary_lifeline` | Boundary | `:Boundary` | 150×420 | no | foreground |
| `control_lifeline` | Control | `:Control` | 150×420 | no | foreground |
| `entity_lifeline` | Entity | `:Entity` | 150×420 | no | foreground |
| `fragment` | Combined fragment | `Condition` | 420×220 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `message_sync` | Synchronous message | — | yes |
| `message_async` | Asynchronous message | — | yes |
| `message_reply` | Reply | — | yes |
| `message_create` | Creation | `«create»` | yes |
| `message_destroy` | Destruction | `«destroy»` | yes |

> **On canvas:** Lifelines are ordered by X position; messages are arranged vertically according to `order`. The combined fragment is a background element with `props.operator` (default `alt`).

### Communication diagram (`communication`)

Connected objects with numbered messages.

Default relationship in the palette: `link`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `object` | Object | `newObject` | 230×140 | yes | foreground |
| `actor` | Actor | `Actor` | 90×120 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `link` | Link | — | yes |

> **On canvas:** Objects and actors connected by links; each message is a `link` relationship with a numbered label (e.g. `1: startCheckout()`) and `order` for the number.

### Interaction overview diagram (`interaction-overview`)

Control flows between interactions and decisions.

Default relationship in the palette: `control_flow`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `initial_node` | Initial node | — | 34×34 | no | foreground |
| `final_node` | Final node | — | 40×40 | no | foreground |
| `interaction_use` | Interaction use | `ref: Interaction` | 240×100 | no | foreground |
| `decision_node` | Decision | — | 70×70 | no | foreground |
| `fork_node` | Fork | — | 120×12 | no | foreground |
| `join_node` | Join | — | 120×12 | no | foreground |
| `action` | Action | `Action` | 190×70 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `control_flow` | Control flow | — | yes |

> **On canvas:** Control nodes and `interaction_use` (`ref: ...` references), connected by control flows with optional guards `[condition]`.

### Timing diagram (`timing`)

Timing lifelines and states over time.

Default relationship in the palette: `timing_transition`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `timing_lifeline` | Timing lifeline | `Line` | 620×64 | no | background |
| `timing_state` | State over time | `State` | 150×44 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `timing_transition` | State transition | — | yes |

> **On canvas:** Lanes (`timing_lifeline`) are background elements; each `timing_state` belongs to the lane indicated by `parent` and is as wide as the state duration on the time axis.

## Canvas and Export Notes

- **Canvas**: rendering is vector SVG with pan/zoom viewport; background elements (`system_boundary`, `partition`, `fragment`, `timing_lifeline`) are drawn below other elements and relationships; relationship labels live on a top layer so they stay readable above shapes.
- **Containment**: an element's `parent` field binds it to a container (boundary, partition, composite state, fragment, timing lane). Moving the container also moves its children.
- **Combined fragments**: sequence diagrams draw the fragment with the chosen operator (`alt`, `opt`, `loop`, `par`, `critical`, `neg`, `ref`, `break`, `assert`, `ignore`, `consider`, `strict`). In Mermaid/PlantUML export the fragment is documented as a comment (`%% ...` / `' ...`) and messages are exported in sequence; no `alt ... end` block is generated.
- **Sequence diagrams**: vertical message order depends on `order` (0-based, ascending); if `order` is missing, the order in the `relationships` array is used. Reply messages use a dashed arrow, asynchronous messages use an open arrowhead, and `create`/`destroy` use the default `«create»`/`«destroy»` labels.
- **Timing diagrams**: states are colored rectangles along the lane; width represents duration. PlantUML export uses `robust` + `@time ... is ...` syntax; Mermaid export approximates it with a flowchart.
- **Activity and interaction overview diagrams**: control flows are arrows; guards are labels in square brackets (e.g. `[valid]`); a decision node's text is the element name.
- **Communication diagrams**: each message is a `link` relationship between objects/actors with a label in the `N: message` format (the number is `order + 1` when not specified in the text).
- **Colors**: the `color` field (hex, e.g. `#6366f1`) tints the shape; Mermaid/PlantUML exports apply the same colors where supported.
- **Stereotypes**: displayed as `«stereotype»` on the canvas and exported as `<<stereotype>>`.
