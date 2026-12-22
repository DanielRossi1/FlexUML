//! Geometry of the neural architecture shapes, shared by the text checks, the
//! route outlines and the exporters. `ui/js` mirrors it.

use crate::model::Element;
use crate::style::{self, Direction, Shape};
use crate::text;

/// A rectangle in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Frame {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// The bounding box of an element.
    pub fn of(el: &Element) -> Self {
        Self::new(el.x, el.y, el.width, el.height)
    }

    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn cx(self) -> f64 {
        self.x + self.w / 2.0
    }

    pub fn cy(self) -> f64 {
        self.y + self.h / 2.0
    }
}

/// Corner radius of a feature map drawn flat.
pub const FLAT_RADIUS: f64 = 3.0;
/// Corner radius of one sheet of a feature map.
pub const SHEET_RADIUS: f64 = 2.0;
/// Corner radius of a token cell.
pub const CELL_RADIUS: f64 = 3.0;
/// Gap between token cells.
pub const CELL_GAP: f64 = 3.0;
/// Line pitch of the name of a box.
pub const BOX_NAME_PITCH: f64 = 16.0;
/// Line pitch of a caption name.
pub const CAPTION_PITCH: f64 = 15.6;

/// Layers, inputs, outputs and losses: a shape with centred lines of text.
pub fn is_box_kind(kind: &str) -> bool {
    style::is_layer_kind(kind) || matches!(kind, "nn_data" | "nn_loss")
}

/// Figures with a caption below them.
pub fn is_figure_kind(kind: &str) -> bool {
    matches!(
        kind,
        "nn_tensor" | "nn_tokens" | "nn_neurons" | "nn_matrix" | "image"
    )
}

fn prop<'a>(el: &'a Element, key: &str) -> &'a str {
    el.props.get(key).map_or("", |value| value.trim())
}

/// `text_orientation: vertical` rotates the text of a box by -90 degrees.
pub fn is_vertical_text(el: &Element) -> bool {
    is_box_kind(el.kind.as_str()) && prop(el, "text_orientation") == "vertical"
}

/// `orientation: horizontal` of a neuron layer, or `vertical` of tokens.
fn is_horizontal(el: &Element) -> bool {
    match el.kind.as_str() {
        "nn_neurons" => prop(el, "orientation") == "horizontal",
        _ => prop(el, "orientation") != "vertical",
    }
}

/// The second caption line of a figure: `dims`, else the `units` of a neuron
/// layer.
pub fn caption_dims(el: &Element) -> String {
    let dims = prop(el, "dims");
    if dims.is_empty() && el.kind.as_str() == "nn_neurons" {
        prop(el, "units").to_owned()
    } else {
        dims.to_owned()
    }
}

fn caption_name(el: &Element) -> Vec<String> {
    text::wrap_block_lines(&el.name, 12.5, el.width - 4.0, 2)
}

fn caption_height_of(lines: usize, dims: bool) -> f64 {
    if lines == 0 && !dims {
        0.0
    } else {
        8.0 + CAPTION_PITCH * lines as f64 + if dims { 14.5 } else { 0.0 }
    }
}

/// Height the caption takes below the figure, 0 without name and dims.
pub fn caption_height(el: &Element) -> f64 {
    caption_height_of(caption_name(el).len(), !caption_dims(el).is_empty())
}

/// Where a figure is drawn: the box without the caption.
pub fn figure_area(el: &Element) -> Frame {
    Frame::new(
        el.x,
        el.y,
        el.width,
        (el.height - caption_height(el)).max(16.0),
    )
}

/// The caption of a figure as drawn, centred on the element. The name is 12.5
/// bold and the dims 11 muted.
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    /// Lines with their baselines.
    pub name: Vec<(String, f64)>,
    pub dims: Option<(String, f64)>,
}

pub fn caption(el: &Element) -> Caption {
    let top = figure_area(el).bottom();
    let name = caption_name(el);
    let dims = caption_dims(el);
    let dims_base = top + 16.0 + CAPTION_PITCH * name.len() as f64 - 1.0;
    Caption {
        dims: (!dims.is_empty()).then(|| {
            (
                text::truncate_width(&dims, el.width - 4.0, 11.0, false),
                dims_base,
            )
        }),
        name: name
            .into_iter()
            .enumerate()
            .map(|(i, line)| (line, top + 16.0 + CAPTION_PITCH * i as f64))
            .collect(),
    }
}

/// How a feature map is drawn (`look`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TensorLook {
    Volume,
    Sheets,
    Flat,
}

pub fn tensor_look(el: &Element) -> TensorLook {
    match prop(el, "look") {
        "sheets" => TensorLook::Sheets,
        "flat" => TensorLook::Flat,
        _ => TensorLook::Volume,
    }
}

/// The whole `count` of `el` between `low` and `high`, else `default`.
fn count(el: &Element, low: usize, high: usize, default: usize) -> usize {
    prop(el, "count")
        .parse::<usize>()
        .map_or(default, |n| n.clamp(low, high))
}

/// The sheets of a feature map in drawing order, the back one first.
pub fn sheets(el: &Element) -> Vec<Frame> {
    let area = figure_area(el);
    let n = count(el, 2, 8, 4);
    let steps = (n - 1) as f64;
    let s = 10.0_f64
        .min(0.5 * area.w / steps)
        .min(0.5 * area.h / steps)
        .max(0.0);
    (0..n)
        .rev()
        .map(|i| {
            Frame::new(
                area.x + i as f64 * s,
                area.y + (n - 1 - i) as f64 * s,
                area.w - steps * s,
                area.h - steps * s,
            )
        })
        .collect()
}

/// Depth of a cuboid: of the figure of a feature map, else of the box.
pub fn cuboid_depth(el: &Element) -> f64 {
    if el.kind.as_str() == "nn_tensor" {
        let area = figure_area(el);
        style::depth_in(el, area.w, area.h)
    } else {
        style::depth_in(el, el.width, el.height)
    }
}

/// Faces of a cuboid, as points.
#[derive(Debug, Clone, PartialEq)]
pub struct Cuboid {
    pub front: Frame,
    pub top: [(f64, f64); 4],
    pub right: [(f64, f64); 4],
    pub silhouette: [(f64, f64); 6],
}

/// The cuboid of depth [`cuboid_depth`], in the figure of a feature map, else
/// in the box.
pub fn cuboid(el: &Element) -> Cuboid {
    let f = if el.kind.as_str() == "nn_tensor" {
        figure_area(el)
    } else {
        Frame::of(el)
    };
    let d = cuboid_depth(el);
    let (x, y, r, b) = (f.x, f.y, f.right(), f.bottom());
    Cuboid {
        front: Frame::new(x, y + d, f.w - d, f.h - d),
        top: [(x, y + d), (x + d, y), (r, y), (r - d, y + d)],
        right: [(r - d, y + d), (r, y), (r, b - d), (r - d, b)],
        silhouette: [
            (x, y + d),
            (x + d, y),
            (r, y),
            (r, b - d),
            (r - d, b),
            (x, b),
        ],
    }
}

/// Corners of the trapezoid of an element, clockwise from the top left.
pub fn trapezoid_points(el: &Element) -> [(f64, f64); 4] {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let (r, b) = (x + w, y + h);
    let t = style::taper_of(el);
    let (tx, ty) = (w * t, h * t);
    match style::direction_of(el) {
        Direction::Right => [(x, y), (r, y + ty), (r, b - ty), (x, b)],
        Direction::Left => [(x, y + ty), (r, y), (r, b), (x, b - ty)],
        Direction::Up => [(x + tx, y), (r - tx, y), (r, b), (x, b)],
        Direction::Down => [(x, y), (r, y), (r - tx, b), (x + tx, b)],
    }
}

/// Height of the curved lid of a cylinder.
pub fn cylinder_cap(el: &Element) -> f64 {
    12.0_f64.min(el.height / 8.0)
}

/// Length of the cut corners of an octagon.
pub fn octagon_cut(el: &Element) -> f64 {
    16.0_f64.min(el.height / 4.0).min(el.width / 4.0)
}

/// Cell labels of a token sequence: the `cells` comma list, else `count` empty
/// cells.
pub fn token_texts(el: &Element) -> Vec<String> {
    let cells = prop(el, "cells");
    if cells.is_empty() {
        vec![String::new(); count(el, 1, 32, 5)]
    } else {
        cells
            .split(',')
            .take(32)
            .map(|cell| cell.trim().to_owned())
            .collect()
    }
}

/// Width of one token cell when the element is `width` wide.
pub fn token_cell_width(el: &Element, width: f64) -> f64 {
    if is_horizontal(el) {
        let n = token_texts(el).len() as f64;
        ((width - CELL_GAP * (n - 1.0)) / n).max(0.0)
    } else {
        width
    }
}

/// One cell of a token sequence. The text is centred, 11 units.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenCell {
    pub frame: Frame,
    pub text: String,
}

pub fn token_cells(el: &Element) -> Vec<TokenCell> {
    let area = figure_area(el);
    let texts = token_texts(el);
    let n = texts.len() as f64;
    let horizontal = is_horizontal(el);
    let length = if horizontal { area.w } else { area.h };
    let size = ((length - CELL_GAP * (n - 1.0)) / n).max(0.0);
    texts
        .into_iter()
        .enumerate()
        .map(|(i, raw)| {
            let at = i as f64 * (size + CELL_GAP);
            let frame = if horizontal {
                Frame::new(area.x + at, area.y, size, area.h)
            } else {
                Frame::new(area.x, area.y + at, area.w, size)
            };
            let text = if raw.is_empty() {
                raw
            } else {
                text::truncate_width(&raw, frame.w - 4.0, 11.0, false)
            };
            TokenCell { frame, text }
        })
        .collect()
}

/// One place of a neuron layer. With `dots` three dots along the layer stand
/// for the neurons left out: radius [`Neurons::dot_radius`], one at the
/// centre and one [`Neurons::dot_step`] to each side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeuronSlot {
    pub cx: f64,
    pub cy: f64,
    pub dots: bool,
}

/// The column (or row) of circles of a neuron layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Neurons {
    pub capsule: Frame,
    pub capsule_radius: f64,
    pub radius: f64,
    pub horizontal: bool,
    pub slots: Vec<NeuronSlot>,
}

impl Neurons {
    pub fn dot_radius(&self) -> f64 {
        (self.radius * 0.18).max(1.5)
    }

    pub fn dot_step(&self) -> f64 {
        self.radius * 0.6
    }
}

pub fn neurons(el: &Element) -> Neurons {
    let area = figure_area(el);
    let horizontal = is_horizontal(el);
    let n = count(el, 1, 16, 5);
    let hidden = prop(el, "units")
        .parse::<f64>()
        .is_ok_and(|units| units > n as f64);
    let (length, across) = if horizontal {
        (area.w, area.h)
    } else {
        (area.h, area.w)
    };
    let pitch = length / n as f64;
    let r = (0.38 * pitch).min(across / 2.0 - 6.0).clamp(3.0, 16.0);
    let capsule = if horizontal {
        Frame::new(area.x, area.cy() - r - 6.0, area.w, 2.0 * r + 12.0)
    } else {
        Frame::new(area.cx() - r - 6.0, area.y, 2.0 * r + 12.0, area.h)
    };
    let slots = (0..n)
        .map(|i| {
            let at = pitch * (i as f64 + 0.5);
            let (cx, cy) = if horizontal {
                (area.x + at, area.cy())
            } else {
                (area.cx(), area.y + at)
            };
            NeuronSlot {
                cx,
                cy,
                dots: hidden && i == n / 2,
            }
        })
        .collect();
    Neurons {
        capsule,
        capsule_radius: (r + 6.0).min(14.0),
        radius: r,
        horizontal,
        slots,
    }
}

/// What an operator circle shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpSymbol {
    Add,
    Subtract,
    Multiply,
    Concat,
    Dot,
    Mean,
    Sample,
    /// One sine period, a positional encoding.
    Wave,
    /// One line that forks in two to the right.
    Split,
    Hadamard,
    Sigmoid,
    Softmax,
    Max,
    /// Any other `op` of up to 3 characters, drawn as written.
    Text(String),
    /// A non empty name replaces the symbol.
    Name(String),
}

impl OpSymbol {
    /// The symbol as one character, or the name. Add, subtract, multiply and
    /// dot are drawn as strokes.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Concat => "C",
            Self::Dot => "·",
            Self::Mean => "μ",
            Self::Sample => "~",
            Self::Wave => "∿",
            Self::Split => "⑂",
            Self::Hadamard => "⊙",
            Self::Sigmoid => "σ",
            Self::Softmax => "S",
            Self::Max => "M",
            Self::Text(text) | Self::Name(text) => text,
        }
    }
}

pub fn op_symbol(el: &Element) -> OpSymbol {
    if !el.name.trim().is_empty() {
        return OpSymbol::Name(text::name_lines(el).concat());
    }
    match prop(el, "op") {
        "subtract" => OpSymbol::Subtract,
        "multiply" => OpSymbol::Multiply,
        "concat" => OpSymbol::Concat,
        "dot" => OpSymbol::Dot,
        "mean" => OpSymbol::Mean,
        "sample" => OpSymbol::Sample,
        "wave" => OpSymbol::Wave,
        "split" => OpSymbol::Split,
        "hadamard" => OpSymbol::Hadamard,
        "sigmoid" => OpSymbol::Sigmoid,
        "softmax" => OpSymbol::Softmax,
        "max" => OpSymbol::Max,
        text if is_op_text(text) => OpSymbol::Text(text.to_owned()),
        _ => OpSymbol::Add,
    }
}

/// An `op` that is drawn as it is written.
fn is_op_text(text: &str) -> bool {
    !matches!(text, "" | "add") && text.chars().count() <= 3
}

const OP_NAMES: [&str; 13] = [
    "add", "subtract", "multiply", "concat", "dot", "mean", "sample", "wave", "split", "hadamard",
    "sigmoid", "softmax", "max",
];

/// Whether a layer is trained (`state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    /// Drawn as a small snowflake of three strokes.
    Frozen,
    /// Drawn as a small filled dot.
    Trainable,
}

fn has_state(kind: &str) -> bool {
    style::is_layer_kind(kind) || matches!(kind, "nn_group" | "nn_tensor" | "nn_tokens")
}

/// The mark of `state` and the square it is drawn in: the top right corner of
/// the box, left of the pill in a repeated block.
pub fn state_mark(el: &Element) -> Option<(NodeState, Frame)> {
    if !has_state(el.kind.as_str()) {
        return None;
    }
    let state = match prop(el, "state") {
        "frozen" => NodeState::Frozen,
        "trainable" => NodeState::Trainable,
        _ => return None,
    };
    let pill = (el.kind.as_str() == "nn_group")
        .then(|| repeat_pill(el))
        .flatten();
    let frame = match pill {
        Some((pill, _)) => Frame::new(pill.x - 18.0, pill.cy() - 6.0, 12.0, 12.0),
        None => Frame::new(el.x + el.width - 17.0, el.y + 5.0, 12.0, 12.0),
    };
    Some((state, frame))
}

/// The lines of `params`: up to 4, separated by ` | `.
pub fn param_lines(el: &Element) -> Vec<&str> {
    el.props.get("params").map_or_else(Vec::new, |value| {
        value
            .split(" | ")
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(4)
            .collect()
    })
}

/// Which cells of a matrix are filled (`pattern`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixPattern {
    None,
    Causal,
    Diagonal,
    Banded,
    Random,
    Full,
}

impl MatrixPattern {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "none" => Self::None,
            "causal" => Self::Causal,
            "diagonal" => Self::Diagonal,
            "banded" => Self::Banded,
            "" | "random" => Self::Random,
            "full" => Self::Full,
            _ => return None,
        })
    }
}

/// One filled cell: the line colour at `opacity` over the soft fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixCell {
    pub frame: Frame,
    pub opacity: f64,
}

/// The grid of a matrix: square cells without gaps centred in the figure.
/// Thin lines separate `rows` by `cols`.
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub grid: Frame,
    pub rows: usize,
    pub cols: usize,
    pub cell: f64,
    pub pattern: MatrixPattern,
    /// The filled cells, row by row.
    pub cells: Vec<MatrixCell>,
}

pub fn matrix(el: &Element) -> Matrix {
    let size = |key: &str| prop(el, key).parse::<usize>().map_or(5, |n| n.clamp(1, 24));
    let (rows, cols) = (size("rows"), size("cols"));
    let area = figure_area(el);
    let cell = (area.w / cols as f64).min(area.h / rows as f64).max(0.0);
    let (w, h) = (cell * cols as f64, cell * rows as f64);
    let grid = Frame::new(area.cx() - w / 2.0, area.cy() - h / 2.0, w, h);
    let pattern = MatrixPattern::parse(prop(el, "pattern")).unwrap_or(MatrixPattern::Random);
    let mut cells = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let opacity = match pattern {
                MatrixPattern::None => None,
                MatrixPattern::Causal => (c <= r).then_some(0.55),
                MatrixPattern::Diagonal => (c == r).then_some(0.55),
                MatrixPattern::Banded => (r.abs_diff(c) <= 1).then_some(0.55),
                MatrixPattern::Full => Some(0.55),
                MatrixPattern::Random => {
                    Some(((r * 7 + c * 13 + r * c * 5) % 5) as f64 / 5.0 * 0.7 + 0.1)
                }
            };
            if let Some(opacity) = opacity {
                let frame = Frame::new(
                    grid.x + c as f64 * cell,
                    grid.y + r as f64 * cell,
                    cell,
                    cell,
                );
                cells.push(MatrixCell { frame, opacity });
            }
        }
    }
    Matrix {
        grid,
        rows,
        cols,
        cell,
        pattern,
        cells,
    }
}

/// Where the picture of an element goes: the area of an image, the front face
/// of a feature map drawn as a volume, its front sheet or its flat box.
pub fn picture_frame(el: &Element) -> Frame {
    if el.kind.as_str() == "nn_tensor" {
        match tensor_look(el) {
            TensorLook::Volume => return cuboid(el).front,
            TensorLook::Sheets => {
                if let Some(front) = sheets(el).pop() {
                    return front;
                }
            }
            TensorLook::Flat => {}
        }
    }
    figure_area(el)
}

/// Corners of a polygon shape, `None` when the element is not one.
pub fn polygon_points(el: &Element) -> Option<Vec<(f64, f64)>> {
    if style::shape_of(el) != Shape::Polygon {
        return None;
    }
    let points = style::polygon_of(el)?;
    Some(
        points
            .into_iter()
            .map(|(x, y)| (el.x + x * el.width, el.y + y * el.height))
            .collect(),
    )
}

/// Values of the props of this module that are ignored when drawing.
pub(crate) fn element_problems(el: &Element) -> Vec<String> {
    let kind = el.kind.as_str();
    let mut problems = Vec::new();
    let mut check = |key: &str, valid: &dyn Fn(&str) -> bool| {
        let value = prop(el, key);
        if !value.is_empty() && !valid(value) {
            problems.push(format!("`{key}` has an invalid value `{value}`"));
        }
    };
    if has_state(kind) {
        check("state", &|v| matches!(v, "frozen" | "trainable"));
    }
    if kind == "nn_op" {
        check("op", &|v| OP_NAMES.contains(&v) || v.chars().count() <= 3);
    }
    if kind == "nn_matrix" {
        check("pattern", &|v| MatrixPattern::parse(v).is_some());
        for key in ["rows", "cols"] {
            check(key, &|v| {
                v.parse::<usize>().is_ok_and(|n| (1..=24).contains(&n))
            });
        }
    }
    problems
}

/// The text of the pill of a repeated block: `×6`, `×N`, or the value as
/// written when it is neither a number nor one letter.
pub fn repeat_label(el: &Element) -> Option<String> {
    let repeat = prop(el, "repeat");
    if repeat.is_empty() {
        return None;
    }
    let mut chars = repeat.chars();
    let letter = chars.next().is_some_and(char::is_alphabetic) && chars.next().is_none();
    let number = repeat.parse::<f64>().is_ok();
    Some(if letter || number {
        format!("×{repeat}")
    } else {
        repeat.to_owned()
    })
}

/// The pill inside the top right corner of a repeated block and its label,
/// 12 bold, centred.
pub fn repeat_pill(el: &Element) -> Option<(Frame, String)> {
    let label = repeat_label(el)?;
    let w = (text::text_width_bold(&label, 12.0) + 16.0)
        .max(30.0)
        .min((el.width - 20.0).max(0.0));
    Some((
        Frame::new(el.x + el.width - w - 10.0, el.y + 8.0, w, 20.0),
        label,
    ))
}

/// Where the text of a shape sits: the front face of a cuboid, else the box.
pub fn text_area(el: &Element) -> Frame {
    if style::shape_of(el) == Shape::Cuboid {
        cuboid(el).front
    } else {
        Frame::of(el)
    }
}

/// The lines of a box as drawn, centred on `(cx, cy)`: name 13 bold, `params`
/// 11 muted and `dims` 10.5 muted. With `vertical` the whole block is rotated
/// by -90 degrees around the centre.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxLabel {
    pub cx: f64,
    pub cy: f64,
    pub vertical: bool,
    /// Lines with their baselines before any rotation.
    /// `«stereotype»` above the name, 10.5 in the keyword ink.
    pub stereotype: Option<(String, f64)>,
    pub name: Vec<(String, f64)>,
    /// Up to 4 lines of `params`.
    pub params: Vec<(String, f64)>,
    pub dims: Option<(String, f64)>,
}

pub fn box_label(el: &Element) -> BoxLabel {
    let area = text_area(el);
    let blocks = text::text_blocks(el, el.width);
    let lines = |role: &str| -> Vec<String> {
        blocks
            .iter()
            .filter(|block| block.role == role)
            .flat_map(text::TextBlock::lines)
            .collect()
    };
    let stereotype = lines("stereotype").pop();
    let name = lines("name");
    let params = lines("params");
    let dims = lines("dims").pop();
    let extras = params.len() + usize::from(dims.is_some());
    let above = if stereotype.is_some() { 14.0 } else { 0.0 };
    let height = above + name.len() as f64 * BOX_NAME_PITCH + extras as f64 * 14.0;
    let top = area.cy() - height / 2.0;
    let first = top + above + 12.0;
    let stereotype = stereotype.map(|line| (line, top + 11.0));
    let mut next = match name.len() {
        0 => first,
        n => first + (n - 1) as f64 * BOX_NAME_PITCH + 14.5,
    };
    let mut extra = |line: String| {
        let baseline = next;
        next += 14.0;
        (line, baseline)
    };
    let params = params.into_iter().map(&mut extra).collect();
    let dims = dims.map(&mut extra);
    BoxLabel {
        cx: area.cx(),
        cy: area.cy(),
        vertical: is_vertical_text(el),
        stereotype,
        name: name
            .into_iter()
            .enumerate()
            .map(|(i, line)| (line, first + i as f64 * BOX_NAME_PITCH))
            .collect(),
        params,
        dims,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;
    use crate::model::{Diagram, Relationship};

    fn el(kind: &str, props: &[(&str, &str)]) -> Element {
        let mut el = Element::with_catalog_size(kind, kind, "Name", 0.0, 0.0);
        for (key, value) in props {
            el.props.insert((*key).to_owned(), (*value).to_owned());
        }
        el
    }

    #[test]
    fn captions_take_room_below_the_figure() {
        let plain = el("nn_tensor", &[]);
        assert!((caption_height(&plain) - 23.6).abs() < 1e-9);
        let sized = el("nn_tensor", &[("dims", "64×56×56")]);
        assert!((caption_height(&sized) - 38.1).abs() < 1e-9);
        let caption = caption(&sized);
        let top = figure_area(&sized).bottom();
        assert!((caption.name[0].1 - top - 16.0).abs() < 1e-9);
        assert!((caption.dims.unwrap().1 - top - 30.6).abs() < 1e-9);
        let mut bare = plain;
        bare.name.clear();
        assert_eq!(figure_area(&bare), Frame::of(&bare));
    }

    #[test]
    fn hidden_neurons_become_dots() {
        let layer = neurons(&el("nn_neurons", &[("units", "512")]));
        let dots: Vec<bool> = layer.slots.iter().map(|slot| slot.dots).collect();
        assert_eq!(dots, [false, false, true, false, false]);
        assert!(neurons(&el("nn_neurons", &[("units", "3")]))
            .slots
            .iter()
            .all(|slot| !slot.dots));
    }

    #[test]
    fn sheets_cells_and_labels_follow_their_props() {
        let stack = sheets(&el("nn_tensor", &[("look", "sheets"), ("count", "3")]));
        assert_eq!(stack.len(), 3);
        assert!(stack[0].x > stack[2].x && stack[0].y < stack[2].y);
        let cells = token_cells(&el("nn_tokens", &[("cells", "[CLS], a ,b")]));
        let texts: Vec<&str> = cells.iter().map(|cell| cell.text.as_str()).collect();
        assert_eq!(texts, ["[CLS]", "a", "b"]);
        assert_eq!(token_cells(&el("nn_tokens", &[])).len(), 5);
        for (repeat, label) in [("6", "×6"), ("N", "×N"), ("per stage", "per stage")] {
            assert_eq!(
                repeat_label(&el("nn_group", &[("repeat", repeat)])).as_deref(),
                Some(label)
            );
        }
    }

    #[test]
    fn box_lines_are_centred() {
        let conv = el("nn_conv", &[("params", "3×3"), ("dims", "64×112×112")]);
        let label = box_label(&conv);
        assert_eq!(label.name, vec![("Name".to_owned(), 32.0 - 22.0 + 12.0)]);
        let params = label.params[0].1;
        let (_, dims) = label.dims.unwrap();
        assert!((params - label.name[0].1 - 14.5).abs() < 1e-9);
        assert!((dims - params - 14.0).abs() < 1e-9);
    }

    #[test]
    fn additions_of_unequal_inputs_are_reported() {
        let mut diagram = Diagram::new(DiagramKind::NeuralArchitecture, "d");
        let mut add = el("nn_op", &[]);
        add.name.clear();
        let mut a = el("nn_conv", &[("dims", "64×56×56")]);
        a.id = "a".to_owned();
        let mut b = el("nn_linear", &[("dims", "64 x 1 x 56")]);
        b.id = "b".to_owned();
        diagram.elements = vec![add, a, b];
        diagram.relationships = vec![
            Relationship::new("r1", "nn_flow", "a", "nn_op"),
            Relationship::new("r2", "nn_skip", "b", "nn_op"),
        ];
        assert!(diagram.warnings().is_empty());
        diagram.elements[2]
            .props
            .insert("dims".to_owned(), "128×56×56".to_owned());
        assert_eq!(diagram.warnings().len(), 1);
        diagram.elements[2]
            .props
            .insert("dims".to_owned(), "C×H×W".to_owned());
        assert!(diagram.warnings().is_empty());
    }
}
