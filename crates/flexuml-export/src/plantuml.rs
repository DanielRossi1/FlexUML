//! PlantUML exporter covering all 14 UML diagram kinds.

use std::collections::BTreeMap;

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

use crate::util::{non_empty, plantuml_label, plantuml_multiplicity, plantuml_text, IdAllocator};

pub fn export(diagram: &Diagram) -> String {
    let body = match diagram.kind {
        DiagramKind::Class => class_family(diagram, Family::Class),
        DiagramKind::Object => class_family(diagram, Family::Object),
        DiagramKind::Profile => class_family(diagram, Family::Profile),
        DiagramKind::UseCase => usecase(diagram),
        DiagramKind::Component
        | DiagramKind::CompositeStructure
        | DiagramKind::Package
        | DiagramKind::Deployment => component_like(diagram),
        DiagramKind::Activity | DiagramKind::InteractionOverview => activity_like(diagram),
        DiagramKind::StateMachine => state_machine(diagram),
        DiagramKind::Sequence => sequence(diagram),
        DiagramKind::Communication => communication(diagram),
        DiagramKind::Timing => timing(diagram),
    };
    let mut out = String::from("@startuml\n");
    let title = plantuml_text(&diagram.title);
    if !title.is_empty() {
        out.push_str(&format!("title {title}\n"));
    }
    out.push_str(&body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("@enduml\n");
    out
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

fn uml_arrow(kind: &str) -> &'static str {
    match kind {
        "association" | "link" | "connector" | "communication_path" => "--",
        "directed_association" => "-->",
        "aggregation" => "o--",
        "composition" => "*--",
        "generalization" => "--|>",
        "realization" => "..|>",
        "dependency" | "usage" | "import" | "access" | "merge" | "include" | "extend"
        | "deployment" | "manifest" => "..>",
        "extension" => "-->",
        "flow" | "object_flow" | "control_flow" | "transition" => "-->",
        _ => "..>",
    }
}

fn relation_line(ids: &IdAllocator, relationship: &Relationship, arrow: &str) -> Option<String> {
    let from = ids.get(&relationship.from)?;
    let to = ids.get(&relationship.to)?;
    let mut line = from.to_owned();
    let src_mult = plantuml_multiplicity(&relationship.source_multiplicity);
    if !src_mult.is_empty() {
        line.push(' ');
        line.push_str(&src_mult);
    }
    line.push(' ');
    line.push_str(arrow);
    let dst_mult = plantuml_multiplicity(&relationship.target_multiplicity);
    if !dst_mult.is_empty() {
        line.push(' ');
        line.push_str(&dst_mult);
    }
    line.push(' ');
    line.push_str(to);
    let label = effective_label(relationship);
    if !label.is_empty() {
        line.push_str(" : ");
        line.push_str(&plantuml_label(&label));
    }
    Some(line)
}

fn member_lines(element: &Element, include_methods: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for attribute in &element.attributes {
        let trimmed = attribute.trim();
        if !trimmed.is_empty() {
            lines.push(trimmed.to_owned());
        }
    }
    if include_methods {
        let methods: Vec<String> = element
            .methods
            .iter()
            .map(|method| method.trim().to_owned())
            .filter(|method| !method.is_empty())
            .collect();
        if !methods.is_empty() {
            if !lines.is_empty() {
                lines.push("--".to_owned());
            }
            lines.extend(methods);
        }
    }
    lines
}

fn push_body(declaration: &str, members: &[String], lines: &mut Vec<String>) {
    if members.is_empty() {
        lines.push(declaration.to_owned());
    } else {
        lines.push(format!("{declaration} {{"));
        for member in members {
            lines.push(format!("  {member}"));
        }
        lines.push("}".to_owned());
    }
}

// ---------------------------------------------------------------------------
// Class / object / profile family
// ---------------------------------------------------------------------------

enum Family {
    Class,
    Object,
    Profile,
}

fn class_family(diagram: &Diagram, family: Family) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let kind = element.kind.as_str();
        let display = plantuml_text(&element.name);
        match kind {
            "note" => lines.push(format!("note \"{display}\" as {alias}")),
            "package" => lines.push(format!("package \"{display}\" as {alias} {{}}")),
            _ => {
                let keyword = match kind {
                    "interface" => "interface",
                    "abstract_class" => "abstract class",
                    "enum" => "enum",
                    _ if matches!(family, Family::Object) || kind == "object" => "object",
                    _ => "class",
                };
                let default_stereotype = match kind {
                    "stereotype" => Some("stereotype"),
                    "metaclass" => Some("metaclass"),
                    "profile" => Some("profile"),
                    "structured_classifier" => Some("structuredClassifier"),
                    _ => None,
                };
                let stereotype = non_empty(&element.stereotype)
                    .map(str::to_owned)
                    .or_else(|| default_stereotype.map(str::to_owned));
                let mut header = format!("{keyword} \"{display}\" as {alias}");
                if let Some(stereotype) = stereotype {
                    if !matches!(kind, "interface" | "abstract_class" | "enum") {
                        header.push_str(&format!(" <<{}>>", plantuml_text(&stereotype)));
                    }
                }
                let members = if kind == "enum" {
                    element
                        .attributes
                        .iter()
                        .map(|value| value.trim().to_owned())
                        .filter(|value| !value.is_empty())
                        .collect::<Vec<_>>()
                } else {
                    member_lines(element, true)
                };
                push_body(&header, &members, &mut lines);
            }
        }
    }

    for relationship in &diagram.relationships {
        let arrow = if relationship.kind.as_str() == "extension" {
            "-->"
        } else {
            uml_arrow(relationship.kind.as_str())
        };
        if let Some(line) = relation_line(&ids, relationship, arrow) {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Component / composite structure / package / deployment
// ---------------------------------------------------------------------------

fn component_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let kind = element.kind.as_str();
        let display = plantuml_text(&element.name);
        let explicit = non_empty(&element.stereotype)
            .map(|value| format!(" <<{}>>", plantuml_text(value)))
            .unwrap_or_default();
        match kind {
            "component" => lines.push(format!("component \"{display}\" as {alias}{explicit}")),
            "provided_interface" => lines.push(format!("interface \"{display}\" as {alias}")),
            "required_interface" => {
                lines.push(format!("interface \"{display}\" as {alias} <<required>>"))
            }
            "port" => lines.push(format!("rectangle \"{display}\" as {alias} <<port>>")),
            "artifact" => lines.push(format!("artifact \"{display}\" as {alias}{explicit}")),
            "node" => lines.push(format!("node \"{display}\" as {alias}{explicit}")),
            "device" => lines.push(format!("node \"{display}\" as {alias} <<device>>")),
            "execution_environment" => lines.push(format!(
                "node \"{display}\" as {alias} <<executionEnvironment>>"
            )),
            "package" => lines.push(format!("package \"{display}\" as {alias} {{}}")),
            "structured_classifier" => {
                let header = format!("class \"{display}\" as {alias} <<structuredClassifier>>");
                push_body(&header, &member_lines(element, true), &mut lines);
            }
            "part" => {
                let header = format!("class \"{display}\" as {alias} <<part>>");
                push_body(&header, &member_lines(element, true), &mut lines);
            }
            "class" => {
                let header = format!("class \"{display}\" as {alias}{explicit}");
                push_body(&header, &member_lines(element, true), &mut lines);
            }
            "note" => lines.push(format!("note \"{display}\" as {alias}")),
            _ => lines.push(format!("rectangle \"{display}\" as {alias}{explicit}")),
        }
    }

    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Use case
// ---------------------------------------------------------------------------

fn usecase(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }

    let boundary = diagram
        .elements
        .iter()
        .find(|element| element.kind.as_str() == "system_boundary");

    if let Some(boundary) = boundary {
        let alias = ids.get(&boundary.id).unwrap_or("system");
        lines.push(format!(
            "rectangle \"{}\" as {alias} {{",
            plantuml_text(&boundary.name)
        ));
        for element in &diagram.elements {
            if element.kind.as_str() == "use_case" {
                let alias = ids.get(&element.id).unwrap_or("uc");
                lines.push(format!(
                    "  usecase \"{}\" as {alias}",
                    plantuml_text(&element.name)
                ));
            }
        }
        lines.push("}".to_owned());
    }

    for element in &diagram.elements {
        let alias = ids.get(&element.id).unwrap_or("node");
        let display = plantuml_text(&element.name);
        match element.kind.as_str() {
            "actor" => lines.push(format!("actor \"{display}\" as {alias}")),
            "use_case" if boundary.is_none() => {
                lines.push(format!("usecase \"{display}\" as {alias}"))
            }
            "system_boundary" if Some(&element.id) != boundary.map(|item| &item.id) => {
                lines.push(format!("rectangle \"{display}\" as {alias}"));
            }
            "note" => lines.push(format!("note \"{display}\" as {alias}")),
            _ => {}
        }
    }

    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Activity & interaction overview
// ---------------------------------------------------------------------------

fn activity_node(element: &Element, alias: &str) -> String {
    let kind = element.kind.as_str();
    let display = plantuml_text(&element.name);
    let explicit = non_empty(&element.stereotype)
        .map(|value| format!(" <<{}>>", plantuml_text(value)))
        .unwrap_or_default();
    match kind {
        "initial_node" | "initial_pseudo" => format!("circle \"●\" as {alias}"),
        "final_node" | "final_state" => format!("circle \"◉\" as {alias}"),
        "flow_final_node" => format!("circle \"✕\" as {alias}"),
        "decision_node" | "merge_node" => {
            let label = if display.is_empty() {
                "◆".to_owned()
            } else {
                display
            };
            format!("hexagon \"{label}\" as {alias} <<decision>>")
        }
        "fork_node" | "join_node" => format!("rectangle \"━━━\" as {alias} <<fork>>"),
        "action" => format!("rectangle \"{display}\" as {alias}{explicit}"),
        "object_node" => format!("rectangle \"{display}\" as {alias} <<object>>"),
        "send_signal" => format!("rectangle \"{display}\" as {alias} <<sendSignal>>"),
        "accept_event" => format!("rectangle \"{display}\" as {alias} <<acceptEvent>>"),
        "interaction_use" => format!("rectangle \"{display}\" as {alias} <<ref>>"),
        "partition" => format!("rectangle \"{display}\" as {alias} <<partition>>"),
        "note" => format!("note \"{display}\" as {alias}"),
        _ => format!("rectangle \"{display}\" as {alias}{explicit}"),
    }
}

fn activity_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }

    let partition = diagram
        .elements
        .iter()
        .find(|element| element.kind.as_str() == "partition");

    if let Some(partition) = partition {
        let alias = ids.get(&partition.id).unwrap_or("partition");
        lines.push(format!(
            "rectangle \"{}\" as {alias} <<partition>> {{",
            plantuml_text(&partition.name)
        ));
        for element in &diagram.elements {
            if element.kind.as_str() == "partition" {
                continue;
            }
            let alias = ids.get(&element.id).unwrap_or("node");
            lines.push(format!("  {}", activity_node(element, alias)));
        }
        lines.push("}".to_owned());
    } else {
        for element in &diagram.elements {
            let alias = ids.get(&element.id).unwrap_or("node");
            lines.push(activity_node(element, alias));
        }
    }

    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, "-->") {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// State machine
// ---------------------------------------------------------------------------

fn state_machine(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        let kind = element.kind.as_str();
        let alias = ids.alias(&element.id, &element.name, kind);
        let display = plantuml_text(&element.name);
        match kind {
            "initial_pseudo" | "final_state" => {}
            "choice_pseudo" => {
                let label = if display.is_empty() {
                    "choice".to_owned()
                } else {
                    display
                };
                lines.push(format!("state \"{label}\" as {alias} <<choice>>"));
            }
            "fork_bar" => lines.push(format!("state \"fork\" as {alias} <<fork>>")),
            "join_bar" => lines.push(format!("state \"join\" as {alias} <<join>>")),
            "history_pseudo" => {
                let label = if display.is_empty() {
                    "H".to_owned()
                } else {
                    display
                };
                lines.push(format!("state \"{label}\" as {alias} <<history>>"));
            }
            "note" => lines.push(format!("note \"{display}\" as {alias}")),
            _ => {
                lines.push(format!("state \"{display}\" as {alias}"));
                for activity in &element.attributes {
                    let trimmed = activity.trim();
                    if !trimmed.is_empty() {
                        lines.push(format!("{alias} : {trimmed}"));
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
        match relationship.kind.as_str() {
            "transition" => {
                let (Some(from), Some(to)) =
                    (endpoint(&relationship.from), endpoint(&relationship.to))
                else {
                    continue;
                };
                if from == "[*]" && to == "[*]" {
                    continue;
                }
                let mut line = format!("{from} --> {to}");
                let label = effective_label(relationship);
                if !label.is_empty() {
                    line.push_str(" : ");
                    line.push_str(&plantuml_label(&label));
                }
                lines.push(line);
            }
            _ => {
                if let Some(line) =
                    relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
                {
                    lines.push(line);
                }
            }
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Sequence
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

fn sequence(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        if !is_lifeline(element.kind.as_str()) {
            continue;
        }
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = plantuml_text(&element.name);
        match element.kind.as_str() {
            "actor_lifeline" => lines.push(format!("actor \"{display}\" as {alias}")),
            "boundary_lifeline" => lines.push(format!("boundary \"{display}\" as {alias}")),
            "control_lifeline" => lines.push(format!("control \"{display}\" as {alias}")),
            "entity_lifeline" => lines.push(format!("entity \"{display}\" as {alias}")),
            _ => lines.push(format!("participant \"{display}\" as {alias}")),
        }
    }

    let lifelines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_lifeline(element.kind.as_str()))
        .collect();
    let first = lifelines.first().and_then(|element| ids.get(&element.id));
    let last = lifelines.last().and_then(|element| ids.get(&element.id));

    for element in &diagram.elements {
        match element.kind.as_str() {
            "fragment" => {
                let operator = element
                    .props
                    .get("operator")
                    .map(String::as_str)
                    .unwrap_or("alt");
                lines.push(format!(
                    "' combined fragment [{operator}] {}",
                    plantuml_text(&element.name)
                ));
            }
            "note" => {
                if let (Some(first), Some(last)) = (first, last) {
                    lines.push(format!(
                        "note over {first}, {last} : {}",
                        plantuml_label(&element.name)
                    ));
                } else {
                    lines.push(format!("' note: {}", plantuml_text(&element.name)));
                }
            }
            _ => {}
        }
    }

    for relationship in diagram.sorted_messages() {
        if !relationship.kind.as_str().starts_with("message_") {
            continue;
        }
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let arrow = match relationship.kind.as_str() {
            "message_async" => "->>",
            "message_reply" => "-->",
            _ => "->",
        };
        let mut label = effective_label(relationship);
        if label.is_empty() {
            label = "message".to_owned();
        }
        lines.push(format!("{from} {arrow} {to} : {}", plantuml_label(&label)));
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Communication
// ---------------------------------------------------------------------------

fn communication(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = plantuml_text(&element.name);
        match element.kind.as_str() {
            "object" => {
                let header = format!("object \"{display}\" as {alias}");
                push_body(&header, &member_lines(element, false), &mut lines);
            }
            "actor" => lines.push(format!("actor \"{display}\" as {alias}")),
            "note" => lines.push(format!("note \"{display}\" as {alias}")),
            _ => lines.push(format!("object \"{display}\" as {alias}")),
        }
    }
    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// Timing
// ---------------------------------------------------------------------------

fn timing_state_label(raw: &str) -> String {
    let trimmed = plantuml_text(raw);
    if trimmed.is_empty() {
        return "State".to_owned();
    }
    let simple = trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !trimmed
            .chars()
            .next()
            .map(|ch| ch.is_ascii_digit())
            .unwrap_or(false);
    if simple {
        trimmed
    } else {
        format!("\"{trimmed}\"")
    }
}

fn timing(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    let lanes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "timing_lifeline")
        .collect();
    for lane in &lanes {
        let alias = ids.alias(&lane.id, &lane.name, "lane");
        let display = plantuml_text(&lane.name);
        lines.push(format!("robust \"{display}\" as {alias}"));
    }
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            lines.push(format!("' note: {}", plantuml_text(&element.name)));
        }
    }

    // Group state intervals by lane.
    let mut events: BTreeMap<i64, Vec<(String, String)>> = BTreeMap::new();
    for element in &diagram.elements {
        if element.kind.as_str() != "timing_state" {
            continue;
        }
        let lane = element
            .parent
            .as_deref()
            .and_then(|parent| lanes.iter().copied().find(|lane| lane.id == parent))
            .or_else(|| {
                lanes.iter().copied().find(|lane| {
                    let center = element.y + element.height / 2.0;
                    center >= lane.y - 4.0 && center <= lane.y + lane.height + 4.0
                })
            })
            .or_else(|| {
                if lanes.len() == 1 {
                    lanes.first().copied()
                } else {
                    lanes.iter().copied().min_by(|a, b| {
                        let da = (element.y - a.y).abs();
                        let db = (element.y - b.y).abs();
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    })
                }
            });
        let Some(lane) = lane else { continue };
        let Some(lane_alias) = ids.get(&lane.id) else {
            continue;
        };
        let time = element.x.round().max(0.0) as i64;
        events
            .entry(time)
            .or_default()
            .push((lane_alias.to_owned(), timing_state_label(&element.name)));
    }

    for (time, assignments) in events {
        lines.push(format!("@{time}"));
        for (lane_alias, state) in assignments {
            lines.push(format!("{lane_alias} is {state}"));
        }
    }

    lines.join("\n") + "\n"
}
