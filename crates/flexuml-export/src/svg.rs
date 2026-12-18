//! Export diagrams to SVG and PNG, preserving the FlexUML layout.
//!
//! The SVG renderer mirrors the geometry used by the desktop canvas: element
//! positions and sizes are taken verbatim from the model, and relationships
//! follow the same orthogonal routing (including user waypoints).

use std::fmt::Write as _;

use flexuml_application::ExportOptions;

use crate::decor::{Decor, Placement};

use flexuml_domain::{
    find_relationship, relationship_points, Diagram, DiagramKind, Element, LineWeight, Point,
    Relationship,
};

const PAD: f64 = 40.0;
const BG: &str = "#f8fafc";
const SURFACE: &str = "#ffffff";
const INK: &str = "#0f172a";
const MUTED: &str = "#64748b";
const BORDER: &str = "#cbd5e1";
const EDGE: &str = "#475569";
const ACCENT: &str = "#4f46e5";
const ACCENT_SOFT: &str = "#e0e7ff";
const NOTE: &str = "#fef9c3";
const NOTE_BORDER: &str = "#ca8a04";
const ACTOR: &str = "#334155";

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

fn safe_color(color: &Option<String>, fallback: &str) -> String {
    color
        .as_deref()
        .and_then(flexuml_domain::normalize_color)
        .unwrap_or_else(|| fallback.to_owned())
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
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\" font-family=\"Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif\">{}</text>",
            num(cx),
            num(y + index as f64 * line_height),
            anchor,
            num(size),
            weight,
            fill,
            esc(line)
        );
    }
}

fn is_dark(hex: &str) -> bool {
    let value = hex.trim_start_matches('#');
    let expanded = if value.len() == 3 {
        value.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        value.to_owned()
    };
    if expanded.len() < 6 {
        return true;
    }
    let Ok(number) = u32::from_str_radix(&expanded[..6], 16) else {
        return true;
    };
    let r = ((number >> 16) & 255) as f64 / 255.0;
    let g = ((number >> 8) & 255) as f64 / 255.0;
    let b = (number & 255) as f64 / 255.0;
    0.299 * r + 0.587 * g + 0.114 * b < 0.62
}

// ---------------------------------------------------------------------------
// Elements
// ---------------------------------------------------------------------------

fn render_element(out: &mut String, el: &Element) {
    let x = el.x;
    let y = el.y;
    let w = el.width;
    let h = el.height;
    let stroke_color = safe_color(&el.color, BORDER);
    let tint = safe_color(&el.color, ACCENT);
    match el.kind.as_str() {
        "architecture_boundary" | "graph_group" => {
            let dash = if el.kind.as_str() == "graph_group" {
                ""
            } else {
                " stroke-dasharray=\"8 5\""
            };
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"18\" fill=\"{}\" fill-opacity=\"0.05\" stroke=\"{}\" stroke-opacity=\"0.7\" stroke-width=\"1.5\"{dash}/>",
                num(x), num(y), num(w), num(h), tint, tint
            );
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + 16.0,
                y + 24.0,
                14.5,
                700,
                "start",
                &tint,
                18.5,
            );
        }
        "state_region" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.1\" stroke-dasharray=\"6 5\"/>",
                num(x), num(y), num(w), num(h), BORDER
            );
            if !el.name.trim().is_empty() {
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-size=\"10.5\" font-weight=\"600\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">region: {}</text>",
                    num(x + 10.0), num(y + 15.0), MUTED, esc(&flexuml_domain::text::block_lines(el, "name").concat())
                );
            }
        }
        "activation" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                num(x), num(y), num(w.max(10.0)), num(h), ACCENT_SOFT, ACCENT
            );
        }
        "system_boundary" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"16\" fill=\"{}\" fill-opacity=\"0.055\" stroke=\"{}\" stroke-opacity=\"0.55\" stroke-width=\"1.5\"/>",
                num(x), num(y), num(w), num(h), tint, tint
            );
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(
                out,
                &lines,
                x + 16.0,
                y + 22.0,
                15.0,
                700,
                "start",
                &tint,
                19.0,
            );
        }
        "partition" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"16\" fill=\"{}\" fill-opacity=\"0.035\" stroke=\"{}\" stroke-width=\"1.5\" stroke-dasharray=\"6 5\"/>",
                num(x), num(y), num(w), num(h), tint, tint
            );
            if !el.name.trim().is_empty() {
                let tw = (w - 24.0).min((el.name.len() as f64 * 7.4 + 48.0).max(64.0));
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"26\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                    num(x + 12.0), num(y + 10.0), num(tw), tint, tint
                );
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-size=\"12.5\" font-weight=\"700\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                    num(x + 22.0), num(y + 28.0), tint, esc(&el.name)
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
            let tab_w = ((op.len() as f64) * 8.0 + 20.0).max(46.0);
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{}\" fill-opacity=\"0.55\" stroke=\"{}\" stroke-width=\"1.4\"/>",
                num(x), num(y), num(w), num(h), SURFACE, tint
            );
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} L {} {} H {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                num(x), num(y), num(x + tab_w), num(y + 16.0), num(x + tab_w - 8.0), num(y + 24.0), num(x), ACCENT_SOFT, tint
            );
            let _ = write!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" font-weight=\"800\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num(x + (tab_w - 6.0) / 2.0), num(y + 16.0), tint, esc(&op)
            );
            if !el.name.trim().is_empty() && el.parent.is_none() {
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-size=\"11\" font-weight=\"600\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                    num(x + tab_w + 10.0), num(y + 16.0), INK, esc(&flexuml_domain::text::block_lines(el, "name").concat())
                );
            }
            let mut cursor = y + 38.0;
            for branch in &flexuml_domain::text::block_lines(el, "branch") {
                if cursor > y + h - 8.0 {
                    break;
                }
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-size=\"10.5\" font-weight=\"600\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                    num(x + 12.0), num(cursor), MUTED, esc(branch)
                );
                cursor += 15.0;
            }
        }
        kind if is_lifeline_kind(kind) => {
            let hh = lifeline_height(el);
            if kind == "actor_lifeline" {
                let cx = x + w / 2.0;
                let _ = write!(
                    out,
                    "<g fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><circle cx=\"{}\" cy=\"{}\" r=\"8\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/></g>",
                    ACTOR, num(cx), num(y + 9.0), num(cx), num(y + 17.0), num(cx), num(y + 38.0),
                    num(cx - 14.0), num(y + 25.0), num(cx + 14.0), num(y + 25.0),
                    num(cx), num(y + 38.0), num(cx - 11.0), num(y + 52.0),
                    num(cx), num(y + 38.0), num(cx + 11.0), num(y + 52.0)
                );
                let lines = flexuml_domain::text::name_lines(el);
                text_lines(out, &lines, cx, y + 66.0, 12.5, 700, "middle", &tint, 15.5);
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
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                    num(x), num(y), num(w), num(hh), SURFACE, stroke_color
                );
                if !stereo.is_empty() {
                    let _ =
                        write!(
                        out,
                        "<path d=\"M {} {} H {} V {} H {} Z\" fill=\"{}\" fill-opacity=\"0.16\"/>",
                        num(x), num(y), num(x + w), num(y + 22.0), num(x), tint
                    );
                    let _ = write!(
                        out,
                        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"9.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
                        num(x + w / 2.0), num(y + 15.0), tint, esc(&stereo)
                    );
                    let lines = flexuml_domain::text::name_lines(el);
                    text_lines(
                        out,
                        &lines,
                        x + w / 2.0,
                        y + 36.0,
                        12.5,
                        700,
                        "middle",
                        &tint,
                        16.0,
                    );
                } else {
                    let lines = flexuml_domain::text::name_lines(el);
                    let base = y + 27.0 - (lines.len().saturating_sub(1) as f64) * 7.5 - 4.0;
                    text_lines(
                        out,
                        &lines,
                        x + w / 2.0,
                        base,
                        13.0,
                        700,
                        "middle",
                        &tint,
                        15.8,
                    );
                }
            }
        }
        "note" => {
            let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} L {} {} V {} H {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"/>",
                num(x), num(y), num(x + w - fold), num(x + w), num(y + fold), num(y + h), num(x), NOTE, NOTE_BORDER
            );
            let _ =
                write!(
                out,
                "<path d=\"M {} {} V {} H {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                num(x + w - fold), num(y), num(y + fold), num(x + w), NOTE_BORDER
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
                INK,
                16.5,
            );
        }
        "package" | "profile" => {
            let tab_w = (w * 0.46).min(118.0);
            let tab_h = 17.0;
            let _ = write!(
                out,
                "<path d=\"M {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} L {} {} H {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                num(x), num(y + 8.0), num(y + tab_h - 6.0), num(x), num(y), num(x + 8.0), num(y),
                num(x + tab_w - 8.0), num(x + tab_w), num(y), num(x + tab_w + 5.0), num(y + 7.0),
                num(x + tab_w + 8.0), num(y + tab_h), num(x), ACCENT_SOFT, stroke_color
            );
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} Q {} {} {} {} H {} Q {} {} {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                num(x), num(y + tab_h), num(x + w), num(y + h - 12.0), num(x + w), num(y + h),
                num(x + w - 12.0), num(y + h), num(x + 12.0), num(x), num(y + h), num(x),
                num(y + h - 12.0), SURFACE, stroke_color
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
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
                    num(x + w / 2.0), num(y + tab_h + 19.0), tint, esc(&stereo)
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
                &tint,
                17.3,
            );
            let mut cursor = name_y + (lines.len().saturating_sub(1) as f64) * 17.3 + 15.0;
            for attr in flexuml_domain::text::block_lines(el, "attribute") {
                if cursor > y + h - 4.0 {
                    break;
                }
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" font-size=\"11\" font-weight=\"450\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                    num(x + 12.0), num(cursor), INK, esc(&attr)
                );
                cursor += flexuml_domain::text::PACKAGE_ATTR_LINE_H;
            }
        }
        "actor" => {
            let cx = x + w / 2.0;
            let top = y + 6.0;
            let _ = write!(
                out,
                "<g fill=\"none\" stroke=\"{}\" stroke-width=\"2.1\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><circle cx=\"{}\" cy=\"{}\" r=\"10.5\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/></g>",
                ACTOR, num(cx), num(top + 11.0), num(cx), num(top + 21.5), num(cx), num(top + 48.0),
                num(cx - 18.0), num(top + 31.0), num(cx + 18.0), num(top + 31.0),
                num(cx), num(top + 48.0), num(cx - 14.0), num(top + 66.0),
                num(cx), num(top + 48.0), num(cx + 14.0), num(top + 66.0)
            );
            let lines = flexuml_domain::text::name_lines(el);
            text_lines(out, &lines, cx, y + 82.0, 12.5, 600, "middle", INK, 15.6);
        }
        "use_case" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let _ = write!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(cx), num(cy), num(w / 2.0), num(h / 2.0), SURFACE, tint
            );
            let lines = flexuml_domain::text::name_lines(el);
            let base = cy + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.2 - 4.0;
            text_lines(out, &lines, cx, base, 12.5, 600, "middle", &tint, 16.2);
        }
        "initial_node" | "initial_pseudo" => {
            let rad = (w.min(h) / 2.0 - 3.0).max(4.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                num(x + w / 2.0), num(y + h / 2.0), num(rad), INK, INK
            );
        }
        "final_node" | "final_state" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let ro = (w.min(h) / 2.0 - 3.0).max(6.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/><circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>",
                num(cx), num(cy), num(ro), SURFACE, INK, num(cx), num(cy), num(ro * 0.56), INK
            );
        }
        "flow_final_node" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let ro = (w.min(h) / 2.0 - 3.0).max(6.0);
            let k = ro * 0.7 / 1.4;
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/><path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"{}\" stroke-width=\"1.9\" stroke-linecap=\"round\"/>",
                num(cx), num(cy), num(ro), SURFACE, INK,
                num(cx - k), num(cy - k), num(cx + k), num(cy + k),
                num(cx + k), num(cy - k), num(cx - k), num(cy + k), INK
            );
        }
        "decision_node" | "merge_node" | "choice_pseudo" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let stroke = if el.kind.as_str() == "choice_pseudo" {
                stroke_color.clone()
            } else {
                tint.clone()
            };
            let _ = write!(
                out,
                "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>",
                num(cx), num(y + 2.0), num(x + w - 2.0), num(cy), num(cx), num(y + h - 2.0), num(x + 2.0), num(cy),
                SURFACE, stroke
            );
            if !el.name.trim().is_empty() {
                let lines = flexuml_domain::text::name_lines(el);
                let base = cy + 4.0 - (lines.len().saturating_sub(1) as f64) * 6.5 - 4.0;
                text_lines(out, &lines, cx, base, 11.0, 600, "middle", &tint, 13.2);
            }
        }
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\"/>",
                num(x),
                num(y),
                num(w),
                num(h.max(8.0)),
                num(6.0_f64.min(h / 2.0)),
                INK
            );
        }
        "history_pseudo" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let rad = (w.min(h) / 2.0 - 3.0).max(6.0);
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"13\" font-weight=\"700\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">H</text>",
                num(cx), num(cy), num(rad), SURFACE, INK, num(cx), num(cy + 5.0), INK
            );
        }
        "action" | "send_signal" | "accept_event" => {
            let stroke = tint.clone();
            match el.kind.as_str() {
                "send_signal" => {
                    let _ = write!(
                        out,
                        "<path d=\"M {} {} H {} L {} {} L {} {} H {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                        num(x + 6.0), num(y), num(x + w - 18.0), num(x + w), num(y + h / 2.0),
                        num(x + w - 18.0), num(y + h), num(x + 6.0),
                        SURFACE, stroke
                    );
                }
                "accept_event" => {
                    let _ = write!(
                        out,
                        "<path d=\"M {} {} H {} V {} H {} L {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>",
                        num(x), num(y), num(x + w), num(y + h), num(x), num(x + 16.0), num(y + h / 2.0),
                        SURFACE, stroke
                    );
                }
                _ => {
                    let _ = write!(
                        out,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                        num(x), num(y), num(w), num(h), num((h / 2.0).min(18.0)), SURFACE, stroke
                    );
                }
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
            let base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.2 / 2.0 - 4.0;
            if !stereo.trim().is_empty() {
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"9.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
                    num(x + w / 2.0), num(base - 11.0), tint, esc(&stereo)
                );
            }
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                600,
                "middle",
                &tint,
                16.2,
            );
        }
        "object_node" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                num(x), num(y), num(w), num(h), SURFACE, stroke_color
            );
            let lines = flexuml_domain::text::name_lines(el);
            let base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.0 - 4.0;
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                600,
                "middle",
                &tint,
                16.0,
            );
        }
        "interaction_use" => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                num(x), num(y), num(w), num(h), SURFACE, stroke_color
            );
            let _ = write!(
                out,
                "<path d=\"M {} {} H {} V {} H {} L {} {} Z\" fill=\"{}\" fill-opacity=\"0.9\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                num(x), num(y), num(x + 34.0), num(y + 19.0), num(x + 9.0), num(x), num(y + 20.0), ACCENT_SOFT, ACCENT
            );
            let _ = write!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"700\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">ref</text>",
                num(x + 17.0), num(y + 13.5), ACCENT
            );
            let lines = flexuml_domain::text::name_lines(el);
            let base = y + h / 2.0 + 2.0 - (lines.len().saturating_sub(1) as f64) * 8.0 - 4.0;
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                600,
                "middle",
                &tint,
                16.0,
            );
        }
        "component"
        | "provided_interface"
        | "required_interface"
        | "port"
        | "artifact"
        | "node"
        | "device"
        | "execution_environment"
        | "container"
        | "process"
        | "structured_classifier"
        | "part" => {
            render_generic_box(out, el, &stroke_color, &tint);
        }
        "c4_person" | "c4_system" | "c4_external_system" | "c4_container" | "c4_component"
        | "c4_code" | "c4_database" => {
            render_card(out, el, &stroke_color, &tint);
        }
        "dfd_process" => {
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let _ = write!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(cx), num(cy), num(w / 2.0), num(h / 2.0), SURFACE, tint
            );
            let lines = flexuml_domain::text::name_lines(el);
            let base = cy + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.0 - 4.0;
            text_lines(out, &lines, cx, base, 12.5, 700, "middle", &tint, 16.0);
        }
        "dfd_data_store" => {
            let _ =
                write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"none\"/>",
                num(x + 22.0), num(y), num(w - 22.0), num(h), SURFACE
            );
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(x + 22.0), num(y), num(x + w), num(y), tint,
                num(x + 22.0), num(y + h), num(x + w), num(y + h), tint
            );
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(x + 22.0), num(y), num(x + 22.0), num(y + h), tint
            );
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(x + w), num(y), num(x + w), num(y + h), tint
            );
            let lines = flexuml_domain::text::name_lines(el);
            let base = y + h / 2.0 + 4.0 - (lines.len().saturating_sub(1) as f64) * 7.8 - 4.0;
            text_lines(
                out,
                &lines,
                x + (w + 22.0) / 2.0,
                base,
                12.5,
                700,
                "middle",
                &tint,
                15.8,
            );
        }
        "dfd_external_entity" | "dag_input" | "dag_node" | "dag_output" => {
            let rx = if matches!(el.kind.as_str(), "dag_input" | "dag_output") {
                (h / 2.0).min(24.0)
            } else {
                6.0
            };
            let fill = if matches!(el.kind.as_str(), "dag_input" | "dag_output") {
                "url(#none)"
            } else {
                SURFACE
            };
            let fill = if fill == "url(#none)" { SURFACE } else { fill };
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                num(x), num(y), num(w), num(h), num(rx), fill, tint
            );
            let stereotype = match el.kind.as_str() {
                "dfd_external_entity" => "external entity",
                "dag_input" => "input",
                "dag_output" => "output",
                _ => "",
            };
            let lines = flexuml_domain::text::name_lines(el);
            let mut base = y + h / 2.0 + 4.0 - (lines.len().saturating_sub(1) as f64) * 7.8 - 4.0;
            if !stereotype.is_empty() {
                let _ = write!(
                    out,
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"9.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{stereotype}»</text>",
                    num(x + w / 2.0), num(base - 13.0), tint
                );
                base += 3.0;
            }
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                700,
                "middle",
                &tint,
                15.8,
            );
        }
        "graph_node" => {
            let shape = el.props.get("shape").map(String::as_str).unwrap_or("box");
            let fill = safe_color(&el.color, ACCENT);
            let fill_opacity = if el.color.is_some() { "0.15" } else { "0.07" };
            let stroke = if el.color.is_some() { &fill } else { &tint };
            match shape {
                "hexagon" => {
                    let inset = (h * 0.28).min(w * 0.22);
                    let _ = write!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{} {},{} {},{} {},{} \" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>",
                        num(x + inset), num(y),
                        num(x + w - inset), num(y),
                        num(x + w), num(y + h / 2.0),
                        num(x + w - inset), num(y + h),
                        num(x + inset), num(y + h),
                        num(x), num(y + h / 2.0),
                        fill
                    );
                }
                "diamond" => {
                    let _ = write!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>",
                        num(x + w / 2.0), num(y),
                        num(x + w), num(y + h / 2.0),
                        num(x + w / 2.0), num(y + h),
                        num(x), num(y + h / 2.0),
                        fill
                    );
                }
                "ellipse" | "circle" => {
                    let _ = write!(
                        out,
                        "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\"/>",
                        num(x + w / 2.0), num(y + h / 2.0), num(w / 2.0), num(h / 2.0), fill
                    );
                }
                "rounded" | "pill" => {
                    let _ = write!(
                        out,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\"/>",
                        num(x), num(y), num(w), num(h), num((h / 2.0).min(30.0)), fill
                    );
                }
                "parallelogram" => {
                    let skew = (h * 0.32).min(w * 0.2);
                    let _ = write!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\"/>",
                        num(x + skew), num(y),
                        num(x + w), num(y),
                        num(x + w - skew), num(y + h),
                        num(x), num(y + h),
                        fill
                    );
                }
                _ => {
                    let _ = write!(
                        out,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{}\" fill-opacity=\"{fill_opacity}\" stroke=\"{stroke}\" stroke-width=\"1.6\"/>",
                        num(x), num(y), num(w), num(h), fill
                    );
                }
            }
            let lines = flexuml_domain::text::name_lines(el);
            let base = y + h / 2.0 + 4.0 - (lines.len().saturating_sub(1) as f64) * 7.8 - 4.0;
            let text_fill = if el.color.is_some() && is_dark(&fill) {
                "#ffffff"
            } else {
                INK
            };
            let text_fill = if shape == "diamond" { &tint } else { text_fill };
            text_lines(
                out,
                &lines,
                x + w / 2.0,
                base,
                12.5,
                700,
                "middle",
                text_fill,
                15.8,
            );
        }
        "state" | "composite_state" => {
            render_state(out, el, &stroke_color, &tint);
        }
        "class" | "interface" | "abstract_class" | "enum" | "object" | "stereotype"
        | "metaclass" => {
            render_card(out, el, &stroke_color, &tint);
        }
        _ => {
            render_generic_box(out, el, &stroke_color, &tint);
        }
    }
}

fn render_card(out: &mut String, el: &Element, stroke_color: &str, tint: &str) {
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
        36.0_f64
    } else {
        46.0_f64
    }
    .min(h);
    let rx = 12.0_f64.min(h / 2.0);
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        num(x), num(y), num(w), num(h), num(rx), SURFACE, stroke_color
    );
    if el.color.is_some() {
        let _ = write!(
            out,
            "<path d=\"M {} {} Q {} {} {} {} H {} Q {} {} {} {} V {} H {} Z\" fill=\"{}\" fill-opacity=\"0.14\"/>",
            num(x), num(y + rx), num(x), num(y), num(x + rx), num(y),
            num(x + w - rx), num(x + w), num(y), num(x + w), num(y + rx), num(y + header_h), num(x), tint
        );
    } else {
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
            num(y + header_h),
            num(x),
            ACCENT_SOFT
        );
    }
    let _ = write!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
        num(x),
        num(y + header_h),
        num(x + w),
        num(y + header_h),
        BORDER
    );
    if !stereo.is_empty() {
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
            num(x + w / 2.0), num(y + 15.5), tint, esc(&stereo)
        );
    }
    let name_y = if stereo.is_empty() {
        y + 24.0
    } else {
        y + 34.0
    };
    let lines = flexuml_domain::text::name_lines(el);
    if !lines.is_empty() {
        let italic = if el.is_abstract() {
            " font-style=\"italic\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"13.5\" font-weight=\"700\" fill=\"{}\"{} font-family=\"Inter, system-ui, sans-serif\">{}</text>",
            num(x + w / 2.0), num(name_y), tint, italic, esc(&lines[0])
        );
    }
    let attrs: Vec<&str> = el
        .attributes
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let methods: Vec<&str> = if kind == "enum" {
        Vec::new()
    } else {
        el.methods
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let mut cursor = y + header_h + 16.0;
    let bottom = y + h - 6.0;
    let step = 16.5;
    let attr_lines = flexuml_domain::text::block_lines(el, "attribute");
    let method_lines = flexuml_domain::text::block_lines(el, "operation");
    for attr in &attr_lines {
        if cursor > bottom {
            break;
        }
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"12\" font-weight=\"450\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
            num(x + 13.0), num(cursor), INK, esc(attr)
        );
        cursor += step;
    }
    if !attrs.is_empty() && !methods.is_empty() && cursor + 2.0 < bottom {
        cursor += 1.0;
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            num(x),
            num(cursor - 8.0),
            num(x + w),
            num(cursor - 8.0),
            BORDER
        );
        cursor += 9.0;
    }
    for method in &method_lines {
        if cursor > bottom {
            break;
        }
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"12\" font-weight=\"450\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
            num(x + 13.0), num(cursor), INK, esc(method)
        );
        cursor += step;
    }
}

fn render_state(out: &mut String, el: &Element, stroke_color: &str, tint: &str) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let rx = (if el.kind.as_str() == "composite_state" {
        18.0_f64
    } else {
        16.0_f64
    })
    .min(h / 2.0);
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        num(x), num(y), num(w), num(h), num(rx), SURFACE, stroke_color
    );
    let attrs: Vec<&str> = el
        .attributes
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let stereo = el.stereotype.clone().unwrap_or_default();
    let composite = el.kind.as_str() == "composite_state";
    if composite || !attrs.is_empty() || !stereo.trim().is_empty() {
        let header = if composite { 30.0 } else { 32.0 };
        let _ = write!(
            out,
            "<path d=\"M {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} V {} H {} Z\" fill=\"{}\" fill-opacity=\"0.12\"/>",
            num(x), num(y + header), num(y + rx), num(x), num(y), num(x + rx), num(y),
            num(x + w - rx), num(x + w), num(y), num(x + w), num(y + rx), num(y + header), num(x), tint
        );
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            num(x),
            num(y + header),
            num(x + w),
            num(y + header),
            BORDER
        );
        let lines = flexuml_domain::text::name_lines(el);
        let anchor = if composite { "start" } else { "middle" };
        let tx = if composite { x + 14.0 } else { x + w / 2.0 };
        let name_y = if composite {
            y + 20.0
        } else if !stereo.trim().is_empty() {
            y + 13.0
        } else {
            y + 21.5
        };
        if !stereo.trim().is_empty() && !composite {
            let _ = write!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"9.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
                num(x + w / 2.0), num(y + 12.0), tint, esc(&stereo)
            );
        }
        text_lines(out, &lines, tx, name_y, 13.0, 700, anchor, tint, 16.0);
        let attr_lines = flexuml_domain::text::block_lines(el, "attribute");
        let mut cursor = y + 48.0;
        for attr in &attr_lines {
            if cursor > y + h - 6.0 {
                break;
            }
            let _ = write!(
                out,
                "<text x=\"{}\" y=\"{}\" font-size=\"11.5\" font-weight=\"450\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num(x + 13.0), num(cursor), INK, esc(attr)
            );
            cursor += 16.0;
        }
    } else {
        let lines = flexuml_domain::text::name_lines(el);
        let base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.2 - 4.0;
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            base,
            13.0,
            700,
            "middle",
            tint,
            16.6,
        );
    }
}

/// Component with a details compartment: optional stereotype, the name at the
/// body top, a separator and the attribute lines. The geometry mirrors
/// `flexuml_domain::text::content_height` and `componentMarkup` in shapes.js.
fn render_component_details(out: &mut String, el: &Element, attrs: &[String], tint: &str) {
    use flexuml_domain::text::{
        COMPARTMENT_GAP, COMPARTMENT_LINE_H, COMPONENT_HEADER_H, COMPONENT_NAME_FIRST,
        COMPONENT_NAME_LINE_H, COMPONENT_STEREO_OFFSET,
    };
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let stereo = el.stereotype.as_deref().map(str::trim).unwrap_or("");
    let mut top = COMPONENT_HEADER_H;
    if !stereo.is_empty() {
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
            num(x + w / 2.0), num(y + top + 14.0), tint, esc(stereo)
        );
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
        tint,
        COMPONENT_NAME_LINE_H,
    );
    let separator =
        first + (names.len().max(1) as f64 - 1.0) * COMPONENT_NAME_LINE_H + COMPARTMENT_GAP;
    let _ = write!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
        num(x),
        num(separator),
        num(x + w),
        num(separator),
        BORDER
    );
    let bottom = y + h - 6.0;
    let mut baseline = separator + COMPARTMENT_LINE_H;
    for attr in attrs {
        if baseline > bottom {
            break;
        }
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"11.5\" font-weight=\"450\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
            num(x + 13.0), num(baseline), INK, esc(attr)
        );
        baseline += COMPARTMENT_LINE_H;
    }
}

fn render_generic_box(out: &mut String, el: &Element, stroke_color: &str, tint: &str) {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let kind = el.kind.as_str();
    if matches!(
        kind,
        "node" | "device" | "execution_environment" | "container" | "process"
    ) {
        let d = 13.0_f64.min(w / 6.0).min(h / 6.0);
        let _ = write!(
            out,
            "<path d=\"M {} {} L {} {} H {} L {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            num(x), num(y + d), num(x + d), num(y), num(x + w), num(x + w - d), num(y + d), ACCENT_SOFT, BORDER
        );
        let _ = write!(
            out,
            "<path d=\"M {} {} L {} {} V {} L {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            num(x + w - d), num(y + d), num(x + w), num(y), num(y + h - d), num(x + w - d), num(y + h), ACCENT_SOFT, BORDER
        );
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            num(x), num(y + d), num(w - d), num(h - d), SURFACE, stroke_color
        );
        let stereo = el.stereotype.clone().unwrap_or_else(|| match kind {
            "device" => "device".to_owned(),
            "execution_environment" => "executionEnvironment".to_owned(),
            "container" => "container".to_owned(),
            "process" => "process".to_owned(),
            _ => String::new(),
        });
        let lines = flexuml_domain::text::name_lines(el);
        let mut base = y + d + (h - d) / 2.0 + (if stereo.is_empty() { 1.0 } else { 5.0 })
            - (lines.len().saturating_sub(1) as f64) * 8.5
            - 4.0;
        if !stereo.trim().is_empty() {
            // Keep the first name line clear of the stereotype line above it.
            base = base.max(y + d + 33.0);
            let _ = write!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
                num(x + (w - d) / 2.0), num(y + d + 18.0), tint, esc(&stereo)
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
            tint,
            17.0,
        );
        return;
    }
    if kind == "component" {
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            num(x), num(y), num(w), num(h), SURFACE, stroke_color
        );
        let _ = write!(
            out,
            "<path d=\"M {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} V {} H {} Z\" fill=\"{}\" fill-opacity=\"0.16\"/>",
            num(x), num(y + 30.0), num(y + 12.0), num(x), num(y), num(x + 12.0), num(y),
            num(x + w - 12.0), num(x + w), num(y), num(x + w), num(y + 12.0), num(y + 30.0), num(x), ACCENT_SOFT
        );
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            num(x),
            num(y + 30.0),
            num(x + w),
            num(y + 30.0),
            BORDER
        );
        let ix = x + w - 30.0;
        let iy = y + 8.0;
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"18\" height=\"22\" rx=\"2.5\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"/>",
            num(ix), num(iy), SURFACE, tint
        );
        let attrs = flexuml_domain::text::block_lines(el, "attribute");
        if !attrs.is_empty() {
            render_component_details(out, el, &attrs, tint);
            return;
        }
        let lines = flexuml_domain::text::name_lines(el);
        let base =
            y + 30.0 + (h - 30.0) / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.5 - 4.0;
        text_lines(
            out,
            &lines,
            x + (w - 24.0) / 2.0,
            base,
            13.5,
            700,
            "middle",
            tint,
            17.2,
        );
        return;
    }
    if kind == "provided_interface" || kind == "required_interface" {
        let cx = x + w / 2.0;
        let cy = y + 30.0_f64.min(h * 0.36);
        let rad = 18.0_f64.min(w / 4.0).min(h / 4.0);
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"{} />",
            num(cx), num(cy), num(rad), SURFACE, tint,
            if kind == "required_interface" { " stroke-dasharray=\"5 4\"" } else { "" }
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
            INK,
            flexuml_domain::text::INTERFACE_LABEL_LINE_H,
        );
        return;
    }
    if kind == "port" {
        let size = 22.0_f64.min(w - 8.0).min(h - 20.0).max(8.0);
        let px = x + w / 2.0 - size / 2.0;
        let py = y + 7.0;
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"1.5\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>",
            num(px), num(py), num(size), num(size), ACCENT_SOFT, tint,
            num(px + size * 0.3), num(py + size * 0.3), num(size * 0.4), num(size * 0.4), tint
        );
        let lines = flexuml_domain::text::name_lines(el);
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            py + size + 13.0,
            11.0,
            600,
            "middle",
            INK,
            13.8,
        );
        return;
    }
    if kind == "artifact" {
        let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
        let _ = write!(
            out,
            "<path d=\"M {} {} Q {} {} {} {} H {} L {} {} V {} Q {} {} {} {} H {} Q {} {} {} {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            num(x), num(y + 8.0), num(x), num(y), num(x + 8.0), num(y),
            num(x + w - fold), num(x + w), num(y + fold), num(y + h - 8.0),
            num(x + w), num(y + h), num(x + w - 8.0), num(y + h),
            num(x + 8.0), num(x), num(y + h), num(x), num(y + h - 8.0),
            SURFACE, stroke_color
        );
        let stereo = el
            .stereotype
            .clone()
            .unwrap_or_else(|| "artifact".to_owned());
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">«{}»</text>",
            num(x + w / 2.0), num(y + 21.0), tint, esc(&stereo)
        );
        let lines = flexuml_domain::text::name_lines(el);
        let base = y + 28.0 + (h - 28.0) / 2.0 - (lines.len().saturating_sub(1) as f64) * 8.0 - 4.0;
        text_lines(
            out,
            &lines,
            x + w / 2.0,
            base,
            13.0,
            700,
            "middle",
            tint,
            16.2,
        );
        return;
    }
    // structured_classifier / part and fallback boxes
    let _ = write!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
        num(x), num(y), num(w), num(h), SURFACE, stroke_color
    );
    let lines = flexuml_domain::text::name_lines(el);
    let base = y + h / 2.0 + 4.5 - (lines.len().saturating_sub(1) as f64) * 8.2 - 4.0;
    text_lines(
        out,
        &lines,
        x + w / 2.0,
        base,
        13.0,
        700,
        "middle",
        tint,
        16.6,
    );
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
    let edge = rel_color.as_deref().unwrap_or(EDGE);
    let label_ink = rel_color.as_deref().unwrap_or(INK);
    let dash = matches!(
        kind,
        "dependency"
            | "realization"
            | "usage"
            | "import"
            | "access"
            | "deployment"
            | "manifest"
            | "message_reply"
            | "exception_handler"
            | "interface_required"
            | "c4_uses"
            | "c4_contains"
    );
    let dash_attr = if dash {
        " stroke-dasharray=\"7 5\""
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
            num(x1), num(y), num(x2), num(y), edge, num(sw), dash_attr
        );
        let angle = if x2 >= x1 { 0.0 } else { std::f64::consts::PI };
        draw_arrow(out, Point::new(x2, y), angle, kind, edge, weight);
        let label = flexuml_domain::layout::relationship_label_with_base(
            rel,
            rel.label.as_deref().unwrap_or(""),
        );
        if !label.is_empty() {
            // Opaque backing so lifelines and activation bars do not cut through the label.
            let label_w = label.chars().count() as f64 * 6.4 + 10.0;
            let _ = write!(
                labels,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"3\" fill=\"{}\"/>",
                num((x1 + x2) / 2.0 - label_w / 2.0),
                num(y - 19.0),
                num(label_w),
                BG
            );
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12\" font-weight=\"500\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num((x1 + x2) / 2.0), num(y - 9.0), label_ink, esc(&label)
            );
        }
        // Guard sits above the message label, as in the canvas (sequenceMessageMarkup).
        let guard = rel
            .props
            .get("guard")
            .map(|value| value.trim())
            .unwrap_or("");
        if !guard.is_empty() {
            let text = format!("[{guard}]");
            let guard_w = text.chars().count() as f64 * 6.2 + 10.0;
            let _ = write!(
                labels,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"3\" fill=\"{}\"/>",
                num((x1 + x2) / 2.0 - guard_w / 2.0),
                num(y - 32.0),
                num(guard_w),
                BG
            );
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" font-weight=\"600\" font-style=\"italic\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num((x1 + x2) / 2.0), num(y - 22.0), MUTED, esc(&text)
            );
        }
        return;
    }

    let points = relationship_points(diagram, rel);
    if points.len() < 2 {
        return;
    }
    let mut path = String::new();
    for (index, point) in points.iter().enumerate() {
        let command = if index == 0 { "M" } else { "L" };
        let _ = write!(path, "{} {} {} ", command, num(point.x), num(point.y));
    }
    let _ = write!(
        out,
        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{} />",
        path.trim(),
        edge,
        num(sw),
        dash_attr
    );

    let tip = points[points.len() - 1];
    let prev = points[points.len() - 2];
    let angle = (tip.y - prev.y).atan2(tip.x - prev.x);
    let style = relationship_style(kind);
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
    let total: f64 = points
        .windows(2)
        .map(|pair| ((pair[1].x - pair[0].x).powi(2) + (pair[1].y - pair[0].y).powi(2)).sqrt())
        .sum();
    if !label.is_empty() {
        let _ = write!(
            labels,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"12\" font-weight=\"500\" fill=\"{}\" stroke=\"{}\" stroke-width=\"5\" stroke-linejoin=\"round\" paint-order=\"stroke\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
            num(label_pos.x), num(label_pos.y), label_ink, BG, esc(&label)
        );
    }
    // Multiplicities near the ends.
    let frac_point = |fraction: f64| -> Point {
        let mut target = total * fraction;
        for pair in points.windows(2) {
            let len = ((pair[1].x - pair[0].x).powi(2) + (pair[1].y - pair[0].y).powi(2)).sqrt();
            if target <= len || len == 0.0 {
                let t = if len > 0.0 {
                    (target / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Point::new(
                    pair[0].x + (pair[1].x - pair[0].x) * t,
                    pair[0].y + (pair[1].y - pair[0].y) * t - 8.0,
                );
            }
            target -= len;
        }
        points[0]
    };
    if let Some(text) = &rel.source_multiplicity {
        if !text.trim().is_empty() {
            let p = frac_point(0.18);
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num(p.x), num(p.y), MUTED, esc(text)
            );
        }
    }
    if let Some(text) = &rel.target_multiplicity {
        if !text.trim().is_empty() {
            let p = frac_point(0.82);
            let _ = write!(
                labels,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"{}\" font-family=\"Inter, system-ui, sans-serif\">{}</text>",
                num(p.x), num(p.y), MUTED, esc(text)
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
        "dependency" | "usage" | "import" | "access" | "deployment" | "manifest" | "include"
        | "extend" => RelStyle {
            end: EndStyle::Open,
            ..Default::default()
        },
        "flow" | "object_flow" | "control_flow" | "transition" | "timing_transition"
        | "message_sync" | "message_async" | "message_create" | "message_destroy"
        | "message_reply" | "dag_dependency" | "data_flow" | "graph_edge" | "c4_uses"
        | "c4_contains" | "exception_handler" => RelStyle {
            end: EndStyle::Filled,
            ..Default::default()
        },
        "interface_provided" => RelStyle {
            end: EndStyle::None,
            ..Default::default()
        },
        "interface_required" | "graph_link" => RelStyle {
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
            | "message_async"
            | "message_create"
            | "message_destroy"
            | "message_reply"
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
        num(bx - nx * half), num(by - ny * half), SURFACE, color, num(weight.stroke_width())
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
        if filled { color } else { SURFACE }, color, num(weight.stroke_width())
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
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\">\n",
        num(width), num(height), num(width), num(height), esc(&diagram.title)
    );
    let _ = write!(
        out,
        "<title>{}</title>\n<desc>Generated by FlexUML</desc>\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        esc(&diagram.title), num(width), num(height), BG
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
        .filter(|el| is_background_kind(el.kind.as_str()))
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
                num(cx), num(top), num(cx), num(bottom), BORDER
            );
        } else {
            render_element(&mut out, &with_effective_color(diagram, el));
        }
    }

    // Containers (elements that hold children) go under the relationships, outer
    // ones first, so their opaque fill never hides routes drawn inside them.
    let containers = container_draw_order(diagram);
    for el in &containers {
        render_element(&mut out, &with_effective_color(diagram, el));
    }

    let mut labels = String::new();
    let anchors = flexuml_domain::layout::relationship_label_anchors(diagram);
    for rel in &diagram.relationships {
        render_relationship(&mut out, &mut labels, diagram, rel, &anchors);
    }

    for el in &diagram.elements {
        if is_background_kind(el.kind.as_str()) || containers.iter().any(|c| c.id == el.id) {
            continue;
        }
        render_element(&mut out, &with_effective_color(diagram, el));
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

pub fn render_png(
    diagram: &Diagram,
    scale: f32,
    options: &ExportOptions,
) -> Result<Vec<u8>, String> {
    let svg = export_with(diagram, options);
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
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
        assert!(svg.contains("L 180 120"));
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
            svg.contains("stroke-width=\"1\" stroke-linejoin"),
            "thin intra-container edge"
        );
        assert!(
            svg.contains("stroke-width=\"2.6\" stroke-linejoin"),
            "bold explicit edge"
        );
    }
}
