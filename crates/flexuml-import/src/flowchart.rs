//! `flowchart` / `graph` sources. A diagram with decision (`{}`) or circle
//! nodes becomes an activity diagram; any other flowchart becomes a generic
//! graph. Subgraphs become partitions (activity) or graph groups (graph).

use std::collections::BTreeMap;

use flexuml_domain::{DiagramKind, Element, LayoutDirection, Relationship};

use crate::common::{
    first_word, split_top, split_unquoted, strip_class_shorthand, unquote, Failure, Ids, Line,
    Outcome, Parse,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Plain,
    Box,
    Round,
    Stadium,
    Subroutine,
    Cylinder,
    Circle,
    DoubleCircle,
    Diamond,
    Hexagon,
    Asymmetric,
    Parallelogram,
    Trapezoid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Normal,
    Dotted,
    Thick,
}

#[derive(Debug, Clone)]
struct Term {
    key: String,
    shape: Shape,
    label: Option<String>,
    warning: Option<String>,
}

#[derive(Debug, Clone)]
struct Op {
    style: Style,
    head: bool,
    /// Arrow heads on both ends (`<-->`).
    both: bool,
    /// `~~~` links only influence Mermaid's layout and draw nothing.
    invisible: bool,
    label: Option<String>,
}

#[derive(Debug, Clone)]
struct Node {
    key: String,
    shape: Shape,
    label: String,
    parent: Option<String>,
}

#[derive(Debug, Clone)]
struct Edge {
    from: String,
    to: String,
    op: Op,
    line: usize,
}

#[derive(Debug, Clone)]
struct Group {
    key: String,
    label: String,
    parent: Option<String>,
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Node>,
    node_index: BTreeMap<String, usize>,
    edges: Vec<Edge>,
    groups: Vec<Group>,
    group_index: BTreeMap<String, usize>,
    /// Open subgraphs: (group key, line where it was opened).
    stack: Vec<(String, usize)>,
    warnings: Vec<Failure>,
}

pub(crate) fn parse(lines: &[Line]) -> Parse<Outcome> {
    let header = &lines[0];
    let mut words = header.text.split_whitespace().skip(1);
    let direction = match words.next() {
        None | Some("TD") | Some("TB") | Some("BT") => LayoutDirection::TopToBottom,
        Some("LR") | Some("RL") => LayoutDirection::LeftToRight,
        Some(other) => {
            return Err(Failure::new(
                header.no,
                format!("unknown flowchart direction `{other}`"),
            ))
        }
    };

    let mut graph = Graph::default();
    let mut outcome_warnings = Vec::new();
    for line in &lines[1..] {
        for part in split_unquoted(line.text.trim(), ';') {
            let text = part.trim();
            let (word, rest) = first_word(text);
            match word {
                "" => {}
                "subgraph" => graph.open_group(rest, line.no),
                "end" => {
                    if graph.stack.pop().is_none() {
                        return Err(Failure::new(line.no, "`end` without an open subgraph"));
                    }
                }
                "direction" => {}
                "classDef" | "class" | "style" | "linkStyle" | "click" | "accTitle"
                | "accDescr" => {
                    outcome_warnings.push(Failure::new(
                        line.no,
                        format!("`{word}` is not supported and was ignored"),
                    ));
                }
                _ => graph.statement(text, line.no)?,
            }
        }
    }
    if let Some((_, opened)) = graph.stack.last() {
        return Err(Failure::new(*opened, "subgraph is never closed with `end`"));
    }
    if graph.nodes.is_empty() {
        return Err(Failure::new(header.no, "flowchart contains no nodes"));
    }

    let mut outcome = build(&graph, direction);
    outcome.warnings.extend(graph.warnings.clone());
    outcome.warnings.extend(outcome_warnings);
    Ok(outcome)
}

impl Graph {
    fn open_group(&mut self, rest: &str, no: usize) {
        let (key, label) = if let (Some(open), true) = (rest.find('['), rest.ends_with(']')) {
            let key = rest[..open].trim();
            let label = unquote(&rest[open + 1..rest.len() - 1]);
            (key.to_owned(), label)
        } else if rest.starts_with('"') {
            let label = unquote(rest);
            (label.clone(), label)
        } else {
            (rest.trim().to_owned(), rest.trim().to_owned())
        };
        let key = if key.is_empty() {
            format!("subgraph{no}")
        } else {
            key
        };
        let label = if label.is_empty() { key.clone() } else { label };
        let full = format!("#{key}");
        if !self.group_index.contains_key(&full) {
            self.group_index.insert(full.clone(), self.groups.len());
            let parent = self.stack.last().map(|(open, _)| open.clone());
            self.groups.push(Group {
                key: full.clone(),
                label,
                parent,
            });
        }
        self.stack.push((full, no));
    }

    fn statement(&mut self, text: &str, no: usize) -> Parse<()> {
        let (segments, ops) = split_statement(text, no)?;
        let mut groups: Vec<Vec<Term>> = Vec::new();
        for segment in &segments {
            let mut terms = Vec::new();
            for raw in split_top(segment, '&') {
                if raw.is_empty() {
                    return Err(Failure::new(no, "missing node before or after an edge"));
                }
                let term = parse_term(&raw, no)?;
                if let Some(message) = &term.warning {
                    self.warnings.push(Failure::new(no, message.clone()));
                }
                terms.push(term);
            }
            groups.push(terms);
        }
        for group in &groups {
            for term in group {
                self.define(term);
            }
        }
        for (index, op) in ops.into_iter().enumerate() {
            if op.invisible {
                self.warnings.push(Failure::new(
                    no,
                    "invisible link `~~~` draws nothing; no edge was imported",
                ));
                continue;
            }
            for from in &groups[index] {
                for to in &groups[index + 1] {
                    self.edges.push(Edge {
                        from: from.key.clone(),
                        to: to.key.clone(),
                        op: op.clone(),
                        line: no,
                    });
                }
            }
        }
        Ok(())
    }

    fn define(&mut self, term: &Term) {
        if let Some(&index) = self.node_index.get(&term.key) {
            let node = &mut self.nodes[index];
            // Mermaid assigns a node mentioned inside a subgraph to it.
            if node.parent.is_none() {
                node.parent = self.stack.last().map(|(open, _)| open.clone());
            }
            if term.shape != Shape::Plain {
                node.shape = term.shape;
                if let Some(label) = &term.label {
                    node.label = label.clone();
                }
            }
            return;
        }
        let label = term.label.clone().unwrap_or_else(|| term.key.clone());
        self.node_index.insert(term.key.clone(), self.nodes.len());
        self.nodes.push(Node {
            key: term.key.clone(),
            shape: term.shape,
            label,
            parent: self.stack.last().map(|(open, _)| open.clone()),
        });
    }
}

/// Splits a statement into node groups and the operators between them.
fn split_statement(text: &str, no: usize) -> Parse<(Vec<String>, Vec<Op>)> {
    let mut segments = Vec::new();
    let mut ops = Vec::new();
    let mut quoted = false;
    let mut depth: i32 = 0;
    let mut segment_start = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        let Some(ch) = text[index..].chars().next() else {
            break;
        };
        if ch == '"' {
            quoted = !quoted;
            index += 1;
            continue;
        }
        if quoted {
            index += ch.len_utf8();
            continue;
        }
        if depth == 0 {
            if let Some((length, mut op)) = match_arrow(&text[index..]) {
                segments.push(text[segment_start..index].trim().to_owned());
                let mut next = index + length;
                let after = &text[next..];
                let trimmed = after.trim_start();
                if let Some(label_rest) = trimmed.strip_prefix('|') {
                    let Some(end) = label_rest.find('|') else {
                        return Err(Failure::new(no, "unterminated `|label|` on an edge"));
                    };
                    op.label = Some(unquote(&label_rest[..end]));
                    next = text.len() - label_rest[end + 1..].len();
                }
                ops.push(op);
                index = next;
                segment_start = next;
                continue;
            }
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            _ => {}
        }
        index += ch.len_utf8();
    }
    segments.push(text[segment_start..].trim().to_owned());
    if segments.iter().any(|segment| segment.is_empty()) {
        return Err(Failure::new(no, "edge without a node on one side"));
    }
    Ok((segments, ops))
}

/// Recognises an edge operator at the start of `rest`. Returns the number of
/// bytes consumed and the operator (label included for `-- text -->` forms).
fn match_arrow(rest: &str) -> Option<(usize, Op)> {
    let lead = usize::from(rest.starts_with('<'));
    let body = &rest[lead..];
    if lead == 0 && body.starts_with("~~~") {
        let tildes = body.chars().take_while(|ch| *ch == '~').count();
        let mut op = plain(false, Style::Normal);
        op.invisible = true;
        return Some((tildes, op));
    }
    if body.starts_with("-- ") || body.starts_with("--\t") {
        return labelled(rest, lead, 2, &["-->", "---"], Style::Normal);
    }
    if body.starts_with("-. ") {
        return labelled(rest, lead, 2, &[".->", ".-"], Style::Dotted);
    }
    if body.starts_with("== ") {
        return labelled(rest, lead, 2, &["==>", "==="], Style::Thick);
    }
    if body.starts_with("-.->") {
        return Some((lead + 4, both(lead, plain(true, Style::Dotted))));
    }
    if body.starts_with("-.-") {
        return Some((lead + 3, plain(false, Style::Dotted)));
    }
    let dashes = body.chars().take_while(|ch| *ch == '-').count();
    if dashes >= 2 {
        let after = &body[dashes..];
        if after.starts_with('>') {
            return Some((lead + dashes + 1, both(lead, plain(true, Style::Normal))));
        }
        if after.starts_with('o') || after.starts_with('x') {
            return Some((lead + dashes + 1, both(lead, plain(true, Style::Normal))));
        }
        if dashes >= 3 {
            return Some((lead + dashes, plain(false, Style::Normal)));
        }
    }
    let equals = body.chars().take_while(|ch| *ch == '=').count();
    if equals >= 2 {
        let after = &body[equals..];
        if after.starts_with('>') {
            return Some((lead + equals + 1, both(lead, plain(true, Style::Thick))));
        }
        if equals >= 3 {
            return Some((lead + equals, plain(false, Style::Thick)));
        }
    }
    None
}

fn both(lead: usize, mut op: Op) -> Op {
    op.both = lead == 1;
    op
}

fn plain(head: bool, style: Style) -> Op {
    Op {
        style,
        head,
        both: false,
        invisible: false,
        label: None,
    }
}

fn labelled(
    rest: &str,
    lead: usize,
    opener: usize,
    closers: &[&str],
    style: Style,
) -> Option<(usize, Op)> {
    let body = &rest[lead + opener..];
    let mut best: Option<(usize, &str)> = None;
    let mut quoted = false;
    for (position, ch) in body.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        }
        if quoted {
            continue;
        }
        if let Some(closer) = closers
            .iter()
            .find(|closer| body[position..].starts_with(**closer))
        {
            best = Some((position, closer));
            break;
        }
    }
    let (position, closer) = best?;
    let label = body[..position].trim();
    if label.is_empty() {
        return None;
    }
    let head = closer.ends_with('>');
    let consumed = lead + opener + position + closer.len();
    Some((
        consumed,
        Op {
            style,
            head,
            both: lead == 1 && head,
            invisible: false,
            label: Some(unquote(label)),
        },
    ))
}

fn parse_term(raw: &str, no: usize) -> Parse<Term> {
    let cleaned = strip_class_shorthand(raw);
    let text = cleaned.trim();
    if let Some(at) = text.find("@{") {
        return parse_shape_data(text, at, no);
    }
    let end = text
        .find(|ch: char| matches!(ch, '[' | '(' | '{' | '>') || ch.is_whitespace())
        .unwrap_or(text.len());
    let key = text[..end].trim();
    if key.is_empty() {
        return Err(Failure::new(no, format!("missing node id in `{raw}`")));
    }
    let rest = text[end..].trim();
    if rest.is_empty() {
        return Ok(Term {
            key: key.to_owned(),
            shape: Shape::Plain,
            label: None,
            warning: None,
        });
    }
    const OPENERS: &[(&str, &str, Shape)] = &[
        ("(((", ")))", Shape::DoubleCircle),
        ("((", "))", Shape::Circle),
        ("([", "])", Shape::Stadium),
        ("[[", "]]", Shape::Subroutine),
        ("[(", ")]", Shape::Cylinder),
        ("{{", "}}", Shape::Hexagon),
        ("[/", "/]", Shape::Parallelogram),
        ("[/", "\\]", Shape::Trapezoid),
        ("[\\", "\\]", Shape::Parallelogram),
        ("[\\", "/]", Shape::Trapezoid),
        ("[", "]", Shape::Box),
        ("(", ")", Shape::Round),
        ("{", "}", Shape::Diamond),
        (">", "]", Shape::Asymmetric),
    ];
    for (open, close, shape) in OPENERS {
        if rest.len() >= open.len() + close.len() && rest.starts_with(open) && rest.ends_with(close)
        {
            let inner = &rest[open.len()..rest.len() - close.len()];
            return Ok(Term {
                key: key.to_owned(),
                shape: *shape,
                label: Some(unquote(inner)),
                warning: None,
            });
        }
    }
    Err(Failure::new(
        no,
        format!("malformed node `{raw}` (unsupported or unbalanced shape)"),
    ))
}

/// Parses the `id@{ shape: rect, label: "text" }` form. Only `shape` and
/// `label` are read; other keys are ignored.
fn parse_shape_data(text: &str, at: usize, no: usize) -> Parse<Term> {
    let key = text[..at].trim();
    if key.is_empty() {
        return Err(Failure::new(no, format!("missing node id in `{text}`")));
    }
    let Some(inner) = text[at + 2..].trim_end().strip_suffix('}') else {
        return Err(Failure::new(
            no,
            format!("unterminated `@{{ }}` in `{text}`"),
        ));
    };
    let mut shape = Shape::Box;
    let mut label = None;
    let mut warning = None;
    for pair in split_top(inner, ',') {
        let Some((name, value)) = pair.split_once(':') else {
            continue;
        };
        let value = unquote(value);
        match name.trim() {
            "label" => label = Some(value),
            "shape" => match data_shape(&value) {
                Some(found) => shape = found,
                None => {
                    warning = Some(format!(
                        "node shape `{value}` is not supported; a plain box was used"
                    ));
                }
            },
            _ => {}
        }
    }
    Ok(Term {
        key: key.to_owned(),
        shape,
        label,
        warning,
    })
}

fn data_shape(name: &str) -> Option<Shape> {
    Some(match name {
        "rect" | "rectangle" | "proc" | "process" | "task" => Shape::Box,
        "rounded" | "event" => Shape::Round,
        "stadium" | "terminal" | "pill" => Shape::Stadium,
        "fr-rect" | "subproc" | "subprocess" | "subroutine" | "framed-rectangle" => {
            Shape::Subroutine
        }
        "cyl" | "cylinder" | "db" | "database" => Shape::Cylinder,
        "circle" | "circ" => Shape::Circle,
        "dbl-circ" | "double-circle" => Shape::DoubleCircle,
        "diam" | "diamond" | "decision" | "question" => Shape::Diamond,
        "hex" | "hexagon" | "prepare" => Shape::Hexagon,
        "lean-r" | "lean-l" | "in-out" | "out-in" | "lean-right" | "lean-left" => {
            Shape::Parallelogram
        }
        "trap-b" | "trap-t" | "priority" | "manual" => Shape::Trapezoid,
        "odd" => Shape::Asymmetric,
        _ => return None,
    })
}

/// Node ids that the Mermaid exporter writes for the activity pseudo-nodes.
const ACTIVITY_IDS: &[&str] = &[
    "initial_node",
    "final_node",
    "flow_final_node",
    "decision_node",
    "merge_node",
    "fork_node",
    "join_node",
    "object_node",
];

fn build(graph: &Graph, direction: LayoutDirection) -> Outcome {
    let activity = graph.nodes.iter().any(|node| {
        matches!(
            node.shape,
            Shape::Diamond | Shape::Circle | Shape::DoubleCircle
        )
    });
    let kind = if activity {
        DiagramKind::Activity
    } else {
        DiagramKind::Graph
    };
    let mut outcome = Outcome::new(kind);
    outcome.direction = Some(direction);
    let mut ids = Ids::default();
    let mut element_of: BTreeMap<String, String> = BTreeMap::new();

    let (group_kind, node_kind) = if activity {
        ("partition", "action")
    } else {
        ("graph_group", "graph_node")
    };
    for group in &graph.groups {
        let id = ids.element(&group.key);
        element_of.insert(group.key.clone(), id.clone());
        let mut element = Element::with_catalog_size(id, group_kind, group.label.clone(), 0.0, 0.0);
        element.parent = group
            .parent
            .as_ref()
            .and_then(|parent| element_of.get(parent).cloned());
        outcome.diagram.push_element(element);
    }

    let mut degree: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for edge in &graph.edges {
        degree.entry(edge.from.as_str()).or_default().1 += 1;
        degree.entry(edge.to.as_str()).or_default().0 += 1;
    }

    for node in &graph.nodes {
        // An id that names a subgraph refers to that subgraph, not to a node.
        if let Some(group) = group_reference(graph, node) {
            if let Some(target) = element_of.get(&group).cloned() {
                element_of.insert(node.key.clone(), target);
                continue;
            }
        }
        let id = ids.element(&node.key);
        element_of.insert(node.key.clone(), id.clone());
        let (incoming, outgoing) = degree.get(node.key.as_str()).copied().unwrap_or((0, 0));
        let (kind, name) = if activity {
            activity_kind(node, incoming, outgoing)
        } else {
            (node_kind.to_owned(), node.label.clone())
        };
        let mut element = Element::with_catalog_size(id, kind.as_str(), name, 0.0, 0.0);
        element.parent = node
            .parent
            .as_ref()
            .and_then(|parent| element_of.get(parent).cloned());
        if !activity {
            if let Some(shape) = graph_shape(node.shape) {
                element.props.insert("shape".to_owned(), shape.to_owned());
            }
        }
        outcome.diagram.push_element(element);
    }

    for edge in &graph.edges {
        let (Some(from), Some(to)) = (element_of.get(&edge.from), element_of.get(&edge.to)) else {
            continue;
        };
        if from == to && edge.from != edge.to {
            continue;
        }
        if related_by_containment(&outcome.diagram, from, to) {
            outcome.warnings.push(Failure::new(
                edge.line,
                format!("edge between `{from}` and its own enclosing subgraph or member was not imported"),
            ));
            continue;
        }
        if activity && !edge.op.head {
            outcome.warnings.push(Failure::new(
                edge.line,
                format!("undirected link `{from}` - `{to}` has no activity equivalent; imported as a control flow"),
            ));
        }
        let kind = if activity {
            "flow"
        } else if edge.op.head {
            "graph_edge"
        } else {
            "graph_link"
        };
        let mut relationship = Relationship::new(ids.fresh("rel"), kind, from.clone(), to.clone());
        if let Some(label) = edge.op.label.as_ref().filter(|label| !label.is_empty()) {
            relationship = relationship.with_label(label.clone());
        }
        if edge.op.both {
            relationship = relationship.with_prop("direction", "bidirectional");
        }
        match edge.op.style {
            Style::Normal => {}
            Style::Dotted => relationship = relationship.with_prop("style", "dotted"),
            Style::Thick => relationship = relationship.with_prop("style", "thick"),
        }
        outcome.diagram.push_relationship(relationship);
    }
    outcome
}

/// Group key when a plain, unlabelled node actually names a subgraph.
fn group_reference(graph: &Graph, node: &Node) -> Option<String> {
    let key = format!("#{}", node.key);
    (node.shape == Shape::Plain && node.label == node.key && graph.group_index.contains_key(&key))
        .then_some(key)
}

/// True when one element is the other's ancestor.
fn related_by_containment(diagram: &flexuml_domain::Diagram, a: &str, b: &str) -> bool {
    let ancestor = |child: &str, parent: &str| {
        let mut cursor = diagram.element(child).and_then(|el| el.parent.clone());
        let mut steps = 0;
        while let Some(id) = cursor {
            if id == parent {
                return true;
            }
            steps += 1;
            if steps > diagram.elements.len() {
                break;
            }
            cursor = diagram.element(&id).and_then(|el| el.parent.clone());
        }
        false
    };
    ancestor(a, b) || ancestor(b, a)
}

fn graph_shape(shape: Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Plain | Shape::Box | Shape::Subroutine | Shape::Asymmetric => return None,
        Shape::Round => "rounded",
        Shape::Stadium => "pill",
        Shape::Cylinder => "database",
        Shape::Circle | Shape::DoubleCircle => "circle",
        Shape::Diamond => "diamond",
        Shape::Hexagon => "hexagon",
        Shape::Parallelogram | Shape::Trapezoid => "parallelogram",
    })
}

/// Chooses the activity element kind and display name for a node.
fn activity_kind(node: &Node, incoming: usize, outgoing: usize) -> (String, String) {
    let kind = match node.shape {
        Shape::Diamond => "decision_node",
        Shape::DoubleCircle => "final_node",
        Shape::Circle if incoming == 0 => "initial_node",
        Shape::Circle if outgoing == 0 => "final_node",
        Shape::Plain if ACTIVITY_IDS.contains(&node.key.as_str()) => node.key.as_str(),
        _ => "action",
    };
    // Pseudo-nodes whose label is only their identifier keep an empty name.
    let unnamed = matches!(
        kind,
        "initial_node"
            | "final_node"
            | "flow_final_node"
            | "merge_node"
            | "fork_node"
            | "join_node"
    );
    if unnamed && node.label == node.key {
        return (kind.to_owned(), String::new());
    }
    (kind.to_owned(), node.label.clone())
}
