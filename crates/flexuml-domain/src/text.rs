//! Shared text metrics for element names and relationship labels.
//!
//! The SVG exporter and the layout guardrails both use these functions so a
//! "text truncated" or "label overlap" verdict matches what is actually drawn.
//! Widths are estimates: `CHAR_WIDTH_EM` of the font size per character.

/// Average glyph advance in em, the same constant the SVG wrapper uses.
pub const CHAR_WIDTH_EM: f64 = 0.56;
/// Line pitch in em used for stacked text blocks.
pub const LINE_HEIGHT_EM: f64 = 1.2;
/// Font size of relationship labels.
pub const LABEL_FONT_SIZE: f64 = 12.0;

use crate::model::Element;

/// Maximum characters that fit in `max_width` at `size` (at least 4).
pub fn max_chars(max_width: f64, size: f64) -> usize {
    ((max_width / (size * CHAR_WIDTH_EM)).floor() as usize).max(4)
}

/// Estimated width of a single line of text at `size`.
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * CHAR_WIDTH_EM
}

/// Height of `lines` stacked lines at `size`.
pub fn block_height(lines: usize, size: f64) -> f64 {
    lines as f64 * size * LINE_HEIGHT_EM
}

/// Word-wraps `text` into at most `max_lines` lines of `max_width`, adding an
/// ellipsis to the last line when the text does not fit. Identical to the rule
/// used by the SVG exporter.
pub fn wrap_lines(text: &str, max_width: f64, size: f64, max_lines: usize) -> Vec<String> {
    let raw = text.trim();
    if raw.is_empty() {
        return Vec::new();
    }
    let max_chars = max_chars(max_width, size);
    let mut lines = Vec::new();
    for paragraph in raw.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if word.len() <= max_chars && current.len() + 1 + word.len() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_owned();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let kept: String = last.chars().take(max_chars - 1).collect();
            *last = format!("{kept}…");
        }
    }
    lines
}

/// True when `wrap_lines` would emit an ellipsis, i.e. the text is truncated.
pub fn wraps_truncated(text: &str, max_width: f64, size: f64, max_lines: usize) -> bool {
    wrap_lines(text, max_width, size, usize::MAX).len() > max_lines
}

/// Single-line truncation: true when `line` is longer than fits in `max_width`.
pub fn line_truncated(line: &str, max_width: f64, size: f64) -> bool {
    line.trim().chars().count() > max_chars(max_width, size)
}

/// Smallest width (at least `min_width`, grown in whole units) at which `text`
/// is no longer truncated with `max_lines` lines and `size`. Returns `None`
/// when no width up to `limit` is enough.
pub fn width_to_fit(
    text: &str,
    min_width: f64,
    size: f64,
    max_lines: usize,
    limit: f64,
) -> Option<f64> {
    let mut width = min_width.max(1.0).ceil();
    while width <= limit {
        if !wraps_truncated(text, width, size, max_lines) {
            return Some(width);
        }
        width += 4.0;
    }
    None
}

/// How a text block is fitted into its element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// Word-wrapped into `max_lines` lines of `max_width`; "…" on overflow.
    Wrap { max_width: f64, max_lines: usize },
    /// Single line cut to `max_chars` characters; "…" on overflow.
    Chars { max_chars: usize },
}

/// One piece of text drawn inside an element, exactly as the SVG exporter
/// lays it out. This table is the single source of truth for both rendering
/// and the `text_truncated` check.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBlock {
    /// "name", "attribute", "operation" or "branch".
    pub role: &'static str,
    pub text: String,
    pub size: f64,
    pub fit: Fit,
}

impl TextBlock {
    /// Lines as printed (with the trailing ellipsis when cut).
    pub fn lines(&self) -> Vec<String> {
        match self.fit {
            Fit::Wrap {
                max_width,
                max_lines,
            } => wrap_lines(&self.text, max_width, self.size, max_lines),
            Fit::Chars { max_chars } => {
                if self.text.trim().is_empty() {
                    Vec::new()
                } else {
                    vec![truncate_chars(&self.text, max_chars)]
                }
            }
        }
    }

    /// True when the rendered text carries an ellipsis.
    pub fn is_truncated(&self) -> bool {
        match self.fit {
            Fit::Wrap {
                max_width,
                max_lines,
            } => wraps_truncated(&self.text, max_width, self.size, max_lines),
            Fit::Chars { max_chars } => max_chars >= 4 && self.text.chars().count() > max_chars,
        }
    }
}

/// Cuts `text` to `max_chars` characters, ending with "…" when shortened.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars < 4 || text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

fn is_lifeline_kind(kind: &str) -> bool {
    matches!(
        kind,
        "lifeline"
            | "actor_lifeline"
            | "boundary_lifeline"
            | "control_lifeline"
            | "entity_lifeline"
    )
}

fn wrap_block(
    role: &'static str,
    text: &str,
    size: f64,
    max_width: f64,
    max_lines: usize,
) -> TextBlock {
    TextBlock {
        role,
        text: text.to_owned(),
        size,
        fit: Fit::Wrap {
            max_width,
            max_lines,
        },
    }
}

fn chars_block(role: &'static str, text: &str, size: f64, max_chars: usize) -> TextBlock {
    TextBlock {
        role,
        text: text.to_owned(),
        size,
        fit: Fit::Chars { max_chars },
    }
}

fn cells(lines: &[String]) -> impl Iterator<Item = &str> {
    lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty())
}

fn per_char(width: f64, px: f64) -> usize {
    ((width / px).floor().max(4.0)) as usize
}

/// Text blocks of `element` as the SVG exporter draws them when the element is
/// `width` wide (other geometry is taken from the element). Per-kind table:
///
/// | kind(s)                               | name font / max width / lines |
/// |---------------------------------------|-------------------------------|
/// | architecture_boundary, graph_group    | 14.5 / min(w-32,420) / 2      |
/// | system_boundary                       | 15 / min(w-32,420) / 2        |
/// | timing_lifeline                       | 12.5 / clamp(.26w,84,140)-24 / 2 |
/// | timing_state                          | 12 / w-14 / 2                 |
/// | actor_lifeline                        | 12.5 / w-4 / 2                |
/// | other lifelines (stereotype present)  | 12.5 / w-14 / 1               |
/// | other lifelines                       | 13 / w-14 / 2                 |
/// | note                                  | 12 / w-22 / 4                 |
/// | package, profile                      | 13.5 / w-24 / 2               |
/// | actor                                 | 12.5 / w-4 / 2                |
/// | use_case                              | 12.5 / .72w / 3               |
/// | decision/merge/choice                 | 11 / .55w / 2                 |
/// | action, send_signal, accept_event     | 12.5 / w-26 / 3               |
/// | object_node                           | 12.5 / w-20 / 2               |
/// | interaction_use                       | 12.5 / w-22 / 2               |
/// | dfd_process                           | 12.5 / .68w / 3               |
/// | dfd_data_store                        | 12.5 / w-40 / 2               |
/// | dfd_external_entity, dag_*            | 12.5 / w-20 / 2               |
/// | graph_node                            | 12.5 / .68w / 3               |
/// | class-like cards (class, interface, abstract_class, enum, object, stereotype, metaclass, c4_*) | 13.5 / w-22 / 1; attributes and operations 12 pt, chars (w-24)/6.6 |
/// | state, composite_state (header form)  | 13 / w-24 / 1; attributes 11.5 pt, chars (w-24)/6.4 |
/// | state (plain)                         | 13 / w-22 / 2                 |
/// | node, device, execution_environment, container, process | 13.5 / w-d-22 / 2, d=min(13,w/6,h/6) |
/// | component                             | 13.5 / w-54 / 2               |
/// | provided/required_interface           | 11.5 / w-6 / 2                |
/// | port                                  | 11 / w-4 / 2                  |
/// | artifact and any other kind           | 13 / w-22 / 2                 |
/// | state_region                          | chars 40                      |
/// | fragment                              | name chars 44 (top level), branches chars 48 |
pub fn text_blocks(el: &Element, width: f64) -> Vec<TextBlock> {
    let w = width;
    let h = el.height;
    let name = el.name.as_str();
    let kind = el.kind.as_str();
    let mut out = Vec::new();
    let name_block = |size: f64, max_width: f64, max_lines: usize| {
        wrap_block("name", name, size, max_width, max_lines)
    };
    match kind {
        "architecture_boundary" | "graph_group" => {
            out.push(name_block(14.5, (w - 32.0).min(420.0), 2));
        }
        "system_boundary" => out.push(name_block(15.0, (w - 32.0).min(420.0), 2)),
        "state_region" => {
            if !name.trim().is_empty() {
                out.push(chars_block("name", name, 10.5, 40));
            }
        }
        "fragment" => {
            if !name.trim().is_empty() && el.parent.is_none() {
                out.push(chars_block("name", name, 11.0, 44));
            }
            for branch in cells(&el.attributes) {
                out.push(chars_block("branch", branch, 10.5, 48));
            }
        }
        "timing_lifeline" => {
            let label_w = (w * 0.26).clamp(84.0, 140.0);
            out.push(name_block(12.5, label_w - 24.0, 2));
        }
        "timing_state" => out.push(name_block(12.0, w - 14.0, 2)),
        k if is_lifeline_kind(k) => {
            if k == "actor_lifeline" {
                out.push(name_block(12.5, w - 4.0, 2));
            } else {
                let has_stereo = el
                    .stereotype
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
                    || matches!(
                        k,
                        "boundary_lifeline" | "control_lifeline" | "entity_lifeline"
                    );
                if has_stereo {
                    out.push(name_block(12.5, w - 14.0, 1));
                } else {
                    out.push(name_block(13.0, w - 14.0, 2));
                }
            }
        }
        "note" => out.push(name_block(12.0, w - 22.0, 4)),
        "package" | "profile" => out.push(name_block(13.5, w - 24.0, 2)),
        "actor" => out.push(name_block(12.5, w - 4.0, 2)),
        "use_case" => out.push(name_block(12.5, w * 0.72, 3)),
        "decision_node" | "merge_node" | "choice_pseudo" => {
            out.push(name_block(11.0, w * 0.55, 2));
        }
        "action" | "send_signal" | "accept_event" => out.push(name_block(12.5, w - 26.0, 3)),
        "object_node" => out.push(name_block(12.5, w - 20.0, 2)),
        "interaction_use" => out.push(name_block(12.5, w - 22.0, 2)),
        "dfd_process" => out.push(name_block(12.5, w * 0.68, 3)),
        "dfd_data_store" => out.push(name_block(12.5, w - 40.0, 2)),
        "dfd_external_entity" | "dag_input" | "dag_node" | "dag_output" => {
            out.push(name_block(12.5, w - 20.0, 2));
        }
        "graph_node" => out.push(name_block(12.5, w * 0.68, 3)),
        "state" | "composite_state" => {
            let attrs: Vec<&str> = cells(&el.attributes).collect();
            let stereo = el.stereotype.as_deref().unwrap_or("");
            if kind == "composite_state" || !attrs.is_empty() || !stereo.trim().is_empty() {
                out.push(name_block(13.0, w - 24.0, 1));
                let max_chars = per_char(w - 24.0, 6.4);
                for attr in attrs {
                    out.push(chars_block("attribute", attr, 11.5, max_chars));
                }
            } else {
                out.push(name_block(13.0, w - 22.0, 2));
            }
        }
        "class" | "interface" | "abstract_class" | "enum" | "object" | "stereotype"
        | "metaclass" | "c4_person" | "c4_system" | "c4_external_system" | "c4_container"
        | "c4_component" | "c4_code" | "c4_database" => {
            out.push(name_block(13.5, w - 22.0, 1));
            let max_chars = per_char(w - 24.0, 6.6);
            for attr in cells(&el.attributes) {
                out.push(chars_block("attribute", attr, 12.0, max_chars));
            }
            if kind != "enum" {
                for method in cells(&el.methods) {
                    out.push(chars_block("operation", method, 12.0, max_chars));
                }
            }
        }
        "node" | "device" | "execution_environment" | "container" | "process" => {
            let d = 13.0_f64.min(w / 6.0).min(h / 6.0);
            out.push(name_block(13.5, w - d - 22.0, 2));
        }
        "component" => out.push(name_block(13.5, w - 54.0, 2)),
        "provided_interface" | "required_interface" => out.push(name_block(11.5, w - 6.0, 2)),
        "port" => out.push(name_block(11.0, w - 4.0, 2)),
        _ => out.push(name_block(13.0, w - 22.0, 2)),
    }
    out
}

/// Rendered lines of the element name (the first "name" block), or empty.
pub fn name_lines(el: &Element) -> Vec<String> {
    text_blocks(el, el.width)
        .into_iter()
        .find(|b| b.role == "name")
        .map(|b| b.lines())
        .unwrap_or_default()
}

/// First block of `element` that the renderer cuts with an ellipsis, per role.
pub fn truncated_roles(el: &Element, width: f64) -> Vec<&'static str> {
    let mut roles: Vec<&'static str> = Vec::new();
    for block in text_blocks(el, width) {
        if block.is_truncated() && !roles.contains(&block.role) {
            roles.push(block.role);
        }
    }
    roles
}

/// Rendered single-line texts of every block with `role` ("attribute",
/// "operation", "branch", ...), in drawing order.
pub fn block_lines(el: &Element, role: &str) -> Vec<String> {
    text_blocks(el, el.width)
        .into_iter()
        .filter(|b| b.role == role)
        .flat_map(|b| b.lines())
        .collect()
}
