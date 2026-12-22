//! `classDiagram` sources. Classes keep their members verbatim (visibility
//! prefix included), annotations select the element kind, and relationship
//! arrows map to the FlexUML relationship kinds. Relationships written in
//! reverse (`<|--`, `<|..`, `*--` on the right, ...) are normalised so that the
//! source is the element on the UML side of the arrow.

use std::collections::BTreeMap;

use flexuml_domain::{DiagramKind, Element, ElementKind, Relationship};

use crate::common::{
    clean_text, decode_entities, find_unquoted, first_word, statement_body, unquote, Failure, Ids,
    Line, Outcome, Parse,
};

/// Arrow token, relationship kind and whether the endpoints are reversed.
const ARROWS: &[(&str, &str, bool)] = &[
    ("<|--", "generalization", true),
    ("--|>", "generalization", false),
    ("<|..", "realization", true),
    ("..|>", "realization", false),
    ("*--", "composition", false),
    ("--*", "composition", true),
    ("o--", "aggregation", false),
    ("--o", "aggregation", true),
    ("-->", "directed_association", false),
    ("<--", "directed_association", true),
    ("--", "association", false),
    ("..>", "dependency", false),
    ("<..", "dependency", true),
    ("..", "dependency", false),
];

enum Block {
    Class {
        id: String,
    },
    /// `namespace` bodies: a package holding the classes declared inside.
    Namespace {
        line: usize,
        id: String,
    },
}

struct Class {
    ids: Ids,
    outcome: Outcome,
    classes: BTreeMap<String, String>,
    packages: BTreeMap<String, String>,
    blocks: Vec<Block>,
}

pub(crate) fn parse(lines: &[Line]) -> Parse<Outcome> {
    let mut state = Class {
        ids: Ids::default(),
        outcome: Outcome::new(DiagramKind::Class),
        classes: BTreeMap::new(),
        packages: BTreeMap::new(),
        blocks: Vec::new(),
    };
    for line in &lines[1..] {
        state.statement(line)?;
    }
    if let Some(block) = state.blocks.last() {
        let line = match block {
            Block::Namespace { line, .. } => *line,
            Block::Class { .. } => lines.last().map(|line| line.no).unwrap_or(1),
        };
        return Err(Failure::new(line, "block is never closed with `}`"));
    }
    let mut outcome = state.outcome;
    let objects_only = !outcome.diagram.elements.is_empty()
        && outcome
            .diagram
            .elements
            .iter()
            .all(|element| element.kind.as_str() == "object");
    if objects_only {
        outcome.diagram.kind = DiagramKind::Object;
    }
    Ok(outcome)
}

impl Class {
    fn statement(&mut self, line: &Line) -> Parse<()> {
        let no = line.no;
        let text = statement_body(&line.text);
        if text.is_empty() {
            return Ok(());
        }
        if let (Some(Block::Namespace { .. }), "}") = (self.blocks.last(), text) {
            self.blocks.pop();
            return Ok(());
        }
        if let Some(Block::Class { id }) = self.blocks.last() {
            let id = id.clone();
            if text == "}" {
                self.blocks.pop();
            } else if let Some(annotation) = annotation_of(text) {
                self.annotate(&id, annotation);
            } else {
                self.member(&id, text);
            }
            return Ok(());
        }

        let (word, rest) = first_word(text);
        match word {
            "classDiagram" | "direction" | "style" | "classDef" | "cssClass" | "click" | "link" => {
                if word != "classDiagram" && word != "direction" {
                    self.outcome
                        .warn(no, format!("`{word}` is not supported and was ignored"));
                }
            }
            "title" => self.outcome.title = Some(clean_text(rest)),
            "namespace" => {
                if !rest.trim_end().ends_with('{') {
                    return Err(Failure::new(no, "namespace without `{`"));
                }
                let id = self.ensure_package(rest.trim_end().trim_end_matches('{').trim());
                self.blocks.push(Block::Namespace { line: no, id });
            }
            "class" => self.class_statement(rest, no)?,
            "note" => self.note(rest, no)?,
            _ => {
                if let Some(after) = text.strip_prefix("<<") {
                    let Some((annotation, name)) = after.split_once(">>") else {
                        return Err(Failure::new(
                            no,
                            format!("unsupported class statement `{text}`"),
                        ));
                    };
                    let name = unquote(name);
                    if name.is_empty() {
                        return Err(Failure::new(no, "annotation without a class name"));
                    }
                    let id = self.ensure_class(&name);
                    self.annotate(&id, annotation.trim());
                } else if text.contains("--") || text.contains("..") {
                    self.relation(text, no)?;
                } else if let Some(colon) = find_unquoted(text, ':') {
                    let name = unquote(&text[..colon]);
                    let member = text[colon + 1..].trim().to_owned();
                    if name.is_empty() || member.is_empty() {
                        return Err(Failure::new(
                            no,
                            format!("unsupported class statement `{text}`"),
                        ));
                    }
                    let id = self.ensure_class(&name);
                    self.member(&id, &member);
                } else {
                    return Err(Failure::new(
                        no,
                        format!("unsupported class statement `{text}`"),
                    ));
                }
            }
        }
        Ok(())
    }

    fn class_statement(&mut self, rest: &str, no: usize) -> Parse<()> {
        let opens = rest.trim_end().ends_with('{');
        let body = if opens {
            rest.trim_end().trim_end_matches('{').trim()
        } else {
            rest.trim()
        };
        let (name_part, label) = match body.find('[') {
            Some(index) if body.ends_with(']') => (
                body[..index].trim(),
                Some(unquote(&body[index + 1..body.len() - 1])),
            ),
            _ => (body, None),
        };
        let name = unquote(name_part.split(":::").next().unwrap_or(""));
        if name.is_empty() {
            return Err(Failure::new(no, "class statement without a name"));
        }
        let id = self.ensure_class(&name);
        if let Some(Block::Namespace { id: package, .. }) = self.blocks.last() {
            if *package != id {
                let package = package.clone();
                if let Some(element) = self.outcome.diagram.element_mut(&id) {
                    element.parent = Some(package);
                }
            }
        }
        if let Some(label) = label.filter(|label| !label.is_empty()) {
            if let Some(element) = self.outcome.diagram.element_mut(&id) {
                element.name = label;
            }
        }
        if opens {
            self.blocks.push(Block::Class { id });
        }
        Ok(())
    }

    fn note(&mut self, rest: &str, no: usize) -> Parse<()> {
        let (target, text) = match rest.strip_prefix("for ") {
            Some(after) => {
                let after = after.trim();
                let (name, text) = match after.strip_prefix('"') {
                    Some(quoted) => match quoted.split_once('"') {
                        Some((name, text)) => (name, text),
                        None => (after, ""),
                    },
                    None => after.split_once(' ').unwrap_or((after, "")),
                };
                (Some(clean_text(name)), text)
            }
            None => (None, rest),
        };
        let text = unquote(text);
        if text.is_empty() {
            return Err(Failure::new(no, "note without text"));
        }
        let id = self.ids.fresh("note");
        self.outcome
            .diagram
            .push_element(Element::with_catalog_size(
                id.clone(),
                "note",
                text,
                0.0,
                0.0,
            ));
        if let Some(name) = target.filter(|name| !name.is_empty()) {
            // The catalog has no note-attachment kind: a dependency from the
            // note to its class keeps the note next to what it describes.
            let class = self.ensure_class(&name);
            let rel = self.ids.fresh("rel");
            self.outcome
                .diagram
                .push_relationship(Relationship::new(rel, "dependency", id, class));
        }
        Ok(())
    }

    /// The package of a `namespace`. The exporter adds `_ns` when a class (or
    /// the `«package»` class standing for the same package) has the name.
    fn ensure_package(&mut self, namespace: &str) -> String {
        let name = unquote(namespace);
        let name = name.strip_suffix("_ns").unwrap_or(&name).to_owned();
        if let Some(id) = self.packages.get(&name) {
            return id.clone();
        }
        // A package that is also declared as a `«package»` class is the same element.
        let declared = self.classes.get(&name).cloned().filter(|id| {
            self.outcome
                .diagram
                .element(id)
                .is_some_and(|e| e.kind.as_str() == "package")
        });
        if let Some(id) = declared {
            self.packages.insert(name, id.clone());
            return id;
        }
        let id = self.ids.element(&name);
        self.packages.insert(name.clone(), id.clone());
        self.outcome
            .diagram
            .push_element(Element::with_catalog_size(
                id.clone(),
                "package",
                name,
                0.0,
                0.0,
            ));
        id
    }

    /// Returns the id of a class, creating it on first use.
    fn ensure_class(&mut self, name: &str) -> String {
        // `Shape~T~` and `Shape` are the same class; generics stay in the name.
        let key = name.split('~').next().unwrap_or(name).trim();
        let key = if key.is_empty() { name } else { key };
        if let Some(id) = self.classes.get(key) {
            let id = id.clone();
            if name != key {
                if let Some(element) = self.outcome.diagram.element_mut(&id) {
                    if element.name == key {
                        element.name = name.to_owned();
                    }
                }
            }
            return id;
        }
        let id = self.ids.element(key);
        self.classes.insert(key.to_owned(), id.clone());
        self.outcome
            .diagram
            .push_element(Element::with_catalog_size(
                id.clone(),
                "class",
                name.to_owned(),
                0.0,
                0.0,
            ));
        id
    }

    fn annotate(&mut self, id: &str, annotation: &str) {
        let kind = match annotation {
            "interface" => Some("interface"),
            "abstract" => Some("abstract_class"),
            "enumeration" => Some("enum"),
            "object" => Some("object"),
            "package" => Some("package"),
            _ => None,
        };
        if let Some(element) = self.outcome.diagram.element_mut(id) {
            match kind {
                Some(kind) => element.kind = ElementKind::from(kind),
                None => element.stereotype = Some(decode_entities(annotation)),
            }
        }
    }

    fn member(&mut self, id: &str, text: &str) {
        if let Some(element) = self.outcome.diagram.element_mut(id) {
            if text.contains('(') {
                element
                    .methods
                    .push(decode_entities(&method_text(&generics(text))));
            } else {
                element.attributes.push(decode_entities(&generics(text)));
            }
        }
    }

    fn relation(&mut self, text: &str, no: usize) -> Parse<()> {
        let (head, label) = match find_unquoted(text, ':') {
            Some(index) => (&text[..index], Some(clean_text(&text[index + 1..]))),
            None => (text, None),
        };
        let tokens: Vec<&str> = head.split_whitespace().collect();
        let Some(position) = tokens
            .iter()
            .position(|token| ARROWS.iter().any(|(arrow, _, _)| token == arrow))
        else {
            return Err(Failure::new(
                no,
                format!("unsupported class relation `{text}`"),
            ));
        };
        let (arrow, kind, reversed) = ARROWS
            .iter()
            .find(|(arrow, _, _)| tokens[position] == *arrow)
            .copied()
            .unwrap_or(("", "association", false));
        let _ = arrow;
        let (left, right) = (&tokens[..position], &tokens[position + 1..]);
        let (left_name, left_mult) = endpoint(left, false, no)?;
        let (right_name, right_mult) = endpoint(right, true, no)?;

        let left_id = self.ensure_class(&left_name);
        let right_id = self.ensure_class(&right_name);
        let (from, to, source_mult, target_mult) = if reversed {
            (right_id, left_id, right_mult, left_mult)
        } else {
            (left_id, right_id, left_mult, right_mult)
        };
        let id = self.ids.fresh("rel");
        let mut relationship = Relationship::new(id, kind, from, to);
        if let Some(mult) = source_mult {
            relationship = relationship.with_source_multiplicity(mult);
        }
        if let Some(mult) = target_mult {
            relationship = relationship.with_target_multiplicity(mult);
        }
        if let Some(label) = label.filter(|label| !label.is_empty()) {
            relationship = relationship.with_label(label);
        }
        self.outcome.diagram.push_relationship(relationship);
        Ok(())
    }
}

/// Reads one side of a relation: `Name`, `Name "1"` (left) or `"1" Name` (right).
fn endpoint(tokens: &[&str], right_side: bool, no: usize) -> Parse<(String, Option<String>)> {
    let quoted = |token: &str| token.starts_with('"') && token.ends_with('"') && token.len() >= 2;
    let (name, mult) = match (tokens.len(), right_side) {
        (1, _) => (tokens[0], None),
        (2, false) if quoted(tokens[1]) => (tokens[0], Some(tokens[1])),
        (2, true) if quoted(tokens[0]) => (tokens[1], Some(tokens[0])),
        _ => return Err(Failure::new(no, "malformed class relation endpoint")),
    };
    let name = unquote(name);
    if name.is_empty() {
        return Err(Failure::new(no, "class relation without a class name"));
    }
    Ok((name, mult.map(unquote).filter(|mult| !mult.is_empty())))
}

fn annotation_of(text: &str) -> Option<&str> {
    let inner = text.strip_prefix("<<")?.strip_suffix(">>")?;
    Some(inner.trim())
}

/// Mermaid writes `List~Order~` for `List<Order>`. A leading `~` is the package
/// visibility and stays. Text with unpaired marks is kept as it is.
fn generics(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let part_of_name = |ch: Option<&char>| ch.is_some_and(|ch| ch.is_alphanumeric() || *ch == '_');
    let mut depth = 0usize;
    let mut out = String::with_capacity(text.len());
    for (index, &ch) in chars.iter().enumerate() {
        if ch != '~' || index == 0 {
            out.push(ch);
        } else if part_of_name(chars.get(index - 1)) && part_of_name(chars.get(index + 1)) {
            depth += 1;
            out.push('<');
        } else if depth > 0 {
            depth -= 1;
            out.push('>');
        } else {
            return text.to_owned();
        }
    }
    if depth == 0 {
        out
    } else {
        text.to_owned()
    }
}

/// Mermaid writes the return type after a space, `pay() bool` for `pay(): bool`.
fn method_text(text: &str) -> String {
    let Some(end) = text.rfind(')') else {
        return text.to_owned();
    };
    let (head, tail) = text.split_at(end + 1);
    let result = tail.trim();
    if tail.starts_with(' ') && result.starts_with(|ch: char| ch.is_alphanumeric() || ch == '_') {
        format!("{head}: {result}")
    } else {
        text.to_owned()
    }
}
