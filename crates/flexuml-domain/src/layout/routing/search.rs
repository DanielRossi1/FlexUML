//! Shortest orthogonal path between two terminals.
//!
//! The graph is the orthogonal visibility graph of the obstacle outlines: its
//! nodes are the crossings of the grid lines through obstacle outlines and
//! ports, its arcs the free stretches between neighbouring nodes. A* walks it
//! over (node, heading) states with cost = length (scaled up inside containers
//! unrelated to the route) + bend penalty + crossing penalty per already
//! routed segment crossed. Ties break on f, then depth, then state index, so
//! the result is deterministic.

use super::book::Book;
use super::congestion::History;
use super::index::FastMap;
use super::ports::{element_ports, DIR_DOWN, DIR_LEFT, DIR_RIGHT, DIR_UP};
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
    /// Outline the route must not re-enter.
    pub rect: Option<Rect>,
}

/// Spacing of parallel routes in a corridor.
const LANE_EXTRA: f64 = 0.3;
/// Surcharge of a move that runs along another route, per unit of length and
/// per move.
const SHARING_FACTOR: f64 = 1.0;
const SHARING_FIXED: f64 = 30.0;
/// Factor on the length of a move that runs along a bundle mate.
const TRUNK_FACTOR: f64 = 0.6;
/// Surcharge per unit of length (and fixed) of a move into a corridor whose
/// free width cannot hold one more lane beside the routes already there.
const FULL_FACTOR: f64 = 4.0;
const FULL_FIXED: f64 = 200.0;
/// How far from the terminals the routes of others add lane lines.
const LANE_REACH: f64 = 300.0;
/// Cost of reusing a port that another route already occupies.
const PORT_REUSE_COST: f64 = 60.0;

/// Ports on the sides of `mine` that face `other`, at coordinates shared by
/// both when their extents overlap (so the same coordinate is offered by the
/// other element too).
fn aligned_ports(mine: Rect, other: Rect) -> Vec<(usize, Point)> {
    const INSET: f64 = 10.0;
    const STEP: f64 = 13.0;
    let mut out = Vec::new();
    let span = |a0: f64, a1: f64, b0: f64, b1: f64| -> Vec<f64> {
        let (lo, hi) = (a0.max(b0) + INSET, a1.min(b1) - INSET);
        if lo > hi {
            return Vec::new();
        }
        let mid = (lo + hi) / 2.0;
        [0.0, -STEP, STEP, -2.0 * STEP, 2.0 * STEP]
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

impl Terminal {
    /// Ports of `element`, plus ports facing `other` that line up with it so
    /// that a straight route is possible when the two overlap.
    pub fn of_element(
        element: &Element,
        slot: usize,
        book: &Book,
        rel: usize,
        other: Rect,
    ) -> Self {
        let mut ports = element_ports(element);
        if is_plain_rect(element) {
            ports.extend(aligned_ports(Rect::of(element), other));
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

/// Grid lines: obstacle outlines, the ports of both terminals and the stub
/// line one margin out of every port, inside a frame around everything.
fn grid_lines(job: &Job, source: &Terminal, target: &Terminal) -> Option<(Vec<f64>, Vec<f64>)> {
    let margin = job.scene.node_edge + 1.0;
    let mut xs = job.scene.xs.clone();
    let mut ys = job.scene.ys.clone();
    for terminal in [source, target] {
        for anchor in &terminal.anchors {
            xs.push(anchor.point.x);
            ys.push(anchor.point.y);
            let beyond = step_point(anchor.point, anchor.dir, margin);
            xs.push(beyond.x);
            ys.push(beyond.y);
        }
        if let Some(rect) = terminal.rect {
            xs.extend([rect.x, rect.right()]);
            ys.extend([rect.y, rect.bottom()]);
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
    let area = Rect {
        x: corridor.0 - LANE_REACH,
        y: corridor.1 - LANE_REACH,
        w: corridor.2 - corridor.0 + 2.0 * LANE_REACH,
        h: corridor.3 - corridor.1 + 2.0 * LANE_REACH,
    };
    let (lane_x, lane_y) = job.book.lane_lines(
        job.rel,
        area,
        job.scene.edge_edge + LANE_EXTRA - 0.1,
        job.scene.sparse_lanes,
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

pub(super) fn find_path(job: &Job, source: &Terminal, target: &Terminal) -> Option<Path> {
    let (xs, ys) = grid_lines(job, source, target)?;
    let params_weight = job.params.weight;
    let (nx, ny) = (xs.len(), ys.len());
    let state_of = |ix: usize, iy: usize, dir: usize| (ix * ny + iy) * 4 + dir;
    let source_body = source.rect.and_then(shrink_rect);
    let target_body = target.rect.and_then(shrink_rect);
    let hits = |a: Point, b: Point| -> bool {
        job.scene.blocked(job.excluded, a, b)
            || source_body.is_some_and(|rect| segment_intersects_rect(a, b, rect))
            || target_body.is_some_and(|rect| segment_intersects_rect(a, b, rect))
    };
    let containers: Vec<Rect> = job
        .scene
        .containers()
        .filter(|(slot, _)| !job.related.contains(slot))
        .map(|(_, rect)| rect)
        .collect();
    let move_cost = |a: Point, b: Point| -> Option<f64> {
        if hits(a, b) {
            return None;
        }
        let mid = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let inside = containers
            .iter()
            .filter(|rect| {
                mid.x > rect.x && mid.x < rect.right() && mid.y > rect.y && mid.y < rect.bottom()
            })
            .count() as f64;
        let crossings = job.book.crossings(job.scene, job.rel, a, b) as f64;
        let mut along = segment_length(a, b) * (1.0 + job.params.container * inside);
        // Running along another route is allowed (nudging separates them
        // when the corridor has room) but costs a surcharge on its length;
        // running along a bundle mate (same kind, same end) is a shared trunk
        // and is cheaper than a lane of its own.
        let lane = job.scene.edge_edge + LANE_EXTRA;
        let (others, mates) = job.book.parallel_split(job.scene, job.rel, a, b, lane);
        let mut surcharge = 0.0;
        if others > 0 {
            surcharge =
                (segment_length(a, b) * SHARING_FACTOR + SHARING_FIXED) * job.params.sharing;
            let horiz = (a.y - b.y).abs() < 0.05;
            let (lo, hi) = if horiz {
                (a.x.min(b.x), a.x.max(b.x))
            } else {
                (a.y.min(b.y), a.y.max(b.y))
            };
            let c = if horiz { a.y } else { a.x };
            let (low, high) = job.scene.channel(horiz, c, lo, hi);
            let lanes = ((high - low) / (job.scene.edge_edge + 0.5)).floor() + 1.0;
            if (others as f64) + 1.0 > lanes {
                surcharge += segment_length(a, b) * FULL_FACTOR + FULL_FIXED;
            }
        } else if mates > 0 {
            along *= TRUNK_FACTOR;
        }
        let mut cost = along + surcharge + job.params.crossing * crossings;
        if let Some(history) = job.history {
            cost += history.along(a, b);
        }
        Some(cost)
    };

    let targets: Vec<(usize, usize, usize, usize)> = target
        .anchors
        .iter()
        .enumerate()
        .filter_map(|(anchor, a)| {
            let ix = coord_index(&xs, a.point.x)?;
            let iy = coord_index(&ys, a.point.y)?;
            let (nix, niy) = next_index(ix, iy, a.dir, nx, ny)?;
            if hits(Point::new(xs[nix], ys[niy]), a.point) {
                return None;
            }
            Some((ix, iy, (a.dir + 2) % 4, anchor))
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
    let mut known: FastMap<usize, (f64, usize, usize)> = FastMap::default();
    let mut heap = std::collections::BinaryHeap::new();
    for (index, anchor) in source.anchors.iter().enumerate() {
        let (Some(ix), Some(iy)) = (
            coord_index(&xs, anchor.point.x),
            coord_index(&ys, anchor.point.y),
        ) else {
            continue;
        };
        let Some((nix, niy)) = next_index(ix, iy, anchor.dir, nx, ny) else {
            continue;
        };
        let next = Point::new(xs[nix], ys[niy]);
        let Some(cost) = move_cost(anchor.point, next) else {
            continue;
        };
        let cost = cost + anchor.extra;
        let state = state_of(nix, niy, anchor.dir);
        if known.get(&state).is_none_or(|entry| cost < entry.0) {
            known.insert(state, (cost, usize::MAX, index));
            heap.push(Item {
                f: cost + params_weight * heuristic(next),
                g: cost,
                state,
            });
        }
    }

    let mut costs: FastMap<usize, Option<f64>> = FastMap::default();
    let mut best: Option<(f64, usize, usize)> = None;
    let mut expanded = 0usize;
    while let Some(item) = heap.pop() {
        let Some(entry) = known.get(&item.state) else {
            continue;
        };
        if item.g > entry.0 + 1e-9 {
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
        for &(tix, tiy, tdir, anchor) in &targets {
            if tix == ix && tiy == iy && tdir == dir {
                let total = item.g + target.anchors[anchor].extra;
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
            let cost = *costs.entry(key).or_insert_with(|| move_cost(point, next));
            let Some(cost) = cost else { continue };
            let bend = if ndir != dir { job.params.bend } else { 0.0 };
            let g = item.g + cost + bend;
            let next_state = state_of(nix, niy, ndir);
            if known
                .get(&next_state)
                .is_none_or(|entry| g < entry.0 - 1e-9)
            {
                let seed = known.get(&item.state).map_or(usize::MAX, |entry| entry.2);
                known.insert(next_state, (g, item.state, seed));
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
    let (cost, end_state, end_anchor) = best?;
    let mut chain = Vec::new();
    let mut cursor = end_state;
    loop {
        chain.push(cursor);
        let entry = known.get(&cursor)?;
        if entry.1 == usize::MAX {
            break;
        }
        cursor = entry.1;
        if chain.len() > known.len() + 8 {
            return None;
        }
    }
    let start = known.get(chain.last()?)?.2;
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
