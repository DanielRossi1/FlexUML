//! Export diagrams to SVG and PNG, preserving the FlexUML layout.
//!
//! The SVG renderer mirrors the geometry used by the desktop canvas: element
//! positions and sizes are taken verbatim from the model, and relationships
//! follow the same orthogonal routing (including user waypoints).

use std::fmt::Write as _;

use flexuml_application::ExportOptions;

use crate::decor::{Decor, Placement};
use crate::theme::{self, Paint};

use flexuml_domain::{
    find_relationship, relationship_points, Diagram, DiagramKind, Element, LineWeight, Point,
    Relationship,
};

const PAD: f64 = 40.0;

/// Characters allowed by XML 1.0. Control characters and U+FFFE/U+FFFF are
/// forbidden and must never reach the generated document.
pub(crate) fn is_xml_char(ch: char) -> bool {
    matches!(
        ch,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

pub(crate) fn esc(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ if !is_xml_char(ch) => {}
            _ => out.push(ch),
        }
    }
    out
}

pub(crate) fn num(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 0.001 {
        format!("{}", rounded.round() as i64)
    } else {
        format!("{rounded:.1}")
    }
}

/// Element copy whose colour is the effective (inherited) colour.
fn with_effective_color(diagram: &Diagram, el: &Element) -> Element {
    let mut resolved = el.clone();
    resolved.color = flexuml_domain::effective_element_color(diagram, el);
    resolved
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

fn is_message(rel: &Relationship) -> bool {
    matches!(
        rel.kind.as_str(),
        "message_sync" | "message_async" | "message_reply" | "message_create" | "message_destroy"
    )
}

fn lifeline_height(el: &Element) -> f64 {
    match el.kind.as_str() {
        "actor_lifeline" => 78.0,
        "lifeline" => 46.0,
        _ => 50.0,
    }
}

/// True for an element whose parent is a drawn container (not a background layer).
fn inside_container(diagram: &Diagram, el: &Element) -> bool {
    el.parent
        .as_deref()
        .and_then(|parent| diagram.elements.iter().find(|p| p.id == parent))
        .is_some_and(|parent| !is_background_kind(parent.kind.as_str()))
}

fn is_background_kind(kind: &str) -> bool {
    matches!(
        kind,
        "system_boundary"
            | "architecture_boundary"
            | "partition"
            | "fragment"
            | "timing_lifeline"
            | "graph_group"
            | "state_region"
    ) || is_lifeline_kind(kind)
}

/// One `<text>`. The font family is inherited from the document root.
#[allow(clippy::too_many_arguments)]
fn text(
    out: &mut String,
    x: f64,
    y: f64,
    anchor: &str,
    size: f64,
    weight: u32,
    fill: &str,
    extra: &str,
    content: &str,
) {
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"{anchor}\" font-size=\"{}\" font-weight=\"{weight}\" fill=\"{fill}\"{extra}>{}</text>",
        num(x),
        num(y),
        num(size),
        esc(content)
    );
}

const ITALIC: &str = " font-style=\"italic\"";

#[allow(clippy::too_many_arguments)]
fn text_lines(
    out: &mut String,
    lines: &[String],
    cx: f64,
    y: f64,
    size: f64,
    weight: u32,
    anchor: &str,
    fill: &str,
    line_height: f64,
) {
    for (index, line) in lines.iter().enumerate() {
        let y = y + index as f64 * line_height;
        text(out, cx, y, anchor, size, weight, fill, "", line);
    }
}

/// «keyword» line, centred.
fn keyword(out: &mut String, x: f64, y: f64, size: f64, fill: &str, word: &str) {
    let word = format!("«{word}»");
    text(out, x, y, "middle", size, 600, fill, ITALIC, &word);
}

/// A member line: the visibility marker and the type are muted, the text itself
/// is kept character for character.
fn member_text(out: &mut String, x: f64, y: f64, size: f64, line: &str) {
    let marker = line
        .chars()
        .next()
        .filter(|c| matches!(c, '+' | '-' | '#' | '~'))
        .map_or(0, char::len_utf8);
    let rest = &line[marker..];
    // The type follows the closing parenthesis of a signature, else ": ".
    let split = if rest.contains('(') {
        rest.rfind(')').map(|i| i + 1)
    } else {
        rest.find(": ")
    }
    .filter(|&i| i < rest.len());
    let (body, kind) = rest.split_at(split.unwrap_or(rest.len()));
    // A space that starts a span is dropped by some renderers: keep it before.
    let trimmed = kind.trim_start();
    let gap = &kind[..kind.len() - trimmed.len()];
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-weight=\"450\" fill=\"{}\" xml:space=\"preserve\">",
        num(x),
        num(y),
        num(size),
        theme::INK
    );
    if marker > 0 {
        let _ = write!(
            out,
            "<tspan fill=\"{}\">{}</tspan>",
            theme::MUTED,
            esc(&line[..marker])
        );
    }
    let _ = write!(out, "{}{}", esc(body), esc(gap));
    if !trimmed.is_empty() {
        let _ = write!(
            out,
            "<tspan fill=\"{}\">{}</tspan>",
            theme::MUTED,
            esc(trimmed)
        );
    }
    out.push_str("</text>");
}

/// Soft shadow of a rounded box: two faint rectangles, no filter.
fn shadow(out: &mut String, x: f64, y: f64, w: f64, h: f64, rx: f64) {
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" fill-opacity=\"0.05\"/><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" fill-opacity=\"0.03\"/>",
        num(x), num(y + 2.0), num(w), num(h), num(rx), theme::INK,
        num(x - 1.5), num(y + 2.5), num(w + 3.0), num(h + 2.0), num(rx + 2.0), theme::INK
    );
}

/// Shadow of any other outline: the same shape, moved down and faint.
fn path_shadow(out: &mut String, d: &str) {
    let _ = write!(
        out,
        "<path d=\"{d}\" transform=\"translate(0 2.5)\" fill=\"{}\" fill-opacity=\"0.07\"/>",
        theme::INK
    );
}

fn ellipse_shadow(out: &mut String, cx: f64, cy: f64, rx: f64, ry: f64) {
    let _ = write!(
        out,
        "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" fill-opacity=\"0.07\"/>",
        num(cx),
        num(cy + 2.5),
        num(rx),
        num(ry),
        theme::INK
    );
}

fn rect(out: &mut String, x: f64, y: f64, w: f64, h: f64, rx: f64, paint: &str) {
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" {paint}/>",
        num(x),
        num(y),
        num(w),
        num(h),
        num(rx)
    );
}

/// Fill and outline of a symbolic shape (tinted body, mid-tone line).
fn symbol(p: &Paint, width: f64) -> String {
    format!(
        "fill=\"{}\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"{}\"",
        p.soft,
        p.line,
        p.line_opacity,
        num(width)
    )
}

/// Thin detail line of a shape.
fn detail(p: &Paint) -> String {
    format!(
        "fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"1.2\"",
        p.line, p.line_opacity
    )
}

/// Outline of a box.
fn outline(p: &Paint) -> String {
    format!("fill=\"none\" stroke=\"{}\" stroke-width=\"1.3\"", p.border)
}

/// Fill and border of a white box.
fn white(p: &Paint) -> String {
    format!(
        "fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"",
        theme::SURFACE,
        p.border
    )
}

/// A white box with shadow and family border.
fn card_box(out: &mut String, el: &Element, p: &Paint, rx: f64) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    shadow(out, x, y, w, h, rx);
    rect(out, x, y, w, h, rx, &white(p));
}

/// Tinted header of a box with rounded top corners, and its bottom rule. The
/// box outline is drawn again over it so the corners stay clean.
fn header(out: &mut String, el: &Element, p: &Paint, height: f64, rx: f64) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let _ = write!(
        out,
        "<path d=\"M {} {} Q {} {} {} {} H {} Q {} {} {} {} V {} H {} Z\" fill=\"{}\"/>",
        num(x),
        num(y + rx),
        num(x),
        num(y),
        num(x + rx),
        num(y),
        num(x + w - rx),
        num(x + w),
        num(y),
        num(x + w),
        num(y + rx),
        num(y + height),
        num(x),
        p.soft
    );
    rule(out, x, y + height, w, &p.border);
    rect(out, x, y, w, h, rx, &outline(p));
}

fn rule(out: &mut String, x: f64, y: f64, w: f64, color: &str) {
    let _ = write!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-width=\"1\"/>",
        num(x),
        num(y),
        num(x + w),
        num(y)
    );
}

/// Stick figure whose head is centred at (`cx`, `head`).
fn figure(out: &mut String, el: &Element, p: &Paint, cx: f64, top: f64, small: bool) {
    let stroke = if el.color.is_some() {
        p.line.as_str()
    } else {
        theme::ACTOR
    };
    // head radius, neck, hips, arm height, arm span, feet, leg span
    let (r, neck, hips, arm, span, feet, leg, width) = if small {
        (8.0, 17.0, 38.0, 25.0, 14.0, 52.0, 11.0, 2.0)
    } else {
        (10.5, 27.5, 51.0, 37.0, 18.0, 69.0, 13.0, 2.1)
    };
    let head = if small { 9.0 } else { 17.0 };
    let _ = write!(
        out,
        "<g fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><circle cx=\"{}\" cy=\"{}\" r=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/></g>",
        num(width),
        num(cx), num(top + head), num(r),
        num(cx), num(top + neck), num(cx), num(top + hips),
        num(cx - span), num(top + arm), num(cx + span), num(top + arm),
        num(cx), num(top + hips), num(cx - leg), num(top + feet),
        num(cx), num(top + hips), num(cx + leg), num(top + feet)
    );
}

// ---------------------------------------------------------------------------
// Elements
// ---------------------------------------------------------------------------

/// Name of a single-compartment shape, centred on `cy`.
fn centred_name(out: &mut String, el: &Element, cx: f64, cy: f64, size: f64, pitch: f64) {
    let lines = flexuml_domain::text::name_lines(el);
    let base = cy + 4.5 - (lines.len().saturating_sub(1) as f64) * pitch / 2.0;
    text_lines(
        out,
        &lines,
        cx,
        base,
        size,
        600,
        "middle",
        theme::INK,
        pitch,
    );
}

fn render_element(out: &mut String, el: &Element, holds_children: bool) {
    let x = el.x;
    let y = el.y;
    let w = el.width;
    let h = el.height;
    let p = theme::paint(el);
    let ink = theme::INK;
    match el.kind.as_str() {
        "architecture_boundary" | "graph_group" => {
            let dash = if el.kind.as_str() == "graph_group" {
                ""
            } else {
                " stroke-dasharray=\"8 5\""
            };
            let paint = format!(
                "fill=\"{}\" fill-opacity=\"0.04\" stroke=\"{}\" stroke-opacity=\"0.55\" stroke-width=\"1.3\"{dash}",
                p.line, p.line
            );
            rect(out, x, y, w, h, 14.0, &paint);
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + 16.0,
                y + 24.0,
                14.5,
                700,
                "start",
                ink,
                18.5,
            );
        }
        "state_region" => {
            let paint = format!(
                "fill=\"none\" stroke=\"{}\" stroke-width=\"1.1\" stroke-dasharray=\"6 5\"",
                theme::BORDER
            );
            rect(out, x, y, w, h, 8.0, &paint);
            if !el.name.trim().is_empty() {
                let name = format!("region: {}", flexuml_domain::text::name_lines(el).concat());
                text(
                    out,
                    x + 10.0,
                    y + 15.0,
                    "start",
                    10.5,
                    600,
                    theme::MUTED,
                    "",
                    &name,
                );
            }
        }
        "activation" => {
            rect(out, x, y, w.max(10.0), h, 2.0, &symbol(&p, 1.3));
        }
        "system_boundary" => {
            let paint = format!(
                "fill=\"{}\" fill-opacity=\"0.04\" stroke=\"{}\" stroke-opacity=\"0.45\" stroke-width=\"1.3\"",
                p.line, p.line
            );
            rect(out, x, y, w, h, 14.0, &paint);
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + 16.0,
                y + 22.0,
                15.0,
                700,
                "start",
                ink,
                19.0,
            );
        }
        "partition" => {
            let paint = format!(
                "fill=\"none\" stroke=\"{}\" stroke-opacity=\"0.55\" stroke-width=\"1.3\" stroke-dasharray=\"6 5\"",
                p.line
            );
            rect(out, x, y, w, h, 14.0, &paint);
            let name = el.name.trim();
            if el.props.get("orientation").map(String::as_str) == Some("horizontal") {
                // horizontal swimlane: the lane title sits in a band on the left edge
                let band_w = 30.0;
                let rx = 14.0_f64.min(h / 2.0);
                // A soft tint, not the colour itself, so the title stays readable.
                let _ = write!(
                    out,
                    "<path d=\"M {} {} Q {} {} {} {} H {} V {} H {} Q {} {} {} {} Z\" fill=\"{}\" fill-opacity=\"0.6\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                    num(x), num(y + rx), num(x), num(y), num(x + rx), num(y), num(x + band_w), num(y + h),
                    num(x + rx), num(x), num(y + h), num(x), num(y + h - rx), p.soft, p.border
                );
                if !name.is_empty() {
                    let _ = write!(
                        out,
                        "<text transform=\"translate({}, {}) rotate(-90)\" text-anchor=\"middle\" font-size=\"12.5\" font-weight=\"700\" fill=\"{}\">{}</text>",
                        num(x + 20.0), num(y + h / 2.0), theme::title_ink(el.color.as_deref()), esc(name)
                    );
                }
            } else if !name.is_empty() {
                // tab label on a soft tint
                let tw = (w - 24.0)
                    .min((flexuml_domain::text::text_width_bold(name, 12.5) + 24.0).max(64.0));
                let _ = write!(
                    out,
                    "<path d=\"M {} {} H {} L {} {} V {} H {} Z\" fill=\"{}\" fill-opacity=\"0.6\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                    num(x + 12.0), num(y + 10.0), num(x + 12.0 + tw - 10.0), num(x + 12.0 + tw), num(y + 20.0),
                    num(y + 38.0), num(x + 12.0), p.soft, p.border
                );
                let title = theme::title_ink(el.color.as_deref());
                text(
                    out,
                    x + 23.0,
                    y + 28.0,
                    "start",
                    12.5,
                    700,
                    &title,
                    "",
                    name,
                );
            }
        }
        "fragment" => {
            let op = el
                .props
                .get("operator")
                .cloned()
                .unwrap_or_else(|| "alt".to_owned())
                .to_uppercase();
            let tab_w = (flexuml_domain::text::text_width_bold(&op, 11.0) + 20.0).max(46.0);
            let paint = format!(
                "fill=\"{}\" fill-opacity=\"0.55\" stroke=\"{}\" stroke-opacity=\"{}\" stroke-width=\"1.3\"",
                theme::SURFACE, p.line, p.line_opacity
            );
            rect(out, x, y, w, h, 10.0, &paint);
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} L {} {} H {} Z\" {}/>",
                num(x),
                num(y),
                num(x + tab_w),
                num(y + 16.0),
                num(x + tab_w - 8.0),
                num(y + 24.0),
                num(x),
                symbol(&p, 1.2)
            );
            text(
                out,
                x + (tab_w - 6.0) / 2.0,
                y + 16.0,
                "middle",
                11.0,
                700,
                ink,
                "",
                &op,
            );
            if !el.name.trim().is_empty() {
                let name = flexuml_domain::text::name_lines(el).concat();
                text(
                    out,
                    x + tab_w + 10.0,
                    y + 16.0,
                    "start",
                    11.0,
                    600,
                    ink,
                    "",
                    &name,
                );
            }
            let mut cursor = y + 38.0;
            for branch in &flexuml_domain::text::block_lines(el, "branch") {
                if cursor > y + h - 8.0 {
                    break;
                }
                text(
                    out,
                    x + 12.0,
                    cursor,
                    "start",
                    10.5,
                    600,
                    theme::MUTED,
                    "",
                    branch,
                );
                cursor += 15.0;
            }
        }
        kind if is_lifeline_kind(kind) => {
            let hh = lifeline_height(el);
            if kind == "actor_lifeline" {
                let cx = x + w / 2.0;
                figure(out, el, &p, cx, y, true);
                let lines = flexuml_domain::text::name_lines(el);
                text_lines(out, &lines, cx, y + 66.0, 12.5, 700, "middle", ink, 15.5);
            } else {
                let stereo = el
                    .stereotype
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| match kind {
                        "boundary_lifeline" => "boundary".to_owned(),
                        "control_lifeline" => "control".to_owned(),
                        "entity_lifeline" => "entity".to_owned(),
                        _ => String::new(),
                    });
                shadow(out, x, y, w, hh, 10.0);
                let paint = format!(
                    "fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"",
                    p.soft, p.border
                );
                rect(out, x, y, w, hh, 10.0, &paint);
                let lines = flexuml_domain::text::name_lines(el);
                if !stereo.is_empty() {
                    keyword(out, x + w / 2.0, y + 17.0, 9.5, &p.keyword, &stereo);
                    text_lines(
                        out,
                        &lines,
                        x + w / 2.0,
                        y + 36.0,
                        12.5,
                        700,
                        "middle",
                        ink,
                        16.0,
                    );
                } else {
                    let base = y + 27.0 - (lines.len().saturating_sub(1) as f64) * 7.5;
                    text_lines(
                        out,
                        &lines,
                        x + w / 2.0,
                        base,
                        13.0,
                        700,
                        "middle",
                        ink,
                        15.8,
                    );
                }
            }
        }
        "note" => {
            let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
            let d = format!(
                "M {} {} H {} L {} {} V {} H {} Z",
                num(x),
                num(y),
                num(x + w - fold),
                num(x + w),
                num(y + fold),
                num(y + h),
                num(x)
            );
            path_shadow(out, &d);
            let _ = write!(
                out,
                "<path d=\"{d}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/><path d=\"M {} {} V {} H {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                theme::NOTE, theme::NOTE_BORDER,
                num(x + w - fold), num(y), num(y + fold), num(x + w), theme::NOTE_BORDER
            );
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + 11.0,
                y + 21.0,
                12.0,
                500,
                "start",
                ink,
                16.5,
            );
        }
        "package" | "profile" => {
            let tab_w = (w * 0.46).min(118.0);
            let tab_h = 17.0;
            shadow(out, x, y + tab_h, w, h - tab_h, 10.0);
            let _ = write!(
                out,
                "<path d=\"M {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} L {} {} H {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                num(x), num(y + 8.0), num(y + tab_h - 6.0), num(x), num(y), num(x + 8.0), num(y),
                num(x + tab_w - 8.0), num(x + tab_w), num(y), num(x + tab_w + 5.0), num(y + 7.0),
                num(x + tab_w + 8.0), num(y + tab_h), num(x), p.soft, p.border
            );
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} Q {} {} {} {} H {} Q {} {} {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                num(x), num(y + tab_h), num(x + w), num(y + h - 12.0), num(x + w), num(y + h),
                num(x + w - 12.0), num(y + h), num(x + 12.0), num(x), num(y + h), num(x),
                num(y + h - 12.0), theme::SURFACE, p.border
            );
            let stereo = if el.kind.as_str() == "profile" {
                el.stereotype
                    .clone()
                    .unwrap_or_else(|| "profile".to_owned())
            } else {
                el.stereotype.clone().unwrap_or_default()
            };
            let mut name_y = y + tab_h + 30.0;
            if !stereo.trim().is_empty() {
                keyword(
                    out,
                    x + w / 2.0,
                    y + tab_h + 19.0,
                    10.5,
                    &p.keyword,
                    &stereo,
                );
                name_y += 8.0;
            }
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                name_y,
                13.5,
                700,
                "middle",
                ink,
                17.3,
            );
            let mut cursor = name_y + (lines.len().saturating_sub(1) as f64) * 17.3 + 15.0;
            for attr in flexuml_domain::text::block_lines(el, "attribute") {
                if cursor > y + h - 4.0 {
                    break;
                }
                text(out, x + 12.0, cursor, "start", 11.0, 450, ink, "", &attr);
                cursor += flexuml_domain::text::PACKAGE_ATTR_LINE_H;
            }
        }
        "actor" => {
            let cx = x + w / 2.0;
            figure(out, el, &p, cx, y, false);
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(out, &lines, cx, y + 84.0, 12.5, 600, "middle", ink, 15.6);
        }
        "use_case" | "dfd_process" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            ellipse_shadow(out, cx, cy, w / 2.0, h / 2.0);
            let _ = write!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {}/>",
                num(cx),
                num(cy),
                num(w / 2.0),
                num(h / 2.0),
                symbol(&p, 1.5)
            );
            centred_name(out, el, cx, cy, 12.5, 16.2);
        }
        "initial_node" | "initial_pseudo" => {
            let rad = (w.min(h) / 2.0 - 3.0).max(4.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{ink}\" stroke=\"{ink}\" stroke-width=\"1.5\"/>",
                num(x + w / 2.0), num(y + h / 2.0), num(rad)
            );
        }
        "final_node" | "final_state" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let ro = (w.min(h) / 2.0 - 3.0).max(6.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{ink}\" stroke-width=\"2\"/><circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{ink}\"/>",
                num(cx), num(cy), num(ro), theme::SURFACE, num(cx), num(cy), num(ro * 0.56)
            );
        }
        "flow_final_node" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let ro = (w.min(h) / 2.0 - 3.0).max(6.0);
            let k = ro * 0.7 / 1.4;
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{ink}\" stroke-width=\"2\"/><path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"{ink}\" stroke-width=\"1.9\" stroke-linecap=\"round\"/>",
                num(cx), num(cy), num(ro), theme::SURFACE,
                num(cx - k), num(cy - k), num(cx + k), num(cy + k),
                num(cx + k), num(cy - k), num(cx - k), num(cy + k)
            );
        }
        "decision_node" | "merge_node" | "choice_pseudo" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let d = format!(
                "M {} {} L {} {} L {} {} L {} {} Z",
                num(cx),
                num(y + 2.0),
                num(x + w - 2.0),
                num(cy),
                num(cx),
                num(y + h - 2.0),
                num(x + 2.0),
                num(cy)
            );
            path_shadow(out, &d);
            let _ = write!(
                out,
                "<polygon points=\"{},{} {},{} {},{} {},{}\" {} stroke-linejoin=\"round\"/>",
                num(cx),
                num(y + 2.0),
                num(x + w - 2.0),
                num(cy),
                num(cx),
                num(y + h - 2.0),
                num(x + 2.0),
                num(cy),
                symbol(&p, 1.6)
            );
            if !el.name.trim().is_empty() {
                centred_name(out, el, cx, cy - 1.0, 11.0, 13.2);
            }
        }
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => {
            let paint = format!("fill=\"{ink}\"");
            rect(out, x, y, w, h.max(8.0), 6.0_f64.min(h / 2.0), &paint);
        }
        "history_pseudo" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let rad = (w.min(h) / 2.0 - 3.0).max(6.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{ink}\" stroke-width=\"1.8\"/>",
                num(cx), num(cy), num(rad), theme::SURFACE
            );
            text(out, cx, cy + 5.0, "middle", 13.0, 700, ink, "", "H");
        }
        "action" | "send_signal" | "accept_event" => {
            let paint = symbol(&p, 1.4);
            let d = match el.kind.as_str() {
                "send_signal" => Some(format!(
                    "M {} {} H {} L {} {} L {} {} H {} Z",
                    num(x + 6.0),
                    num(y),
                    num(x + w - 18.0),
                    num(x + w),
                    num(y + h / 2.0),
                    num(x + w - 18.0),
                    num(y + h),
                    num(x + 6.0)
                )),
                "accept_event" => Some(format!(
                    "M {} {} H {} V {} H {} L {} {} Z",
                    num(x),
                    num(y),
                    num(x + w),
                    num(y + h),
                    num(x),
                    num(x + 16.0),
                    num(y + h / 2.0)
                )),
                _ => None,
            };
            if let Some(d) = d {
                path_shadow(out, &d);
                let _ = write!(out, "<path d=\"{d}\" {paint} stroke-linejoin=\"round\"/>");
            } else {
                let rx = (h / 2.0).min(18.0);
                shadow(out, x, y, w, h, rx);
                rect(out, x, y, w, h, rx, &paint);
            }
            let stereo = match el.kind.as_str() {
                "send_signal" => el
                    .stereotype
                    .clone()
                    .unwrap_or_else(|| "sendSignal".to_owned()),
                "accept_event" => el
                    .stereotype
                    .clone()
                    .unwrap_or_else(|| "acceptEvent".to_owned()),
                _ => el.stereotype.clone().unwrap_or_default(),
            };
            let lines = flexuml_domain::text::name_lines(el);
            let mut base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.1;
            if !stereo.trim().is_empty() {
                base += 6.0;
                keyword(out, x + w / 2.0, base - 14.0, 9.5, &p.keyword, &stereo);
            }
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                600,
                "middle",
                ink,
                16.2,
            );
        }
        "object_node" => {
            shadow(out, x, y, w, h, 8.0);
            rect(out, x, y, w, h, 8.0, &symbol(&p, 1.4));
            centred_name(out, el, x + w / 2.0, y + h / 2.0, 12.5, 16.0);
        }
        "interaction_use" => {
            card_box(out, el, &p, 8.0);
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} H {} L {} {} Z\" {}/>",
                num(x),
                num(y),
                num(x + 34.0),
                num(y + 19.0),
                num(x + 9.0),
                num(x),
                num(y + 20.0),
                symbol(&p, 1.2)
            );
            text(out, x + 17.0, y + 13.5, "middle", 10.5, 700, ink, "", "ref");
            centred_name(out, el, x + w / 2.0, y + h / 2.0 - 2.5, 12.5, 16.0);
        }
        "ai_agent" | "ai_model" | "ai_tool" | "ai_knowledge_store" | "ai_data_source"
        | "ai_memory" | "ai_guardrail" => {
            render_ai(out, el, &p, holds_children);
        }
        "dfd_data_store" => {
            // Open-ended on the right (data store notation). The tint ends
            // where routes from that side arrive.
            let paint = format!("fill=\"{}\" stroke=\"none\"", p.soft);
            rect(out, x + 22.0, y, w - 22.0, h, 0.0, &paint);
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} H {}\" {}/>",
                num(x + w),
                num(y),
                num(x + 22.0),
                num(y + h),
                num(x + w),
                symbol(&p, 1.6).replace(&format!("fill=\"{}\"", p.soft), "fill=\"none\"")
            );
            centred_name(out, el, x + (w + 22.0) / 2.0, y + h / 2.0 - 0.5, 12.5, 15.8);
        }
        "dfd_external_entity" | "dag_input" | "dag_node" | "dag_output" => {
            let rx = if matches!(el.kind.as_str(), "dag_input" | "dag_output") {
                (h / 2.0).min(24.0)
            } else {
                6.0
            };
            shadow(out, x, y, w, h, rx);
            rect(out, x, y, w, h, rx, &symbol(&p, 1.4));
            let stereotype = match el.kind.as_str() {
                "dfd_external_entity" => "external entity",
                "dag_input" => "input",
                "dag_output" => "output",
                _ => "",
            };
            let lines = flexuml_domain::text::name_lines(el);
            let mut base = y + h / 2.0 + 4.0 - (lines.len().saturating_sub(1) as f64) * 7.8;
            if !stereotype.is_empty() {
                base += 7.0;
                keyword(out, x + w / 2.0, base - 15.0, 9.5, &p.keyword, stereotype);
            }
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                700,
                "middle",
                ink,
                15.8,
            );
        }
        "graph_node" => {
            render_graph_node(out, el, &p);
        }
        "state" | "composite_state" => {
            render_state(out, el, &p);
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
            render_card(out, el, &p);
        }
        _ => {
            render_generic_box(out, el, &p, holds_children);
        }
    }
}

fn render_graph_node(out: &mut String, el: &Element, p: &Paint) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let shape = el.props.get("shape").map(String::as_str).unwrap_or("box");
    let paint = symbol(p, 1.5);
    let points: Option<Vec<(f64, f64)>> = match shape {
        "hexagon" => {
            let inset = (h * 0.28).min(w * 0.22);
            Some(vec![
                (x + inset, y),
                (x + w - inset, y),
                (x + w, y + h / 2.0),
                (x + w - inset, y + h),
                (x + inset, y + h),
                (x, y + h / 2.0),
            ])
        }
        "diamond" => Some(vec![
            (x + w / 2.0, y),
            (x + w, y + h / 2.0),
            (x + w / 2.0, y + h),
            (x, y + h / 2.0),
        ]),
        "parallelogram" => {
            let skew = (h * 0.32).min(w * 0.2);
            Some(vec![
                (x + skew, y),
                (x + w, y),
                (x + w - skew, y + h),
                (x, y + h),
            ])
        }
        _ => None,
    };
    if let Some(points) = points {
        let d: Vec<String> = points
            .iter()
            .enumerate()
            .map(|(i, (px, py))| {
                format!(
                    "{} {} {}",
                    if i == 0 { "M" } else { "L" },
                    num(*px),
                    num(*py)
                )
            })
            .collect();
        path_shadow(out, &format!("{} Z", d.join(" ")));
        let list: Vec<String> = points
            .iter()
            .map(|(px, py)| format!("{},{}", num(*px), num(*py)))
            .collect();
        let _ = write!(
            out,
            "<polygon points=\"{}\" {paint} stroke-linejoin=\"round\"/>",
            list.join(" ")
        );
    } else if matches!(shape, "ellipse" | "circle") {
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        ellipse_shadow(out, cx, cy, w / 2.0, h / 2.0);
        let _ = write!(
            out,
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {paint}/>",
            num(cx),
            num(cy),
            num(w / 2.0),
            num(h / 2.0)
        );
    } else {
        let rx = if matches!(shape, "rounded" | "pill") {
            (h / 2.0).min(30.0)
        } else {
            10.0
        };
        shadow(out, x, y, w, h, rx);
        rect(out, x, y, w, h, rx, &paint);
    }
    centred_name(out, el, x + w / 2.0, y + h / 2.0 - 0.5, 12.5, 15.8);
}

/// AI architecture shapes: each kind has its own outline (readable without
/// colour) and a keyword above the name. Mirrored by `aiMarkup` in shapes.js.
fn render_ai(out: &mut String, el: &Element, p: &Paint, holds_children: bool) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let kind = el.kind.as_str();
    let paint = symbol(p, 1.5);
    let line = detail(p);
    // Centre of the free area that holds the keyword and the name.
    let mut cx = x + w / 2.0;
    let mut cy = y + h / 2.0;
    match kind {
        "ai_agent" => {
            let c = 16.0_f64.min(h / 4.0).min(w / 4.0);
            let d = format!(
                "M {} {} H {} L {} {} V {} L {} {} H {} L {} {} V {} Z",
                num(x + c),
                num(y),
                num(x + w - c),
                num(x + w),
                num(y + c),
                num(y + h - c),
                num(x + w - c),
                num(y + h),
                num(x + c),
                num(x),
                num(y + h - c),
                num(y + c)
            );
            path_shadow(out, &d);
            let _ = write!(out, "<path d=\"{d}\" {paint}/>");
        }
        "ai_model" => {
            shadow(out, x, y, w, h, 10.0);
            rect(out, x, y, w, h, 10.0, &paint);
            rect(out, x + 4.0, y + 4.0, w - 8.0, h - 8.0, 7.0, &line);
        }
        "ai_tool" => {
            shadow(out, x, y, w, h, 2.0);
            rect(out, x, y, w, h, 2.0, &paint);
            let _ = write!(
                out,
                "<path d=\"M {} {} V {} M {} {} V {}\" {line}/>",
                num(x + 10.0),
                num(y),
                num(y + h),
                num(x + w - 10.0),
                num(y),
                num(y + h)
            );
        }
        "ai_knowledge_store" => {
            let ry = 12.0_f64.min(h / 8.0);
            let d = format!(
                "M {} {} A {} {} 0 0 1 {} {} V {} A {} {} 0 0 1 {} {} Z",
                num(x),
                num(y + ry),
                num(w / 2.0),
                num(ry),
                num(x + w),
                num(y + ry),
                num(y + h - ry),
                num(w / 2.0),
                num(ry),
                num(x),
                num(y + h - ry)
            );
            path_shadow(out, &d);
            let _ = write!(
                out,
                "<path d=\"{d}\" {paint}/><path d=\"M {} {} A {} {} 0 0 0 {} {}\" {line}/>",
                num(x),
                num(y + ry),
                num(w / 2.0),
                num(ry),
                num(x + w),
                num(y + ry)
            );
            cy += ry / 2.0;
        }
        "ai_data_source" => {
            let d = format!(
                "M {} {} H {} V {} Q {} {} {} {} Q {} {} {} {} Z",
                num(x),
                num(y),
                num(x + w),
                num(y + h - 8.0),
                num(x + w * 0.75),
                num(y + h - 20.0),
                num(x + w / 2.0),
                num(y + h - 8.0),
                num(x + w / 4.0),
                num(y + h + 4.0),
                num(x),
                num(y + h - 8.0)
            );
            path_shadow(out, &d);
            let _ = write!(out, "<path d=\"{d}\" {paint}/>");
            cy -= 6.0;
        }
        "ai_memory" => {
            shadow(out, x, y + 8.0, w - 8.0, h - 8.0, 8.0);
            for (bx, by) in [(x + 8.0, y), (x, y + 8.0)] {
                rect(out, bx, by, w - 8.0, h - 8.0, 8.0, &paint);
            }
            cx -= 4.0;
            cy += 4.0;
        }
        _ => {
            shadow(out, x, y, w, h, 2.0);
            rect(out, x, y, w, h, 2.0, &paint);
            // Hatched barrier band on the left.
            let band = 14.0;
            let mut path = format!("M {} {} V {}", num(x + band), num(y), num(y + h));
            let mut top = y + 4.0;
            while top + 10.0 <= y + h - 2.0 {
                let _ = write!(
                    path,
                    " M {} {} L {} {}",
                    num(x),
                    num(top + 10.0),
                    num(x + band),
                    num(top)
                );
                top += 9.0;
            }
            let _ = write!(out, "<path d=\"{path}\" {line}/>");
            cx += band / 2.0;
        }
    }
    let stereo = el
        .stereotype
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| ai_keyword(kind).to_owned());
    let lines = flexuml_domain::text::name_lines(el);
    // A container shows its title at the top, above its children.
    let key_y = if holds_children {
        y + 20.0
    } else {
        cy - (14.0 + lines.len() as f64 * 16.0) / 2.0 + 10.0
    };
    keyword(out, cx, key_y, 10.5, &p.keyword, &stereo);
    text_lines(
        out,
        &lines,
        cx,
        key_y + 17.0,
        13.0,
        700,
        "middle",
        theme::INK,
        16.0,
    );
}

fn ai_keyword(kind: &str) -> &'static str {
    match kind {
        "ai_agent" => "agent",
        "ai_model" => "model",
        "ai_tool" => "tool",
        "ai_knowledge_store" => "knowledge store",
        "ai_data_source" => "data source",
        "ai_memory" => "memory",
        _ => "guardrail",
    }
}

fn render_card(out: &mut String, el: &Element, p: &Paint) {
    use flexuml_domain::text::{
        CARD_FIRST, CARD_HEADER_H, CARD_LINE_H, CARD_SEPARATOR_H, CARD_STEREO_HEADER_H,
    };
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let kind = el.kind.as_str();
    let default_stereo = match kind {
        "interface" => "interface",
        "abstract_class" => "abstract",
        "stereotype" => "stereotype",
        "metaclass" => "metaclass",
        "structured_classifier" => "structuredClassifier",
        "part" => "part",
        "c4_person" => "person",
        "c4_system" => "software system",
        "c4_external_system" => "external system",
        "c4_container" => "container",
        "c4_component" => "component",
        "c4_code" => "code element",
        "c4_database" => "container: database",
        _ => "",
    };
    let stereo = el
        .stereotype
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_stereo.to_owned());
    let header_h = if stereo.is_empty() {
        CARD_HEADER_H
    } else {
        CARD_STEREO_HEADER_H
    }
    .min(h);
    let rx = 10.0_f64.min(h / 2.0);
    card_box(out, el, p, rx);
    header(out, el, p, header_h, rx);
    if !stereo.is_empty() {
        keyword(out, x + w / 2.0, y + 16.5, 10.5, &p.keyword, &stereo);
    }
    let name_y = if stereo.is_empty() {
        y + 23.0
    } else {
        y + 34.0
    };
    if let Some(name) = flexuml_domain::text::name_lines(el).first() {
        let mut extra = String::new();
        if el.is_abstract() {
            extra.push_str(ITALIC);
        }
        if kind == "object" {
            extra.push_str(" text-decoration=\"underline\"");
        }
        text(
            out,
            x + w / 2.0,
            name_y,
            "middle",
            13.5,
            700,
            theme::INK,
            &extra,
            name,
        );
    }
    let mut cursor = y + header_h + CARD_FIRST;
    let bottom = y + h - 6.0;
    for technology in flexuml_domain::text::block_lines(el, "technology") {
        if cursor <= bottom {
            text(
                out,
                x + w / 2.0,
                cursor,
                "middle",
                11.0,
                500,
                theme::MUTED,
                ITALIC,
                &technology,
            );
            cursor += CARD_LINE_H;
        }
    }
    let attrs = flexuml_domain::text::block_lines(el, "attribute");
    let methods = flexuml_domain::text::block_lines(el, "operation");
    for attr in &attrs {
        if cursor > bottom {
            break;
        }
        if kind == "enum" || kind.starts_with("c4_") && kind != "c4_code" {
            text(
                out,
                x + 12.0,
                cursor,
                "start",
                12.0,
                450,
                theme::INK,
                "",
                attr,
            );
        } else {
            member_text(out, x + 12.0, cursor, 12.0, attr);
        }
        cursor += CARD_LINE_H;
    }
    if !attrs.is_empty() && !methods.is_empty() && cursor + 2.0 < bottom {
        rule(out, x, cursor - 9.0, w, &p.border);
        cursor += CARD_SEPARATOR_H;
    }
    for method in &methods {
        if cursor > bottom {
            break;
        }
        member_text(out, x + 12.0, cursor, 12.0, method);
        cursor += CARD_LINE_H;
    }
}

fn render_state(out: &mut String, el: &Element, p: &Paint) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let rx = 14.0_f64.min(h / 2.0);
    let has_attrs = el.attributes.iter().any(|s| !s.trim().is_empty());
    let stereo = el.stereotype.clone().unwrap_or_default();
    let composite = el.kind.as_str() == "composite_state";
    if composite || has_attrs || !stereo.trim().is_empty() {
        let height = if composite { 30.0 } else { 32.0 };
        card_box(out, el, p, rx);
        header(out, el, p, f64::min(height, h), rx);
        let lines = flexuml_domain::text::name_lines(el);
        let anchor = if composite { "start" } else { "middle" };
        let tx = if composite { x + 14.0 } else { x + w / 2.0 };
        let name_y = if composite {
            y + 20.0
        } else if !stereo.trim().is_empty() {
            y + 25.5
        } else {
            y + 21.0
        };
        if !stereo.trim().is_empty() && !composite {
            keyword(out, x + w / 2.0, y + 12.0, 9.5, &p.keyword, &stereo);
        }
        text_lines(out, &lines, tx, name_y, 13.0, 700, anchor, theme::INK, 16.0);
        let mut cursor = y + 48.0;
        for attr in flexuml_domain::text::block_lines(el, "attribute") {
            if cursor > y + h - 6.0 {
                break;
            }
            text(
                out,
                x + 12.0,
                cursor,
                "start",
                11.5,
                450,
                theme::INK,
                "",
                &attr,
            );
            cursor += 16.0;
        }
    } else {
        shadow(out, x, y, w, h, rx);
        rect(out, x, y, w, h, rx, &symbol(p, 1.4));
        centred_name(out, el, x + w / 2.0, y + h / 2.0 - 0.5, 13.0, 16.6);
    }
}

/// Component with a details compartment: optional stereotype, the name at the
/// body top, a separator and the attribute lines. The geometry mirrors
/// `flexuml_domain::text::content_height` and `componentMarkup` in shapes.js.
fn render_component_details(out: &mut String, el: &Element, attrs: &[String], p: &Paint) {
    use flexuml_domain::text::{
        COMPARTMENT_GAP, COMPARTMENT_LINE_H, COMPONENT_HEADER_H, COMPONENT_NAME_FIRST,
        COMPONENT_NAME_LINE_H, COMPONENT_STEREO_OFFSET,
    };
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let stereo = el.stereotype.as_deref().map(str::trim).unwrap_or("");
    let mut top = COMPONENT_HEADER_H;
    if !stereo.is_empty() {
        keyword(out, x + w / 2.0, y + top + 14.0, 10.5, &p.keyword, stereo);
        top += COMPONENT_STEREO_OFFSET;
    }
    let names = flexuml_domain::text::name_lines(el);
    let first = y + top + COMPONENT_NAME_FIRST;
    text_lines(
        out,
        &names,
        x + w / 2.0,
        first,
        13.5,
        700,
        "middle",
        theme::INK,
        COMPONENT_NAME_LINE_H,
    );
    let separator =
        first + (names.len().max(1) as f64 - 1.0) * COMPONENT_NAME_LINE_H + COMPARTMENT_GAP;
    rule(out, x, separator, w, &p.border);
    let bottom = y + h - 6.0;
    let mut baseline = separator + COMPARTMENT_LINE_H;
    for attr in attrs {
        if baseline > bottom {
            break;
        }
        text(
            out,
            x + 13.0,
            baseline,
            "start",
            11.5,
            450,
            theme::INK,
            "",
            attr,
        );
        baseline += COMPARTMENT_LINE_H;
    }
}

fn render_generic_box(out: &mut String, el: &Element, p: &Paint, holds_children: bool) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let kind = el.kind.as_str();
    let ink = theme::INK;
    if matches!(
        kind,
        "node" | "device" | "execution_environment" | "container" | "process"
    ) {
        let d = 13.0_f64.min(w / 6.0).min(h / 6.0);
        let silhouette = format!(
            "M {} {} L {} {} H {} V {} L {} {} H {} Z",
            num(x),
            num(y + d),
            num(x + d),
            num(y),
            num(x + w),
            num(y + h - d),
            num(x + w - d),
            num(y + h),
            num(x)
        );
        path_shadow(out, &silhouette);
        let face = format!(
            "fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\" stroke-linejoin=\"round\"",
            p.soft, p.border
        );
        let _ = write!(
            out,
            "<path d=\"M {} {} L {} {} H {} L {} {} Z\" {face}/><path d=\"M {} {} L {} {} V {} L {} {} Z\" {face}/>",
            num(x), num(y + d), num(x + d), num(y), num(x + w), num(x + w - d), num(y + d),
            num(x + w - d), num(y + d), num(x + w), num(y), num(y + h - d), num(x + w - d), num(y + h)
        );
        rect(out, x, y + d, w - d, h - d, 2.0, &white(p));
        let stereo = el.stereotype.clone().unwrap_or_else(|| match kind {
            "device" => "device".to_owned(),
            "execution_environment" => "executionEnvironment".to_owned(),
            "container" => "container".to_owned(),
            "process" => "process".to_owned(),
            _ => String::new(),
        });
        let lines = flexuml_domain::text::name_lines(el);
        let mut base = y + d + (h - d) / 2.0 + (if stereo.is_empty() { 5.0 } else { 9.0 })
            - (lines.len().saturating_sub(1) as f64) * 8.5;
        if holds_children {
            // A container keeps its name in the header, above its children.
            base = y + d + if stereo.trim().is_empty() { 20.0 } else { 35.0 };
        }
        if !stereo.trim().is_empty() {
            // Keep the first name line clear of the stereotype line above it.
            base = base.max(y + d + 33.0);
            keyword(
                out,
                x + (w - d) / 2.0,
                y + d + 18.0,
                10.5,
                &p.keyword,
                &stereo,
            );
        }
        text_lines(
            out,
            &lines,
            x + (w - d) / 2.0,
            base,
            13.5,
            700,
            "middle",
            ink,
            17.0,
        );
        return;
    }
    if kind == "component" {
        let rx = 10.0_f64.min(h / 2.0);
        card_box(out, el, p, rx);
        header(out, el, p, 30.0_f64.min(h), rx);
        let ix = x + w - 30.0;
        let iy = y + 4.0;
        let icon = format!(
            "fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"",
            theme::SURFACE,
            p.line
        );
        rect(out, ix, iy, 18.0, 22.0, 2.5, &icon);
        rect(out, ix - 5.0, iy + 4.0, 10.0, 5.0, 1.0, &icon);
        rect(out, ix - 5.0, iy + 13.0, 10.0, 5.0, 1.0, &icon);
        if holds_children {
            // A container keeps its name (and stereotype) in the header band, clear of the icon.
            let stereo = el.stereotype.as_deref().map(str::trim).unwrap_or("");
            let mut lines = flexuml_domain::text::name_lines(el);
            lines.truncate(1);
            let cx = x + (w - 34.0) / 2.0;
            let mut base = y + 20.0;
            if !stereo.is_empty() {
                keyword(out, cx, y + 11.0, 9.0, &p.keyword, stereo);
                base = y + 24.0;
            }
            text_lines(out, &lines, cx, base, 13.0, 700, "middle", ink, 16.0);
            return;
        }
        let attrs = flexuml_domain::text::block_lines(el, "attribute");
        if !attrs.is_empty() {
            render_component_details(out, el, &attrs, p);
            return;
        }
        let lines = flexuml_domain::text::name_lines(el);
        let mut base =
            y + 30.0 + (h - 30.0) / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.5;
        if let Some(stereo) = el
            .stereotype
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            base += 7.0;
            keyword(out, x + w / 2.0, base - 16.0, 10.5, &p.keyword, stereo);
        }
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            base,
            13.5,
            700,
            "middle",
            ink,
            17.2,
        );
        return;
    }
    if kind == "provided_interface" || kind == "required_interface" {
        let cx = x + w / 2.0;
        let cy = y + 30.0_f64.min(h * 0.36);
        let rad = 18.0_f64.min(w / 4.0).min(h / 4.0);
        let dash = if kind == "required_interface" {
            " stroke-dasharray=\"5 4\""
        } else {
            ""
        };
        ellipse_shadow(out, cx, cy, rad, rad);
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"{dash}/>",
            num(cx), num(cy), num(rad), p.soft, p.line
        );
        let lines = flexuml_domain::text::name_lines(el);
        text_lines(
            out,
            &lines,
            cx,
            cy + rad + flexuml_domain::text::INTERFACE_LABEL_GAP,
            flexuml_domain::text::INTERFACE_LABEL_FONT,
            600,
            "middle",
            ink,
            flexuml_domain::text::INTERFACE_LABEL_LINE_H,
        );
        return;
    }
    if kind == "port" {
        let size = 22.0_f64.min(w - 8.0).min(h - 20.0).max(8.0);
        let px = x + w / 2.0 - size / 2.0;
        let py = y + 7.0;
        rect(out, px, py, size, size, 4.0, &symbol(p, 1.6));
        rect(
            out,
            px + size * 0.3,
            py + size * 0.3,
            size * 0.4,
            size * 0.4,
            1.5,
            &detail(p),
        );
        let lines = flexuml_domain::text::name_lines(el);
        // A port sits on its owner's border: a halo keeps the border from
        // striking through the name.
        let _ = write!(
            out,
            "<g paint-order=\"stroke\" stroke=\"{}\" stroke-width=\"5\" stroke-linejoin=\"round\">",
            theme::SURFACE
        );
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            py + size + 13.0,
            11.0,
            600,
            "middle",
            ink,
            13.8,
        );
        out.push_str("</g>");
        return;
    }
    if kind == "artifact" {
        let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
        let d = format!(
            "M {} {} Q {} {} {} {} H {} L {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} Z",
            num(x),
            num(y + 8.0),
            num(x),
            num(y),
            num(x + 8.0),
            num(y),
            num(x + w - fold),
            num(x + w),
            num(y + fold),
            num(y + h - 8.0),
            num(x + w),
            num(y + h),
            num(x + w - 8.0),
            num(y + h),
            num(x + 8.0),
            num(x),
            num(y + h),
            num(x),
            num(y + h - 8.0)
        );
        path_shadow(out, &d);
        let _ = write!(
            out,
            "<path d=\"{d}\" {}/><path d=\"M {} {} V {} H {}\" {}/>",
            white(p),
            num(x + w - fold),
            num(y),
            num(y + fold),
            num(x + w),
            outline(p)
        );
        let stereo = el
            .stereotype
            .clone()
            .unwrap_or_else(|| "artifact".to_owned());
        keyword(out, x + w / 2.0, y + 21.0, 10.5, &p.keyword, &stereo);
        let lines = flexuml_domain::text::name_lines(el);
        let base = y + 28.0 + (h - 28.0) / 2.0 - (lines.len().saturating_sub(1) as f64) * 8.0;
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            base,
            13.0,
            700,
            "middle",
            ink,
            16.2,
        );
        return;
    }
    if kind == "timing_lifeline" {
        // As on the canvas: a lane with ticks and the name in a block on the left.
        let label_w = (w * 0.26).clamp(84.0, 140.0);
        rect(
            out,
            x,
            y,
            w,
            h,
            13.0,
            &format!(
                "fill=\"{}\" fill-opacity=\"0.5\" stroke=\"{}\" stroke-width=\"1.3\"",
                p.soft, p.border
            ),
        );
        let mut tick = x + label_w + 16.0;
        while tick < x + w - 10.0 {
            let _ = write!(
                out,
                "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{3}\" stroke-opacity=\"0.55\" stroke-width=\"1\"/>",
                num(tick),
                num(y + h - 7.0),
                num(y + h - 1.0),
                theme::MUTED
            );
            tick += 48.0;
        }
        rect(
            out,
            x + 6.0,
            y + 6.0,
            label_w - 12.0,
            h - 12.0,
            9.0,
            &white(p),
        );
        let lines = flexuml_domain::text::name_lines(el);
        let base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 7.8;
        text_lines(
            out,
            &lines,
            x + label_w / 2.0,
            base,
            12.5,
            700,
            "middle",
            ink,
            15.5,
        );
        return;
    }
    // fallback boxes
    shadow(out, x, y, w, h, 10.0);
    rect(out, x, y, w, h, 10.0, &symbol(p, 1.4));
    centred_name(out, el, x + w / 2.0, y + h / 2.0 - 0.5, 13.0, 16.6);
}

// ---------------------------------------------------------------------------
// Relationships
// ---------------------------------------------------------------------------

// Edge labels go to `labels`, drawn after the foreground shapes so boxes and
// activation bars never hide them (the canvas draws labels in a layer above nodes).
fn render_relationship(
    out: &mut String,
    labels: &mut String,
    diagram: &Diagram,
    rel: &Relationship,
    anchors: &std::collections::BTreeMap<String, Point>,
) {
    let Some(from) = diagram.element(&rel.from) else {
        return;
    };
    let Some(to) = diagram.element(&rel.to) else {
        return;
    };
    let kind = rel.kind.as_str();
    let weight = flexuml_domain::effective_line_weight(diagram, rel);
    let sw = weight.stroke_width();
    let rel_color = flexuml_domain::effective_relationship_color(diagram, rel);
    let edge = rel_color.as_deref().unwrap_or(theme::EDGE);
    let label_ink = rel_color.as_deref().unwrap_or(theme::INK);
    let dash = matches!(
        kind,
        "dependency"
            | "realization"
            | "usage"
            | "import"
            | "access"
            | "merge"
            | "include"
            | "extend"
            | "deployment"
            | "manifest"
            | "message_reply"
            | "exception_handler"
            | "interface_required"
            | "c4_uses"
            | "c4_contains"
            | "ai_retrieves"
            | "ai_delegates"
    );
    let dash_attr = if dash {
        " stroke-dasharray=\"7 5\""
    } else if kind == "ai_guards" {
        " stroke-dasharray=\"2 4\""
    } else {
        ""
    };

    if diagram.kind == DiagramKind::Sequence && is_message(rel) {
        let lifelines: Vec<&Element> = diagram
            .elements
            .iter()
            .filter(|el| is_lifeline_kind(el.kind.as_str()))
            .collect();
        let header_bottom = lifelines
            .iter()
            .map(|el| el.y + lifeline_height(el))
            .fold(0.0_f64, f64::max);
        let mut messages: Vec<&Relationship> = diagram
            .relationships
            .iter()
            .filter(|r| is_message(r))
            .collect();
        messages.sort_by_key(|r| r.order.unwrap_or(u32::MAX));
        let index = messages.iter().position(|r| r.id == rel.id).unwrap_or(0);
        let y = header_bottom + 72.0 + index as f64 * 58.0;
        let x1 = from.x + from.width / 2.0;
        let x2 = to.x + to.width / 2.0;
        let _ =
            write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{} />",
            num(x1), num(y), num(x2), num(y),
            if dash && rel_color.is_none() { theme::EDGE_SOFT } else { edge },
            num(sw), dash_attr
        );
        let angle = if x2 >= x1 { 0.0 } else { std::f64::consts::PI };
        draw_arrow(out, Point::new(x2, y), angle, kind, edge, weight);
        if kind == "message_destroy" {
            let _ = write!(
                out,
                "<path d=\"M {} {} L {} {} M {} {} L {} {}\" fill=\"none\" stroke=\"{edge}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                num(x2 - 7.0), num(y - 7.0), num(x2 + 7.0), num(y + 7.0),
                num(x2 + 7.0), num(y - 7.0), num(x2 - 7.0), num(y + 7.0)
            );
        }
        let label = flexuml_domain::layout::relationship_label_with_base(
            rel,
            rel.label.as_deref().unwrap_or(""),
        );
        // UML writes a message guard before the name: `[guard] name()`.
        let guard = rel
            .props
            .get("guard")
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .map(|value| format!("[{value}]"));
        let plain = match &guard {
            Some(guard) => format!("{guard} {label}").trim_end().to_owned(),
            None => label.clone(),
        };
        if !plain.is_empty() {
            // Opaque backing so lifelines and activation bars do not cut through the label.
            let label_w = flexuml_domain::text::text_width(&plain, 12.0) + 10.0;
            let _ = write!(
                labels,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"3\" fill=\"{}\"/>",
                num((x1 + x2) / 2.0 - label_w / 2.0),
                num(y - 19.0),
                num(label_w),
                theme::BG
            );
            let content = match &guard {
                Some(guard) => format!(
                    "<tspan font-style=\"italic\" fill=\"{}\">{}</tspan> {}",
                    theme::MUTED,
                    esc(guard),
                    esc(&label)
                ),
                None => esc(&label),
            };
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12\" font-weight=\"500\" fill=\"{}\">{content}</text>",
                num((x1 + x2) / 2.0), num(y - 9.0), label_ink
            );
        }
        return;
    }

    let points = relationship_points(diagram, rel);
    if points.len() < 2 {
        return;
    }
    let style = relationship_style(kind);
    let marker = |end: EndStyle| {
        weight.marker_scale()
            * match end {
                EndStyle::None => 0.0,
                EndStyle::Open | EndStyle::Filled => 12.0,
                EndStyle::Triangle => 14.0,
                EndStyle::Diamond | EndStyle::DiamondFilled => 16.0,
            }
    };
    let path = rounded_path(&points, marker(style.start), marker(style.end));
    // Dashed lines are lighter than solid ones (arrowheads keep the full colour).
    let line = if dash_attr.is_empty() || rel_color.is_some() {
        edge
    } else {
        theme::EDGE_SOFT
    };
    let _ = write!(
        out,
        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{} />",
        path,
        line,
        num(sw),
        dash_attr
    );

    let tip = points[points.len() - 1];
    let prev = points[points.len() - 2];
    let angle = (tip.y - prev.y).atan2(tip.x - prev.x);
    match style.end {
        EndStyle::Open => draw_arrow(out, tip, angle, "directed_association", edge, weight),
        EndStyle::Filled => draw_arrow(out, tip, angle, "flow", edge, weight),
        EndStyle::Triangle => draw_triangle(out, tip, angle, edge, weight),
        EndStyle::None | EndStyle::Diamond | EndStyle::DiamondFilled => {}
    }
    if matches!(style.start, EndStyle::Diamond) || matches!(style.start, EndStyle::DiamondFilled) {
        let start = points[0];
        let next = points[1];
        let start_angle = (next.y - start.y).atan2(next.x - start.x);
        draw_diamond(
            out,
            start,
            start_angle,
            matches!(style.start, EndStyle::DiamondFilled),
            edge,
            weight,
        );
    }

    // Label at the middle of the polyline.
    let label = flexuml_domain::layout::relationship_label(rel);
    let label_pos = anchors
        .get(&rel.id)
        .copied()
        .unwrap_or_else(|| flexuml_domain::layout::relationship_label_midpoint(&points));
    if !label.is_empty() {
        let _ = write!(
            labels,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12\" font-weight=\"500\" fill=\"{}\" stroke=\"{}\" stroke-width=\"5\" stroke-linejoin=\"round\" paint-order=\"stroke\">{}</text>",
            num(label_pos.x), num(label_pos.y), label_ink, theme::BG, esc(&label)
        );
    }
    // Multiplicities next to the ends, past the arrowheads.
    for (text, at_start) in [
        (&rel.source_multiplicity, true),
        (&rel.target_multiplicity, false),
    ] {
        let Some(text) = text.as_ref().filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        if let Some(p) =
            flexuml_domain::layout::multiplicity_anchor(&points, text, at_start, rel.from == rel.to)
        {
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"{}\" stroke=\"{}\" stroke-width=\"4\" stroke-linejoin=\"round\" paint-order=\"stroke\">{}</text>",
                num(p.x), num(p.y), theme::MUTED, theme::BG, esc(text)
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum EndStyle {
    None,
    Open,
    Filled,
    Triangle,
    Diamond,
    DiamondFilled,
}

struct RelStyle {
    start: EndStyle,
    end: EndStyle,
}

impl Default for RelStyle {
    fn default() -> Self {
        Self {
            start: EndStyle::None,
            end: EndStyle::None,
        }
    }
}

/// Radius of the bends of a route.
const BEND_RADIUS: f64 = 9.0;

/// The polyline with rounded bends. `start` and `end` are the lengths of the
/// markers: the line stays straight under them and where it meets a shape.
fn rounded_path(points: &[Point], start: f64, end: f64) -> String {
    let mut bends: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if let [.., a, b] = bends[..] {
            let cross = (b.x - a.x) * (point.y - b.y) - (b.y - a.y) * (point.x - b.x);
            let dot = (b.x - a.x) * (point.x - b.x) + (b.y - a.y) * (point.y - b.y);
            if cross.abs() < 0.01 && dot >= 0.0 {
                bends.pop();
            }
        }
        bends.push(point);
    }
    let mut path = format!("M {} {}", num(bends[0].x), num(bends[0].y));
    let last = bends.len() - 1;
    // Length available to a bend on a segment: half of it, so two bends (or a
    // bend and the shape) never meet. On an end segment with a marker, what the
    // marker leaves free.
    let room = |length: f64, at_end: bool, marker: f64| {
        if at_end && marker > 0.0 {
            (length - marker).max(0.0)
        } else {
            length / 2.0
        }
    };
    for i in 1..last {
        let (prev, corner, next) = (bends[i - 1], bends[i], bends[i + 1]);
        let before = (prev.x - corner.x).hypot(prev.y - corner.y);
        let after = (next.x - corner.x).hypot(next.y - corner.y);
        let radius =
            BEND_RADIUS
                .min(room(before, i == 1, start))
                .min(room(after, i + 1 == last, end));
        if radius < 1.0 {
            let _ = write!(path, " L {} {}", num(corner.x), num(corner.y));
            continue;
        }
        let toward = |p: Point, length: f64| {
            (
                corner.x + (p.x - corner.x) / length * radius,
                corner.y + (p.y - corner.y) / length * radius,
            )
        };
        let (a, b) = (toward(prev, before), toward(next, after));
        let _ = write!(
            path,
            " L {} {} Q {} {} {} {}",
            num(a.0),
            num(a.1),
            num(corner.x),
            num(corner.y),
            num(b.0),
            num(b.1)
        );
    }
    let _ = write!(path, " L {} {}", num(bends[last].x), num(bends[last].y));
    path
}

fn relationship_style(kind: &str) -> RelStyle {
    let spec = find_relationship(kind);
    if let Some(spec) = spec {
        let _ = spec;
    }
    match kind {
        "directed_association" => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
        "aggregation" => RelStyle {
            start: EndStyle::Diamond,
            ..Default::default()
        },
        "composition" => RelStyle {
            start: EndStyle::DiamondFilled,
            ..Default::default()
        },
        "generalization" | "extension" => RelStyle {
            end: EndStyle::Triangle,
            ..Default::default()
        },
        "realization" => RelStyle {
            end: EndStyle::Triangle,
            ..Default::default()
        },
        "dependency" | "usage" | "import" | "access" | "merge" | "deployment" | "manifest"
        | "include" | "extend" => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
        "flow" | "object_flow" | "control_flow" | "transition" | "timing_transition"
        | "message_sync" | "message_async" | "message_create" | "message_destroy"
        | "message_reply" | "dag_dependency" | "data_flow" | "graph_edge" | "c4_uses"
        | "c4_contains" | "exception_handler" | "ai_delegates" => RelStyle {
            end: EndStyle::Filled,
            ..Default::default()
        },
        "ai_invokes" | "ai_retrieves" | "ai_guards" => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
        "interface_provided" => RelStyle {
            end: EndStyle::None,
            ..Default::default()
        },
        // Plain (undirected) association and its relatives carry no arrowhead.
        "association" | "link" | "connector" | "communication_path" | "graph_link" => {
            RelStyle::default()
        }
        "interface_required" => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
        _ => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
    }
}

fn draw_arrow(
    out: &mut String,
    tip: Point,
    angle: f64,
    kind: &str,
    color: &str,
    weight: LineWeight,
) {
    let filled = matches!(
        kind,
        "flow"
            | "object_flow"
            | "control_flow"
            | "transition"
            | "timing_transition"
            | "message_sync"
    );
    let scale = weight.marker_scale();
    let len = 12.0 * scale;
    let half = 5.6 * scale;
    let bx = tip.x - angle.cos() * len;
    let by = tip.y - angle.sin() * len;
    let nx = -angle.sin();
    let ny = angle.cos();
    let p1 = (bx + nx * half, by + ny * half);
    let p2 = (bx - nx * half, by - ny * half);
    if filled {
        let _ = write!(
            out,
            "<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\"/>",
            num(tip.x),
            num(tip.y),
            num(p1.0),
            num(p1.1),
            num(p2.0),
            num(p2.1),
            color
        );
    } else {
        let a1 = angle + std::f64::consts::PI - 0.48;
        let a2 = angle + std::f64::consts::PI + 0.48;
        let q1 = (tip.x + a1.cos() * len, tip.y + a1.sin() * len);
        let q2 = (tip.x + a2.cos() * len, tip.y + a2.sin() * len);
        let _ = write!(
            out,
            "<path d=\"M {} {} L {} {} L {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
            num(q1.0), num(q1.1), num(tip.x), num(tip.y), num(q2.0), num(q2.1), color,
            num(weight.stroke_width())
        );
    }
}

/// UML generalization / realization head: hollow triangle.
fn draw_triangle(out: &mut String, tip: Point, angle: f64, color: &str, weight: LineWeight) {
    let scale = weight.marker_scale();
    let (len, half) = (14.0 * scale, 7.2 * scale);
    let bx = tip.x - angle.cos() * len;
    let by = tip.y - angle.sin() * len;
    let (nx, ny) = (-angle.sin(), angle.cos());
    let _ = write!(
        out,
        "<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
        num(tip.x), num(tip.y), num(bx + nx * half), num(by + ny * half),
        num(bx - nx * half), num(by - ny * half), theme::SURFACE, color, num(weight.stroke_width())
    );
}

fn draw_diamond(
    out: &mut String,
    point: Point,
    angle: f64,
    filled: bool,
    color: &str,
    weight: LineWeight,
) {
    let scale = weight.marker_scale();
    let len = 16.0 * scale;
    let half = 6.0 * scale;
    let nx = -angle.sin();
    let ny = angle.cos();
    let mid = (
        point.x + angle.cos() * len / 2.0,
        point.y + angle.sin() * len / 2.0,
    );
    let tip = (point.x + angle.cos() * len, point.y + angle.sin() * len);
    let p1 = (mid.0 + nx * half, mid.1 + ny * half);
    let p2 = (mid.0 - nx * half, mid.1 - ny * half);
    let _ = write!(
        out,
        "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
        num(point.x), num(point.y), num(p1.0), num(p1.1), num(tip.0), num(tip.1), num(p2.0), num(p2.1),
        if filled { color } else { theme::SURFACE }, color, num(weight.stroke_width())
    );
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn export(diagram: &Diagram) -> String {
    export_with(diagram, &ExportOptions::default())
}

pub fn export_with(diagram: &Diagram, options: &ExportOptions) -> String {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let message_count = diagram
        .relationships
        .iter()
        .filter(|r| is_message(r))
        .count();
    for el in &diagram.elements {
        let mut bottom = el.y + el.height;
        if is_lifeline_kind(el.kind.as_str()) {
            bottom =
                bottom.max(el.y + lifeline_height(el) + 70.0 + message_count as f64 * 58.0 + 20.0);
        }
        min_x = min_x.min(el.x);
        min_y = min_y.min(el.y);
        max_x = max_x.max(el.x + el.width);
        max_y = max_y.max(bottom);
    }
    for rel in &diagram.relationships {
        for point in relationship_points(diagram, rel) {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }
    }
    // Relationship labels may sit past the outermost element or route.
    let anchors = flexuml_domain::layout::relationship_label_anchors(diagram);
    for rel in &diagram.relationships {
        let Some(anchor) = anchors.get(&rel.id) else {
            continue;
        };
        let text = flexuml_domain::layout::relationship_label(rel);
        let half = flexuml_domain::text::text_width(&text, 12.0) / 2.0 + 4.0;
        min_x = min_x.min(anchor.x - half);
        max_x = max_x.max(anchor.x + half);
        min_y = min_y.min(anchor.y - 14.0);
        max_y = max_y.max(anchor.y + 6.0);
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 640.0;
        max_y = 360.0;
    }
    let content_w = (max_x - min_x + PAD * 2.0).max(160.0);
    let content_h = (max_y - min_y + PAD * 2.0).max(100.0);
    let decor = Decor::plan(diagram, options);
    let place = match &decor {
        Some(decor) => decor.place(content_w, content_h),
        None => Placement {
            width: content_w,
            height: content_h,
            content_x: 0.0,
            content_y: 0.0,
        },
    };
    let (width, height) = (place.width, place.height);
    let offset_x = place.content_x + PAD - min_x;
    let offset_y = place.content_y + PAD - min_y;

    let mut out = String::new();
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\" font-family=\"{}\">\n",
        num(width), num(height), num(width), num(height), esc(&diagram.title), theme::FONT
    );
    let _ = write!(
        out,
        "<title>{}</title>\n<desc>Generated by FlexUML</desc>\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        esc(&diagram.title), num(width), num(height), theme::BG
    );
    if let Some(decor) = &decor {
        decor.render_frame(&mut out, &place);
    }
    let _ = writeln!(
        out,
        "<g transform=\"translate({} {})\">",
        num(offset_x),
        num(offset_y)
    );

    // Background layers first.
    let mut back: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|el| is_background_kind(el.kind.as_str()) && !inside_container(diagram, el))
        .collect();
    back.sort_by(|a, b| {
        (b.width * b.height)
            .partial_cmp(&(a.width * a.height))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for el in back {
        if is_lifeline_kind(el.kind.as_str()) {
            let cx = el.x + el.width / 2.0;
            let top = el.y + lifeline_height(el);
            let bottom = (el.y + el.height)
                .max(el.y + lifeline_height(el) + 70.0 + message_count as f64 * 58.0 + 20.0);
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.6\" stroke-dasharray=\"7 6\"/>",
                num(cx), num(top), num(cx), num(bottom), theme::BORDER
            );
        } else {
            render_element(&mut out, &with_effective_color(diagram, el), false);
        }
    }

    // Containers (elements that hold children) go under the relationships, outer
    // ones first, so their opaque fill never hides routes drawn inside them.
    let containers = container_draw_order(diagram);
    for el in &containers {
        render_element(&mut out, &with_effective_color(diagram, el), true);
    }
    // Background shapes held by a container (a region of a composite state)
    // go over its opaque fill.
    let mut inner: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|el| is_background_kind(el.kind.as_str()) && inside_container(diagram, el))
        .collect();
    inner.sort_by(|a, b| {
        (b.width * b.height)
            .partial_cmp(&(a.width * a.height))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for el in inner {
        render_element(&mut out, &with_effective_color(diagram, el), false);
    }

    // Activation bars go under the messages, so no arrowhead is hidden by one.
    for el in diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() == "activation")
    {
        render_element(&mut out, &with_effective_color(diagram, el), false);
    }

    let mut labels = String::new();
    for rel in &diagram.relationships {
        render_relationship(&mut out, &mut labels, diagram, rel, &anchors);
    }

    for el in &diagram.elements {
        // A lifeline's dashed line is a background layer, but its head (box or
        // actor figure with the name) is drawn on top like any element.
        let kind = el.kind.as_str();
        let background = is_background_kind(kind) && !is_lifeline_kind(kind);
        if background || kind == "activation" || containers.iter().any(|c| c.id == el.id) {
            continue;
        }
        render_element(&mut out, &with_effective_color(diagram, el), false);
    }
    out.push_str(&labels);

    out.push_str("</g>\n");
    if let Some(decor) = &decor {
        decor.render_overlay(&mut out, &place);
    }
    out.push_str("</svg>\n");
    out
}

/// Foreground elements that are the `parent` of another element, sorted by
/// nesting depth (outermost first) and then by document order.
fn container_draw_order(diagram: &Diagram) -> Vec<&Element> {
    let depth = |el: &Element| {
        let mut depth = 0usize;
        let mut parent = el.parent.as_deref();
        while let Some(id) = parent {
            depth += 1;
            if depth > diagram.elements.len() {
                break;
            }
            parent = diagram
                .elements
                .iter()
                .find(|other| other.id == id)
                .and_then(|other| other.parent.as_deref());
        }
        depth
    };
    let mut containers: Vec<(usize, usize, &Element)> = diagram
        .elements
        .iter()
        .enumerate()
        .filter(|(_, el)| {
            !is_background_kind(el.kind.as_str())
                && diagram
                    .elements
                    .iter()
                    .any(|child| child.parent.as_deref() == Some(el.id.as_str()))
        })
        .map(|(index, el)| (depth(el), index, el))
        .collect();
    containers.sort_by_key(|(depth, index, _)| (*depth, *index));
    containers.into_iter().map(|(_, _, el)| el).collect()
}

/// The fonts the canvas also loads (`ui/fonts`, SIL OFL 1.1), so a PNG looks
/// the same on every machine. Other scripts use the system fonts.
const FONTS: [&[u8]; 6] = [
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-Regular.ttf"),
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-Medium.ttf"),
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-Bold.ttf"),
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-SemiBoldItalic.ttf"),
    include_bytes!("../../flexuml-desktop/ui/fonts/Inter-BoldItalic.ttf"),
];

/// Scanning the system fonts takes about a tenth of a second, so one process
/// does it once. Fonts installed later are seen after a restart.
fn font_database() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    static DATABASE: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    DATABASE
        .get_or_init(|| {
            let mut fonts = resvg::usvg::fontdb::Database::new();
            for font in FONTS {
                fonts.load_font_data(font.to_vec());
            }
            fonts.load_system_fonts();
            std::sync::Arc::new(fonts)
        })
        .clone()
}

pub fn render_png(
    diagram: &Diagram,
    scale: f32,
    options: &ExportOptions,
) -> Result<Vec<u8>, String> {
    let svg = export_with(diagram, options);
    let options = resvg::usvg::Options {
        fontdb: font_database(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(&svg, &options)
        .map_err(|error| format!("cannot parse generated SVG: {error}"))?;
    let size = tree.size();
    const MAX_SIDE: f32 = 16000.0;
    let scale = scale
        .min(MAX_SIDE / size.width().max(1.0))
        .min(MAX_SIDE / size.height().max(1.0));
    let width = ((size.width() * scale).ceil() as u32).clamp(1, 16000);
    let height = ((size.height() * scale).ceil() as u32).clamp(1, 16000);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "cannot allocate PNG bitmap".to_owned())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|error| format!("cannot encode PNG: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::catalog::DiagramKind;

    #[test]
    fn wrap_text_truncation_keeps_leading_characters() {
        // max_chars = floor(80 / (12 * 0.56)) = 11; the second line is cut to
        // its first 10 characters plus an ellipsis, not shifted by one.
        let lines = flexuml_domain::text::wrap_lines(
            "alpha beta gamma delta epsilon zeta eta theta",
            80.0,
            12.0,
            2,
        );
        assert_eq!(
            lines,
            vec!["alpha beta".to_owned(), "gamma delt…".to_owned()]
        );
    }

    #[test]
    fn sequence_message_guard_is_shown() {
        let svg = export(&flexuml_samples::sample_diagram(DiagramKind::Sequence));
        assert!(svg.contains("[amount &gt; 0]"));
    }

    #[test]
    fn svg_contains_layout_and_labels() {
        let diagram = Diagram::new(DiagramKind::Class, "Orders")
            .with_elements([
                Element::with_catalog_size("a", "class", "Customer", 10.0, 20.0)
                    .with_attributes(["+ id: UUID"]),
                Element::with_catalog_size("b", "class", "Order", 320.0, 20.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")
                .with_label("places")
                .with_source_multiplicity("1")
                .with_target_multiplicity("0..*")
                .with_waypoint(180.0, 120.0)]);
        let svg = export(&diagram);
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Customer"));
        assert!(svg.contains("places"));
        assert!(svg.contains("0..*"));
        // Waypoint bends the route to y=120.
        // The bend is rounded, with the waypoint as its control point.
        assert!(svg.contains("Q 180 120 "));
    }

    #[test]
    fn communication_path_protocol_is_shown_in_label() {
        let diagram = Diagram::new(DiagramKind::Deployment, "Deploy")
            .with_elements([
                Element::with_catalog_size("a", "node", "Client", 10.0, 20.0),
                Element::with_catalog_size("b", "node", "Server", 320.0, 20.0),
            ])
            .with_relationships([Relationship::new("c1", "communication_path", "a", "b")
                .with_label("API")
                .with_prop("protocol", "HTTPS")
                .with_waypoint(180.0, 120.0)]);
        let svg = export(&diagram);
        assert!(svg.contains("API [HTTPS]"));
    }

    #[test]
    fn c4_uses_technology_is_shown_in_label() {
        let diagram = Diagram::new(DiagramKind::C4Container, "Shop")
            .with_elements([
                Element::with_catalog_size("a", "c4_container", "Web", 10.0, 20.0),
                Element::with_catalog_size("b", "c4_container", "Api", 320.0, 20.0),
            ])
            .with_relationships([Relationship::new("c1", "c4_uses", "a", "b")
                .with_label("Calls")
                .with_prop("technology", "JSON/HTTPS")
                .with_waypoint(180.0, 120.0)]);
        let svg = export(&diagram);
        assert!(svg.contains("Calls [JSON/HTTPS]"));
    }

    #[test]
    fn png_is_rendered() {
        let diagram =
            Diagram::new(DiagramKind::Class, "Orders").with_elements([Element::with_catalog_size(
                "a", "class", "Customer", 10.0, 20.0,
            )]);
        let png = render_png(&diagram, 1.0, &ExportOptions::default()).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn exports_every_sample_kind() {
        let samples = flexuml_samples::all_samples();
        for diagram in samples {
            let svg = export(&diagram);
            assert!(svg.contains("</svg>"), "failed for {:?}", diagram.kind);
        }
    }
}

#[cfg(test)]
mod component_details_tests {
    use super::*;
    use flexuml_domain::catalog::DiagramKind;

    fn diagram_with(element: Element) -> Diagram {
        Diagram::new(DiagramKind::Component, "components").with_elements([element])
    }

    #[test]
    fn component_details_compartment_is_drawn() {
        let svg = export(&diagram_with(
            Element::new("c", "component", "Billing", 0.0, 0.0, 230.0, 140.0)
                .with_attributes(["src/billing/invoice.rs", "owner: payments"]),
        ));
        assert!(svg.contains("src/billing/invoice.rs"));
        assert!(svg.contains("owner: payments"));
        assert!(svg.contains("font-size=\"11.5\""));
    }

    #[test]
    fn component_without_attributes_has_no_compartment() {
        let svg = export(&diagram_with(Element::new(
            "c",
            "component",
            "Billing",
            0.0,
            0.0,
            230.0,
            100.0,
        )));
        assert!(svg.contains("Billing"));
        assert!(!svg.contains("font-weight=\"450\""));
        assert!(!svg.contains("font-size=\"11.5\""));
    }

    #[test]
    fn png_of_large_canvas_is_clamped_with_matching_aspect() {
        let mut diagram = diagram_with(Element::new(
            "near",
            "component",
            "Near",
            0.0,
            0.0,
            230.0,
            140.0,
        ));
        diagram.elements.push(Element::new(
            "far",
            "component",
            "Far",
            60000.0,
            0.0,
            230.0,
            140.0,
        ));
        let svg = export(&diagram);
        let attr = |name: &str| -> f64 {
            let start = svg.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
            let end = start + svg[start..].find('"').unwrap();
            svg[start..end].parse().unwrap()
        };
        let (svg_w, svg_h) = (attr("width"), attr("height"));
        let png = render_png(&diagram, 2.0, &ExportOptions::default()).unwrap();
        let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!(w, 16000);
        assert!(h <= 16000);
        let expected_h = svg_h * 16000.0 / svg_w;
        assert!(
            (f64::from(h) - expected_h).abs() <= 2.0,
            "h={h} expected={expected_h}"
        );
    }

    #[test]
    fn forbidden_xml_characters_are_dropped() {
        let mut diagram = diagram_with(Element::new(
            "c",
            "component",
            "Bad\u{2}Name",
            0.0,
            0.0,
            230.0,
            100.0,
        ));
        diagram.title = "Ti\u{1}tle\u{FFFE}".into();
        let svg = export(&diagram);
        assert!(svg.chars().all(is_xml_char));
        assert!(svg.contains("BadName"));
        assert!(svg.contains("Title"));
    }

    #[test]
    fn compartment_attribute_is_truncated_like_the_checks() {
        let long = "y".repeat(120);
        let svg = export(&diagram_with(
            Element::new("c", "component", "Billing", 0.0, 0.0, 230.0, 140.0)
                .with_attributes([long.as_str()]),
        ));
        assert!(!svg.contains(&long));
        assert!(svg.contains('…'));
    }

    #[test]
    fn interface_label_wraps_on_several_lines() {
        let svg = export(&diagram_with(Element::new(
            "i",
            "provided_interface",
            "Invoice settlement refund notification",
            0.0,
            0.0,
            110.0,
            96.0,
        )));
        assert!(svg.contains("font-size=\"12.5\""));
        assert!(svg.contains(">Invoice<"));
        assert!(svg.matches("font-size=\"12.5\"").count() >= 3);
    }

    fn class_diagram() -> Diagram {
        Diagram::new(DiagramKind::Class, "t")
            .with_elements([
                Element::new("p", "package", "P", 0.0, 0.0, 400.0, 300.0).with_color("#ff0000"),
                Element::new("i", "interface", "Payable", 20.0, 40.0, 160.0, 90.0).with_parent("p"),
                Element::new("a", "class", "Base", 220.0, 40.0, 160.0, 90.0)
                    .with_prop("abstract", "true"),
                Element::new("c", "class", "Plain", 500.0, 40.0, 160.0, 90.0),
            ])
            .with_relationships([
                Relationship::new("r1", "realization", "i", "a"),
                Relationship::new("r2", "dependency", "c", "a"),
            ])
    }

    #[test]
    fn colours_are_inherited_and_plain_diagrams_have_none() {
        let svg = export(&class_diagram());
        assert!(svg.contains("stroke=\"#ff0000\""));
        let mut plain = class_diagram();
        plain.element_mut("p").unwrap().color = None;
        let svg = export(&plain);
        assert!(!svg.contains("#ff0000"));
        // Relationship from a child of the coloured package uses its colour.
        let mut d = class_diagram();
        d.relationships
            .push(Relationship::new("r3", "association", "i", "c").with_color("#00aa00"));
        let svg = export(&d);
        assert!(svg.contains("stroke=\"#00aa00\""));
    }

    #[test]
    fn abstraction_notation_follows_uml() {
        let svg = export(&class_diagram());
        assert!(svg.contains("«interface»"));
        let base = svg.find(">Base<").unwrap();
        assert!(svg[..base]
            .rfind("<text")
            .map(|i| svg[i..base].contains("font-style=\"italic\""))
            .unwrap());
        let plain = svg.find(">Plain<").unwrap();
        assert!(!svg[svg[..plain].rfind("<text").unwrap()..plain].contains("italic"));
    }

    #[test]
    fn realization_is_dashed_with_hollow_triangle_and_dependency_has_open_arrow() {
        let svg = export(&class_diagram());
        assert!(svg.matches("stroke-dasharray=\"7 5\"").count() >= 2);
        assert!(svg.contains("<polygon") && svg.contains("fill=\"#ffffff\" stroke="));
        assert!(svg.contains("stroke-linecap=\"round\"/>"));
    }

    #[test]
    fn include_and_extend_are_dashed() {
        for kind in ["include", "extend"] {
            let d = Diagram::new(DiagramKind::UseCase, "t")
                .with_elements([
                    Element::new("a", "use_case", "A", 0.0, 0.0, 160.0, 60.0),
                    Element::new("b", "use_case", "B", 300.0, 0.0, 160.0, 60.0),
                ])
                .with_relationships([Relationship::new("r1", kind, "a", "b")]);
            let svg = export(&d);
            assert!(
                svg.contains("stroke-dasharray=\"7 5\""),
                "{kind} must be dashed"
            );
        }
    }

    #[test]
    fn relationship_line_weight_sets_stroke_width_and_marker_size() {
        let d = Diagram::new(DiagramKind::Component, "t")
            .with_elements([
                Element::new("a", "package", "A", 0.0, 0.0, 300.0, 200.0),
                Element::new("a1", "component", "A1", 10.0, 10.0, 80.0, 40.0).with_parent("a"),
                Element::new("a2", "component", "A2", 150.0, 60.0, 80.0, 40.0).with_parent("a"),
                Element::new("x", "component", "X", 600.0, 60.0, 80.0, 40.0),
            ])
            .with_relationships([
                Relationship::new("r1", "dependency", "a1", "a2"),
                Relationship::new("r2", "dependency", "a1", "x").with_line_weight(LineWeight::Bold),
            ]);
        let svg = export(&d);
        assert!(
            svg.contains("stroke-width=\"1.3\" stroke-linejoin"),
            "thin intra-container edge"
        );
        assert!(
            svg.contains("stroke-width=\"2.6\" stroke-linejoin"),
            "bold explicit edge"
        );
    }
}
