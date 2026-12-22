//! Shared helpers for the Mermaid and PlantUML exporters.

use std::collections::{HashMap, HashSet};

use flexuml_domain::Diagram;

/// Allocates readable, technology-safe identifiers for elements.
#[derive(Debug, Default)]
pub struct IdAllocator {
    aliases: HashMap<String, String>,
    used: HashSet<String>,
    counter: usize,
}

impl IdAllocator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the alias for an element, deriving it from `preferred` (usually
    /// the element name) and falling back to `fallback` (usually the kind).
    pub fn alias(&mut self, element_id: &str, preferred: &str, fallback: &str) -> String {
        if let Some(existing) = self.aliases.get(element_id) {
            return existing.clone();
        }
        self.counter += 1;
        let base = sanitize_identifier(preferred)
            .filter(|value| !value.is_empty())
            .or_else(|| sanitize_identifier(fallback).filter(|value| !value.is_empty()))
            .unwrap_or_else(|| format!("n{}", self.counter));
        let base = if base
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false)
        {
            format!("n_{base}")
        } else {
            base
        };
        let base = if is_reserved(&base) {
            format!("n_{base}")
        } else {
            base
        };
        let mut candidate = base.clone();
        let mut suffix = 2;
        while self.used.contains(&candidate) {
            candidate = format!("{base}_{suffix}");
            suffix += 1;
        }
        self.used.insert(candidate.clone());
        self.aliases
            .insert(element_id.to_owned(), candidate.clone());
        candidate
    }

    pub fn get(&self, element_id: &str) -> Option<&str> {
        self.aliases.get(element_id).map(String::as_str)
    }
}

fn sanitize_identifier(raw: &str) -> Option<String> {
    let mut result = String::new();
    let mut last_was_separator = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            result.push(ch);
            last_was_separator = false;
        } else if ch == '_' {
            result.push('_');
            last_was_separator = false;
        } else if !last_was_separator && !result.is_empty() {
            result.push('_');
            last_was_separator = true;
        }
    }
    let trimmed = result.trim_matches('_').to_owned();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn is_reserved(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "end"
            | "graph"
            | "subgraph"
            | "class"
            | "classdef"
            | "click"
            | "style"
            | "linkstyle"
            | "direction"
            | "note"
            | "state"
            | "participant"
            | "actor"
            | "loop"
            | "alt"
            | "else"
            | "opt"
            | "par"
            | "and"
            | "critical"
            | "break"
            | "rect"
            | "activate"
            | "deactivate"
            | "title"
            | "namespace"
            | "package"
            | "interface"
            | "enum"
            | "abstract"
            | "start"
            | "stop"
            | "if"
            | "then"
            | "endif"
            | "fork"
            | "split"
            | "skinparam"
            | "as"
            | "left"
            | "right"
            | "up"
            | "down"
            | "together"
            | "rectangle"
            | "component"
            | "usecase"
            | "node"
            | "database"
            | "queue"
            | "artifact"
            | "folder"
            | "frame"
            | "cloud"
    )
}

/// Escapes one line of user text for Mermaid. Each special character becomes
/// an entity code. `#` is written first, so the codes themselves survive, and
/// the importer decodes each code once.
pub fn mermaid_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '#' => out.push_str("#35;"),
            ';' => out.push_str("#59;"),
            '"' => out.push_str("#quot;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '|' => out.push_str("#124;"),
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            '~' => out.push_str("#126;"),
            '&' => out.push_str("#amp;"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

/// Single-line label for Mermaid (node text, relationship labels).
pub fn mermaid_text(raw: &str) -> String {
    mermaid_escape(raw.trim())
}

/// Multi-line label for Mermaid sequence messages and notes, one `<br/>` per line.
pub fn mermaid_message(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| mermaid_escape(line.trim()))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("<br/>")
}

/// Class member line: keeps content readable on a single line.
pub fn mermaid_member(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ").trim().to_owned()
}

/// Quoted label for PlantUML.
pub fn plantuml_text(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ")
        .replace('"', "'")
        .trim()
        .to_owned()
}

/// Label content (after `:`) for PlantUML, newlines encoded as `\n`.
pub fn plantuml_label(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| line.replace('"', "'").trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\\n")
}

/// Formats a multiplicity pair in Mermaid class-diagram syntax.
pub fn mermaid_multiplicity(optional: &Option<String>) -> String {
    match optional
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => format!("\"{}\"", mermaid_escape(value)),
        None => String::new(),
    }
}

/// Wraps a PlantUML multiplicity for an arrow end.
pub fn plantuml_multiplicity(optional: &Option<String>) -> String {
    match optional
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => format!("\"{}\"", mermaid_escape(value)),
        None => String::new(),
    }
}

/// A copy of `diagram` with every user text passed through `convert`, for the
/// formats that write math markup their own way.
pub fn map_texts(diagram: &Diagram, convert: impl Fn(&str) -> String) -> Diagram {
    let mut out = diagram.clone();
    let apply = |text: &mut String| *text = convert(text);
    apply(&mut out.title);
    for element in &mut out.elements {
        apply(&mut element.name);
        apply(&mut element.text);
        element.stereotype.iter_mut().for_each(apply);
        element.attributes.iter_mut().for_each(apply);
        element.methods.iter_mut().for_each(apply);
        element.props.values_mut().for_each(apply);
    }
    for relationship in &mut out.relationships {
        relationship.label.iter_mut().for_each(apply);
        relationship.source_multiplicity.iter_mut().for_each(apply);
        relationship.target_multiplicity.iter_mut().for_each(apply);
        relationship.props.values_mut().for_each(apply);
    }
    out
}

/// A picture element without a name is written under its `alt` text, so the
/// text formats have something to show in its box.
pub fn name_pictures(mut diagram: Diagram) -> Diagram {
    for element in &mut diagram.elements {
        if element.kind.as_str() == "image" && element.name.trim().is_empty() {
            let alt = element.props.get("alt").map_or("", |value| value.trim());
            element.name = if alt.is_empty() { "image" } else { alt }.to_owned();
        }
    }
    diagram
}

/// Checks whitespace-only strings.
pub fn non_empty(optional: &Option<String>) -> Option<&str> {
    optional
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_keyword_names_get_a_safe_alias() {
        let mut ids = IdAllocator::new();
        assert_eq!(ids.alias("a", "as", "class"), "n_as");
        assert_eq!(ids.alias("b", "Rectangle", "class"), "n_Rectangle");
        assert_eq!(ids.alias("c", "Customer", "class"), "Customer");
    }

    #[test]
    fn mermaid_labels_escape_semicolons_and_pipes() {
        assert_eq!(mermaid_text("a; b"), "a#59; b");
        assert_eq!(mermaid_text("x | y; \"z\""), "x #124; y#59; #quot;z#quot;");
        assert_eq!(mermaid_message("one; two\nthree"), "one#59; two<br/>three");
    }

    #[test]
    fn mermaid_escape_writes_hash_first_so_codes_are_not_doubled() {
        assert_eq!(mermaid_text("#lt; & ~"), "#35;lt#59; #amp; #126;");
        assert_eq!(mermaid_text("a<b>{c}:d"), "a#lt;b#gt;#123;c#125;:d");
    }
}
