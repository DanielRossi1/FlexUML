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
    comp(el("class", "Classe", "NuovaClasse", 230.0, 150.0)),
    comp(el("interface", "Interfaccia", "Interfaccia", 220.0, 130.0)),
    comp(el("abstract_class", "Classe astratta", "ClasseAstratta", 230.0, 150.0)),
    comp(el("enum", "Enumerazione", "Enumerazione", 220.0, 140.0)),
    el("package", "Pacchetto", "Pacchetto", 200.0, 120.0),
    comp(el("object", "Oggetto", "nuovoOggetto", 230.0, 140.0)),
    el("component", "Componente", "Componente", 230.0, 100.0),
    el("provided_interface", "Interfaccia fornita", "Interfaccia", 110.0, 96.0),
    el("required_interface", "Interfaccia richiesta", "Interfaccia", 110.0, 96.0),
    el("port", "Porta", "porta", 54.0, 54.0),
    el("artifact", "Artefatto", "Artefatto", 180.0, 90.0),
    comp(el("structured_classifier", "Classificatore strutturato", "Classificatore", 300.0, 200.0)),
    comp(el("part", "Parte", "parte", 190.0, 110.0)),
    el("node", "Nodo", "Nodo", 220.0, 130.0),
    el("device", "Dispositivo", "Dispositivo", 220.0, 140.0),
    el("execution_environment", "Ambiente di esecuzione", "Ambiente", 220.0, 130.0),
    el("profile", "Profilo", "Profilo", 200.0, 110.0),
    comp(el("stereotype", "Stereotipo", "Stereotipo", 230.0, 140.0)),
    comp(el("metaclass", "Metaclasse", "Metaclasse", 220.0, 120.0)),
    // Use cases
    el("actor", "Attore", "Attore", 90.0, 120.0),
    el("use_case", "Caso d'uso", "Caso d'uso", 200.0, 84.0),
    back(el("system_boundary", "Confine del sistema", "Sistema", 480.0, 340.0)),
    // Activity
    el("action", "Azione", "Azione", 190.0, 70.0),
    el("initial_node", "Nodo iniziale", "", 34.0, 34.0),
    el("final_node", "Nodo finale", "", 40.0, 40.0),
    el("flow_final_node", "Fine flusso", "", 40.0, 40.0),
    el("decision_node", "Decisione", "", 70.0, 70.0),
    el("merge_node", "Merge", "", 70.0, 70.0),
    el("fork_node", "Fork", "", 120.0, 12.0),
    el("join_node", "Join", "", 120.0, 12.0),
    el("object_node", "Nodo oggetto", "Oggetto", 190.0, 70.0),
    back(el("partition", "Partizione", "Partizione", 420.0, 320.0)),
    el("send_signal", "Invio segnale", "Segnale", 190.0, 70.0),
    el("accept_event", "Attesa evento", "Evento", 190.0, 70.0),
    // State machine
    comp(el("state", "Stato", "Stato", 200.0, 92.0)),
    comp(el("composite_state", "Stato composto", "StatoComposto", 240.0, 130.0)),
    el("initial_pseudo", "Stato iniziale", "", 32.0, 32.0),
    el("final_state", "Stato finale", "", 40.0, 40.0),
    el("choice_pseudo", "Scelta", "", 66.0, 66.0),
    el("fork_bar", "Fork", "", 120.0, 12.0),
    el("join_bar", "Join", "", 120.0, 12.0),
    el("history_pseudo", "Storia", "H", 40.0, 40.0),
    // Sequence
    el("lifeline", "Lifeline", "Oggetto", 170.0, 420.0),
    el("actor_lifeline", "Attore", "Attore", 110.0, 420.0),
    el("boundary_lifeline", "Boundary", ":Boundary", 150.0, 420.0),
    el("control_lifeline", "Control", ":Control", 150.0, 420.0),
    el("entity_lifeline", "Entity", ":Entity", 150.0, 420.0),
    back(el("fragment", "Frammento combinato", "Condizione", 420.0, 220.0)),
    // Interaction overview
    el("interaction_use", "Uso di interazione", "ref: Interazione", 240.0, 100.0),
    // Timing
    back(el("timing_lifeline", "Linea temporale", "Linea", 620.0, 64.0)),
    el("timing_state", "Stato nel tempo", "Stato", 150.0, 44.0),
    // Generic
    el("note", "Nota", "Nota", 200.0, 100.0),
];

pub static RELATIONSHIP_SPECS: &[RelationshipSpec] = &[
    rel("association", "Associazione", "", true),
    rel("directed_association", "Associazione direzionata", "", true),
    rel("aggregation", "Aggregazione", "", true),
    rel("composition", "Composizione", "", true),
    rel("generalization", "Generalizzazione", "", false),
    rel("realization", "Realizzazione", "", false),
    rel("dependency", "Dipendenza", "", true),
    rel("usage", "Uso", "«use»", true),
    rel("import", "Import", "«import»", false),
    rel("access", "Accesso", "«access»", false),
    rel("merge", "Merge", "«merge»", false),
    rel("include", "Include", "«include»", false),
    rel("extend", "Extend", "«extend»", false),
    rel("link", "Link", "", true),
    rel("flow", "Flusso di controllo", "", true),
    rel("object_flow", "Flusso di oggetti", "", true),
    rel("transition", "Transizione", "", true),
    rel("connector", "Connettore", "", true),
    rel("deployment", "Deployment", "«deploy»", false),
    rel("communication_path", "Percorso di comunicazione", "", false),
    rel("manifest", "Manifest", "«manifest»", false),
    rel("extension", "Estensione", "", false),
    rel("control_flow", "Flusso di controllo", "", true),
    rel("message_sync", "Messaggio sincrono", "", true),
    rel("message_async", "Messaggio asincrono", "", true),
    rel("message_reply", "Risposta", "", true),
    rel("message_create", "Creazione", "«create»", true),
    rel("message_destroy", "Distruzione", "«destroy»", true),
    rel("timing_transition", "Transizione di stato", "", true),
];

pub static DIAGRAM_SPECS: &[DiagramSpec] = &[
    DiagramSpec {
        kind: DiagramKind::Class,
        label: "Diagramma delle classi",
        description: "Classi, interfacce, enum e relazioni strutturali.",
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
        label: "Diagramma degli oggetti",
        description: "Istanze e link in un momento specifico.",
        elements: &["object", "note"],
        relationships: &["link", "dependency"],
        default_relationship: "link",
    },
    DiagramSpec {
        kind: DiagramKind::Component,
        label: "Diagramma dei componenti",
        description: "Componenti, interfacce fornite/richieste e dipendenze.",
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
        label: "Struttura composita",
        description: "Classificatori strutturati, parti, porte e connettori.",
        elements: &["structured_classifier", "part", "port", "note"],
        relationships: &["connector", "association", "dependency", "usage"],
        default_relationship: "connector",
    },
    DiagramSpec {
        kind: DiagramKind::Package,
        label: "Diagramma dei pacchetti",
        description: "Pacchetti e dipendenze tra gruppi di elementi.",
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
        label: "Diagramma di deployment",
        description: "Nodi, dispositivi, artefatti e percorsi di comunicazione.",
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
        label: "Diagramma dei profili",
        description: "Profili, stereotipi e metaclassi per estendere UML.",
        elements: &[
            "profile",
            "stereotype",
            "metaclass",
            "class",
            "package",
            "note",
        ],
        relationships: &["extension", "generalization", "dependency", "association", "composition"],
        default_relationship: "extension",
    },
    DiagramSpec {
        kind: DiagramKind::UseCase,
        label: "Diagramma dei casi d'uso",
        description: "Attori, casi d'uso e confine del sistema.",
        elements: &["actor", "use_case", "system_boundary", "note"],
        relationships: &["association", "include", "extend", "generalization", "dependency"],
        default_relationship: "association",
    },
    DiagramSpec {
        kind: DiagramKind::Activity,
        label: "Diagramma di attività",
        description: "Azioni, decisioni, fork/join, partizioni e flussi.",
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
        label: "Macchina a stati",
        description: "Stati, pseudostati e transizioni con guardie.",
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
        label: "Diagramma di sequenza",
        description: "Lifeline e messaggi ordinati nel tempo.",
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
        label: "Diagramma di comunicazione",
        description: "Oggetti collegati con messaggi numerati.",
        elements: &["object", "actor", "note"],
        relationships: &["link"],
        default_relationship: "link",
    },
    DiagramSpec {
        kind: DiagramKind::InteractionOverview,
        label: "Panoramica delle interazioni",
        description: "Flussi di controllo tra interazioni e decisioni.",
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
        label: "Diagramma di timing",
        description: "Linee temporali e stati nel tempo.",
        elements: &["timing_lifeline", "timing_state", "note"],
        relationships: &["timing_transition"],
        default_relationship: "timing_transition",
    },
];
