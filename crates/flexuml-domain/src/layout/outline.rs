//! Drawn outlines of elements: where an orthogonal end segment meets what the
//! renderer actually paints. Routes are planned on bounding boxes. The last
//! leg of each end is then extended (or clipped) along its own axis to the
//! outline. `ui/js/geometry.js` mirrors this module and both are checked
//! against `outline_cases.txt`.

use crate::model::{Element, Point, Side};
use crate::neural::{self, Frame, TensorLook};
use crate::style::{self, Direction, Shape};
use crate::text;

/// Half width and vertical extent of the stick figure drawn for an actor,
/// with a small gap.
const ACTOR_HALF: f64 = 21.0;
const ACTOR_HEAD: f64 = 6.0;
const ACTOR_FEET: f64 = 72.0;
/// Part of an elliptic side that takes ports: nearer the extremes a
/// connection looks tangential.
const ELLIPSE_PORT_PART: f64 = 0.7;

/// The text drawn below the figure of an actor, interface or port: top,
/// bottom and half width, with a small gap.
struct Label {
    bottom: f64,
}

fn label(el: &Element, first_baseline: f64, pitch: f64) -> Label {
    let lines = text::name_lines(el).len().max(1);
    Label {
        bottom: first_baseline + (lines - 1) as f64 * pitch + 4.0,
    }
}

/// Centre of the circle of an interface and its radius.
fn interface_circle(el: &Element) -> (f64, f64, f64) {
    let (w, h) = (el.width, el.height);
    (
        el.x + w / 2.0,
        el.y + 30.0_f64.min(h * 0.36),
        18.0_f64.min(w / 4.0).min(h / 4.0),
    )
}

/// Side length of the square drawn for a port.
fn port_square(el: &Element) -> f64 {
    22.0_f64.min(el.width - 8.0).min(el.height - 20.0).max(8.0)
}

/// The box of a small figure that routes can meet: the circle of an interface
/// or round node, the square of a port, the stick figure of an actor. Ends
/// that do not fit side by side at the usual spacing are fanned out inside it.
pub(super) fn small_figure(el: &Element) -> Option<(f64, f64, f64, f64)> {
    let (cx, cy) = (el.x + el.width / 2.0, el.y + el.height / 2.0);
    let around = |cx: f64, cy: f64, r: f64| Some((cx - r, cy - r, r * 2.0, r * 2.0));
    match el.kind.as_str() {
        "provided_interface" | "required_interface" => {
            let (cx, cy, r) = interface_circle(el);
            around(cx, cy, r)
        }
        "port" => {
            let r = port_square(el) / 2.0;
            around(cx, el.y + 7.0 + r, r)
        }
        "actor" => Some((
            cx - ACTOR_HALF,
            el.y + ACTOR_HEAD,
            ACTOR_HALF * 2.0,
            ACTOR_FEET - ACTOR_HEAD,
        )),
        _ => node_radius(el).and_then(|r| around(cx, cy, r)),
    }
}

/// Radius of the round control nodes.
fn node_radius(el: &Element) -> Option<f64> {
    let least = match el.kind.as_str() {
        "initial_node" | "initial_pseudo" => 4.0,
        "final_node" | "final_state" | "flow_final_node" | "history_pseudo" => 6.0,
        _ => return None,
    };
    Some((el.width.min(el.height) / 2.0 - 3.0).max(least))
}

/// Whether `point` lies on the drawn outline of `el`, within `tolerance`. From
/// below, the name written under a figure counts as part of it.
pub(super) fn attached(el: &Element, point: Point, tolerance: f64) -> bool {
    [Side::Left, Side::Right, Side::Top, Side::Bottom]
        .into_iter()
        .any(|side| {
            let (lat, across) = match side {
                Side::Left | Side::Right => (point.y, point.x),
                Side::Top | Side::Bottom => (point.x, point.y),
            };
            outline(el, side, lat).is_some_and(|c| (c - across).abs() <= tolerance)
        })
}

/// Top and height of the name of an element that writes it below its figure.
pub(super) fn name_band(el: &Element, lines: usize) -> Option<(f64, f64)> {
    match el.kind.as_str() {
        "actor" => Some((el.y + 72.0, lines as f64 * 15.6)),
        "port" => Some((el.y + 10.0 + port_square(el), lines as f64 * 13.8)),
        kind if neural::is_figure_kind(kind) => {
            let area = neural::figure_area(el);
            let dims = if neural::caption_dims(el).is_empty() {
                0.0
            } else {
                14.5
            };
            Some((area.bottom() + 4.0, lines as f64 * 15.6 + dims))
        }
        _ => None,
    }
}

/// Point the midpoint ports of an element line up with.
pub(super) fn port_center(el: &Element) -> Point {
    let mid = Point::new(el.x + el.width / 2.0, el.y + el.height / 2.0);
    match el.kind.as_str() {
        "actor" => Point::new(mid.x, el.y + 12.0 + el.height.min(72.0) / 2.0),
        "port" => Point::new(mid.x, el.y + 7.0 + port_square(el) / 2.0),
        "provided_interface" | "required_interface" => Point::new(mid.x, interface_circle(el).1),
        kind if neural::is_figure_kind(kind) => {
            let area = neural::figure_area(el);
            Point::new(area.cx(), area.cy())
        }
        _ => mid,
    }
}

fn is_ellipse(el: &Element) -> bool {
    match el.kind.as_str() {
        "use_case" | "dfd_process" | "nn_op" => true,
        _ => matches!(
            style::explicit_shape(el),
            Some(Shape::Ellipse | Shape::Circle)
        ),
    }
}

/// Strips the box of an ellipse is cut into by [`covered`].
const STRIPS: u32 = 8;

/// The area texts have to keep out of, as `(x, y, width, height)` boxes: the
/// whole box of an element, or for an ellipse a stack of strips that follow
/// its outline, leaving the empty corners free.
pub(super) fn covered(el: &Element) -> Vec<(f64, f64, f64, f64)> {
    if !is_ellipse(el) {
        return vec![(el.x, el.y, el.width, el.height)];
    }
    let (a, b) = (el.width / 2.0, el.height / 2.0);
    let height = el.height / f64::from(STRIPS);
    (0..STRIPS)
        .map(|i| {
            let top = f64::from(i) * height;
            // The widest line of the strip is the one nearest the middle.
            let nearest = (b.clamp(top, top + height) - b) / b.max(1e-9);
            let half = a * (1.0 - nearest * nearest).max(0.0).sqrt();
            (el.x + a - half, el.y + top, 2.0 * half, height)
        })
        .collect()
}

/// Boundary toward `target` of the elements drawn as an ellipse, a circle or a
/// figure smaller than their box.
pub(super) fn figure_anchor(el: &Element, target: Point) -> Option<Point> {
    let (x, y, w, h) = if is_ellipse(el) {
        (el.x, el.y, el.width, el.height)
    } else {
        small_figure(el)?
    };
    let (hw, hh) = ((w / 2.0).max(1.0), (h / 2.0).max(1.0));
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (dx, dy) = (target.x - cx, target.y - cy);
    // A square or the figure of an actor, else an ellipse.
    let length = if matches!(el.kind.as_str(), "port" | "actor") {
        (dx.abs() / hw).max(dy.abs() / hh)
    } else {
        ((dx / hw).powi(2) + (dy / hh).powi(2)).sqrt()
    };
    (length > 1e-9).then(|| Point::new(cx + dx / length, cy + dy / length))
}

/// The stretch of a side (in world coordinates along it) where ports look
/// attached, when it is narrower than the side.
pub(super) fn port_span(el: &Element, side: Side) -> Option<(f64, f64)> {
    let lateral = matches!(side, Side::Left | Side::Right);
    if is_ellipse(el) {
        let (start, len) = if lateral {
            (el.y, el.height)
        } else {
            (el.x, el.width)
        };
        let (mid, half) = (start + len / 2.0, len / 2.0 * ELLIPSE_PORT_PART);
        return Some((mid - half, mid + half));
    }
    // A polygon may not reach the whole side.
    if let Some(points) = neural::polygon_points(el) {
        let along = points.iter().map(|(x, y)| if lateral { *y } else { *x });
        let low = along.clone().fold(f64::INFINITY, f64::min);
        let high = along.fold(f64::NEG_INFINITY, f64::max);
        return Some((low, high));
    }
    match el.kind.as_str() {
        // Below the hands the name starts.
        "actor" if lateral => Some((el.y + 12.0, el.y + el.height.min(ACTOR_FEET - 2.0))),
        "dfd_data_store" if !lateral => Some((el.x + 26.0, el.x + el.width)),
        "nn_matrix" => {
            let grid = neural::matrix(el).grid;
            Some(if lateral {
                (grid.y, grid.bottom())
            } else {
                (grid.x, grid.right())
            })
        }
        kind if lateral && neural::is_figure_kind(kind) => {
            let area = neural::figure_area(el);
            Some((area.y, area.bottom()))
        }
        _ => None,
    }
}

/// Inward depth of a rounded corner of radius `r` at `lat` on a side that
/// runs from `lo` to `hi`.
fn corner(lat: f64, lo: f64, hi: f64, r: f64) -> f64 {
    let r = r.min((hi - lo) / 2.0).max(0.0);
    let d = (lo + r - lat).max(lat - (hi - r)).max(0.0).min(r);
    r - (r * r - d * d).sqrt()
}

/// How far inside its side of the bounding box the drawn outline lies, at the
/// coordinate `lat` along the side. `None` when the line at `lat` misses the
/// shape. A negative depth is outside the box (text below it).
fn depth(el: &Element, side: Side, lat: f64) -> Option<f64> {
    let (x, y, w, h) = (el.x, el.y, el.width.max(0.0), el.height.max(0.0));
    let (right, bottom) = (x + w, y + h);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let lateral = matches!(side, Side::Left | Side::Right);
    let (lo, hi) = if lateral { (y, bottom) } else { (x, right) };
    // Half extent along the side and across it.
    let (mid, half, across) = if lateral {
        (cy, h / 2.0, w / 2.0)
    } else {
        (cx, w / 2.0, h / 2.0)
    };
    // Distance from the middle of the side, 0 to 1.
    let off = if half > 0.0 {
        (lat - mid).abs() / half
    } else {
        0.0
    };
    let kind = el.kind.as_str();
    if kind == "actor" {
        let name = label(el, y + 84.0, 15.6);
        return match side {
            Side::Left | Side::Right => (lat >= y + ACTOR_HEAD && lat <= y + ACTOR_FEET)
                .then_some((w / 2.0 - ACTOR_HALF).max(0.0)),
            Side::Top => ((lat - cx).abs() <= ACTOR_HALF).then_some(ACTOR_HEAD),
            Side::Bottom => ((lat - cx).abs() <= ACTOR_HALF).then_some(bottom - name.bottom),
        };
    }
    if matches!(kind, "provided_interface" | "required_interface") {
        let (cx, cy, r) = interface_circle(el);
        let name = label(
            el,
            cy + r + text::INTERFACE_LABEL_GAP,
            text::INTERFACE_LABEL_LINE_H,
        );
        return below_label(el, side, lat, (cx, cy, r), &name, |d| {
            (r * r - d * d).sqrt()
        });
    }
    if kind == "port" {
        let size = port_square(el);
        let (cx, cy, r) = (x + w / 2.0, y + 7.0 + size / 2.0, size / 2.0);
        let name = label(el, y + 7.0 + size + 13.0, 13.8);
        return below_label(el, side, lat, (cx, cy, r), &name, |_| r);
    }
    if lat < lo - 1e-9 || lat > hi + 1e-9 {
        return None;
    }
    if neural::is_figure_kind(kind) {
        return figure_depth(el, side, lat);
    }
    // An ellipse or circle of half axes `along` and `deep` centred in the box.
    let round = |along: f64, deep: f64| {
        let k = (lat - mid) / along;
        (k.abs() <= 1.0).then(|| across - deep * (1.0 - k * k).sqrt())
    };
    if is_ellipse(el) {
        return round(half.max(1e-9), across);
    }
    if let Some(r) = node_radius(el) {
        return round(r, r);
    }
    let rounded = |r: f64| Some(corner(lat, lo, hi, r));
    let chosen = style::explicit_shape(el).is_some();
    if style::is_shapeable(kind) && (chosen || kind == "graph_node" || kind.starts_with("nn_")) {
        return shape_depth(el, side, lat);
    }
    // Cards that are not one rounded box keep their own outline.
    if let Some(radius) = style::radius_of(el) {
        if style::has_corner_radius(kind) && kind != "ai_memory" && !kind.ends_with("lifeline") {
            return rounded(radius.min(w.min(h) / 2.0));
        }
    }
    match kind {
        "nn_group" => rounded(18.0),
        "system_boundary" | "partition" => rounded(16.0),
        "architecture_boundary" | "graph_group" => rounded(18.0),
        "state_region" => rounded(8.0),
        "decision_node" | "merge_node" | "choice_pseudo" => {
            let (a, b) = (half - 2.0, across - 2.0);
            let d = (lat - mid).abs();
            (d <= a).then(|| across - b * (1.0 - d / a))
        }
        "fork_node" | "join_node" | "fork_bar" | "join_bar" => {
            // A bar is drawn at least 8 high.
            let grow = (8.0 - h).max(0.0);
            Some(match side {
                Side::Bottom => corner(lat, lo, hi, 6.0_f64.min(h / 2.0)) - grow,
                _ => corner(lat, lo, hi, 6.0_f64.min(h / 2.0)),
            })
        }
        "note" => {
            let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
            Some(match side {
                Side::Top => (lat - (right - fold)).max(0.0),
                Side::Right => (y + fold - lat).max(0.0),
                _ => 0.0,
            })
        }
        "artifact" => {
            let fold = 16.0_f64.min(w / 4.0).min(h / 4.0);
            let cut = match side {
                Side::Top => (lat - (right - fold)).max(0.0),
                Side::Right => (y + fold - lat).max(0.0),
                _ => 0.0,
            };
            Some(cut.max(corner(lat, lo, hi, 8.0)))
        }
        "package" | "profile" => {
            let tab_end = x + (w * 0.46).min(118.0) + 8.0;
            Some(match side {
                Side::Top if lat > tab_end => 17.0,
                Side::Right if lat < y + 17.0 => right - tab_end,
                Side::Bottom => corner(lat, lo, hi, 12.0),
                _ => 0.0,
            })
        }
        "node" | "device" | "execution_environment" | "container" | "process" => {
            let d = 13.0_f64.min(w / 6.0).min(h / 6.0);
            Some(match side {
                Side::Left | Side::Top => (lo + d - lat).max(0.0),
                Side::Right | Side::Bottom => (lat - (hi - d)).max(0.0),
            })
        }
        "send_signal" => Some(match side {
            Side::Left => 6.0,
            Side::Right => 18.0 * off,
            _ => ((lat - (right - 18.0)) / 18.0).max(0.0) * across,
        }),
        "accept_event" => Some(match side {
            Side::Left => 16.0 * (1.0 - off),
            _ => 0.0,
        }),
        "dfd_data_store" => match side {
            Side::Left => Some(22.0),
            Side::Right => Some(0.0),
            _ => (lat >= x + 22.0).then_some(0.0),
        },
        "ai_agent" => Some(octagon(el, side, lat)),
        "ai_knowledge_store" => Some(cylinder(el, side, lat)),
        "ai_data_source" => Some(match side {
            // The wavy lower edge: two quadratic curves 8 above the bottom.
            Side::Bottom => {
                let t = ((right - lat) / (w / 2.0).max(1.0)).clamp(0.0, 2.0);
                if t <= 1.0 {
                    8.0 + 24.0 * t * (1.0 - t)
                } else {
                    8.0 - 24.0 * (t - 1.0) * (2.0 - t)
                }
            }
            _ => 0.0,
        }),
        // Two stacked cards offset by 8.
        "ai_memory" => Some(match side {
            Side::Left if lat < y + 8.0 => 8.0,
            Side::Top if lat < x + 8.0 => 8.0,
            Side::Right if lat > bottom - 8.0 => 8.0,
            Side::Bottom if lat > right - 8.0 => 8.0,
            _ => 0.0,
        }),
        "class" | "interface" | "abstract_class" | "enum" | "object" | "stereotype"
        | "metaclass" | "c4_person" | "c4_system" | "c4_external_system" | "c4_container"
        | "c4_component" | "c4_code" | "c4_database" => rounded(12.0_f64.min(h / 2.0)),
        "state" => rounded(16.0_f64.min(h / 2.0)),
        "composite_state" => rounded(18.0_f64.min(h / 2.0)),
        "action" => rounded(18.0_f64.min(h / 2.0)),
        "object_node" | "interaction_use" => rounded(8.0),
        "dfd_external_entity" | "dag_node" => rounded(6.0),
        "dag_input" | "dag_output" => rounded(24.0_f64.min(h / 2.0)),
        "ai_model" => rounded(10.0),
        "ai_tool" | "ai_guardrail" => rounded(2.0),
        "component" | "structured_classifier" | "part" => rounded(12.0),
        _ => Some(0.0),
    }
}

/// Depth of the cut corners of an octagon.
fn octagon(el: &Element, side: Side, lat: f64) -> f64 {
    let c = neural::octagon_cut(el);
    let (lo, hi) = match side {
        Side::Left | Side::Right => (el.y, el.y + el.height),
        Side::Top | Side::Bottom => (el.x, el.x + el.width),
    };
    (lo + c - lat).max(lat - (hi - c)).max(0.0)
}

/// Depth of the curved lids of a cylinder. Its walls are the box sides.
fn cylinder(el: &Element, side: Side, lat: f64) -> f64 {
    let half = el.width / 2.0;
    match side {
        Side::Left | Side::Right => 0.0,
        Side::Top | Side::Bottom => {
            let off = if half > 0.0 {
                (lat - el.x - half).abs() / half
            } else {
                0.0
            };
            neural::cylinder_cap(el) * (1.0 - (1.0 - off * off).max(0.0).sqrt())
        }
    }
}

/// Depth of a cuboid drawn in `front` plus `d` up and to the right, measured
/// from the sides of the frame.
fn cuboid(frame: Frame, d: f64, side: Side, lat: f64) -> f64 {
    match side {
        Side::Left => frame.y + d - lat,
        Side::Top => frame.x + d - lat,
        Side::Right => lat - (frame.bottom() - d),
        Side::Bottom => lat - (frame.right() - d),
    }
    .max(0.0)
}

/// Depth of a trapezoid whose short side is on `direction`.
fn trapezoid(el: &Element, side: Side, lat: f64) -> f64 {
    let (x, y) = (el.x, el.y);
    let (w, h) = (el.width.max(1e-9), el.height.max(1e-9));
    let t = style::taper_of(el);
    let short = match style::direction_of(el) {
        Direction::Right => Side::Right,
        Direction::Left => Side::Left,
        Direction::Up => Side::Top,
        Direction::Down => Side::Bottom,
    };
    let lateral = matches!(short, Side::Left | Side::Right);
    // Length of the long side and the distance across the shape.
    let (start, length, across) = if lateral { (y, h, w) } else { (x, w, h) };
    let cut = length * t;
    if side == short {
        let from_end = (lat - start).min(start + length - lat).max(0.0);
        return if from_end < cut {
            across * (1.0 - from_end / cut)
        } else {
            0.0
        };
    }
    if matches!(side, Side::Left | Side::Right) == lateral {
        return 0.0;
    }
    // A slanted side: it moves inwards towards the short side.
    let along = if lateral {
        (lat - x) / w
    } else {
        (lat - y) / h
    };
    let toward = match short {
        Side::Right | Side::Bottom => along,
        _ => 1.0 - along,
    };
    cut * toward.clamp(0.0, 1.0)
}

/// Depth of a polygon: the first edge the line at `lat` meets from `side`.
/// `None` when it misses the shape.
fn polygon(el: &Element, side: Side, lat: f64) -> Option<f64> {
    let points = neural::polygon_points(el)?;
    // Each point as (along the side, towards the inside of the box).
    let seen = |(x, y): (f64, f64)| match side {
        Side::Left => (y, x - el.x),
        Side::Right => (y, el.x + el.width - x),
        Side::Top => (x, y - el.y),
        Side::Bottom => (x, el.y + el.height - y),
    };
    let mut found: Option<f64> = None;
    for (i, point) in points.iter().enumerate() {
        let (a, b) = (seen(*point), seen(points[(i + 1) % points.len()]));
        if lat < a.0.min(b.0) - 1e-9 || lat > a.0.max(b.0) + 1e-9 {
            continue;
        }
        let depth = if (b.0 - a.0).abs() < 1e-9 {
            a.1.min(b.1)
        } else {
            a.1 + (b.1 - a.1) * ((lat - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
        };
        found = Some(found.map_or(depth, |best| best.min(depth)));
    }
    found
}

/// Depth of a shapeable element.
fn shape_depth(el: &Element, side: Side, lat: f64) -> Option<f64> {
    let (x, y, w, h) = (el.x, el.y, el.width.max(0.0), el.height.max(0.0));
    let (right, bottom) = (x + w, y + h);
    let lateral = matches!(side, Side::Left | Side::Right);
    let (lo, hi) = if lateral { (y, bottom) } else { (x, right) };
    let (half, across) = if lateral {
        (h / 2.0, w / 2.0)
    } else {
        (w / 2.0, h / 2.0)
    };
    let off = if half > 0.0 {
        (lat - (lo + half)).abs() / half
    } else {
        0.0
    };
    Some(match style::shape_of(el) {
        Shape::Box | Shape::Rounded | Shape::Pill => corner(lat, lo, hi, style::box_radius(el)),
        // Handled as an ellipse.
        Shape::Ellipse | Shape::Circle => return None,
        Shape::Diamond => across * off,
        Shape::Hexagon => {
            let inset = (h * 0.28).min(w * 0.22).max(1e-9);
            if lateral {
                inset * off
            } else {
                ((x + inset - lat).max(lat - (right - inset)).max(0.0) / inset) * across
            }
        }
        Shape::Parallelogram => {
            let skew = (h * 0.32).min(w * 0.2).max(1e-9);
            let down = if h > 0.0 { (lat - y) / h } else { 0.0 };
            match side {
                Side::Left => skew * (1.0 - down),
                Side::Right => skew * down,
                Side::Top => h * ((x + skew - lat) / skew).max(0.0),
                Side::Bottom => h * ((lat - (right - skew)) / skew).max(0.0),
            }
        }
        Shape::Trapezoid => trapezoid(el, side, lat),
        Shape::Cylinder => cylinder(el, side, lat),
        Shape::Octagon => octagon(el, side, lat),
        Shape::Cuboid => cuboid(Frame::of(el), neural::cuboid_depth(el), side, lat),
        Shape::Polygon => return polygon(el, side, lat),
    })
}

/// Depth of a figure with a caption below it. The sides and the top follow the
/// figure, the bottom is the box when there is a caption.
fn figure_depth(el: &Element, side: Side, lat: f64) -> Option<f64> {
    let area = neural::figure_area(el);
    if side == Side::Bottom && neural::caption_height(el) > 0.0 {
        return Some(0.0);
    }
    let lateral = matches!(side, Side::Left | Side::Right);
    // Distance from the figure to the box side the depth is measured from.
    let gap = match side {
        Side::Left => area.x - el.x,
        Side::Top => area.y - el.y,
        Side::Right => el.x + el.width - area.right(),
        Side::Bottom => el.y + el.height - area.bottom(),
    };
    // The depth inside a rounded box `frame`, `None` beside it.
    let boxed = |frame: Frame, radius: f64| {
        let (lo, hi) = if lateral {
            (frame.y, frame.bottom())
        } else {
            (frame.x, frame.right())
        };
        let inset = match side {
            Side::Left => frame.x - area.x,
            Side::Top => frame.y - area.y,
            Side::Right => area.right() - frame.right(),
            Side::Bottom => area.bottom() - frame.bottom(),
        };
        (lat >= lo - 1e-9 && lat <= hi + 1e-9).then(|| inset + corner(lat, lo, hi, radius))
    };
    let depth = match el.kind.as_str() {
        "nn_neurons" => {
            let neurons = neural::neurons(el);
            boxed(neurons.capsule, neurons.capsule_radius)
        }
        "nn_tensor" => match neural::tensor_look(el) {
            TensorLook::Volume => {
                let inside = !lateral || lat <= area.bottom() + 1e-9;
                inside.then(|| cuboid(area, neural::cuboid_depth(el), side, lat))
            }
            TensorLook::Sheets => neural::sheets(el)
                .into_iter()
                .filter_map(|sheet| boxed(sheet, neural::SHEET_RADIUS))
                .reduce(f64::min),
            TensorLook::Flat => boxed(area, neural::FLAT_RADIUS),
        },
        "nn_matrix" => boxed(neural::matrix(el).grid, 0.0),
        "image" => boxed(area, style::corner_radius(el, 0.0)),
        _ => boxed(area, 0.0),
    };
    depth.map(|depth| gap + depth)
}

/// Depth for a small figure (circle or square of centre and half size) with a
/// name below it: the sides and top meet the figure, the bottom side stops
/// under the name.
fn below_label(
    el: &Element,
    side: Side,
    lat: f64,
    (cx, cy, r): (f64, f64, f64),
    name: &Label,
    reach: impl Fn(f64) -> f64,
) -> Option<f64> {
    let (x, y, w, h) = (el.x, el.y, el.width, el.height);
    let off = match side {
        Side::Left | Side::Right => lat - cy,
        Side::Top | Side::Bottom => lat - cx,
    };
    (off.abs() <= r).then(|| match side {
        Side::Left => cx - reach(off) - x,
        Side::Right => x + w - (cx + reach(off)),
        Side::Top => cy - reach(off) - y,
        Side::Bottom => y + h - name.bottom,
    })
}

/// Coordinate (x for a left or right side, y otherwise) where the line at
/// `lat` enters the drawn shape from `side`.
pub(super) fn outline(el: &Element, side: Side, lat: f64) -> Option<f64> {
    let depth = depth(el, side, lat)?;
    Some(match side {
        Side::Left => el.x + depth,
        Side::Right => el.x + el.width.max(0.0) - depth,
        Side::Top => el.y + depth,
        Side::Bottom => el.y + el.height.max(0.0) - depth,
    })
}

/// Moves `end` along its axis-aligned segment toward `next` onto the outline
/// of `el`. Diagonal segments, lines that miss the shape and shapes reaching
/// past `next` are left alone.
fn clip_end(el: &Element, end: Point, next: Point) -> Point {
    clip_toward(el, end, next, false)
}

/// [`clip_end`]. With `inside` the line runs into the element, so the outline
/// is that of the side behind `end`.
fn clip_toward(el: &Element, end: Point, next: Point, inside: bool) -> Point {
    let (dx, dy) = (next.x - end.x, next.y - end.y);
    let (side, lat, sign, toward) = if dy.abs() < 0.01 && dx.abs() >= 0.01 {
        let side = side_toward(true, (dx > 0.0) != inside);
        (side, end.y, dx.signum(), next.x)
    } else if dx.abs() < 0.01 && dy.abs() >= 0.01 {
        let side = side_toward(false, (dy > 0.0) != inside);
        (side, end.x, dy.signum(), next.y)
    } else {
        return end;
    };
    match outline(el, side, lat) {
        Some(c) if (toward - c) * sign > 0.5 => match side {
            Side::Left | Side::Right => Point::new(c, end.y),
            _ => Point::new(end.x, c),
        },
        _ => end,
    }
}

/// Puts both ends of a route on the drawn outlines of its elements.
pub(super) fn clip_route(points: &mut [Point], from: &Element, to: &Element) {
    let n = points.len();
    if n < 2 {
        return;
    }
    points[0] = clip_end(from, points[0], points[1]);
    points[n - 1] = clip_end(to, points[n - 1], points[n - 2]);
}

/// The ends of a route between a container and its content: the outer end lies
/// on the inner side of the container, the inner end is treated as usual.
/// `bend` also applies [`reach_route`] to the inner end.
pub(super) fn nested_route(
    points: &mut Vec<Point>,
    outer: &Element,
    inner: &Element,
    outer_first: bool,
    bend: bool,
) {
    if points.len() < 2 {
        return;
    }
    if outer_first {
        points.reverse();
    }
    // The inner end is now first.
    if bend {
        reach_end(points, inner, outer);
    }
    let n = points.len();
    points[0] = clip_end(inner, points[0], points[1]);
    points[n - 1] = clip_toward(outer, points[n - 1], points[n - 2], true);
    if outer_first {
        points.reverse();
    }
}

/// Largest distance a whole end leg is moved sideways to meet a figure.
const LEG_SHIFT: f64 = 32.0;
/// Shortest visible stretch kept between a new bend and the outline.
const MIN_STUB: f64 = 16.0;

/// Bends the ends whose last leg passes beside the drawn figure, so that they
/// reach it. Routes saved by older versions end on the bounding box. Only the
/// drawn polyline changes. Run it before [`clip_route`].
pub(super) fn reach_route(points: &mut Vec<Point>, from: &Element, to: &Element) {
    if points.len() < 2 {
        return;
    }
    reach_end(points, from, to);
    points.reverse();
    reach_end(points, to, from);
    points.reverse();
}

/// [`reach_route`] for the end at the first point. `other` is the element at
/// the last point.
fn reach_end(points: &mut Vec<Point>, el: &Element, other: &Element) {
    let end = points[0];
    let Some(first) = points
        .iter()
        .position(|p| (p.x - end.x).abs() >= 0.01 || (p.y - end.y).abs() >= 0.01)
    else {
        return;
    };
    let next = points[first];
    let horizontal = (next.y - end.y).abs() < 0.01;
    if !horizontal && (next.x - end.x).abs() >= 0.01 {
        return;
    }
    // Coordinates along the leg and across it.
    let along = |p: Point| if horizontal { p.x } else { p.y };
    let across = |p: Point| if horizontal { p.y } else { p.x };
    let at = |a: f64, c: f64| {
        if horizontal {
            Point::new(a, c)
        } else {
            Point::new(c, a)
        }
    };
    let sign = (along(next) - along(end)).signum();
    let side = match (horizontal, sign > 0.0) {
        (true, true) => Side::Right,
        (true, false) => Side::Left,
        (false, true) => Side::Bottom,
        (false, false) => Side::Top,
    };
    let lat = across(end);
    if outline(el, side, lat).is_some() {
        return;
    }
    let (_, _, w, h) = small_figure(el).unwrap_or((el.x, el.y, el.width, el.height));
    let size = if horizontal { h } else { w };
    let center = across(port_center(el));
    // A square looks attached up to its edges, a round figure does not.
    let part = if el.kind.as_str() == "port" {
        0.46
    } else {
        0.3
    };
    let near = lat.clamp(center - size * part, center + size * part);
    let target = if outline(el, side, near).is_some() {
        near
    } else {
        center
    };
    let Some(edge) = outline(el, side, target) else {
        return;
    };

    // Move the whole end leg when the rest of the route allows it.
    if (target - lat).abs() <= LEG_SHIFT {
        let run = points
            .iter()
            .take_while(|p| (across(**p) - lat).abs() < 0.01)
            .count();
        let fits = match points.get(run) {
            Some(&turn) => {
                let before = across(turn) - lat;
                let after = across(turn) - target;
                (along(turn) - along(points[run - 1])).abs() < 0.01
                    && before * after > 0.0
                    && after.abs() >= 8.0
            }
            // A straight line: the other element has to take the new height.
            None => {
                let far = side_toward(horizontal, sign < 0.0);
                outline(other, far, target).is_some()
            }
        };
        if fits {
            for p in &mut points[..run] {
                *p = at(along(*p), target);
            }
            return;
        }
    }

    // Otherwise turn beside the element and come in level with the figure.
    let border = match side {
        Side::Left => el.x,
        Side::Right => el.x + el.width,
        Side::Top => el.y,
        Side::Bottom => el.y + el.height,
    };
    let stub = ((border - edge) * sign).max(MIN_STUB);
    let mut bend = edge + sign * stub;
    let room = (along(next) - edge) * sign;
    if (along(next) - bend) * sign < 4.0 {
        if room < 8.0 {
            return;
        }
        bend = edge + sign * room / 2.0;
    }
    points.splice(
        0..first,
        [at(edge, target), at(bend, target), at(bend, lat)],
    );
}

fn side_toward(horizontal: bool, forward: bool) -> Side {
    match (horizontal, forward) {
        (true, true) => Side::Right,
        (true, false) => Side::Left,
        (false, true) => Side::Bottom,
        (false, false) => Side::Top,
    }
}

#[cfg(test)]
#[path = "outline_tests.rs"]
mod tests;
