//! Layout and routing of neural architectures, drawn as in a paper. The main
//! flow runs on straight lines in one direction and never wraps. Skips are
//! brackets on a side across the flow, the shorter ones nearer the blocks.
//! Every other line is left to the general router.

use std::collections::{BTreeMap, BTreeSet};

use super::containers::container_pad;
use super::structural::{header_height, label_extent};
use super::{inner, outline, routing, LayoutDirection, LayoutOptions};
use crate::catalog::DiagramKind;
use crate::model::{Diagram, Element, Point, Relationship, Side};

/// Least space between two ranks of the flow.
const RANK_GAP: f64 = 56.0;
/// Least space between two stacked branches.
const BRANCH_GAP: f64 = 48.0;

/// Distance of the first skip lane from the blocks.
fn stub(options: &LayoutOptions) -> f64 {
    (options.node_edge + 4.0).max(28.0)
}

/// Distance between two skip lanes.
fn lane_gap(options: &LayoutOptions) -> f64 {
    (options.edge_edge + 4.0).max(20.0)
}

/// The lines that carry the main flow.
fn is_flow(rel: &Relationship) -> bool {
    matches!(rel.kind.as_str(), "nn_flow" | "nn_dense")
}

// ---------------------------------------------------------------------------
// Routing
// ---------------------------------------------------------------------------

/// A box seen along the flow (`a`) and across it (`c`).
#[derive(Debug, Clone, Copy)]
struct Span {
    a0: f64,
    a1: f64,
    c0: f64,
    c1: f64,
}

impl Span {
    fn new(x: f64, y: f64, w: f64, h: f64, horizontal: bool) -> Self {
        let (a0, a, c0, c) = if horizontal {
            (x, w, y, h)
        } else {
            (y, h, x, w)
        };
        Self {
            a0,
            a1: a0 + a,
            c0,
            c1: c0 + c,
        }
    }

    fn of(el: &Element, horizontal: bool) -> Self {
        Self::new(el.x, el.y, el.width, el.height, horizontal)
    }

    /// Seen from the other side across the flow.
    fn mirrored(self, mirror: bool) -> Self {
        if mirror {
            Self {
                c0: -self.c1,
                c1: -self.c0,
                ..self
            }
        } else {
            self
        }
    }

    fn mid(self) -> f64 {
        (self.a0 + self.a1) / 2.0
    }
}

fn point(a: f64, c: f64, horizontal: bool) -> Point {
    if horizontal {
        Point::new(a, c)
    } else {
        Point::new(c, a)
    }
}

/// Position of the port centre along and across the flow.
fn centre(el: &Element, horizontal: bool) -> (f64, f64) {
    let p = outline::port_center(el);
    if horizontal {
        (p.x, p.y)
    } else {
        (p.y, p.x)
    }
}

/// The side across the flow: `plus` is the bottom (or right) one.
fn across_side(horizontal: bool, plus: bool) -> Side {
    match (horizontal, plus) {
        (true, false) => Side::Top,
        (true, true) => Side::Bottom,
        (false, false) => Side::Left,
        (false, true) => Side::Right,
    }
}

struct Scene<'a> {
    diagram: &'a Diagram,
    /// Elements that hold others.
    containers: BTreeSet<&'a str>,
}

impl<'a> Scene<'a> {
    fn new(diagram: &'a Diagram) -> Self {
        let containers = diagram
            .elements
            .iter()
            .filter_map(|el| el.parent.as_deref())
            .collect();
        Self {
            diagram,
            containers,
        }
    }

    fn boxes(&self) -> impl Iterator<Item = &'a Element> + '_ {
        self.diagram
            .elements
            .iter()
            .filter(|el| !self.containers.contains(el.id.as_str()))
    }

    fn ends(&self, rel: &Relationship) -> Option<(&'a Element, &'a Element)> {
        if rel.from == rel.to || inner::pair(self.diagram, rel).is_some() {
            return None;
        }
        Some((
            self.diagram.element(&rel.from)?,
            self.diagram.element(&rel.to)?,
        ))
    }

    /// Whether the flow runs left to right between the two elements.
    fn horizontal(a: &Element, b: &Element) -> bool {
        let (p, q) = (outline::port_center(a), outline::port_center(b));
        (p.x - q.x).abs() >= (p.y - q.y).abs()
    }

    /// The midpoint of a straight line between two ends that face each other
    /// on one line with nothing between them.
    fn straight(&self, rel: &Relationship, options: &LayoutOptions) -> Option<Point> {
        let (from, to) = self.ends(rel)?;
        let horizontal = Self::horizontal(from, to);
        let (a, b) = (Span::of(from, horizontal), Span::of(to, horizontal));
        let forward = a.mid() < b.mid();
        let (first, last) = if forward { (a, b) } else { (b, a) };
        if last.a0 - first.a1 < 4.0 {
            return None;
        }
        let (leave, enter) = match (horizontal, forward) {
            (true, true) => (Side::Right, Side::Left),
            (true, false) => (Side::Left, Side::Right),
            (false, true) => (Side::Bottom, Side::Top),
            (false, false) => (Side::Top, Side::Bottom),
        };
        if rel.source_side.is_some_and(|side| side != leave)
            || rel.target_side.is_some_and(|side| side != enter)
        {
            return None;
        }
        // Another line between the same two ends would lie on this one.
        let shared = self.diagram.relationships.iter().any(|other| {
            other.id != rel.id
                && (!is_flow(rel) || is_flow(other))
                && ((other.from == rel.from && other.to == rel.to)
                    || (other.from == rel.to && other.to == rel.from))
        });
        let (p, q) = (centre(from, horizontal).1, centre(to, horizontal).1);
        if shared || (p - q).abs() > 1.0 {
            return None;
        }
        let c = (p + q) / 2.0;
        let blocked = self.boxes().any(|el| {
            let s = Span::of(el, horizontal);
            el.id != from.id
                && el.id != to.id
                && s.a1 > first.a1
                && s.a0 < last.a0
                && s.c1 + options.node_edge > c
                && s.c0 - options.node_edge < c
        });
        (!blocked).then(|| point((first.a1 + last.a0) / 2.0, c, horizontal))
    }
}

/// A skip waiting for its ports and lane.
struct Bracket<'a> {
    slot: usize,
    from: &'a Element,
    to: &'a Element,
    horizontal: bool,
    plus: bool,
    /// Side chosen by the user.
    forced: bool,
    /// Port positions along the flow.
    at: (f64, f64),
    lane: f64,
}

impl Bracket<'_> {
    fn extent(&self) -> (f64, f64) {
        (self.at.0.min(self.at.1), self.at.0.max(self.at.1))
    }
}

/// A horizontal run that a lane keeps away from.
#[derive(Clone, Copy)]
struct Run {
    horizontal: bool,
    lo: f64,
    hi: f64,
    c: f64,
}

/// The lane of `bracket` on the side `plus`: the first height clear of the
/// blocks in between and of the lanes taken. With `bands` it also stays off
/// the borders and title bands of containers.
fn lane(
    scene: &Scene,
    bracket: &Bracket,
    plus: bool,
    taken: &[Run],
    options: &LayoutOptions,
    bands: bool,
) -> f64 {
    let horizontal = bracket.horizontal;
    let sign = if plus { -1.0 } else { 1.0 };
    let span = |el: &Element| Span::of(el, horizontal).mirrored(plus);
    let (lo, hi) = bracket.extent();
    // The edge of the blocks that the bracket spans.
    let nearest = scene
        .boxes()
        .map(|el| (el, span(el)))
        .filter(|(el, s)| {
            el.id == bracket.from.id
                || el.id == bracket.to.id
                || (s.a1 + options.node_edge > lo && s.a0 - options.node_edge < hi)
        })
        .map(|(_, s)| s.c0)
        .fold(f64::INFINITY, f64::min);
    let mut lane = span(bracket.from).c0.min(span(bracket.to).c0) - stub(options);
    loop {
        let before = lane;
        for el in scene.boxes() {
            let s = span(el);
            if el.id != bracket.from.id
                && el.id != bracket.to.id
                && s.a1 + options.node_edge > lo
                && s.a0 - options.node_edge < hi
                && lane > s.c0 - options.node_edge - 0.5
                && lane < s.c1 + options.node_edge
            {
                lane = s.c0 - stub(options);
            }
        }
        for run in taken {
            let c = sign * run.c;
            if run.horizontal == horizontal
                && run.lo < hi - 1.0
                && run.hi > lo + 1.0
                && (lane - c).abs() < lane_gap(options) - 0.5
            {
                lane = c - lane_gap(options);
            }
        }
        if bands {
            for el in &scene.diagram.elements {
                if !scene.containers.contains(el.id.as_str()) {
                    continue;
                }
                let s = span(el);
                if s.a1 <= lo || s.a0 >= hi {
                    continue;
                }
                let margin = options.edge_edge + 0.5;
                // A run also keeps below the title band of a group.
                let titled = horizontal && !plus;
                let bottom = if titled {
                    s.c0 + header_height(el.kind.as_str()) + options.edge_edge
                } else {
                    s.c0 + margin
                };
                if lane > s.c0 - margin && lane < bottom {
                    // Between the title and the blocks when there is room.
                    let clear = taken.iter().all(|run| {
                        run.horizontal != horizontal
                            || run.lo >= hi - 1.0
                            || run.hi <= lo + 1.0
                            || (bottom - sign * run.c).abs() >= lane_gap(options) - 0.5
                    });
                    if titled && clear && bottom <= nearest - options.node_edge {
                        return sign * bottom;
                    }
                    lane = s.c0 - margin;
                }
                if lane > s.c1 - margin && lane < s.c1 + margin {
                    lane = s.c1 - margin;
                }
            }
        }
        if lane >= before {
            return sign * lane;
        }
    }
}

/// How many blocks and lanes the two legs of a bracket run through.
fn hits(scene: &Scene, bracket: &Bracket, plus: bool, lane: f64, taken: &[Run]) -> usize {
    let horizontal = bracket.horizontal;
    let sign = if plus { -1.0 } else { 1.0 };
    let top = sign * lane;
    [(bracket.from, bracket.at.0), (bracket.to, bracket.at.1)]
        .into_iter()
        .map(|(end, at)| {
            let near = Span::of(end, horizontal).mirrored(plus).c0;
            let blocks = scene
                .boxes()
                .filter(|el| el.id != bracket.from.id && el.id != bracket.to.id)
                .filter(|el| {
                    let s = Span::of(el, horizontal).mirrored(plus);
                    s.a0 < at && s.a1 > at && s.c0 < near && s.c1 > top
                })
                .count();
            let runs = taken
                .iter()
                .filter(|run| {
                    let c = sign * run.c;
                    run.horizontal == horizontal
                        && run.lo < at - 1.0
                        && run.hi > at + 1.0
                        && c < near
                        && c > top
                })
                .count();
            blocks + runs
        })
        .sum()
}

/// Puts the lanes of `brackets`, given shortest first, and their sides unless
/// the user chose them.
fn assign_lanes(
    scene: &Scene,
    brackets: &mut [Bracket],
    locked: &[Run],
    options: &LayoutOptions,
    bands: bool,
    choose: bool,
) {
    let mut taken = locked.to_vec();
    for bracket in brackets {
        let mut plus = bracket.plus;
        let mut best = lane(scene, bracket, plus, &taken, options, bands);
        if choose && !bracket.forced {
            let other = lane(scene, bracket, !plus, &taken, options, bands);
            if hits(scene, bracket, !plus, other, &taken) < hits(scene, bracket, plus, best, &taken)
            {
                (plus, best) = (!plus, other);
            }
        }
        bracket.plus = plus;
        bracket.lane = best;
        let (lo, hi) = bracket.extent();
        taken.push(Run {
            horizontal: bracket.horizontal,
            lo,
            hi,
            c: best,
        });
    }
}

/// Range along the flow that the ports of a side may use.
fn port_range(el: &Element, side: Side, ends: usize) -> (f64, f64) {
    let lateral = matches!(side, Side::Left | Side::Right);
    let (start, size) = if lateral {
        (el.y, el.height)
    } else {
        (el.x, el.width)
    };
    let span = if el.kind.as_str() == "nn_neurons" && !lateral {
        let capsule = crate::neural::neurons(el).capsule;
        Some((capsule.x, capsule.right()))
    } else {
        outline::port_span(el, side)
    };
    let (lo, hi) = span.unwrap_or((start, start + size));
    // A small circle with many lines needs more of its width.
    if ends > 2 && hi - lo < size && size < 80.0 {
        let mid = (lo + hi) / 2.0;
        (mid - 0.45 * size, mid + 0.45 * size)
    } else {
        (lo, hi)
    }
}

/// One end of a bracket on a side: whether the other end comes later, the
/// order among those, the bracket and whether this is its target.
type End = (bool, f64, usize, bool);

/// Gives every end its own port. On one side of an element the lines from
/// before come first, the shortest outermost, then the lines to later
/// elements, the longest first. Nested brackets then never cross.
fn assign_ports(brackets: &mut [Bracket], options: &LayoutOptions) {
    let mut sides: BTreeMap<(String, bool, bool), Vec<End>> = BTreeMap::new();
    for (index, bracket) in brackets.iter().enumerate() {
        let horizontal = bracket.horizontal;
        let (a, b) = (
            centre(bracket.from, horizontal).0,
            centre(bracket.to, horizontal).0,
        );
        let length = (a - b).abs();
        for (el, here, there, target) in [(bracket.from, a, b, false), (bracket.to, b, a, true)] {
            let later = there > here;
            let order = if later { -length } else { length };
            sides
                .entry((el.id.clone(), horizontal, bracket.plus))
                .or_default()
                .push((later, order, index, target));
        }
    }
    for ((_, horizontal, plus), mut ends) in sides {
        ends.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        let count = ends.len();
        let first = &brackets[ends[0].2];
        let el = if ends[0].3 { first.to } else { first.from };
        let (lo, hi) = port_range(el, across_side(horizontal, plus), count);
        let mid = if count == 1 {
            centre(el, horizontal).0
        } else {
            (lo + hi) / 2.0
        };
        let step = if count > 1 {
            let even = (hi - lo) / (count + 1) as f64;
            even.max(options.edge_edge + 4.0)
                .min((hi - lo) / (count - 1) as f64)
        } else {
            0.0
        };
        for (i, (_, _, index, target)) in ends.into_iter().enumerate() {
            let at = mid + (i as f64 - (count - 1) as f64 / 2.0) * step;
            if target {
                brackets[index].at.1 = at;
            } else {
                brackets[index].at.0 = at;
            }
        }
    }
}

/// The skips that are drawn as brackets. A locked one and one pinned to a
/// side along the flow are not.
fn brackets<'a>(scene: &Scene<'a>, options: &LayoutOptions) -> Vec<Bracket<'a>> {
    let mut found: Vec<Bracket> = scene
        .diagram
        .relationships
        .iter()
        .enumerate()
        .filter(|(_, rel)| rel.kind.as_str() == "nn_skip" && !rel.locked)
        .filter_map(|(slot, rel)| {
            let (from, to) = scene.ends(rel)?;
            let horizontal = Scene::horizontal(from, to);
            let pins = [rel.source_side, rel.target_side];
            // Top in a left to right flow. Right in a top to bottom one, away
            // from the titles of containers.
            let plus = pins.contains(&Some(across_side(horizontal, true)))
                || (!horizontal && !pins.contains(&Some(across_side(horizontal, false))));
            let side = across_side(horizontal, plus);
            if pins.iter().any(|pin| pin.is_some_and(|pin| pin != side)) {
                return None;
            }
            let forced = pins.iter().any(Option::is_some);
            if !forced && scene.straight(rel, options).is_some() {
                return None;
            }
            Some(Bracket {
                slot,
                from,
                to,
                horizontal,
                plus,
                forced,
                at: (centre(from, horizontal).0, centre(to, horizontal).0),
                lane: 0.0,
            })
        })
        .collect();
    found.sort_by(|a, b| {
        let length = |x: &Bracket| (x.at.0 - x.at.1).abs();
        length(a).total_cmp(&length(b)).then(a.slot.cmp(&b.slot))
    });
    found
}

/// Sides, ports and lanes of every bracket of the diagram.
fn plan<'a>(scene: &Scene<'a>, options: &LayoutOptions, bands: bool) -> Vec<Bracket<'a>> {
    let locked: Vec<Run> = scene
        .diagram
        .relationships
        .iter()
        .filter(|rel| rel.kind.as_str() == "nn_skip" && rel.locked)
        .flat_map(|rel| {
            rel.waypoints.windows(2).filter_map(|pair| {
                let (p, q) = (pair[0], pair[1]);
                let horizontal = (p.y - q.y).abs() < 0.05;
                let (lo, hi, c) = if horizontal {
                    (p.x.min(q.x), p.x.max(q.x), p.y)
                } else if (p.x - q.x).abs() < 0.05 {
                    (p.y.min(q.y), p.y.max(q.y), p.x)
                } else {
                    return None;
                };
                Some(Run {
                    horizontal,
                    lo,
                    hi,
                    c,
                })
            })
        })
        .collect();
    let mut found = brackets(scene, options);
    assign_lanes(scene, &mut found, &locked, options, bands, true);
    assign_ports(&mut found, options);
    assign_lanes(scene, &mut found, &locked, options, bands, false);
    found
}

/// A flow line of a fork or of a join: across the flow at the shared node,
/// along it at the other end.
struct Branch {
    slot: usize,
    /// The shared node is the source.
    fork: bool,
    horizontal: bool,
    plus: bool,
    /// Position across the flow of the other end.
    level: f64,
}

/// Where the other end of `rel` lies beside the shared node, when a line can
/// leave that node across the flow.
fn branch(
    scene: &Scene,
    slot: usize,
    fork: bool,
    horizontal: bool,
    options: &LayoutOptions,
) -> Option<Branch> {
    let rel = &scene.diagram.relationships[slot];
    let (from, to) = scene.ends(rel)?;
    let ahead = if horizontal {
        to.x - from.x - from.width
    } else {
        to.y - from.y - from.height
    };
    if ahead < 0.0 {
        return None;
    }
    let (node, other) = if fork { (from, to) } else { (to, from) };
    let pinned = rel.source_side.or(rel.target_side).is_some();
    let level = centre(other, horizontal).1;
    let own = Span::of(node, horizontal);
    let plus = level > centre(node, horizontal).1;
    let edge = if plus { own.c1 } else { own.c0 };
    let clear = if plus { level - edge } else { edge - level };
    (!pinned && clear >= options.node_edge).then_some(Branch {
        slot,
        fork,
        horizontal,
        plus,
        level,
    })
}

/// Whether the lines of a fork or join run left to right: the direction in
/// which every one of them has the most room.
fn flows_right(scene: &Scene, lines: &[(usize, &Relationship)]) -> bool {
    let (mut dx, mut dy) = (f64::INFINITY, f64::INFINITY);
    for (_, rel) in lines {
        if let Some((from, to)) = scene.ends(rel) {
            dx = dx.min(to.x - from.x - from.width);
            dy = dy.min(to.y - from.y - from.height);
        }
    }
    dx > dy
}

/// The bend of every fork and join line that runs free of other blocks.
fn branches(scene: &Scene, options: &LayoutOptions) -> Vec<(usize, Vec<Point>)> {
    let flows: Vec<(usize, &Relationship)> = scene
        .diagram
        .relationships
        .iter()
        .enumerate()
        .filter(|(_, rel)| is_flow(rel) && rel.kind.as_str() != "nn_dense" && !rel.locked)
        .collect();
    let mut outs: BTreeMap<&str, usize> = BTreeMap::new();
    let mut ins: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, rel) in &flows {
        *outs.entry(rel.from.as_str()).or_default() += 1;
        *ins.entry(rel.to.as_str()).or_default() += 1;
    }
    // Lines of one side of a shared node, by node, side and direction.
    let mut sides: BTreeMap<(String, bool, bool, bool), Vec<Branch>> = BTreeMap::new();
    for &(slot, rel) in &flows {
        let fork = outs[rel.from.as_str()] > 1;
        if !fork && ins[rel.to.as_str()] < 2 {
            continue;
        }
        let node = if fork { &rel.from } else { &rel.to };
        let shared: Vec<(usize, &Relationship)> = flows
            .iter()
            .copied()
            .filter(|(_, other)| (if fork { &other.from } else { &other.to }) == node)
            .collect();
        let horizontal = flows_right(scene, &shared);
        let Some(found) = branch(scene, slot, fork, horizontal, options) else {
            continue;
        };
        sides
            .entry((node.clone(), fork, found.horizontal, found.plus))
            .or_default()
            .push(found);
    }
    let mut routes = Vec::new();
    for ((node, fork, horizontal, plus), mut lines) in sides {
        let Some(node) = scene.diagram.element(&node) else {
            continue;
        };
        // The farthest line takes the outer port: nothing crosses.
        lines.sort_by(|a, b| {
            let far = |x: &Branch| if plus { x.level } else { -x.level };
            far(b).total_cmp(&far(a)).then(a.slot.cmp(&b.slot))
        });
        if !fork {
            lines.reverse();
        }
        let count = lines.len();
        let (lo, hi) = port_range(node, across_side(horizontal, plus), count);
        let mid = centre(node, horizontal).0;
        let step = if count > 1 {
            ((hi - lo) / (count - 1) as f64).min(options.edge_edge + 4.0)
        } else {
            0.0
        };
        for (i, line) in lines.iter().enumerate() {
            let at = mid + (i as f64 - (count - 1) as f64 / 2.0) * step;
            let rel = &scene.diagram.relationships[line.slot];
            let Some((from, to)) = scene.ends(rel) else {
                continue;
            };
            let other = if line.fork { to } else { from };
            let own = Span::of(node, horizontal);
            let far = Span::of(other, horizontal);
            let edge = if plus { own.c1 } else { own.c0 };
            let end = if line.fork { far.a0 } else { far.a1 };
            let across = (edge.min(line.level), edge.max(line.level));
            let along = (at.min(end), at.max(end));
            let blocked = scene.boxes().any(|el| {
                if el.id == from.id || el.id == to.id {
                    return false;
                }
                let s = Span::of(el, horizontal);
                let m = options.node_edge;
                let near = |a: (f64, f64), c: (f64, f64)| {
                    s.a0 - m < a.1 && s.a1 + m > a.0 && s.c0 - m < c.1 && s.c1 + m > c.0
                };
                near((at, at), across) || near(along, (line.level, line.level))
            });
            if !blocked && (end - at).abs() >= options.node_edge {
                routes.push((line.slot, vec![point(at, line.level, horizontal)]));
            }
        }
    }
    routes
}

/// The stored waypoints of the relationships of `batch` that this kind draws
/// itself: brackets for the skips and straight lines between facing ends. The
/// general router routes the others around them.
pub(super) fn routes(
    diagram: &Diagram,
    batch: &[usize],
    options: &LayoutOptions,
) -> Vec<(usize, Vec<Point>)> {
    if diagram.kind != DiagramKind::NeuralArchitecture {
        return Vec::new();
    }
    let scene = Scene::new(diagram);
    let wanted: BTreeSet<usize> = batch
        .iter()
        .copied()
        .filter(|slot| !diagram.relationships[*slot].locked)
        .collect();
    let mut found: Vec<(usize, Vec<Point>)> = plan(&scene, options, true)
        .into_iter()
        .filter(|bracket| wanted.contains(&bracket.slot))
        .map(|b| {
            let points = vec![
                point(b.at.0, b.lane, b.horizontal),
                point(b.at.1, b.lane, b.horizontal),
            ];
            (b.slot, points)
        })
        .collect();
    found.extend(
        branches(&scene, options)
            .into_iter()
            .filter(|(slot, _)| wanted.contains(slot)),
    );
    let taken: BTreeSet<usize> = found.iter().map(|(slot, _)| *slot).collect();
    for slot in wanted {
        if taken.contains(&slot) {
            continue;
        }
        if let Some(mid) = scene.straight(&diagram.relationships[slot], options) {
            found.push((slot, vec![mid]));
        }
    }
    found
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

/// A node of one level, seen along and across the flow.
#[derive(Debug, Clone, Default)]
struct Node {
    id: String,
    /// Size along the flow.
    along: f64,
    /// From the line the node sits on to its near and far edge across it.
    before: f64,
    after: f64,
    /// Room the skip lanes need beside the node: before it in a left to
    /// right flow, after it in a top to bottom one.
    room: f64,
}

/// A level laid out: positions of its nodes, from the start of the flow and
/// from the line of the main flow.
struct Level {
    along: f64,
    before: f64,
    after: f64,
    at: Vec<(String, f64, f64)>,
}

struct Placer<'a> {
    diagram: &'a Diagram,
    options: &'a LayoutOptions,
    lr: bool,
    /// Inner level and padding (start along, start across) of every container.
    inner: BTreeMap<String, (Level, f64, f64)>,
}

impl Placer<'_> {
    /// The node of this level that holds element `id`.
    fn lift(&self, level: &BTreeSet<&str>, id: &str) -> Option<String> {
        let mut cursor = self.diagram.element(id)?;
        for _ in 0..=self.diagram.elements.len() {
            if level.contains(cursor.id.as_str()) {
                return Some(cursor.id.clone());
            }
            cursor = self.diagram.element(cursor.parent.as_deref()?)?;
        }
        None
    }

    fn node(&mut self, el: &Element) -> Node {
        let children: Vec<String> = self
            .diagram
            .elements
            .iter()
            .filter(|child| child.parent.as_deref() == Some(el.id.as_str()))
            .map(|child| child.id.clone())
            .collect();
        let lr = self.lr;
        if children.is_empty() {
            let span = Span::of(el, lr);
            let c = centre(el, lr).1;
            return Node {
                id: el.id.clone(),
                along: span.a1 - span.a0,
                before: c - span.c0,
                after: span.c1 - c,
                room: 0.0,
            };
        }
        let level = self.level(&children);
        let pad = container_pad(self.options);
        let header = header_height(el.kind.as_str());
        let (mut start, across) = if lr {
            (pad, pad + header)
        } else {
            (pad + header, pad)
        };
        let mut along = level.along + start + pad;
        let mut before = level.before + across;
        let mut after = level.after + pad;
        let pill = crate::neural::repeat_pill(el).map_or(0.0, |(pill, _)| pill.w.ceil() + 8.0);
        let name = crate::text::text_width_bold(&el.name, 13.5).ceil();
        if lr {
            let title = name + pill + 48.0;
            if along < title {
                start += (title - along) / 2.0;
                along = title;
            }
        } else {
            // The flow comes in from the top, between the title and the pill.
            before = before.max(name + 24.0 + self.options.edge_edge);
            after = after.max(level.after + pill + 24.0);
        }
        // Lines that end at the container itself meet its centre.
        let linked = self
            .diagram
            .relationships
            .iter()
            .any(|rel| rel.from == el.id || rel.to == el.id);
        if linked {
            before = before.max(after);
            after = before;
        }
        let across = before - level.before;
        self.inner.insert(el.id.clone(), (level, start, across));
        Node {
            id: el.id.clone(),
            along,
            before,
            after,
            room: 0.0,
        }
    }

    fn level(&mut self, ids: &[String]) -> Level {
        let diagram = self.diagram;
        let level: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        let mut links: Vec<(String, String, &Relationship)> = Vec::new();
        let mut touched: BTreeSet<String> = BTreeSet::new();
        for rel in &diagram.relationships {
            let (from, to) = (self.lift(&level, &rel.from), self.lift(&level, &rel.to));
            touched.extend(from.iter().chain(to.iter()).cloned());
            if let (Some(from), Some(to)) = (from, to) {
                if from != to {
                    links.push((from, to, rel));
                }
            }
        }
        let mut nodes = Vec::new();
        let mut loose = Vec::new();
        for id in ids {
            let Some(el) = diagram.element(id) else {
                continue;
            };
            let node = self.node(el);
            if el.kind.as_str() != "note" && touched.contains(id) {
                nodes.push(node);
            } else {
                loose.push(node);
            }
        }
        let index: BTreeMap<&str, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let index: BTreeMap<String, usize> = index
            .into_iter()
            .map(|(id, i)| (id.to_owned(), i))
            .collect();
        let pair = |from: &str, to: &str| Some((*index.get(from)?, *index.get(to)?));
        // The flow orders the nodes. One without any flow follows its other
        // lines.
        let mut edges: BTreeSet<(usize, usize)> = links
            .iter()
            .filter(|(_, _, rel)| is_flow(rel))
            .filter_map(|(from, to, _)| pair(from, to))
            .collect();
        let in_flow: BTreeSet<usize> = edges.iter().flat_map(|(a, b)| [*a, *b]).collect();
        for (from, to, rel) in &links {
            if is_flow(rel) || rel.kind.as_str() == "nn_gradient" {
                continue;
            }
            if let Some((a, b)) = pair(from, to) {
                if !in_flow.contains(&a) || !in_flow.contains(&b) {
                    edges.insert((a, b));
                }
            }
        }
        let n = nodes.len();
        let edges = acyclic(n, &edges);
        let rank = ranks(n, &edges);
        // Skip lanes: the shorter span nearer the blocks.
        let mut skips: Vec<(usize, usize, usize)> = links
            .iter()
            .filter(|(_, _, rel)| rel.kind.as_str() == "nn_skip")
            .filter_map(|(from, to, _)| pair(from, to))
            .map(|(a, b)| (rank[a].min(rank[b]), rank[a].max(rank[b]), 0))
            .collect();
        skips.sort_by_key(|(lo, hi, _)| (hi - lo, *lo));
        for i in 0..skips.len() {
            let (lo, hi, _) = skips[i];
            skips[i].2 = skips[..i]
                .iter()
                .filter(|(a, b, _)| *a < hi && *b > lo)
                .map(|(_, _, lane)| lane + 1)
                .max()
                .unwrap_or(0);
        }
        for (i, node) in nodes.iter_mut().enumerate() {
            node.room = skips
                .iter()
                .filter(|(lo, hi, _)| *lo <= rank[i] && *hi >= rank[i])
                .map(|(_, _, lane)| stub(self.options) + *lane as f64 * lane_gap(self.options))
                .fold(0.0, f64::max);
        }
        let cross = self.across(&nodes, &edges, &rank);
        let lr = self.lr;
        // Columns along the flow, each gap wide enough for its labels.
        let columns = rank.iter().max().map_or(0, |r| r + 1);
        let mut width = vec![0.0_f64; columns];
        for (i, node) in nodes.iter().enumerate() {
            width[rank[i]] = width[rank[i]].max(node.along);
        }
        let mut gap = vec![self.options.node_node.max(RANK_GAP); columns];
        for (from, to, rel) in &links {
            let Some((a, b)) = pair(from, to) else {
                continue;
            };
            let (lo, hi) = (rank[a].min(rank[b]), rank[a].max(rank[b]));
            if rel.kind.as_str() != "nn_skip" && hi == lo + 1 {
                gap[lo] = gap[lo].max(label_extent(rel, self.lr) + 40.0);
            }
        }
        let mut start = vec![0.0; columns];
        for r in 1..columns {
            start[r] = start[r - 1] + width[r - 1] + gap[r - 1];
        }
        let mut along = (0..columns)
            .map(|r| start[r] + width[r])
            .fold(0.0, f64::max);
        let mut before = 0.0_f64;
        let mut after = 0.0_f64;
        let mut at = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            let a = start[rank[i]] + (width[rank[i]] - node.along) / 2.0;
            before = before.max(node.before - cross[i]);
            let lanes = if lr { 0.0 } else { node.room };
            after = after.max(node.after + lanes + cross[i]);
            at.push((node.id.clone(), a, cross[i]));
        }
        // Notes and nodes without lines wait in a row behind the drawing.
        let mut cursor = 0.0;
        let row = after + if at.is_empty() { 0.0 } else { BRANCH_GAP };
        for node in &loose {
            at.push((node.id.clone(), cursor, row + node.before));
            cursor += node.along + BRANCH_GAP;
            after = after.max(row + node.before + node.after);
            along = along.max(cursor - BRANCH_GAP);
        }
        Level {
            along,
            before,
            after,
            at,
        }
    }

    /// Where every node sits across the flow. A chain is one unit, so it stays
    /// on one line. Chains that start from the same places are stacked around
    /// their mean.
    fn across(&self, nodes: &[Node], edges: &BTreeSet<(usize, usize)>, rank: &[usize]) -> Vec<f64> {
        let n = nodes.len();
        let mut preds = vec![Vec::new(); n];
        let mut succs = vec![Vec::new(); n];
        for (a, b) in edges {
            preds[*b].push(*a);
            succs[*a].push(*b);
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| (rank[*i], *i));
        let mut chain_of = vec![0; n];
        let mut chains: Vec<Vec<usize>> = Vec::new();
        for &i in &order {
            match preds[i][..] {
                [p] if succs[p].len() == 1 => {
                    chain_of[i] = chain_of[p];
                    chains[chain_of[p]].push(i);
                }
                _ => {
                    chain_of[i] = chains.len();
                    chains.push(vec![i]);
                }
            }
        }
        // Chains with the same chains before them are siblings.
        let parents: Vec<BTreeSet<usize>> = chains
            .iter()
            .map(|chain| preds[chain[0]].iter().map(|p| chain_of[*p]).collect())
            .collect();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for c in 0..chains.len() {
            match groups.iter_mut().find(|g| parents[g[0]] == parents[c]) {
                Some(group) => group.push(c),
                None => groups.push(vec![c]),
            }
        }
        let ranks_of = |c: usize| {
            let chain = &chains[c];
            (rank[chain[0]], rank[chain[chain.len() - 1]])
        };
        // A chain far longer than the others is the main line.
        let main = |set: &[usize]| {
            let longest = set.iter().copied().max_by_key(|c| chains[*c].len())?;
            set.iter()
                .all(|c| *c == longest || chains[longest].len() > 2 * chains[*c].len())
                .then_some(longest)
        };
        let gap = self.options.node_node.max(BRANCH_GAP);
        // The room for the skip lanes is on one side only.
        let (near_room, far_room) = if self.lr { (1.0, 0.0) } else { (0.0, 1.0) };
        let near_of = |c: usize| {
            chains[c]
                .iter()
                .map(|i| nodes[*i].before + near_room * nodes[*i].room)
                .fold(0.0_f64, f64::max)
        };
        let far_of = |c: usize| {
            chains[c]
                .iter()
                .map(|i| nodes[*i].after + far_room * nodes[*i].room)
                .fold(0.0_f64, f64::max)
        };
        let mut line: Vec<Option<f64>> = vec![None; chains.len()];
        for group in &groups {
            let before: Vec<usize> = parents[group[0]].iter().copied().collect();
            let want = match main(&before) {
                Some(c) => line[c].unwrap_or(0.0),
                None => {
                    let sum: f64 = before.iter().filter_map(|c| line[*c]).sum();
                    sum / before.len().max(1) as f64
                }
            };
            let mut offset = vec![0.0; group.len()];
            for k in 1..group.len() {
                let (prev, this) = (group[k - 1], group[k]);
                offset[k] = offset[k - 1] + far_of(prev) + gap + near_of(this);
            }
            let centre = match main(group) {
                Some(c) => offset[group.iter().position(|g| *g == c).unwrap_or(0)],
                None => offset.iter().sum::<f64>() / group.len() as f64,
            };
            // Move the whole group clear of the chains placed before it.
            let clear = |shift: f64| {
                group.iter().zip(&offset).find_map(|(&c, &o)| {
                    let at = want + o - centre + shift;
                    let (r0, r1) = ranks_of(c);
                    let near = at - near_of(c);
                    let far = at + far_of(c);
                    (0..chains.len()).find_map(|other| {
                        let p = line[other]?;
                        let (s0, s1) = ranks_of(other);
                        let other_near = p - near_of(other);
                        let other_far = p + far_of(other);
                        (r0 <= s1
                            && s0 <= r1
                            && near < other_far + gap - 0.5
                            && other_near < far + gap - 0.5)
                            .then_some((other_far + gap - near, other_near - gap - far))
                    })
                })
            };
            let mut down = 0.0;
            while let Some((step, _)) = clear(down) {
                down += step;
            }
            let mut up = 0.0;
            while let Some((_, step)) = clear(up) {
                up += step;
            }
            let shift = if -up < down { up } else { down };
            for (&c, &o) in group.iter().zip(&offset) {
                line[c] = Some(want + o - centre + shift);
            }
        }
        (0..n).map(|i| line[chain_of[i]].unwrap_or(0.0)).collect()
    }

    /// Writes the positions of a level whose flow starts at `along` and runs
    /// on the line `across`.
    fn write(&self, level: &Level, along: f64, across: f64, out: &mut Diagram) {
        for (id, a, c) in &level.at {
            let Some(slot) = out.elements.iter().position(|el| el.id == *id) else {
                continue;
            };
            let (a, c) = ((along + a).round(), across + c);
            if let Some((inner, start, side)) = self.inner.get(id) {
                let pad = container_pad(self.options);
                let size_along = inner.along + start + pad;
                let near = c - inner.before - side;
                let size_across = inner.before + side + (inner.after + pad).max(0.0);
                let el = &mut out.elements[slot];
                if self.lr {
                    (el.x, el.y) = (a, near);
                    (el.width, el.height) = (size_along, size_across);
                } else {
                    (el.x, el.y) = (near, a);
                    (el.width, el.height) = (size_across, size_along);
                }
                self.write(inner, a + start, c, out);
            } else {
                let el = &mut out.elements[slot];
                let offset = centre(el, self.lr).1 - Span::of(el, self.lr).c0;
                if self.lr {
                    (el.x, el.y) = (a, c - offset);
                } else {
                    (el.x, el.y) = (c - offset, a);
                }
            }
        }
    }
}

/// The edges without those that close a cycle.
fn acyclic(n: usize, edges: &BTreeSet<(usize, usize)>) -> BTreeSet<(usize, usize)> {
    let mut state = vec![0u8; n];
    let mut kept = BTreeSet::new();
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, false)];
        while let Some((node, done)) = stack.pop() {
            if done {
                state[node] = 2;
                continue;
            }
            if state[node] != 0 {
                continue;
            }
            state[node] = 1;
            stack.push((node, true));
            for &(_, next) in edges.range((node, 0)..(node + 1, 0)) {
                if state[next] != 1 {
                    kept.insert((node, next));
                    stack.push((next, false));
                }
            }
        }
    }
    kept
}

/// Longest path layering. A source moves next to its first successor.
fn ranks(n: usize, edges: &BTreeSet<(usize, usize)>) -> Vec<usize> {
    let mut rank = vec![0; n];
    for _ in 0..n {
        for &(a, b) in edges {
            rank[b] = rank[b].max(rank[a] + 1);
        }
    }
    for i in 0..n {
        if edges.iter().any(|(_, b)| *b == i) {
            continue;
        }
        let next = edges
            .iter()
            .filter(|(a, _)| *a == i)
            .map(|(_, b)| rank[*b])
            .min();
        if let Some(next) = next {
            rank[i] = next - 1;
        }
    }
    rank
}

/// Raises the near side of the containers whose title or border a bracket
/// would hit.
fn make_room(diagram: &mut Diagram, options: &LayoutOptions, lr: bool) {
    let scene = Scene::new(diagram);
    let lanes: Vec<(f64, f64, f64)> = plan(&scene, options, false)
        .iter()
        .filter(|b| b.horizontal == lr && !b.plus)
        .map(|b| (b.extent().0, b.extent().1, b.lane))
        .collect();
    let containers: BTreeSet<String> = scene.containers.iter().map(|id| (*id).to_owned()).collect();
    for el in &mut diagram.elements {
        if !containers.contains(&el.id) {
            continue;
        }
        let band = if lr {
            header_height(el.kind.as_str())
        } else {
            0.0
        };
        let span = Span::of(el, lr);
        let near = lanes
            .iter()
            .filter(|(lo, hi, c)| {
                span.a0 < *hi && span.a1 > *lo && *c < span.c1 && *c > span.c0 - 4.0 * stub(options)
            })
            .map(|(_, _, c)| c - options.edge_edge - 4.0 - band)
            .fold(span.c0, f64::min);
        let grow = span.c0 - near;
        if lr {
            el.y -= grow;
            el.height += grow;
        } else {
            el.x -= grow;
            el.width += grow;
        }
    }
}

/// Places and routes a neural architecture.
pub(super) fn layout(diagram: &mut Diagram, options: &LayoutOptions, direction: LayoutDirection) {
    let lr = direction == LayoutDirection::LeftToRight;
    let top: Vec<String> = diagram
        .elements
        .iter()
        .filter(|el| {
            el.parent
                .as_deref()
                .is_none_or(|parent| diagram.element(parent).is_none())
        })
        .map(|el| el.id.clone())
        .collect();
    let corner = |pick: fn(&Element) -> f64| {
        let low = diagram
            .elements
            .iter()
            .map(pick)
            .fold(f64::INFINITY, f64::min);
        if low.is_finite() {
            low.round()
        } else {
            40.0
        }
    };
    let (x, y) = (corner(|el| el.x), corner(|el| el.y));
    let source = diagram.clone();
    let mut placer = Placer {
        diagram: &source,
        options,
        lr,
        inner: BTreeMap::new(),
    };
    let level = placer.level(&top);
    let (along, across) = if lr { (x, y) } else { (y, x) };
    placer.write(&level, along, (across + level.before).round(), diagram);
    make_room(diagram, options, lr);
    let slots: Vec<usize> = (0..diagram.relationships.len())
        .filter(|slot| !diagram.relationships[*slot].locked)
        .collect();
    for slot in &slots {
        diagram.relationships[*slot].waypoints = Vec::new();
    }
    for (slot, points) in routing::route_batch(diagram, &slots, None, options) {
        diagram.relationships[slot].waypoints = points;
    }
}
