//! UML 2.5 diagram catalogue: the 14 diagram kinds and, for each kind, which
//! element and relationship kinds are valid. This is pure domain knowledge:
//! it does not know anything about SVG, Markdown or Tauri.

use std::fmt;

/// The 14 UML 2.5 diagram kinds supported by FlexUML.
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
}

impl DiagramKind {
    pub const ALL: [DiagramKind; 14] = [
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
    }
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
    el("component", "Component", "Component", 230.0, 100.0),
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
    // Generic
    el("note", "Note", "Note", 200.0, 100.0),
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
];

pub static DIAGRAM_SPECS: &[DiagramSpec] = &[
    DiagramSpec {
        kind: DiagramKind::Class,
        label: "Class diagram",
        description: "Classes, interfaces, enums and structural relationships.",
        elements: &["class", "interface", "abstract_class", "enum", "note"],
        relationships: &[
            "association",
            "directed_association",
            "aggregation",
            "composition",
            "generalization",
            "realization",
            "dependency",
            "usage",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::Object,
        label: "Object diagram",
        description: "Instances and links at a specific point in time.",
        elements: &["object", "note"],
        relationships: &["link", "dependency"],
        default_relationship: "link",
    },
    DiagramSpec {
        kind: DiagramKind::Component,
        label: "Component diagram",
        description: "Components, provided/required interfaces and dependencies.",
        elements: &[
            "component",
            "provided_interface",
            "required_interface",
            "port",
            "artifact",
            "note",
        ],
        relationships: &[
            "association",
            "composition",
            "dependency",
            "realization",
            "usage",
            "connector",
        ],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::CompositeStructure,
        label: "Composite structure",
        description: "Structured classifiers, parts, ports and connectors.",
        elements: &["structured_classifier", "part", "port", "note"],
        relationships: &["connector", "association", "dependency", "usage"],
        default_relationship: "connector",
    },
    DiagramSpec {
        kind: DiagramKind::Package,
        label: "Package diagram",
        description: "Packages and dependencies between groups of elements.",
        elements: &["package", "class", "note"],
        relationships: &[
            "dependency",
            "import",
            "access",
            "merge",
            "realization",
            "generalization",
            "association",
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
            "artifact",
            "component",
            "note",
        ],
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
            "note",
        ],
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
        elements: &["actor", "use_case", "system_boundary", "note"],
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
            "note",
        ],
        relationships: &["flow", "object_flow"],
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
            "note",
        ],
        relationships: &["transition", "dependency"],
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
            "note",
        ],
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
        elements: &["object", "actor", "note"],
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
            "note",
        ],
        relationships: &["control_flow"],
        default_relationship: "control_flow",
    },
    DiagramSpec {
        kind: DiagramKind::Timing,
        label: "Timing diagram",
        description: "Timing lifelines and states over time.",
        elements: &["timing_lifeline", "timing_state", "note"],
        relationships: &["timing_transition"],
        default_relationship: "timing_transition",
    },
];
