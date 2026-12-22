//! Relationships between an element and one of its ancestors. They are drawn
//! inside the container: one straight line from the inner side of its border
//! to the child. `ui/js/geometry.js` mirrors this file.

use super::{
    actor_figure, is_ancestor_element, is_back_kind, is_routable_kind, outline,
    segment_intersects_rect, waypoint_anchor, LayoutOptions, Rect,
};
use crate::model::{Diagram, Element, Point, Relationship, Side};

/// Shortest line that still shows its arrowhead well.
const MIN_LENGTH: f64 = 16.0;
/// Share of the inner side that the line may move along.
const SPREAD: f64 = 0.4;

/// The `(outer, inner)` elements when one end of `rel` holds the other inside
/// its box. Ports sit on the border and are left to the router.
pub(super) fn pair<'a>(
    diagram: &'a Diagram,
    rel: &Relationship,
) -> Option<(&'a Element, &'a Element)> {
    if rel.from == rel.to || !is_routable_kind(diagram) {
        return None;
    }
    let (from, to) = (diagram.element(&rel.from)?, diagram.element(&rel.to)?);
    let (outer, inner) = if is_ancestor_element(diagram, &from.id, &to.id) {
        (from, to)
    } else if is_ancestor_element(diagram, &to.id, &from.id) {
        (to, from)
    } else {
        return None;
    };
    let (a, b) = (Rect::of(outer), Rect::of(inner));
    let held = b.x >= a.x && b.y >= a.y && b.right() <= a.right() && b.bottom() <= a.bottom();
    (inner.kind.as_str() != "port" && held).then_some((outer, inner))
}

fn within(rect: Rect, p: Point) -> bool {
    p.x >= rect.x - 0.5
        && p.x <= rect.right() + 0.5
        && p.y >= rect.y - 0.5
        && p.y <= rect.bottom() + 0.5
}

/// True when a stored route of an unlocked relationship leaves the container,
/// which happens when its waypoints belong to an earlier position.
pub(super) fn stale(rel: &Relationship, outer: &Element) -> bool {
    let rect = Rect::of(outer);
    !rel.locked
        && rel
            .waypoints
            .iter()
            .any(|p| p.x.is_finite() && p.y.is_finite() && !within(rect, *p))
}

/// Where the route meets the container: `near` is the waypoint next to that
/// end and `next` the point after it. The last leg goes on straight to the
/// border.
pub(super) fn outer_anchor(outer: &Element, near: Point, next: Point) -> Point {
    let rect = Rect::of(outer);
    if within(rect, near) {
        let (dx, dy) = (near.x - next.x, near.y - next.y);
        if dy.abs() < 0.01 && dx.abs() >= 0.01 {
            let x = if dx > 0.0 { rect.right() } else { rect.x };
            return Point::new(x, near.y);
        }
        if dx.abs() < 0.01 && dy.abs() >= 0.01 {
            let y = if dy > 0.0 { rect.bottom() } else { rect.y };
            return Point::new(near.x, y);
        }
    }
    waypoint_anchor(outer, near)
}

/// What a line from `a` to `b` runs into: siblings and cousins, and the other
/// routes.
fn penalty(
    diagram: &Diagram,
    (outer, inner): (&Element, &Element),
    (a, b): (Point, Point),
    others: &[Vec<Point>],
    options: &LayoutOptions,
) -> f64 {
    let mut sum = 0.0;
    for element in &diagram.elements {
        if element.id == outer.id
            || element.id == inner.id
            || is_back_kind(element.kind.as_str())
            || is_ancestor_element(diagram, &element.id, &inner.id)
            || is_ancestor_element(diagram, &inner.id, &element.id)
        {
            continue;
        }
        let rect = Rect::of(element);
        if segment_intersects_rect(a, b, rect) {
            sum += 1000.0;
        } else if segment_intersects_rect(a, b, rect.inflate(options.node_edge)) {
            sum += 10.0;
        }
    }
    let flat = (a.y - b.y).abs() < 0.01;
    let along = |p: Point| if flat { p.x } else { p.y };
    let across = |p: Point| if flat { p.y } else { p.x };
    let (lo, hi) = (along(a).min(along(b)), along(a).max(along(b)));
    for route in others {
        for leg in route.windows(2) {
            let (p, q) = (leg[0], leg[1]);
            let (from, to) = (along(p).min(along(q)), along(p).max(along(q)));
            if (across(p) - across(q)).abs() < 0.01 {
                if (across(p) - across(a)).abs() < options.edge_edge - 0.01
                    && to.min(hi) - from.max(lo) > 0.5
                {
                    sum += 500.0;
                }
            } else if (along(p) - along(q)).abs() < 0.01
                && along(p) > lo + 0.5
                && along(p) < hi - 0.5
                && across(p).min(across(q)) < across(a)
                && across(p).max(across(q)) > across(a)
            {
                sum += 5.0;
            }
        }
    }
    sum
}

/// The straight line between the two ends, in the direction of the
/// relationship: the side with the fewest things in the way, then the shortest.
/// The top side crosses the title band, so it is the last choice.
pub(super) fn route(
    diagram: &Diagram,
    rel: &Relationship,
    (outer, inner): (&Element, &Element),
    others: &[Vec<Point>],
    options: &LayoutOptions,
) -> Option<[Point; 2]> {
    let a = Rect::of(outer);
    let b = actor_figure(inner).unwrap_or_else(|| Rect::of(inner));
    let center = outline::port_center(inner);
    let mut best: Option<(f64, f64, Point, Point)> = None;
    for side in [Side::Right, Side::Left, Side::Bottom, Side::Top] {
        let flat = matches!(side, Side::Left | Side::Right);
        let (mid, size) = if flat {
            (center.y, b.h)
        } else {
            (center.x, b.w)
        };
        let length = match side {
            Side::Right => a.right() - b.right(),
            Side::Left => b.x - a.x,
            Side::Bottom => a.bottom() - b.bottom(),
            Side::Top => b.y - a.y,
        };
        if length < 1.0 {
            continue;
        }
        for step in 0..64_u32 {
            let turn = f64::from(step.div_ceil(2)) * if step % 2 == 1 { 1.0 } else { -1.0 };
            let offset = turn * options.edge_edge;
            if offset.abs() > size * SPREAD {
                break;
            }
            let lat = mid + offset;
            if outline::outline(inner, side, lat).is_none()
                || outline::outline(outer, side, lat).is_none()
            {
                continue;
            }
            let (from, to) = match side {
                Side::Right => (Point::new(a.right(), lat), Point::new(b.right(), lat)),
                Side::Left => (Point::new(a.x, lat), Point::new(b.x, lat)),
                Side::Bottom => (Point::new(lat, a.bottom()), Point::new(lat, b.bottom())),
                Side::Top => (Point::new(lat, a.y), Point::new(lat, b.y)),
            };
            let mut cost = penalty(diagram, (outer, inner), (from, to), others, options);
            if side == Side::Top {
                cost += 100.0;
            }
            if length < MIN_LENGTH {
                cost += 200.0;
            }
            let better = best
                .as_ref()
                .is_none_or(|(c, l, ..)| cost < c - 0.01 || (cost < c + 0.01 && length < l - 0.01));
            if better {
                best = Some((cost, length, from, to));
            }
        }
    }
    best.map(|(_, _, at_outer, at_inner)| {
        if rel.from == outer.id {
            [at_outer, at_inner]
        } else {
            [at_inner, at_outer]
        }
    })
}

/// The line drawn when there are no waypoints: it keeps clear of the earlier
/// relationships between the same two elements.
pub(super) fn default_route(
    diagram: &Diagram,
    rel: &Relationship,
    ends: (&Element, &Element),
) -> Option<Vec<Point>> {
    let options = LayoutOptions::default();
    let mut drawn: Vec<Vec<Point>> = Vec::new();
    for other in &diagram.relationships {
        if other.id == rel.id {
            break;
        }
        let same = (other.from == rel.from && other.to == rel.to)
            || (other.from == rel.to && other.to == rel.from);
        if same {
            if let Some(points) = route(diagram, other, ends, &drawn, &options) {
                drawn.push(points.to_vec());
            }
        }
    }
    route(diagram, rel, ends, &drawn, &options).map(|points| points.to_vec())
}
