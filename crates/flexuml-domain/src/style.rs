//! Typed view of the style keys stored in `props`. An invalid value reads as
//! unset, and [`element_problems`] and [`relationship_problems`] describe it for
//! the non blocking warnings.

use std::collections::BTreeMap;

use crate::model::{Element, Relationship};
use crate::palette::normalize_color;

pub const FILL: &str = "fill";
pub const FILL_OPACITY: &str = "fill_opacity";
pub const STROKE: &str = "stroke";
pub const STROKE_WIDTH: &str = "stroke_width";
pub const STROKE_STYLE: &str = "stroke_style";
pub const SHADOW: &str = "shadow";
pub const RADIUS: &str = "radius";
pub const TEXT_COLOR: &str = "text_color";
pub const SHAPE: &str = "shape";
pub const DEPTH: &str = "depth";
pub const TAPER: &str = "taper";
pub const DIRECTION: &str = "direction";
/// Corners of a `polygon` shape.
pub const POINTS: &str = "points";
pub const ARROW_START: &str = "arrow_start";
pub const ARROW_END: &str = "arrow_end";
/// Legacy relationship key: `dashed`. `stroke_style` wins over it.
pub const LEGACY_STYLE: &str = "style";

/// Style keys of an element.
pub const ELEMENT_KEYS: &[&str] = &[
    FILL,
    FILL_OPACITY,
    STROKE,
    STROKE_WIDTH,
    STROKE_STYLE,
    SHADOW,
    RADIUS,
    TEXT_COLOR,
    SHAPE,
    DEPTH,
    TAPER,
    DIRECTION,
    POINTS,
];

/// Style keys of a relationship.
pub const RELATIONSHIP_KEYS: &[&str] = &[
    STROKE_STYLE,
    STROKE_WIDTH,
    TEXT_COLOR,
    ARROW_START,
    ARROW_END,
    RADIUS,
];

pub const MAX_ELEMENT_STROKE: f64 = 12.0;
pub const MIN_RELATIONSHIP_STROKE: f64 = 0.5;
pub const MAX_RELATIONSHIP_STROKE: f64 = 8.0;
pub const MAX_ELEMENT_RADIUS: f64 = 80.0;
pub const MAX_BEND_RADIUS: f64 = 60.0;
/// Bend radius of a relationship without a `radius`.
pub const DEFAULT_BEND_RADIUS: f64 = 9.0;

/// `fill` and `stroke` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorValue {
    None,
    Color(String),
}

impl ColorValue {
    pub fn parse(text: &str) -> Option<Self> {
        if text.trim().eq_ignore_ascii_case("none") {
            Some(Self::None)
        } else {
            normalize_color(text).map(Self::Color)
        }
    }

    /// The SVG value: a hex colour or `none`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::None => "none",
            Self::Color(color) => color,
        }
    }
}

/// Declares a keyword value with its file spelling.
macro_rules! keyword {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$(Self::$variant),+];

            /// The file and UI spelling.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            /// Parses the file spelling, exactly as written.
            pub fn parse(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|value| value.as_str() == text)
            }
        }
    };
}

keyword!(StrokeStyle {
    Solid => "solid",
    Dashed => "dashed",
    Dotted => "dotted",
});

impl StrokeStyle {
    /// SVG `stroke-dasharray`, if the line is not solid.
    pub fn dasharray(self) -> Option<&'static str> {
        match self {
            Self::Solid => None,
            Self::Dashed => Some("7 5"),
            Self::Dotted => Some("2 4"),
        }
    }
}

keyword!(Shadow {
    None => "none",
    Soft => "soft",
    Strong => "strong",
});

keyword!(ArrowHead {
    None => "none",
    Open => "open",
    Filled => "filled",
    Triangle => "triangle",
    Diamond => "diamond",
    DiamondFilled => "diamond_filled",
    Circle => "circle",
    Bar => "bar",
});

keyword!(
    /// The short side of a trapezoid.
    Direction {
        Right => "right",
        Left => "left",
        Up => "up",
        Down => "down",
    }
);

keyword!(Shape {
    Box => "box",
    Rounded => "rounded",
    Pill => "pill",
    Ellipse => "ellipse",
    Circle => "circle",
    Diamond => "diamond",
    Hexagon => "hexagon",
    Parallelogram => "parallelogram",
    Trapezoid => "trapezoid",
    Cylinder => "cylinder",
    Octagon => "octagon",
    Cuboid => "cuboid",
    Polygon => "polygon",
});

impl Shape {
    /// Drawn as a rectangle whose corners take a radius.
    pub fn is_rounded_box(self) -> bool {
        matches!(self, Self::Box | Self::Rounded | Self::Pill)
    }

    /// Width available to the text of a shapeable element `width` wide.
    pub fn text_width(self, width: f64) -> f64 {
        match self {
            Self::Box
            | Self::Rounded
            | Self::Pill
            | Self::Cuboid
            | Self::Cylinder
            | Self::Octagon => width - 20.0,
            _ => width * 0.68,
        }
    }
}

/// True for the neural network layer kinds, `nn_conv` to `nn_module`.
pub fn is_layer_kind(kind: &str) -> bool {
    matches!(
        kind,
        "nn_conv"
            | "nn_pool"
            | "nn_upsample"
            | "nn_linear"
            | "nn_attention"
            | "nn_recurrent"
            | "nn_norm"
            | "nn_activation"
            | "nn_embedding"
            | "nn_module"
    )
}

/// True when the `shape` key applies to the kind. UML notation shapes are fixed
/// because their outline has a meaning.
pub fn is_shapeable(kind: &str) -> bool {
    is_layer_kind(kind)
        || matches!(
            kind,
            "graph_node"
                | "dag_node"
                | "dag_input"
                | "dag_output"
                | "object_node"
                | "action"
                | "nn_data"
                | "nn_loss"
        )
}

/// True when the kind is drawn as a rounded box, so the `radius` key applies
/// (on a shapeable kind only while its shape is a box).
pub fn has_corner_radius(kind: &str) -> bool {
    is_shapeable(kind)
        || matches!(
            kind,
            "architecture_boundary"
                | "image"
                | "graph_group"
                | "nn_group"
                | "system_boundary"
                | "state_region"
                | "partition"
                | "fragment"
                | "activation"
                | "lifeline"
                | "boundary_lifeline"
                | "control_lifeline"
                | "entity_lifeline"
                | "interaction_use"
                | "dfd_external_entity"
                | "state"
                | "composite_state"
                | "class"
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
                | "c4_database"
                | "component"
                | "ai_model"
                | "ai_tool"
                | "ai_memory"
                | "ai_guardrail"
        )
}

/// The shape of a shapeable kind without a `shape` key.
pub fn default_shape(kind: &str) -> Shape {
    match kind {
        "nn_pool" | "nn_upsample" => Shape::Trapezoid,
        "nn_loss" => Shape::Hexagon,
        "nn_data" | "dag_input" | "dag_output" => Shape::Pill,
        "action" | "object_node" => Shape::Rounded,
        kind if is_layer_kind(kind) => Shape::Rounded,
        _ => Shape::Box,
    }
}

/// The valid `shape` of a shapeable element, when it sets one.
pub fn explicit_shape(el: &Element) -> Option<Shape> {
    if !is_shapeable(el.kind.as_str()) {
        return None;
    }
    let shape = el.props.get(SHAPE).and_then(|value| Shape::parse(value))?;
    // A polygon without usable corners is a box.
    Some(match shape {
        Shape::Polygon if polygon_of(el).is_none() => Shape::Box,
        shape => shape,
    })
}

/// The `points` of a polygon: 3 to 24 pairs `x,y` separated by spaces, each
/// from 0 to 1 of the box. `None` when missing or invalid.
pub fn polygon_of(el: &Element) -> Option<Vec<(f64, f64)>> {
    let points: Vec<(f64, f64)> = el
        .props
        .get(POINTS)?
        .split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',')?;
            let part = |text: &str| {
                text.parse::<f64>()
                    .ok()
                    .filter(|value| (0.0..=1.0).contains(value))
            };
            Some((part(x)?, part(y)?))
        })
        .take(25)
        .collect::<Option<_>>()?;
    (3..=24).contains(&points.len()).then_some(points)
}

/// The shape an element is drawn with: the `shape` key of a shapeable kind,
/// else the default of the kind.
pub fn shape_of(el: &Element) -> Shape {
    explicit_shape(el).unwrap_or_else(|| default_shape(el.kind.as_str()))
}

/// The direction of a trapezoid: `direction`, else `left` for an upsample and
/// `right` for the rest.
pub fn direction_of(el: &Element) -> Direction {
    el.props
        .get(DIRECTION)
        .and_then(|value| Direction::parse(value))
        .unwrap_or(if el.kind.as_str() == "nn_upsample" {
            Direction::Left
        } else {
            Direction::Right
        })
}

fn number(props: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    props
        .get(key)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
}

fn ranged(props: &BTreeMap<String, String>, key: &str, low: f64, high: f64) -> Option<f64> {
    number(props, key).filter(|value| (low..=high).contains(value))
}

/// The taper of a trapezoid: default 0.22, clamped to 0..0.45.
pub fn taper_of(el: &Element) -> f64 {
    number(&el.props, TAPER).unwrap_or(0.22).clamp(0.0, 0.45)
}

/// The depth of a cuboid: default `min(.35w, .35h, 26)`, clamped to
/// `0..0.6*min(w, h)` of the box `w` by `h`.
pub fn depth_in(el: &Element, w: f64, h: f64) -> f64 {
    let max = (0.6 * w.min(h)).max(0.0);
    number(&el.props, DEPTH)
        .unwrap_or_else(|| (0.35 * w).min(0.35 * h).min(26.0))
        .clamp(0.0, max)
}

/// The `radius` key of an element, else `default`, never more than half of the
/// shorter side.
pub fn corner_radius(el: &Element, default: f64) -> f64 {
    radius_of(el)
        .unwrap_or(default)
        .min(el.width.min(el.height) / 2.0)
        .max(0.0)
}

/// Corner radius of a shapeable element drawn as a box, rounded box or pill,
/// with the `radius` key applied. The default shape of a kind keeps the radius
/// the kind always had. Another shape uses: box 10 (3 for `nn_` kinds),
/// rounded and pill `min(h/2, 30)` (rounded 8 for `nn_` kinds).
pub fn box_radius(el: &Element) -> f64 {
    let kind = el.kind.as_str();
    let h = el.height;
    let nn = kind.starts_with("nn_");
    let shape = shape_of(el);
    let historic = match kind {
        "action" => Some((h / 2.0).min(18.0)),
        "object_node" => Some(8.0),
        "dag_node" => Some(6.0),
        "dag_input" | "dag_output" => Some((h / 2.0).min(24.0)),
        _ => None,
    };
    let default = match (shape, historic) {
        (shape, Some(radius)) if shape == default_shape(kind) => radius,
        (Shape::Rounded, _) if nn => 8.0,
        (Shape::Rounded | Shape::Pill, _) => (h / 2.0).min(30.0),
        _ if nn => 3.0,
        _ => 10.0,
    };
    match radius_of(el) {
        Some(_) => corner_radius(el, default),
        None => default,
    }
}

/// The valid `radius` key of an element.
pub fn radius_of(el: &Element) -> Option<f64> {
    ranged(&el.props, RADIUS, 0.0, MAX_ELEMENT_RADIUS)
}

/// Style of an element. Unset and invalid keys read as `None` (the shadow as
/// soft).
#[derive(Debug, Clone, PartialEq)]
pub struct ElementStyle {
    pub fill: Option<ColorValue>,
    pub fill_opacity: Option<f64>,
    pub stroke: Option<ColorValue>,
    pub stroke_width: Option<f64>,
    pub stroke_style: Option<StrokeStyle>,
    pub shadow: Shadow,
    pub radius: Option<f64>,
    pub text_color: Option<String>,
}

impl ElementStyle {
    pub fn of(el: &Element) -> Self {
        let props = &el.props;
        let value = |key: &str| props.get(key).map(String::as_str);
        Self {
            fill: value(FILL).and_then(ColorValue::parse),
            fill_opacity: ranged(props, FILL_OPACITY, 0.0, 1.0),
            stroke: value(STROKE).and_then(ColorValue::parse),
            stroke_width: ranged(props, STROKE_WIDTH, 0.0, MAX_ELEMENT_STROKE),
            stroke_style: value(STROKE_STYLE).and_then(StrokeStyle::parse),
            shadow: value(SHADOW).and_then(Shadow::parse).unwrap_or(
                if el.kind.as_str() == "image" {
                    Shadow::None
                } else {
                    Shadow::Soft
                },
            ),
            radius: ranged(props, RADIUS, 0.0, MAX_ELEMENT_RADIUS),
            text_color: value(TEXT_COLOR).and_then(normalize_color),
        }
    }
}

/// Style of a relationship. Unset and invalid keys read as `None`, which keeps
/// the notation of the relationship kind.
#[derive(Debug, Clone, PartialEq)]
pub struct RelationshipStyle {
    /// `stroke_style`, else the legacy `style: dashed`.
    pub stroke_style: Option<StrokeStyle>,
    /// Wins over `line_weight`.
    pub stroke_width: Option<f64>,
    pub text_color: Option<String>,
    pub arrow_start: Option<ArrowHead>,
    pub arrow_end: Option<ArrowHead>,
    /// Bend radius, still limited by the segment length.
    pub radius: Option<f64>,
}

impl RelationshipStyle {
    pub fn of(rel: &Relationship) -> Self {
        let props = &rel.props;
        let value = |key: &str| props.get(key).map(String::as_str);
        Self {
            stroke_style: value(STROKE_STYLE)
                .and_then(StrokeStyle::parse)
                .or_else(|| (value(LEGACY_STYLE) == Some("dashed")).then_some(StrokeStyle::Dashed)),
            stroke_width: ranged(
                props,
                STROKE_WIDTH,
                MIN_RELATIONSHIP_STROKE,
                MAX_RELATIONSHIP_STROKE,
            ),
            text_color: value(TEXT_COLOR).and_then(normalize_color),
            arrow_start: value(ARROW_START).and_then(ArrowHead::parse),
            arrow_end: value(ARROW_END).and_then(ArrowHead::parse),
            radius: ranged(props, RADIUS, 0.0, MAX_BEND_RADIUS),
        }
    }
}

fn invalid(key: &str, value: &str) -> String {
    format!("`{key}` has an invalid value `{value}`")
}

/// What is wrong with the style keys of an element.
pub fn element_problems(el: &Element) -> Vec<String> {
    let style = ElementStyle::of(el);
    let kind = el.kind.as_str();
    let mut problems = Vec::new();
    for key in ELEMENT_KEYS {
        let Some(value) = el.props.get(*key) else {
            continue;
        };
        let valid = match *key {
            FILL => style.fill.is_some(),
            FILL_OPACITY => style.fill_opacity.is_some(),
            STROKE => style.stroke.is_some(),
            STROKE_WIDTH => style.stroke_width.is_some(),
            STROKE_STYLE => style.stroke_style.is_some(),
            SHADOW => Shadow::parse(value).is_some(),
            RADIUS => style.radius.is_some(),
            TEXT_COLOR => style.text_color.is_some(),
            SHAPE if !is_shapeable(kind) => {
                problems.push(format!("`shape` does not apply to `{kind}`"));
                continue;
            }
            // Imported flowcharts write `database` on graph nodes.
            SHAPE if Shape::parse(value) == Some(Shape::Polygon) && polygon_of(el).is_none() => {
                problems.push("`polygon` needs valid `points`, drawn as a box".to_owned());
                continue;
            }
            SHAPE => Shape::parse(value).is_some() || (kind == "graph_node" && value == "database"),
            DIRECTION => Direction::parse(value).is_some(),
            POINTS => polygon_of(el).is_some(),
            _ => number(&el.props, key).is_some(),
        };
        if !valid {
            problems.push(invalid(key, value));
        }
    }
    problems
}

/// What is wrong with the style keys of a relationship.
pub fn relationship_problems(rel: &Relationship) -> Vec<String> {
    let style = RelationshipStyle::of(rel);
    RELATIONSHIP_KEYS
        .iter()
        .filter_map(|key| {
            let value = rel.props.get(*key)?;
            let valid = match *key {
                STROKE_STYLE => StrokeStyle::parse(value).is_some(),
                STROKE_WIDTH => style.stroke_width.is_some(),
                TEXT_COLOR => style.text_color.is_some(),
                ARROW_START => style.arrow_start.is_some(),
                ARROW_END => style.arrow_end.is_some(),
                _ => style.radius.is_some(),
            };
            (!valid).then(|| invalid(key, value))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;
    use crate::model::Diagram;
    use crate::text::{name_lines, text_blocks, Fit};

    fn node(kind: &str, props: &[(&str, &str)]) -> Element {
        let mut el = Element::with_catalog_size("a", kind, "Node", 0.0, 0.0);
        for (key, value) in props {
            el.props.insert((*key).to_owned(), (*value).to_owned());
        }
        el
    }

    fn width(el: &Element) -> f64 {
        match text_blocks(el, el.width)[0].fit {
            Fit::Wrap { max_width, .. } => max_width,
            _ => panic!("name wraps"),
        }
    }

    #[test]
    fn invalid_values_read_as_unset() {
        let el = node(
            "class",
            &[
                ("fill", "red"),
                ("fill_opacity", "2"),
                ("stroke", "none"),
                ("stroke_width", "3"),
                ("shadow", "heavy"),
            ],
        );
        let style = ElementStyle::of(&el);
        assert_eq!(style.fill, None);
        assert_eq!(style.fill_opacity, None);
        assert_eq!(style.stroke, Some(ColorValue::None));
        assert_eq!(style.stroke_width, Some(3.0));
        assert_eq!(style.shadow, Shadow::Soft);
        assert_eq!(element_problems(&el).len(), 3);
    }

    #[test]
    fn stroke_style_wins_over_the_legacy_style() {
        let mut rel = Relationship::new("r", "graph_edge", "a", "b").with_prop("style", "dashed");
        assert_eq!(
            RelationshipStyle::of(&rel).stroke_style,
            Some(StrokeStyle::Dashed)
        );
        rel.props
            .insert("stroke_style".to_owned(), "dotted".to_owned());
        rel.props.insert("stroke_width".to_owned(), "20".to_owned());
        rel.props
            .insert("arrow_end".to_owned(), "diamond_filled".to_owned());
        let style = RelationshipStyle::of(&rel);
        assert_eq!(style.stroke_style, Some(StrokeStyle::Dotted));
        assert_eq!(style.stroke_width, None);
        assert_eq!(style.arrow_end, Some(ArrowHead::DiamondFilled));
        assert_eq!(relationship_problems(&rel).len(), 1);
    }

    #[test]
    fn shapes_apply_to_shapeable_kinds_only() {
        let fixed = node("class", &[("shape", "diamond")]);
        assert_eq!(explicit_shape(&fixed), None);
        assert_eq!(element_problems(&fixed).len(), 1);
        let imported = node("graph_node", &[("shape", "database")]);
        assert_eq!(shape_of(&imported), Shape::Box);
        assert!(element_problems(&imported).is_empty());
        assert_eq!(shape_of(&node("nn_pool", &[])), Shape::Trapezoid);
    }

    #[test]
    fn elements_without_style_keys_measure_as_before() {
        for (kind, expected) in [
            ("graph_node", 180.0 * 0.68),
            ("action", 190.0 - 26.0),
            ("dag_node", 190.0 - 20.0),
            ("object_node", 190.0 - 20.0),
        ] {
            assert!((width(&node(kind, &[])) - expected).abs() < 1e-9, "{kind}");
        }
        let diamond = node("graph_node", &[("shape", "diamond")]);
        assert!((width(&diamond) - 180.0 * 0.68).abs() < 1e-9);
        let octagon = node("action", &[("shape", "octagon")]);
        assert!((width(&octagon) - 170.0).abs() < 1e-9);
        assert_eq!(name_lines(&octagon), vec!["Node".to_owned()]);
    }

    #[test]
    fn radius_keeps_the_old_corners_until_set() {
        assert_eq!(box_radius(&node("graph_node", &[])), 10.0);
        assert_eq!(box_radius(&node("graph_node", &[("shape", "pill")])), 30.0);
        assert_eq!(box_radius(&node("dag_node", &[])), 6.0);
        assert_eq!(box_radius(&node("nn_conv", &[])), 8.0);
        assert_eq!(box_radius(&node("nn_conv", &[("radius", "70")])), 32.0);
    }

    #[test]
    fn style_problems_are_warnings_in_every_diagram() {
        let mut diagram = Diagram::new(DiagramKind::Class, "d");
        diagram.push_element(node("class", &[("fill", "blue")]));
        assert!(diagram.validate().is_ok());
        let warnings = diagram.warnings();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].to_string().contains("fill"));
    }
}
