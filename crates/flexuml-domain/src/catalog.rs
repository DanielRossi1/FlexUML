//! FlexUML diagram catalogue: the 14 UML 2.5 diagram kinds, four C4 levels,
//! DAG, data flow, generic graph, AI and neural architecture kinds, and for each kind which element and
//! relationship kinds are valid. This is pure domain knowledge: it does not
//! know anything about SVG, Markdown or Tauri.

use std::fmt;

/// The diagram kinds supported by FlexUML: 14 UML 2.5 kinds, the four C4
/// levels, DAG, data flow, generic graph, AI and neural architecture
/// diagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DiagramKind {
    Class,
    Object,
    Component,
    CompositeStructure,
    Package,
    Deployment,
    Profile,
    UseCase,
    Activity,
    StateMachine,
    Sequence,
    Communication,
    InteractionOverview,
    Timing,
    C4Context,
    C4Container,
    C4Component,
    C4Code,
    Dag,
    Dfd,
    Graph,
    AiArchitecture,
    NeuralArchitecture,
}

impl DiagramKind {
    pub const ALL: [DiagramKind; 23] = [
        DiagramKind::Class,
        DiagramKind::Object,
        DiagramKind::Component,
        DiagramKind::CompositeStructure,
        DiagramKind::Package,
        DiagramKind::Deployment,
        DiagramKind::Profile,
        DiagramKind::UseCase,
        DiagramKind::Activity,
        DiagramKind::StateMachine,
        DiagramKind::Sequence,
        DiagramKind::Communication,
        DiagramKind::InteractionOverview,
        DiagramKind::Timing,
        DiagramKind::C4Context,
        DiagramKind::C4Container,
        DiagramKind::C4Component,
        DiagramKind::C4Code,
        DiagramKind::Dag,
        DiagramKind::Dfd,
        DiagramKind::Graph,
        DiagramKind::AiArchitecture,
        DiagramKind::NeuralArchitecture,
    ];

    pub fn id(self) -> &'static str {
        match self {
            DiagramKind::Class => "class",
            DiagramKind::Object => "object",
            DiagramKind::Component => "component",
            DiagramKind::CompositeStructure => "composite",
            DiagramKind::Package => "package",
            DiagramKind::Deployment => "deployment",
            DiagramKind::Profile => "profile",
            DiagramKind::UseCase => "usecase",
            DiagramKind::Activity => "activity",
            DiagramKind::StateMachine => "state",
            DiagramKind::Sequence => "sequence",
            DiagramKind::Communication => "communication",
            DiagramKind::InteractionOverview => "interaction-overview",
            DiagramKind::Timing => "timing",
            DiagramKind::C4Context => "c4-context",
            DiagramKind::C4Container => "c4-container",
            DiagramKind::C4Component => "c4-component",
            DiagramKind::C4Code => "c4-code",
            DiagramKind::Dag => "dag",
            DiagramKind::Dfd => "dfd",
            DiagramKind::Graph => "graph",
            DiagramKind::AiArchitecture => "ai-architecture",
            DiagramKind::NeuralArchitecture => "neural-architecture",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub fn spec(self) -> &'static DiagramSpec {
        DIAGRAM_SPECS
            .iter()
            .find(|spec| spec.kind == self)
            .expect("every DiagramKind has a DiagramSpec")
    }
}

impl fmt::Display for DiagramKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ElementSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub default_name: &'static str,
    pub width: f64,
    pub height: f64,
    /// True for elements with attribute/method compartments (class-like, states).
    pub compartments: bool,
    /// True for containers drawn on the background layer (boundaries, fragments...).
    pub back_layer: bool,
    /// True for elements with a multi-line body (`text`): the note.
    pub has_text: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct RelationshipSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// Label automatically proposed when the relationship is created.
    pub default_label: &'static str,
    /// Whether source == target is legal (self association, self message...).
    pub allow_self: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DiagramSpec {
    pub kind: DiagramKind,
    pub label: &'static str,
    pub description: &'static str,
    pub elements: &'static [&'static str],
    pub relationships: &'static [&'static str],
    pub default_relationship: &'static str,
}

pub fn find_element(id: &str) -> Option<&'static ElementSpec> {
    ELEMENT_SPECS.iter().find(|spec| spec.id == id)
}

pub fn find_relationship(id: &str) -> Option<&'static RelationshipSpec> {
    RELATIONSHIP_SPECS.iter().find(|spec| spec.id == id)
}

pub fn all_elements() -> &'static [ElementSpec] {
    ELEMENT_SPECS
}

pub fn all_relationships() -> &'static [RelationshipSpec] {
    RELATIONSHIP_SPECS
}

pub fn element_allowed(kind: DiagramKind, element: &str) -> bool {
    kind.spec().elements.contains(&element)
}

pub fn relationship_allowed(kind: DiagramKind, relationship: &str) -> bool {
    kind.spec().relationships.contains(&relationship)
}

const fn el(
    id: &'static str,
    label: &'static str,
    default_name: &'static str,
    width: f64,
    height: f64,
) -> ElementSpec {
    ElementSpec {
        id,
        label,
        default_name,
        width,
        height,
        compartments: false,
        back_layer: false,
        has_text: false,
    }
}

const fn texty(mut spec: ElementSpec) -> ElementSpec {
    spec.has_text = true;
    spec
}

const fn comp(mut spec: ElementSpec) -> ElementSpec {
    spec.compartments = true;
    spec
}

const fn back(mut spec: ElementSpec) -> ElementSpec {
    spec.back_layer = true;
    spec
}

const fn rel(
    id: &'static str,
    label: &'static str,
    default_label: &'static str,
    allow_self: bool,
) -> RelationshipSpec {
    RelationshipSpec {
        id,
        label,
        default_label,
        allow_self,
    }
}

pub static ELEMENT_SPECS: &[ElementSpec] = &[
    // Class / structure
    comp(el("class", "Class", "NewClass", 230.0, 150.0)),
    comp(el("interface", "Interface", "Interface", 220.0, 130.0)),
    comp(el(
        "abstract_class",
        "Abstract class",
        "AbstractClass",
        230.0,
        150.0,
    )),
    comp(el("enum", "Enumeration", "Enumeration", 220.0, 140.0)),
    el("package", "Package", "Package", 200.0, 120.0),
    comp(el("object", "Object", "newObject", 230.0, 140.0)),
    comp(el("component", "Component", "Component", 230.0, 100.0)),
    back(el(
        "architecture_boundary",
        "Architectural boundary",
        "Boundary",
        560.0,
        380.0,
    )),
    el(
        "provided_interface",
        "Provided interface",
        "Interface",
        110.0,
        96.0,
    ),
    el(
        "required_interface",
        "Required interface",
        "Interface",
        110.0,
        96.0,
    ),
    el("port", "Port", "port", 54.0, 54.0),
    el("artifact", "Artifact", "Artifact", 180.0, 90.0),
    comp(el(
        "structured_classifier",
        "Structured classifier",
        "Classifier",
        300.0,
        200.0,
    )),
    comp(el("part", "Part", "part", 190.0, 110.0)),
    el("node", "Node", "Node", 220.0, 130.0),
    el("device", "Device", "Device", 220.0, 140.0),
    el(
        "execution_environment",
        "Execution environment",
        "Environment",
        220.0,
        130.0,
    ),
    el(
        "container",
        "Deployment container",
        "Container",
        260.0,
        170.0,
    ),
    el("process", "Process", "Process", 200.0, 130.0),
    el("profile", "Profile", "Profile", 200.0, 110.0),
    comp(el("stereotype", "Stereotype", "Stereotype", 230.0, 140.0)),
    comp(el("metaclass", "Metaclass", "Metaclass", 220.0, 120.0)),
    // Use cases
    el("actor", "Actor", "Actor", 90.0, 120.0),
    el("use_case", "Use case", "Use case", 200.0, 84.0),
    back(el(
        "system_boundary",
        "System boundary",
        "System",
        480.0,
        340.0,
    )),
    // Activity
    el("action", "Action", "Action", 190.0, 70.0),
    el("initial_node", "Initial node", "", 34.0, 34.0),
    el("final_node", "Final node", "", 40.0, 40.0),
    el("flow_final_node", "Flow final", "", 40.0, 40.0),
    el("decision_node", "Decision", "", 70.0, 70.0),
    el("merge_node", "Merge", "", 70.0, 70.0),
    el("fork_node", "Fork", "", 120.0, 12.0),
    el("join_node", "Join", "", 120.0, 12.0),
    el("object_node", "Object node", "Object", 190.0, 70.0),
    back(el("partition", "Partition", "Partition", 420.0, 320.0)),
    el("send_signal", "Send signal", "Signal", 190.0, 70.0),
    el("accept_event", "Accept event", "Event", 190.0, 70.0),
    // State machine
    comp(el("state", "State", "State", 200.0, 92.0)),
    comp(el(
        "composite_state",
        "Composite state",
        "CompositeState",
        240.0,
        130.0,
    )),
    el("initial_pseudo", "Initial state", "", 32.0, 32.0),
    el("final_state", "Final state", "", 40.0, 40.0),
    el("choice_pseudo", "Choice", "", 66.0, 66.0),
    el("fork_bar", "Fork", "", 120.0, 12.0),
    el("join_bar", "Join", "", 120.0, 12.0),
    el("history_pseudo", "History", "H", 40.0, 40.0),
    back(el(
        "state_region",
        "Concurrent region",
        "Region",
        280.0,
        180.0,
    )),
    // Sequence
    el("lifeline", "Lifeline", "Object", 170.0, 420.0),
    el("actor_lifeline", "Actor", "Actor", 110.0, 420.0),
    el("boundary_lifeline", "Boundary", ":Boundary", 150.0, 420.0),
    el("control_lifeline", "Control", ":Control", 150.0, 420.0),
    el("entity_lifeline", "Entity", ":Entity", 150.0, 420.0),
    back(el(
        "fragment",
        "Combined fragment",
        "Condition",
        420.0,
        220.0,
    )),
    el("activation", "Activation bar", "", 14.0, 90.0),
    // Interaction overview
    el(
        "interaction_use",
        "Interaction use",
        "ref: Interaction",
        240.0,
        100.0,
    ),
    // Timing
    back(el(
        "timing_lifeline",
        "Timing lifeline",
        "Line",
        620.0,
        64.0,
    )),
    el("timing_state", "State over time", "State", 150.0, 44.0),
    // C4 model
    el("c4_person", "Person", "Person", 220.0, 120.0),
    el(
        "c4_system",
        "Software system",
        "Software System",
        260.0,
        130.0,
    ),
    el(
        "c4_external_system",
        "External system",
        "External System",
        240.0,
        120.0,
    ),
    el("c4_container", "C4 container", "Container", 250.0, 130.0),
    comp(el(
        "c4_component",
        "C4 component",
        "Component",
        230.0,
        110.0,
    )),
    comp(el(
        "c4_code",
        "C4 code element",
        "CodeElement",
        230.0,
        130.0,
    )),
    el(
        "c4_database",
        "Database / data store",
        "Database",
        220.0,
        120.0,
    ),
    // DAG
    el("dag_node", "Task / node", "Task", 190.0, 80.0),
    el("dag_input", "Input", "Input", 170.0, 70.0),
    el("dag_output", "Output", "Output", 170.0, 70.0),
    // Data flow
    el("dfd_process", "Process", "Process", 190.0, 100.0),
    el("dfd_data_store", "Data store", "Data Store", 200.0, 80.0),
    el(
        "dfd_external_entity",
        "External entity",
        "External Entity",
        180.0,
        90.0,
    ),
    // Generic graph
    el("graph_node", "Graph node", "Node", 180.0, 90.0),
    back(el("graph_group", "Group / cluster", "Group", 400.0, 300.0)),
    // AI architecture (run-time view of LLM applications, RAG and agents)
    el("ai_agent", "Agent", "Agent", 210.0, 100.0),
    el("ai_model", "Model", "Model", 200.0, 90.0),
    el("ai_tool", "Tool", "Tool", 200.0, 90.0),
    el(
        "ai_knowledge_store",
        "Knowledge store",
        "Knowledge store",
        200.0,
        110.0,
    ),
    el("ai_data_source", "Data source", "Data source", 200.0, 90.0),
    el("ai_memory", "Memory", "Memory", 200.0, 96.0),
    el("ai_guardrail", "Guardrail", "Guardrail", 200.0, 90.0),
    // Neural architecture (model structure as drawn in papers)
    el("nn_data", "Input / output", "Input", 130.0, 56.0),
    el("nn_tensor", "Feature map", "Feature map", 120.0, 150.0),
    el("nn_tokens", "Token sequence", "Tokens", 180.0, 74.0),
    el("nn_neurons", "Neuron layer", "Layer", 90.0, 220.0),
    el(
        "nn_matrix",
        "Matrix / attention map",
        "Attention map",
        120.0,
        140.0,
    ),
    el("nn_conv", "Convolution", "Conv", 150.0, 64.0),
    el("nn_pool", "Pooling / downsample", "Pool", 110.0, 90.0),
    el("nn_upsample", "Upsample", "Upsample", 110.0, 90.0),
    el("nn_linear", "Linear", "Linear", 150.0, 64.0),
    el("nn_attention", "Attention", "Attention", 150.0, 64.0),
    el("nn_recurrent", "Recurrent cell", "LSTM", 150.0, 64.0),
    el("nn_norm", "Normalization", "LayerNorm", 150.0, 50.0),
    el("nn_activation", "Activation", "ReLU", 130.0, 50.0),
    el("nn_embedding", "Embedding", "Embedding", 150.0, 64.0),
    el("nn_module", "Module", "Module", 170.0, 70.0),
    el("nn_op", "Operator", "", 44.0, 44.0),
    el("nn_loss", "Loss", "\\mathcal{L}", 130.0, 64.0),
    back(el(
        "nn_group",
        "Stage / repeated block",
        "Block",
        420.0,
        260.0,
    )),
    // Generic
    texty(el("note", "Note", "Note", 200.0, 100.0)),
    el("image", "Image", "", 200.0, 150.0),
];

pub static RELATIONSHIP_SPECS: &[RelationshipSpec] = &[
    rel("association", "Association", "", true),
    rel("directed_association", "Directed association", "", true),
    rel("aggregation", "Aggregation", "", true),
    rel("composition", "Composition", "", true),
    rel("generalization", "Generalization", "", false),
    rel("realization", "Realization", "", false),
    rel("dependency", "Dependency", "", true),
    rel("usage", "Usage", "«use»", true),
    rel("import", "Import", "«import»", false),
    rel("access", "Access", "«access»", false),
    rel("merge", "Merge", "«merge»", false),
    rel("include", "Include", "«include»", false),
    rel("extend", "Extend", "«extend»", false),
    rel("link", "Link", "", true),
    rel("flow", "Control flow", "", true),
    rel("object_flow", "Object flow", "", true),
    rel("transition", "Transition", "", true),
    rel("connector", "Connector", "", true),
    rel("deployment", "Deployment", "«deploy»", false),
    rel("communication_path", "Communication path", "", false),
    rel("manifest", "Manifest", "«manifest»", false),
    rel("extension", "Extension", "", false),
    rel("control_flow", "Control flow", "", true),
    rel("message_sync", "Synchronous message", "", true),
    rel("message_async", "Asynchronous message", "", true),
    rel("message_reply", "Reply", "", true),
    rel("message_create", "Creation", "«create»", true),
    rel("message_destroy", "Destruction", "«destroy»", true),
    rel("timing_transition", "State transition", "", true),
    rel("interface_provided", "Provided interface", "", false),
    rel("interface_required", "Required interface", "", false),
    rel("exception_handler", "Exception handler", "", false),
    rel("c4_uses", "Uses", "", false),
    rel("c4_contains", "Contains", "", false),
    rel("dag_dependency", "Dependency", "", false),
    rel("data_flow", "Data flow", "", true),
    rel("graph_edge", "Directed edge", "", true),
    rel("graph_link", "Undirected edge", "", true),
    rel("ai_invokes", "Invokes", "", false),
    rel("ai_retrieves", "Retrieves", "«retrieve»", false),
    rel("ai_delegates", "Delegates", "«delegate»", false),
    rel("ai_guards", "Guards / evaluates", "«guard»", false),
    rel("nn_flow", "Data flow", "", false),
    rel("nn_skip", "Skip / residual", "", false),
    rel("nn_condition", "Conditioning", "", false),
    rel("nn_dense", "Fully connected", "", false),
    rel("nn_shared", "Shared weights", "", false),
    rel("nn_gradient", "Gradient", "", false),
];

pub static DIAGRAM_SPECS: &[DiagramSpec] = &[
    DiagramSpec {
        kind: DiagramKind::Class,
        label: "Class diagram",
        description: "Classes, interfaces, enums, packages and structural relationships.",
        elements: &[
            "class",
            "interface",
            "abstract_class",
            "enum",
            "package",
            "note", "image"],
        relationships: &[
            "association",
            "directed_association",
            "aggregation",
            "composition",
            "generalization",
            "realization",
            "dependency",
            "usage",
            "import",
            "access",
            "merge",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::Object,
        label: "Object diagram",
        description: "Instances and links at a specific point in time.",
        elements: &["object", "note", "image"],
        relationships: &["link", "dependency"],
        default_relationship: "link",
    },
    DiagramSpec {
        kind: DiagramKind::Component,
        label: "Component diagram",
        description: "Components, provided/required interfaces and dependencies.",
        elements: &[
            "component",
            "interface",
            "provided_interface",
            "required_interface",
            "port",
            "artifact",
            "package",
            "architecture_boundary",
            "system_boundary",
            "note", "image"],
        relationships: &[
            "association",
            "composition",
            "generalization",
            "dependency",
            "realization",
            "usage",
            "connector",
            "interface_provided",
            "interface_required",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::CompositeStructure,
        label: "Composite structure",
        description: "Structured classifiers, parts, ports and connectors.",
        elements: &["structured_classifier", "part", "port", "note", "image"],
        relationships: &["connector", "association", "dependency", "usage"],
        default_relationship: "connector",
    },
    DiagramSpec {
        kind: DiagramKind::Package,
        label: "Package diagram",
        description: "Packages and dependencies between groups of elements.",
        elements: &[
            "package",
            "class",
            "interface",
            "abstract_class",
            "enum",
            "note", "image"],
        relationships: &[
            "dependency",
            "import",
            "access",
            "merge",
            "realization",
            "generalization",
            "association",
            "directed_association",
            "aggregation",
            "composition",
            "usage",
        ],
        default_relationship: "dependency",
    },
    DiagramSpec {
        kind: DiagramKind::Deployment,
        label: "Deployment diagram",
        description: "Nodes, devices, artifacts and communication paths.",
        elements: &[
            "node",
            "device",
            "execution_environment",
            "container",
            "process",
            "artifact",
            "component",
            "architecture_boundary",
            "note", "image"],
        relationships: &[
            "association",
            "communication_path",
            "deployment",
            "dependency",
            "manifest",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::Profile,
        label: "Profile diagram",
        description: "Profiles, stereotypes and metaclasses to extend UML.",
        elements: &[
            "profile",
            "stereotype",
            "metaclass",
            "class",
            "package",
            "note", "image"],
        relationships: &[
            "extension",
            "generalization",
            "dependency",
            "association",
            "composition",
        ],
        default_relationship: "extension",
    },
    DiagramSpec {
        kind: DiagramKind::UseCase,
        label: "Use case diagram",
        description: "Actors, use cases and system boundary.",
        elements: &["actor", "use_case", "system_boundary", "note", "image"],
        relationships: &[
            "association",
            "include",
            "extend",
            "generalization",
            "dependency",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::Activity,
        label: "Activity diagram",
        description: "Actions, decisions, fork/join, partitions and flows.",
        elements: &[
            "action",
            "initial_node",
            "final_node",
            "flow_final_node",
            "decision_node",
            "merge_node",
            "fork_node",
            "join_node",
            "object_node",
            "partition",
            "send_signal",
            "accept_event",
            "note", "image"],
        relationships: &["flow", "object_flow", "exception_handler"],
        default_relationship: "flow",
    },
    DiagramSpec {
        kind: DiagramKind::StateMachine,
        label: "State machine diagram",
        description: "States, pseudostates and transitions with guards.",
        elements: &[
            "state",
            "composite_state",
            "initial_pseudo",
            "final_state",
            "choice_pseudo",
            "fork_bar",
            "join_bar",
            "history_pseudo",
            "state_region",
            "note", "image"],
        relationships: &["transition", "dependency", "exception_handler"],
        default_relationship: "transition",
    },
    DiagramSpec {
        kind: DiagramKind::Sequence,
        label: "Sequence diagram",
        description: "Lifelines and messages ordered in time.",
        elements: &[
            "lifeline",
            "actor_lifeline",
            "boundary_lifeline",
            "control_lifeline",
            "entity_lifeline",
            "fragment",
            "activation",
            "note", "image"],
        relationships: &[
            "message_sync",
            "message_async",
            "message_reply",
            "message_create",
            "message_destroy",
        ],
        default_relationship: "message_sync",
    },
    DiagramSpec {
        kind: DiagramKind::Communication,
        label: "Communication diagram",
        description: "Connected objects with numbered messages.",
        elements: &["object", "actor", "note", "image"],
        relationships: &["link"],
        default_relationship: "link",
    },
    DiagramSpec {
        kind: DiagramKind::InteractionOverview,
        label: "Interaction overview diagram",
        description: "Control flows between interactions and decisions.",
        elements: &[
            "initial_node",
            "final_node",
            "interaction_use",
            "decision_node",
            "fork_node",
            "join_node",
            "action",
            "note", "image"],
        relationships: &["control_flow"],
        default_relationship: "control_flow",
    },
    DiagramSpec {
        kind: DiagramKind::Timing,
        label: "Timing diagram",
        description: "Timing lifelines and states over time.",
        elements: &["timing_lifeline", "timing_state", "note", "image"],
        relationships: &["timing_transition"],
        default_relationship: "timing_transition",
    },
    DiagramSpec {
        kind: DiagramKind::C4Context,
        label: "C4 context diagram",
        description: "People, software systems and external dependencies at the C4 context level.",
        elements: &[
            "c4_person",
            "c4_system",
            "c4_external_system",
            "system_boundary",
            "note", "image"],
        relationships: &["c4_uses", "c4_contains", "dependency"],
        default_relationship: "c4_uses",
    },
    DiagramSpec {
        kind: DiagramKind::C4Container,
        label: "C4 container diagram",
        description: "Containers, applications and data stores that make up a software system.",
        elements: &[
            "c4_person",
            "c4_container",
            "c4_database",
            "c4_external_system",
            "c4_system",
            "system_boundary",
            "note", "image"],
        relationships: &["c4_uses", "c4_contains", "dependency"],
        default_relationship: "c4_uses",
    },
    DiagramSpec {
        kind: DiagramKind::C4Component,
        label: "C4 component diagram",
        description: "Components inside a container and their collaborations.",
        elements: &[
            "c4_person",
            "c4_container",
            "c4_component",
            "c4_database",
            "c4_external_system",
            "system_boundary",
            "note", "image"],
        relationships: &["c4_uses", "c4_contains", "dependency"],
        default_relationship: "c4_uses",
    },
    DiagramSpec {
        kind: DiagramKind::C4Code,
        label: "C4 code diagram",
        description: "Classes, interfaces and code elements inside a component.",
        elements: &[
            "c4_component",
            "c4_code",
            "class",
            "interface",
            "enum",
            "note", "image"],
        relationships: &[
            "c4_uses",
            "association",
            "directed_association",
            "aggregation",
            "composition",
            "generalization",
            "realization",
            "dependency",
        ],
        default_relationship: "c4_uses",
    },
    DiagramSpec {
        kind: DiagramKind::Dag,
        label: "DAG / pipeline diagram",
        description: "Directed acyclic graph of tasks, inputs, outputs and dependencies.",
        elements: &["dag_input", "dag_node", "dag_output", "note", "image"],
        relationships: &["dag_dependency"],
        default_relationship: "dag_dependency",
    },
    DiagramSpec {
        kind: DiagramKind::Dfd,
        label: "Data flow diagram",
        description: "Processes, data stores, external entities and data flows.",
        elements: &[
            "dfd_process",
            "dfd_data_store",
            "dfd_external_entity",
            "note", "image"],
        relationships: &["data_flow"],
        default_relationship: "data_flow",
    },
    DiagramSpec {
        kind: DiagramKind::Graph,
        label: "Generic graph",
        description:
            "Customizable nodes, groups and relationships with configurable shapes and styles.",
        elements: &["graph_node", "graph_group", "note", "image"],
        relationships: &["graph_edge", "graph_link", "dependency"],
        default_relationship: "graph_edge",
    },
    DiagramSpec {
        kind: DiagramKind::AiArchitecture,
        label: "AI architecture",
        description:
            "LLM applications, RAG and agents: models, tools, knowledge, memory and guardrails.",
        elements: &[
            "actor",
            "component",
            "ai_agent",
            "ai_model",
            "ai_tool",
            "ai_knowledge_store",
            "ai_data_source",
            "ai_memory",
            "ai_guardrail",
            "architecture_boundary",
            "note", "image"],
        relationships: &[
            "ai_invokes",
            "ai_retrieves",
            "ai_delegates",
            "data_flow",
            "ai_guards",
        ],
        default_relationship: "ai_invokes",
    },
    DiagramSpec {
        kind: DiagramKind::NeuralArchitecture,
        label: "Neural architecture",
        description: "Model architectures as drawn in papers: layers, tensors, repeated blocks and skip connections.",
        elements: &[
            "nn_data",
            "nn_tensor",
            "nn_tokens",
            "nn_neurons",
            "nn_matrix",
            "nn_conv",
            "nn_pool",
            "nn_upsample",
            "nn_linear",
            "nn_attention",
            "nn_recurrent",
            "nn_norm",
            "nn_activation",
            "nn_embedding",
            "nn_module",
            "nn_op",
            "nn_loss",
            "nn_group",
            "note", "image"],
        relationships: &[
            "nn_flow",
            "nn_skip",
            "nn_condition",
            "nn_dense",
            "nn_shared",
            "nn_gradient",
        ],
        default_relationship: "nn_flow",
    },
];
