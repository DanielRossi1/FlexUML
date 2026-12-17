//! `C4Context`, `C4Container` and `C4Component` sources. Person and system
//! macros map to the C4 element kinds, `*_Boundary` blocks to system
//! boundaries and `Rel` macros to C4 uses relationships. Technology and
//! description arguments are kept as element/relationship properties.

use std::collections::BTreeMap;

use flexuml_domain::{DiagramKind, Element, Relationship};

use crate::common::{
    clean_text, first_word, split_top, unquote, Failure, Ids, Line, Outcome, Parse,
};

struct C4 {
    kind: DiagramKind,
    ids: Ids,
    outcome: Outcome,
    aliases: BTreeMap<String, String>,
    /// Open boundaries (element ids); `}` closes the innermost one.
    boundaries: Vec<String>,
}

pub(crate) fn parse(lines: &[Line]) -> Parse<Outcome> {
    let header = lines[0].text.trim();
    let kind = match header {
        "C4Context" => DiagramKind::C4Context,
        "C4Container" => DiagramKind::C4Container,
        _ => DiagramKind::C4Component,
    };
    let mut state = C4 {
        kind,
        ids: Ids::default(),
        outcome: Outcome::new(kind),
        aliases: BTreeMap::new(),
        boundaries: Vec::new(),
    };
    for line in &lines[1..] {
        state.statement(line)?;
    }
    if !state.boundaries.is_empty() {
        let line = lines.last().map(|line| line.no).unwrap_or(1);
        return Err(Failure::new(line, "boundary is never closed with `}`"));
    }
    Ok(state.outcome)
}

impl C4 {
    fn statement(&mut self, line: &Line) -> Parse<()> {
        let no = line.no;
        let text = line.text.trim();
        if text.is_empty() {
            return Ok(());
        }
        if text == "}" {
            if self.boundaries.pop().is_none() {
                return Err(Failure::new(no, "`}` without an open boundary"));
            }
            return Ok(());
        }
        let (word, rest) = first_word(text);
        if word == "title" {
            self.outcome.title = Some(clean_text(rest));
            return Ok(());
        }
        let Some(open) = text.find('(') else {
            self.outcome
                .warn(no, format!("`{word}` is not supported and was ignored"));
            return Ok(());
        };
        let macro_name = text[..open].trim();
        let inner_end = text.rfind(')').filter(|end| *end > open);
        let Some(end) = inner_end else {
            return Err(Failure::new(
                no,
                format!("unbalanced parentheses in `{text}`"),
            ));
        };
        let args: Vec<String> = split_top(&text[open + 1..end], ',')
            .into_iter()
            .map(|arg| unquote(&arg))
            .collect();
        let opens_block = text[end + 1..].trim() == "{";
        if macro_name == "Boundary" || macro_name.ends_with("_Boundary") {
            self.boundary(&args, no, opens_block)?;
        } else if let Some(element_kind) = element_kind(macro_name, self.kind) {
            self.element(macro_name, element_kind, &args, no)?;
        } else if macro_name.starts_with("Rel") || macro_name.starts_with("BiRel") {
            self.relation(&args, no)?;
        } else {
            self.outcome.warn(
                no,
                format!("`{macro_name}` is not supported and was ignored"),
            );
        }
        Ok(())
    }

    fn boundary(&mut self, args: &[String], no: usize, opens: bool) -> Parse<()> {
        let alias = args.first().cloned().unwrap_or_default();
        let name = args.get(1).cloned().unwrap_or_else(|| alias.clone());
        if alias.is_empty() {
            return Err(Failure::new(no, "boundary without an alias"));
        }
        let id = self.ids.element(&alias);
        self.aliases.insert(alias, id.clone());
        let mut element = Element::with_catalog_size(id.clone(), "system_boundary", name, 0.0, 0.0);
        element.parent = self.boundaries.last().cloned();
        self.outcome.diagram.push_element(element);
        if opens {
            self.boundaries.push(id);
        } else {
            self.outcome
                .warn(no, "boundary without a `{` block has no members");
        }
        Ok(())
    }

    fn element(&mut self, macro_name: &str, kind: &str, args: &[String], no: usize) -> Parse<()> {
        let alias = args.first().cloned().unwrap_or_default();
        let name = args.get(1).cloned().unwrap_or_default();
        if alias.is_empty() || name.is_empty() {
            return Err(Failure::new(
                no,
                format!("`{macro_name}` needs an alias and a label"),
            ));
        }
        // Person/System macros take a description; container/component macros
        // take a technology and then a description.
        let container_like =
            macro_name.starts_with("Container") || macro_name.starts_with("Component");
        let (technology, description) = if container_like {
            (args.get(2).cloned(), args.get(3).cloned())
        } else {
            (None, args.get(2).cloned())
        };
        let id = self.ids.element(&alias);
        self.aliases.insert(alias, id.clone());
        let mut element = Element::with_catalog_size(id.clone(), kind, name, 0.0, 0.0);
        element.parent = self.boundaries.last().cloned();
        if let Some(technology) = technology.filter(|value| !value.is_empty()) {
            element.props.insert("technology".to_owned(), technology);
        }
        if let Some(description) = description
            .map(|value| strip_type_tag(&value))
            .filter(|value| !value.is_empty())
        {
            element.props.insert("description".to_owned(), description);
        }
        self.outcome.diagram.push_element(element);
        Ok(())
    }

    fn relation(&mut self, args: &[String], no: usize) -> Parse<()> {
        let (Some(from), Some(to)) = (args.first(), args.get(1)) else {
            return Err(Failure::new(no, "relation needs a source and a target"));
        };
        let from_id = self.resolve(from, no)?;
        let to_id = self.resolve(to, no)?;
        let id = self.ids.fresh("rel");
        let mut relationship = Relationship::new(id, "c4_uses", from_id, to_id);
        if let Some(label) = args.get(2).filter(|value| !value.is_empty()) {
            relationship = relationship.with_label(label.clone());
        }
        if let Some(technology) = args.get(3).filter(|value| !value.is_empty()) {
            relationship = relationship.with_prop("technology", technology.clone());
        }
        self.outcome.diagram.push_relationship(relationship);
        Ok(())
    }

    fn resolve(&self, alias: &str, no: usize) -> Parse<String> {
        self.aliases.get(alias).cloned().ok_or_else(|| {
            Failure::new(no, format!("relation refers to unknown element `{alias}`"))
        })
    }
}

/// Maps a C4 element macro to its FlexUML element kind.
fn element_kind(macro_name: &str, diagram: DiagramKind) -> Option<&'static str> {
    let external = macro_name.ends_with("_Ext");
    let database = macro_name.contains("Db");
    let base = macro_name.trim_end_matches("_Ext");
    let family = base.trim_end_matches("Db").trim_end_matches("Queue");
    Some(match family {
        "Person" => "c4_person",
        "System" if external => "c4_external_system",
        "System" if database && diagram != DiagramKind::C4Context => "c4_database",
        "System" => "c4_system",
        "Container" if external => "c4_external_system",
        "Container" if database => "c4_database",
        "Container" => "c4_container",
        "Component" if external => "c4_external_system",
        "Component" if database => "c4_database",
        "Component" => "c4_component",
        _ => return None,
    })
}

/// Removes the `[Container: Java]` type tag that Mermaid exports prepend.
fn strip_type_tag(value: &str) -> String {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let after = rest[end + 1..].trim_start_matches(',').trim();
            return after.to_owned();
        }
    }
    trimmed.to_owned()
}
