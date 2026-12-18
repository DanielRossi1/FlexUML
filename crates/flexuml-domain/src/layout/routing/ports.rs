//! Ports: where routes leave and enter an element.
//!
//! A plain rectangle offers the centre and the thirds of every side; other
//! shapes offer the midpoint of each side. Which port a route takes is decided
//! by the search (cheapest wins, a port already in use costs extra); the final
//! slot of the endpoints that share a side is decided by `distribute`.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

pub(super) const DIR_RIGHT: usize = 0;
pub(super) const DIR_DOWN: usize = 1;
pub(super) const DIR_LEFT: usize = 2;
pub(super) const DIR_UP: usize = 3;

/// Fractions of a side offered as candidate ports, centre first.
const PORT_FRACTIONS: [f64; 3] = [0.5, 1.0 / 3.0, 2.0 / 3.0];

pub(super) fn outward_dir(side: Side) -> usize {
    match side {
        Side::Left => DIR_LEFT,
        Side::Right => DIR_RIGHT,
        Side::Top => DIR_UP,
        Side::Bottom => DIR_DOWN,
    }
}

fn side_point(element: &Element, side: Side) -> Point {
    let rect = Rect::of(element);
    let center = rect.center();
    let (anchor_y, anchor_x) = if element.kind.as_str() == "actor" {
        let box_h = rect.h.min(72.0);
        (rect.y + 12.0 + box_h / 2.0, center.x)
    } else {
        (center.y, center.x)
    };
    let far_x = rect.w.max(100.0) * 10.0 + 1000.0;
    let far_y = rect.h.max(100.0) * 10.0 + 1000.0;
    let toward = match side {
        Side::Left => Point::new(anchor_x - far_x, anchor_y),
        Side::Right => Point::new(anchor_x + far_x, anchor_y),
        Side::Top => Point::new(anchor_x, anchor_y - far_y),
        Side::Bottom => Point::new(anchor_x, anchor_y + far_y),
    };
    anchor_point(element, toward)
}

/// Candidate ports of an element as (outward direction, point).
pub(super) fn element_ports(element: &Element) -> Vec<(usize, Point)> {
    if !is_plain_rect(element) {
        return SIDES
            .iter()
            .map(|side| (outward_dir(*side), side_point(element, *side)))
            .collect();
    }
    let rect = Rect::of(element);
    let mut ports = Vec::with_capacity(SIDES.len() * PORT_FRACTIONS.len());
    for side in SIDES {
        for fraction in PORT_FRACTIONS {
            let point = match side {
                Side::Left => Point::new(rect.x, rect.y + rect.h * fraction),
                Side::Right => Point::new(rect.right(), rect.y + rect.h * fraction),
                Side::Top => Point::new(rect.x + rect.w * fraction, rect.y),
                Side::Bottom => Point::new(rect.x + rect.w * fraction, rect.bottom()),
            };
            ports.push((outward_dir(side), point));
        }
    }
    ports
}

use super::scene::Scene;
use std::collections::BTreeMap;

/// Polylines of every relationship (anchors included).
pub(super) type Polys = Vec<Option<Vec<Point>>>;

/// Smallest distance between neighbouring ports on one side.
fn min_gap(options: &LayoutOptions) -> f64 {
    options.edge_edge + 1.0
}

/// One route end on a side of an element.
struct End {
    rel: usize,
    /// True for the last point of the polyline.
    last: bool,
    /// Straight routes and routes outside the batch keep their port.
    pinned: bool,
    /// Position along the side.
    lat: f64,
    /// Order that avoids crossings near the node: routes that turn toward
    /// lower coordinates come first, short stubs nearest the middle.
    key: f64,
}

fn side_of(from: Point, to: Point) -> Side {
    if (from.y - to.y).abs() < 0.01 {
        if to.x > from.x {
            Side::Right
        } else {
            Side::Left
        }
    } else if to.y > from.y {
        Side::Bottom
    } else {
        Side::Top
    }
}

fn lateral(side: Side, p: Point) -> f64 {
    match side {
        Side::Left | Side::Right => p.y,
        Side::Top | Side::Bottom => p.x,
    }
}

fn set_lateral(side: Side, p: &mut Point, value: f64) {
    match side {
        Side::Left | Side::Right => p.y = value,
        Side::Top | Side::Bottom => p.x = value,
    }
}

/// Ends of all routes on every side of every plain rectangle.
fn collect(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &Polys,
    movable: &[bool],
) -> BTreeMap<(usize, u8), Vec<End>> {
    let mut groups: BTreeMap<(usize, u8), Vec<End>> = BTreeMap::new();
    for (rel, poly) in polys.iter().enumerate() {
        let (Some(points), Some((from, to))) = (poly, book_ends[rel]) else {
            continue;
        };
        let n = points.len();
        if n < 2 || from == to {
            continue;
        }
        for last in [false, true] {
            let element = if last { to } else { from };
            if !scene.plain[element] {
                continue;
            }
            let (p0, p1) = if last {
                (points[n - 1], points[n - 2])
            } else {
                (points[0], points[1])
            };
            let side = side_of(p0, p1);
            let lat = lateral(side, p0);
            let mut key = 0.0;
            if n >= 3 {
                let p2 = if last { points[n - 3] } else { points[2] };
                let turn = lateral(side, p2) - lateral(side, p1);
                let stub = segment_length(p0, p1);
                key = if turn < -0.01 {
                    -(1e6 - stub)
                } else if turn > 0.01 {
                    1e6 - stub
                } else {
                    0.0
                };
            }
            groups.entry((element, side as u8)).or_default().push(End {
                rel,
                last,
                pinned: n < 3 || !movable[rel],
                lat,
                key,
            });
        }
    }
    groups
}

fn side_from_u8(value: u8) -> Side {
    SIDES
        .into_iter()
        .find(|side| *side as u8 == value)
        .unwrap_or(Side::Left)
}

/// Spreads the route ends that share a side of an element over distinct
/// slots, ordered by the direction their route turns, so that they neither
/// overlap nor cross near the node. Only ends that already collide or are
/// in the wrong order are moved.
pub(super) fn distribute(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    movable: &[bool],
    options: &LayoutOptions,
) {
    let gap = min_gap(options);
    let keys: Vec<(usize, u8)> = collect(scene, book_ends, polys, movable)
        .into_iter()
        .filter(|(_, ends)| ends.len() >= 2 && ends.iter().any(|e| !e.pinned))
        .map(|(key, _)| key)
        .collect();
    for (element, side_code) in keys {
        let side = side_from_u8(side_code);
        let mut groups = collect(scene, book_ends, polys, movable);
        let Some(ends) = groups.remove(&(element, side_code)) else {
            continue;
        };
        let rect = scene.rects[element];
        let (min, max) = match side {
            Side::Left | Side::Right => (rect.y, rect.bottom()),
            Side::Top | Side::Bottom => (rect.x, rect.right()),
        };
        let inset = ((max - min) * 0.2).min(10.0);
        let (lo, hi) = (min + inset, max - inset);
        let count = ends.len();
        let step = (hi - lo) / count as f64;
        if step < gap {
            continue;
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|a, b| {
            let (x, y) = (&ends[*a], &ends[*b]);
            x.lat.total_cmp(&y.lat)
        });
        let colliding = order
            .windows(2)
            .any(|w| ends[w[1]].lat - ends[w[0]].lat < gap);
        let mut by_key: Vec<usize> = (0..count).filter(|i| !ends[*i].pinned).collect();
        by_key.sort_by(|a, b| {
            let (x, y) = (&ends[*a], &ends[*b]);
            x.key
                .total_cmp(&y.key)
                .then(x.rel.cmp(&y.rel))
                .then(x.last.cmp(&y.last))
        });
        let mut by_lat = by_key.clone();
        by_lat.sort_by(|a, b| ends[*a].lat.total_cmp(&ends[*b].lat));
        let inverted = by_key
            .windows(2)
            .any(|w| ends[w[0]].key < ends[w[1]].key && ends[w[0]].lat > ends[w[1]].lat + 0.5);
        if !colliding && !inverted {
            continue;
        }
        let mut slots: Vec<f64> = (0..count).map(|k| lo + (k as f64 + 0.5) * step).collect();
        for end in ends.iter().filter(|e| e.pinned) {
            let nearest = (0..slots.len())
                .min_by(|a, b| {
                    (slots[*a] - end.lat)
                        .abs()
                        .total_cmp(&(slots[*b] - end.lat).abs())
                })
                .unwrap_or(0);
            slots.remove(nearest);
        }
        let mut targets: Vec<(usize, f64)> = Vec::new();
        for (end, slot) in by_key.iter().zip(slots.iter()) {
            targets.push((*end, *slot));
        }
        let mut finals: Vec<f64> = ends.iter().filter(|e| e.pinned).map(|e| e.lat).collect();
        finals.extend(targets.iter().map(|(_, slot)| *slot));
        finals.sort_by(|a, b| a.total_cmp(b));
        if finals.windows(2).any(|w| w[1] - w[0] < gap - 0.01) {
            continue;
        }
        let mut trial: Vec<(usize, Vec<Point>)> = Vec::new();
        let mut valid = true;
        for (index, slot) in &targets {
            let end = &ends[*index];
            let mut points = polys[end.rel].clone().unwrap_or_default();
            let n = points.len();
            let (a, b, c) = if end.last {
                (n - 1, n - 2, n - 3)
            } else {
                (0, 1, 2)
            };
            let before = lateral(side, points[c]) - lateral(side, points[b]);
            set_lateral(side, &mut points[a], *slot);
            set_lateral(side, &mut points[b], *slot);
            let after = lateral(side, points[c]) - lateral(side, points[b]);
            if after.abs() < 8.0 || before * after <= 0.0 {
                valid = false;
                break;
            }
            let Some((from, to)) = book_ends[end.rel] else {
                valid = false;
                break;
            };
            let excluded = scene.excluded_for(&[from, to], true);
            let (first, stop) = (a.min(b).min(c), a.max(b).max(c));
            let hit = (first..stop).any(|i| scene.blocked(&excluded, points[i], points[i + 1]));
            if hit {
                valid = false;
                break;
            }
            trial.push((end.rel, points));
        }
        if !valid {
            continue;
        }
        for (rel, points) in trial {
            polys[rel] = Some(points);
        }
    }
}
