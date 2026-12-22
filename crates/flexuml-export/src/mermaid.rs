//! Mermaid exporter covering all 23 diagram kinds (native syntax where
//! Mermaid has it, faithful flowchart approximations where it does not).

use std::collections::{BTreeMap, BTreeSet};

use flexuml_domain::neural;
use flexuml_domain::style::{ColorValue, ElementStyle, RelationshipStyle};
use flexuml_domain::text::rich;
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

use crate::util::{
    map_texts, mermaid_member, mermaid_message, mermaid_multiplicity, mermaid_text, name_pictures,
    non_empty, IdAllocator,
};

pub fn export(diagram: &Diagram) -> String {
    // Math markup is written as plain text: `_model`, `^(t)`, Unicode symbols.
    let diagram = &name_pictures(map_texts(diagram, rich::plain));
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
        ("package", _) => Some("package"),
        ("note", _) => Some("note"),
        _ => None,
    }
}

/// Label text for a node, edge or boundary. Angle brackets would be read as
/// HTML, so they are written as entity codes.
fn label_text(raw: &str) -> String {
    mermaid_text(raw)
}

/// Multi-line note text, one `<br/>` per line.
fn note_text(raw: &str) -> String {
    mermaid_message(raw)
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

/// A class method line. Mermaid writes the return type after a space, and a
/// colon there would show twice.
fn class_method(raw: &str) -> String {
    let text = mermaid_member(raw);
    // The visibility sign stays with the signature, and the space after it is kept.
    let (sign, rest) = match text.chars().next() {
        Some(ch) if "+-#~".contains(ch) => (ch.to_string(), &text[ch.len_utf8()..]),
        _ => (String::new(), text.as_str()),
    };
    let (head, ret) = match rest
        .rfind(')')
        .and_then(|close| rest[close..].find(':').map(|colon| close + colon))
    {
        Some(colon) => (rest[..colon].trim_end(), Some(rest[colon + 1..].trim())),
        None => (rest.trim_end(), None),
    };
    let mut line = format!("{sign}{}", class_member_text(head));
    if let Some(ret) = ret.filter(|value| !value.is_empty()) {
        line.push(' ');
        line.push_str(&class_member_text(ret));
    }
    line
}

/// A class member line. Braces would open a body and angle brackets are the
/// generic syntax of Mermaid, which uses tildes.
fn class_member(raw: &str) -> String {
    class_member_text(&mermaid_member(raw))
}

fn class_member_text(raw: &str) -> String {
    // A `<` after a name character, with a matching `>`, is a generic and is
    // written as `~`, which is Mermaid's generic syntax. Mermaid cannot nest
    // tildes, so only the outermost generic uses them. Any other angle
    // bracket (an arrow, a comparison, an inner generic) is an entity code.
    let chars: Vec<char> = raw.chars().collect();
    let mut open: Vec<usize> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (index, &ch) in chars.iter().enumerate() {
        match ch {
            '<' => open.push(index),
            '>' => {
                if let Some(start) = open.pop() {
                    pairs.push((start, index));
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    let mut generic = vec![false; chars.len()];
    let mut outer_end: Option<usize> = None;
    for (start, end) in pairs {
        if outer_end.is_some_and(|last| start < last) {
            continue;
        }
        let after_name = start > 0 && is_name_char(chars[start - 1]);
        if after_name {
            generic[start] = true;
            generic[end] = true;
            outer_end = Some(end);
        }
    }
    let mut out = String::with_capacity(raw.len());
    for (index, &ch) in chars.iter().enumerate() {
        match ch {
            '<' if generic[index] => out.push('~'),
            '>' if generic[index] => out.push('~'),
            '~' => out.push_str("#126;"),
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            '#' => out.push_str("#35;"),
            ';' => out.push_str("#59;"),
            '"' => out.push_str("#quot;"),
            '&' => out.push_str("#amp;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// The body a note shows. Its name is only an identifier when the body is set.
fn note_body(element: &Element) -> &str {
    if element.text.trim().is_empty() {
        &element.name
    } else {
        &element.text
    }
}

/// Names of the packages around an element, outermost first.
fn package_path(diagram: &Diagram, element: &Element) -> Vec<String> {
    let mut path = Vec::new();
    let mut current = element;
    for _ in 0..diagram.elements.len() {
        let Some(parent) = current.parent.as_deref().and_then(|id| diagram.element(id)) else {
            break;
        };
        if parent.kind.as_str() == "package" {
            path.push(parent.name.clone());
        }
        current = parent;
    }
    path.reverse();
    path
}

fn export_class_family(diagram: &Diagram, family: Family) -> String {
    let mut out = String::from("classDiagram\n");
    let mut ids = IdAllocator::new();
    // Packages become namespaces. One that is itself an end of a relationship
    // is also declared as a `«package»` class, since namespaces cannot be.
    let mut namespaces: BTreeMap<Vec<String>, String> = BTreeMap::new();

    for element in &diagram.elements {
        // A package with children becomes a namespace. A package with neither
        // children nor relationships is kept as a `«package»` class.
        let has_relationship = diagram
            .relationships
            .iter()
            .any(|rel| rel.from == element.id || rel.to == element.id);
        let has_children = diagram
            .elements
            .iter()
            .any(|child| child.parent.as_deref() == Some(element.id.as_str()));
        if element.kind.as_str() == "package" && has_children && !has_relationship {
            continue;
        }
        if element.kind.as_str() == "note" {
            continue;
        }
        let start = out.len();
        let alias = ids.alias(&element.id, &element.name, element.kind.as_str());
        let display = if element.kind.as_str() == "note" {
            note_text(note_body(element))
        } else {
            label_text(&element.name)
        };
        let needs_alias = display != alias;
        let stereotype = non_empty(&element.stereotype)
            .map(str::to_owned)
            .or_else(|| default_stereotype(element.kind.as_str(), &family).map(str::to_owned));

        let mut members: Vec<String> = Vec::new();
        for attribute in &element.attributes {
            let member = class_member(attribute);
            if !member.is_empty() {
                members.push(member);
            }
        }
        for method in &element.methods {
            let member = class_method(method);
            if !member.is_empty() {
                members.push(member);
            }
        }

        let header = if let Some(stereotype) = &stereotype {
            if needs_alias {
                format!(
                    "class {alias}[\"{display}\"] {{\n    <<{}>>\n",
                    label_text(stereotype)
                )
            } else {
                format!("class {alias} {{\n    <<{}>>\n", label_text(stereotype))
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
        let path = package_path(diagram, element);
        if !path.is_empty() && element.kind.as_str() != "package" {
            let block = out.split_off(start);
            let body = namespaces.entry(path).or_default();
            for line in block.lines() {
                body.push_str(&format!("    {line}\n"));
            }
        }
    }

    // Mermaid namespaces do not nest reliably: one per package path.
    let mut used: BTreeSet<String> = diagram
        .elements
        .iter()
        .filter_map(|element| ids.get(&element.id).map(str::to_owned))
        .collect();
    for (path, body) in namespaces {
        let base: String = path
            .join("_")
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let mut name = base.clone();
        if used.contains(&name) {
            name = format!("{base}_ns");
        }
        let mut next = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}_{next}_ns");
            next += 1;
        }
        out.push_str(&format!("    namespace {name} {{\n{body}    }}\n"));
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
            // A colon would be read as the start of the label again.
            line.push_str(&label_text(&label).replace(':', "#58;"));
        }
        out.push_str(&line);
        out.push('\n');
    }
    // Notes are free text statements in a class diagram, not classes.
    for element in &diagram.elements {
        if element.kind.as_str() != "note" {
            continue;
        }
        let text = note_text(note_body(element));
        if !text.is_empty() {
            out.push_str(&format!("    note \"{text}\"\n"));
        }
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
        let display = label_text(&element.name);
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
                let guard = label_text(&fragment_branch_guard(fragment, 0));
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
                    let guard = label_text(&fragment_branch_guard(fragment, branch));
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
            line.push_str(&note_text(&label));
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
        let guard = label_text(&fragment_branch_guard(fragment, 0));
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
        let text = note_text(note_body(element));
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
                label_text(&element.name)
            };
            out.push_str(&format!("{indent}state \"{display}\" as {alias}\n"));
            true
        }
        "composite_state" => {
            let display = label_text(&element.name);
            out.push_str(&format!("{indent}state \"{display}\" as {alias} {{\n"));
            true
        }
        _ => {
            let display = label_text(&element.name);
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
            // Concurrent regions have no name in the syntax, so it is a comment.
            let region = label_text(&element.name);
            if !region.is_empty() {
                out.push_str(&format!("{indent}%% region: {region}\n"));
            }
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
                    out.push_str(&format!("    {alias} : {}\n", label_text(&label)));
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
            line.push_str(&label_text(&label));
        }
        out.push_str(&line);
        out.push('\n');
    }

    // Exception handlers and other non-transition relationships. The
    // stateDiagram syntax has no dotted arrow, so the kind goes in the label.
    for relationship in &diagram.relationships {
        // A note is written as a `note right of` line below, so a link to a
        // note is not drawn as an arrow.
        let touches_note = [&relationship.from, &relationship.to]
            .into_iter()
            .any(|id| {
                diagram
                    .element(id)
                    .is_some_and(|element| element.kind.as_str() == "note")
            });
        if relationship.kind.as_str() == "transition" || touches_note {
            continue;
        }
        let (Some(from), Some(to)) = (
            endpoint(&relationship.from).or_else(|| ids.get(&relationship.from).map(str::to_owned)),
            endpoint(&relationship.to).or_else(|| ids.get(&relationship.to).map(str::to_owned)),
        ) else {
            continue;
        };
        let kind_label = format!("«{}»", relationship.kind.as_str().replace('_', " "));
        let label = match non_empty(&relationship.label) {
            Some(label) => format!("{kind_label} {label}"),
            None => kind_label,
        };
        out.push_str(&format!("    {from} --> {to} : {}\n", label_text(&label)));
    }

    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            let text = note_text(note_body(element));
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
                // A colon after the first one would end the note text early.
                let text = text.replace(':', "#58;");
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
        return label_text(value);
    }
    let joined = element
        .attributes
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    label_text(&joined)
}

fn c4_technology(element: &Element) -> String {
    element
        .props
        .get("technology")
        .map(|value| label_text(value))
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
    let name = label_text(&element.name);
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

/// Writes the declarations of one C4 scope, recursing into boundaries.
fn emit_c4_scope(
    out: &mut String,
    diagram: &Diagram,
    ids: &IdAllocator,
    level: C4Level,
    parents: &BTreeMap<String, String>,
    parent: Option<&str>,
    depth: usize,
) {
    let indent = "    ".repeat(depth + 1);
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            continue;
        }
        let belongs = match parent {
            Some(pid) => parents.get(&element.id).map(String::as_str) == Some(pid),
            None => !parents.contains_key(&element.id),
        };
        if !belongs {
            continue;
        }
        let alias = ids.get(&element.id).unwrap_or("node");
        if element.kind.as_str() == "system_boundary" {
            let label = label_text(&element.name);
            let has_children = parents.values().any(|owner| *owner == element.id);
            if !has_children {
                // Mermaid rejects an empty boundary, so it is kept as a comment.
                out.push_str(&format!("{indent}%% boundary: {label}\n"));
                continue;
            }
            let keyword = match level {
                C4Level::Context => "System_Boundary",
                C4Level::Container => "Container_Boundary",
                C4Level::Component => "Boundary",
            };
            out.push_str(&format!("{indent}{keyword}({alias}, \"{label}\") {{\n"));
            if depth < 12 {
                emit_c4_scope(
                    out,
                    diagram,
                    ids,
                    level,
                    parents,
                    Some(&element.id),
                    depth + 1,
                );
            }
            out.push_str(&format!("{indent}}}\n"));
        } else if let Some(line) = c4_declaration(level, element, alias) {
            out.push_str(&format!("{indent}{line}\n"));
        }
    }
}

fn export_c4(diagram: &Diagram, level: C4Level) -> String {
    let header = match level {
        C4Level::Context => "C4Context\n",
        C4Level::Container => "C4Container\n",
        C4Level::Component => "C4Component\n",
    };
    let mut out = String::from(header);
    let title = label_text(&diagram.title);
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
    // Each element sits in the boundary it names, or else in the smallest
    // boundary that geometrically contains it. Notes are never placed.
    let mut c4_parents: BTreeMap<String, String> = BTreeMap::new();
    for element in &diagram.elements {
        if element.kind.as_str() == "note" {
            continue;
        }
        let explicit = element.parent.as_deref().filter(|parent| {
            boundaries
                .iter()
                .any(|boundary| boundary.id.as_str() == *parent && *parent != element.id)
        });
        let owner = explicit.map(str::to_owned).or_else(|| {
            boundaries
                .iter()
                .filter(|boundary| center_inside(element, boundary))
                .min_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
                .map(|boundary| boundary.id.clone())
        });
        if let Some(owner) = owner {
            c4_parents.insert(element.id.clone(), owner);
        }
    }
    break_parent_cycles(&mut c4_parents);
    emit_c4_scope(&mut out, diagram, &ids, level, &c4_parents, None, 0);

    // Only declared elements can be relation ends. Notes are not declared.
    let declared = |id: &str| -> bool {
        diagram.element(id).is_some_and(|element| {
            element.kind.as_str() == "system_boundary"
                || c4_declaration(level, element, "alias").is_some()
        })
    };
    for relationship in diagram.sorted_messages() {
        if !declared(&relationship.from) || !declared(&relationship.to) {
            continue;
        }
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
            .map(|value| label_text(value))
            .unwrap_or_default();
        let line = format!(
            "    Rel({from}, {to}, \"{}\", \"{technology}\")",
            label_text(&label)
        );
        out.push_str(&line);
        out.push('\n');
    }
    let notes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "note")
        .collect();
    if !notes.is_empty() {
        out.push_str("    UpdateLayoutConfig($c4ShapeInRow=\"4\")\n");
        for note in notes {
            out.push_str(&format!("    %% note: {}\n", label_text(note_body(note))));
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
        "ai_agent" => format!("{{{{\"{label}\"}}}}"),
        "ai_model" => format!("([\"{label}\"])"),
        "ai_tool" => format!("[[\"{label}\"]]"),
        "ai_knowledge_store" | "ai_memory" => format!("[(\"{label}\")]"),
        "ai_data_source" => format!("[/\"{label}\"/]"),
        "ai_guardrail" => format!("{{\"{label}\"}}"),
        "nn_data" => format!("([\"{label}\"])"),
        "nn_tensor" => format!("[/\"{label}\"/]"),
        "nn_tokens" => format!("[[\"{label}\"]]"),
        "nn_op" => format!("((\"{label}\"))"),
        "nn_loss" => format!("{{{{\"{label}\"}}}}"),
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

/// Name, then `params` and `dims` on their own lines. An operator shows its
/// symbol.
fn neural_label(element: &Element) -> String {
    let kind = element.kind.as_str();
    if kind == "nn_op" {
        let symbol = if element.name.trim().is_empty() {
            neural::op_symbol(element).as_str().to_owned()
        } else {
            element.name.clone()
        };
        return label_text(&symbol);
    }
    let figure = neural::is_figure_kind(kind);
    let params = if figure {
        Vec::new()
    } else {
        neural::param_lines(element)
    };
    let stereotype = non_empty(&element.stereotype)
        .filter(|_| !figure)
        .map(|text| format!("«{}»", label_text(text)));
    let dims = neural::caption_dims(element);
    let lines: Vec<String> = stereotype
        .into_iter()
        .chain(
            std::iter::once(element.name.trim())
                .chain(params)
                .chain(std::iter::once(dims.as_str()))
                .filter(|line| !line.is_empty())
                .map(label_text),
        )
        .collect();
    if lines.is_empty() {
        " ".to_owned()
    } else {
        lines.join("<br/>")
    }
}

/// The `style` line of a node or subgraph: its colour, then its style keys.
fn style_line(element: &Element, alias: &str) -> Option<String> {
    let style = ElementStyle::of(element);
    let color = element.color.as_deref().map(str::trim).filter(|text| {
        text.starts_with('#')
            && matches!(text.len(), 4 | 5 | 7 | 9)
            && text[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    });
    let mut parts: Vec<String> = Vec::new();
    let fill = style.fill.as_ref().map(ColorValue::as_str).or(color);
    let stroke = style.stroke.as_ref().map(ColorValue::as_str).or(color);
    if let Some(fill) = fill {
        parts.push(format!("fill:{fill}"));
    }
    if let Some(stroke) = stroke {
        parts.push(format!("stroke:{stroke}"));
    }
    if let Some(width) = style.stroke_width {
        parts.push(format!("stroke-width:{width}px"));
    }
    if let Some(pattern) = style.stroke_style.and_then(|chosen| chosen.dasharray()) {
        parts.push(format!("stroke-dasharray:{pattern}"));
    }
    if let Some(ink) = &style.text_color {
        parts.push(format!("color:{ink}"));
    } else if color.is_some() && style.fill.is_none() {
        // White text on the user colour.
        parts.push("color:#ffffff".to_owned());
    }
    (!parts.is_empty()).then(|| format!("style {alias} {}", parts.join(",")))
}

fn node_label(element: &Element) -> String {
    if element.kind.as_str().starts_with("nn_") {
        return neural_label(element);
    }
    let name = if element.kind.as_str() == "note" {
        note_text(note_body(element))
    } else {
        label_text(&element.name)
    };
    // Members have no place in a flowchart node, so they go under the name.
    let members: String = element
        .attributes
        .iter()
        .map(|member| class_member(member))
        .chain(element.methods.iter().map(|method| class_method(method)))
        .filter(|member| !member.is_empty())
        .map(|member| format!("<br/>{member}"))
        .collect();
    let mut parts: Vec<String> = Vec::new();
    if let Some(stereotype) = non_empty(&element.stereotype) {
        parts.push(format!("«{}»", label_text(stereotype)));
    }
    let kind = element.kind.as_str();
    if parts.is_empty() {
        // The keyword keeps AI element kinds apart where shapes repeat.
        if let Some(keyword) = kind.strip_prefix("ai_") {
            parts.push(format!("«{}»", keyword.replace('_', " ")));
        }
    }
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
            format!("{}{members}", parts.join(" "))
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
        | "extend" | "deployment" | "manifest" | "interface_required" | "exception_handler"
        | "ai_retrieves" | "ai_delegates" | "ai_guards" => ("-.->", false),
        "interface_provided" | "graph_link" => ("---", false),
        "association" | "link" | "connector" | "communication_path" => ("---", false),
        "directed_association" => ("-->", false),
        "nn_skip" | "nn_gradient" => ("-.->", false),
        "nn_shared" => ("-.-", false),
        // Mermaid flowcharts have no diamond ends. The owner is written on
        // the right of a circle end, see `export_flowchart`.
        "aggregation" | "composition" => ("--o", false),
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
            | "nn_group"
            | "package"
            | "state_region"
    )
}

fn center_inside(inner: &Element, outer: &Element) -> bool {
    if inner.id == outer.id {
        return false;
    }
    // Geometric nesting only goes into a strictly larger box.
    if outer.width * outer.height <= inner.width * inner.height {
        return false;
    }
    let cx = inner.x + inner.width / 2.0;
    let cy = inner.y + inner.height / 2.0;
    cx > outer.x && cx < outer.x + outer.width && cy > outer.y && cy < outer.y + outer.height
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
        // Fragments get their parent from the sequence structure, not from
        // geometry. Plain elements do not nest inside fragments either.
        if element.kind.as_str() == "fragment" {
            continue;
        }
        let is_container = is_container_kind(element.kind.as_str());
        let mut best: Option<(f64, &str)> = None;
        for container in &containers {
            if !is_container && container.kind.as_str() == "fragment" {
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
    break_parent_cycles(&mut parents);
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
        // Any element that holds other elements is drawn around them.
        let holds_children = parents.values().any(|parent| *parent == element.id);
        if is_container_kind(element.kind.as_str()) || holds_children {
            let mut title = element.name.clone();
            if element.kind.as_str() == "nn_group" {
                if let Some(repeat) = neural::repeat_label(element) {
                    title = format!("{title} {repeat}").trim().to_owned();
                }
            }
            let label = label_text(&title);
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
            emit_flowchart_scope(out, diagram, ids, parents, Some(&element.id), depth + 1);
            out.push_str(&format!("{indent}end\n"));
            // Containers take their colour from the classes below.
            let styled = ElementStyle::of(element);
            if styled.fill.is_some()
                || styled.stroke.is_some()
                || styled.stroke_width.is_some()
                || styled.stroke_style.is_some()
            {
                if let Some(line) = style_line(element, alias) {
                    out.push_str(&format!("{indent}{line}\n"));
                }
            }
        } else {
            let kind = element.kind.as_str();
            let label = node_label(element);
            let shape = flowchart_shape(kind, &label, element);
            out.push_str(&format!("{indent}{alias}{shape}\n"));
            if let Some(line) = style_line(element, alias) {
                out.push_str(&format!("{indent}    {line}\n"));
            }
        }
    }
}

/// The `linkStyle` line of a relationship with its own colour, width or dash.
fn link_style(relationship: &Relationship, index: usize) -> Option<String> {
    let style = RelationshipStyle::of(relationship);
    let mut parts: Vec<String> = Vec::new();
    let color = relationship.color.as_deref();
    if let Some(color) = color.and_then(flexuml_domain::normalize_color) {
        parts.push(format!("stroke:{color}"));
    }
    if let Some(width) = style.stroke_width {
        parts.push(format!("stroke-width:{width}px"));
    }
    // The legacy `style: dashed` already picks a dashed arrow.
    if relationship.props.contains_key("stroke_style") {
        if let Some(chosen) = style.stroke_style {
            let pattern = chosen.dasharray().unwrap_or("0");
            parts.push(format!("stroke-dasharray:{pattern}"));
        }
    }
    (!parts.is_empty()).then(|| format!("    linkStyle {index} {}\n", parts.join(",")))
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

    // `linkStyle` names a link by its place among the links written so far.
    let mut links = 0;
    let mut link_styles = String::new();
    for relationship in &diagram.relationships {
        let (Some(from), Some(to)) = (ids.get(&relationship.from), ids.get(&relationship.to))
        else {
            continue;
        };
        if let Some(line) = link_style(relationship, links) {
            link_styles.push_str(&line);
        }
        links += 1;
        let (mut arrow, _) = flowchart_arrow(relationship.kind.as_str());
        // A whole-part relation is drawn from the part to the whole, so the
        // circle end sits on the owner.
        let owner_end = matches!(relationship.kind.as_str(), "aggregation" | "composition");
        let (from, to) = if owner_end { (to, from) } else { (from, to) };
        if relationship
            .props
            .get("style")
            .map(|value| value.eq_ignore_ascii_case("dashed"))
            .unwrap_or(false)
            && arrow != "--o"
        {
            arrow = if arrow == "---" { "-.-" } else { "-.->" };
        }
        let mut label = effective_label(relationship);
        if relationship.kind.as_str() == "composition" {
            label = if label.is_empty() {
                "composition".to_owned()
            } else {
                format!("composition: {label}")
            };
        }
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
            let quoted = format!("\"{}\"", mermaid_text(&label));
            out.push_str(&format!("    {from} {arrow}|{quoted}| {to}\n"));
        }
    }

    out.push_str(&link_styles);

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
