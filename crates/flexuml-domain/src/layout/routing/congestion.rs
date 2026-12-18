//! Shared resources of the negotiated-congestion routing: where two routes
//! compete (a crossing, a run too close together) and the history of those
//! places.
//!
//! A resource is a cell of the plane. Every conflict found adds to the
//! history of the cells around it, and the search charges a move for the
//! history of the cells it passes through, so routes learn to stay out of
//! places that stayed contested.

use super::index::FastMap;
use super::scene::Scene;
use super::*;
use ports::Polys;

/// Edge length of a resource cell.
const CELL: f64 = 40.0;
/// Reach around a conflict point that is charged too (it may sit on a cell
/// border while the moves that avoid it run a lane away).
const BLUR: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Crossing,
    /// Overlap or a run closer than the edge margin.
    Close,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Conflict {
    pub a: usize,
    pub b: usize,
    pub at: Point,
    pub kind: Kind,
}

/// Accumulated cost of contested cells.
#[derive(Default)]
pub(super) struct History {
    cells: FastMap<(i64, i64), f64>,
}

fn cell_of(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

impl History {
    /// Charges `amount` to the cells around every conflict.
    pub fn add(&mut self, conflicts: &[Conflict], amount: f64) {
        for c in conflicts {
            let mut seen: Vec<(i64, i64)> = Vec::new();
            for (dx, dy) in [
                (0.0, 0.0),
                (-BLUR, 0.0),
                (BLUR, 0.0),
                (0.0, -BLUR),
                (0.0, BLUR),
            ] {
                let key = (cell_of(c.at.x + dx), cell_of(c.at.y + dy));
                if !seen.contains(&key) {
                    seen.push(key);
                    *self.cells.entry(key).or_insert(0.0) += amount;
                }
            }
        }
    }

    /// History of the cells a move `a`-`b` passes through.
    pub fn along(&self, a: Point, b: Point) -> f64 {
        let (lo_x, hi_x) = (cell_of(a.x.min(b.x)), cell_of(a.x.max(b.x)));
        let (lo_y, hi_y) = (cell_of(a.y.min(b.y)), cell_of(a.y.max(b.y)));
        if (hi_x - lo_x + 1) * (hi_y - lo_y + 1) > 512 {
            return 0.0;
        }
        let mut total = 0.0;
        for x in lo_x..=hi_x {
            for y in lo_y..=hi_y {
                total += self.cells.get(&(x, y)).copied().unwrap_or(0.0);
            }
        }
        total
    }
}

fn cross_point(a1: Point, a2: Point, b1: Point) -> Point {
    // Orthogonal segments: the crossing takes x from the vertical one and y
    // from the horizontal one.
    if (a1.y - a2.y).abs() < 0.05 {
        Point::new(b1.x, a1.y)
    } else {
        Point::new(a1.x, b1.y)
    }
}

/// Every pair of routes that cross or run too close, with the place. Pairs
/// where neither route is movable are left out.
pub(super) fn find(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &Polys,
    movable: &[bool],
    options: &LayoutOptions,
) -> Vec<Conflict> {
    let mut out = Vec::new();
    for a in 0..polys.len() {
        let Some(mine) = &polys[a] else { continue };
        for b in (a + 1)..polys.len() {
            let Some(theirs) = &polys[b] else { continue };
            if !(movable[a] || movable[b]) {
                continue;
            }
            let mated = scene.mates.is(a, b);
            let mut zones = Vec::new();
            if let (Some(p), Some(q)) = (ends[a], ends[b]) {
                for e in [p.0, p.1] {
                    if (e == q.0 || e == q.1) && zones.len() < 2 {
                        zones.push(scene.rects[e].inflate(scene.node_edge));
                    }
                }
            }
            let (sa, sb) = (
                trimmed_segments(mine, &zones),
                trimmed_segments(theirs, &zones),
            );
            let mut found = count_crossings(&sa, &sb);
            for (a1, a2) in &sa {
                for (b1, b2) in &sb {
                    if segments_cross(*a1, *a2, *b1, *b2) {
                        let at = cross_point(*a1, *a2, *b1);
                        out.push(Conflict {
                            a,
                            b,
                            at,
                            kind: Kind::Crossing,
                        });
                        found = found.saturating_sub(1);
                    } else if !mated
                        && parallel_segment_violation(*a1, *a2, *b1, *b2, options.edge_edge, 4.0)
                            .is_some()
                    {
                        let at = Point::new((b1.x + b2.x) / 2.0, (b1.y + b2.y) / 2.0);
                        out.push(Conflict {
                            a,
                            b,
                            at,
                            kind: Kind::Close,
                        });
                    }
                }
            }
            // Vertex crossings have no segment pair; place them at the middle.
            for _ in 0..found {
                let at = mine[mine.len() / 2];
                out.push(Conflict {
                    a,
                    b,
                    at,
                    kind: Kind::Crossing,
                });
            }
        }
    }
    out
}

/// Weighted size of a set of conflicts: closeness counts more than a crossing.
pub(super) fn penalty(conflicts: &[Conflict]) -> f64 {
    conflicts
        .iter()
        .map(|c| match c.kind {
            Kind::Crossing => 100.0,
            Kind::Close => 1000.0,
        })
        .sum()
}
