# UML 2.5 Support

FlexUML covers **23 diagram types** (the **14 UML 2.5 diagrams**, the **4 C4 diagrams**, a **DAG** diagram, a **data flow diagram** (DFD), a **generic graph**, an **AI architecture** diagram and a **neural architecture** diagram) with **98 elements** and **48 relationships** defined in the domain (`crates/flexuml-domain/src/catalog.rs`). The catalog is the **single source of truth**: the UI palette, creation defaults, validation, and `ui/catalog.json` are all derived from it.

To regenerate the JSON catalog from the domain:

```bash
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Summary

| Diagram | `type` | Elements | Relationships | Mermaid export | PlantUML export |
| --- | --- | --- | --- | --- | --- |
| Class diagram | `class` | 7 | 11 | native `classDiagram` (packages as `namespace`) | native class diagram with nested `package` |
| Object diagram | `object` | 3 | 2 | `classDiagram` (objects as classes with stereotype/instance) | class diagram with objects |
| Component diagram | `component` | 11 | 9 | `flowchart LR` with component shape | component diagram (`package`/`component`) |
| Composite structure | `composite` | 5 | 4 | `flowchart LR` | component/object diagram with connectors |
| Package diagram | `package` | 7 | 11 | `flowchart LR` with subgraphs for packages | component diagram with `package` and class classifiers |
| Deployment diagram | `deployment` | 10 | 5 | `flowchart LR` with 3D nodes | deployment diagram with `node`/`artifact` |
| Profile diagram | `profile` | 7 | 5 | `classDiagram` with stereotypes | class diagram with profiles/stereotypes |
| Use case diagram | `usecase` | 5 | 5 | `flowchart LR` with actors and use cases | use case diagram with actors and ovals |
| Activity diagram | `activity` | 14 | 3 | `flowchart TD` | activity diagram with partitions and actions |
| State machine diagram | `state` | 11 | 3 | native `stateDiagram-v2` | native state diagram |
| Sequence diagram | `sequence` | 9 | 5 | native `sequenceDiagram` | native sequence diagram |
| Communication diagram | `communication` | 4 | 1 | `flowchart LR` with numbered messages on links | communication/object diagram |
| Interaction overview diagram | `interaction-overview` | 9 | 1 | `flowchart TD` with `ref` nodes | activity diagram with `ref` |
| Timing diagram | `timing` | 4 | 1 | `flowchart LR` (lifelines as subgraphs) | simplified native timing diagram (`robust` + `is`) |
| C4 context diagram | `c4-context` | 6 | 3 | native `C4Context` (Mermaid C4) | PlantUML shapes with C4 stereotypes (`<<person>>`, `<<system>>`) |
| C4 container diagram | `c4-container` | 8 | 3 | native `C4Container` (Mermaid C4) | PlantUML shapes with C4 stereotypes (`<<container>>`) |
| C4 component diagram | `c4-component` | 8 | 3 | native `C4Component` (Mermaid C4) | PlantUML component shapes with C4 stereotypes |
| C4 code diagram | `c4-code` | 7 | 8 | `classDiagram` | class diagram with C4 components |
| DAG / pipeline diagram | `dag` | 5 | 1 | `flowchart LR` with input/output terminals | card shapes with `<<input>>`/`<<output>>` |
| Data flow diagram | `dfd` | 5 | 1 | `flowchart LR` with DFD shapes (process, store, entity) | rectangles, database and actor shapes |
| Generic graph | `graph` | 4 | 3 | `flowchart` with groups as subgraphs | group and node shapes with custom colors |
| AI architecture | `ai-architecture` | 12 | 5 | `flowchart LR` with boundaries (and agents holding parts) as subgraphs | component diagram with `<<agent>>`, `<<model>>`, ... stereotypes |
| Neural architecture | `neural-architecture` | 20 | 6 | `flowchart LR` with layers as rectangles, tensors as `[/ /]`, groups as subgraphs | rectangles with `<<conv>>`-like stereotypes, groups as `rectangle {}` |

Total: **98 distinct elements** and **48 distinct relationships**, reusable across multiple diagram types.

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

An agent can contain its tools and memory through `parent`. `validate`, `check-all` and the MCP tools report two design warnings for this diagram that never block: a delegation whose ends are not both agents, and an agent whose internals are modelled but that reaches no model. The style warnings of the [Styles](#styles) section apply here too.

### Neural architecture (`neural-architecture`)

Model architectures as drawn in papers: layers, tensors, repeated blocks and skip connections. It describes the model itself. For software that uses AI (LLM apps, RAG, agents), use `ai-architecture`. Use `neural-architecture` for the model itself.

Default relationship in the palette: `nn_flow`.

**Elements**

| `kind` | Label | Default name | Default size | Compartments | Layer |
| --- | --- | --- | --- | --- | --- |
| `nn_data` | Input / output | `Input` | 130×56 | no | foreground |
| `nn_tensor` | Feature map | `Feature map` | 120×150 | no | foreground |
| `nn_tokens` | Token sequence | `Tokens` | 180×74 | no | foreground |
| `nn_neurons` | Neuron layer | `Layer` | 90×220 | no | foreground |
| `nn_matrix` | Matrix / attention map | `Attention map` | 120×140 | no | foreground |
| `nn_conv` | Convolution | `Conv` | 150×64 | no | foreground |
| `nn_pool` | Pooling / downsample | `Pool` | 110×90 | no | foreground |
| `nn_upsample` | Upsample | `Upsample` | 110×90 | no | foreground |
| `nn_linear` | Linear | `Linear` | 150×64 | no | foreground |
| `nn_attention` | Attention | `Attention` | 150×64 | no | foreground |
| `nn_recurrent` | Recurrent cell | `LSTM` | 150×64 | no | foreground |
| `nn_norm` | Normalization | `LayerNorm` | 150×50 | no | foreground |
| `nn_activation` | Activation | `ReLU` | 130×50 | no | foreground |
| `nn_embedding` | Embedding | `Embedding` | 150×64 | no | foreground |
| `nn_module` | Module | `Module` | 170×70 | no | foreground |
| `nn_op` | Operator | (empty) | 44×44 | no | foreground |
| `nn_loss` | Loss | `\mathcal{L}` | 130×64 | no | foreground |
| `nn_group` | Stage / repeated block | `Block` | 420×260 | no | background |
| `note` | Note | `Note` | 200×100 | no | foreground |

**Relationships**

| `kind` | Label | Default label | Self-connection | Line |
| --- | --- | --- | --- | --- |
| `nn_flow` | Data flow | — | no | solid, filled arrow |
| `nn_skip` | Skip / residual | — | no | dashed, filled arrow |
| `nn_condition` | Conditioning | — | no | solid, open arrow |
| `nn_dense` | Fully connected | — | no | thin lines between two `nn_neurons` (all to all, no arrow). Otherwise solid, filled arrow |
| `nn_shared` | Shared weights | — | no | dotted, no arrow |
| `nn_gradient` | Gradient | — | no | dashed, open arrow. `stop: true` adds two stop bars at the middle |

Layers (`nn_conv` to `nn_module`) take `params` (for example `3×3, s=2`) and `dims` (for example `64×112×112`) in `props`. They are shown under the name. `params` can hold up to four lines, separated by ` | ` (for example `k=3 | s=2 | p=1`). `text_orientation: vertical` turns a box layer. Other props:

- `stereotype` on a layer: a text drawn above the name, in the keyword ink (for example `«residual»`). It names your own category of layer, so the look and the colour stay with the kind.
- `state` on layers, `nn_group`, `nn_tensor` and `nn_tokens`: `frozen` draws a small snowflake of three strokes, `trainable` a small filled dot. Any other value draws no mark.
- `rows` and `cols` (1 to 24, default 5) and `pattern` on `nn_matrix`: `random` (default), `none`, `causal`, `diagonal`, `banded` or `full`. The filled cells show the pattern.

- `look` on `nn_tensor`: `volume` (default), `sheets` or `flat`. `count` (2 to 8, default 4) sets the number of sheets.
- `cells` (a comma list) or `count` (1 to 32, default 5) on `nn_tokens`, and `orientation` (`horizontal` or `vertical`).
- `count` (1 to 16, default 5) and `units` (a real number, shown as `dims` when `dims` is empty) on `nn_neurons`.
- `op` on `nn_op`: `add` (default), `subtract`, `multiply`, `concat`, `dot`, `mean`, `sample`, `wave`, `split`, `hadamard`, `sigmoid`, `softmax` or `max`. Any other text of up to three characters is drawn as it is written. A name replaces the symbol.
- `repeat` on `nn_group`, for example `6`, is drawn as `×6`.

`shape` applies to the layer kinds, `nn_data`, `nn_loss` and `nn_matrix`. Every element can take the style keys of the [Styles](#styles) section, and `shape: polygon` with `points` draws a custom outline (see Styles).

**Automatic layout.** The layout runs in one direction and does not wrap. The main flow runs on one straight line. Skips are drawn as brackets on a side of the line, the shorter ones nearer the blocks. It does not build a U shape: a U-Net comes out as one line with brackets. Arrange the U by hand and re-route the arrows, then skips between facing blocks are straight lines. When an element is locked, or a locked relationship has waypoints, the general layout is used instead, and it may fold a long chain.

Two warnings report problems without blocking the diagram:

1. An `add` operator whose direct `nn_flow` or `nn_skip` inputs have numeric `dims` that are neither equal nor broadcastable.
2. An invalid style value, or `shape` on a kind that is not shapeable. This warning applies to every diagram.

## Block library

A block is a ready fragment of a diagram. Dropping it on the canvas inserts all its elements and relationships at once, with fresh ids. The palette has two sections, **Library** and **My blocks**, and one search box filters both.

- **Library**: 108 blocks in 14 groups. Thirteen groups cover convolution, pooling and shape, attention, sequence, dense and gating, normalization and regularization, activation, embedding, graph and geometric, generative, data, loss and heads. The group **Composite** holds 14 blocks of several layers, such as a residual block, a bottleneck residual block, a dense block, squeeze and excitation, an inception style block, a U-Net level pair, an LSTM cell, a mixture of experts layer, an MLP with neuron layers, a VAE bottleneck, a diffusion step and a LoRA linear layer. The library is made for `neural-architecture`. Other diagrams show a block only when all its element kinds are allowed there. The library is part of the catalog JSON written by `flexuml catalog`. It is not listed by the MCP tools.
- **My blocks**: the blocks you save. A block only uses kinds, props and style keys that the diagram kind already has.

**Own blocks**

- **Save**: select one or more elements and choose *Save as block*. The block keeps its elements, its children, the relationships among them and the pictures they use. You give it a name and a group. Own blocks are stored in the settings of the app, not in the diagram.
- **Rename** and **delete**: from the menu of a block in *My blocks*.
- **Export**: one block (a `.blocks.json` file) or all of them (`flexuml-blocks.json`). The file has the format name `flexuml-blocks` and version 1.
- **Import**: reads a block file of up to 40 MB. Bad entries are refused, with a message for each. The good ones are added. A block has at most 200 elements, and its pictures pass the same checks as any picture.

## Image element

`image` shows a picture as an element, in every diagram. Its default size is 200×150. A `nn_tensor` can also show a picture, through the same `image` prop.

The picture is stored in the document. It is never read from a file or a URL. The element points to it with its `image` prop, which holds the id of a picture in the document's `images` list. See [markdown-format.md](markdown-format.md#images) for the file form.

| Prop | Values | Notes |
| --- | --- | --- |
| `image` | id of a picture in the document | Shows nothing without it. A missing picture is a warning. |
| `fit` | `contain` (default), `cover`, `stretch` | `contain` shows the whole picture with its proportions. `cover` fills the area and cuts the rest. `stretch` ignores the proportions. |
| `opacity` | 0 to 1 | Opacity of the picture. An invalid value is ignored and reported. |
| `alt` | text | Alternative text, kept in the file. |

Limits:

- Types: PNG, JPEG, WebP, GIF and SVG. The data must be base64, and its first bytes must match the type.
- At most 4 MB per picture (decoded), and 24 MB for all the pictures of one document.
- In the editor, a raster picture with a side over 2000 pixels is scaled down on import. SVG pictures are kept as they are.
- A picture that no element uses is not written to the file.

## Styles

Style keys change the look of an element or a relationship. They are strings in `props`, and they work on all 23 diagram kinds. An invalid value is ignored when the diagram is drawn, and the diagram reports a design warning. The warning never blocks.

**Element keys**

| Key | Values | Notes |
| --- | --- | --- |
| `fill` | hex colour or `none` | Replaces the body of the element. |
| `fill_opacity` | 0 to 1 | Opacity of `fill`. |
| `stroke` | hex colour or `none` | Replaces the border or outline at full opacity. |
| `stroke_width` | 0 to 12 | Border width. |
| `stroke_style` | `solid`, `dashed` (`7 5`), `dotted` (`2 4`) | Border dash pattern. |
| `shadow` | `none`, `soft` (default), `strong` | Offset shadow drawn as shapes, not as SVG filters. |
| `radius` | 0 to 80 | Corner radius, for kinds drawn as a rounded box. |
| `text_color` | hex colour | Replaces the ink of the name and the members. |
| `shape` | see the list below | Shapeable kinds only. |
| `depth`, `taper`, `direction` | numbers and `right`, `left`, `up`, `down` | Parameters of `cuboid` (depth) and `trapezoid` (taper and direction of the short side). |

**Relationship keys**

| Key | Values | Notes |
| --- | --- | --- |
| `stroke_style` | `solid`, `dashed`, `dotted` | Wins over the legacy `style: dashed`. |
| `stroke_width` | 0.5 to 8 | Wins over `lineWeight`. |
| `text_color` | hex colour | Colour of the label. |
| `arrow_start`, `arrow_end` | `none`, `open`, `filled`, `triangle`, `diamond`, `diamond_filled`, `circle`, `bar` | Arrow heads at each end. |
| `radius` | 0 to 60 | Bend radius of the route. Default 9. Still limited by the segment length. |

`color` stays the accent colour: it tints the header and the border. `fill` and `stroke` replace the body and the border. Children do not inherit style keys from their parent.

**Shapes**

`box`, `rounded`, `pill`, `ellipse`, `circle`, `diamond`, `hexagon`, `parallelogram`, `trapezoid`, `cylinder`, `octagon`, `cuboid` and `polygon`.

`polygon` takes `points` in `props`: pairs `x,y` separated by spaces, with both values from 0 to 1 relative to the box (0,0 is the top left corner). A polygon needs 3 to 24 valid points. Without usable points it is drawn as a box and the diagram reports it. For example `points: "0.5,0 1,1 0,1"` draws a triangle.

The `shape` key applies to `graph_node`, `dag_node`, `dag_input`, `dag_output`, `object_node`, `action`, the `nn_` layer kinds (including `nn_matrix`), `nn_data` and `nn_loss`. UML notation shapes stay fixed, because their outline has a meaning. A `shape` on any other kind is reported as a design warning.

The legacy `style: dashed` and the `shape` of imported `graph_node` elements keep working.

## Math text

Names, labels, `params` and `dims` accept simple math. The markup is:

- `_{...}` for a subscript, and `^{...}` for a superscript. The braces are required, so `user_id` stays as it is.
- Greek letters and symbols by their LaTeX name, such as `\alpha`, `\times`, `\rightarrow`, `\sum`, `\mathbb{R}` (ℝ) and `\mathcal{L}` (ℒ).

A command counts only at the start of the text or after a space, an operator or a bracket, and not when a letter follows it. Windows paths and other text keep their backslashes. A script inside a script is drawn at the height of the outer one, and an unclosed brace is literal text.

Example: `h_{t} = \sigma(W^{(t)} x_{t})` is drawn with the subscripts and superscripts lowered or raised. Mermaid writes the text as plain Unicode. PlantUML uses `<sub>` and `<sup>`.

## Export formats

SVG, PNG and PDF exports use the same geometry as the canvas. PDF is a vector file with embedded fonts and selectable text, for all diagrams. Its page has the size of the drawing and one page. It uses the same frame and title options as SVG.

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
- **Colors**: the `color` field (hex, e.g. `#6366f1`) tints the shape; Mermaid/PlantUML exports apply the same colors where supported. Style keys (see [Styles](#styles)) refine the colours further. Without a colour, each kind belongs to a colour family. `stereotype` has its own family (violet, the same as abstract classes and neural attention layers).
- **Adapter properties (`props`)**: free-form string map used by renderers and exporters. Recognized keys include `operator`, `fragment`, `branch`, `guard`, `activate`, `deactivate` (sequence), `orientation` (activity partitions), `protocol`, `direction` (communication paths), `technology` (C4 and other elements), `shape`, `style` and `color` (graph and DFD styling).
- **Stereotypes**: displayed as `«stereotype»` on the canvas and exported as `<<stereotype>>`.
