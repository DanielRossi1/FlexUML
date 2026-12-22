# UML 2.5 Support

FlexUML covers **22 diagram types** (the **14 UML 2.5 diagrams**, the **4 C4 diagrams**, a **DAG** diagram, a **data flow diagram** (DFD), a **generic graph** and an **AI architecture** diagram) with **79 elements** and **42 relationships** defined in the domain (`crates/flexuml-domain/src/catalog.rs`). The catalog is the **single source of truth**: the UI palette, creation defaults, validation, and `ui/catalog.json` are all derived from it.

To regenerate the JSON catalog from the domain:

```bash
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Summary

| Diagram | `type` | Elements | Relationships | Mermaid export | PlantUML export |
| --- | --- | --- | --- | --- | --- |
| Class diagram | `class` | 6 | 11 | native `classDiagram` (packages as `namespace`) | native class diagram with nested `package` |
| Object diagram | `object` | 2 | 2 | `classDiagram` (objects as classes with stereotype/instance) | class diagram with objects |
| Component diagram | `component` | 9 | 8 | `flowchart LR` with component shape | component diagram (`package`/`component`) |
| Composite structure | `composite` | 4 | 4 | `flowchart LR` | component/object diagram with connectors |
| Package diagram | `package` | 6 | 11 | `flowchart LR` with subgraphs for packages | component diagram with `package` and class classifiers |
| Deployment diagram | `deployment` | 9 | 5 | `flowchart LR` with 3D nodes | deployment diagram with `node`/`artifact` |
| Profile diagram | `profile` | 6 | 5 | `classDiagram` with stereotypes | class diagram with profiles/stereotypes |
| Use case diagram | `usecase` | 4 | 5 | `flowchart LR` with actors and use cases | use case diagram with actors and ovals |
| Activity diagram | `activity` | 13 | 3 | `flowchart TD` | activity diagram with partitions and actions |
| State machine diagram | `state` | 10 | 3 | native `stateDiagram-v2` | native state diagram |
| Sequence diagram | `sequence` | 8 | 5 | native `sequenceDiagram` | native sequence diagram |
| Communication diagram | `communication` | 3 | 1 | `flowchart LR` with numbered messages on links | communication/object diagram |
| Interaction overview diagram | `interaction-overview` | 8 | 1 | `flowchart TD` with `ref` nodes | activity diagram with `ref` |
| Timing diagram | `timing` | 3 | 1 | `flowchart LR` (lifelines as subgraphs) | simplified native timing diagram (`robust` + `is`) |
| C4 context diagram | `c4-context` | 5 | 3 | native `C4Context` (Mermaid C4) | PlantUML shapes with C4 stereotypes (`<<person>>`, `<<system>>`) |
| C4 container diagram | `c4-container` | 7 | 3 | native `C4Container` (Mermaid C4) | PlantUML shapes with C4 stereotypes (`<<container>>`) |
| C4 component diagram | `c4-component` | 7 | 3 | native `C4Component` (Mermaid C4) | PlantUML component shapes with C4 stereotypes |
| C4 code diagram | `c4-code` | 6 | 8 | `classDiagram` | class diagram with C4 components |
| DAG / pipeline diagram | `dag` | 4 | 1 | `flowchart LR` with input/output terminals | card shapes with `<<input>>`/`<<output>>` |
| Data flow diagram | `dfd` | 4 | 1 | `flowchart LR` with DFD shapes (process, store, entity) | rectangles, database and actor shapes |
| Generic graph | `graph` | 3 | 3 | `flowchart` with groups as subgraphs | group and node shapes with custom colors |
| AI architecture | `ai-architecture` | 11 | 5 | `flowchart LR` with boundaries (and agents holding parts) as subgraphs | component diagram with `<<agent>>`, `<<model>>`, ... stereotypes |

Total: **79 distinct elements** and **42 distinct relationships**, reusable across multiple diagram types.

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
| `package` | Package | `Package` | 200×120 | no | foreground |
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
| `import` | Import | `«import»` | no |
| `access` | Access | `«access»` | no |
| `merge` | Merge | `«merge»` | no |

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
| `component` | Component | `Component` | 230×100 | yes (details) | foreground |
| `interface` | Interface | `Interface` | 220×130 | yes | foreground |
| `provided_interface` | Provided interface | `Interface` | 110×96 | no (label under circle) | foreground |
| `required_interface` | Required interface | `Interface` | 110×96 | no (label under circle) | foreground |
| `port` | Port | `port` | 54×54 | no | foreground |
| `artifact` | Artifact | `Artifact` | 180×90 | no | foreground |
| `package` | Package | `Package` | 200×120 | no | foreground |
| `architecture_boundary` | Architectural boundary | `Boundary` | 560×380 | no | background |
| `system_boundary` | System boundary | `System` | 480×340 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `composition` | Composition | — | yes |
| `dependency` | Dependency | — | yes |
| `realization` | Realization | — | no |
| `generalization` | Generalization | — | no |
| `usage` | Usage | `«use»` | yes |
| `connector` | Connector | — | yes |
| `interface_provided` | Provided interface | — | no |
| `interface_required` | Required interface | — | no |

> **Details:** a `component` with `attributes` shows them in a compartment under the name, separated by a line (for example file or module, owner). Without attributes the component is a plain box. Provided and required interfaces print their name in a wrapped label under the circle; grow the element height when the label has more lines.
>
> **On canvas:** Components with ports and provided/required interfaces (`interface_provided`, `interface_required`); connectors link ports or components. Architectural boundaries (`architecture_boundary`) and system boundaries (`system_boundary`) are background layers, and packages or components nest through `parent`.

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
| `interface` | Interface | `Interface` | 220×130 | yes | foreground |
| `abstract_class` | Abstract class | `AbstractClass` | 230×150 | yes | foreground |
| `enum` | Enumeration | `Enumeration` | 220×140 | yes | foreground |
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
| `directed_association` | Directed association | — | yes |
| `aggregation` | Aggregation | — | yes |
| `composition` | Composition | — | yes |
| `usage` | Usage | `«use»` | yes |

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
| `container` | Deployment container | `Container` | 260×170 | no | foreground |
| `process` | Process | `Process` | 200×130 | no | foreground |
| `artifact` | Artifact | `Artifact` | 180×90 | no | foreground |
| `component` | Component | `Component` | 230×100 | yes (details) | foreground |
| `architecture_boundary` | Architectural boundary | `Boundary` | 560×380 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `association` | Association | — | yes |
| `communication_path` | Communication path | — | no |
| `deployment` | Deployment | `«deploy»` | no |
| `dependency` | Dependency | — | yes |
| `manifest` | Manifest | `«manifest»` | no |

> **On canvas:** Nodes, devices, and execution environments can contain artifacts and components (`parent`); `communication_path` connects nodes and shows `props.protocol` and `props.direction` in its label.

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
| `exception_handler` | Exception handler | — | no |

> **On canvas:** Control nodes (initial/final, decision, fork/join, merge) have no name; partitions are background swimlanes that contain the other elements, and `props.orientation` selects the lane direction. Object flows and control flows connect the nodes, and `exception_handler` links an action to its handler.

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
| `state_region` | Concurrent region | `Region` | 280×180 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `transition` | Transition | — | yes |
| `dependency` | Dependency | — | yes |
| `exception_handler` | Exception handler | — | no |

> **On canvas:** Pseudostates have no name; composite states hold `state_region` children for concurrent regions; transitions can have a label (event/guard/action) and an `exception_handler` relationship links a state to its handler. Composite states and notes are regular elements.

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
| `activation` | Activation bar | — | 14×90 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `message_sync` | Synchronous message | — | yes |
| `message_async` | Asynchronous message | — | yes |
| `message_reply` | Reply | — | yes |
| `message_create` | Creation | `«create»` | yes |
| `message_destroy` | Destruction | `«destroy»` | yes |

> **On canvas:** Lifelines are ordered by X position; messages are arranged vertically according to `order`. Combined fragments are background elements (`fragment`) whose `props.operator` selects `alt` (default), `opt`, `loop`, `par` and the other operators; nested fragments use `parent`, and branch labels come from the fragment's `attributes`. Messages can carry `props.fragment`, `props.branch` and `props.guard`, and `props.activate`/`props.deactivate` name the lifeline whose activation starts or ends. An `activation` is a bar on a lifeline (`parent` = the lifeline, y span = activity).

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

### C4 context diagram (`c4-context`)

People, software systems and external dependencies at the C4 context level.

Default relationship in the palette: `c4_uses`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `c4_person` | Person | `Person` | 220×120 | no | foreground |
| `c4_system` | Software system | `Software System` | 260×130 | no | foreground |
| `c4_external_system` | External system | `External System` | 240×120 | no | foreground |
| `system_boundary` | System boundary | `System` | 480×340 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `c4_uses` | Uses | — | no |
| `c4_contains` | Contains | — | no |
| `dependency` | Dependency | — | yes |

> **On canvas:** `system_boundary` is the background boundary of the system in scope; `c4_contains` links a boundary to the elements inside it, and `c4_uses` describes a relationship. `props.technology` sets the technology text of a C4 element in the exports.

### C4 container diagram (`c4-container`)

Containers, applications and data stores that make up a software system.

Default relationship in the palette: `c4_uses`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `c4_person` | Person | `Person` | 220×120 | no | foreground |
| `c4_container` | C4 container | `Container` | 250×130 | no | foreground |
| `c4_database` | Database / data store | `Database` | 220×120 | no | foreground |
| `c4_external_system` | External system | `External System` | 240×120 | no | foreground |
| `c4_system` | Software system | `Software System` | 260×130 | no | foreground |
| `system_boundary` | System boundary | `System` | 480×340 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `c4_uses` | Uses | — | no |
| `c4_contains` | Contains | — | no |
| `dependency` | Dependency | — | yes |

> **On canvas:** Containers and databases sit inside a `system_boundary` (children via `parent`); `c4_uses` relationships show the calls between them. `props.technology` sets the technology of each container.

### C4 component diagram (`c4-component`)

Components inside a container and their collaborations.

Default relationship in the palette: `c4_uses`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `c4_person` | Person | `Person` | 220×120 | no | foreground |
| `c4_container` | C4 container | `Container` | 250×130 | no | foreground |
| `c4_component` | C4 component | `Component` | 230×110 | yes | foreground |
| `c4_database` | Database / data store | `Database` | 220×120 | no | foreground |
| `c4_external_system` | External system | `External System` | 240×120 | no | foreground |
| `system_boundary` | System boundary | `System` | 480×340 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `c4_uses` | Uses | — | no |
| `c4_contains` | Contains | — | no |
| `dependency` | Dependency | — | yes |

> **On canvas:** Components (`c4_component`) are placed inside a `c4_container` through `parent`; the surrounding containers and external systems are shown for context.

### C4 code diagram (`c4-code`)

Classes, interfaces and code elements inside a component.

Default relationship in the palette: `c4_uses`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `c4_component` | C4 component | `Component` | 230×110 | yes | foreground |
| `c4_code` | C4 code element | `CodeElement` | 230×130 | yes | foreground |
| `class` | Class | `NewClass` | 230×150 | yes | foreground |
| `interface` | Interface | `Interface` | 220×130 | yes | foreground |
| `enum` | Enumeration | `Enumeration` | 220×140 | yes | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `c4_uses` | Uses | — | no |
| `association` | Association | — | yes |
| `directed_association` | Directed association | — | yes |
| `aggregation` | Aggregation | — | yes |
| `composition` | Composition | — | yes |
| `generalization` | Generalization | — | no |
| `realization` | Realization | — | no |
| `dependency` | Dependency | — | yes |

> **On canvas:** Uses the same class-style compartments and relationships as the class diagram, plus `c4_uses` to connect back to the C4 component.

### DAG / pipeline diagram (`dag`)

Directed acyclic graph of tasks, inputs, outputs and dependencies.

Default relationship in the palette: `dag_dependency`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `dag_input` | Input | `Input` | 170×70 | no | foreground |
| `dag_node` | Task / node | `Task` | 190×80 | no | foreground |
| `dag_output` | Output | `Output` | 170×70 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `dag_dependency` | Dependency | — | no |

> **On canvas:** Inputs and outputs are terminal nodes, and `dag_dependency` arrows show the dependencies between nodes. Dependency cycles are rejected by validation (Kahn's algorithm).

### Data flow diagram (`dfd`)

Processes, data stores, external entities and data flows.

Default relationship in the palette: `data_flow`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `dfd_process` | Process | `Process` | 190×100 | no | foreground |
| `dfd_data_store` | Data store | `Data Store` | 200×80 | no | foreground |
| `dfd_external_entity` | External entity | `External Entity` | 180×90 | no | foreground |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `data_flow` | Data flow | — | yes |

> **On canvas:** Processes, data stores and external entities are regular elements; `data_flow` arrows connect them and can carry a label.

### Generic graph (`graph`)

Customizable nodes, groups and relationships with configurable shapes and styles.

Default relationship in the palette: `graph_edge`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `graph_node` | Graph node | `Node` | 180×90 | no | foreground |
| `graph_group` | Group / cluster | `Group` | 400×300 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection |
| --- | --- | --- | --- |
| `graph_edge` | Directed edge | — | yes |
| `graph_link` | Undirected edge | — | yes |
| `dependency` | Dependency | — | yes |

> **On canvas:** `graph_group` is a background cluster that contains nodes via `parent`; `props.shape`, `props.color` and `props.style` customize nodes and edges. `graph_link` is an undirected link, `graph_edge` a directed one.

### AI architecture (`ai-architecture`)

LLM applications, RAG and agents: models, tools, knowledge, memory and guardrails. It describes the run-time architecture of an application. The ML training lifecycle is out of scope.

Default relationship in the palette: `ai_invokes`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `actor` | Actor (a human) | `Actor` | 90×120 | no | foreground |
| `component` | Component (application or service) | `Component` | 230×100 | yes | foreground |
| `ai_agent` | Agent | `Agent` | 210×100 | no | foreground |
| `ai_model` | Model | `Model` | 200×90 | no | foreground |
| `ai_tool` | Tool | `Tool` | 200×90 | no | foreground |
| `ai_knowledge_store` | Knowledge store | `Knowledge store` | 200×110 | no | foreground |
| `ai_data_source` | Data source | `Data source` | 200×90 | no | foreground |
| `ai_memory` | Memory | `Memory` | 200×96 | no | foreground |
| `ai_guardrail` | Guardrail | `Guardrail` | 200×90 | no | foreground |
| `architecture_boundary` | Architectural boundary (trust boundary) | `Boundary` | 560×380 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection | Line |
| --- | --- | --- | --- | --- |
| `ai_invokes` | Invokes (a model, agent, service or tool) | — | no | solid, open arrow |
| `ai_retrieves` | Retrieves | `«retrieve»` | no | dashed, open arrow |
| `ai_delegates` | Delegates (agent to agent) | `«delegate»` | no | dashed, filled arrow |
| `data_flow` | Data flow | — | yes | solid, filled arrow |
| `ai_guards` | Guards / evaluates | `«guard»` | no | dotted, open arrow |

Put vendors and products in `props`, never in the kind: `provider`, `model`, `protocol` (`mcp`, `a2a`, `http`), `role`, `sensitivity` (data classification). A relationship's `protocol` is shown in its label. Element properties are stored but not drawn.

An agent can contain its tools and memory through `parent`. `validate`, `check-all` and the MCP tools report two design warnings that never block: a delegation whose ends are not both agents, and an agent whose internals are modelled but that reaches no model.

## Canvas and Export Notes

- **Canvas**: rendering is vector SVG with pan/zoom viewport; background elements (`architecture_boundary`, `system_boundary`, `partition`, `fragment`, `timing_lifeline`, `graph_group`, `state_region`) are drawn below other elements and relationships; relationship labels live on a top layer so they stay readable above shapes.
- **Layout guardrails**: nodes keep at least 24 units from each other, relationships keep 24 units from unrelated nodes and never pass through them, parallel relationship segments keep 16 units apart, and crossings are reported as warnings. Containers, background layers, children (`parent`) and `port` elements are exempt. See [mcp.md](mcp.md) and the README for the `validate`/`layout` commands.
- **Locked elements and waypoints**: `locked: true` protects an element from moves, resizes and auto-layout. `waypoints` store the route points of a relationship. `locked: true` on a relationship freezes its route (never re-routed automatically) and `source_side` / `target_side` pin the side it leaves from and arrives at.
- **Containment**: an element's `parent` field binds it to a container (boundary, partition, composite state, fragment, timing lane, C4 boundary, graph group). Moving the container also moves its children.
- **Combined fragments**: sequence diagrams draw the fragment with the chosen operator (`alt`, `opt`, `loop`, `par`, `critical`, `neg`, `ref`, `break`, `assert`, `ignore`, `consider`, `strict`). Mermaid and PlantUML exports emit the matching block (`alt`/`opt`/`loop`/`par`/... ending with `end`), with branch labels as guards.
- **Sequence diagrams**: vertical message order depends on `order` (0-based, ascending); if `order` is missing, the order in the `relationships` array is used. Reply messages use a dashed arrow, asynchronous messages use an open arrowhead, and `create`/`destroy` use the default `«create»`/`«destroy»` labels.
- **Timing diagrams**: states are colored rectangles along the lane; width represents duration. PlantUML export uses `robust` + `@time ... is ...` syntax; Mermaid export approximates it with a flowchart.
- **Activity and interaction overview diagrams**: control flows are arrows; guards are labels in square brackets (e.g. `[valid]`); a decision node's text is the element name.
- **Communication diagrams**: each message is a `link` relationship between objects/actors with a label in the `N: message` format (the number is `order + 1` when not specified in the text).
- **Colors**: the `color` field (hex, e.g. `#6366f1`) tints the shape; Mermaid/PlantUML exports apply the same colors where supported.
- **Adapter properties (`props`)**: free-form string map used by renderers and exporters. Recognized keys include `operator`, `fragment`, `branch`, `guard`, `activate`, `deactivate` (sequence), `orientation` (activity partitions), `protocol`, `direction` (communication paths), `technology` (C4 and other elements), `shape`, `style` and `color` (graph and DFD styling).
- **Stereotypes**: displayed as `«stereotype»` on the canvas and exported as `<<stereotype>>`.
