//! Shortest orthogonal path between two terminals.
//!
//! The graph is the orthogonal visibility graph of the obstacle outlines: its
//! nodes are the crossings of the grid lines through obstacle outlines and
//! ports, its arcs the free stretches between neighbouring nodes. A* walks it
//! over (node, heading) states with cost = length (scaled up inside containers
//! unrelated to the route) + bend penalty + crossing penalty per already
//! routed segment crossed. Ties break on f, then depth, then state index, so
//! the result is deterministic.
//!
//! A route leaves and enters every terminal along a straight stub: the search
//! starts at the end of the source stub and finishes at the start of the
//! target stub. In a strict search a move that runs closer than the edge-edge
//! margin to another route, or to a container border, is forbidden. A relaxed
//! search only charges for it.

use super::super::outline;
use super::book::Book;
use super::congestion::History;
use super::index::FastMap;
use super::ports::{dir_side, element_ports, Side, DIR_DOWN, DIR_LEFT, DIR_RIGHT, DIR_UP};
use super::scene::{Excluded, Scene};
use super::*;

/// One candidate port: a route leaves along `dir` and arrives against it.
pub(super) struct Anchor {
    pub dir: usize,
    pub point: Point,
    /// Extra cost of using this port (already used by another route).
    pub extra: f64,
}

pub(super) struct Terminal {
    pub anchors: Vec<Anchor>,
    /// Length of the straight run from a port before the first bend (zero for
    /// a bare point).
    pub stub: f64,
    /// Outline the route must not re-enter.
    pub rect: Option<Rect>,
}

/// Distance of a lane line from the segment it runs beside: just above the
/// edge-edge margin, so that a neighbouring lane is always legal.
const LANE_EXTRA: f64 = 0.5;
/// Reach of the "running along another route" surcharge beyond the margin.
const SHARING_REACH: f64 = 0.3;
/// Surcharge of a move that runs along another route, per unit of length and
/// per move.
const SHARING_FACTOR: f64 = 1.0;
const SHARING_FIXED: f64 = 30.0;
/// Surcharge per unit of length (and fixed) of a move into a corridor whose
/// free width cannot hold one more lane beside the routes already there.
const FULL_FACTOR: f64 = 4.0;
const FULL_FIXED: f64 = 200.0;
/// How far from the terminals the routes of others add lane lines.
const LANE_REACH: f64 = 300.0;
/// The same in a large drawing, where every lane line multiplies the grid.
const SPARSE_LANE_REACH: f64 = 100.0;
/// Price of crossing a container border more often than the route needs: a
/// route enters a container that holds its target once and leaves one that
/// holds its source once, and never leaves a container it belongs to.
const REENTRY_COST: f64 = 400.0;
/// Cost of reusing a port that another route already occupies.
const PORT_REUSE_COST: f64 = 60.0;

/// Ports on the sides of `mine` that face `other`, at coordinates shared by
/// both when their extents overlap (so the same coordinate is offered by the
/// other element too).
fn aligned_ports(mine: Rect, other: Rect, step: f64, half: bool) -> Vec<(usize, Point)> {
    const INSET: f64 = 10.0;
    let mut out = Vec::new();
    let span = |a0: f64, a1: f64, b0: f64, b1: f64| -> Vec<f64> {
        let (lo, hi) = (a0.max(b0) + INSET, a1.min(b1) - INSET);
        if lo > hi {
            return Vec::new();
        }
        let mid = (lo + hi) / 2.0;
        let offsets: Vec<f64> = if half {
            [-0.5, 0.5, -1.5, 1.5, -2.5, 2.5].map(|k| k * step).to_vec()
        } else {
            vec![0.0, -step, step, -2.0 * step, 2.0 * step]
        };
        offsets
            .iter()
            .map(|k| mid + k)
            .filter(|v| *v >= lo - 1e-9 && *v <= hi + 1e-9)
            .collect()
    };
    let xs = span(mine.x, mine.right(), other.x, other.right());
    let ys = span(mine.y, mine.bottom(), other.y, other.bottom());
    if other.y >= mine.bottom() {
        out.extend(xs.iter().map(|x| (DIR_DOWN, Point::new(*x, mine.bottom()))));
    } else if other.bottom() <= mine.y {
        out.extend(xs.iter().map(|x| (DIR_UP, Point::new(*x, mine.y))));
    }
    if other.x >= mine.right() {
        out.extend(ys.iter().map(|y| (DIR_RIGHT, Point::new(mine.right(), *y))));
    } else if other.right() <= mine.x {
        out.extend(ys.iter().map(|y| (DIR_LEFT, Point::new(mine.x, *y))));
    }
    out
}

/// Margins that shape the terminals of a route.
#[derive(Clone, Copy)]
pub(super) struct Spacing {
    /// Distance between the extra aligned ports offered for straight runs.
    pub port_step: f64,
    /// Straight run kept at the end of every route (zero lifts the rule).
    pub stub: f64,
    /// Offer ports half a step off the middle instead of on it (an even number
    /// of parallel routes has no route on the middle line).
    pub half_lanes: bool,
    /// Three or more routes join the same two elements.
    pub lane_bundle: bool,
}

impl Terminal {
    /// Ports of `element`, plus ports facing `other` that line up with it so
    /// that a straight route is possible when the two overlap. `side` keeps
    /// only the ports of that side of the element.
    pub fn of_element(
        element: &Element,
        slot: usize,
        book: &Book,
        rel: usize,
        other: Rect,
        spacing: Spacing,
        side: Option<Side>,
    ) -> Self {
        let mut ports = element_ports(element);
        if is_plain_rect(element) {
            let aligned = aligned_ports(
                Rect::of(element),
                other,
                spacing.port_step,
                spacing.half_lanes,
            );
            // A bundle of parallel routes takes its lanes from the aligned
            // ports alone: the thirds of the side would pack them unevenly.
            if spacing.lane_bundle && !aligned.is_empty() {
                ports.retain(|(dir, _)| aligned.iter().all(|(d, _)| d != dir));
            }
            ports.extend(aligned);
            // No port where the side of the shape curves away.
            ports.retain(|(dir, point)| {
                let side = dir_side(*dir);
                let lat = match side {
                    Side::Left | Side::Right => point.y,
                    Side::Top | Side::Bottom => point.x,
                };
                outline::port_span(element, side)
                    .is_none_or(|(a, b)| lat >= a - 0.01 && lat <= b + 0.01)
            });
        }
        // Under a port or interface is its name: leave from there only when
        // that side is asked for.
        if side.is_none()
            && matches!(
                element.kind.as_str(),
                "port" | "provided_interface" | "required_interface"
            )
        {
            ports.retain(|(dir, _)| *dir != DIR_DOWN);
        }
        if let Some(side) = side {
            ports.retain(|(dir, _)| dir_side(*dir) == side);
        }
        Self {
            anchors: ports
                .into_iter()
                .map(|(dir, point)| Anchor {
                    dir,
                    point,
                    extra: PORT_REUSE_COST * book.port_uses(slot, rel, point) as f64,
                })
                .collect(),
            stub: spacing.stub,
            rect: Some(Rect::of(element)),
        }
    }

    /// A fixed point used as a bend of a hint route.
    pub fn of_point(point: Point) -> Self {
        Self {
            anchors: (0..4)
                .map(|dir| Anchor {
                    dir,
                    point,
                    extra: 0.0,
                })
                .collect(),
            stub: 0.0,
            rect: None,
        }
    }
}

pub(super) struct Params<'a> {
    pub bend: f64,
    pub crossing: f64,
    /// Extra cost factor per unrelated container a move runs through.
    pub container: f64,
    pub limit: usize,
    /// Forbid (rather than charge for) runs too close to other routes and to
    /// container borders.
    pub strict: bool,
    /// Factor on the surcharge of running along another route.
    pub sharing: f64,
    /// Weight of the heuristic (1.0 is optimal; more trades length for speed).
    pub weight: f64,
    /// Running total of the states expanded by all searches that share it.
    pub spent: Option<&'a std::cell::Cell<usize>>,
}

pub(super) struct Job<'a> {
    pub scene: &'a Scene,
    pub book: &'a Book,
    pub rel: usize,
    pub excluded: &'a Excluded,
    /// Elements and containers the route belongs to (no container surcharge).
    pub related: &'a [usize],
    pub params: &'a Params<'a>,
    /// Cost remembered from contested cells (negotiated routing).
    pub history: Option<&'a History>,
    /// Keep-out zones of the end elements: only the terminal stubs and a
    /// straight facing-port run may enter them.
    pub own_zones: &'a [Rect],
}

pub(super) struct Path {
    pub cost: f64,
    pub points: Vec<Point>,
}

fn coord_index(coords: &[f64], value: f64) -> Option<usize> {
    let index = coords.partition_point(|candidate| *candidate < value - 0.05);
    coords
        .get(index)
        .filter(|candidate| (**candidate - value).abs() < 0.05)
        .map(|_| index)
}

fn next_index(ix: usize, iy: usize, dir: usize, nx: usize, ny: usize) -> Option<(usize, usize)> {
    match dir {
        DIR_RIGHT if ix + 1 < nx => Some((ix + 1, iy)),
        DIR_LEFT if ix > 0 => Some((ix - 1, iy)),
        DIR_DOWN if iy + 1 < ny => Some((ix, iy + 1)),
        DIR_UP if iy > 0 => Some((ix, iy - 1)),
        _ => None,
    }
}

pub(super) fn step_point(point: Point, dir: usize, distance: f64) -> Point {
    match dir {
        DIR_RIGHT => Point::new(point.x + distance, point.y),
        DIR_LEFT => Point::new(point.x - distance, point.y),
        DIR_DOWN => Point::new(point.x, point.y + distance),
        _ => Point::new(point.x, point.y - distance),
    }
}

fn shrink_rect(rect: Rect) -> Option<Rect> {
    (rect.w > 4.0 && rect.h > 4.0).then_some(Rect {
        x: rect.x + 2.0,
        y: rect.y + 2.0,
        w: rect.w - 4.0,
        h: rect.h - 4.0,
    })
}

#[derive(Debug, Clone, Copy)]
struct Item {
    f: f64,
    g: f64,
    state: usize,
}

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Item {}

impl PartialOrd for Item {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Item {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| self.g.total_cmp(&other.g))
            .then_with(|| other.state.cmp(&self.state))
    }
}

/// Grid lines: obstacle outlines, the ports of both terminals and the end of
/// the stub of every port, inside a frame around everything.
fn grid_lines(job: &Job, source: &Terminal, target: &Terminal) -> Option<(Vec<f64>, Vec<f64>)> {
    let margin = job.scene.node_edge + 1.0;
    let mut xs = job.scene.xs.clone();
    let mut ys = job.scene.ys.clone();
    for terminal in [source, target] {
        for anchor in &terminal.anchors {
            xs.push(anchor.point.x);
            ys.push(anchor.point.y);
            let beyond = step_point(anchor.point, anchor.dir, terminal.stub.max(margin));
            xs.push(beyond.x);
            ys.push(beyond.y);
            if terminal.stub > 0.0 {
                let end = step_point(anchor.point, anchor.dir, terminal.stub);
                xs.push(end.x);
                ys.push(end.y);
            }
        }
        if let Some(rect) = terminal.rect {
            xs.extend([rect.x, rect.right()]);
            ys.extend([rect.y, rect.bottom()]);
            // Lines along the clearance zone, for detours around the element.
            if terminal.stub > 0.0 {
                let zone = rect.inflate(terminal.stub);
                xs.extend([zone.x, zone.right()]);
                ys.extend([zone.y, zone.bottom()]);
            }
        }
    }
    // Lanes beside the routes near the two terminals.
    let mut corridor = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for terminal in [source, target] {
        for anchor in &terminal.anchors {
            corridor.0 = corridor.0.min(anchor.point.x);
            corridor.1 = corridor.1.min(anchor.point.y);
            corridor.2 = corridor.2.max(anchor.point.x);
            corridor.3 = corridor.3.max(anchor.point.y);
        }
    }
    let reach = if job.scene.sparse_lanes {
        SPARSE_LANE_REACH
    } else {
        LANE_REACH
    };
    let area = Rect {
        x: corridor.0 - reach,
        y: corridor.1 - reach,
        w: corridor.2 - corridor.0 + 2.0 * reach,
        h: corridor.3 - corridor.1 + 2.0 * reach,
    };
    let (lane_x, lane_y) = job.book.lane_lines(
        job.rel,
        area,
        job.scene.edge_edge + LANE_EXTRA,
        !job.params.strict,
    );
    xs.extend(lane_x);
    ys.extend(lane_y);
    let (min_x, max_x, min_y, max_y) = (
        xs.iter().copied().fold(f64::INFINITY, f64::min),
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ys.iter().copied().fold(f64::INFINITY, f64::min),
        ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    if !(min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite()) {
        return None;
    }
    let outer = margin * 2.0;
    xs.extend([min_x - outer, max_x + outer]);
    ys.extend([min_y - outer, max_y + outer]);
    for lines in [&mut xs, &mut ys] {
        lines.sort_by(|a, b| a.total_cmp(b));
        lines.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    }
    Some((xs, ys))
}

/// Price of a move in a relaxed search that runs along other routes (nudging
/// separates them afterwards when the corridor has room) or along a
/// container border, and of a move into a corridor too narrow for one more
/// lane.
fn relaxed_surcharge(job: &Job, a: Point, b: Point) -> f64 {
    let edge_edge = job.scene.edge_edge;
    let length = segment_length(a, b);
    let others = job
        .book
        .parallel_within(job.rel, a, b, edge_edge + SHARING_REACH);
    let mut surcharge = 0.0;
    if job.scene.runs_along_border(a, b) {
        surcharge += (length * SHARING_FACTOR + SHARING_FIXED) * job.params.sharing;
    }
    if others > 0 {
        surcharge += (length * SHARING_FACTOR + SHARING_FIXED) * job.params.sharing;
        let horiz = (a.y - b.y).abs() < 0.05;
        let (lo, hi) = if horiz {
            (a.x.min(b.x), a.x.max(b.x))
        } else {
            (a.y.min(b.y), a.y.max(b.y))
        };
        let c = if horiz { a.y } else { a.x };
        let (low, high) = job.scene.channel(horiz, c, lo, hi);
        let lanes = ((high - low) / (edge_edge + 0.5)).floor() + 1.0;
        if (others as f64) + 1.0 > lanes {
            surcharge += length * FULL_FACTOR + FULL_FIXED;
        }
    }
    surcharge
}

/// Reusable storage for the states of one `find_path` search. Most grids are
/// small enough for flat arrays indexed by state. Larger ones keep the sparse
/// map so a huge drawing never allocates proportional to the whole grid.
#[derive(Default)]
pub(super) struct Workspace {
    dense: bool,
    epoch: u32,
    known_count: usize,
    stamp: Vec<u32>,
    g: Vec<f64>,
    parent: Vec<usize>,
    seed: Vec<usize>,
    closed: Vec<u32>,
    cost_stamp: Vec<u32>,
    cost_val: Vec<f64>,
    known: FastMap<usize, (f64, usize, usize)>,
    costs: FastMap<usize, Option<f64>>,
    closed_sparse: FastMap<usize, ()>,
}

/// Above this many states the flat arrays would cost more memory than the
/// states a single search can expand.
const MAX_DENSE_STATES: usize = 2_000_000;

impl Workspace {
    fn begin(&mut self, states: usize) {
        self.known_count = 0;
        self.dense = states <= MAX_DENSE_STATES;
        if !self.dense {
            self.known.clear();
            self.costs.clear();
            self.closed_sparse.clear();
            return;
        }
        if self.epoch == u32::MAX {
            self.stamp.fill(0);
            self.closed.fill(0);
            self.cost_stamp.fill(0);
            self.epoch = 0;
        }
        self.epoch += 1;
        if self.stamp.len() < states {
            self.stamp.resize(states, 0);
            self.g.resize(states, 0.0);
            self.parent.resize(states, usize::MAX);
            self.seed.resize(states, usize::MAX);
            self.closed.resize(states, 0);
            self.cost_stamp.resize(states, 0);
            self.cost_val.resize(states, 0.0);
        }
    }

    fn known(&self, state: usize) -> Option<(f64, usize, usize)> {
        if self.dense {
            (self.stamp[state] == self.epoch)
                .then(|| (self.g[state], self.parent[state], self.seed[state]))
        } else {
            self.known.get(&state).copied()
        }
    }

    fn set_known(&mut self, state: usize, g: f64, parent: usize, seed: usize) {
        if self.dense {
            if self.stamp[state] != self.epoch {
                self.stamp[state] = self.epoch;
                self.known_count += 1;
            }
            self.g[state] = g;
            self.parent[state] = parent;
            self.seed[state] = seed;
        } else {
            if self.known.insert(state, (g, parent, seed)).is_none() {
                self.known_count += 1;
            }
        }
    }

    fn known_count(&self) -> usize {
        self.known_count
    }

    fn mark_closed(&mut self, state: usize) -> bool {
        if self.dense {
            if self.closed[state] == self.epoch {
                true
            } else {
                self.closed[state] = self.epoch;
                false
            }
        } else {
            self.closed_sparse.insert(state, ()).is_some()
        }
    }

    fn cost(&self, key: usize) -> Option<Option<f64>> {
        if self.dense {
            (self.cost_stamp[key] == self.epoch).then(|| {
                let value = self.cost_val[key];
                (!value.is_nan()).then_some(value)
            })
        } else {
            self.costs.get(&key).copied()
        }
    }

    fn set_cost(&mut self, key: usize, value: Option<f64>) {
        if self.dense {
            self.cost_stamp[key] = self.epoch;
            self.cost_val[key] = value.unwrap_or(f64::NAN);
        } else {
            self.costs.insert(key, value);
        }
    }
}

pub(super) fn find_path(
    job: &Job,
    source: &Terminal,
    target: &Terminal,
    workspace: &mut Workspace,
) -> Option<Path> {
    let (xs, ys) = grid_lines(job, source, target)?;
    let params_weight = job.params.weight;
    let (nx, ny) = (xs.len(), ys.len());
    let state_of = |ix: usize, iy: usize, dir: usize| (ix * ny + iy) * 4 + dir;
    let source_body = source.rect.and_then(shrink_rect);
    let target_body = target.rect.and_then(shrink_rect);
    // With stubs the ends are full obstacles (see `Job::own_zones`). The
    // stub moves and the direct run pass `free` to be exempt.
    let zoned = (source.stub > 0.0 || target.stub > 0.0) && !job.own_zones.is_empty();
    let hits = |a: Point, b: Point, free: bool| -> bool {
        job.scene.blocked(job.excluded, a, b)
            || (!free
                && if zoned {
                    job.own_zones
                        .iter()
                        .any(|zone| segment_intersects_rect(a, b, *zone))
                } else {
                    source_body.is_some_and(|rect| segment_intersects_rect(a, b, rect))
                        || target_body.is_some_and(|rect| segment_intersects_rect(a, b, rect))
                })
    };
    let containers: Vec<Rect> = job
        .scene
        .containers()
        .filter(|(slot, _)| !job.related.contains(slot))
        .map(|(_, rect)| rect)
        .collect();
    // Containers whose border a move may cross only in one direction:
    // (outline, `true` when entering is the forbidden direction).
    let (route_from, route_to) = job.book.ends[job.rel].unzip();
    let (from_chain, to_chain) = (
        route_from.map(|s| job.scene.lineage(s)).unwrap_or_default(),
        route_to.map(|s| job.scene.lineage(s)).unwrap_or_default(),
    );
    let one_way: Vec<(Rect, bool)> = if source.rect.is_none() || target.rect.is_none() {
        Vec::new()
    } else {
        job.scene
            .containers()
            .filter(|(slot, _)| Some(*slot) != route_from && Some(*slot) != route_to)
            .filter_map(|(slot, rect)| {
                match (from_chain.contains(&slot), to_chain.contains(&slot)) {
                    (true, false) => Some((rect, true)),
                    (_, true) => Some((rect, false)),
                    _ => None,
                }
            })
            .collect()
    };
    let strictly_inside = |rect: &Rect, p: Point| {
        p.x > rect.x + 0.05
            && p.x < rect.right() - 0.05
            && p.y > rect.y + 0.05
            && p.y < rect.bottom() - 0.05
    };
    let move_cost_in = |a: Point, b: Point, free: bool| -> Option<f64> {
        if hits(a, b, free) {
            return None;
        }
        let mid = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let inside = containers
            .iter()
            .filter(|rect| {
                mid.x > rect.x && mid.x < rect.right() && mid.y > rect.y && mid.y < rect.bottom()
            })
            .count() as f64;
        let edge_edge = job.scene.edge_edge;
        let (crossings, close) = job.book.probe(job.scene, job.rel, a, b, edge_edge);
        let along = segment_length(a, b) * (1.0 + job.params.container * inside);
        let surcharge = if job.params.strict {
            // Too close to another route or to a container border: no move.
            if close || job.scene.runs_along_border(a, b) {
                return None;
            }
            0.0
        } else {
            relaxed_surcharge(job, a, b)
        };
        let crossings = crossings as f64;
        let mut cost = along + surcharge + job.params.crossing * crossings;
        if !free {
            for (rect, no_entry) in &one_way {
                let (was, now) = (strictly_inside(rect, a), strictly_inside(rect, b));
                if was != now && was != *no_entry {
                    cost += REENTRY_COST;
                }
            }
        }
        if let Some(history) = job.history {
            cost += history.along(a, b);
        }
        Some(cost)
    };
    let move_cost = |a: Point, b: Point| move_cost_in(a, b, false);
    let stub_cost = |a: Point, b: Point| move_cost_in(a, b, true);

    // Target stubs: (cell of the stub end, anchor, cost of the stub itself).
    let targets: Vec<(usize, usize, usize, f64)> = target
        .anchors
        .iter()
        .enumerate()
        .filter_map(|(anchor, a)| {
            let end = step_point(a.point, a.dir, target.stub);
            let ix = coord_index(&xs, end.x)?;
            let iy = coord_index(&ys, end.y)?;
            let inward = if target.stub > 0.0 {
                stub_cost(end, a.point)?
            } else {
                0.0
            };
            Some((ix, iy, anchor, inward))
        })
        .collect();
    if targets.is_empty() {
        return None;
    }
    let heuristic = |point: Point| -> f64 {
        target
            .anchors
            .iter()
            .map(|a| {
                let (dx, dy) = ((point.x - a.point.x).abs(), (point.y - a.point.y).abs());
                // Off the anchor's row and column at least one bend is needed.
                dx + dy
                    + if dx > 0.5 && dy > 0.5 {
                        job.params.bend
                    } else {
                        0.0
                    }
            })
            .fold(f64::INFINITY, f64::min)
    };

    // state -> (cost, parent state, seed anchor)
    workspace.begin(nx * ny * 4);
    let mut heap = std::collections::BinaryHeap::new();
    for (index, anchor) in source.anchors.iter().enumerate() {
        let end = step_point(anchor.point, anchor.dir, source.stub);
        let (Some(ix), Some(iy)) = (coord_index(&xs, end.x), coord_index(&ys, end.y)) else {
            continue;
        };
        let outward = if source.stub > 0.0 {
            let Some(cost) = stub_cost(anchor.point, end) else {
                continue;
            };
            cost
        } else {
            0.0
        };
        let cost = outward + anchor.extra;
        let next = Point::new(xs[ix], ys[iy]);
        let state = state_of(ix, iy, anchor.dir);
        if workspace.known(state).is_none_or(|entry| cost < entry.0) {
            workspace.set_known(state, cost, usize::MAX, index);
            heap.push(Item {
                f: cost + params_weight * heuristic(next),
                g: cost,
                state,
            });
        }
    }

    let mut best: Option<(f64, usize, usize)> = None;
    let mut expanded = 0usize;
    while let Some(item) = heap.pop() {
        let Some(entry) = workspace.known(item.state) else {
            continue;
        };
        if item.g > entry.0 + 1e-9 {
            continue;
        }
        // Each state is expanded once (a weighted heuristic is not
        // consistent, and reopening states multiplies the work).
        if workspace.mark_closed(item.state) {
            continue;
        }
        if best.is_some_and(|(cost, ..)| item.f >= cost) {
            break;
        }
        expanded += 1;
        if expanded > job.params.limit {
            break;
        }
        let dir = item.state % 4;
        let cell = item.state / 4;
        let (ix, iy) = (cell / ny, cell % ny);
        let point = Point::new(xs[ix], ys[iy]);
        for &(tix, tiy, anchor, inward) in &targets {
            let facing = target.anchors[anchor].dir;
            // The stub is entered straight. Arriving sideways costs a bend,
            // and turning back along the stub is not a route.
            if tix == ix && tiy == iy && dir != facing {
                let turn = if dir == (facing + 2) % 4 {
                    0.0
                } else {
                    job.params.bend
                };
                let total = item.g + target.anchors[anchor].extra + inward + turn;
                if best.is_none_or(|(cost, ..)| total < cost) {
                    best = Some((total, item.state, anchor));
                }
            }
        }
        for ndir in 0..4 {
            if ndir == (dir + 2) % 4 {
                continue;
            }
            let Some((nix, niy)) = next_index(ix, iy, ndir, nx, ny) else {
                continue;
            };
            let next = Point::new(xs[nix], ys[niy]);
            let key = state_of(ix, iy, ndir);
            let cost = match workspace.cost(key) {
                Some(cached) => cached,
                None => {
                    let computed = move_cost(point, next);
                    workspace.set_cost(key, computed);
                    computed
                }
            };
            let Some(cost) = cost else { continue };
            let bend = if ndir != dir { job.params.bend } else { 0.0 };
            let g = item.g + cost + bend;
            let next_state = state_of(nix, niy, ndir);
            if workspace
                .known(next_state)
                .is_none_or(|entry| g < entry.0 - 1e-9)
            {
                let seed = entry.2;
                workspace.set_known(next_state, g, item.state, seed);
                heap.push(Item {
                    f: g + params_weight * heuristic(next),
                    g,
                    state: next_state,
                });
            }
        }
    }
    if let Some(spent) = job.params.spent {
        spent.set(spent.get() + expanded);
    }
    // Ports that face each other along one line may be joined by a straight
    // run, however close they are (shorter than two stubs).
    let direct = (source.stub > 0.0 && target.stub > 0.0)
        .then(|| {
            let mut found: Option<(f64, Point, Point)> = None;
            for s in &source.anchors {
                for t in &target.anchors {
                    if t.dir != (s.dir + 2) % 4 {
                        continue;
                    }
                    let length = segment_length(s.point, t.point);
                    let ahead = step_point(s.point, s.dir, length);
                    if length < 0.5 || segment_length(ahead, t.point) > 0.05 {
                        continue;
                    }
                    let Some(cost) = stub_cost(s.point, t.point) else {
                        continue;
                    };
                    let total = cost + s.extra + t.extra;
                    if found.is_none_or(|(c, ..)| total < c) {
                        found = Some((total, s.point, t.point));
                    }
                }
            }
            found
        })
        .flatten();
    let searched = best.and_then(|(cost, end_state, end_anchor)| {
        walk_back(
            workspace, &xs, &ys, ny, source, target, cost, end_state, end_anchor,
        )
    });
    match (searched, direct) {
        (Some(path), Some((cost, ..))) if cost >= path.cost => Some(path),
        (_, Some((cost, from, to))) => Some(Path {
            cost,
            points: vec![from, to],
        }),
        (searched, None) => searched,
    }
}

/// The path that ends in `end_state`, from the parents recorded in
/// `workspace`.
#[allow(clippy::too_many_arguments)]
fn walk_back(
    workspace: &Workspace,
    xs: &[f64],
    ys: &[f64],
    ny: usize,
    source: &Terminal,
    target: &Terminal,
    cost: f64,
    end_state: usize,
    end_anchor: usize,
) -> Option<Path> {
    let mut chain = Vec::new();
    let mut cursor = end_state;
    loop {
        chain.push(cursor);
        let entry = workspace.known(cursor)?;
        if entry.1 == usize::MAX {
            break;
        }
        cursor = entry.1;
        if chain.len() > workspace.known_count() + 8 {
            return None;
        }
    }
    let start = workspace.known(*chain.last()?)?.2;
    let mut points = vec![source.anchors.get(start)?.point];
    for state in chain.iter().rev() {
        let cell = *state / 4;
        points.push(Point::new(xs[cell / ny], ys[cell % ny]));
    }
    points.push(target.anchors.get(end_anchor)?.point);
    let points = simplify(points);
    (points.len() >= 2).then_some(Path { cost, points })
}

/// Drops repeated and collinear points.
pub(super) fn simplify(points: Vec<Point>) -> Vec<Point> {
    let mut dedup: Vec<Point> = Vec::new();
    for point in points {
        if dedup
            .last()
            .is_some_and(|last| (last.x - point.x).abs() < 0.01 && (last.y - point.y).abs() < 0.01)
        {
            continue;
        }
        dedup.push(point);
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out = vec![dedup[0]];
    for index in 1..dedup.len() - 1 {
        let prev = out[out.len() - 1];
        let (current, next) = (dedup[index], dedup[index + 1]);
        let collinear = ((prev.x - current.x).abs() < 0.01 && (current.x - next.x).abs() < 0.01)
            || ((prev.y - current.y).abs() < 0.01 && (current.y - next.y).abs() < 0.01);
        if !collinear {
            out.push(current);
        }
    }
    out.push(dedup[dedup.len() - 1]);
    out
}
