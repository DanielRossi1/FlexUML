//! The look shared by the SVG export and the canvas: fonts, neutral colours
//! and one colour family per element kind. `ui/styles.css` and `ui/js/theme.js`
//! hold the canvas copy. The tests below keep the two equal.

use flexuml_domain::style::{self, ColorValue, ElementStyle, Shadow};
use flexuml_domain::Element;

/// Bundled Inter first. The fallbacks are all narrower than Inter, so a
/// machine without it shows the same layout with a little more room.
pub const FONT: &str =
    "Inter, 'Helvetica Neue', Helvetica, Arial, 'Liberation Sans', 'Segoe UI', sans-serif";

pub const BG: &str = "#fbfcfe";
pub const SURFACE: &str = "#ffffff";
pub const INK: &str = "#0f172a";
pub const MUTED: &str = "#64748b";
/// Neutral hairline: frame, title block, rules without a family.
pub const BORDER: &str = "#d5dce8";
pub const EDGE: &str = "#475569";
/// Dashed relationships.
pub const EDGE_SOFT: &str = "#8391a7";
pub const NOTE: &str = "#fef9c3";
pub const NOTE_BORDER: &str = "#ca8a04";
pub const ACTOR: &str = "#334155";
/// Opacity of the outline of symbolic shapes (ellipses, diamonds, AI shapes).
pub const LINE_OPACITY: &str = "0.6";
/// Share of a user colour in the tint drawn with it.
const TINT: f64 = 0.14;

/// What a colour says about an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Classes and the structure and behaviour of the system itself.
    Blue,
    /// Contracts: interfaces, ports, tools an agent can call.
    Teal,
    /// Abstractions and meta elements. AI models.
    Violet,
    /// Closed sets and gates: enumerations, decisions, guardrails.
    Amber,
    /// Data: stores, sources, memory, objects in flight.
    Green,
    /// Infrastructure, people and everything outside the system.
    Slate,
}

/// `(name, keyword ink, header or body tint, border)` in the light theme.
pub const FAMILIES: [(Family, &str, &str, &str, &str); 6] = [
    (Family::Blue, "blue", "#3b5bdb", "#edf2ff", "#c5d0f5"),
    (Family::Teal, "teal", "#0b7285", "#e3f7fa", "#a9dbe3"),
    (Family::Violet, "violet", "#7048b8", "#f3eefc", "#d5c6f0"),
    (Family::Amber, "amber", "#a85b00", "#fff4e0", "#efd3a3"),
    (Family::Green, "green", "#1e7a46", "#e8f7ee", "#b5e0c6"),
    (Family::Slate, "slate", "#475569", "#f1f4f8", "#cbd5e1"),
];

/// Family of an element kind. Kinds not listed are blue.
pub const KIND_FAMILIES: [(Family, &[&str]); 5] = [
    (
        Family::Teal,
        &[
            "interface",
            "provided_interface",
            "required_interface",
            "port",
            "ai_tool",
            "nn_pool",
            "nn_upsample",
            "nn_linear",
        ],
    ),
    (
        Family::Violet,
        &[
            "abstract_class",
            "stereotype",
            "metaclass",
            "ai_model",
            "nn_attention",
            "nn_recurrent",
            "nn_matrix",
        ],
    ),
    (
        Family::Amber,
        &[
            "enum",
            "decision_node",
            "merge_node",
            "choice_pseudo",
            "ai_guardrail",
            "nn_norm",
            "nn_activation",
            "nn_loss",
        ],
    ),
    (
        Family::Green,
        &[
            "dfd_data_store",
            "c4_database",
            "ai_knowledge_store",
            "ai_data_source",
            "ai_memory",
            "object_node",
            "dag_input",
            "dag_output",
            "nn_tokens",
            "nn_embedding",
        ],
    ),
    (
        Family::Slate,
        &[
            "node",
            "device",
            "execution_environment",
            "artifact",
            "c4_external_system",
            "dfd_external_entity",
            "actor",
            "actor_lifeline",
            "nn_data",
            "nn_neurons",
            "nn_op",
            "nn_group",
            "image",
        ],
    ),
];

/// Family of `el`: a plain class that is abstract, or stereotyped as an
/// interface or enumeration, reads as that.
pub fn family_of(el: &Element) -> Family {
    let kind = el.kind.as_str();
    if kind == "class" {
        let stereotype = el
            .stereotype
            .as_deref()
            .map(|s| {
                s.trim()
                    .trim_matches(['«', '»'])
                    .trim()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        match stereotype.as_str() {
            "interface" => return Family::Teal,
            "enumeration" | "enum" => return Family::Amber,
            _ if el.is_abstract() => return Family::Violet,
            _ => {}
        }
    }
    KIND_FAMILIES
        .iter()
        .find(|(_, kinds)| kinds.contains(&kind))
        .map_or(Family::Blue, |(family, _)| *family)
}

/// Colours of one element.
#[derive(Debug, Clone)]
pub struct Paint {
    /// Fill of headers and single-compartment shapes (opaque).
    pub soft: String,
    /// Border of boxes.
    pub border: String,
    /// Outline of symbolic shapes, drawn at `line_opacity`.
    pub line: String,
    pub line_opacity: &'static str,
    /// Keyword above a name. Names themselves are always ink.
    pub keyword: String,
    /// The style keys of the element. The methods below apply them to the
    /// default look, like the style rules in `ui/styles.css`.
    pub style: ElementStyle,
}

impl Paint {
    /// Fill of a body: `fill`, else `default`.
    pub fn fill<'a>(&'a self, default: &'a str) -> &'a str {
        self.style.fill.as_ref().map_or(default, ColorValue::as_str)
    }

    /// The `fill-opacity` of a body, else `default`. A chosen fill is opaque.
    pub fn fill_opacity(&self, default: Option<&str>) -> String {
        match (self.style.fill_opacity, &self.style.fill) {
            (Some(value), _) => format!(" fill-opacity=\"{value}\""),
            (None, Some(_)) if default.is_some() => " fill-opacity=\"1\"".to_owned(),
            (None, Some(_)) => String::new(),
            (None, None) => {
                default.map_or_else(String::new, |value| format!(" fill-opacity=\"{value}\""))
            }
        }
    }

    /// Colour of a border or outline: `stroke`, else `default`.
    pub fn stroke<'a>(&'a self, default: &'a str) -> &'a str {
        self.style
            .stroke
            .as_ref()
            .map_or(default, ColorValue::as_str)
    }

    /// Opacity of an outline: a chosen `stroke` is opaque.
    pub fn stroke_opacity<'a>(&self, default: &'a str) -> &'a str {
        if self.style.stroke.is_some() {
            "1"
        } else {
            default
        }
    }

    pub fn width(&self, default: f64) -> f64 {
        self.style.stroke_width.unwrap_or(default)
    }

    /// The `stroke-dasharray` attribute: from `stroke_style`, else the
    /// `default` pattern of the shape.
    pub fn dash(&self, default: &str) -> String {
        let pattern = match self.style.stroke_style {
            Some(chosen) => chosen.dasharray().unwrap_or(""),
            None => default,
        };
        if pattern.is_empty() {
            String::new()
        } else {
            format!(" stroke-dasharray=\"{pattern}\"")
        }
    }

    /// Colour of names and members.
    pub fn ink(&self) -> &str {
        self.style.text_color.as_deref().unwrap_or(INK)
    }

    /// Corner radius of a box: `radius`, else `default`.
    pub fn radius(&self, el: &Element, default: f64) -> f64 {
        match self.style.radius {
            Some(radius) => radius.min(el.width / 2.0).min(el.height / 2.0).max(0.0),
            None => default,
        }
    }

    /// A shadow would show through a body that is not painted.
    pub fn shadow(&self) -> Shadow {
        if self.style.fill == Some(ColorValue::None) {
            Shadow::None
        } else {
            self.style.shadow
        }
    }
}

fn element_style(el: &Element) -> ElementStyle {
    let mut style = ElementStyle::of(el);
    if !style::has_corner_radius(el.kind.as_str()) {
        style.radius = None;
    }
    style
}

fn channels(hex: &str) -> Option<[u8; 3]> {
    let value = hex.strip_prefix('#')?;
    let value: String = if value.len() == 3 || value.len() == 4 {
        value.chars().flat_map(|c| [c, c]).collect()
    } else {
        value.to_owned()
    };
    let pair = |i: usize| u8::from_str_radix(value.get(i..i + 2)?, 16).ok();
    Some([pair(0)?, pair(2)?, pair(4)?])
}

/// `color` at `amount` over `under`, as an opaque colour.
pub fn mix(color: &str, under: &str, amount: f64) -> String {
    let (Some(a), Some(b)) = (channels(color), channels(under)) else {
        return under.to_owned();
    };
    let at = |i: usize| (f64::from(a[i]) * amount + f64::from(b[i]) * (1.0 - amount)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", at(0), at(1), at(2))
}

/// Colour of a title written on a light tint of `color`: the colour itself when
/// it reads at 4.5:1 on white, else the ink.
pub fn title_ink(color: Option<&str>) -> String {
    let readable = color
        .and_then(flexuml_domain::normalize_color)
        .filter(|color| {
            channels(color).is_some_and(|rgb| {
                let [r, g, b] = rgb.map(|c| {
                    let c = f64::from(c) / 255.0;
                    if c <= 0.03928 {
                        c / 12.92
                    } else {
                        ((c + 0.055) / 1.055).powf(2.4)
                    }
                });
                1.05 / (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05) >= 4.5
            })
        });
    readable.unwrap_or_else(|| INK.to_owned())
}

/// Paint of `el`, whose `color` already holds the effective (inherited) user
/// colour. A user colour always wins over the family.
pub fn paint(el: &Element) -> Paint {
    if let Some(color) = el
        .color
        .as_deref()
        .and_then(flexuml_domain::normalize_color)
    {
        return Paint {
            soft: mix(&color, SURFACE, TINT),
            border: color.clone(),
            line: color,
            line_opacity: "1",
            keyword: INK.to_owned(),
            style: element_style(el),
        };
    }
    let family = family_of(el);
    let (_, _, ink, soft, border) = FAMILIES
        .iter()
        .find(|row| row.0 == family)
        .copied()
        .unwrap_or(FAMILIES[0]);
    Paint {
        soft: soft.to_owned(),
        border: border.to_owned(),
        line: ink.to_owned(),
        line_opacity: LINE_OPACITY,
        keyword: ink.to_owned(),
        style: element_style(el),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = include_str!("../../flexuml-desktop/ui/styles.css");
    const THEME_JS: &str = include_str!("../../flexuml-desktop/ui/js/theme.js");

    fn contrast(a: &str, b: &str) -> f64 {
        let luminance = |hex: &str| {
            let [r, g, b] = channels(hex).unwrap().map(|c| {
                let c = f64::from(c) / 255.0;
                if c <= 0.03928 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Value of `--name` in the first block that starts with `selector`.
    fn var(selector: &str, name: &str) -> String {
        let start = CSS
            .find(&format!("\n{selector} {{"))
            .unwrap_or_else(|| panic!("no `{selector}` block"));
        let block = &CSS[start..start + CSS[start..].find('}').unwrap()];
        let key = format!("--{name}:");
        let at = block
            .find(&key)
            .unwrap_or_else(|| panic!("no {key} in `{selector}`"));
        block[at + key.len()..]
            .split(';')
            .next()
            .unwrap()
            .trim()
            .to_owned()
    }

    #[test]
    fn canvas_uses_the_exported_colours() {
        for (name, value) in [
            ("c-surface", SURFACE),
            ("c-ink", INK),
            ("c-muted", MUTED),
            ("c-edge", EDGE),
            ("c-edge-soft", EDGE_SOFT),
            ("canvas-bg", BG),
            ("c-halo", BG),
            ("c-note", NOTE),
            ("c-note-border", NOTE_BORDER),
            ("c-actor", ACTOR),
        ] {
            assert_eq!(var(":root", name), value, "--{name}");
        }
        for (_, name, ink, soft, border) in FAMILIES {
            let selector = format!(".k-{name}");
            assert_eq!(var(&selector, "k-ink"), ink, "{name} ink");
            assert_eq!(var(&selector, "k-soft"), soft, "{name} soft");
            assert_eq!(var(&selector, "k-border"), border, "{name} border");
        }
    }

    #[test]
    fn canvas_maps_kinds_to_the_same_families() {
        for (family, kinds) in KIND_FAMILIES {
            let name = FAMILIES.iter().find(|row| row.0 == family).unwrap().1;
            let start = THEME_JS.find(&format!("\n  {name}: [")).unwrap();
            let list = &THEME_JS[start..start + THEME_JS[start..].find(']').unwrap()];
            let listed: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
            assert_eq!(listed, kinds, "{name}");
        }
    }

    #[test]
    fn text_is_readable_in_both_themes() {
        for (_, name, ink, soft, _) in FAMILIES {
            for color in [ink, INK] {
                assert!(contrast(color, soft) >= 4.5, "{name} {color}");
            }
            let dark = format!("html[data-theme=\"dark\"] .k-{name}");
            let dark_soft = var(&dark, "k-soft");
            let root = "html[data-theme=\"dark\"]";
            for color in [var(&dark, "k-ink"), var(root, "c-ink")] {
                assert!(contrast(&color, &dark_soft) >= 4.5, "{name} dark {color}");
            }
        }
        for surface in [SURFACE, BG] {
            assert!(contrast(INK, surface) >= 4.5);
            assert!(contrast(MUTED, surface) >= 4.5);
        }
        let root = "html[data-theme=\"dark\"]";
        for surface in [var(root, "c-surface"), var(root, "canvas-bg")] {
            for name in ["c-ink", "c-muted"] {
                assert!(contrast(&var(root, name), &surface) >= 4.5, "dark {name}");
            }
        }
    }
}
