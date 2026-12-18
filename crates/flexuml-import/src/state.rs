//! `stateDiagram` / `stateDiagram-v2` sources. `[*]` becomes an initial pseudo
//! state when it starts a transition and a final state when it ends one (one
//! pair per scope, as Mermaid defines them). Composite states become
//! `composite_state` elements, `--` separates concurrent regions, and
//! `<<choice>>`, `<<fork>>` and `<<join>>` select the pseudo-state kinds.

use std::collections::BTreeMap;

use flexuml_domain::{DiagramKind, Element, ElementKind, Relationship};

use crate::common::{
    clean_text, find_unquoted, first_word, split_unquoted, strip_class_shorthand, unquote, Failure,
    Ids, Line, Outcome, Parse,
};

/// A multi-line note being collected until `end note`.
struct PendingNote {
    targets: Vec<String>,
    lines: Vec<String>,
    line: usize,
}

#[derive(Clone)]
struct Scope {
    /// Element id of the composite state or concurrent region.
    id: String,
    region: bool,
}

struct State {
    ids: Ids,
    outcome: Outcome,
    states: BTreeMap<String, String>,
    /// Scope (`""` for the root) -> shared initial pseudo-state id.
    pseudo: BTreeMap<(String, bool), String>,
    scopes: Vec<Scope>,
    in_note: Option<PendingNote>,
}

pub(crate) fn parse(lines: &[Line]) -> Parse<Outcome> {
    let mut state = State {
        ids: Ids::default(),
        outcome: Outcome::new(DiagramKind::StateMachine),
        states: BTreeMap::new(),
        pseudo: BTreeMap::new(),
        scopes: Vec::new(),
        in_note: None,
    };
    for line in &lines[1..] {
        state.statement(line)?;
    }
    if let Some(scope) = state.scopes.last() {
        let _ = scope;
        let line = lines.last().map(|line| line.no).unwrap_or(1);
        return Err(Failure::new(
            line,
            "composite state is never closed with `}`",
        ));
    }
    if state.in_note.is_some() {
        let line = state.in_note.as_ref().map_or(1, |pending| pending.line);
        return Err(Failure::new(
            line,
            "multi-line note is never closed with `end note`",
        ));
    }
    state.finish_kinds();
    Ok(state.outcome)
}

impl State {
    fn statement(&mut self, line: &Line) -> Parse<()> {
        let no = line.no;
        let text = line.text.trim().trim_end_matches(';').trim();
        if text.is_empty() {
            return Ok(());
        }
        if let Some(pending) = self.in_note.as_mut() {
            if text == "end note" {
                if let Some(done) = self.in_note.take() {
                    self.finish_note(done);
                }
            } else {
                pending.lines.push(text.to_owned());
            }
            return Ok(());
        }
        let stripped = strip_class_shorthand(text);
        let text = stripped.trim();
        if text == "}" {
            return self.close_scope(no);
        }
        if text == "--" {
            return self.concurrent_region(no);
        }
        let (word, rest) = first_word(text);
        match word {
            "stateDiagram" | "stateDiagram-v2" | "direction" | "hide" | "scale" => {}
            "title" => self.outcome.title = Some(clean_text(rest)),
            "state" => self.state_statement(rest, no)?,
            "note" => self.note(rest, no)?,
            "classDef" | "class" | "style" | "click" => {
                self.outcome
                    .warn(no, format!("`{word}` is not supported and was ignored"));
            }
            _ => {
                if text.contains("-->") || text.contains("..>") {
                    self.transition(text, no)?;
                } else if let Some(colon) = find_unquoted(text, ':') {
                    let key = unquote(&text[..colon]);
                    let description = clean_text(&text[colon + 1..]);
                    if key.is_empty() || description.is_empty() {
                        return Err(Failure::new(
                            no,
                            format!("unsupported state statement `{text}`"),
                        ));
                    }
                    let id = self.ensure_state(&key, None, "state");
                    if let Some(element) = self.outcome.diagram.element_mut(&id) {
                        element.attributes.push(description);
                    }
                } else {
                    let key = unquote(text);
                    self.ensure_state(&key, None, "state");
                }
            }
        }
        Ok(())
    }

    fn scope_parent(&self) -> Option<String> {
        self.scopes.last().map(|scope| scope.id.clone())
    }

    fn scope_key(&self) -> String {
        self.scope_parent().unwrap_or_default()
    }

    /// Returns the element id for a state, creating it in the current scope.
    fn ensure_state(&mut self, key: &str, label: Option<String>, kind: &str) -> String {
        if let Some(id) = self.states.get(key) {
            let id = id.clone();
            if let Some(element) = self.outcome.diagram.element_mut(&id) {
                if let Some(label) = label {
                    element.name = label;
                }
                // `state x <<fork>>` may come after the first transition.
                if kind != "state" && element.kind == ElementKind::from("state") {
                    element.kind = ElementKind::from(kind);
                }
            }
            return id;
        }
        let id = self.ids.element(key);
        self.states.insert(key.to_owned(), id.clone());
        let name = label.unwrap_or_else(|| key.to_owned());
        let mut element = Element::with_catalog_size(id.clone(), kind, name, 0.0, 0.0);
        element.parent = self.scope_parent();
        self.outcome.diagram.push_element(element);
        id
    }

    fn state_statement(&mut self, rest: &str, no: usize) -> Parse<()> {
        let opens = rest.trim_end().ends_with('{');
        let body = if opens {
            rest.trim_end().trim_end_matches('{').trim()
        } else {
            rest.trim()
        };
        let (key, label, annotation) = if let Some(index) = body.find("<<") {
            let annotation = body[index + 2..].trim_end_matches(">>").trim().to_owned();
            (unquote(&body[..index]), None, Some(annotation))
        } else if let Some(quoted) = body.strip_prefix('"') {
            match quoted.find('"') {
                Some(end) => {
                    let label = unquote(&body[..end + 2]);
                    let after = body[end + 2..].trim();
                    let key = after
                        .strip_prefix("as ")
                        .map(unquote)
                        .ok_or_else(|| Failure::new(no, "quoted state name needs `as <id>`"))?;
                    (key, Some(label), None)
                }
                None => return Err(Failure::new(no, "unterminated quoted state name")),
            }
        } else {
            (unquote(body), None, None)
        };
        if key.is_empty() {
            return Err(Failure::new(no, "state statement without a name"));
        }
        let kind = match annotation.as_deref() {
            None => "state",
            Some("choice") => "choice_pseudo",
            Some("fork") => "fork_bar",
            Some("join") => "join_bar",
            Some(other) => {
                self.outcome
                    .warn(no, format!("state annotation `<<{other}>>` is not supported; a plain state was created"));
                "state"
            }
        };
        let id = self.ensure_state(&key, label, kind);
        if opens {
            self.scopes.push(Scope { id, region: false });
        }
        Ok(())
    }

    fn close_scope(&mut self, no: usize) -> Parse<()> {
        match self.scopes.pop() {
            None => Err(Failure::new(no, "`}` without an open composite state")),
            Some(scope) if scope.region => {
                // A region always belongs to a composite: close that too.
                if self.scopes.pop().is_none() {
                    return Err(Failure::new(no, "`}` without an open composite state"));
                }
                Ok(())
            }
            Some(_) => Ok(()),
        }
    }

    /// `--` inside a composite state starts a new concurrent region. The first
    /// separator moves the content declared so far into the first region.
    fn concurrent_region(&mut self, no: usize) -> Parse<()> {
        let Some(top) = self.scopes.last().cloned() else {
            return Err(Failure::new(
                no,
                "`--` is only valid inside a composite state",
            ));
        };
        let composite = if top.region {
            // Close the current region; the next one belongs to the same composite.
            self.scopes.pop();
            match self.scopes.last() {
                Some(scope) => scope.id.clone(),
                None => return Err(Failure::new(no, "`--` outside of a composite state")),
            }
        } else {
            let first = self.new_region(&top.id);
            for element in &mut self.outcome.diagram.elements {
                if element.parent.as_deref() == Some(top.id.as_str()) && element.id != first {
                    element.parent = Some(first.clone());
                }
            }
            top.id.clone()
        };
        let region = self.new_region(&composite);
        self.scopes.push(Scope {
            id: region,
            region: true,
        });
        Ok(())
    }

    fn new_region(&mut self, composite: &str) -> String {
        let id = self.ids.fresh("region");
        let mut element =
            Element::with_catalog_size(id.clone(), "state_region", "Region", 0.0, 0.0);
        element.parent = Some(composite.to_owned());
        self.outcome.diagram.push_element(element);
        id
    }

    fn note(&mut self, rest: &str, no: usize) -> Parse<()> {
        let rest = rest.trim();
        let (head, text) = match find_unquoted(rest, ':') {
            Some(colon) => (rest[..colon].trim(), Some(clean_text(&rest[colon + 1..]))),
            None => (rest, None),
        };
        let target = ["right of ", "left of ", "over ", "for "]
            .iter()
            .find_map(|prefix| head.strip_prefix(prefix))
            .unwrap_or(head);
        let targets: Vec<String> = split_unquoted(target, ',')
            .iter()
            .map(|name| unquote(name))
            .filter(|name| !name.is_empty())
            .collect();
        match text {
            Some(text) => {
                if text.is_empty() {
                    return Err(Failure::new(no, "note with empty text"));
                }
                self.add_note(&targets, text);
            }
            None => {
                self.in_note = Some(PendingNote {
                    targets,
                    lines: Vec::new(),
                    line: no,
                });
            }
        }
        Ok(())
    }

    fn finish_note(&mut self, pending: PendingNote) {
        let text = clean_text(&pending.lines.join(" "));
        if text.is_empty() {
            self.outcome.warn(pending.line, "empty note was ignored");
            return;
        }
        self.add_note(&pending.targets, text);
    }

    /// Adds a note element; a dependency to each target keeps it attached
    /// (the catalog has no dedicated note link).
    fn add_note(&mut self, targets: &[String], text: String) {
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
        for target in targets {
            let state = self.ensure_state(target, None, "state");
            let rel = self.ids.fresh("rel");
            self.outcome.diagram.push_relationship(Relationship::new(
                rel,
                "dependency",
                id.clone(),
                state,
            ));
        }
    }

    fn transition(&mut self, text: &str, no: usize) -> Parse<()> {
        let (head, label) = match find_unquoted(text, ':') {
            Some(index) => (&text[..index], Some(clean_text(&text[index + 1..]))),
            None => (text, None),
        };
        let tokens: Vec<&str> = head.split_whitespace().collect();
        let [from, arrow, to] = tokens[..] else {
            return Err(Failure::new(
                no,
                format!("unsupported state transition `{text}`"),
            ));
        };
        let kind = match arrow {
            "-->" => "transition",
            "..>" => "dependency",
            _ => {
                return Err(Failure::new(
                    no,
                    format!("unsupported state arrow `{arrow}`"),
                ))
            }
        };
        let from_id = self.endpoint(from, false, no)?;
        let to_id = self.endpoint(to, true, no)?;
        let id = self.ids.fresh("rel");
        let mut relationship = Relationship::new(id, kind, from_id, to_id);
        if let Some(label) = label.filter(|label| !label.is_empty()) {
            relationship = relationship.with_label(label);
        }
        self.outcome.diagram.push_relationship(relationship);
        Ok(())
    }

    /// Resolves one transition end; `[*]` maps to the scope's pseudo state.
    fn endpoint(&mut self, token: &str, is_end: bool, no: usize) -> Parse<String> {
        if token == "[*]" {
            // One start per scope (Mermaid semantics); every `X --> [*]` gets
            // its own final state, which is how FlexUML models them.
            let scope = self.scope_key();
            let key = (scope.clone(), false);
            if !is_end {
                if let Some(id) = self.pseudo.get(&key) {
                    return Ok(id.clone());
                }
            }
            let kind = if is_end {
                "final_state"
            } else {
                "initial_pseudo"
            };
            let id = if is_end {
                self.ids.fresh("end")
            } else {
                self.ids.element(&format!("start_{scope}"))
            };
            let mut element = Element::with_catalog_size(id.clone(), kind, "", 0.0, 0.0);
            element.parent = self.scope_parent();
            self.outcome.diagram.push_element(element);
            if !is_end {
                self.pseudo.insert(key, id.clone());
            }
            return Ok(id);
        }
        if token.starts_with('[') || token.is_empty() {
            return Err(Failure::new(
                no,
                format!("unsupported state reference `{token}`"),
            ));
        }
        Ok(self.ensure_state(&unquote(token), None, "state"))
    }

    /// Composite states are the states that contain other elements.
    fn finish_kinds(&mut self) {
        let parents: Vec<String> = self
            .outcome
            .diagram
            .elements
            .iter()
            .filter_map(|element| element.parent.clone())
            .collect();
        for element in &mut self.outcome.diagram.elements {
            if element.kind == ElementKind::from("state") && parents.contains(&element.id) {
                element.kind = ElementKind::from("composite_state");
            }
        }
    }
}
