//! Mermaid exporter covering all 21 diagram kinds (native syntax where
//! Mermaid has it, faithful flowchart approximations where it does not).

use std::collections::{BTreeMap, BTreeSet};

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

use crate::util::{
    mermaid_edge_label, mermaid_member, mermaid_message, mermaid_multiplicity, mermaid_text,
    non_empty, IdAllocator,
};

pub fn export(diagram: &Diagram) -> String {
    match diagram.kind {
        DiagramKind::Class => export_class_family(diagram, Family::Class),
        DiagramKind::Object => export_class_family(diagram, Family::Object),
        DiagramKind::Profile => export_class_family(diagram, Family::Profile),
        DiagramKind::StateMachine => export_state(diagram),
        DiagramKind::Sequence => export_sequence(diagram),
        DiagramKind::C4Context => export_c4(diagram, C4Level::Context),
        DiagramKind::C4Container => export_c4(diagram, C4Level::Container),
        DiagramKind::C4Component => export_c4(diagram, C4Level::Component),
        DiagramKind::C4Code => export_class_family(diagram, Family::Class),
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
        "extension" | "c4_uses" | "c4_contains" => "-->",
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

fn is_message_kind(kind: &str) -> bool {
    matches!(
        kind,
        "message_sync" | "message_async" | "message_reply" | "message_create" | "message_destroy"
    )
}

fn is_fragment_kind(kind: &str) -> bool {
    kind == "fragment"
}

fn fragment_depth(
    diagram: &Diagram,
    element: &Element,
    fragments: &BTreeMap<String, &Element>,
) -> usize {
    let mut depth = 0usize;
    let mut cursor = element.parent.as_deref();
    while let Some(parent) = cursor {
        if !fragments.contains_key(parent) || depth > diagram.elements.len() {
            break;
        }
        depth += 1;
        cursor = fragments
            .get(parent)
            .and_then(|frag| frag.parent.as_deref());
    }
    depth
}

fn fragment_keyword(op: &str) -> &'static str {
    match op.to_ascii_lowercase().as_str() {
        "alt" | "else" => "alt",
        "opt" => "opt",
        "loop" => "loop",
        "par" => "par",
        "critical" => "critical",
        "break" => "break",
        "neg" => "neg",
        "ignore" => "ignore",
        "consider" => "consider",
        "assert" => "assert",
        _ => "group",
    }
}

fn fragment_branch_guard(fragment: &Element, branch: usize) -> String {
    if let Some(value) = fragment.attributes.get(branch) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if branch == 0 {
        fragment.name.trim().to_owned()
    } else {
        String::new()
    }
}

fn sequence_lifeline_header(el: &Element) -> f64 {
    match el.kind.as_str() {
        "actor_lifeline" => 78.0,
        "lifeline" => 46.0,
        _ => 50.0,
    }
}

fn export_sequence(diagram: &Diagram) -> String {
    let mut out = String::from("sequenceDiagram\n");
    let mut ids = IdAllocator::new();

    let lifelines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_lifeline(element.kind.as_str()))
        .collect();

    for element in &lifelines {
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

    // Fragments (combined fragments, structured and nestable through `parent`).
    let fragments: BTreeMap<String, &Element> = diagram
        .elements
        .iter()
        .filter(|element| is_fragment_kind(element.kind.as_str()))
        .map(|element| (element.id.clone(), element))
        .collect();
    let mut fragment_order: Vec<&Element> = fragments.values().copied().collect();
    fragment_order.sort_by(|a, b| {
        fragment_depth(diagram, a, &fragments)
            .cmp(&fragment_depth(diagram, b, &fragments))
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.id.cmp(&b.id))
    });

    let messages: Vec<&Relationship> = diagram
        .sorted_messages()
        .into_iter()
        .filter(|rel| is_message_kind(rel.kind.as_str()))
        .collect();
    let message_index: BTreeMap<&str, usize> = messages
        .iter()
        .enumerate()
        .map(|(index, rel)| (rel.id.as_str(), index))
        .collect();

    // Message indices contained in each fragment subtree (fragment + descendants).
    let mut subtree: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut order_by_depth: Vec<&Element> = fragment_order.clone();
    order_by_depth.sort_by(|a, b| {
        fragment_depth(diagram, b, &fragments)
            .cmp(&fragment_depth(diagram, a, &fragments))
            .then_with(|| a.id.cmp(&b.id))
    });
    for fragment in &order_by_depth {
        let mut set: BTreeSet<usize> = BTreeSet::new();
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
        list.sort_by(|a, b| {
            fragment_depth(diagram, a, &fragments)
                .cmp(&fragment_depth(diagram, b, &fragments))
                .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.id.cmp(&b.id))
        });
    }
    for list in close_at.values_mut() {
        list.sort_by(|a, b| {
            fragment_depth(diagram, b, &fragments)
                .cmp(&fragment_depth(diagram, a, &fragments))
                .then_with(|| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    // Activation bars: activation elements attached to a lifeline become
    // `activate`/`deactivate` calls around the messages they span.
    let header_bottom = lifelines
        .iter()
        .map(|el| el.y + sequence_lifeline_header(el))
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
        if let Some(target) = rel.props.get("activate") {
            let trimmed = target.trim();
            if !trimmed.is_empty() {
                let target_id = if trimmed == "true" || trimmed == "self" {
                    rel.to.as_str()
                } else {
                    trimmed
                };
                activate_before
                    .entry(*index)
                    .or_default()
                    .push(target_id.to_owned());
            }
        }
        if let Some(target) = rel.props.get("deactivate") {
            let trimmed = target.trim();
            if !trimmed.is_empty() {
                let target_id = if trimmed == "true" || trimmed == "self" {
                    rel.from.as_str()
                } else {
                    trimmed
                };
                deactivate_after
                    .entry(*index)
                    .or_default()
                    .push(target_id.to_owned());
            }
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
                let keyword = fragment_keyword(operator);
                let guard = mermaid_text(&fragment_branch_guard(fragment, 0));
                if guard.is_empty() {
                    out.push_str(&format!("    {keyword}\n"));
                } else {
                    out.push_str(&format!("    {keyword} {guard}\n"));
                }
                active_stack.push(fragment.id.clone());
                current_branch.insert(fragment.id.clone(), 0);
            }
        }

        // Branch changes for fragments containing this message directly.
        for fragment_id in active_stack.clone() {
            let direct =
                rel.props.get("fragment").map(String::as_str) == Some(fragment_id.as_str());
            if !direct {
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
                    let operator = fragment
                        .props
                        .get("operator")
                        .map(String::as_str)
                        .unwrap_or("alt");
                    let keyword = if fragment_keyword(operator) == "par" {
                        "and"
                    } else {
                        "else"
                    };
                    let guard = mermaid_text(&fragment_branch_guard(fragment, branch));
                    if guard.is_empty() {
                        out.push_str(&format!("    {keyword}\n"));
                    } else {
                        out.push_str(&format!("    {keyword} {guard}\n"));
                    }
                }
                current_branch.insert(fragment_id, branch);
            }
        }

        if let Some(list) = activate_before.get(&index) {
            for lifeline in list {
                if let Some(alias) = ids.get(lifeline) {
                    out.push_str(&format!("    activate {alias}\n"));
                }
            }
        }

        let (Some(from), Some(to)) = (ids.get(&rel.from), ids.get(&rel.to)) else {
            continue;
        };
        let arrow = match rel.kind.as_str() {
            "message_async" => "-)",
            "message_reply" => "-->>",
            "message_destroy" => "-x",
            _ => "->>",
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
        let mut line = format!("    {from}{arrow}{to}");
        if !label.is_empty() {
            line.push_str(": ");
            line.push_str(&mermaid_message(&label));
        }
        out.push_str(&line);
        out.push('\n');

        if let Some(list) = deactivate_after.get(&index) {
            for lifeline in list {
                if let Some(alias) = ids.get(lifeline) {
                    out.push_str(&format!("    deactivate {alias}\n"));
                }
            }
        }

        if let Some(list) = close_at.get(&index) {
            for fragment in list {
                if let Some(position) = active_stack.iter().rposition(|id| id == &fragment.id) {
                    active_stack.remove(position);
                }
                current_branch.remove(&fragment.id);
                out.push_str("    end\n");
            }
        }
    }

    // Fragments without messages still render as structured empty blocks.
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
        let keyword = fragment_keyword(operator);
        let guard = mermaid_text(&fragment_branch_guard(fragment, 0));
        if guard.is_empty() {
            out.push_str(&format!("    {keyword}\n"));
        } else {
            out.push_str(&format!("    {keyword} {guard}\n"));
        }
        out.push_str("    end\n");
    }

    let first = lifelines.first().and_then(|element| ids.get(&element.id));
    let last = lifelines.last().and_then(|element| ids.get(&element.id));
    for element in &diagram.elements {
        if element.kind.as_str() != "note" {
            continue;
        }
        let text = mermaid_message(&element.name);
        if text.is_empty() {
            continue;
        }
        if let (Some(first), Some(last)) = (first, last) {
            out.push_str(&format!("    Note over {first},{last}: {text}\n"));
        }
    }

    out
}

// ---------------------------------------------------------------------------
// State machine diagrams
// ---------------------------------------------------------------------------

fn mermaid_state_parents(diagram: &Diagram) -> BTreeMap<String, String> {
    let containers: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| matches!(element.kind.as_str(), "composite_state" | "state_region"))
        .collect();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    let is_state = |kind: &str| {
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
    };
    for element in &diagram.elements {
        if !is_state(element.kind.as_str()) {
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
        if matches!(element.kind.as_str(), "composite_state" | "state_region") {
            continue;
        }
        let cx = element.x + element.width / 2.0;
        let cy = element.y + element.height / 2.0;
        let mut best: Option<(f64, &str)> = None;
        for container in &containers {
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
    parents
}

fn mermaid_state_decl(element: &Element, alias: &str, indent: &str, out: &mut String) -> bool {
    let kind = element.kind.as_str();
    match kind {
        "initial_pseudo" | "final_state" | "state_region" => false,
        "choice_pseudo" | "fork_bar" | "join_bar" => {
            let keyword = match kind {
                "choice_pseudo" => "choice",
                "fork_bar" => "fork",
                _ => "join",
            };
            out.push_str(&format!("{indent}state {alias} <<{keyword}>>\n"));
            true
        }
        "history_pseudo" => {
            let display = if element.name.trim().is_empty() {
                "H".to_owned()
            } else {
                mermaid_text(&element.name)
            };
            out.push_str(&format!("{indent}state \"{display}\" as {alias}\n"));
            true
        }
        "composite_state" => {
            let display = mermaid_text(&element.name);
            out.push_str(&format!("{indent}state \"{display}\" as {alias} {{\n"));
            true
        }
        _ => {
            let display = mermaid_text(&element.name);
            out.push_str(&format!("{indent}state \"{display}\" as {alias}\n"));
            true
        }
    }
}

fn emit_mermaid_state_scope(
    out: &mut String,
    diagram: &Diagram,
    ids: &IdAllocator,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
) {
    let indent = "    ".repeat(depth + 1);
    let mut emitted_region = false;
    let mut emitted_direct = false;
    for element in &diagram.elements {
        let kind = element.kind.as_str();
        if !matches!(
            kind,
            "state"
                | "composite_state"
                | "state_region"
                | "choice_pseudo"
                | "fork_bar"
                | "join_bar"
                | "history_pseudo"
                | "initial_pseudo"
                | "final_state"
        ) {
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
        if kind == "state_region" {
            if parent.is_some() && (emitted_region || emitted_direct) {
                out.push_str(&format!("{indent}--\n"));
            }
            emitted_region = true;
            if depth < 10 {
                emit_mermaid_state_scope(out, diagram, ids, parents, Some(&element.id), depth + 1);
            }
            continue;
        }
        emitted_direct = true;
        if !mermaid_state_decl(element, alias, &indent, out) {
            continue;
        }
        if kind == "composite_state" {
            if depth < 10 {
                emit_mermaid_state_scope(out, diagram, ids, parents, Some(&element.id), depth + 1);
            }
            out.push_str(&format!("{indent}}}\n"));
        }
        for activity in &element.attributes {
            let line = mermaid_member(activity);
            if !line.is_empty() {
                out.push_str(&format!("{indent}{alias} : {line}\n"));
            }
        }
    }
}

fn export_state(diagram: &Diagram) -> String {
    let mut out = String::from("stateDiagram-v2\n    direction LR\n");
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }
    let parents = mermaid_state_parents(diagram);
    emit_mermaid_state_scope(&mut out, diagram, &ids, &parents, None, 0);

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
        if relationship
            .props
            .get("internal")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
        {
            if let Some(alias) = ids.get(&relationship.from) {
                let label = effective_label(relationship);
                if !label.is_empty() {
                    out.push_str(&format!("    {alias} : {}\n", mermaid_text(&label)));
                }
            }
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

    // Exception handlers and other non-transition relationships.
    for relationship in &diagram.relationships {
        if relationship.kind.as_str() == "transition" {
            continue;
        }
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let label = effective_label(relationship);
        if label.is_empty() {
            out.push_str(&format!("    {from} ..> {to}\n"));
        } else {
            out.push_str(&format!("    {from} ..> {to} : {}\n", mermaid_text(&label)));
        }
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
// C4 diagrams
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum C4Level {
    Context,
    Container,
    Component,
}

/// Description argument for a C4 element: the imported `description` prop when
/// present, otherwise the element's attribute lines joined with commas.
fn c4_description(element: &Element) -> String {
    if let Some(value) = element.props.get("description") {
        return mermaid_text(value);
    }
    let joined = element
        .attributes
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    mermaid_text(&joined)
}

fn c4_technology(element: &Element) -> String {
    element
        .props
        .get("technology")
        .map(|value| mermaid_text(value))
        .unwrap_or_default()
}

/// Person/System macros take `(alias, label, description)`; the description
/// is omitted when empty.
fn c4_two_part(keyword: &str, alias: &str, name: &str, description: &str) -> String {
    if description.is_empty() {
        format!("{keyword}({alias}, \"{name}\")")
    } else {
        format!("{keyword}({alias}, \"{name}\", \"{description}\")")
    }
}

/// Container/Component macros take `(alias, label, technology, description)`;
/// both optional arguments are always written so the arity is fixed.
fn c4_four_part(
    keyword: &str,
    alias: &str,
    name: &str,
    technology: &str,
    description: &str,
) -> String {
    format!("{keyword}({alias}, \"{name}\", \"{technology}\", \"{description}\")")
}

fn c4_declaration(level: C4Level, element: &Element, alias: &str) -> Option<String> {
    let kind = element.kind.as_str();
    let name = mermaid_text(&element.name);
    let description = c4_description(element);
    let technology = c4_technology(element);
    match kind {
        "c4_person" => Some(c4_two_part("Person", alias, &name, &description)),
        "c4_database" => Some(c4_four_part(
            "ContainerDb",
            alias,
            &name,
            &technology,
            &description,
        )),
        "c4_container" | "c4_code" => Some(c4_four_part(
            "Container",
            alias,
            &name,
            &technology,
            &description,
        )),
        "c4_component" => match level {
            C4Level::Component => Some(c4_four_part(
                "Component",
                alias,
                &name,
                &technology,
                &description,
            )),
            _ => Some(c4_four_part(
                "Container",
                alias,
                &name,
                &technology,
                &description,
            )),
        },
        "c4_system" => Some(c4_two_part("System", alias, &name, &description)),
        "c4_external_system" => Some(c4_two_part("System_Ext", alias, &name, &description)),
        _ => None,
    }
}

fn export_c4(diagram: &Diagram, level: C4Level) -> String {
    let header = match level {
        C4Level::Context => "C4Context\n",
        C4Level::Container => "C4Container\n",
        C4Level::Component => "C4Component\n",
    };
    let mut out = String::from(header);
    let title = mermaid_text(&diagram.title);
    if !title.is_empty() {
        out.push_str(&format!("    title {title}\n"));
    }
    let mut ids = IdAllocator::new();
    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }

    let boundaries: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "system_boundary")
        .collect();
    let contains = |boundary: &Element, element: &Element| -> bool {
        if element.id == boundary.id {
            return false;
        }
        if element.parent.as_deref() == Some(boundary.id.as_str()) {
            return true;
        }
        let cx = element.x + element.width / 2.0;
        let cy = element.y + element.height / 2.0;
        cx > boundary.x
            && cx < boundary.x + boundary.width
            && cy > boundary.y
            && cy < boundary.y + boundary.height
    };
    let mut inside_any: BTreeSet<&str> = BTreeSet::new();
    for boundary in &boundaries {
        let alias = ids.get(&boundary.id).unwrap_or("boundary");
        let label = mermaid_text(&boundary.name);
        let keyword = match level {
            C4Level::Context => "System_Boundary",
            C4Level::Container => "Container_Boundary",
            C4Level::Component => "Boundary",
        };
        out.push_str(&format!("    {keyword}({alias}, \"{label}\") {{\n"));
        for element in &diagram.elements {
            if !contains(boundary, element) || element.kind.as_str() == "system_boundary" {
                continue;
            }
            if inside_any.contains(element.id.as_str()) {
                continue;
            }
            let alias = ids.get(&element.id).unwrap_or("node");
            if let Some(line) = c4_declaration(level, element, alias) {
                out.push_str(&format!("        {line}\n"));
                inside_any.insert(element.id.as_str());
            }
        }
        out.push_str("    }\n");
    }

    for element in &diagram.elements {
        let kind = element.kind.as_str();
        if kind == "system_boundary" || kind == "note" || inside_any.contains(element.id.as_str()) {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        if let Some(line) = c4_declaration(level, element, alias) {
            out.push_str(&format!("    {line}\n"));
        }
    }

    for relationship in diagram.sorted_messages() {
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let mut label = effective_label(relationship);
        if label.is_empty() {
            label = match relationship.kind.as_str() {
                "c4_contains" => "Contains".to_owned(),
                _ => "Uses".to_owned(),
            };
        }
        let technology = relationship
            .props
            .get("technology")
            .map(|value| mermaid_text(value))
            .unwrap_or_default();
        let line = format!(
            "    Rel({from}, {to}, \"{}\", \"{technology}\")",
            mermaid_text(&label)
        );
        out.push_str(&line);
        out.push('\n');
    }
    if let Some(note) = diagram
        .elements
        .iter()
        .find(|element| element.kind.as_str() == "note")
    {
        out.push_str(&format!(
            "    UpdateLayoutConfig($c4ShapeInRow=\"4\")\n    %% note: {}\n",
            mermaid_text(&note.name)
        ));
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

fn flowchart_shape(kind: &str, label: &str, element: &Element) -> String {
    match kind {
        "actor" | "use_case" | "c4_person" => format!("([\"{label}\"])"),
        "component"
        | "c4_system"
        | "c4_external_system"
        | "c4_container"
        | "c4_component"
        | "architecture_boundary"
        | "graph_group" => format!("[[\"{label}\"]]"),
        "c4_database" | "dfd_data_store" => format!("[(\"{label}\")]"),
        "dfd_process" | "process" => format!("(\"{label}\")"),
        "provided_interface" | "required_interface" => format!("((\"{label}\"))"),
        "port" => format!("[\"◫ {label}\"]"),
        "artifact" => format!("[/\"{label}\"/]"),
        "dag_input" | "dag_output" => format!("([\"{label}\"])"),
        "dag_node" | "dfd_external_entity" => format!("[\"{label}\"]"),
        "package"
        | "structured_classifier"
        | "node"
        | "device"
        | "execution_environment"
        | "container"
        | "profile"
        | "interaction_use"
        | "timing_lifeline"
        | "state_region"
        | "activation" => format!("[[\"{label}\"]]"),
        "action" | "timing_state" => format!("(\"{label}\")"),
        "initial_node" | "initial_pseudo" => format!("((\"{label}\"))"),
        "final_node" | "final_state" => format!("(((\"{label}\")))"),
        "flow_final_node" => format!("((\"✕ {label}\"))"),
        "decision_node" | "merge_node" => format!("{{\"{label}\"}}"),
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => format!("[\"{label}\"]"),
        "send_signal" => format!("[/\"{label}\"/]"),
        "accept_event" | "note" => format!(">\"{label}\"]"),
        "object_node" => format!("[\"{label}\"]"),
        "graph_node" => match element
            .props
            .get("shape")
            .map(String::as_str)
            .unwrap_or("box")
        {
            "hexagon" => format!("{{\"{label}\"}}"),
            "diamond" => format!("{{\"{label}\"}}"),
            "ellipse" | "circle" => format!("([\"{label}\"])"),
            "rounded" | "pill" => format!("(\"{label}\")"),
            "parallelogram" => format!("[/\"{label}\"/]"),
            "database" => format!("[(\"{label}\")]"),
            _ => format!("[\"{label}\"]"),
        },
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
        "activation" => {
            if name.is_empty() {
                "▮"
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
        "flow" | "object_flow" | "control_flow" | "dag_dependency" | "data_flow" | "graph_edge"
        | "c4_uses" | "c4_contains" => ("-->", false),
        "timing_transition" => ("-->", true),
        "generalization" => ("-.->", false),
        "realization" | "usage" | "dependency" | "import" | "access" | "merge" | "include"
        | "extend" | "deployment" | "manifest" | "interface_required" | "exception_handler" => {
            ("-.->", false)
        }
        "interface_provided" | "graph_link" => ("---", false),
        "association" | "link" | "connector" | "communication_path" => ("---", false),
        "directed_association" => ("-->", false),
        "aggregation" => ("o--", false),
        "composition" => ("*--", false),
        _ => ("-->", false),
    }
}

fn is_container_kind(kind: &str) -> bool {
    matches!(
        kind,
        "system_boundary"
            | "architecture_boundary"
            | "partition"
            | "fragment"
            | "timing_lifeline"
            | "graph_group"
            | "package"
            | "state_region"
    )
}

fn center_inside(inner: &Element, outer: &Element) -> bool {
    if inner.id == outer.id
        || (inner.kind.as_str() == "fragment") != (outer.kind.as_str() == "fragment")
    {
        // Fragments may still contain nested fragments, handled by parent.
    }
    let cx = inner.x + inner.width / 2.0;
    let cy = inner.y + inner.height / 2.0;
    cx > outer.x && cx < outer.x + outer.width && cy > outer.y && cy < outer.y + outer.height
}

fn effective_parent(diagram: &Diagram) -> BTreeMap<String, String> {
    let containers: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| is_container_kind(element.kind.as_str()))
        .collect();
    let mut parents: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        if let Some(parent) = element.parent.as_deref() {
            if parent != element.id && diagram.element(parent).is_some() {
                parents.insert(element.id.clone(), parent.to_owned());
                continue;
            }
        }
        if is_container_kind(element.kind.as_str()) && element.kind.as_str() != "fragment" {
            // Explicit geometry-based containment for hand-written files.
            let mut best: Option<(f64, &str)> = None;
            for container in &containers {
                if center_inside(element, container) {
                    let area = container.width * container.height;
                    if best.map(|(value, _)| area < value).unwrap_or(true) {
                        best = Some((area, container.id.as_str()));
                    }
                }
            }
            if let Some((_, id)) = best {
                parents.insert(element.id.clone(), id.to_owned());
            }
        } else if element.kind.as_str() != "fragment" {
            let mut best: Option<(f64, &str)> = None;
            for container in &containers {
                if container.kind.as_str() == "fragment" {
                    continue;
                }
                if center_inside(element, container) {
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
    }
    parents
}

#[allow(clippy::too_many_arguments)]
fn emit_flowchart_scope(
    out: &mut String,
    diagram: &Diagram,
    ids: &IdAllocator,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
) {
    let indent = "    ".repeat(depth + 1);
    for element in &diagram.elements {
        let is_child = match parent {
            Some(pid) => parents.get(&element.id).map(String::as_str) == Some(pid),
            None => !parents.contains_key(&element.id),
        };
        if !is_child {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        if is_container_kind(element.kind.as_str()) {
            let label = mermaid_text(&element.name);
            out.push_str(&format!("{indent}subgraph {alias}[\"{label}\"]\n"));
            if element.kind.as_str() == "partition" {
                let orientation = element
                    .props
                    .get("orientation")
                    .map(String::as_str)
                    .unwrap_or("horizontal");
                let direction = if orientation == "vertical" {
                    "TB"
                } else {
                    "LR"
                };
                out.push_str(&format!("{}    direction {direction}\n", indent));
            }
            if depth > 12 {
                continue;
            }
            emit_flowchart_scope(out, diagram, ids, parents, Some(&element.id), depth + 1);
            out.push_str(&format!("{indent}end\n"));
        } else {
            let kind = element.kind.as_str();
            let label = node_label(element);
            let shape = flowchart_shape(kind, &label, element);
            out.push_str(&format!("{indent}{alias}{shape}\n"));
            if let Some(color) = &element.color {
                let text = color.trim();
                if text.starts_with('#')
                    && matches!(text.len(), 4 | 5 | 7 | 9)
                    && text[1..].chars().all(|ch| ch.is_ascii_hexdigit())
                {
                    out.push_str(&format!(
                        "{}    style {alias} fill:{text},stroke:{text},color:#ffffff\n",
                        indent
                    ));
                }
            }
        }
    }
}

fn export_flowchart(diagram: &Diagram) -> String {
    let direction = flowchart_direction(diagram.kind);
    let mut out = format!("flowchart {direction}\n");
    let mut ids = IdAllocator::new();

    for element in &diagram.elements {
        ids.alias(&element.id, &element.name, element.kind.as_str());
    }

    let parents = effective_parent(diagram);
    emit_flowchart_scope(&mut out, diagram, &ids, &parents, None, 0);

    for relationship in &diagram.relationships {
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        let (mut arrow, _) = flowchart_arrow(relationship.kind.as_str());
        if relationship
            .props
            .get("style")
            .map(|value| value.eq_ignore_ascii_case("dashed"))
            .unwrap_or(false)
        {
            arrow = if arrow == "---" { "-.-" } else { "-.->" };
        }
        let mut label = effective_label(relationship);
        if let Some(guard) = relationship
            .props
            .get("guard")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            if label.is_empty() {
                label = format!("[{guard}]");
            } else if !label.contains(guard) {
                label = format!("[{guard}] {label}");
            }
        }
        if let Some(technology) = relationship
            .props
            .get("technology")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            if label.is_empty() {
                label = technology.to_owned();
            } else {
                label = format!("{label} [{technology}]");
            }
        }
        if let Some(direction) = relationship
            .props
            .get("direction")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            if direction == "bidirectional" && arrow == "-->" {
                arrow = "<-->";
            }
        }
        if let Some(protocol) = relationship
            .props
            .get("protocol")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            if label.is_empty() {
                label = protocol.to_owned();
            } else if !label.contains(protocol) {
                label = format!("{label} ({protocol})");
            }
        }
        // Flowchart edge labels go between pipes: `A -->|label| B`.
        if label.is_empty() {
            out.push_str(&format!("    {from} {arrow} {to}\n"));
        } else {
            out.push_str(&format!(
                "    {from} {arrow}|{}| {to}\n",
                mermaid_edge_label(&label)
            ));
        }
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
        .filter(|element| {
            matches!(
                element.kind.as_str(),
                "actor" | "actor_lifeline" | "c4_person"
            )
        })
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
                "system_boundary"
                    | "architecture_boundary"
                    | "partition"
                    | "fragment"
                    | "timing_lifeline"
                    | "graph_group"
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

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::{DiagramKind, Relationship};

    fn c4_container_sample() -> Diagram {
        Diagram::new(DiagramKind::C4Container, "Shop containers")
            .with_elements([
                Element::with_catalog_size(
                    "E_commerce_System",
                    "system_boundary",
                    "E-commerce System",
                    0.0,
                    0.0,
                ),
                Element::with_catalog_size(
                    "Web_Application",
                    "c4_container",
                    "Web Application",
                    0.0,
                    0.0,
                )
                .with_prop("technology", "[Container: SPA], React")
                .with_parent("E_commerce_System"),
                Element::with_catalog_size(
                    "API_Application",
                    "c4_container",
                    "API Application",
                    0.0,
                    0.0,
                )
                .with_prop("technology", "[Container: Java], Spring Boot")
                .with_attributes(["Handles \"orders\" and payments"])
                .with_parent("E_commerce_System"),
                Element::with_catalog_size(
                    "Orders_Database",
                    "c4_database",
                    "Orders Database",
                    0.0,
                    0.0,
                )
                .with_prop("technology", "[Container: PostgreSQL]")
                .with_parent("E_commerce_System"),
                Element::with_catalog_size("Customer", "c4_person", "Customer", 0.0, 0.0)
                    .with_attributes(["[Person]"]),
                Element::with_catalog_size(
                    "Payment_Provider",
                    "c4_external_system",
                    "Payment Provider",
                    0.0,
                    0.0,
                )
                .with_attributes(["[External System]"]),
            ])
            .with_relationships([
                Relationship::new("r1", "c4_uses", "Customer", "Web_Application")
                    .with_label("Uses")
                    .with_prop("technology", "HTTPS"),
                Relationship::new("r2", "c4_uses", "Web_Application", "API_Application")
                    .with_label("Calls")
                    .with_prop("technology", "JSON/HTTPS"),
                Relationship::new("r3", "c4_uses", "API_Application", "Orders_Database")
                    .with_label("Reads/writes")
                    .with_prop("technology", "SQL/TCP"),
                Relationship::new("r4", "c4_uses", "API_Application", "Payment_Provider")
                    .with_label("Authorizes")
                    .with_prop("technology", "HTTPS"),
            ])
    }

    /// Splits `Name(arg, "quoted, arg", ...)` into its macro name and
    /// arguments, honouring quotes so commas inside strings are kept.
    /// Returns `None` when the line is not a single well-formed call.
    fn split_call(line: &str) -> Option<(String, Vec<String>)> {
        let trimmed = line.trim();
        let open = trimmed.find('(')?;
        let name = &trimmed[..open];
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let body = trimmed[open + 1..].strip_suffix(')')?;
        let mut args = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        for ch in body.chars() {
            match ch {
                '"' => {
                    in_quotes = !in_quotes;
                    current.push(ch);
                }
                ',' if !in_quotes => {
                    args.push(current.trim().to_owned());
                    current.clear();
                }
                _ => current.push(ch),
            }
        }
        if in_quotes {
            return None;
        }
        args.push(current.trim().to_owned());
        Some((name.to_owned(), args))
    }

    /// True when the first argument is a bare identifier and every further
    /// argument is a quoted string with no inner quotes.
    fn is_well_formed_call(line: &str) -> bool {
        let Some((_, args)) = split_call(line) else {
            return false;
        };
        let mut iter = args.iter();
        let alias_ok = iter.next().is_some_and(|alias| {
            !alias.is_empty() && alias.chars().all(|c| c.is_alphanumeric() || c == '_')
        });
        alias_ok
            && iter.all(|arg| {
                arg.len() >= 2
                    && arg.starts_with('"')
                    && arg.ends_with('"')
                    && !arg[1..arg.len() - 1].contains('"')
            })
    }

    #[test]
    fn c4_container_export_emits_well_formed_calls() {
        let out = export(&c4_container_sample());
        let calls: Vec<&str> = out
            .lines()
            .map(str::trim)
            .filter(|line| {
                ["Container(", "ContainerDb(", "Person(", "System_Ext("]
                    .iter()
                    .any(|prefix| line.starts_with(prefix))
            })
            .collect();
        assert_eq!(calls.len(), 5, "unexpected output:\n{out}");
        for call in &calls {
            assert!(is_well_formed_call(call), "malformed call: {call}");
        }
        assert!(
            out.contains("Container(Web_Application, \"Web Application\", \"[Container: SPA], React\", \"\")"),
            "unexpected output:\n{out}"
        );
        assert!(out.contains("Container(API_Application, \"API Application\", \"[Container: Java], Spring Boot\", \"Handles #quot;orders#quot; and payments\")"));
        assert!(!out.contains("\"\"\""), "stray quotes in:\n{out}");
    }

    #[test]
    fn c4_relations_keep_technology_argument() {
        let out = export(&c4_container_sample());
        for line in out
            .lines()
            .filter(|line| line.trim_start().starts_with("Rel("))
        {
            let trimmed = line.trim();
            let (name, args) = split_call(trimmed).expect("relation parses as a call");
            assert_eq!(name, "Rel", "{trimmed}");
            assert_eq!(args.len(), 4, "malformed relation: {trimmed}");
            assert!(
                args[..2]
                    .iter()
                    .all(|alias| !alias.is_empty() && !alias.contains('"')),
                "malformed relation: {trimmed}"
            );
            assert!(
                args[2..]
                    .iter()
                    .all(|arg| arg.starts_with('"') && arg.ends_with('"')),
                "malformed relation: {trimmed}"
            );
        }
        assert!(out.contains("Rel(Web_Application, API_Application, \"Calls\", \"JSON/HTTPS\")"));
    }

    #[test]
    fn c4_component_and_context_use_fixed_arity() {
        let diagram = Diagram::new(DiagramKind::C4Component, "Parts").with_elements([
            Element::with_catalog_size("Controller", "c4_component", "Controller", 0.0, 0.0)
                .with_prop("technology", "Rust"),
        ]);
        let out = export(&diagram);
        assert!(
            out.contains("Component(Controller, \"Controller\", \"Rust\", \"\")"),
            "{out}"
        );

        let context = Diagram::new(DiagramKind::C4Context, "Ctx").with_elements([
            Element::with_catalog_size("Bank", "c4_system", "Bank", 0.0, 0.0),
        ]);
        let out = export(&context);
        assert!(out.contains("System(Bank, \"Bank\")"), "{out}");
    }
}
