//! Self-loops: routed last, as a loop on a free side or corner of the
//! element, against the final routes of everything else.
//!
//! A loop leaves and enters the element at two distinct ports (at least a
//! node-edge stub each), keeps the edge-edge margin from every other route
//! and from their ports, stays out of obstacles and does not run along a
//! container border. Candidates are scored by their length plus a price for
//! each rule they break, so a crowded element still gets the least bad loop.

use super::ports::{element_ports, DIR_DOWN, DIR_LEFT, DIR_RIGHT, DIR_UP};
use super::scene::Scene;
use super::*;
use crate::model::Side;

/// Distance of a port from the corners of its side.
const PORT_MARGIN: f64 = 12.0;
/// Step between the candidate port positions along a side.
const STEP: f64 = 8.0;
/// Most candidate positions along one side, so the cost of a loop does not
/// depend on the size of the element (larger ranges use a wider step).
const MAX_SAMPLES: usize = 16;
const BLOCKED: f64 = 10_000.0;
const BORDER: f64 = 3_000.0;
const CLOSE: f64 = 1_000.0;
const CROSSING: f64 = 400.0;
const OUTSIDE: f64 = 500.0;

/// True when the segment `c`-`d` runs parallel to `a`-`b` closer than `reach`
/// over more than two units.
fn alongside(a: Point, b: Point, c: Point, d: Point, reach: f64) -> bool {
    let horiz = (a.y - b.y).abs() < 0.05;
    if horiz {
        (c.y - d.y).abs() < 0.05
            && (c.y - a.y).abs() < reach
            && c.x.max(d.x).min(a.x.max(b.x)) - c.x.min(d.x).max(a.x.min(b.x)) > 2.0
    } else {
        (c.x - d.x).abs() < 0.05
            && (c.x - a.x).abs() < reach
            && c.y.max(d.y).min(a.y.max(b.y)) - c.y.min(d.y).max(a.y.min(b.y)) > 2.0
    }
}

/// True when the two orthogonal segments properly cross.
fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (ah, ch) = ((a.y - b.y).abs() < 0.05, (c.y - d.y).abs() < 0.05);
    if ah == ch {
        return false;
    }
    let (h0, h1, v0, v1) = if ah { (a, b, c, d) } else { (c, d, a, b) };
    let (x, y) = (v0.x, h0.y);
    x > h0.x.min(h1.x) + 0.5
        && x < h0.x.max(h1.x) - 0.5
        && y > v0.y.min(v1.y) + 0.5
        && y < v0.y.max(v1.y) - 0.5
}

fn length_of(points: &[Point]) -> f64 {
    points.windows(2).map(|w| segment_length(w[0], w[1])).sum()
}

struct Candidate {
    points: Vec<Point>,
    /// Preference added to the length (ordering of sides).
    bias: f64,
}

/// Candidate loops around element `slot`.
fn candidates(
    scene: &Scene,
    slot: usize,
    element: &Element,
    options: &LayoutOptions,
) -> Vec<Candidate> {
    let r = scene.rects[slot];
    let s = options.node_edge;
    let e = options.edge_edge;
    let outs = [s, s + e, s + 2.0 * e];
    let mut out = Vec::new();
    let sample = |lo: f64, hi: f64| -> Vec<f64> {
        let step = STEP.max((hi - lo) / (MAX_SAMPLES - 1) as f64);
        let mut v = Vec::new();
        let mut t = lo;
        while t <= hi + 1e-6 && v.len() < MAX_SAMPLES {
            v.push(t);
            t += step;
        }
        v
    };
    if scene.plain[slot] {
        // Both ends on one side: sides in the order right, top, left, bottom.
        let gaps = [e + 8.0, 2.0 * e + 8.0];
        for (order, (dir, horizontal_side)) in [
            (DIR_RIGHT, false),
            (DIR_UP, true),
            (DIR_LEFT, false),
            (DIR_DOWN, true),
        ]
        .into_iter()
        .enumerate()
        {
            let (len, origin) = if horizontal_side {
                (r.w, r.x)
            } else {
                (r.h, r.y)
            };
            for gap in gaps {
                if len < gap + 2.0 * PORT_MARGIN {
                    continue;
                }
                for t1 in sample(PORT_MARGIN, len - PORT_MARGIN - gap) {
                    for l in outs {
                        let (u1, u2) = (origin + t1, origin + t1 + gap);
                        let pts = match dir {
                            DIR_RIGHT => vec![
                                Point::new(r.right(), u1),
                                Point::new(r.right() + l, u1),
                                Point::new(r.right() + l, u2),
                                Point::new(r.right(), u2),
                            ],
                            DIR_LEFT => vec![
                                Point::new(r.x, u1),
                                Point::new(r.x - l, u1),
                                Point::new(r.x - l, u2),
                                Point::new(r.x, u2),
                            ],
                            DIR_UP => vec![
                                Point::new(u1, r.y),
                                Point::new(u1, r.y - l),
                                Point::new(u2, r.y - l),
                                Point::new(u2, r.y),
                            ],
                            _ => vec![
                                Point::new(u1, r.bottom()),
                                Point::new(u1, r.bottom() + l),
                                Point::new(u2, r.bottom() + l),
                                Point::new(u2, r.bottom()),
                            ],
                        };
                        out.push(Candidate {
                            points: pts,
                            bias: order as f64 * 0.5,
                        });
                    }
                }
            }
        }
    }
    // One port on a vertical side, one on a horizontal side, around a corner.
    let mids: Vec<(usize, Point)> = element_ports(element);
    for (order, (sx, sy)) in [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let cx = if sx > 0.0 { r.right() } else { r.x };
        let cy = if sy > 0.0 { r.bottom() } else { r.y };
        let (v_dir, h_dir) = (
            if sx > 0.0 { DIR_RIGHT } else { DIR_LEFT },
            if sy > 0.0 { DIR_DOWN } else { DIR_UP },
        );
        let (das, dbs): (Vec<f64>, Vec<f64>) = if scene.plain[slot] {
            (
                sample(PORT_MARGIN, (r.h / 2.0).max(PORT_MARGIN)),
                sample(PORT_MARGIN, (r.w / 2.0).max(PORT_MARGIN)),
            )
        } else {
            let v = mids.iter().find(|(d, _)| *d == v_dir).map(|(_, p)| *p);
            let h = mids.iter().find(|(d, _)| *d == h_dir).map(|(_, p)| *p);
            match (v, h) {
                (Some(v), Some(h)) => (vec![(cy - v.y).abs()], vec![(cx - h.x).abs()]),
                _ => continue,
            }
        };
        for da in &das {
            for db in &dbs {
                for la in outs {
                    for lb in outs {
                        let y1 = cy - sy * da;
                        let x1 = cx - sx * db;
                        out.push(Candidate {
                            points: vec![
                                Point::new(cx, y1),
                                Point::new(cx + sx * la, y1),
                                Point::new(cx + sx * la, cy + sy * lb),
                                Point::new(x1, cy + sy * lb),
                                Point::new(x1, cy),
                            ],
                            bias: 2.0 + order as f64 * 0.5,
                        });
                    }
                }
            }
        }
    }
    out
}

/// The side a loop port lies on, told by where its first leg heads.
fn side_of(port: Point, next: Point) -> Side {
    if (port.y - next.y).abs() < 0.05 {
        if next.x > port.x {
            Side::Right
        } else {
            Side::Left
        }
    } else if next.y > port.y {
        Side::Bottom
    } else {
        Side::Top
    }
}

/// Loops from one side to the opposite one, around either end of the element.
fn around(rect: Rect, from: Side, options: &LayoutOptions) -> Vec<Candidate> {
    let out = options.node_edge;
    let (l, r) = (rect.x, rect.right());
    let (t, b) = (rect.y, rect.bottom());
    let mut found = Vec::new();
    for share in [0.25, 0.5, 0.75] {
        let (x, y) = (l + rect.w * share, t + rect.h * share);
        for far in [false, true] {
            let points = match from {
                Side::Left | Side::Right => {
                    let across = if far { b + out } else { t - out };
                    let (near, other) = (l - out, r + out);
                    let mut points = vec![
                        Point::new(l, y),
                        Point::new(near, y),
                        Point::new(near, across),
                        Point::new(other, across),
                        Point::new(other, y),
                        Point::new(r, y),
                    ];
                    if from == Side::Right {
                        points.reverse();
                    }
                    points
                }
                Side::Top | Side::Bottom => {
                    let across = if far { r + out } else { l - out };
                    let (near, other) = (t - out, b + out);
                    let mut points = vec![
                        Point::new(x, t),
                        Point::new(x, near),
                        Point::new(across, near),
                        Point::new(across, other),
                        Point::new(x, other),
                        Point::new(x, b),
                    ];
                    if from == Side::Bottom {
                        points.reverse();
                    }
                    points
                }
            };
            found.push(Candidate { points, bias: 4.0 });
        }
    }
    found
}

/// Keeps the loops that leave and arrive on the pinned sides. When none does,
/// they all stay and the checker reports the side that was not honoured.
fn honour_sides(
    rect: Rect,
    rel: &Relationship,
    mut all: Vec<Candidate>,
    options: &LayoutOptions,
    plain: bool,
) -> Vec<Candidate> {
    let (from, to) = (rel.source_side, rel.target_side);
    if from.is_none() && to.is_none() {
        return all;
    }
    // A loop can be drawn either way round.
    let reversed: Vec<Candidate> = all
        .iter()
        .map(|c| Candidate {
            points: c.points.iter().rev().copied().collect(),
            bias: c.bias,
        })
        .collect();
    all.extend(reversed);
    if let (Some(a), Some(b)) = (from, to) {
        let opposite = matches!(
            (a, b),
            (Side::Left, Side::Right)
                | (Side::Right, Side::Left)
                | (Side::Top, Side::Bottom)
                | (Side::Bottom, Side::Top)
        );
        // Figures have one port per side and take no loop around them.
        if opposite && plain {
            all.extend(around(rect, a, options));
        }
    }
    let fits = |c: &Candidate| {
        let p = &c.points;
        let n = p.len();
        from.is_none_or(|side| side_of(p[0], p[1]) == side)
            && to.is_none_or(|side| side_of(p[n - 1], p[n - 2]) == side)
    };
    if all.iter().any(fits) {
        all.retain(fits);
    }
    all
}

/// Price of a loop: its length plus a charge for every rule it breaks.
fn price(
    scene: &Scene,
    rel: usize,
    element: usize,
    polys: &Polys,
    options: &LayoutOptions,
    points: &[Point],
) -> f64 {
    let excluded = scene.excluded_for(&[element], true);
    let reach = options.edge_edge + 0.5;
    let mut cost = length_of(points);
    let parent = scene.parent[element].map(|p| scene.rects[p]);
    if let Some(p) = parent {
        for q in points {
            if q.x < p.x || q.x > p.right() || q.y < p.y || q.y > p.bottom() {
                cost += OUTSIDE;
            }
        }
    }
    let n = points.len();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if scene.blocked(&excluded, a, b) {
            cost += BLOCKED;
        }
        if scene.runs_along_border(a, b) {
            cost += BORDER;
        }
        for (other, poly) in polys.iter().enumerate() {
            let Some(route) = poly else { continue };
            if other == rel {
                continue;
            }
            for seg in route.windows(2) {
                if alongside(a, b, seg[0], seg[1], reach) {
                    cost += CLOSE;
                } else if crosses(a, b, seg[0], seg[1]) {
                    cost += CROSSING;
                }
            }
        }
    }
    // The two ports stay clear of the ports of the other routes.
    for port in [points[0], points[n - 1]] {
        for (other, poly) in polys.iter().enumerate() {
            let Some(route) = poly else { continue };
            if other == rel || route.len() < 2 {
                continue;
            }
            for end in [route[0], route[route.len() - 1]] {
                if segment_length(port, end) < options.edge_edge - 0.5 {
                    cost += CLOSE;
                }
            }
        }
    }
    cost
}

/// Routes the self-loops of `batch` and stores them in `polys`. Returns the
/// stored waypoints of each.
pub(super) fn route_loops(
    diagram: &Diagram,
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    batch: &[usize],
    options: &LayoutOptions,
) -> Vec<(usize, Vec<Point>)> {
    let mut slots: Vec<usize> = batch
        .iter()
        .copied()
        .filter(|slot| matches!(ends[*slot], Some((a, b)) if a == b))
        .collect();
    slots.sort_unstable();
    slots.dedup();
    let mut result = Vec::new();
    for slot in slots {
        let Some((element_slot, _)) = ends[slot] else {
            continue;
        };
        let Some(element) = diagram.elements.get(element_slot) else {
            continue;
        };
        let mut best: Option<(f64, Vec<Point>)> = None;
        let all = candidates(scene, element_slot, element, options);
        let rect = scene.rects[element_slot];
        for candidate in honour_sides(
            rect,
            &diagram.relationships[slot],
            all,
            options,
            scene.plain[element_slot],
        ) {
            let cost = price(scene, slot, element_slot, polys, options, &candidate.points)
                + candidate.bias;
            if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                best = Some((cost, candidate.points));
            }
        }
        if let Some((_, points)) = best {
            polys[slot] = Some(points.clone());
            result.push((slot, super::interior_waypoints(&points)));
        }
    }
    result
}
