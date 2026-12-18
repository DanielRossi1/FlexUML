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
/// | package, profile                      | 13.5 / w-24 / 2; attributes 11 pt, chars (w-24)/(11*CHAR_WIDTH_EM) below the name |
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
/// | component (no attributes)             | 13.5 / w-54 / 2               |
/// | component (with attributes)           | name 13.5 / w-24 / 2 at body top; attributes 11.5 pt, chars (w-26)/6.44 below a separator |
/// | provided/required_interface           | 12.5 / w-8 / 3 (label under the circle) |
/// | port                                  | 11 / w-4 / 2                  |
/// | artifact and any other kind           | 13 / w-22 / 2                 |
/// | state_region                          | chars 40                      |
/// | fragment                              | name chars 44 (top level), branches chars 48 |
/// | note with a `text` body               | 12 / w-22 / unlimited (height grows) |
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
        "note" if has_note_text(el) => {
            out.push(wrap_block(
                "name",
                el.display_text(),
                NOTE_FONT,
                w - NOTE_PAD_X,
                NOTE_MAX_LINES,
            ));
        }
        "note" => out.push(name_block(12.0, w - 22.0, 4)),
        "package" | "profile" => {
            out.push(name_block(13.5, w - 24.0, 2));
            let max_chars = per_char(w - 24.0, PACKAGE_ATTR_FONT * CHAR_WIDTH_EM);
            for attr in cells(&el.attributes) {
                out.push(chars_block("attribute", attr, PACKAGE_ATTR_FONT, max_chars));
            }
        }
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
        "component" => {
            let attrs: Vec<&str> = cells(&el.attributes).collect();
            if attrs.is_empty() {
                out.push(name_block(13.5, w - 54.0, 2));
            } else {
                // Details compartment: the name moves to the body top, the
                // attributes go below a separator (see COMPONENT_* constants).
                out.push(name_block(13.5, w - 24.0, 2));
                let max_chars = per_char(w - 26.0, COMPARTMENT_FONT * CHAR_WIDTH_EM);
                for attr in attrs {
                    out.push(chars_block("attribute", attr, COMPARTMENT_FONT, max_chars));
                }
            }
        }
        "provided_interface" | "required_interface" => {
            out.push(name_block(INTERFACE_LABEL_FONT, w - 8.0, 3));
        }
        "port" => out.push(name_block(11.0, w - 4.0, 2)),
        _ => out.push(name_block(13.0, w - 22.0, 2)),
    }
    out
}

/// Font size of the attribute lines in a component details compartment.
pub const COMPARTMENT_FONT: f64 = 11.5;
/// Font size of the attribute lines under a package name.
pub const PACKAGE_ATTR_FONT: f64 = 11.0;
/// Line pitch of package attribute lines.
pub const PACKAGE_ATTR_LINE_H: f64 = 14.5;
/// Baseline of the first name line of a package, from its top (tab + 30).
const PACKAGE_NAME_FIRST: f64 = 47.0;
/// Line pitch of package names.
const PACKAGE_NAME_LINE_H: f64 = 17.3;

/// Extra height a container package reserves under its title band for its
/// attribute lines (0 for other kinds or without attributes).
pub fn package_attr_height(el: &Element) -> f64 {
    let n = cells(&el.attributes).count();
    if n == 0 || !matches!(el.kind.as_str(), "package" | "profile") {
        return 0.0;
    }
    n as f64 * PACKAGE_ATTR_LINE_H + 10.0
}

/// Font size of the label under a provided/required interface circle.
pub const INTERFACE_LABEL_FONT: f64 = 12.5;
/// Height of the component header strip (icon and accent).
pub const COMPONENT_HEADER_H: f64 = 30.0;
/// Extra offset of the name when a component shows a stereotype line.
pub const COMPONENT_STEREO_OFFSET: f64 = 12.0;
/// Baseline of the first name line, measured from the header bottom.
pub const COMPONENT_NAME_FIRST: f64 = 19.0;
/// Line pitch of wrapped component names.
pub const COMPONENT_NAME_LINE_H: f64 = 17.0;
/// Gap from the last name baseline to the compartment separator.
pub const COMPARTMENT_GAP: f64 = 8.0;
/// Line pitch of compartment attribute lines.
pub const COMPARTMENT_LINE_H: f64 = 15.0;
/// Space below the last attribute baseline.
pub const COMPARTMENT_PAD: f64 = 7.0;
/// Interface circle centre offset and radius used for the label minimum.
pub const INTERFACE_CENTER_Y: f64 = 30.0;
pub const INTERFACE_RADIUS: f64 = 18.0;
/// Gap from the circle bottom to the first label baseline.
pub const INTERFACE_LABEL_GAP: f64 = 15.0;
/// Line pitch of the interface label.
pub const INTERFACE_LABEL_LINE_H: f64 = 15.0;

/// Font size of note text.
pub const NOTE_FONT: f64 = 12.0;
/// Horizontal padding of a note (text starts 11 units in, same on the right).
pub const NOTE_PAD_X: f64 = 22.0;
/// Line pitch of note text, as drawn by the SVG exporter and the canvas.
pub const NOTE_LINE_H: f64 = 16.5;
/// Space above the first line plus below the last one.
pub const NOTE_PAD_Y: f64 = 20.0;
/// Widest note produced by [`note_size`].
pub const NOTE_MAX_WIDTH: f64 = 280.0;
/// Narrowest note produced by [`note_size`].
pub const NOTE_MIN_WIDTH: f64 = 96.0;
/// Notes with a body never truncate: their height grows with the text.
const NOTE_MAX_LINES: usize = 10_000;

/// True when the note has its own body (`text`), which is drawn untruncated.
fn has_note_text(el: &Element) -> bool {
    !el.text.trim().is_empty()
}

/// Wrapped lines of note text drawn in a note `width` wide.
fn note_lines(text: &str, width: f64) -> Vec<String> {
    wrap_lines(text, width - NOTE_PAD_X, NOTE_FONT, NOTE_MAX_LINES)
}

/// Height of a note that shows `lines` lines of text.
fn note_height(lines: usize) -> f64 {
    NOTE_PAD_Y + NOTE_LINE_H * lines.max(1) as f64
}

/// Width and height that show `text` in full: wrapped at word boundaries at
/// most [`NOTE_MAX_WIDTH`] wide, as narrow as the longest line allows.
pub fn note_size(text: &str) -> (f64, f64) {
    let lines = note_lines(text, NOTE_MAX_WIDTH);
    let longest = lines
        .iter()
        .map(|line| text_width(line, NOTE_FONT))
        .fold(0.0_f64, f64::max);
    let width = (longest + NOTE_PAD_X)
        .ceil()
        .clamp(NOTE_MIN_WIDTH, NOTE_MAX_WIDTH);
    let height = note_height(note_lines(text, width).len()).ceil();
    (width, height)
}

/// Minimum height (world units) that shows all content of `el` drawn at
/// `width`: a component with attributes (name, separator, attribute lines) or
/// an interface with its label under the circle. Returns 0 for every other
/// element, whose height is not driven by text. Layout code should use
/// `max(current height, content_height)` so the lines are not clipped.
pub fn content_height(el: &Element, width: f64) -> f64 {
    let attrs = cells(&el.attributes).count();
    match el.kind.as_str() {
        "note" if has_note_text(el) => note_height(note_lines(el.display_text(), width).len()),
        "component" if attrs > 0 => {
            let names = name_lines_at(el, width).len().max(1) as f64;
            let stereo = el
                .stereotype
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let top = COMPONENT_HEADER_H + if stereo { COMPONENT_STEREO_OFFSET } else { 0.0 };
            top + COMPONENT_NAME_FIRST
                + (names - 1.0) * COMPONENT_NAME_LINE_H
                + COMPARTMENT_GAP
                + COMPARTMENT_LINE_H
                + (attrs as f64 - 1.0) * COMPARTMENT_LINE_H
                + COMPARTMENT_PAD
        }
        "package" | "profile" if attrs > 0 => {
            let names = name_lines_at(el, width).len().max(1) as f64;
            let stereo = el
                .stereotype
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
            PACKAGE_NAME_FIRST
                + if stereo { 8.0 } else { 0.0 }
                + (names - 1.0) * PACKAGE_NAME_LINE_H
                + 15.0
                + (attrs as f64 - 1.0) * PACKAGE_ATTR_LINE_H
                + 12.0
        }
        "provided_interface" | "required_interface" => {
            let lines = name_lines_at(el, width).len().max(1) as f64;
            INTERFACE_CENTER_Y
                + INTERFACE_RADIUS
                + INTERFACE_LABEL_GAP
                + (lines - 1.0) * INTERFACE_LABEL_LINE_H
                + COMPARTMENT_PAD
        }
        _ => 0.0,
    }
}

/// Name lines of `el` when drawn `width` wide.
fn name_lines_at(el: &Element, width: f64) -> Vec<String> {
    text_blocks(el, width)
        .into_iter()
        .find(|b| b.role == "name")
        .map(|b| b.lines())
        .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn component(attrs: &[&str]) -> Element {
        Element::new("c", "component", "Billing service", 0.0, 0.0, 230.0, 100.0)
            .with_attributes(attrs.iter().copied())
    }

    #[test]
    fn component_without_attributes_keeps_name_only() {
        let el = component(&[]);
        let kinds: Vec<&str> = text_blocks(&el, 230.0).iter().map(|b| b.role).collect();
        assert_eq!(kinds, vec!["name"]);
        assert_eq!(content_height(&el, 230.0), 0.0);
    }

    #[test]
    fn component_attributes_add_compartment_blocks() {
        let el = component(&["src/billing/invoice.rs", "owner: payments"]);
        assert_eq!(block_lines(&el, "attribute").len(), 2);
        assert!(truncated_roles(&el, 230.0).is_empty());
    }

    #[test]
    fn content_height_grows_with_each_attribute_line() {
        let one = content_height(&component(&["a"]), 230.0);
        let three = content_height(&component(&["a", "b", "c"]), 230.0);
        assert!(one > 0.0);
        assert!((three - one - 2.0 * COMPARTMENT_LINE_H).abs() < 1e-9);
    }

    #[test]
    fn stereotype_adds_height_to_compartment() {
        let plain = content_height(&component(&["a"]), 230.0);
        let stereo = content_height(&component(&["a"]).with_stereotype("service"), 230.0);
        assert!((stereo - plain - COMPONENT_STEREO_OFFSET).abs() < 1e-9);
    }

    #[test]
    fn long_component_attribute_is_truncated_and_reported() {
        let el = component(&["x".repeat(200).as_str()]);
        assert_eq!(truncated_roles(&el, 230.0), vec!["attribute"]);
    }

    #[test]
    fn interface_label_wraps_below_circle_and_grows_height() {
        let short = Element::new("i", "provided_interface", "Pay", 0.0, 0.0, 110.0, 96.0);
        let long = Element::new(
            "i",
            "provided_interface",
            "Invoice settlement and refund notification",
            0.0,
            0.0,
            110.0,
            96.0,
        );
        assert_eq!(name_lines(&short), vec!["Pay".to_owned()]);
        assert!(name_lines(&long).len() > 1);
        assert!(content_height(&long, 110.0) > content_height(&short, 110.0));
        assert_eq!(content_height(&short, 110.0), 63.0 + COMPARTMENT_PAD);
    }

    const LONG_NOTE: &str = "Retries use exponential backoff and stop after five attempts.\nThe dead letter queue keeps failed messages for seven days.";

    #[test]
    fn note_without_text_shows_the_name_in_four_lines() {
        let note = Element::new("n", "note", "Remember the cache", 0.0, 0.0, 200.0, 100.0);
        assert_eq!(note.display_text(), "Remember the cache");
        assert_eq!(content_height(&note, 200.0), 0.0);
        assert_eq!(name_lines(&note), vec!["Remember the cache".to_owned()]);
    }

    #[test]
    fn note_text_wraps_at_words_and_is_never_truncated() {
        let (w, h) = note_size(LONG_NOTE);
        assert!((NOTE_MIN_WIDTH..=NOTE_MAX_WIDTH).contains(&w));
        let note = Element::new("n", "note", "retry-note", 0.0, 0.0, w, h).with_text(LONG_NOTE);
        let lines = name_lines(&note);
        assert!(lines.len() >= 4, "{lines:?}");
        assert!(lines.iter().all(|line| !line.ends_with('…')));
        assert!(truncated_roles(&note, w).is_empty());
        assert_eq!(
            lines.join(" ").replace("  ", " "),
            LONG_NOTE.replace('\n', " ")
        );
        // The computed size is exactly what the wrapped text needs.
        assert_eq!(content_height(&note, w).ceil(), h);
    }

    #[test]
    fn note_size_is_capped_and_grows_with_the_text() {
        let short = note_size("Cache is optional");
        let long = note_size(&"word ".repeat(120));
        assert!(long.0 > 200.0 && long.0 <= NOTE_MAX_WIDTH, "{}", long.0);
        assert!(long.1 > short.1 * 4.0);
        assert!(short.0 < NOTE_MAX_WIDTH);
    }
}
