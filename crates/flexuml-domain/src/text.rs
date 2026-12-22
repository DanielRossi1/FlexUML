//! Shared text metrics for element names and relationship labels.
//!
//! The SVG exporter and the layout guardrails both use these functions so a
//! "text truncated" or "label overlap" verdict matches what is actually drawn.
//! Widths are the advance widths of the bundled Inter font (kerning ignored,
//! which only makes text narrower). `ui/js/metrics.js` mirrors them.

pub mod rich;
mod widths;

/// Line pitch in em used for stacked text blocks.
pub const LINE_HEIGHT_EM: f64 = 1.2;
/// Font size of relationship labels.
pub const LABEL_FONT_SIZE: f64 = 12.0;

use crate::model::Element;
use crate::neural;
use crate::style::{self, Shape};

/// Width in em of a character the tables do not cover (another script, a
/// symbol): wide for CJK and emoji, else a generous average.
fn fallback_advance(ch: char) -> f64 {
    match u32::from(ch) {
        0..=0x1F | 0x300..=0x36F | 0x200B..=0x200F => 0.0,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0x1F300.. => 1.0,
        _ => 0.68,
    }
}

/// Advance of `ch` in em, in the medium (`bold` false: regular and medium
/// text) or bold (`bold` true: semibold and bold text) face.
pub fn advance(ch: char, bold: bool) -> f64 {
    if u32::from(ch) >= rich::SUB_BASE {
        let (base, script) = rich::decode_char(ch);
        if script != rich::Script::Normal {
            return rich::SCRIPT_SCALE * advance(base, bold);
        }
    }
    let table: &[u16] = if bold {
        &widths::BOLD
    } else {
        &widths::REGULAR
    };
    let code = u32::from(ch);
    let mut base = 0;
    for (low, high) in widths::RANGES {
        if (low..=high).contains(&code) {
            return match table[base + (code - low) as usize] {
                0 => fallback_advance(ch),
                units => f64::from(units) / 2048.0,
            };
        }
        base += (high - low + 1) as usize;
    }
    fallback_advance(ch)
}

fn measure(text: &str, size: f64, bold: bool) -> f64 {
    text.chars().map(|ch| advance(ch, bold)).sum::<f64>() * size
}

/// Width of a single line of regular or medium text at `size`.
pub fn text_width(text: &str, size: f64) -> f64 {
    measure(&rich::encode(text), size, false)
}

/// Width of a single line of semibold or bold text at `size`.
pub fn text_width_bold(text: &str, size: f64) -> f64 {
    measure(&rich::encode(text), size, true)
}

/// Height of `lines` stacked lines at `size`.
pub fn block_height(lines: usize, size: f64) -> f64 {
    lines as f64 * size * LINE_HEIGHT_EM
}

/// Cuts `text` to `max_width`, ending with "…" when shortened (at least one
/// character is kept).
pub fn truncate_width(text: &str, max_width: f64, size: f64, bold: bool) -> String {
    let text = &*rich::encode(text);
    if measure(text, size, bold) <= max_width {
        return text.to_owned();
    }
    let mut used = advance('…', bold) * size;
    let mut out = String::new();
    for ch in text.chars() {
        used += advance(ch, bold) * size;
        if used > max_width && !out.is_empty() {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

/// Pieces of one word that each fit `max_width`.
fn break_word(word: &str, max_width: f64, size: f64, bold: bool) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut piece = String::new();
    for ch in word.chars() {
        piece.push(ch);
        if piece.chars().count() > 1 && measure(&piece, size, bold) > max_width {
            piece.pop();
            pieces.push(std::mem::replace(&mut piece, ch.to_string()));
        }
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    pieces
}

/// Greedy word wrap. With `split`, words wider than the line are broken.
fn flow(text: &str, max_width: f64, size: f64, bold: bool, split: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in rich::encode(text).trim().split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let pieces = if split {
                break_word(word, max_width, size, bold)
            } else {
                vec![word.to_owned()]
            };
            for piece in pieces {
                if current.is_empty() {
                    current = piece;
                } else if measure(&format!("{current} {piece}"), size, bold) <= max_width {
                    current.push(' ');
                    current.push_str(&piece);
                } else {
                    lines.push(std::mem::replace(&mut current, piece));
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

fn clip(
    mut lines: Vec<String>,
    max_width: f64,
    size: f64,
    max_lines: usize,
    bold: bool,
) -> Vec<String> {
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            last.push('…');
        }
    }
    lines
        .iter()
        .map(|line| truncate_width(line, max_width, size, bold))
        .collect()
}

/// Word-wraps regular `text` into at most `max_lines` lines of `max_width`,
/// with an ellipsis where the text does not fit. Identical to the rule used by
/// the SVG exporter.
pub fn wrap_lines(text: &str, max_width: f64, size: f64, max_lines: usize) -> Vec<String> {
    clip(
        flow(text, max_width, size, false, false),
        max_width,
        size,
        max_lines,
        false,
    )
}

fn overflows(text: &str, max_width: f64, size: f64, max_lines: usize, bold: bool) -> bool {
    let lines = flow(text, max_width, size, bold, false);
    lines.len() > max_lines
        || lines
            .iter()
            .any(|line| measure(line, size, bold) > max_width)
}

/// How a text block is fitted into its element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// Word-wrapped into `max_lines` lines of `max_width`; "…" on overflow.
    Wrap { max_width: f64, max_lines: usize },
    /// Word-wrapped without limit, long words broken: never cut.
    Flow { max_width: f64 },
    /// Single line of `max_width`. "…" on overflow.
    Line { max_width: f64 },
}

/// One piece of text drawn inside an element, exactly as the SVG exporter
/// lays it out. This table is the single source of truth for both rendering
/// and the `text_truncated` check.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBlock {
    /// "name", "attribute", "operation", "technology" or "branch".
    pub role: &'static str,
    pub text: String,
    pub size: f64,
    /// Drawn semibold or bold.
    pub bold: bool,
    pub fit: Fit,
}

impl TextBlock {
    /// Lines as printed (with the trailing ellipsis when cut).
    pub fn lines(&self) -> Vec<String> {
        if self.text.trim().is_empty() {
            return Vec::new();
        }
        match self.fit {
            Fit::Wrap {
                max_width,
                max_lines,
            } => clip(
                flow(&self.text, max_width, self.size, self.bold, false),
                max_width,
                self.size,
                max_lines,
                self.bold,
            ),
            Fit::Flow { max_width } => flow(&self.text, max_width, self.size, self.bold, true),
            Fit::Line { max_width } => {
                vec![truncate_width(&self.text, max_width, self.size, self.bold)]
            }
        }
    }

    /// True when the rendered text carries an ellipsis.
    pub fn is_truncated(&self) -> bool {
        match self.fit {
            Fit::Wrap {
                max_width,
                max_lines,
            } => overflows(&self.text, max_width, self.size, max_lines, self.bold),
            Fit::Flow { .. } => false,
            Fit::Line { max_width } => {
                measure(&rich::encode(&self.text), self.size, self.bold) > max_width
            }
        }
    }
}

/// Cuts `text` to `max_chars` characters, ending with "…" when shortened.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let text = &*rich::encode(text);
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
        bold: true,
        fit: Fit::Wrap {
            max_width,
            max_lines,
        },
    }
}

/// Lines of a wrapped bold text, for the captions of the neural figures.
pub(crate) fn wrap_block_lines(
    text: &str,
    size: f64,
    max_width: f64,
    max_lines: usize,
) -> Vec<String> {
    wrap_block("name", text, size, max_width, max_lines).lines()
}

fn line_block(role: &'static str, text: &str, size: f64, max_width: f64) -> TextBlock {
    TextBlock {
        role,
        text: text.to_owned(),
        size,
        bold: false,
        fit: Fit::Line { max_width },
    }
}

fn cells(lines: &[String]) -> impl Iterator<Item = &str> {
    lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// Trimmed `technology` property, drawn under the header of a card.
fn technology(el: &Element) -> &str {
    el.props.get("technology").map_or("", |value| value.trim())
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
/// | package, profile                      | 13.5 / w-24 / 2. Attributes 11 pt, w-24 below the name |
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
/// | class-like cards (class, interface, abstract_class, enum, object, stereotype, metaclass, c4_*) | 13.5 / w-22 / 1. Technology, attributes and operations, w-24 |
/// | state, composite_state (header form)  | 13 / w-24 / 1. Attributes 11.5 pt, w-24 |
/// | state (plain)                         | 13 / w-22 / 2                 |
/// | node, device, execution_environment, container, process | 13.5 / w-d-22 / 2, d=min(13,w/6,h/6) |
/// | component (no attributes)             | 13.5 / w-54 / 2               |
/// | component (with attributes)           | name 13.5 / w-24 / 2 at body top. Attributes 11.5 pt, w-26 below a separator |
/// | provided/required_interface           | 12.5 / w-8 / 3 (label under the circle) |
/// | port                                  | 11 / w-4 / 2                  |
/// | nn layers, nn_data, nn_loss           | 13 / by shape / 2, `params` 11 and `dims` 10.5 in one line |
/// | nn_tensor, nn_tokens, nn_neurons      | 12.5 / w-4 / 2, `dims` 11, token cells 11 / cell-4 |
/// | nn_op (named)                         | 12 / w-4 / 1                  |
/// | nn_group                              | 13.5 / min(w-32-pill,420) / 2 |
/// | shapeable kinds with another `shape`  | name by shape ([`Shape::text_width`]) |
/// | artifact and any other kind           | 13 / w-22 / 2                 |
/// | state_region                          | w-20 / 1                      |
/// | fragment                              | name w-80, branches w-20 |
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
    // A shape chosen by the user sets the text width. `graph_node` keeps its
    // width for the shapes it always had.
    let chosen = style::explicit_shape(el).filter(|shape| {
        if kind == "graph_node" {
            matches!(
                shape,
                Shape::Cylinder | Shape::Octagon | Shape::Cuboid | Shape::Polygon
            )
        } else {
            *shape != style::default_shape(kind)
        }
    });
    if neural::is_box_kind(kind) {
        neural_box_blocks(el, width, &mut out);
        return out;
    }
    if let Some(shape) = chosen {
        let front = if shape == Shape::Cuboid {
            w - style::depth_in(el, w, h)
        } else {
            w
        };
        let lines = if matches!(kind, "graph_node" | "action") {
            3
        } else {
            2
        };
        out.push(name_block(12.5, shape.text_width(front), lines));
        return out;
    }
    match kind {
        "nn_tensor" | "nn_tokens" | "nn_neurons" | "nn_matrix" | "image" => {
            out.push(name_block(12.5, w - 4.0, 2));
            let dims = neural::caption_dims(el);
            if !dims.is_empty() {
                out.push(line_block("dims", &dims, 11.0, w - 4.0));
            }
            if kind == "nn_tokens" {
                let cell = neural::token_cell_width(el, w);
                for text in neural::token_texts(el) {
                    if !text.is_empty() {
                        out.push(line_block("cell", &text, 11.0, cell - 4.0));
                    }
                }
            }
        }
        "nn_op" => {
            if !name.trim().is_empty() {
                out.push(name_block(12.0, w - 4.0, 1));
            }
        }
        "nn_group" => {
            let pill = neural::repeat_pill(el).map_or(0.0, |(pill, _)| pill.w + 8.0);
            out.push(name_block(13.5, (w - 32.0 - pill).min(420.0), 2));
        }
        "architecture_boundary" | "graph_group" => {
            out.push(name_block(14.5, (w - 32.0).min(420.0), 2));
        }
        "system_boundary" => out.push(name_block(15.0, (w - 32.0).min(420.0), 2)),
        "state_region" => {
            if !name.trim().is_empty() {
                out.push(wrap_block("name", name, 10.5, w - 20.0, 1));
            }
        }
        "fragment" => {
            if !name.trim().is_empty() {
                out.push(wrap_block("name", name, 11.0, w - 80.0, 1));
            }
            for branch in cells(&el.attributes) {
                out.push(wrap_block("branch", branch, 10.5, w - 20.0, 1));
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
            out.push(TextBlock {
                role: "name",
                text: el.display_text().to_owned(),
                size: NOTE_FONT,
                bold: false,
                fit: Fit::Flow {
                    max_width: w - NOTE_PAD_X,
                },
            });
        }
        "note" => out.push(TextBlock {
            bold: false,
            ..name_block(12.0, w - 22.0, 4)
        }),
        "package" | "profile" => {
            out.push(name_block(13.5, w - 24.0, 2));
            for attr in cells(&el.attributes) {
                out.push(line_block("attribute", attr, PACKAGE_ATTR_FONT, w - 24.0));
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
        "ai_agent" | "ai_model" | "ai_tool" | "ai_knowledge_store" | "ai_data_source"
        | "ai_memory" | "ai_guardrail" => out.push(name_block(13.0, w - 40.0, 2)),
        "state" | "composite_state" => {
            let attrs: Vec<&str> = cells(&el.attributes).collect();
            let stereo = el.stereotype.as_deref().unwrap_or("");
            if kind == "composite_state" || !attrs.is_empty() || !stereo.trim().is_empty() {
                out.push(name_block(13.0, w - 24.0, 1));
                for attr in attrs {
                    out.push(line_block("attribute", attr, 11.5, w - 24.0));
                }
            } else {
                out.push(name_block(13.0, w - 22.0, 2));
            }
        }
        "class"
        | "interface"
        | "abstract_class"
        | "enum"
        | "object"
        | "stereotype"
        | "metaclass"
        | "structured_classifier"
        | "part"
        | "c4_person"
        | "c4_system"
        | "c4_external_system"
        | "c4_container"
        | "c4_component"
        | "c4_code"
        | "c4_database" => {
            out.push(name_block(13.5, w - 22.0, 1));
            if !technology(el).is_empty() {
                let text = format!("[{}]", technology(el));
                out.push(line_block("technology", &text, 11.0, w - 24.0));
            }
            for attr in cells(&el.attributes) {
                out.push(line_block("attribute", attr, 12.0, w - 24.0));
            }
            if kind != "enum" {
                for method in cells(&el.methods) {
                    out.push(line_block("operation", method, 12.0, w - 24.0));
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
                for attr in attrs {
                    out.push(line_block("attribute", attr, COMPARTMENT_FONT, w - 26.0));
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

/// Name, `params` and `dims` of a neural layer, input, output or loss. A
/// vertical text is laid out along the height.
fn neural_box_blocks(el: &Element, width: f64, out: &mut Vec<TextBlock>) {
    let shape = style::shape_of(el);
    let (mut w, mut h) = (width, el.height);
    if neural::is_vertical_text(el) {
        (w, h) = (h, w);
    }
    let front = if shape == Shape::Cuboid {
        w - style::depth_in(el, w, h)
    } else {
        w
    };
    let available = shape.text_width(front);
    let stereotype = el.stereotype.as_deref().map_or("", str::trim);
    if !stereotype.is_empty() {
        let text = format!("«{stereotype}»");
        out.push(line_block("stereotype", &text, 10.5, available));
    }
    out.push(wrap_block("name", &el.name, 13.0, available, 2));
    for line in neural::param_lines(el) {
        out.push(line_block("params", line, 11.0, available));
    }
    let dims = el.props.get("dims").map_or("", |value| value.trim());
    if !dims.is_empty() {
        out.push(line_block("dims", dims, 10.5, available));
    }
}

/// Header height of a class-like card without and with a stereotype line.
pub const CARD_HEADER_H: f64 = 36.0;
pub const CARD_STEREO_HEADER_H: f64 = 46.0;
/// From the header to the first member baseline.
pub const CARD_FIRST: f64 = 16.0;
/// Line pitch of card members.
pub const CARD_LINE_H: f64 = 16.5;
/// Extra space taken by the rule between attributes and operations.
pub const CARD_SEPARATOR_H: f64 = 10.0;
/// Space below the last member baseline (descender plus the padding that
/// matches the one above the first line).
pub const CARD_BOTTOM: f64 = 11.0;

/// Height that shows every line of a class-like card, or 0 without members.
pub fn card_height(el: &Element) -> f64 {
    let attrs = cells(&el.attributes).count();
    let methods = if el.kind.as_str() == "enum" {
        0
    } else {
        cells(&el.methods).count()
    };
    let lines = attrs + methods + usize::from(!technology(el).is_empty());
    if lines == 0 {
        return 0.0;
    }
    let stereotype = el
        .stereotype
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || matches!(
            el.kind.as_str(),
            "interface"
                | "abstract_class"
                | "stereotype"
                | "metaclass"
                | "structured_classifier"
                | "part"
                | "c4_person"
                | "c4_system"
                | "c4_external_system"
                | "c4_container"
                | "c4_component"
                | "c4_code"
                | "c4_database"
        );
    let header = if stereotype {
        CARD_STEREO_HEADER_H
    } else {
        CARD_HEADER_H
    };
    let separator = if attrs > 0 && methods > 0 {
        CARD_SEPARATOR_H
    } else {
        0.0
    };
    header + CARD_FIRST + (lines as f64 - 1.0) * CARD_LINE_H + separator + CARD_BOTTOM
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

/// True when the note has its own body (`text`), which is drawn untruncated.
fn has_note_text(el: &Element) -> bool {
    !el.text.trim().is_empty()
}

/// Wrapped lines of note text drawn in a note `width` wide.
fn note_lines(text: &str, width: f64) -> Vec<String> {
    flow(text, width - NOTE_PAD_X, NOTE_FONT, false, true)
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
/// `width`: a class-like card with members, a component with attributes (name,
/// separator, attribute lines) or an interface with its label under the circle.
/// Returns 0 for every other
/// element, whose height is not driven by text. Layout code should use
/// `max(current height, content_height)` so the lines are not clipped.
pub fn content_height(el: &Element, width: f64) -> f64 {
    let attrs = cells(&el.attributes).count();
    match el.kind.as_str() {
        kind if neural::is_box_kind(kind) && !neural::is_vertical_text(el) => {
            let blocks = text_blocks(el, width);
            let names: usize = blocks
                .iter()
                .filter(|block| block.role == "name")
                .map(|block| block.lines().len())
                .sum();
            let extras = blocks.iter().filter(|block| block.role != "name").count();
            names as f64 * neural::BOX_NAME_PITCH + extras as f64 * 14.0 + 10.0
        }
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
        "class"
        | "interface"
        | "abstract_class"
        | "enum"
        | "object"
        | "stereotype"
        | "metaclass"
        | "structured_classifier"
        | "part"
        | "c4_person"
        | "c4_system"
        | "c4_external_system"
        | "c4_container"
        | "c4_component"
        | "c4_code"
        | "c4_database" => card_height(el),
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
