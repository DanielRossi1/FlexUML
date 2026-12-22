//! `sequenceDiagram` sources: participants and actors become lifelines,
//! messages become message relationships, `alt`/`loop`/`par`/... blocks become
//! nested fragments (branches are recorded as in the Markdown conventions) and
//! notes become note elements.

use std::collections::BTreeMap;

use flexuml_domain::{DiagramKind, Element, Relationship};

use crate::common::{
    clean_text, find_unquoted, first_word, statement_body, unquote, Failure, Ids, Line, Outcome,
    Parse,
};

enum Frame {
    Fragment {
        id: String,
        branch: usize,
        line: usize,
    },
    /// `rect`, `box` and similar blocks that are skipped but must still close.
    Skip { line: usize },
}

/// Arrow tokens, longest first so that the leftmost, longest match wins.
const ARROWS: &[&str] = &["-->>", "-->", "->>", "->", "--)", "-)", "--x", "-x"];

/// (known sender, receiver free of arrows, leftmost, longest).
type ArrowRank = (bool, bool, std::cmp::Reverse<usize>, usize);

const FRAGMENT_KEYWORDS: &[&str] = &[
    "alt", "opt", "loop", "par", "critical", "break", "neg", "ignore", "consider", "assert",
];

const BRANCH_KEYWORDS: &[&str] = &["else", "and", "option"];

const SKIPPED_KEYWORDS: &[&str] = &[
    "autonumber",
    "link",
    "links",
    "properties",
    "details",
    "create",
    "destroy",
];

struct Sequence {
    outcome: Outcome,
    ids: Ids,
    lifelines: BTreeMap<String, String>,
    frames: Vec<Frame>,
    pending_activate: Option<String>,
    last_message: Option<usize>,
}

pub(crate) fn parse(lines: &[Line]) -> Parse<Outcome> {
    let mut state = Sequence {
        outcome: Outcome::new(DiagramKind::Sequence),
        ids: Ids::default(),
        lifelines: BTreeMap::new(),
        frames: Vec::new(),
        pending_activate: None,
        last_message: None,
    };
    for line in &lines[1..] {
        state.statement(line)?;
    }
    if let Some(frame) = state.frames.last() {
        let line = match frame {
            Frame::Fragment { line, .. } | Frame::Skip { line } => *line,
        };
        return Err(Failure::new(line, "block is never closed with `end`"));
    }
    Ok(state.outcome)
}

impl Sequence {
    fn out(&mut self) -> &mut Outcome {
        &mut self.outcome
    }

    fn statement(&mut self, line: &Line) -> Parse<()> {
        let no = line.no;
        let text = statement_body(&line.text);
        if text.is_empty() {
            return Ok(());
        }
        let (word, rest) = first_word(text);
        let lowered = word.to_ascii_lowercase();
        if word == "title" {
            self.out().title = Some(clean_text(rest));
        } else if word == "participant" || word == "actor" {
            self.declare(rest, word == "actor", no);
        } else if word == "activate" {
            let id = self.lifeline(&unquote(rest));
            self.activate(id);
        } else if word == "deactivate" {
            let id = self.lifeline(&unquote(rest));
            if let Some(index) = self.last_message {
                if let Some(relationship) = self.out().diagram.relationships.get_mut(index) {
                    relationship.props.insert("deactivate".to_owned(), id);
                }
            } else {
                self.out()
                    .warn(no, "`deactivate` without a preceding message was ignored");
            }
        } else if lowered == "note" {
            self.note(rest, no)?;
        } else if FRAGMENT_KEYWORDS.contains(&word) {
            self.open_fragment(word, rest, no);
        } else if BRANCH_KEYWORDS.contains(&word) {
            self.branch(word, rest, no)?;
        } else if word == "end" {
            if self.frames.pop().is_none() {
                return Err(Failure::new(no, "`end` without an open block"));
            }
        } else if word == "rect" || word == "box" {
            self.frames.push(Frame::Skip { line: no });
            self.out().warn(
                no,
                format!("`{word}` grouping is not imported; its content is kept"),
            );
        } else if SKIPPED_KEYWORDS.contains(&word) {
            self.out()
                .warn(no, format!("`{word}` is not supported and was ignored"));
        } else {
            self.message(text, no)?;
        }
        Ok(())
    }

    /// `activate X`: the bar starts at the message just written when that
    /// message ends on X (the same as the `+` shorthand); otherwise at the next one.
    fn activate(&mut self, id: String) {
        if let Some(index) = self.last_message {
            if let Some(last) = self.out().diagram.relationships.get_mut(index) {
                if last.to == id {
                    if !last.props.contains_key("activate") {
                        last.props.insert("activate".to_owned(), id);
                    }
                    return;
                }
            }
        }
        self.pending_activate = Some(id);
    }

    /// Finds the arrow that separates sender and receiver. Candidates are
    /// ranked: the sender is a known participant, the receiver holds no further
    /// arrow, then leftmost, then longest. This keeps `X-xray->>DB` whole.
    fn find_arrow(&self, head: &str) -> Option<(usize, &'static str)> {
        let mut best: Option<(ArrowRank, usize, &'static str)> = None;
        for arrow in ARROWS {
            for (position, _) in head.match_indices(arrow) {
                let left = unquote(&head[..position]);
                let right = head[position + arrow.len()..]
                    .trim()
                    .trim_start_matches(['+', '-'])
                    .trim();
                if left.is_empty() || right.is_empty() {
                    continue;
                }
                let rank = (
                    self.lifelines.contains_key(&left),
                    !ARROWS.iter().any(|other| right.contains(other)),
                    std::cmp::Reverse(position),
                    arrow.len(),
                );
                if best.as_ref().is_none_or(|(current, _, _)| rank > *current) {
                    best = Some((rank, position, arrow));
                }
            }
        }
        best.map(|(_, position, arrow)| (position, arrow))
    }

    fn declare(&mut self, rest: &str, actor: bool, no: usize) {
        let (key_part, display) = match rest.find(" as ") {
            Some(index) => (&rest[..index], rest[index + 4..].trim()),
            None => (rest, rest),
        };
        let key = unquote(key_part);
        if key.is_empty() || self.lifelines.contains_key(&key) {
            self.out()
                .warn(no, "duplicate or empty participant was ignored");
            return;
        }
        let mut kind = if actor { "actor_lifeline" } else { "lifeline" };
        let mut name = unquote(display);
        for (marker, stereotype_kind) in [
            ("«boundary»", "boundary_lifeline"),
            ("«control»", "control_lifeline"),
            ("«entity»", "entity_lifeline"),
        ] {
            if let Some(stripped) = name.strip_prefix(marker) {
                kind = stereotype_kind;
                name = stripped.trim().to_owned();
            }
        }
        if name.is_empty() {
            name = key.clone();
        }
        let id = self.ids.element(&key);
        self.lifelines.insert(key, id.clone());
        self.out()
            .diagram
            .push_element(Element::with_catalog_size(id, kind, name, 0.0, 0.0));
    }

    /// Returns the lifeline id for a participant, creating it when the source
    /// uses a participant that was never declared (as Mermaid does).
    fn lifeline(&mut self, key: &str) -> String {
        if let Some(id) = self.lifelines.get(key) {
            return id.clone();
        }
        let id = self.ids.element(key);
        self.lifelines.insert(key.to_owned(), id.clone());
        self.out().diagram.push_element(Element::with_catalog_size(
            id.clone(),
            "lifeline",
            key.to_owned(),
            0.0,
            0.0,
        ));
        id
    }

    fn note(&mut self, rest: &str, no: usize) -> Parse<()> {
        let Some(colon) = find_unquoted(rest, ':') else {
            return Err(Failure::new(no, "note without `: text`"));
        };
        let text = clean_text(&rest[colon + 1..]);
        if text.is_empty() {
            return Err(Failure::new(no, "note with empty text"));
        }
        let head = rest[..colon].trim();
        let placement = ["right of", "left of", "over"].into_iter().find(|prefix| {
            head.strip_prefix(prefix)
                .is_some_and(|r| r.starts_with(' '))
        });
        let anchors: Vec<String> = match placement {
            Some(prefix) => head[prefix.len()..]
                .split(',')
                .map(unquote)
                .filter(|name| !name.is_empty())
                .map(|name| self.lifeline(&name))
                .collect(),
            None => Vec::new(),
        };
        let id = self.ids.fresh("note");
        let mut element = Element::with_catalog_size(id, "note", text, 0.0, 0.0);
        if let Some(placement) = placement.filter(|_| !anchors.is_empty()) {
            // Sequence diagrams have no note link; the anchor is kept as data.
            element
                .props
                .insert("placement".to_owned(), placement.to_owned());
            element.props.insert("anchor".to_owned(), anchors.join(","));
        }
        self.out().diagram.push_element(element);
        Ok(())
    }

    fn open_fragment(&mut self, keyword: &str, rest: &str, no: usize) {
        let guard = clean_text(rest);
        let id = self.ids.fresh("fragment");
        let parent = self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Fragment { id, .. } => Some(id.clone()),
            Frame::Skip { .. } => None,
        });
        let name = if guard.is_empty() {
            keyword.to_owned()
        } else {
            guard.clone()
        };
        let mut element = Element::with_catalog_size(id.clone(), "fragment", name, 0.0, 0.0);
        element.attributes = vec![guard];
        element
            .props
            .insert("operator".to_owned(), keyword.to_owned());
        element.parent = parent;
        self.out().diagram.push_element(element);
        self.frames.push(Frame::Fragment {
            id,
            branch: 0,
            line: no,
        });
    }

    fn branch(&mut self, keyword: &str, rest: &str, no: usize) -> Parse<()> {
        let fragment_id = match self.frames.last() {
            Some(Frame::Fragment { id, .. }) => id.clone(),
            _ => {
                return Err(Failure::new(
                    no,
                    format!("`{keyword}` outside of an alt, par or critical block"),
                ))
            }
        };
        let guard = clean_text(rest);
        let position = match self.out().diagram.element_mut(&fragment_id) {
            Some(element) => {
                element.attributes.push(guard);
                element.attributes.len() - 1
            }
            None => 0,
        };
        if let Some(Frame::Fragment { branch, .. }) = self.frames.last_mut() {
            *branch = position;
        }
        Ok(())
    }

    fn message(&mut self, text: &str, no: usize) -> Parse<()> {
        let (head, label) = match find_unquoted(text, ':') {
            Some(index) => (&text[..index], Some(text[index + 1..].trim())),
            None => (text, None),
        };
        let Some((position, arrow)) = self.find_arrow(head) else {
            return Err(Failure::new(
                no,
                format!("unsupported sequence statement `{text}`"),
            ));
        };
        let from_key = unquote(&head[..position]);
        let mut to_key = head[position + arrow.len()..].trim().to_owned();
        if from_key.is_empty() || to_key.is_empty() {
            return Err(Failure::new(
                no,
                format!("message `{text}` needs a sender and a receiver"),
            ));
        }
        let activate = to_key.starts_with('+');
        if activate {
            to_key = to_key[1..].trim().to_owned();
        }
        let deactivate_sender = to_key.starts_with('-');
        if deactivate_sender {
            to_key = to_key[1..].trim().to_owned();
        }
        let from = self.lifeline(&from_key);
        let to = self.lifeline(&to_key);

        let kind = match arrow {
            "-->>" | "-->" => "message_reply",
            "->>" | "->" => "message_sync",
            "--)" | "-)" => "message_async",
            _ => "message_destroy",
        };
        let in_fragment = matches!(self.frames.last(), Some(Frame::Fragment { .. }));
        let (guard, label) = split_guard(label.unwrap_or(""), in_fragment);
        let id = self.ids.fresh("msg");
        let mut relationship = Relationship::new(id, kind, from.clone(), to.clone());
        if !label.is_empty() {
            relationship = relationship.with_label(label);
        }
        if let Some(guard) = guard {
            relationship = relationship.with_prop("guard", guard);
        }
        if activate {
            // `+` wins; a pending `activate` of the same lifeline is the same bar.
            relationship = relationship.with_prop("activate", to.clone());
            if self.pending_activate.as_deref() == Some(to.as_str()) {
                self.pending_activate = None;
            }
        }
        if let Some(lifeline) = self.pending_activate.take() {
            if relationship.props.contains_key("activate") {
                self.out()
                    .warn(no, "a second activation on one message was ignored");
            } else {
                relationship = relationship.with_prop("activate", lifeline);
            }
        }
        if deactivate_sender {
            relationship = relationship.with_prop("deactivate", from.clone());
        }
        if let Some(Frame::Fragment { id, branch, .. }) = self.frames.last() {
            relationship = relationship
                .with_prop("fragment", id.clone())
                .with_prop("branch", branch.to_string());
        }
        let outcome = self.out();
        outcome.diagram.push_relationship(relationship);
        self.last_message = Some(outcome.diagram.relationships.len() - 1);
        Ok(())
    }
}

/// Splits a leading `[guard]` from a message label. Inside a fragment, or when
/// the brackets hold a condition (spaces), it is a guard as the exporter writes
/// them; a bare `[POST] /orders` stays plain label text.
fn split_guard(label: &str, in_fragment: bool) -> (Option<String>, String) {
    let trimmed = label.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let guard = rest[..end].trim().to_owned();
            if !in_fragment && !guard.contains(' ') {
                return (None, clean_text(trimmed));
            }
            let remainder = clean_text(&rest[end + 1..]);
            return (Some(guard).filter(|g| !g.is_empty()), remainder);
        }
    }
    (None, clean_text(trimmed))
}
