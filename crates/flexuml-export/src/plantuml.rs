//! PlantUML exporter covering all 23 diagram kinds.

use std::collections::{BTreeMap, BTreeSet};

use flexuml_domain::neural;
use flexuml_domain::text::rich::{self, Script};
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

use crate::util::{
    map_texts, name_pictures, non_empty, plantuml_label, plantuml_multiplicity, plantuml_text,
    IdAllocator,
};

/// Stand-ins for `<sub>`, `</sub>`, `<sup>` and `</sup>` while the text is
/// escaped. They are private use characters that never reach the output.
const TAGS: [(char, &str); 4] = [
    ('\u{F8F0}', "<sub>"),
    ('\u{F8F1}', "</sub>"),
    ('\u{F8F2}', "<sup>"),
    ('\u{F8F3}', "</sup>"),
];

/// Math markup of a text, with the script tags still to be written.
fn script_marks(text: &str) -> String {
    rich::runs(text)
        .into_iter()
        .map(|run| match run.script {
            Script::Normal => run.text,
            Script::Sub => format!("{}{}{}", TAGS[0].0, run.text, TAGS[1].0),
            Script::Super => format!("{}{}{}", TAGS[2].0, run.text, TAGS[3].0),
        })
        .collect()
}

pub fn export(diagram: &Diagram) -> String {
    let mut out = export_marked(&name_pictures(map_texts(diagram, script_marks)));
    for (mark, tag) in TAGS {
        if out.contains(mark) {
            out = out.replace(mark, tag);
        }
    }
    out
}

fn export_marked(diagram: &Diagram) -> String {
    let body = match diagram.kind {
        DiagramKind::Class => class_family(diagram, Family::Class),
        DiagramKind::Object => class_family(diagram, Family::Object),
        DiagramKind::Profile => class_family(diagram, Family::Profile),
        DiagramKind::UseCase => usecase(diagram),
        DiagramKind::Component
        | DiagramKind::CompositeStructure
        | DiagramKind::Package
        | DiagramKind::Deployment
        | DiagramKind::AiArchitecture
        | DiagramKind::NeuralArchitecture => component_like(diagram),
        DiagramKind::Activity | DiagramKind::InteractionOverview => activity_like(diagram),
        DiagramKind::StateMachine => state_machine(diagram),
        DiagramKind::Sequence => sequence(diagram),
        DiagramKind::Communication => communication(diagram),
        DiagramKind::Timing => timing(diagram),
        DiagramKind::C4Context
        | DiagramKind::C4Container
        | DiagramKind::C4Component
        | DiagramKind::C4Code => c4_like(diagram),
        DiagramKind::Dag | DiagramKind::Dfd | DiagramKind::Graph => graph_like(diagram),
    };
    let mut out = String::from("@startuml\n");
    let title = puml_text(&diagram.title);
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
        "exception_handler" => "«exception»",
        "interface_provided" => "«provided»",
        "interface_required" => "«required»",
        "c4_contains" => "contains",
        "ai_retrieves" => "«retrieve»",
        "ai_delegates" => "«delegate»",
        "ai_guards" => "«guard»",
        _ => "",
    }
}

fn effective_label(relationship: &Relationship) -> String {
    match non_empty(&relationship.label) {
        Some(label) => label.to_owned(),
        None => default_relation_label(relationship.kind.as_str()).to_owned(),
    }
}

/// Escapes the creole markers that PlantUML reads inside labels: `~` is the
/// escape character and a leading `#` starts a numbered list item.
fn escape_creole(raw: &str) -> String {
    // Numeric entities are read in names, members, messages and notes alike.
    // A `~` escape is not, since `~~` is a creole marker in messages and notes.
    // The brackets are escaped so that `[[text]]` cannot become a link.
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&#38;"),
            '~' => out.push_str("&#126;"),
            '#' => out.push_str("&#35;"),
            '[' => out.push_str("&#91;"),
            '<' => out.push_str("&#60;"),
            '>' => out.push_str("&#62;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Strips one outer pair of square brackets, so a guard is written as plain text.
fn strip_guard_brackets(raw: &str) -> &str {
    let trimmed = raw.trim();
    match trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(inner) => inner.trim(),
        None => trimmed,
    }
}

/// Quoted label text for PlantUML, see `util::plantuml_text`.
fn puml_text(raw: &str) -> String {
    plantuml_text(&escape_creole(raw))
}

/// Label content for PlantUML, see `util::plantuml_label`.
fn puml_label(raw: &str) -> String {
    plantuml_label(&escape_creole(raw))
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
        "flow" | "object_flow" | "control_flow" | "transition" | "danger" => "-->",
        "exception_handler" => "..>",
        "interface_provided" => "--",
        "interface_required" => "..>",
        "c4_uses" | "c4_contains" | "dag_dependency" | "data_flow" | "graph_edge" => "-->",
        "graph_link" => "--",
        "ai_invokes" => "-->",
        "ai_guards" => "-[dotted]->",
        "nn_flow" | "nn_condition" | "nn_dense" => "-->",
        "nn_shared" => "..",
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
    let mut label = effective_label(relationship);
    for key in ["technology", "protocol"] {
        if let Some(extra) = relationship
            .props
            .get(key)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            if !label.contains(extra) {
                if label.is_empty() {
                    label = extra.to_owned();
                } else {
                    label = format!("{label} [{extra}]");
                }
            }
        }
    }
    if let Some(direction) = relationship
        .props
        .get("direction")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        if direction == "bidirectional" && !label.to_ascii_lowercase().contains("bidirectional") {
            if label.is_empty() {
                label = "bidirectional".to_owned();
            } else {
                label = format!("{label} [bidirectional]");
            }
        }
    }
    if !label.is_empty() {
        line.push_str(" : ");
        line.push_str(&puml_label(&label));
    }
    Some(line)
}

/// A class member. The visibility sign and the `{static}` or `{abstract}`
/// modifiers in front of it are written raw, because PlantUML reads them there.
/// Only the rest of the line is escaped, so `#` stays protected and not a tilde.
fn member_text(raw: &str) -> String {
    // The modifiers and the sign are kept as written, with the spaces around them.
    let text = raw.trim();
    let bytes = text.as_bytes();
    let mut pos = 0;
    let mut sign_seen = false;
    loop {
        while pos < text.len() && text.as_bytes()[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < text.len() && bytes[pos] == b'{' {
            if let Some(close) = text[pos..].find('}') {
                pos += close + 1;
                continue;
            }
        }
        match text[pos..].chars().next() {
            Some(sign) if !sign_seen && "+-#~".contains(sign) => {
                sign_seen = true;
                pos += sign.len_utf8();
            }
            _ => break,
        }
    }
    let prefix = text[..pos].trim_end();
    let body = puml_text(text[pos..].trim_start());
    if body.is_empty() {
        String::new()
    } else {
        format!("{prefix} {body}").trim_start().to_owned()
    }
}

fn member_lines(element: &Element, include_methods: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for attribute in &element.attributes {
        let trimmed = member_text(attribute);
        if !trimmed.is_empty() {
            lines.push(trimmed);
        }
    }
    if include_methods {
        let methods: Vec<String> = element
            .methods
            .iter()
            .map(|method| member_text(method))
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

/// Emits the elements whose package is `parent`, nesting their contents.
fn class_scope(
    diagram: &Diagram,
    ids: &IdAllocator,
    family: &Family,
    parent: Option<&str>,
    depth: usize,
    lines: &mut Vec<String>,
) {
    let package_of = |element: &Element| {
        element
            .parent
            .as_deref()
            .and_then(|id| diagram.element(id))
            .filter(|p| p.kind.as_str() == "package" && p.id != element.id)
            .map(|p| p.id.as_str())
    };
    for element in &diagram.elements {
        if package_of(element) != parent {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        let kind = element.kind.as_str();
        let display = puml_text(&element.name);
        match kind {
            "note" => lines.push(format!(
                "note \"{}\" as {alias}",
                plantuml_note_text(element)
            )),
            "package" => {
                lines.push(format!("package \"{display}\" as {alias} {{"));
                if depth < 12 {
                    class_scope(diagram, ids, family, Some(&element.id), depth + 1, lines);
                }
                lines.push("}".to_owned());
            }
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
                        header.push_str(&format!(" <<{}>>", puml_text(&stereotype)));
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
                push_body(&header, &members, lines);
            }
        }
    }
}

fn class_family(diagram: &Diagram, family: Family) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    class_scope(diagram, &ids, &family, None, 0, &mut lines);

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

fn is_wrap_container(kind: &str) -> bool {
    matches!(
        kind,
        "package"
            | "architecture_boundary"
            | "system_boundary"
            | "node"
            | "device"
            | "execution_environment"
            | "container"
            | "graph_group"
            | "nn_group"
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphMode {
    Uml,
    C4,
    Data,
}

fn valid_hex(color: &Option<String>) -> Option<String> {
    let raw = color.as_deref()?.trim();
    if raw.starts_with('#')
        && matches!(raw.len(), 4 | 5 | 7 | 9)
        && raw[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        Some(raw.to_owned())
    } else {
        None
    }
}

/// A layer, figure or operator of a neural architecture. The stereotype names
/// the kind, `params` and `dims` follow the name on their own lines.
fn neural_line(element: &Element, alias: &str) -> String {
    let color = valid_hex(&element.color)
        .map(|value| format!(" {value}"))
        .unwrap_or_default();
    let kind = element.kind.as_str();
    if kind == "nn_op" {
        let symbol = if element.name.trim().is_empty() {
            neural::op_symbol(element).as_str().to_owned()
        } else {
            element.name.clone()
        };
        return format!("circle \"{}\" as {alias}{color}", puml_text(&symbol));
    }
    let params = if neural::is_figure_kind(kind) {
        Vec::new()
    } else {
        neural::param_lines(element)
    };
    let dims = neural::caption_dims(element);
    let display = std::iter::once(element.name.trim())
        .chain(params)
        .chain(std::iter::once(dims.as_str()))
        .filter(|line| !line.is_empty())
        .map(puml_text)
        .collect::<Vec<_>>()
        .join("\\n");
    let stereo =
        non_empty(&element.stereotype).unwrap_or_else(|| kind.strip_prefix("nn_").unwrap_or(kind));
    format!(
        "rectangle \"{display}\" as {alias} <<{}>>{color}",
        puml_text(stereo)
    )
}

fn container_open(element: &Element, alias: &str) -> String {
    let mut display = puml_text(&element.name);
    if element.kind.as_str() == "nn_group" {
        if let Some(repeat) = neural::repeat_label(element) {
            display = format!("{display} {}", puml_text(&repeat))
                .trim()
                .to_owned();
        }
    }
    let kind = element.kind.as_str();
    let stereo = non_empty(&element.stereotype)
        .map(str::to_owned)
        .or_else(|| match kind {
            "architecture_boundary" => Some("boundary".to_owned()),
            "system_boundary" => Some("system boundary".to_owned()),
            "graph_group" => Some("group".to_owned()),
            "container" => Some("container".to_owned()),
            "ai_agent" => Some("agent".to_owned()),
            _ => None,
        });
    match kind {
        "package" => format!("package \"{display}\" as {alias} {{"),
        // A component keeps its keyword when it holds other elements.
        "component" | "ai_tool" | "c4_component" => {
            let explicit = non_empty(&element.stereotype)
                .map(|value| format!(" <<{}>>", puml_text(value)))
                .unwrap_or_default();
            let color = valid_hex(&element.color)
                .map(|value| format!(" {value}"))
                .unwrap_or_default();
            format!("component \"{display}\" as {alias}{explicit}{color} {{")
        }
        "node" | "device" | "execution_environment" | "container" => {
            let mut header = format!("node \"{display}\" as {alias}");
            if let Some(stereo) = stereo {
                header.push_str(&format!(" <<{}>>", puml_text(&stereo)));
            }
            header.push_str(" {");
            header
        }
        _ => {
            let mut header = format!("rectangle \"{display}\" as {alias}");
            if let Some(stereo) = stereo {
                header.push_str(&format!(" <<{}>>", puml_text(&stereo)));
            }
            header.push_str(" {");
            header
        }
    }
}

fn graph_element_line(element: &Element, alias: &str, mode: GraphMode) -> String {
    let display = puml_text(&element.name);
    let kind = element.kind.as_str();
    let explicit = non_empty(&element.stereotype)
        .map(|value| format!(" <<{}>>", puml_text(value)))
        .unwrap_or_default();
    let color = valid_hex(&element.color)
        .map(|value| format!(" {value}"))
        .unwrap_or_default();
    if kind.starts_with("nn_") && kind != "nn_group" {
        return neural_line(element, alias);
    }
    match kind {
        "component" => format!("component \"{display}\" as {alias}{explicit}{color}"),
        "provided_interface" => format!("interface \"{display}\" as {alias}"),
        "required_interface" => format!("interface \"{display}\" as {alias} <<required>>"),
        "port" => format!("rectangle \"{display}\" as {alias} <<port>>"),
        "artifact" => format!("artifact \"{display}\" as {alias}{explicit}{color}"),
        "node" => format!("node \"{display}\" as {alias}{explicit}{color}"),
        "device" => {
            let stereo = element
                .stereotype
                .clone()
                .unwrap_or_else(|| "device".to_owned());
            format!("node \"{display}\" as {alias} <<{stereo}>>{color}")
        }
        "execution_environment" => {
            let stereo = element
                .stereotype
                .clone()
                .unwrap_or_else(|| "executionEnvironment".to_owned());
            format!("node \"{display}\" as {alias} <<{stereo}>>{color}")
        }
        "container" => {
            format!("node \"{display}\" as {alias} <<container>>{color}")
        }
        "process" => format!("node \"{display}\" as {alias} <<process>>{color}"),
        "structured_classifier" => {
            let header = format!("class \"{display}\" as {alias} <<structuredClassifier>>");
            let mut lines = Vec::new();
            push_body(&header, &member_lines(element, true), &mut lines);
            lines.join("\n")
        }
        "part" => {
            let header = format!("class \"{display}\" as {alias} <<part>>");
            let mut lines = Vec::new();
            push_body(&header, &member_lines(element, true), &mut lines);
            lines.join("\n")
        }
        "class" | "interface" | "abstract_class" | "enum" => {
            let keyword = match kind {
                "interface" => "interface",
                "abstract_class" => "abstract class",
                "enum" => "enum",
                _ => "class",
            };
            let header = format!("{keyword} \"{display}\" as {alias}{explicit}");
            let mut lines = Vec::new();
            push_body(&header, &member_lines(element, kind != "enum"), &mut lines);
            lines.join("\n")
        }
        "note" => format!("note \"{}\" as {alias}", plantuml_note_text(element)),
        "actor" => format!("actor \"{display}\" as {alias}{explicit}{color}"),
        "ai_agent" => format!("rectangle \"{display}\" as {alias} <<agent>>{color}"),
        "ai_model" => format!("rectangle \"{display}\" as {alias} <<model>>{color}"),
        "ai_tool" => format!("component \"{display}\" as {alias} <<tool>>{color}"),
        "ai_knowledge_store" => {
            format!("database \"{display}\" as {alias} <<knowledge store>>{color}")
        }
        "ai_data_source" => {
            format!("artifact \"{display}\" as {alias} <<data source>>{color}")
        }
        "ai_memory" => format!("database \"{display}\" as {alias} <<memory>>{color}"),
        "ai_guardrail" => format!("hexagon \"{display}\" as {alias} <<guardrail>>{color}"),
        "c4_person" => format!("actor \"{display}\" as {alias} <<person>>"),
        "c4_system" => format!("rectangle \"{display}\" as {alias} <<system>>"),
        "c4_external_system" => {
            format!("rectangle \"{display}\" as {alias} <<external system>>")
        }
        "c4_container" => format!("rectangle \"{display}\" as {alias} <<container>>{color}"),
        "c4_component" => format!("component \"{display}\" as {alias}{color}"),
        "c4_database" => format!("database \"{display}\" as {alias} <<container>>"),
        "c4_code" => {
            let header = format!("class \"{display}\" as {alias}{color}");
            let mut lines = Vec::new();
            push_body(&header, &member_lines(element, true), &mut lines);
            lines.join("\n")
        }
        "dfd_process" => format!("rectangle \"{display}\" as {alias} <<process>>{color}"),
        "dfd_data_store" => format!("database \"{display}\" as {alias}{color}"),
        "dfd_external_entity" => {
            format!("rectangle \"{display}\" as {alias} <<external entity>>{color}")
        }
        "dfd_data_store_ext" => format!("database \"{display}\" as {alias}"),
        "dag_input" => format!("card \"{display}\" as {alias} <<input>>{color}"),
        "dag_output" => format!("card \"{display}\" as {alias} <<output>>{color}"),
        "dag_node" => format!("rectangle \"{display}\" as {alias}{explicit}{color}"),
        "graph_node" => {
            let shape = element
                .props
                .get("shape")
                .map(String::as_str)
                .unwrap_or("box");
            match shape {
                "hexagon" => format!("hexagon \"{display}\" as {alias}{color}"),
                "ellipse" | "circle" => format!("usecase \"{display}\" as {alias}{color}"),
                "diamond" => format!("rectangle \"{display}\" as {alias} <<diamond>>{color}"),
                "rounded" | "pill" => {
                    format!("rectangle \"{display}\" as {alias} <<rounded>>{color}")
                }
                _ => format!("rectangle \"{display}\" as {alias}{color}"),
            }
        }
        "architecture_boundary" | "system_boundary" | "graph_group" | "package" => {
            format!("rectangle \"{display}\" as {alias} <<boundary>>")
        }
        _ => {
            let _ = mode;
            format!("rectangle \"{display}\" as {alias}{explicit}{color}")
        }
    }
}

fn effective_wrap_parent(diagram: &Diagram) -> BTreeMap<String, String> {
    let containers: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_wrap_container(element.kind.as_str()))
        .collect();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        // An explicit parent wins, whatever its kind: it is drawn around the
        // element when it holds other elements.
        if let Some(parent) = element.parent.as_deref() {
            if parent != element.id && diagram.element(parent).is_some() {
                parents.insert(element.id.clone(), parent.to_owned());
                continue;
            }
        }
        if element.kind.as_str() == "state" || element.kind.as_str() == "composite_state" {
            continue;
        }
        let cx = element.x + element.width / 2.0;
        let cy = element.y + element.height / 2.0;
        let mut best: Option<(f64, &str)> = None;
        for container in &containers {
            if container.id == element.id {
                continue;
            }
            if is_wrap_container(element.kind.as_str())
                && !matches!(
                    (element.kind.as_str(), container.kind.as_str()),
                    ("architecture_boundary", "system_boundary")
                        | ("package", "architecture_boundary")
                )
            {
                continue;
            }
            let inside = cx > container.x
                && cx < container.x + container.width
                && cy > container.y
                && cy < container.y + container.height;
            if inside {
                let area = container.width * container.height;
                if best.map(|(value, _)| area < value).unwrap_or(true) {
                    best = Some((area, container.id.as_str()));
                }
            }
        }
        if let Some((_, id)) = best {
            parents.insert(element.id.clone(), id.to_owned());
        }
    }
    break_parent_cycles(&mut parents);
    parents
}

fn emit_graph_scope(
    lines: &mut Vec<String>,
    diagram: &Diagram,
    ids: &IdAllocator,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
    mode: GraphMode,
) {
    let indent = "  ".repeat(depth);
    for element in &diagram.elements {
        let belongs = match parent {
            Some(pid) => parents.get(&element.id).map(String::as_str) == Some(pid),
            None => !parents.contains_key(&element.id),
        };
        if !belongs {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        let holds_children = parents.values().any(|parent| *parent == element.id);
        if is_wrap_container(element.kind.as_str()) || holds_children {
            lines.push(format!("{indent}{}", container_open(element, alias)));
            if depth < 12 {
                emit_graph_scope(
                    lines,
                    diagram,
                    ids,
                    parents,
                    Some(&element.id),
                    depth + 1,
                    mode,
                );
            }
            lines.push(format!("{indent}}}"));
        } else {
            let line = graph_element_line(element, alias, mode);
            for part in line.lines() {
                lines.push(format!("{indent}{part}"));
            }
        }
    }
}

/// PlantUML only accepts class declarations beside components with `allowmixing`.
fn allow_mixing(lines: &mut Vec<String>) {
    // An interface with members is a class block, which needs mixing too.
    let declares_classes = lines.iter().any(|line| {
        let line = line.trim_start();
        // Interfaces count only when they have a body.
        (line.starts_with("interface ") && line.ends_with('{'))
            || ["class ", "abstract class ", "enum "]
                .iter()
                .any(|keyword| line.starts_with(keyword))
    });
    if declares_classes {
        lines.insert(0, "allowmixing".to_owned());
    }
}

fn component_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = effective_wrap_parent(diagram);
    emit_graph_scope(&mut lines, diagram, &ids, &parents, None, 0, GraphMode::Uml);
    allow_mixing(&mut lines);
    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

fn c4_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = effective_wrap_parent(diagram);
    emit_graph_scope(&mut lines, diagram, &ids, &parents, None, 0, GraphMode::C4);
    allow_mixing(&mut lines);
    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

fn graph_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = effective_wrap_parent(diagram);
    emit_graph_scope(
        &mut lines,
        diagram,
        &ids,
        &parents,
        None,
        0,
        GraphMode::Data,
    );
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

    let boundaries: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "system_boundary")
        .collect();
    // A use case sits in the boundary it names as parent, or else in the
    // smallest boundary that geometrically contains it.
    let mut boundary_of: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        if element.kind.as_str() != "use_case" {
            continue;
        }
        let explicit = element.parent.as_deref().filter(|parent| {
            boundaries
                .iter()
                .any(|boundary| boundary.id.as_str() == *parent)
        });
        let owner = explicit.or_else(|| {
            boundaries
                .iter()
                .filter(|boundary| strictly_inside(element, boundary))
                .min_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
                .map(|boundary| boundary.id.as_str())
        });
        if let Some(owner) = owner {
            boundary_of.insert(element.id.clone(), owner.to_owned());
        }
    }

    for boundary in &boundaries {
        let alias = ids.get(&boundary.id).unwrap_or("system");
        lines.push(format!(
            "rectangle \"{}\" as {alias} {{",
            puml_text(&boundary.name)
        ));
        for element in &diagram.elements {
            if element.kind.as_str() != "use_case"
                || boundary_of.get(&element.id) != Some(&boundary.id)
            {
                continue;
            }
            let alias = ids.get(&element.id).unwrap_or("uc");
            lines.push(format!(
                "  usecase \"{}\" as {alias}",
                puml_text(&element.name)
            ));
        }
        lines.push("}".to_owned());
    }

    for element in &diagram.elements {
        let alias = ids.get(&element.id).unwrap_or("node");
        let display = puml_text(&element.name);
        match element.kind.as_str() {
            "actor" => lines.push(format!("actor \"{display}\" as {alias}")),
            "use_case" if !boundary_of.contains_key(&element.id) => {
                lines.push(format!("usecase \"{display}\" as {alias}"))
            }
            "system_boundary" => {}
            "note" => lines.push(format!(
                "note \"{}\" as {alias}",
                plantuml_note_text(element)
            )),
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
    let display = puml_text(&element.name);
    let explicit = non_empty(&element.stereotype)
        .map(|value| format!(" <<{}>>", puml_text(value)))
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
        "note" => format!("note \"{}\" as {alias}", plantuml_note_text(element)),
        _ => format!("rectangle \"{display}\" as {alias}{explicit}"),
    }
}

fn center_in(inner: &Element, outer: &Element) -> bool {
    let cx = inner.x + inner.width / 2.0;
    let cy = inner.y + inner.height / 2.0;
    cx > outer.x && cx < outer.x + outer.width && cy > outer.y && cy < outer.y + outer.height
}

fn partition_parents(diagram: &Diagram) -> BTreeMap<String, String> {
    let partitions: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "partition")
        .collect();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        if element.kind.as_str() == "partition" {
            if let Some(parent) = element.parent.as_deref() {
                if let Some(container) = diagram.element(parent) {
                    if container.kind.as_str() == "partition" && container.id != element.id {
                        parents.insert(element.id.clone(), parent.to_owned());
                        continue;
                    }
                }
            }
            let mut best: Option<(f64, &str)> = None;
            for partition in &partitions {
                if partition.id == element.id {
                    continue;
                }
                if center_in(element, partition) {
                    let area = partition.width * partition.height;
                    if best.map(|(value, _)| area < value).unwrap_or(true) {
                        best = Some((area, partition.id.as_str()));
                    }
                }
            }
            if let Some((_, id)) = best {
                parents.insert(element.id.clone(), id.to_owned());
            }
        } else if let Some(parent) = element.parent.as_deref() {
            if diagram
                .element(parent)
                .map(|container| container.kind.as_str() == "partition")
                .unwrap_or(false)
            {
                parents.insert(element.id.clone(), parent.to_owned());
                continue;
            }
            let mut best: Option<(f64, &str)> = None;
            for partition in &partitions {
                if center_in(element, partition) {
                    let area = partition.width * partition.height;
                    if best.map(|(value, _)| area < value).unwrap_or(true) {
                        best = Some((area, partition.id.as_str()));
                    }
                }
            }
            if let Some((_, id)) = best {
                parents.insert(element.id.clone(), id.to_owned());
            }
        } else {
            let mut best: Option<(f64, &str)> = None;
            for partition in &partitions {
                if center_in(element, partition) {
                    let area = partition.width * partition.height;
                    if best.map(|(value, _)| area < value).unwrap_or(true) {
                        best = Some((area, partition.id.as_str()));
                    }
                }
            }
            if let Some((_, id)) = best {
                parents.insert(element.id.clone(), id.to_owned());
            }
        }
    }
    parents
}

fn emit_activity_scope(
    lines: &mut Vec<String>,
    diagram: &Diagram,
    ids: &IdAllocator,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    for element in &diagram.elements {
        let belongs = match parent {
            Some(pid) => parents.get(&element.id).map(String::as_str) == Some(pid),
            None => !parents.contains_key(&element.id),
        };
        if !belongs {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        if element.kind.as_str() == "partition" {
            let orientation = element
                .props
                .get("orientation")
                .map(String::as_str)
                .unwrap_or("horizontal");
            lines.push(format!("{indent}' swimlane orientation: {orientation}"));
            lines.push(format!(
                "{indent}rectangle \"{}\" as {alias} <<partition>> {{",
                puml_text(&element.name)
            ));
            if depth < 10 {
                emit_activity_scope(lines, diagram, ids, parents, Some(&element.id), depth + 1);
            }
            lines.push(format!("{indent}}}"));
        } else {
            lines.push(format!("{indent}{}", activity_node(element, alias)));
        }
    }
}

fn activity_like(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = partition_parents(diagram);
    emit_activity_scope(&mut lines, diagram, &ids, &parents, None, 0);

    for relationship in &diagram.relationships {
        if let Some(line) = relation_line(&ids, relationship, uml_arrow(relationship.kind.as_str()))
        {
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

// ---------------------------------------------------------------------------
// State machine
// ---------------------------------------------------------------------------

fn is_state_node(kind: &str) -> bool {
    matches!(
        kind,
        "state"
            | "composite_state"
            | "state_region"
            | "initial_pseudo"
            | "final_state"
            | "choice_pseudo"
            | "fork_bar"
            | "join_bar"
            | "history_pseudo"
    )
}

/// Text a note shows: its body when set, else its name. Line breaks become
/// `\n`, the form PlantUML labels take.
fn plantuml_note_text(element: &Element) -> String {
    puml_label(note_body_of(element))
}

fn note_body_of(element: &Element) -> &str {
    if element.text.trim().is_empty() {
        &element.name
    } else {
        &element.text
    }
}

fn state_parents(diagram: &Diagram) -> BTreeMap<String, String> {
    let containers: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| matches!(element.kind.as_str(), "composite_state" | "state_region"))
        .collect();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        if !is_state_node(element.kind.as_str()) {
            continue;
        }
        if let Some(parent) = element.parent.as_deref() {
            if parent != element.id {
                if let Some(container) = diagram.element(parent) {
                    if matches!(container.kind.as_str(), "composite_state" | "state_region") {
                        parents.insert(element.id.clone(), parent.to_owned());
                        continue;
                    }
                }
            }
        }
        let mut best: Option<(f64, &str)> = None;
        for container in &containers {
            if !strictly_inside(element, container) {
                continue;
            }
            let area = container.width * container.height;
            if best.map(|(value, _)| area < value).unwrap_or(true) {
                best = Some((area, container.id.as_str()));
            }
        }
        if let Some((_, id)) = best {
            parents.insert(element.id.clone(), id.to_owned());
        }
    }
    break_parent_cycles(&mut parents);
    parents
}

/// Geometric nesting: the centre of `inner` lies in a strictly larger `outer`.
fn strictly_inside(inner: &Element, outer: &Element) -> bool {
    inner.id != outer.id
        && outer.width * outer.height > inner.width * inner.height
        && center_in(inner, outer)
}

/// Removes parent links that close a loop, so every element has a finite
/// chain of ancestors.
fn break_parent_cycles(parents: &mut BTreeMap<String, String>) {
    let ids: Vec<String> = parents.keys().cloned().collect();
    for start in ids {
        let mut current = start.clone();
        let mut steps = 0;
        while let Some(next) = parents.get(&current).cloned() {
            steps += 1;
            if next == start {
                parents.remove(&start);
                break;
            }
            if steps > parents.len() {
                break;
            }
            current = next;
        }
    }
}

fn state_declaration(element: &Element, alias: &str) -> Option<String> {
    let display = puml_text(&element.name);
    let kind = element.kind.as_str();
    match kind {
        "initial_pseudo" | "final_state" | "state_region" => None,
        "choice_pseudo" => {
            let label = if display.is_empty() {
                "choice".to_owned()
            } else {
                display
            };
            Some(format!("state \"{label}\" as {alias} <<choice>>"))
        }
        "fork_bar" => Some(format!("state \"fork\" as {alias} <<fork>>")),
        "join_bar" => Some(format!("state \"join\" as {alias} <<join>>")),
        "history_pseudo" => {
            let label = if display.is_empty() {
                "H".to_owned()
            } else {
                display
            };
            Some(format!("state \"{label}\" as {alias} <<history>>"))
        }
        "note" => Some(format!(
            "note \"{}\" as {alias}",
            plantuml_note_text(element)
        )),
        "composite_state" => Some(format!("state \"{display}\" as {alias} {{")),
        _ => Some(format!("state \"{display}\" as {alias}")),
    }
}

fn emit_state_scope(
    lines: &mut Vec<String>,
    diagram: &Diagram,
    ids: &IdAllocator,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    let mut emitted_regions = 0usize;
    let mut emitted_direct = false;
    for element in &diagram.elements {
        if !is_state_node(element.kind.as_str()) {
            continue;
        }
        let belongs = match parent {
            Some(pid) => parents.get(&element.id).map(String::as_str) == Some(pid),
            None => !parents.contains_key(&element.id),
        };
        if !belongs {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("state");
        let kind = element.kind.as_str();
        if kind == "state_region" {
            if (emitted_regions > 0 || emitted_direct) && parent.is_some() {
                lines.push(format!("{indent}--"));
            }
            emitted_regions += 1;
            let name = puml_text(&element.name);
            if !name.is_empty() {
                lines.push(format!("{indent}' region: {name}"));
            }
            if depth < 10 {
                emit_state_scope(lines, diagram, ids, parents, Some(&element.id), depth + 1);
            }
            continue;
        }
        emitted_direct = true;
        if let Some(line) = state_declaration(element, alias) {
            lines.push(format!("{indent}{line}"));
            if kind == "composite_state" {
                if depth < 10 {
                    emit_state_scope(lines, diagram, ids, parents, Some(&element.id), depth + 1);
                }
                lines.push(format!("{indent}}}"));
            }
            for activity in &element.attributes {
                let trimmed = puml_text(activity);
                if !trimmed.is_empty() {
                    lines.push(format!("{indent}{alias} : {trimmed}"));
                }
            }
        }
    }
}

fn state_machine(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = state_parents(diagram);
    emit_state_scope(&mut lines, diagram, &ids, &parents, None, 0);
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            let alias = ids.get(&element.id).unwrap_or("note");
            lines.push(format!(
                "note \"{}\" as {alias}",
                plantuml_note_text(element)
            ));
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
                if relationship
                    .props
                    .get("internal")
                    .map(|value| value.eq_ignore_ascii_case("true"))
                    .unwrap_or(false)
                {
                    if let Some(alias) = ids.get(&relationship.from) {
                        let label = effective_label(relationship);
                        if !label.is_empty() {
                            lines.push(format!("{alias} : {}", puml_label(&label)));
                        }
                    }
                    continue;
                }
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
                    line.push_str(&puml_label(&label));
                }
                lines.push(line);
            }
            _ => {
                // The dotted arrow `..>` is not valid in a state diagram.
                let arrow = match uml_arrow(relationship.kind.as_str()) {
                    "..>" => "-[dashed]->",
                    other => other,
                };
                if let Some(line) = relation_line(&ids, relationship, arrow) {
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

fn puml_fragment_keyword(op: &str) -> &'static str {
    match op.to_ascii_lowercase().as_str() {
        "alt" | "else" => "alt",
        "opt" => "opt",
        "loop" => "loop",
        "par" => "par",
        "break" => "break",
        "critical" => "critical",
        "group" => "group",
        _ => "group",
    }
}

fn puml_fragment_guard(fragment: &Element, branch: usize) -> String {
    if let Some(value) = fragment.attributes.get(branch) {
        let trimmed = strip_guard_brackets(value);
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if branch == 0 {
        strip_guard_brackets(&fragment.name).to_owned()
    } else {
        String::new()
    }
}

fn sequence(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    let lifelines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_lifeline(element.kind.as_str()))
        .collect();
    for element in &lifelines {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = puml_text(&element.name);
        match element.kind.as_str() {
            "actor_lifeline" => lines.push(format!("actor \"{display}\" as {alias}")),
            "boundary_lifeline" => lines.push(format!("boundary \"{display}\" as {alias}")),
            "control_lifeline" => lines.push(format!("control \"{display}\" as {alias}")),
            "entity_lifeline" => lines.push(format!("entity \"{display}\" as {alias}")),
            _ => lines.push(format!("participant \"{display}\" as {alias}")),
        }
    }

    let fragments: BTreeMap<String, &Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "fragment")
        .map(|element| (element.id.clone(), element))
        .collect();
    let depth_of = |fragment: &Element| -> usize {
        let mut depth = 0usize;
        let mut cursor = fragment.parent.as_deref();
        while let Some(parent) = cursor {
            if !fragments.contains_key(parent) || depth > diagram.elements.len() {
                break;
            }
            depth += 1;
            cursor = fragments
                .get(parent)
                .and_then(|item| item.parent.as_deref());
        }
        depth
    };
    let mut fragment_order: Vec<&Element> = fragments.values().copied().collect();
    fragment_order.sort_by(|a, b| {
        depth_of(a)
            .cmp(&depth_of(b))
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.id.cmp(&b.id))
    });

    let messages: Vec<&Relationship> = diagram
        .sorted_messages()
        .into_iter()
        .filter(|rel| rel.kind.as_str().starts_with("message_"))
        .collect();
    let message_index: BTreeMap<&str, usize> = messages
        .iter()
        .enumerate()
        .map(|(index, rel)| (rel.id.as_str(), index))
        .collect();

    let mut subtree: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut bottom_up = fragment_order.clone();
    bottom_up.sort_by(|a, b| depth_of(b).cmp(&depth_of(a)).then_with(|| a.id.cmp(&b.id)));
    for fragment in &bottom_up {
        let mut set = BTreeSet::new();
        for rel in &messages {
            if rel.props.get("fragment").map(String::as_str) == Some(fragment.id.as_str()) {
                if let Some(index) = message_index.get(rel.id.as_str()) {
                    set.insert(*index);
                }
            }
        }
        for child in &fragment_order {
            if child.parent.as_deref() == Some(fragment.id.as_str()) {
                if let Some(child_set) = subtree.get(&child.id) {
                    set.extend(child_set.iter().copied());
                }
            }
        }
        subtree.insert(fragment.id.clone(), set);
    }

    let mut open_at: BTreeMap<usize, Vec<&Element>> = BTreeMap::new();
    let mut close_at: BTreeMap<usize, Vec<&Element>> = BTreeMap::new();
    for fragment in &fragment_order {
        if let Some(set) = subtree.get(&fragment.id) {
            if let (Some(first), Some(last)) = (set.iter().next(), set.iter().next_back()) {
                open_at.entry(*first).or_default().push(*fragment);
                close_at.entry(*last).or_default().push(*fragment);
            }
        }
    }
    for list in open_at.values_mut() {
        list.sort_by(|a, b| draft_field_cmp(depth_of(a), depth_of(b), &a.id, &b.id));
    }
    for list in close_at.values_mut() {
        list.sort_by(|a, b| draft_field_cmp(depth_of(b), depth_of(a), &a.id, &b.id));
    }

    let header_bottom = lifelines
        .iter()
        .map(|el| {
            el.y + match el.kind.as_str() {
                "actor_lifeline" => 78.0,
                "lifeline" => 46.0,
                _ => 50.0,
            }
        })
        .fold(0.0_f64, f64::max);
    let row_y = |index: usize| header_bottom + 72.0 + index as f64 * 58.0;
    let mut activate_before: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut deactivate_after: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for element in &diagram.elements {
        if element.kind.as_str() != "activation" {
            continue;
        }
        let Some(lifeline_id) = element.parent.as_deref() else {
            continue;
        };
        let top = element.y - 2.0;
        let bottom = element.y + element.height + 2.0;
        let mut first: Option<usize> = None;
        let mut last: Option<usize> = None;
        for (index, rel) in messages.iter().enumerate() {
            let y = row_y(index);
            if y < top || y > bottom {
                continue;
            }
            if rel.from != lifeline_id && rel.to != lifeline_id {
                continue;
            }
            if first.is_none() {
                first = Some(index);
            }
            last = Some(index);
        }
        if let (Some(first), Some(last)) = (first, last) {
            activate_before
                .entry(first)
                .or_default()
                .push(lifeline_id.to_owned());
            deactivate_after
                .entry(last)
                .or_default()
                .push(lifeline_id.to_owned());
        }
    }
    for rel in &messages {
        let Some(index) = message_index.get(rel.id.as_str()) else {
            continue;
        };
        if let Some(target) = rel
            .props
            .get("activate")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            let target_id = if target == "true" || target == "self" {
                rel.to.as_str()
            } else {
                target
            };
            activate_before
                .entry(*index)
                .or_default()
                .push(target_id.to_owned());
        }
        if let Some(target) = rel
            .props
            .get("deactivate")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            let target_id = if target == "true" || target == "self" {
                rel.from.as_str()
            } else {
                target
            };
            deactivate_after
                .entry(*index)
                .or_default()
                .push(target_id.to_owned());
        }
    }

    let mut active_stack: Vec<String> = Vec::new();
    let mut current_branch: BTreeMap<String, usize> = BTreeMap::new();
    for (index, rel) in messages.iter().enumerate() {
        if let Some(list) = open_at.get(&index) {
            for fragment in list {
                if active_stack.contains(&fragment.id) {
                    continue;
                }
                let operator = fragment
                    .props
                    .get("operator")
                    .map(String::as_str)
                    .unwrap_or("alt");
                let keyword = puml_fragment_keyword(operator);
                let guard = puml_text(&puml_fragment_guard(fragment, 0));
                if guard.is_empty() {
                    lines.push(keyword.to_owned());
                } else {
                    lines.push(format!("{keyword} {guard}"));
                }
                active_stack.push(fragment.id.clone());
                current_branch.insert(fragment.id.clone(), 0);
            }
        }
        for fragment_id in active_stack.clone() {
            if rel.props.get("fragment").map(String::as_str) != Some(fragment_id.as_str()) {
                continue;
            }
            let branch = rel
                .props
                .get("branch")
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            let previous = current_branch.get(&fragment_id).copied().unwrap_or(0);
            if branch != previous {
                if let Some(fragment) = fragments.get(&fragment_id) {
                    let guard = puml_text(&puml_fragment_guard(fragment, branch));
                    if guard.is_empty() {
                        lines.push("else".to_owned());
                    } else {
                        lines.push(format!("else {guard}"));
                    }
                }
                current_branch.insert(fragment_id, branch);
            }
        }
        if let Some(list) = activate_before.get(&index) {
            for lifeline in list {
                if let Some(alias) = ids.get(lifeline) {
                    lines.push(format!("activate {alias}"));
                }
            }
        }
        let (Some(from), Some(to)) = (ids.get(&rel.from), ids.get(&rel.to)) else {
            continue;
        };
        let arrow = match rel.kind.as_str() {
            "message_async" => "->>",
            "message_reply" => "-->",
            "message_destroy" => "->x",
            "message_create" => "->*",
            _ => "->",
        };
        let mut label = effective_label(rel);
        if let Some(guard) = rel
            .props
            .get("guard")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            let guarded = if guard.starts_with('[') {
                guard.to_owned()
            } else {
                format!("[{guard}]")
            };
            if label.is_empty() {
                label = guarded;
            } else if !label.contains(guard) {
                label = format!("{guarded} {label}");
            }
        }
        if label.is_empty() {
            label = "message".to_owned();
        }
        lines.push(format!("{from} {arrow} {to} : {}", puml_label(&label)));
        if let Some(list) = deactivate_after.get(&index) {
            for lifeline in list {
                if let Some(alias) = ids.get(lifeline) {
                    lines.push(format!("deactivate {alias}"));
                }
            }
        }
        if let Some(list) = close_at.get(&index) {
            for fragment in list {
                if let Some(position) = active_stack.iter().rposition(|id| id == &fragment.id) {
                    active_stack.remove(position);
                }
                current_branch.remove(&fragment.id);
                lines.push("end".to_owned());
            }
        }
    }

    let emitted: BTreeSet<&str> = open_at
        .values()
        .flat_map(|list| list.iter().map(|fragment| fragment.id.as_str()))
        .collect();
    for fragment in &fragment_order {
        if emitted.contains(fragment.id.as_str()) {
            continue;
        }
        if let Some(parent) = fragment.parent.as_deref() {
            if fragments.contains_key(parent) && !emitted.contains(parent) {
                continue;
            }
        }
        let operator = fragment
            .props
            .get("operator")
            .map(String::as_str)
            .unwrap_or("alt");
        let keyword = puml_fragment_keyword(operator);
        let guard = puml_text(&puml_fragment_guard(fragment, 0));
        if guard.is_empty() {
            lines.push(keyword.to_owned());
        } else {
            lines.push(format!("{keyword} {guard}"));
        }
        lines.push("end".to_owned());
    }

    let first = lifelines.first().and_then(|element| ids.get(&element.id));
    let last = lifelines.last().and_then(|element| ids.get(&element.id));
    for element in &diagram.elements {
        if element.kind.as_str() != "note" {
            continue;
        }
        if plantuml_note_text(element).is_empty() {
            continue;
        }
        if let (Some(first), Some(last)) = (first, last) {
            lines.push(format!(
                "note over {first}, {last} : {}",
                plantuml_note_text(element)
            ));
        }
    }
    lines.join("\n") + "\n"
}

fn draft_field_cmp(depth_a: usize, depth_b: usize, id_a: &str, id_b: &str) -> std::cmp::Ordering {
    depth_a.cmp(&depth_b).then_with(|| id_a.cmp(id_b))
}

// ---------------------------------------------------------------------------
// Communication
// ---------------------------------------------------------------------------

fn communication(diagram: &Diagram) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = puml_text(&element.name);
        match element.kind.as_str() {
            "object" => {
                let header = format!("object \"{display}\" as {alias}");
                push_body(&header, &member_lines(element, false), &mut lines);
            }
            // An actor keyword is not valid next to objects, so it is an object.
            "actor" => lines.push(format!("object \"{display}\" as {alias} <<actor>>")),
            "note" => lines.push(format!(
                "note \"{}\" as {alias}",
                plantuml_note_text(element)
            )),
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
    let trimmed = puml_text(raw);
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
        let display = puml_text(&lane.name);
        lines.push(format!("robust \"{display}\" as {alias}"));
    }
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            lines.push(format!("' note: {}", puml_text(note_body_of(element))));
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
