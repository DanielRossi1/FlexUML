//! The routes placed so far, indexed for crossing and port-use queries.

use super::index::BoxIndex;
use super::scene::Scene;
use super::*;

/// Ports closer than this count as the same port.
const PORT_CLEARANCE: f64 = 13.0;

struct Seg {
    rel: usize,
    a: Point,
    b: Point,
    alive: bool,
}

pub(super) struct Book {
    /// Full polyline (anchors included) of every relationship, if routed.
    pub routes: Vec<Option<Vec<Point>>>,
    /// Element slots at the two ends of every relationship.
    pub ends: Vec<Option<(usize, usize)>>,
    segs: Vec<Seg>,
    rel_segs: Vec<Vec<usize>>,
    index: BoxIndex,
    /// Anchor points in use, per element slot.
    uses: Vec<Vec<(usize, Point)>>,
}

impl Book {
    pub fn new(diagram: &Diagram, scene: &Scene) -> Self {
        let ends = diagram
            .relationships
            .iter()
            .map(|rel| {
                let from = scene.slot_of.get(&rel.from)?;
                let to = scene.slot_of.get(&rel.to)?;
                Some((*from, *to))
            })
            .collect();
        Self {
            routes: vec![None; diagram.relationships.len()],
            ends,
            segs: Vec::new(),
            rel_segs: vec![Vec::new(); diagram.relationships.len()],
            index: BoxIndex::default(),
            uses: vec![Vec::new(); scene.len()],
        }
    }

    pub fn clear(&mut self, rel: usize) {
        for id in std::mem::take(&mut self.rel_segs[rel]) {
            self.segs[id].alive = false;
        }
        for list in &mut self.uses {
            list.retain(|(r, _)| *r != rel);
        }
        self.routes[rel] = None;
    }

    pub fn set(&mut self, rel: usize, points: Vec<Point>) {
        self.clear(rel);
        if points.len() < 2 {
            return;
        }
        for (a, b) in segments_of(&points) {
            let id = self.segs.len();
            self.segs.push(Seg {
                rel,
                a,
                b,
                alive: true,
            });
            self.rel_segs[rel].push(id);
            self.index
                .insert(id, a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        }
        if let Some((from, to)) = self.ends[rel] {
            self.uses[from].push((rel, points[0]));
            self.uses[to].push((rel, points[points.len() - 1]));
        }
        self.routes[rel] = Some(points);
    }

    /// Number of other routes that already leave or enter `element` at `point`.
    pub fn port_uses(&self, element: usize, rel: usize, point: Point) -> usize {
        self.uses[element]
            .iter()
            .filter(|(r, p)| *r != rel && segment_length(*p, point) < PORT_CLEARANCE)
            .count()
    }

    /// Grid lines that let a route run beside the other routes near `area`:
    /// the lines one lane to each side of every segment (and, with `centre`,
    /// the line of the segment itself, for routes allowed to share it).
    pub fn lane_lines(
        &self,
        rel: usize,
        area: Rect,
        lane: f64,
        centre: bool,
    ) -> (Vec<f64>, Vec<f64>) {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for id in self
            .index
            .query(area.x, area.y, area.right(), area.bottom())
        {
            let seg = &self.segs[id];
            if !seg.alive || seg.rel == rel {
                continue;
            }
            if (seg.a.y - seg.b.y).abs() < 0.05 {
                if centre {
                    ys.push(seg.a.y);
                }
                ys.extend([seg.a.y - lane, seg.a.y + lane]);
            } else if (seg.a.x - seg.b.x).abs() < 0.05 {
                if centre {
                    xs.push(seg.a.x);
                }
                xs.extend([seg.a.x - lane, seg.a.x + lane]);
            }
        }
        (xs, ys)
    }

    /// Other routes running parallel to the move `a`-`b` within `reach`,
    /// overlapping it by more than two units (corridor sharing).
    pub fn parallel_within(&self, rel: usize, a: Point, b: Point, reach: f64) -> usize {
        let horiz = (a.y - b.y).abs() < 0.05;
        let mut count = 0;
        self.index.visit(
            a.x.min(b.x) - if horiz { 0.0 } else { reach },
            a.y.min(b.y) - if horiz { reach } else { 0.0 },
            a.x.max(b.x) + if horiz { 0.0 } else { reach },
            a.y.max(b.y) + if horiz { reach } else { 0.0 },
            |id| {
                let seg = &self.segs[id];
                if seg.alive && seg.rel != rel && runs_alongside(horiz, a, b, seg.a, seg.b, reach) {
                    count += 1;
                }
            },
        );
        count
    }

    /// Crossings of the move `a`-`b` (see `crossings`) and whether it runs
    /// along another route closer than `reach`, over more than two units
    /// (the stretch inside the clearance zone of an element both routes end
    /// at does not count, as in the checker), from one index query.
    pub fn probe(
        &self,
        scene: &Scene,
        rel: usize,
        a: Point,
        b: Point,
        reach: f64,
    ) -> (usize, bool) {
        let horiz = (a.y - b.y).abs() < 0.05;
        let mine = self.ends[rel];
        let (mut count, mut close) = (0, false);
        let mut each = |id: usize| {
            let seg = &self.segs[id];
            if !seg.alive || seg.rel == rel {
                return;
            }
            if !close && runs_alongside(horiz, a, b, seg.a, seg.b, reach) {
                let (lo, hi, c) = if horiz {
                    (
                        a.x.min(b.x).max(seg.a.x.min(seg.b.x)),
                        a.x.max(b.x).min(seg.a.x.max(seg.b.x)),
                        a.y,
                    )
                } else {
                    (
                        a.y.min(b.y).max(seg.a.y.min(seg.b.y)),
                        a.y.max(b.y).min(seg.a.y.max(seg.b.y)),
                        a.x,
                    )
                };
                let cuts = shared_zones(scene, &self.ends, rel, seg.rel, horiz, c);
                close = longest_left(lo, hi, &cuts) > 2.0;
            }
            if !move_crosses(a, b, seg.a, seg.b) {
                return;
            }
            let at = if horiz {
                Point::new(seg.a.x, a.y)
            } else {
                Point::new(a.x, seg.a.y)
            };
            let shared = |end: usize| -> bool {
                let (Some(m), Some(o)) = (mine, self.ends[seg.rel]) else {
                    return false;
                };
                (m.0 == end || m.1 == end) && (o.0 == end || o.1 == end)
            };
            let inside_zone = [mine.map(|m| m.0), mine.map(|m| m.1)]
                .into_iter()
                .flatten()
                .any(|end| {
                    shared(end) && point_in_rect(at, scene.rects[end].inflate(scene.node_edge))
                });
            if !inside_zone {
                count += 1;
            }
        };
        self.index.visit(
            a.x.min(b.x) - if horiz { 0.0 } else { reach },
            a.y.min(b.y) - if horiz { reach } else { 0.0 },
            a.x.max(b.x) + if horiz { 0.0 } else { reach },
            a.y.max(b.y) + if horiz { reach } else { 0.0 },
            &mut each,
        );
        (count, close)
    }

    /// Crossings of the move `a`-`b` with the other routes. A crossing inside
    /// the clearance zone of a node shared by both routes is ignored, as the
    /// checker does.
    pub fn crossings(&self, scene: &Scene, rel: usize, a: Point, b: Point) -> usize {
        let mine = self.ends[rel];
        let ids = self
            .index
            .query(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        let mut count = 0;
        for id in ids {
            let seg = &self.segs[id];
            if !seg.alive || seg.rel == rel || !move_crosses(a, b, seg.a, seg.b) {
                continue;
            }
            let at = if (a.y - b.y).abs() < 0.05 {
                Point::new(seg.a.x, a.y)
            } else {
                Point::new(a.x, seg.a.y)
            };
            let shared = |end: usize| -> bool {
                let (Some(m), Some(o)) = (mine, self.ends[seg.rel]) else {
                    return false;
                };
                (m.0 == end || m.1 == end) && (o.0 == end || o.1 == end)
            };
            let inside_zone = [mine.map(|m| m.0), mine.map(|m| m.1)]
                .into_iter()
                .flatten()
                .any(|end| {
                    shared(end) && point_in_rect(at, scene.rects[end].inflate(scene.node_edge))
                });
            if !inside_zone {
                count += 1;
            }
        }
        count
    }
}

pub(super) fn point_in_rect(p: Point, r: Rect) -> bool {
    p.x >= r.x && p.x <= r.right() && p.y >= r.y && p.y <= r.bottom()
}

/// True when the segment `c`-`d` runs parallel to the move `a`-`b` (whose
/// orientation is `horiz`) closer than `reach`, overlapping it by more than
/// two units.
fn runs_alongside(horiz: bool, a: Point, b: Point, c: Point, d: Point, reach: f64) -> bool {
    let (sh, sv) = ((c.y - d.y).abs() < 0.05, (c.x - d.x).abs() < 0.05);
    if horiz {
        sh && (c.y - a.y).abs() < reach
            && c.x.max(d.x).min(a.x.max(b.x)) - c.x.min(d.x).max(a.x.min(b.x)) > 2.0
    } else {
        sv && (c.x - a.x).abs() < reach
            && c.y.max(d.y).min(a.y.max(b.y)) - c.y.min(d.y).max(a.y.min(b.y)) > 2.0
    }
}

/// Longest piece of `[lo, hi]` left after removing the `cuts`.
pub(super) fn longest_left(lo: f64, hi: f64, cuts: &[(f64, f64)]) -> f64 {
    let mut pieces = vec![(lo, hi)];
    for (c0, c1) in cuts {
        pieces = pieces
            .into_iter()
            .flat_map(|(a, b)| {
                if *c1 <= a || *c0 >= b {
                    return vec![(a, b)];
                }
                let mut out = Vec::new();
                if *c0 > a {
                    out.push((a, *c0));
                }
                if *c1 < b {
                    out.push((*c1, b));
                }
                out
            })
            .collect();
    }
    pieces.iter().map(|(a, b)| b - a).fold(0.0, f64::max)
}

/// Stretches along the axis of a run at `c` that lie inside the clearance
/// zone of an element both routes end at.
pub(super) fn shared_zones(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    mine: usize,
    other: usize,
    horiz: bool,
    c: f64,
) -> Vec<(f64, f64)> {
    let (Some(m), Some(o)) = (ends[mine], ends[other]) else {
        return Vec::new();
    };
    let mut cuts = Vec::new();
    for end in [m.0, m.1] {
        if !(end == o.0 || end == o.1) || cuts.len() >= 2 {
            continue;
        }
        let zone = scene.rects[end].inflate(scene.node_edge);
        let (across, along) = if horiz {
            ((zone.y, zone.bottom()), (zone.x, zone.right()))
        } else {
            ((zone.x, zone.right()), (zone.y, zone.bottom()))
        };
        if c > across.0 && c < across.1 {
            cuts.push(along);
        }
    }
    cuts
}

/// True when the move `a`-`b` of route `rel` runs along a segment of any of
/// the `polys` outside `skip` closer than the edge-edge margin (the stretch
/// inside the zone of a shared end element excepted).
pub(super) fn near_routes(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &[Option<Vec<Point>>],
    skip: &dyn Fn(usize) -> bool,
    rel: usize,
    a: Point,
    b: Point,
) -> bool {
    let horiz = (a.y - b.y).abs() < 0.05;
    let reach = scene.edge_edge;
    for (other, poly) in polys.iter().enumerate() {
        let Some(points) = poly else { continue };
        if other == rel || skip(other) {
            continue;
        }
        for pair in points.windows(2) {
            let (c, d) = (pair[0], pair[1]);
            if !runs_alongside(horiz, a, b, c, d, reach) {
                continue;
            }
            let (lo, hi, at) = if horiz {
                (
                    a.x.min(b.x).max(c.x.min(d.x)),
                    a.x.max(b.x).min(c.x.max(d.x)),
                    a.y,
                )
            } else {
                (
                    a.y.min(b.y).max(c.y.min(d.y)),
                    a.y.max(b.y).min(c.y.max(d.y)),
                    a.x,
                )
            };
            let cuts = shared_zones(scene, ends, rel, other, horiz, at);
            if longest_left(lo, hi, &cuts) > 2.0 {
                return true;
            }
        }
    }
    false
}
