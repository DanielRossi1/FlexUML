//! Helpers shared by the Mermaid parsers: lines, errors, identifiers and
//! small lexical utilities that respect quotes and brackets.

use std::collections::HashSet;

use flexuml_domain::{Diagram, DiagramKind, LayoutDirection};

/// One source line: 1-based number (absolute in the imported file) and text.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub no: usize,
    pub text: String,
}

/// A located parse error.
#[derive(Debug, Clone)]
pub(crate) struct Failure {
    pub line: usize,
    pub message: String,
}

impl Failure {
    pub(crate) fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

pub(crate) type Parse<T> = Result<T, Failure>;

/// Result of parsing one diagram block.
pub(crate) struct Outcome {
    pub diagram: Diagram,
    /// Title given by a `title` statement or front matter.
    pub title: Option<String>,
    pub direction: Option<LayoutDirection>,
    /// Statements that were understood to be unsupported and were skipped.
    pub warnings: Vec<Failure>,
}

impl Outcome {
    pub(crate) fn new(kind: DiagramKind) -> Self {
        Self {
            diagram: Diagram::new(kind, ""),
            title: None,
            direction: None,
            warnings: Vec::new(),
        }
    }

    pub(crate) fn warn(&mut self, line: usize, message: impl Into<String>) {
        self.warnings.push(Failure::new(line, message));
    }
}

/// Produces unique, identifier-safe element ids.
#[derive(Default)]
pub(crate) struct Ids {
    used: HashSet<String>,
    counter: usize,
}

impl Ids {
    /// A unique id derived from `base`.
    pub(crate) fn element(&mut self, base: &str) -> String {
        let root = sanitize(base);
        let mut candidate = root.clone();
        let mut suffix = 2;
        while self.used.contains(&candidate) {
            candidate = format!("{root}_{suffix}");
            suffix += 1;
        }
        self.used.insert(candidate.clone());
        candidate
    }

    /// A fresh id `prefix-N`, used for relationships and generated elements.
    pub(crate) fn fresh(&mut self, prefix: &str) -> String {
        self.counter += 1;
        self.element(&format!("{prefix}-{}", self.counter))
    }
}

/// Keeps letters, digits, `_` and `-`; everything else becomes `_`.
pub(crate) fn sanitize(raw: &str) -> String {
    let mapped: String = raw
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = mapped.trim_matches('_');
    if trimmed.is_empty() {
        "node".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Converts Mermaid line breaks, decodes entity codes and trims the text.
/// The breaks are converted first: an encoded `<` cannot start a break.
pub(crate) fn clean_text(raw: &str) -> String {
    decode_entities(
        &raw.replace("<br/>", " ")
            .replace("<br />", " ")
            .replace("<br>", " "),
    )
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}

/// Decodes the entity codes that the exporter writes (`#lt;`, `#59;`, `#35;`
/// and the other `#name;` or `#NNN;` codes). The text is read once from left
/// to right, so a decoded `#` never starts another code.
pub(crate) fn decode_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('#') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let decoded = after.find(';').and_then(|end| {
            let code = &after[..end];
            let plain = !code.is_empty() && code.chars().all(|ch| ch.is_ascii_alphanumeric());
            if plain {
                entity_char(code).map(|ch| (ch, end))
            } else {
                None
            }
        });
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            None => {
                out.push('#');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity_char(code: &str) -> Option<char> {
    match code {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "amp" => Some('&'),
        "apos" => Some('\''),
        _ if code.chars().all(|ch| ch.is_ascii_digit()) => {
            code.parse::<u32>().ok().and_then(char::from_u32)
        }
        _ => None,
    }
}

/// The text of a statement line without its `;` terminator. A `;` that closes
/// an entity code such as `#59;` is part of the text and stays.
pub(crate) fn statement_body(raw: &str) -> &str {
    let text = raw.trim();
    let Some(body) = text.strip_suffix(';') else {
        return text;
    };
    let closes_entity = body.rfind('#').is_some_and(|hash| {
        let code = &body[hash + 1..];
        !code.is_empty() && code.chars().all(|ch| ch.is_ascii_alphanumeric())
    });
    if closes_entity {
        text
    } else {
        body.trim_end()
    }
}

/// Removes one pair of surrounding double quotes, then cleans the text.
pub(crate) fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let inner = inner.trim();
    if inner.len() >= 2 && inner.starts_with('`') && inner.ends_with('`') {
        return clean_text(&strip_emphasis(&inner[1..inner.len() - 1]));
    }
    clean_text(inner)
}

/// Removes Markdown emphasis markers (`**`, `__`, `*`, `_` around words) of a
/// Mermaid markdown string. Underscores inside words are kept.
fn strip_emphasis(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (index, ch) in chars.iter().enumerate() {
        let before = index.checked_sub(1).map(|i| chars[i]);
        let after = chars.get(index + 1).copied();
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        match ch {
            '*' => {}
            '_' if !(word(before) && word(after)) => {}
            _ => out.push(*ch),
        }
    }
    out
}

/// Removes `:::className` shorthands (Mermaid class application).
pub(crate) fn strip_class_shorthand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(index) = rest.find(":::") {
        out.push_str(&rest[..index]);
        let after = &rest[index + 3..];
        let end = after
            .find(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Splits on `separator` outside double quotes (empty parts are dropped).
pub(crate) fn split_unquoted(raw: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in raw.chars() {
        if ch == '"' {
            quoted = !quoted;
        }
        if ch == separator && !quoted {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    parts.push(current);
    parts
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect()
}

/// Byte index of the first `target` outside double quotes.
pub(crate) fn find_unquoted(raw: &str, target: char) -> Option<usize> {
    let mut quoted = false;
    for (index, ch) in raw.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == target && !quoted {
            return Some(index);
        }
    }
    None
}

/// Splits on `separator` outside quotes and brackets.
pub(crate) fn split_top(raw: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut depth: i32 = 0;
    for ch in raw.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            _ if quoted => current.push(ch),
            '(' | '[' | '{' | '<' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' | '}' | '>' => {
                depth -= 1;
                current.push(ch);
            }
            _ if ch == separator && depth <= 0 => {
                parts.push(current.trim().to_owned());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    parts.push(current.trim().to_owned());
    parts
}

/// Splits a Mermaid statement's first word from its remainder.
pub(crate) fn first_word(text: &str) -> (&str, &str) {
    let trimmed = text.trim();
    match trimmed.find(char::is_whitespace) {
        Some(index) => (&trimmed[..index], trimmed[index..].trim()),
        None => (trimmed, ""),
    }
}

/// Keeps only the body lines (comments and blank lines removed) and returns
/// the front-matter title when a `---` block is present.
pub(crate) fn body_lines(lines: &[Line]) -> (Option<String>, Vec<Line>) {
    let significant: Vec<&Line> = lines
        .iter()
        .filter(|line| {
            let text = line.text.trim();
            !text.is_empty() && !text.starts_with("%%")
        })
        .collect();
    let mut front_title = None;
    let mut start = 0;
    if significant.first().map(|line| line.text.trim()) == Some("---") {
        let mut index = 1;
        while index < significant.len() && significant[index].text.trim() != "---" {
            let text = significant[index].text.trim();
            if let Some(value) = text.strip_prefix("title:") {
                front_title = Some(unquote(value));
            }
            index += 1;
        }
        start = (index + 1).min(significant.len());
    }
    let body = significant[start..]
        .iter()
        .map(|line| (*line).clone())
        .collect();
    (front_title, body)
}
