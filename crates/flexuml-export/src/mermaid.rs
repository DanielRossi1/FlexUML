//! Mermaid exporter covering all 14 UML diagram kinds (native syntax where
//! Mermaid has it, faithful flowchart approximations where it does not).

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

use crate::util::{
    mermaid_member, mermaid_message, mermaid_multiplicity, mermaid_text, non_empty, IdAllocator,
};

pub fn export(diagram: &Diagram) -> String {
    match diagram.kind {
        DiagramKind::Class => export_class_family(diagram, Family::Class),
        DiagramKind::Object => export_class_family(diagram, Family::Object),
        DiagramKind::Profile => export_class_family(diagram, Family::Profile),
        DiagramKind::StateMachine => export_state(diagram),
        DiagramKind::Sequence => export_sequence(diagram),
        _ => export_flowchart(diagram),
    }
}

fn default_relation_label(kind: &str) -> &'static str {
    match kind {
        "usage" => "«use»",
        "import" => "«import»",
        "access" => "«access»",
        "merge" => "«merge»",
        "include" => "«include»",
        "extend" => "«extend»",
        "deployment" => "«deploy»",
        "manifest" => "«manifest»",
        "message_create" => "«create»",
        "message_destroy" => "«destroy»",
        "extension" => "«extension»",
        _ => "",
    }
}

fn effective_label(relationship: &Relationship) -> String {
    match non_empty(&relationship.label) {
        Some(label) => label.to_owned(),
        None => default_relation_label(relationship.kind.as_str()).to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Class family: class, object, profile
// ---------------------------------------------------------------------------

enum Family {
    Class,
    Object,
    Profile,
}

fn class_arrow(kind: &str) -> &'static str {
    match kind {
        "association" | "link" => "--",
        "directed_association" => "-->",
        "aggregation" => "o--",
        "composition" => "*--",
        "generalization" => "--|>",
        "realization" => "..|>",
        "dependency" | "usage" | "import" | "access" | "merge" => "..>",
        "extension" => "-->",
        _ => "..>",
    }
}

fn default_stereotype(kind: &str, family: &Family) -> Option<&'static str> {
    match (kind, family) {
        ("interface", _) => Some("interface"),
        ("abstract_class", _) => Some("abstract"),
        ("enum", _) => Some("enumeration"),
        ("object", _) => Some("object"),
        ("stereotype", _) => Some("stereotype"),
        ("metaclass", _) => Some("metaclass"),
        ("profile", _) => Some("profile"),
        ("note", _) => Some("note"),
        _ => None,
    }
}

fn export_class_family(diagram: &Diagram, family: Family) -> String {
    let mut out = String::from("classDiagram\n");
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = mermaid_text(&element.name);
        let needs_alias = display != alias;
        let stereotype = non_empty(&element.stereotype)
            .map(str::to_owned)
            .or_else(|| default_stereotype(element.kind.as_str(), &family).map(str::to_owned));

        let mut members: Vec<String> = Vec::new();
        for attribute in &element.attributes {
            let member = mermaid_member(attribute);
            if !member.is_empty() {
                members.push(member);
            }
        }
        for method in &element.methods {
            let member = mermaid_member(method);
            if !member.is_empty() {
                members.push(member);
            }
        }

        let header = if let Some(stereotype) = &stereotype {
            if needs_alias {
                format!(
                    "class {alias}[\"{display}\"] {{\n    <<{}>>\n",
                    mermaid_text(stereotype)
                )
            } else {
                format!("class {alias} {{\n    <<{}>>\n", mermaid_text(stereotype))
            }
        } else if needs_alias {
            format!("class {alias}[\"{display}\"] {{\n")
        } else {
            format!("class {alias} {{\n")
        };

        if stereotype.is_none() && members.is_empty() {
            if needs_alias {
                out.push_str(&format!("    class {alias}[\"{display}\"]\n"));
            } else {
                out.push_str(&format!("    class {alias}\n"));
            }
        } else {
            out.push_str("    ");
            out.push_str(&header);
            for member in &members {
                out.push_str(&format!("        {member}\n"));
            }
            out.push_str("    }\n");
        }
    }

    for relationship in &diagram.relationships {
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let arrow = class_arrow(relationship.kind.as_str());
        let src_mult = mermaid_multiplicity(&relationship.source_multiplicity);
        let dst_mult = mermaid_multiplicity(&relationship.target_multiplicity);
        let mut line = format!("    {from}");
        if !src_mult.is_empty() {
            line.push(' ');
            line.push_str(&src_mult);
        }
        line.push(' ');
        line.push_str(arrow);
        if !dst_mult.is_empty() {
            line.push(' ');
            line.push_str(&dst_mult);
        }
        line.push(' ');
        line.push_str(to);
        let label = effective_label(relationship);
        if !label.is_empty() {
            line.push_str(" : ");
            line.push_str(&mermaid_text(&label));
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------
// Sequence diagrams
// ---------------------------------------------------------------------------

fn is_lifeline(kind: &str) -> bool {
    matches!(
        kind,
        "lifeline"
            | "actor_lifeline"
            | "boundary_lifeline"
            | "control_lifeline"
            | "entity_lifeline"
    )
}

fn export_sequence(diagram: &Diagram) -> String {
    let mut out = String::from("sequenceDiagram\n");
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        if !is_lifeline(element.kind.as_str()) {
            continue;
        }
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = mermaid_text(&element.name);
        match element.kind.as_str() {
            "actor_lifeline" => out.push_str(&format!("    actor {alias} as {display}\n")),
            "boundary_lifeline" => out.push_str(&format!(
                "    participant {alias} as «boundary» {display}\n"
            )),
            "control_lifeline" => {
                out.push_str(&format!("    participant {alias} as «control» {display}\n"))
            }
            "entity_lifeline" => {
                out.push_str(&format!("    participant {alias} as «entity» {display}\n"))
            }
            _ => out.push_str(&format!("    participant {alias} as {display}\n")),
        }
    }

    for element in &diagram.elements {
        match element.kind.as_str() {
            "fragment" => {
                let operator = element
                    .props
                    .get("operator")
                    .map(String::as_str)
                    .unwrap_or("alt");
                let guard = mermaid_text(&element.name);
                if guard.is_empty() {
                    out.push_str(&format!("    %% combined fragment [{operator}]\n"));
                } else {
                    out.push_str(&format!("    %% combined fragment [{operator}] {guard}\n"));
                }
            }
            "note" => {
                out.push_str(&format!("    %% note: {}\n", mermaid_text(&element.name)));
            }
            _ => {}
        }
    }

    let lifelines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_lifeline(element.kind.as_str()))
        .collect();
    let first = lifelines.first().and_then(|element| ids.get(&element.id));
    let last = lifelines.last().and_then(|element| ids.get(&element.id));

    for relationship in diagram.sorted_messages() {
        if !relationship.kind.as_str().starts_with("message_") {
            continue;
        }
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let arrow = match relationship.kind.as_str() {
            "message_async" => "-)",
            "message_reply" => "-->>",
            "message_destroy" => "-x",
            _ => "->>",
        };
        let label = effective_label(relationship);
        let mut line = format!("    {from}{arrow}{to}");
        if !label.is_empty() {
            line.push_str(": ");
            line.push_str(&mermaid_message(&label));
        }
        out.push_str(&line);
        out.push('\n');
    }

    // Keep note elements visible even if they are not linked to messages.
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            if let (Some(first), Some(last)) = (first, last) {
                out.push_str(&format!(
                    "    Note over {first},{last}: {}\n",
                    mermaid_message(&element.name)
                ));
            }
        }
    }

    out
}

// ---------------------------------------------------------------------------
// State machine diagrams
// ---------------------------------------------------------------------------

fn export_state(diagram: &Diagram) -> String {
    let mut out = String::from("stateDiagram-v2\n    direction LR\n");
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        let kind = element.kind.as_str();
        match kind {
            "initial_pseudo" | "final_state" => {}
            "choice_pseudo" | "fork_bar" | "join_bar" => {
                let alias = ids.alias(&element.id, &element.name, kind);
                let keyword = match kind {
                    "choice_pseudo" => "choice",
                    "fork_bar" => "fork",
                    _ => "join",
                };
                out.push_str(&format!("    state {alias} <<{keyword}>>\n"));
            }
            "history_pseudo" => {
                let alias = ids.alias(&element.id, &element.name, kind);
                let display = if element.name.trim().is_empty() {
                    "H".to_owned()
                } else {
                    mermaid_text(&element.name)
                };
                out.push_str(&format!("    state \"{display}\" as {alias}\n"));
            }
            "note" => {}
            _ => {
                let alias = ids.alias(&element.id, &element.name, kind);
                let display = mermaid_text(&element.name);
                out.push_str(&format!("    state \"{display}\" as {alias}\n"));
                for activity in &element.attributes {
                    let line = mermaid_member(activity);
                    if !line.is_empty() {
                        out.push_str(&format!("    note right of {alias} : {line}\n"));
                    }
                }
            }
        }
    }

    let endpoint = |element_id: &str| -> Option<String> {
        let element = diagram.element(element_id)?;
        match element.kind.as_str() {
            "initial_pseudo" | "final_state" => Some("[*]".to_owned()),
            "choice_pseudo" | "fork_bar" | "join_bar" | "history_pseudo" | "state"
            | "composite_state" => ids.get(element_id).map(str::to_owned),
            _ => None,
        }
    };

    for relationship in &diagram.relationships {
        if relationship.kind.as_str() != "transition" {
            continue;
        }
        let (Some(from), Some(to)) = (endpoint(&relationship.from), endpoint(&relationship.to))
        else {
            continue;
        };
        if from == "[*]" && to == "[*]" {
            continue;
        }
        let mut line = format!("    {from} --> {to}");
        let label = effective_label(relationship);
        if !label.is_empty() {
            line.push_str(" : ");
            line.push_str(&mermaid_text(&label));
        }
        out.push_str(&line);
        out.push('\n');
    }

    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            let text = mermaid_message(&element.name);
            if let Some(anchor) = diagram
                .elements
                .iter()
                .find(|candidate| {
                    matches!(
                        candidate.kind.as_str(),
                        "state" | "composite_state" | "choice_pseudo" | "fork_bar" | "join_bar"
                    )
                })
                .and_then(|candidate| ids.get(&candidate.id))
            {
                out.push_str(&format!("    note right of {anchor} : {text}\n"));
            }
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Flowchart-based diagrams
// ---------------------------------------------------------------------------

fn flowchart_direction(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Activity | DiagramKind::InteractionOverview => "TD",
        _ => "LR",
    }
}

fn flowchart_shape(kind: &str, label: &str) -> String {
    match kind {
        "actor" | "use_case" => format!("([\"{label}\"])"),
        "component" => format!("[[\"{label}\"]]"),
        "provided_interface" | "required_interface" => format!("((\"{label}\"))"),
        "port" => format!("[\"◫ {label}\"]"),
        "artifact" => format!("[/\"{label}\"/]"),
        "package"
        | "structured_classifier"
        | "node"
        | "device"
        | "execution_environment"
        | "profile"
        | "interaction_use"
        | "timing_lifeline" => format!("[[\"{label}\"]]"),
        "action" | "timing_state" => format!("(\"{label}\")"),
        "initial_node" | "initial_pseudo" => format!("((\"{label}\"))"),
        "final_node" | "final_state" => format!("(((\"{label}\")))"),
        "flow_final_node" => format!("((\"✕ {label}\"))"),
        "decision_node" | "merge_node" => format!("{{\"{label}\"}}"),
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => format!("[\"{label}\"]"),
        "send_signal" => format!("[/\"{label}\"/]"),
        "accept_event" | "note" => format!(">\"{label}\"]"),
        "object_node" => format!("[\"{label}\"]"),
        _ => format!("[\"{label}\"]"),
    }
}

fn node_label(element: &Element) -> String {
    let name = mermaid_text(&element.name);
    let mut parts: Vec<String> = Vec::new();
    if let Some(stereotype) = non_empty(&element.stereotype) {
        parts.push(format!("«{}»", mermaid_text(stereotype)));
    }
    let kind = element.kind.as_str();
    let default_text = match kind {
        "initial_node" | "initial_pseudo" => "●",
        "final_node" | "final_state" => "◉",
        "flow_final_node" => "",
        "decision_node" | "merge_node" => "◆",
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => "━━━━",
        "provided_interface" | "required_interface" => {
            if name.is_empty() {
                "Interface"
            } else {
                name.as_str()
            }
        }
        "note" => {
            if name.is_empty() {
                "Note"
            } else {
                name.as_str()
            }
        }
        _ => {
            if name.is_empty() {
                " "
            } else {
                name.as_str()
            }
        }
    };
    match kind {
        "initial_node" | "initial_pseudo" | "final_node" | "final_state" | "flow_final_node"
        | "decision_node" | "merge_node" | "fork_node" | "join_node" | "fork_bar" | "join_bar" => {
            if name.is_empty() {
                default_text.to_owned()
            } else {
                name.clone()
            }
        }
        "provided_interface" => format!("◯ {}", default_text),
        "required_interface" => format!("◒ {}", default_text),
        _ => {
            parts.push(default_text.to_owned());
            parts.join(" ")
        }
    }
}

fn flowchart_arrow(kind: &str) -> (&'static str, bool) {
    // (arrow token, default label)
    match kind {
        "flow" | "object_flow" | "control_flow" => ("-->", false),
        "timing_transition" => ("-->", true),
        "generalization" => ("-.->", false),
        "realization" | "usage" | "dependency" | "import" | "access" | "merge" | "include"
        | "extend" | "deployment" | "manifest" => ("-.->", false),
        "association" | "link" | "connector" | "communication_path" => ("---", false),
        _ => ("-->", false),
    }
}

fn is_container_kind(kind: &str) -> bool {
    matches!(
        kind,
        "system_boundary" | "partition" | "fragment" | "timing_lifeline"
    )
}

fn export_flowchart(diagram: &Diagram) -> String {
    let direction = flowchart_direction(diagram.kind);
    let mut out = format!("flowchart {direction}\n");
    let mut ids = IdAllocator::new();

    // Allocate aliases in declaration order.
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }

    let container = diagram.elements.iter().find(|element| match diagram.kind {
        DiagramKind::UseCase => element.kind.as_str() == "system_boundary",
        DiagramKind::Activity => element.kind.as_str() == "partition",
        _ => false,
    });

    let declare = |out: &mut String, element: &Element, indent: &str| {
        let alias = ids.get(&element.id).unwrap_or("node");
        let kind = element.kind.as_str();
        let label = node_label(element);
        let shape = flowchart_shape(kind, &label);
        out.push_str(&format!("{indent}{alias}{shape}\n"));
    };

    if let Some(container) = container {
        let alias = ids.get(&container.id).unwrap_or("container");
        let label = mermaid_text(&container.name);
        out.push_str(&format!("    subgraph {alias}[\"{label}\"]\n"));
        for element in &diagram.elements {
            if element.id == container.id || is_container_kind(element.kind.as_str()) {
                continue;
            }
            declare(&mut out, element, "        ");
        }
        out.push_str("    end\n");
        for element in &diagram.elements {
            if is_container_kind(element.kind.as_str()) && element.id != container.id {
                declare(&mut out, element, "    ");
            }
        }
    } else {
        for element in &diagram.elements {
            if is_container_kind(element.kind.as_str()) {
                // Containers without grouping still render as labelled boxes.
                declare(&mut out, element, "    ");
            } else {
                declare(&mut out, element, "    ");
            }
        }
    }

    for relationship in &diagram.relationships {
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let (arrow, _) = flowchart_arrow(relationship.kind.as_str());
        let mut line = format!("    {from} {arrow} {to}");
        let label = effective_label(relationship);
        if !label.is_empty() {
            line.push_str(" : ");
            line.push_str(&mermaid_text(&label));
        }
        out.push_str(&line);
        out.push('\n');
    }

    // Style hints for special nodes.
    out.push_str("    classDef actor fill:#eef2ff,stroke:#6366f1,color:#1e1b4b\n");
    out.push_str(
        "    classDef boundary fill:#f8fafc,stroke:#94a3b8,stroke-dasharray: 6 4,color:#0f172a\n",
    );
    out.push_str("    classDef note fill:#fef9c3,stroke:#eab308,color:#422006\n");
    let actor_aliases: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|element| matches!(element.kind.as_str(), "actor" | "actor_lifeline"))
        .filter_map(|element| ids.get(&element.id))
        .collect();
    if !actor_aliases.is_empty() {
        out.push_str(&format!("    class {} actor\n", actor_aliases.join(",")));
    }
    let boundary_aliases: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|element| {
            matches!(
                element.kind.as_str(),
                "system_boundary" | "partition" | "fragment" | "timing_lifeline"
            )
        })
        .filter_map(|element| ids.get(&element.id))
        .collect();
    if !boundary_aliases.is_empty() {
        out.push_str(&format!(
            "    class {} boundary\n",
            boundary_aliases.join(",")
        ));
    }
    let note_aliases: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "note")
        .filter_map(|element| ids.get(&element.id))
        .collect();
    if !note_aliases.is_empty() {
        out.push_str(&format!("    class {} note\n", note_aliases.join(",")));
    }

    out
}
