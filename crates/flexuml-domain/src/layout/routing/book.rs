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
    /// the line of every segment and the lines one lane to each side.
    pub fn lane_lines(
        &self,
        rel: usize,
        area: Rect,
        lane: f64,
        sparse: bool,
    ) -> (Vec<f64>, Vec<f64>) {
        let beside = if sparse { 0.0 } else { lane };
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
                ys.push(seg.a.y);
                if !sparse {
                    ys.extend([seg.a.y - beside, seg.a.y + beside]);
                }
            } else if (seg.a.x - seg.b.x).abs() < 0.05 {
                xs.push(seg.a.x);
                if !sparse {
                    xs.extend([seg.a.x - beside, seg.a.x + beside]);
                }
            }
        }
        (xs, ys)
    }

    /// Other routes running parallel to the move `a`-`b` within `reach`,
    /// overlapping it by more than two units (corridor sharing).
    pub fn parallel_within(&self, rel: usize, a: Point, b: Point, reach: f64) -> usize {
        self.parallel_runs(None, rel, a, b, reach).0
    }

    /// Like `parallel_within`, split into (other routes, bundle mates of `rel`).
    pub fn parallel_split(
        &self,
        scene: &Scene,
        rel: usize,
        a: Point,
        b: Point,
        reach: f64,
    ) -> (usize, usize) {
        self.parallel_runs(Some(scene), rel, a, b, reach)
    }

    fn parallel_runs(
        &self,
        scene: Option<&Scene>,
        rel: usize,
        a: Point,
        b: Point,
        reach: f64,
    ) -> (usize, usize) {
        let horiz = (a.y - b.y).abs() < 0.05;
        let ids = self.index.query(
            a.x.min(b.x) - if horiz { 0.0 } else { reach },
            a.y.min(b.y) - if horiz { reach } else { 0.0 },
            a.x.max(b.x) + if horiz { 0.0 } else { reach },
            a.y.max(b.y) + if horiz { reach } else { 0.0 },
        );
        let (mut others, mut mates) = (0, 0);
        for id in ids {
            {
                let seg = &self.segs[id];
                if !seg.alive || seg.rel == rel {
                    continue;
                }
                let (sh, sv) = (
                    (seg.a.y - seg.b.y).abs() < 0.05,
                    (seg.a.x - seg.b.x).abs() < 0.05,
                );
                let parallel = if horiz {
                    sh && (seg.a.y - a.y).abs() < reach
                        && seg.a.x.max(seg.b.x).min(a.x.max(b.x))
                            - seg.a.x.min(seg.b.x).max(a.x.min(b.x))
                            > 2.0
                } else {
                    sv && (seg.a.x - a.x).abs() < reach
                        && seg.a.y.max(seg.b.y).min(a.y.max(b.y))
                            - seg.a.y.min(seg.b.y).max(a.y.min(b.y))
                            > 2.0
                };
                if !parallel {
                    continue;
                }
                if scene.is_some_and(|s| s.mates.is(rel, seg.rel)) {
                    mates += 1;
                } else {
                    others += 1;
                }
            }
        }
        (others, mates)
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
