//! Ports: where routes leave and enter an element.
//!
//! A plain rectangle offers the centre and the thirds of every side; other
//! shapes offer the midpoint of each side. Which port a route takes is decided
//! by the search (cheapest wins, a port already in use costs extra); the final
//! slot of the endpoints that share a side is decided by `distribute`.

use super::super::outline;
use super::*;

pub(super) use crate::model::Side;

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

/// Midpoint port of a side, level with the figure the element draws.
fn side_point(element: &Element, side: Side) -> Point {
    let rect = actor_figure(element).unwrap_or_else(|| Rect::of(element));
    let center = outline::port_center(element);
    match side {
        Side::Left => Point::new(rect.x, center.y),
        Side::Right => Point::new(rect.right(), center.y),
        Side::Top => Point::new(center.x, rect.y),
        Side::Bottom => Point::new(center.x, rect.bottom()),
    }
}

/// The side a port leaves along (its outward direction).
pub(super) fn dir_side(dir: usize) -> Side {
    match dir {
        DIR_LEFT => Side::Left,
        DIR_RIGHT => Side::Right,
        DIR_UP => Side::Top,
        _ => Side::Bottom,
    }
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

use super::book::near_routes;
use super::scene::Scene;
use super::search::simplify;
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
            let (p0, p1) = if last {
                (points[n - 1], points[n - 2])
            } else {
                (points[0], points[1])
            };
            let side = side_of(p0, p1);
            let lateral_sides = matches!(side, Side::Left | Side::Right);
            if !scene.plain[element] && !(scene.figures[element].is_some() && lateral_sides) {
                continue;
            }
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
    let base_gap = min_gap(options);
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
        let rect = scene.figures[element]
            .filter(|_| !scene.plain[element])
            .unwrap_or(scene.rects[element]);
        let (min, max) = match side {
            Side::Left | Side::Right => (rect.y, rect.bottom()),
            Side::Top | Side::Bottom => (rect.x, rect.right()),
        };
        let inset = ((max - min) * 0.2).min(10.0);
        let (mut lo, mut hi) = (min + inset, max - inset);
        let count = ends.len();
        // Curved and notched shapes keep their ports on the central part of
        // the side, as long as the ports fit there.
        if let Some((a, b)) = scene.span(element, side) {
            if b - a >= count as f64 * base_gap {
                (lo, hi) = (lo.max(a), hi.min(b));
            }
        }
        let step = (hi - lo) / count as f64;
        // Neighbouring ports carry their labels and multiplicities between
        // them: they are spaced for the tallest text when the side is long
        // enough, otherwise for the plain margin.
        let text_gap = ends
            .iter()
            .map(|e| {
                let lane = scene.text_gap.get(e.rel).copied().unwrap_or(0.0);
                // Beside a vertical end a multiplicity takes its width.
                let beside = match side {
                    Side::Top | Side::Bottom => {
                        let room = scene.text_beside.get(e.rel).copied().unwrap_or_default();
                        room[usize::from(e.last)]
                    }
                    Side::Left | Side::Right => 0.0,
                };
                lane.max(beside)
            })
            .fold(0.0_f64, f64::max);
        let gap = if step >= text_gap {
            base_gap.max(text_gap)
        } else {
            base_gap
        };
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
        let moving = |other: usize| targets.iter().any(|(t, _)| ends[*t].rel == other);
        let mut trial: Vec<(usize, Vec<Point>)> = Vec::new();
        let mut valid = true;
        for (index, slot) in &targets {
            match shifted(
                scene,
                book_ends,
                polys,
                &ends[*index],
                side,
                *slot,
                &moving,
                options,
            ) {
                Some(points) => trial.push((ends[*index].rel, points)),
                None => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid {
            continue;
        }
        for (rel, points) in trial {
            polys[rel] = Some(points);
        }
    }
    // Ends that still share a line (no room for new slots, or the slots were
    // blocked) are moved apart one at a time.
    for ((element, side_code), ends) in collect(scene, book_ends, polys, movable) {
        let side = side_from_u8(side_code);
        let colliding = ends.iter().enumerate().any(|(i, a)| {
            ends.iter()
                .skip(i + 1)
                .any(|b| (a.lat - b.lat).abs() < base_gap)
        });
        if !colliding || ends.iter().all(|e| e.pinned) {
            continue;
        }
        let rect = scene.figures[element]
            .filter(|_| !scene.plain[element])
            .unwrap_or(scene.rects[element]);
        let mut span = match side {
            Side::Left | Side::Right => (rect.y, rect.bottom()),
            Side::Top | Side::Bottom => (rect.x, rect.right()),
        };
        if let Some((a, b)) = scene.span(element, side) {
            if b - a >= (ends.len() - 1) as f64 * base_gap + 4.0 {
                span = (a, b);
            }
        }
        split_collisions(
            scene, book_ends, polys, &ends, side, span, base_gap, options,
        );
    }
}

/// The route of `end` with its port moved to `slot` along the side, or `None`
/// when the move shortens a leg too much, hits an obstacle or another route.
#[allow(clippy::too_many_arguments)]
fn shifted(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &Polys,
    end: &End,
    side: Side,
    slot: f64,
    moving: &dyn Fn(usize) -> bool,
    options: &LayoutOptions,
) -> Option<Vec<Point>> {
    let mut points = polys[end.rel].clone().unwrap_or_default();
    let n = points.len();
    let (a, b, c) = if end.last {
        (n - 1, n - 2, n - 3)
    } else {
        (0, 1, 2)
    };
    let before = lateral(side, points[c]) - lateral(side, points[b]);
    set_lateral(side, &mut points[a], slot);
    set_lateral(side, &mut points[b], slot);
    let after = lateral(side, points[c]) - lateral(side, points[b]);
    // The leg after the stub shrinks. When it is the stub of the other
    // end it keeps the full stub length.
    let other_end = c == 0 || c + 1 == n;
    let least = if other_end { options.node_edge } else { 8.0 };
    if after.abs() < least || before * after <= 0.0 {
        return None;
    }
    let (from, to) = book_ends[end.rel]?;
    let excluded = scene.excluded_for(&[from, to], true);
    let zones = scene.end_zones(from, to);
    let (first, stop) = (a.min(b).min(c), a.max(b).max(c));
    let hit = (first..stop).any(|i| {
        let (p, q) = (points[i], points[i + 1]);
        scene.blocked(&excluded, p, q)
            || (i != 0 && i + 2 != points.len() && Scene::in_zones(&zones, p, q))
            || scene.runs_along_border(p, q)
            || near_routes(scene, book_ends, polys, moving, end.rel, p, q)
    });
    (!hit).then_some(points)
}

/// Last resort when the ends of a side cannot all take new slots at once:
/// every movable end that sits within the gap of another is moved alone, to
/// the nearest slot that keeps a full gap from the ends beside it.
#[allow(clippy::too_many_arguments)]
fn split_collisions(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    ends: &[End],
    side: Side,
    (min, max): (f64, f64),
    gap: f64,
    options: &LayoutOptions,
) {
    let mut lats: Vec<f64> = ends.iter().map(|e| e.lat).collect();
    for index in 0..ends.len() {
        let end = &ends[index];
        let clashes = |lats: &[f64], lat: f64, skip: usize| {
            lats.iter()
                .enumerate()
                .any(|(k, other)| k != skip && (other - lat).abs() < gap - 0.01)
        };
        if end.pinned || !clashes(&lats, lats[index], index) {
            continue;
        }
        for step in 1..=((max - min) / (gap / 2.0)) as usize {
            let offset = step as f64 * gap / 2.0;
            let mut done = false;
            for candidate in [end.lat + offset, end.lat - offset] {
                if candidate < min + 2.0
                    || candidate > max - 2.0
                    || clashes(&lats, candidate, index)
                {
                    continue;
                }
                let only = |other: usize| other == end.rel;
                if let Some(points) = shifted(
                    scene, book_ends, polys, end, side, candidate, &only, options,
                ) {
                    polys[end.rel] = Some(points);
                    lats[index] = candidate;
                    done = true;
                    break;
                }
            }
            if done {
                break;
            }
        }
    }
}

/// One route end on a side of a small figure.
struct FigureEnd {
    /// Order along the side, from the way the route turns.
    key: f64,
    rel: usize,
    /// True for the last point of the polyline.
    last: bool,
    lat: f64,
}

/// Gap kept between an end and the edge of a small figure.
const FIGURE_INSET: f64 = 3.0;

/// Fans out the ends that share a side of a small figure (port, interface,
/// round node, actor) without room for the usual spacing: they take evenly
/// spaced points inside the figure, in the order their routes turn, so that
/// every end touches it and no two run along one line. The routes part to the
/// full spacing after their stubs. The checker allows the closer spacing within
/// `node_edge` of a shared element.
pub(super) fn fan_out(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    movable: &[bool],
    options: &LayoutOptions,
) {
    let mut groups: BTreeMap<(usize, u8), Vec<FigureEnd>> = BTreeMap::new();
    for (rel, poly) in polys.iter().enumerate() {
        let (Some(points), Some((from, to))) = (poly, book_ends[rel]) else {
            continue;
        };
        let n = points.len();
        if n < 2 || from == to {
            continue;
        }
        for (last, element) in [(false, from), (true, to)] {
            if scene.small[element].is_none() {
                continue;
            }
            let at = |i: usize| points[if last { n - 1 - i } else { i }];
            let side = side_of(at(0), at(1));
            // Routes turning toward lower coordinates come first, straight
            // ones in the middle, short stubs outermost.
            let turn = (2..n)
                .map(|i| lateral(side, at(i)) - lateral(side, at(1)))
                .find(|t| t.abs() > 0.01);
            let key = turn.map_or(0.0, |t| t.signum() * (1e6 - segment_length(at(0), at(1))));
            groups
                .entry((element, side as u8))
                .or_default()
                .push(FigureEnd {
                    key,
                    rel,
                    last,
                    lat: lateral(side, at(0)),
                });
        }
    }
    for ((element, side_code), mut ends) in groups {
        let Some(rect) = scene.small[element] else {
            continue;
        };
        if ends.len() < 2 {
            continue;
        }
        let side = side_from_u8(side_code);
        let (lo, len) = match side {
            Side::Left | Side::Right => (rect.y, rect.h),
            Side::Top | Side::Bottom => (rect.x, rect.w),
        };
        let gap = ((len - 2.0 * FIGURE_INSET) / (ends.len() - 1) as f64).min(min_gap(options));
        let mut lats: Vec<f64> = ends.iter().map(|end| end.lat).collect();
        lats.sort_by(f64::total_cmp);
        if lats.windows(2).all(|w| w[1] - w[0] >= gap - 0.5) {
            continue;
        }
        ends.sort_by(|a, b| {
            (a.key.total_cmp(&b.key))
                .then(a.rel.cmp(&b.rel))
                .then(a.last.cmp(&b.last))
        });
        let first = lo + len / 2.0 - gap * (ends.len() - 1) as f64 / 2.0;
        for (k, FigureEnd { rel, last, .. }) in ends.into_iter().enumerate() {
            if !movable[rel] {
                continue;
            }
            let slot = first + k as f64 * gap;
            if let Some(points) = fanned(scene, book_ends, polys, rel, last, side, slot, options) {
                polys[rel] = Some(points);
            }
        }
    }
}

/// The route of `rel` with one end moved to `slot` along the side: the stub
/// moves with it. A straight route moves whole when its other side allows.
#[allow(clippy::too_many_arguments)]
fn fanned(
    scene: &Scene,
    book_ends: &[Option<(usize, usize)>],
    polys: &Polys,
    rel: usize,
    last: bool,
    side: Side,
    slot: f64,
    options: &LayoutOptions,
) -> Option<Vec<Point>> {
    // Without collinear points the first segment is the whole stub.
    let mut points = simplify(polys[rel].clone()?);
    let (from, to) = book_ends[rel]?;
    if last {
        points.reverse();
    }
    let lat = lateral(side, points[0]);
    let straight = points
        .iter()
        .all(|p| (lateral(side, *p) - lat).abs() < 0.01);
    if straight {
        let other = if last { from } else { to };
        let rect = scene.small[other].unwrap_or(scene.rects[other]);
        let (lo, hi) = match side {
            Side::Left | Side::Right => (rect.y, rect.bottom()),
            Side::Top | Side::Bottom => (rect.x, rect.right()),
        };
        if slot < lo + FIGURE_INSET || slot > hi - FIGURE_INSET {
            return None;
        }
        for point in &mut points {
            set_lateral(side, point, slot);
        }
    } else {
        if points.len() < 3 {
            return None;
        }
        let before = lateral(side, points[2]) - lat;
        set_lateral(side, &mut points[0], slot);
        set_lateral(side, &mut points[1], slot);
        let after = lateral(side, points[2]) - slot;
        if before * after < 0.0 {
            return None;
        }
        // A small step left just behind the stub is absorbed by moving the
        // run before it too.
        if points.len() >= 5 && after.abs() < options.edge_edge {
            set_lateral(side, &mut points[2], slot);
            set_lateral(side, &mut points[3], slot);
            points = simplify(points);
        } else if after == 0.0 {
            return None;
        }
    }
    let excluded = scene.excluded_for(&[from, to], true);
    if points
        .windows(2)
        .any(|w| scene.blocked(&excluded, w[0], w[1]))
    {
        return None;
    }
    if last {
        points.reverse();
    }
    Some(points)
}
