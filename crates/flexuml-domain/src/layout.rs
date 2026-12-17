//! Pure, deterministic layout guardrails and automatic layout.
//!
//! The guardrails protect collaboration between humans and AI agents:
//!
//! * nodes never overlap each other and keep at least `node_node` apart;
//! * relationships keep `node_edge` clear of unrelated nodes;
//! * parallel relationship segments never overlap or run closer than
//!   `edge_edge` (orthogonal crossings are allowed);
//! * background layers (`system_boundary`, `partition`, `fragment`,
//!   `timing_lifeline`), children with a `parent` and `port` elements placed on
//!   a container border are exempt from node/node and node/edge checks.
//!
//! Default margins are 24 (node-node), 16 (node-edge) and 12 (edge-edge).

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::find_element;
use crate::model::{Diagram, Element, Point, Relationship};

/// Layout guardrail margins in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutOptions {
    pub node_node: f64,
    pub node_edge: f64,
    pub edge_edge: f64,
    /// Include elements without relationships in the report.
    pub include_isolated: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            node_node: 24.0,
            node_edge: 16.0,
            edge_edge: 12.0,
            include_isolated: true,
        }
    }
}

impl LayoutOptions {
    pub fn with_margins(node_node: f64, node_edge: f64, edge_edge: f64) -> Self {
        Self {
            node_node: node_node.max(0.0),
            node_edge: node_edge.max(0.0),
            edge_edge: edge_edge.max(0.0),
            include_isolated: true,
        }
    }

    pub fn without_isolated(mut self) -> Self {
        self.include_isolated = false;
        self
    }
}

/// Automatic layout flow direction for structural diagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutDirection {
    LeftToRight,
    TopToBottom,
}

impl LayoutDirection {
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "left-to-right" | "lr" | "horizontal" => Some(Self::LeftToRight),
            "top-to-bottom" | "tb" | "vertical" => Some(Self::TopToBottom),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::LeftToRight => "left-to-right",
            Self::TopToBottom => "top-to-bottom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutIssueKind {
    NodeOverlap,
    NodeTooClose,
    EdgeNearNode,
    EdgeOverlap,
    EdgeTooClose,
    IsolatedElement,
}

impl LayoutIssueKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::NodeOverlap => "node_overlap",
            Self::NodeTooClose => "node_too_close",
            Self::EdgeNearNode => "edge_near_node",
            Self::EdgeOverlap => "edge_overlap",
            Self::EdgeTooClose => "edge_too_close",
            Self::IsolatedElement => "isolated_element",
        }
    }

    /// True for problems that can be caused by moving a single element.
    pub fn is_geometric(self) -> bool {
        !matches!(self, Self::IsolatedElement)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutIssue {
    pub kind: LayoutIssueKind,
    pub message: String,
    pub elements: Vec<String>,
    pub relationships: Vec<String>,
}

impl LayoutIssue {
    fn new(
        kind: LayoutIssueKind,
        message: impl Into<String>,
        elements: Vec<String>,
        relationships: Vec<String>,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            elements,
            relationships,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn of(element: &Element) -> Self {
        Self {
            x: element.x,
            y: element.y,
            w: element.width.max(0.0),
            h: element.height.max(0.0),
        }
    }

    fn right(self) -> f64 {
        self.x + self.w
    }

    fn bottom(self) -> f64 {
        self.y + self.h
    }

    fn center(self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn inflate(self, margin: f64) -> Self {
        Self {
            x: self.x - margin,
            y: self.y - margin,
            w: self.w + margin * 2.0,
            h: self.h + margin * 2.0,
        }
    }
}

fn finite(value: f64) -> bool {
    value.is_finite()
}

fn is_exempt_element(element: &Element) -> bool {
    if element.parent.is_some() || element.kind.as_str() == "port" {
        return true;
    }
    find_element(element.kind.as_str())
        .map(|spec| spec.back_layer)
        .unwrap_or(false)
}

fn is_message(rel: &Relationship) -> bool {
    rel.kind.as_str().starts_with("message_")
}

fn is_back_kind(kind: &str) -> bool {
    find_element(kind)
        .map(|spec| spec.back_layer)
        .unwrap_or(false)
}

/// Rectangles overlap or are closer than `margin`. Returns overlap/clearance.
fn rect_relation(a: Rect, b: Rect) -> RectRelation {
    let gap_x = (a.x - b.right()).max(b.x - a.right());
    let gap_y = (a.y - b.bottom()).max(b.y - a.bottom());
    if gap_x < 0.0 && gap_y < 0.0 {
        return RectRelation::Overlap;
    }
    let dx = gap_x.max(0.0);
    let dy = gap_y.max(0.0);
    RectRelation::Clearance((dx * dx + dy * dy).sqrt())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RectRelation {
    Overlap,
    Clearance(f64),
}

/// Boundary anchor of an element toward a target point (matches the renderer
/// for rectangles, ellipses, diamonds and actors closely enough for the
/// guardrails).
fn anchor_point(element: &Element, target: Point) -> Point {
    let rect = Rect::of(element);
    let c = rect.center();
    let dx = target.x - c.x;
    let dy = target.y - c.y;
    if dx.abs() < 0.001 && dy.abs() < 0.001 {
        return c;
    }
    let hw = (rect.w / 2.0).max(1.0);
    let hh = (rect.h / 2.0).max(1.0);
    match element.kind.as_str() {
        "decision_node" | "merge_node" => {
            let t = 1.0 / (dx.abs() / hw + dy.abs() / hh);
            Point::new(c.x + dx * t, c.y + dy * t)
        }
        "actor" => {
            let box_h = rect.h.min(72.0);
            let cy = rect.y + 12.0 + box_h / 2.0;
            let dx2 = target.x - c.x;
            let dy2 = target.y - cy;
            if dx2.abs() < 0.001 && dy2.abs() < 0.001 {
                return Point::new(c.x, cy);
            }
            let t = boundary_t(hw, box_h / 2.0, dx2, dy2);
            Point::new(c.x + dx2 * t, cy + dy2 * t)
        }
        _ => {
            let t = boundary_t(hw, hh, dx, dy);
            Point::new(c.x + dx * t, c.y + dy * t)
        }
    }
}

fn boundary_t(hw: f64, hh: f64, dx: f64, dy: f64) -> f64 {
    let tx = if dx.abs() < f64::EPSILON {
        f64::INFINITY
    } else {
        hw / dx.abs()
    };
    let ty = if dy.abs() < f64::EPSILON {
        f64::INFINITY
    } else {
        hh / dy.abs()
    };
    tx.min(ty)
}

fn orthogonal_route(start: Point, end: Point) -> Vec<Point> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    if dx.abs() < 10.0 {
        let mid = (start.x + end.x) / 2.0;
        return vec![start, Point::new(mid, start.y), Point::new(mid, end.y), end];
    }
    if dy.abs() < 10.0 {
        let mid = (start.y + end.y) / 2.0;
        return vec![start, Point::new(start.x, mid), Point::new(end.x, mid), end];
    }
    if dx.abs() >= dy.abs() {
        let mid = (start.x + end.x) / 2.0;
        vec![start, Point::new(mid, start.y), Point::new(mid, end.y), end]
    } else {
        let mid = (start.y + end.y) / 2.0;
        vec![start, Point::new(start.x, mid), Point::new(end.x, mid), end]
    }
}

/// Computes the polyline used to draw a relationship, including optional
/// user-defined waypoints. The renderer mirrors this logic.
pub fn relationship_points(diagram: &Diagram, rel: &Relationship) -> Vec<Point> {
    let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) else {
        return Vec::new();
    };
    if rel.from == rel.to {
        let r = Rect::of(from);
        let x0 = r.right();
        let y0 = r.y + r.h * 0.32;
        let top = r.y - 6.0;
        return vec![
            Point::new(x0, y0),
            Point::new(x0 + 42.0, y0),
            Point::new(x0 + 42.0, top),
            Point::new(r.x + r.w * 0.62, top),
        ];
    }
    if !rel.waypoints.is_empty() {
        let first = rel.waypoints[0];
        let last = rel.waypoints[rel.waypoints.len() - 1];
        let start = anchor_point(from, first);
        let end = anchor_point(to, last);
        let mut points = Vec::with_capacity(rel.waypoints.len() + 2);
        points.push(start);
        points.extend(rel.waypoints.iter().copied());
        points.push(end);
        return points;
    }
    let cf = Rect::of(from).center();
    let ct = Rect::of(to).center();
    let start = anchor_point(from, ct);
    let end = anchor_point(to, cf);
    orthogonal_route(start, end)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

const DIR_RIGHT: usize = 0;
const DIR_DOWN: usize = 1;
const DIR_LEFT: usize = 2;
const DIR_UP: usize = 3;

fn outward_dir(side: Side) -> usize {
    match side {
        Side::Left => DIR_LEFT,
        Side::Right => DIR_RIGHT,
        Side::Top => DIR_UP,
        Side::Bottom => DIR_DOWN,
    }
}

fn inward_dir(side: Side) -> usize {
    match side {
        Side::Left => DIR_RIGHT,
        Side::Right => DIR_LEFT,
        Side::Top => DIR_DOWN,
        Side::Bottom => DIR_UP,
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
    match side {
        Side::Left => anchor_point(
            element,
            Point::new(anchor_x - (rect.w.max(100.0) * 10.0 + 1000.0), anchor_y),
        ),
        Side::Right => anchor_point(
            element,
            Point::new(anchor_x + (rect.w.max(100.0) * 10.0 + 1000.0), anchor_y),
        ),
        Side::Top => anchor_point(
            element,
            Point::new(anchor_x, anchor_y - (rect.h.max(100.0) * 10.0 + 1000.0)),
        ),
        Side::Bottom => anchor_point(
            element,
            Point::new(anchor_x, anchor_y + (rect.h.max(100.0) * 10.0 + 1000.0)),
        ),
    }
}

fn simplify_path(points: Vec<Point>) -> Vec<Point> {
    let mut dedup: Vec<Point> = Vec::new();
    for point in points {
        if let Some(last) = dedup.last() {
            if (last.x - point.x).abs() < 0.01 && (last.y - point.y).abs() < 0.01 {
                continue;
            }
        }
        dedup.push(point);
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out = vec![dedup[0]];
    for index in 1..dedup.len() - 1 {
        let prev = *out.last().unwrap();
        let current = dedup[index];
        let next = dedup[index + 1];
        let collinear = ((prev.x - current.x).abs() < 0.01 && (current.x - next.x).abs() < 0.01)
            || ((prev.y - current.y).abs() < 0.01 && (current.y - next.y).abs() < 0.01);
        if !collinear {
            out.push(current);
        }
    }
    out.push(*dedup.last().unwrap());
    out
}

fn segment_conflicts_routes(
    a: Point,
    b: Point,
    existing: &[(Point, Point)],
    edge_margin: f64,
) -> bool {
    existing
        .iter()
        .any(|(c, d)| parallel_segment_violation(a, b, *c, *d, edge_margin).is_some())
}

fn segment_hits_any(
    a: Point,
    b: Point,
    obstacles: &[Rect],
    source_shrunk: Option<Rect>,
    target_shrunk: Option<Rect>,
) -> bool {
    if obstacles
        .iter()
        .any(|rect| segment_intersects_rect(a, b, *rect))
    {
        return true;
    }
    if let Some(rect) = source_shrunk {
        if segment_intersects_rect(a, b, rect) {
            return true;
        }
    }
    if let Some(rect) = target_shrunk {
        if segment_intersects_rect(a, b, rect) {
            return true;
        }
    }
    false
}

fn coord_index(coords: &[f64], value: f64) -> Option<usize> {
    coords
        .iter()
        .position(|candidate| (candidate - value).abs() < 0.05)
}

fn next_coord_index(
    ix: usize,
    iy: usize,
    dir: usize,
    nx: usize,
    ny: usize,
) -> Option<(usize, usize)> {
    match dir {
        DIR_RIGHT if ix + 1 < nx => Some((ix + 1, iy)),
        DIR_LEFT if ix > 0 => Some((ix - 1, iy)),
        DIR_DOWN if iy + 1 < ny => Some((ix, iy + 1)),
        DIR_UP if iy > 0 => Some((ix, iy - 1)),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
struct RouteHeap {
    cost: f64,
    state: usize,
}

impl PartialEq for RouteHeap {
    fn eq(&self, other: &Self) -> bool {
        self.cost.total_cmp(&other.cost) == std::cmp::Ordering::Equal && self.state == other.state
    }
}

impl Eq for RouteHeap {}

impl PartialOrd for RouteHeap {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RouteHeap {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Reverse ordering for a min-heap; deterministic tie-break on state.
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.state.cmp(&self.state))
    }
}

/// Computes an obstacle-avoiding orthogonal route between two elements,
/// respecting node-edge and parallel edge-edge margins. Returns `None` when
/// no route is possible (the caller falls back to the simple orthogonal route).
fn route_between(
    from: &Element,
    to: &Element,
    obstacles_raw: &[Rect],
    existing: &[(Point, Point)],
    options: &LayoutOptions,
) -> Option<Vec<Point>> {
    let grid_margin = options.node_edge + 1.0;
    let check_margin = options.node_edge + 0.25;
    let edge_grid_gap = options.edge_edge + 2.0;
    let edge_check_margin = options.edge_edge + 1.0;

    let obstacles: Vec<Rect> = obstacles_raw
        .iter()
        .map(|rect| rect.inflate(check_margin))
        .collect();
    let inflated: Vec<Rect> = obstacles_raw
        .iter()
        .map(|rect| rect.inflate(grid_margin))
        .collect();

    let from_rect = Rect::of(from);
    let to_rect = Rect::of(to);
    let shrink = |rect: Rect| -> Option<Rect> {
        if rect.w > 4.0 && rect.h > 4.0 {
            Some(Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                w: rect.w - 4.0,
                h: rect.h - 4.0,
            })
        } else {
            None
        }
    };
    let source_shrunk = shrink(from_rect);
    let target_shrunk = shrink(to_rect);

    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for rect in &inflated {
        xs.push(rect.x);
        xs.push(rect.right());
        ys.push(rect.y);
        ys.push(rect.bottom());
    }
    for element in [from, to] {
        for side in SIDES {
            let point = side_point(element, side);
            xs.push(point.x);
            ys.push(point.y);
            match side {
                Side::Left => xs.push(point.x - grid_margin),
                Side::Right => xs.push(point.x + grid_margin),
                Side::Top => ys.push(point.y - grid_margin),
                Side::Bottom => ys.push(point.y + grid_margin),
            }
        }
        let rect = Rect::of(element);
        xs.push(rect.x);
        xs.push(rect.right());
        ys.push(rect.y);
        ys.push(rect.bottom());
    }
    for (a, b) in existing {
        xs.push(a.x);
        xs.push(b.x);
        ys.push(a.y);
        ys.push(b.y);
        if (a.y - b.y).abs() < 0.5 {
            ys.push(a.y - edge_grid_gap);
            ys.push(a.y + edge_grid_gap);
        } else if (a.x - b.x).abs() < 0.5 {
            xs.push(a.x - edge_grid_gap);
            xs.push(a.x + edge_grid_gap);
        }
    }
    // Bounds around everything so routing around the outside is always available.
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return None;
    }
    let outer = grid_margin * 2.0 + edge_grid_gap;
    xs.push(min_x - outer);
    xs.push(max_x + outer);
    ys.push(min_y - outer);
    ys.push(max_y + outer);
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    ys.sort_by(|a, b| a.total_cmp(b));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let nx = xs.len();
    let ny = ys.len();
    let state_count = nx * ny * 4;
    // Note: state index layout: ((ix * ny + iy) * 4 + dir).
    let state_of = |ix: usize, iy: usize, dir: usize| (ix * ny + iy) * 4 + dir;

    let source_points: Vec<(Side, Point, usize, usize)> = SIDES
        .iter()
        .filter_map(|side| {
            let point = side_point(from, *side);
            let ix = coord_index(&xs, point.x)?;
            let iy = coord_index(&ys, point.y)?;
            Some((*side, point, ix, iy))
        })
        .collect();
    let target_points: Vec<(Side, Point, usize, usize)> = SIDES
        .iter()
        .filter_map(|side| {
            let point = side_point(to, *side);
            let ix = coord_index(&xs, point.x)?;
            let iy = coord_index(&ys, point.y)?;
            Some((*side, point, ix, iy))
        })
        .collect();

    let mut dist = vec![f64::INFINITY; state_count];
    let mut parent = vec![usize::MAX; state_count];
    let mut parent_seed = vec![usize::MAX; state_count];
    let mut heap: std::collections::BinaryHeap<RouteHeap> = std::collections::BinaryHeap::new();

    // Seed moves: leave each source side perpendicularly outwards.
    for (side, point, ix, iy) in &source_points {
        let dir = outward_dir(*side);
        let Some((nix, niy)) = next_coord_index(*ix, *iy, dir, nx, ny) else {
            continue;
        };
        let next = Point::new(xs[nix], ys[niy]);
        if segment_hits_any(*point, next, &obstacles, source_shrunk, target_shrunk)
            || segment_conflicts_routes(*point, next, existing, edge_check_margin)
        {
            continue;
        }
        let length = (next.x - point.x).abs() + (next.y - point.y).abs();
        let state = state_of(nix, niy, dir);
        if length < dist[state] {
            dist[state] = length;
            parent[state] = usize::MAX;
            parent_seed[state] = *side as usize;
            heap.push(RouteHeap {
                cost: length,
                state,
            });
        }
    }

    let mut best_end: Option<(f64, usize, Side, Point)> = None;
    let mut expanded_limit = 0usize;
    while let Some(item) = heap.pop() {
        if item.cost > dist[item.state] + 1e-9 {
            continue;
        }
        expanded_limit += 1;
        if expanded_limit > 200_000 {
            break;
        }
        let state = item.state;
        let dir = state % 4;
        let cell = state / 4;
        let ix = cell / ny;
        let iy = cell % ny;
        let point = Point::new(xs[ix], ys[iy]);
        // Check whether we've arrived at a target side from outside.
        for (side, target_point, tix, tiy) in &target_points {
            if *tix == ix && *tiy == iy && dir == inward_dir(*side) {
                let candidate = (item.cost, state, *side, *target_point);
                if best_end
                    .as_ref()
                    .map(|(cost, ..)| candidate.0 < *cost)
                    .unwrap_or(true)
                {
                    best_end = Some(candidate);
                }
            }
        }
        if let Some((best_cost, ..)) = best_end {
            if item.cost >= best_cost {
                break;
            }
        }
        for ndir in 0..4 {
            if ndir == ((dir + 2) % 4) {
                continue;
            }
            let Some((nix, niy)) = next_coord_index(ix, iy, ndir, nx, ny) else {
                continue;
            };
            let next = Point::new(xs[nix], ys[niy]);
            if segment_hits_any(point, next, &obstacles, source_shrunk, target_shrunk) {
                continue;
            }
            if segment_conflicts_routes(point, next, existing, edge_check_margin) {
                continue;
            }
            let length = (next.x - point.x).abs() + (next.y - point.y).abs();
            if length < 0.01 {
                continue;
            }
            let bend = if ndir != dir { 30.0 } else { 0.0 };
            let cost = item.cost + length + bend;
            let next_state = state_of(nix, niy, ndir);
            if cost < dist[next_state] - 1e-9 {
                dist[next_state] = cost;
                parent[next_state] = state;
                parent_seed[next_state] = usize::MAX;
                heap.push(RouteHeap {
                    cost,
                    state: next_state,
                });
            }
        }
    }

    let (_, end_state, end_side, end_point) = best_end?;
    // Reconstruct states from end to seed.
    let mut chain: Vec<usize> = Vec::new();
    let mut cursor = end_state;
    let mut guard = 0usize;
    while cursor != usize::MAX && guard < state_count + 8 {
        chain.push(cursor);
        if parent[cursor] == usize::MAX {
            break;
        }
        cursor = parent[cursor];
        guard += 1;
    }
    let seed_state = *chain.last()?;
    let seed_side =
        SIDES
            .get(parent_seed[seed_state])
            .copied()
            .unwrap_or(if end_side == Side::Left {
                Side::Right
            } else {
                Side::Left
            });
    let start_point = side_point(from, seed_side);
    let mut points: Vec<Point> = vec![start_point];
    for state in chain.iter().rev() {
        let cell = *state / 4;
        let ix = cell / ny;
        let iy = cell % ny;
        points.push(Point::new(xs[ix], ys[iy]));
    }
    // Ensure the final boundary anchor is included.
    if let Some(last) = points.last() {
        if (last.x - end_point.x).abs() > 0.05 || (last.y - end_point.y).abs() > 0.05 {
            points.push(end_point);
        }
    }
    let simplified = simplify_path(points);
    if simplified.len() < 2 {
        return None;
    }
    // Drop the first/last (boundary anchor) points: waypoints are interior vertices.
    let mut interior: Vec<Point> = simplified[1..simplified.len() - 1].to_vec();
    if interior.is_empty() {
        let a = simplified[0];
        let b = simplified[simplified.len() - 1];
        interior.push(Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
    }
    Some(interior)
}

fn route_structural_relationships(diagram: &mut Diagram, options: &LayoutOptions) {
    let obstacle_ids: BTreeSet<String> = diagram
        .elements
        .iter()
        .filter(|element| !is_exempt_element(element))
        .map(|element| element.id.clone())
        .collect();
    let obstacles: Vec<(String, Rect)> = diagram
        .elements
        .iter()
        .filter(|element| obstacle_ids.contains(&element.id))
        .filter(|element| {
            finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
        })
        .map(|element| (element.id.clone(), Rect::of(element)))
        .collect();
    let total = diagram.relationships.len();
    for index in 0..total {
        let rel = diagram.relationships[index].clone();
        if rel.from == rel.to {
            continue;
        }
        let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) else {
            continue;
        };
        if from.locked && to.locked {
            // Still route for the current positions, but never move locked nodes.
        }
        let local_obstacles: Vec<Rect> = obstacles
            .iter()
            .filter(|(id, _)| {
                id != &rel.from
                    && id != &rel.to
                    && !is_ancestor_element(diagram, id, &rel.from)
                    && !is_ancestor_element(diagram, id, &rel.to)
            })
            .map(|(_, rect)| *rect)
            .collect();
        let mut existing: Vec<(Point, Point)> = Vec::new();
        for prev in &diagram.relationships[..index] {
            if prev.from == rel.from
                || prev.from == rel.to
                || prev.to == rel.from
                || prev.to == rel.to
            {
                continue;
            }
            let points = relationship_points(diagram, prev);
            for pair in points.windows(2) {
                if segment_length(pair[0], pair[1]) > 0.5 {
                    existing.push((pair[0], pair[1]));
                }
            }
        }
        let from = from.clone();
        let to = to.clone();
        if let Some(waypoints) = route_between(&from, &to, &local_obstacles, &existing, options) {
            diagram.relationships[index].waypoints = waypoints;
        } else {
            diagram.relationships[index].waypoints.clear();
        }
    }
}

fn segment_intersects_rect(a: Point, b: Point, rect: Rect) -> bool {
    // Liang-Barsky clipping.
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0: f64 = 0.0;
    let mut t1: f64 = 1.0;
    let checks = [
        (-dx, a.x - rect.x),
        (dx, rect.right() - a.x),
        (-dy, a.y - rect.y),
        (dy, rect.bottom() - a.y),
    ];
    for (p, q) in checks {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    t0 <= t1
}

fn segment_length(a: Point, b: Point) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// Parallel segments overlapping in projection and closer than `margin`.
/// Returns overlap distance if they are collinear (overlap) or perpendicular
/// distance when they are merely too close. Non-parallel (crossing) segments
/// return `None`.
fn parallel_segment_violation(
    a1: Point,
    a2: Point,
    b1: Point,
    b2: Point,
    margin: f64,
) -> Option<(bool, f64)> {
    let la = segment_length(a1, a2);
    let lb = segment_length(b1, b2);
    if la < 1.0 || lb < 1.0 {
        return None;
    }
    let ux = (a2.x - a1.x) / la;
    let uy = (a2.y - a1.y) / la;
    let cross = ux * (b2.y - b1.y) - uy * (b2.x - b1.x);
    if cross.abs() > lb * 0.03 {
        return None;
    }
    let orient = (b2.x - b1.x) * ux + (b2.y - b1.y) * uy;
    let dir = if orient < 0.0 { -1.0 } else { 1.0 };
    let bx = (b2.x - b1.x) / lb * dir;
    let by = (b2.y - b1.y) / lb * dir;
    if (ux - bx).abs() > 0.03 || (uy - by).abs() > 0.03 {
        return None;
    }
    let project = |p: Point| (p.x - a1.x) * ux + (p.y - a1.y) * uy;
    let b_start = project(if orient < 0.0 { b2 } else { b1 });
    let b_end = project(if orient < 0.0 { b1 } else { b2 });
    let overlap = b_end.min(la) - b_start.max(0.0);
    if overlap <= 4.0 {
        return None;
    }
    // Perpendicular distance from b1 to line a.
    let perp = ((b1.x - a1.x) * -uy + (b1.y - a1.y) * ux).abs();
    if perp <= 1.5 {
        Some((true, perp))
    } else if perp < margin {
        Some((false, perp))
    } else {
        None
    }
}

fn segments_of(points: &[Point]) -> Vec<(Point, Point)> {
    let mut segments = Vec::new();
    for pair in points.windows(2) {
        if segment_length(pair[0], pair[1]) > 0.5 {
            segments.push((pair[0], pair[1]));
        }
    }
    segments
}

fn is_ancestor_element(diagram: &Diagram, ancestor: &str, descendant: &str) -> bool {
    let mut cursor = descendant;
    let mut guard = 0usize;
    while guard < diagram.elements.len() + 1 {
        guard += 1;
        let Some(element) = diagram.element(cursor) else {
            return false;
        };
        let Some(parent) = element.parent.as_deref() else {
            return false;
        };
        if parent == ancestor {
            return true;
        }
        cursor = parent;
    }
    false
}

/// Runs the layout guardrails and returns every issue found, in deterministic
/// order.
pub fn check_layout(diagram: &Diagram, options: &LayoutOptions) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();

    let active: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| {
            !is_exempt_element(element)
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
        })
        .collect();

    // Node / node spacing.
    for i in 0..active.len() {
        for j in (i + 1)..active.len() {
            let a = active[i];
            let b = active[j];
            match rect_relation(Rect::of(a), Rect::of(b)) {
                RectRelation::Overlap => issues.push(LayoutIssue::new(
                    LayoutIssueKind::NodeOverlap,
                    format!(
                        "elements `{}` ({}) and `{}` ({}) overlap",
                        a.id, a.name, b.id, b.name
                    ),
                    vec![a.id.clone(), b.id.clone()],
                    Vec::new(),
                )),
                RectRelation::Clearance(distance) if distance < options.node_node => {
                    issues.push(LayoutIssue::new(
                        LayoutIssueKind::NodeTooClose,
                        format!(
                            "elements `{}` and `{}` are {:.1} apart (minimum {:.1})",
                            a.id, b.id, distance, options.node_node
                        ),
                        vec![a.id.clone(), b.id.clone()],
                        Vec::new(),
                    ));
                }
                _ => {}
            }
        }
    }

    // Routed relationships for non-message kinds (sequence messages are laid
    // out by the renderer on fixed rows).
    let routed: Vec<(&Relationship, Vec<Point>)> = diagram
        .relationships
        .iter()
        .filter(|rel| !(diagram.kind == crate::catalog::DiagramKind::Sequence && is_message(rel)))
        .filter_map(|rel| {
            let points = relationship_points(diagram, rel);
            if points.len() >= 2 {
                Some((rel, points))
            } else {
                None
            }
        })
        .collect();

    // Node / edge spacing.
    for (rel, points) in &routed {
        let segments = segments_of(points);
        if segments.is_empty() {
            continue;
        }
        for element in &active {
            if element.id == rel.from || element.id == rel.to {
                continue;
            }
            if is_ancestor_element(diagram, &element.id, &rel.from)
                || is_ancestor_element(diagram, &element.id, &rel.to)
            {
                continue;
            }
            let zone = Rect::of(element).inflate(options.node_edge);
            if segments
                .iter()
                .any(|(a, b)| segment_intersects_rect(*a, *b, zone))
            {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeNearNode,
                    format!(
                        "relationship `{}` is closer than {:.1} to element `{}`",
                        rel.id, options.node_edge, element.id
                    ),
                    vec![element.id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }

    // Edge / edge parallel overlap and spacing. Crossing edges are allowed.
    for i in 0..routed.len() {
        for j in (i + 1)..routed.len() {
            let (ra, pa) = &routed[i];
            let (rb, pb) = &routed[j];
            if ra.from == rb.from || ra.from == rb.to || ra.to == rb.from || ra.to == rb.to {
                continue;
            }
            let seg_a = segments_of(pa);
            let seg_b = segments_of(pb);
            let mut reported = false;
            for (a1, a2) in &seg_a {
                for (b1, b2) in &seg_b {
                    if reported {
                        break;
                    }
                    if let Some((overlap, distance)) =
                        parallel_segment_violation(*a1, *a2, *b1, *b2, options.edge_edge)
                    {
                        if overlap {
                            issues.push(LayoutIssue::new(
                                LayoutIssueKind::EdgeOverlap,
                                format!(
                                    "relationships `{}` and `{}` overlap along the same route",
                                    ra.id, rb.id
                                ),
                                Vec::new(),
                                vec![ra.id.clone(), rb.id.clone()],
                            ));
                        } else {
                            issues.push(LayoutIssue::new(
                                LayoutIssueKind::EdgeTooClose,
                                format!(
                                    "relationships `{}` and `{}` run {:.1} apart (minimum {:.1})",
                                    ra.id, rb.id, distance, options.edge_edge
                                ),
                                Vec::new(),
                                vec![ra.id.clone(), rb.id.clone()],
                            ));
                        }
                        reported = true;
                    }
                }
            }
        }
    }

    if options.include_isolated {
        for element in &active {
            let connected = diagram
                .relationships
                .iter()
                .any(|rel| rel.from == element.id || rel.to == element.id);
            if !connected && !contains_other_element(diagram, element) {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::IsolatedElement,
                    format!(
                        "element `{}` ({}) has no relationships",
                        element.id, element.name
                    ),
                    vec![element.id.clone()],
                    Vec::new(),
                ));
            }
        }
    }

    issues
}

fn contains_other_element(diagram: &Diagram, container: &Element) -> bool {
    let outer = Rect::of(container);
    if outer.w <= 0.0 || outer.h <= 0.0 {
        return false;
    }
    diagram.elements.iter().any(|other| {
        if other.id == container.id {
            return false;
        }
        if other.parent.as_deref() == Some(container.id.as_str()) {
            return true;
        }
        let rect = Rect::of(other);
        let c = rect.center();
        let center_inside =
            c.x >= outer.x && c.x <= outer.right() && c.y >= outer.y && c.y <= outer.bottom();
        let overlaps = !matches!(rect_relation(rect, outer), RectRelation::Clearance(_));
        center_inside || overlaps
    })
}

/// Returns active elements that do not participate in any relationship and
/// are not containers (background layers, children, ports and containers with
/// internal parts are exempt from the layout guardrails).
pub fn isolated_elements(diagram: &Diagram) -> Vec<&Element> {
    diagram
        .elements
        .iter()
        .filter(|element| {
            !is_back_kind(element.kind.as_str())
                && !element.parent.is_some()
                && element.kind.as_str() != "port"
                && !contains_other_element(diagram, element)
                && !diagram
                    .relationships
                    .iter()
                    .any(|rel| rel.from == element.id || rel.to == element.id)
        })
        .collect()
}

/// Finds a deterministic free top-left position near `preferred`, respecting
/// node margins and exemptions. Used for MCP auto-placement and palette drops.
pub fn find_free_position(
    diagram: &Diagram,
    width: f64,
    height: f64,
    preferred_x: f64,
    preferred_y: f64,
    options: &LayoutOptions,
) -> Point {
    let obstacles: Vec<Rect> = diagram
        .elements
        .iter()
        .filter(|element| !is_exempt_element(element))
        .filter(|element| {
            finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
        })
        .map(Rect::of)
        .collect();

    let is_free = |x: f64, y: f64| -> bool {
        let candidate = Rect {
            x,
            y,
            w: width.max(0.0),
            h: height.max(0.0),
        };
        obstacles.iter().all(|obstacle| {
            !matches!(rect_relation(candidate, *obstacle), RectRelation::Overlap)
                && match rect_relation(candidate, *obstacle) {
                    RectRelation::Clearance(distance) => distance >= options.node_node,
                    RectRelation::Overlap => false,
                }
        })
    };

    if is_free(preferred_x, preferred_y) {
        return Point::new(preferred_x, preferred_y);
    }

    let step_x = (width + options.node_node.max(24.0) + 16.0).max(64.0);
    let step_y = (height + options.node_node.max(24.0) + 16.0).max(64.0);
    for radius in 1..=40 {
        for ring in 0..(radius * 8) {
            let side = ring % 4;
            let k = ring / 4;
            let (gx, gy) = match side {
                0 => (radius, -radius + k),
                1 => (radius - k, radius),
                2 => (-radius, radius - k),
                _ => (-radius + k, -radius),
            };
            let x = preferred_x + gx as f64 * step_x;
            let y = preferred_y + gy as f64 * step_y;
            if is_free(x, y) {
                return Point::new(x, y);
            }
        }
    }
    // Fallback: below everything.
    let bottom = diagram
        .elements
        .iter()
        .filter(|element| !is_exempt_element(element))
        .map(|element| element.y + element.height)
        .fold(f64::NEG_INFINITY, f64::max);
    let x = diagram
        .elements
        .iter()
        .map(|element| element.x)
        .fold(f64::INFINITY, f64::min);
    if bottom.is_finite() && x.is_finite() {
        Point::new(x, bottom + options.node_node.max(24.0))
    } else {
        Point::new(preferred_x, preferred_y)
    }
}

fn rect_free(candidate: Rect, occupied: &[Rect], margin: f64) -> bool {
    occupied
        .iter()
        .all(|other| match rect_relation(candidate, *other) {
            RectRelation::Overlap => false,
            RectRelation::Clearance(distance) => distance >= margin,
        })
}

/// Deterministic automatic layout.
///
/// Locked elements keep their coordinates. The function returns a new diagram
/// and never mutates the input. Structural diagrams are arranged in layers
/// following relationship direction, sequence lifelines are aligned in a row
/// and timing lanes are stacked with their states packed inside each lane.
pub fn auto_layout(
    diagram: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
) -> Diagram {
    let mut next = diagram.clone();
    for relationship in &mut next.relationships {
        relationship.waypoints.clear();
    }

    match diagram.kind {
        crate::catalog::DiagramKind::Sequence => layout_sequence(&mut next, options),
        crate::catalog::DiagramKind::Timing => layout_timing(&mut next, options),
        _ => layout_structural(&mut next, options, direction),
    }
    next
}

fn layout_sequence(diagram: &mut Diagram, options: &LayoutOptions) {
    let gap = options.node_node.max(40.0);
    let index: BTreeMap<String, usize> = diagram
        .elements
        .iter()
        .enumerate()
        .map(|(i, el)| (el.id.clone(), i))
        .collect();
    let mut lifelines: Vec<(usize, String)> = diagram
        .elements
        .iter()
        .filter(|el| {
            matches!(
                el.kind.as_str(),
                "lifeline"
                    | "actor_lifeline"
                    | "boundary_lifeline"
                    | "control_lifeline"
                    | "entity_lifeline"
            )
        })
        .map(|el| (index.get(&el.id).copied().unwrap_or(0), el.id.clone()))
        .collect();
    lifelines.sort_by(|a, b| {
        let ea = &diagram.elements[a.0];
        let eb = &diagram.elements[b.0];
        ea.x.partial_cmp(&eb.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| ea.id.cmp(&eb.id))
    });
    let top = diagram
        .elements
        .iter()
        .filter(|el| !is_back_kind(el.kind.as_str()))
        .map(|el| el.y)
        .fold(f64::INFINITY, f64::min);
    let row_y = if top.is_finite() { top } else { 60.0 };
    let old_top = top;
    let mut cursor = diagram
        .elements
        .iter()
        .filter(|el| !is_back_kind(el.kind.as_str()))
        .map(|el| el.x)
        .fold(f64::INFINITY, f64::min);
    if !cursor.is_finite() {
        cursor = 60.0;
    }

    // Reserve space taken by locked lifelines.
    let mut occupied: Vec<Rect> = Vec::new();
    for (_, id) in &lifelines {
        let el = diagram.element(id).expect("indexed");
        if el.locked {
            occupied.push(Rect::of(el));
        }
    }

    for (_, id) in &lifelines {
        let Some(el) = diagram.element_mut(id) else {
            continue;
        };
        if el.locked {
            cursor = cursor.max(el.x + el.width + gap);
            continue;
        }
        let mut x = cursor;
        loop {
            let candidate = Rect {
                x,
                y: row_y,
                w: el.width,
                h: 60.0,
            };
            if rect_free(candidate, &occupied, options.node_node) {
                break;
            }
            x += 40.0;
        }
        el.x = x.round();
        el.y = row_y.round();
        occupied.push(Rect::of(el));
        cursor = el.x + el.width + gap;
    }

    // Keep activations attached to their lifeline and shift fragments/notes
    // with the message timeline.
    let dy = if old_top.is_finite() {
        row_y - old_top
    } else {
        0.0
    };
    let mut activation_updates: Vec<(String, f64)> = Vec::new();
    for el in &diagram.elements {
        if el.kind.as_str() == "activation" {
            if let Some(parent) = el.parent.as_deref() {
                if let Some(lifeline) = diagram.element(parent) {
                    activation_updates.push((
                        el.id.clone(),
                        (lifeline.x + lifeline.width / 2.0 - el.width / 2.0).round(),
                    ));
                }
            }
        }
    }
    for (id, x) in activation_updates {
        if let Some(el) = diagram.element_mut(&id) {
            if !el.locked {
                el.x = x;
                el.y = (el.y + dy).round();
            }
        }
    }
    // Bring background fragments along only when no lifeline is locked inside.
    let lifeline_rects: Vec<Rect> = lifelines
        .iter()
        .filter_map(|(_, id)| diagram.element(id).map(Rect::of))
        .collect();
    if let (Some(min_x), Some(max_x)) = (
        lifeline_rects.iter().map(|r| r.x).reduce(f64::min),
        lifeline_rects.iter().map(|r| r.right()).reduce(f64::max),
    ) {
        let top_level_fragments: Vec<String> = diagram
            .elements
            .iter()
            .filter(|el| el.kind.as_str() == "fragment" && el.parent.is_none())
            .map(|el| el.id.clone())
            .collect();
        for id in top_level_fragments {
            if let Some(el) = diagram.element_mut(&id) {
                if !el.locked {
                    el.x = (min_x - 32.0).round();
                    let width = (max_x - min_x + 64.0).max(el.width);
                    el.width = width;
                    el.y = (el.y + dy).round();
                }
            }
        }
        for el in &mut diagram.elements {
            if el.kind.as_str() == "fragment" && el.parent.is_some() && !el.locked {
                el.y = (el.y + dy).round();
            }
        }
    }
    place_sequence_timeline(diagram, row_y);
    // Keep child fragments inside their parent after resizing.
    let fragment_rects: Vec<(String, Option<String>)> = diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() == "fragment")
        .map(|el| (el.id.clone(), el.parent.clone()))
        .collect();
    for (id, parent) in &fragment_rects {
        let Some(parent_id) = parent else { continue };
        let parent_rect = diagram.element(parent_id).map(Rect::of);
        let Some(el) = diagram.element_mut(id) else {
            continue;
        };
        if let Some(p) = parent_rect {
            el.x = el.x.max(p.x + 12.0).min(p.right() - 40.0);
            el.y = el.y.max(p.y + 12.0).min(p.bottom() - 40.0);
            el.width = el.width.min((p.right() - 12.0 - el.x).max(80.0));
            el.height = el.height.min((p.bottom() - 12.0 - el.y).max(60.0));
        }
    }
}

/// Places combined fragments along the message timeline and notes beside it.
/// Message rows use the convention of the sequence exporter: the first row
/// sits 122 units below the lifeline top and rows are 58 units apart.
fn place_sequence_timeline(diagram: &mut Diagram, row_y: f64) {
    const FIRST_ROW: f64 = 122.0;
    const ROW_GAP: f64 = 58.0;
    let lifelines: Vec<Rect> = diagram
        .elements
        .iter()
        .filter(|el| {
            matches!(
                el.kind.as_str(),
                "lifeline"
                    | "actor_lifeline"
                    | "boundary_lifeline"
                    | "control_lifeline"
                    | "entity_lifeline"
            )
        })
        .map(Rect::of)
        .collect();
    let (Some(min_x), Some(max_x)) = (
        lifelines.iter().map(|r| r.x).reduce(f64::min),
        lifelines.iter().map(|r| r.right()).reduce(f64::max),
    ) else {
        return;
    };
    let rows: Vec<Option<String>> = diagram
        .sorted_messages()
        .into_iter()
        .filter(|rel| {
            matches!(
                rel.kind.as_str(),
                "message_sync"
                    | "message_async"
                    | "message_reply"
                    | "message_create"
                    | "message_destroy"
            )
        })
        .map(|rel| rel.props.get("fragment").cloned())
        .collect();
    if rows.is_empty() {
        return;
    }
    let row = |index: usize| row_y + FIRST_ROW + index as f64 * ROW_GAP;

    let fragments: Vec<String> = diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() == "fragment")
        .map(|el| el.id.clone())
        .collect();
    for fragment in fragments {
        let indices: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, owner)| {
                owner
                    .as_deref()
                    .is_some_and(|owner| is_within_fragment(diagram, owner, &fragment))
            })
            .map(|(index, _)| index)
            .collect();
        let (Some(&first), Some(&last)) = (indices.first(), indices.last()) else {
            continue;
        };
        let depth = fragment_depth(diagram, &fragment) as f64;
        let inset = 14.0 * depth;
        let top = row(first) - 44.0;
        let bottom = row(last) + 30.0;
        if let Some(el) = diagram.element_mut(&fragment) {
            if !el.locked {
                el.x = (min_x - 32.0 + inset).round();
                el.width = (max_x - min_x + 64.0 - 2.0 * inset).max(120.0).round();
                el.y = top.round();
                el.height = (bottom - top).round();
            }
        }
    }

    let note_y = row(rows.len()) - 20.0;
    let lifeline_bottom = row(rows.len()) + 40.0;
    for el in &mut diagram.elements {
        if el.locked {
            continue;
        }
        match el.kind.as_str() {
            "note" if el.parent.is_none() => {
                // Notes sit to the right of the lifelines so that they never
                // cover a participant or a message label.
                el.x = (max_x + 64.0).round();
                el.y = note_y.round();
            }
            "lifeline" | "actor_lifeline" | "boundary_lifeline" | "control_lifeline"
            | "entity_lifeline" => {
                el.height = el.height.max(lifeline_bottom - row_y).round();
            }
            _ => {}
        }
    }
}

/// True when `owner` is `fragment` or one of its descendants.
fn is_within_fragment(diagram: &Diagram, owner: &str, fragment: &str) -> bool {
    let mut cursor = Some(owner.to_owned());
    let mut steps = 0;
    while let Some(id) = cursor {
        if id == fragment {
            return true;
        }
        steps += 1;
        if steps > diagram.elements.len() {
            return false;
        }
        cursor = diagram.element(&id).and_then(|el| el.parent.clone());
    }
    false
}

/// Number of fragment ancestors of a fragment (0 for top-level fragments).
fn fragment_depth(diagram: &Diagram, fragment: &str) -> usize {
    let mut depth = 0;
    let mut cursor = diagram.element(fragment).and_then(|el| el.parent.clone());
    while let Some(id) = cursor {
        if depth > diagram.elements.len() {
            break;
        }
        match diagram.element(&id) {
            Some(parent) if parent.kind.as_str() == "fragment" => {
                depth += 1;
                cursor = parent.parent.clone();
            }
            _ => break,
        }
    }
    depth
}

fn layout_timing(diagram: &mut Diagram, options: &LayoutOptions) {
    let gap = 34.0_f64.max(options.node_node);
    let lanes: Vec<(usize, String)> = diagram
        .elements
        .iter()
        .enumerate()
        .filter(|(_, el)| el.kind.as_str() == "timing_lifeline")
        .map(|(i, el)| (i, el.id.clone()))
        .collect();
    if lanes.is_empty() {
        return;
    }
    let left = diagram
        .elements
        .iter()
        .map(|el| el.x)
        .fold(f64::INFINITY, f64::min);
    let mut y_cursor = diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() == "timing_lifeline")
        .map(|el| el.y)
        .fold(f64::INFINITY, f64::min);
    if !left.is_finite() {
        return;
    }
    if !y_cursor.is_finite() {
        y_cursor = 60.0;
    }
    for (_, lane_id) in lanes {
        let (lane_x, lane_y, lane_w, lane_h, locked) = {
            let lane = diagram.element(&lane_id).expect("indexed");
            (lane.x, lane.y, lane.width, lane.height, lane.locked)
        };
        let (new_x, new_y) = if locked {
            (lane_x, lane_y)
        } else {
            (left.round(), y_cursor.round())
        };
        if let Some(lane) = diagram.element_mut(&lane_id) {
            lane.x = new_x;
            lane.y = new_y;
        }
        y_cursor = new_y + lane_h + gap;

        // Pack timing states inside the lane.
        let mut child_ids: Vec<(usize, String)> = diagram
            .elements
            .iter()
            .enumerate()
            .filter(|(_, el)| {
                el.kind.as_str() == "timing_state" && el.parent.as_deref() == Some(lane_id.as_str())
            })
            .map(|(i, el)| (i, el.id.clone()))
            .collect();
        child_ids.sort_by(|a, b| {
            let ea = &diagram.elements[a.0];
            let eb = &diagram.elements[b.0];
            ea.x.partial_cmp(&eb.x)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| ea.id.cmp(&eb.id))
        });
        let state_gap = 18.0_f64.max(options.node_node * 0.75);
        let mut cursor_x = new_x + 150.0;
        let mut max_right = new_x + lane_w;
        let mut occupied: Vec<Rect> = Vec::new();
        for (_, state_id) in &child_ids {
            let state = diagram.element(state_id).expect("indexed");
            if state.locked {
                occupied.push(Rect::of(state));
            }
        }
        for (_, state_id) in &child_ids {
            let (w, h, locked, current_x) = {
                let state = diagram.element(state_id).expect("indexed");
                (state.width, state.height, state.locked, state.x)
            };
            if locked {
                cursor_x = cursor_x.max(current_x + w + state_gap);
                max_right = max_right.max(current_x + w);
                continue;
            }
            let y = new_y + (lane_h - h) / 2.0;
            let mut x = cursor_x;
            loop {
                let candidate = Rect { x, y, w, h };
                if rect_free(candidate, &occupied, options.node_node.min(12.0)) {
                    break;
                }
                x += 24.0;
            }
            if let Some(state) = diagram.element_mut(state_id) {
                state.x = x.round();
                state.y = y.round();
                occupied.push(Rect::of(state));
                cursor_x = state.x + state.width + state_gap;
                max_right = max_right.max(state.x + state.width);
            }
        }
        if !locked {
            if let Some(lane) = diagram.element_mut(&lane_id) {
                lane.width = lane.width.max(max_right - new_x + 28.0).max(620.0);
            }
        }
    }
}

fn layout_structural(diagram: &mut Diagram, options: &LayoutOptions, direction: LayoutDirection) {
    let nodes: Vec<(usize, String)> = diagram
        .elements
        .iter()
        .enumerate()
        .filter(|(_, el)| !is_exempt_element(el))
        .map(|(i, el)| (i, el.id.clone()))
        .collect();
    if nodes.is_empty() {
        return;
    }
    let node_ids: BTreeSet<String> = nodes.iter().map(|(_, id)| id.clone()).collect();

    // Kahn topological layering with deterministic ordering.
    let mut indegree: BTreeMap<String, usize> = node_ids.iter().map(|id| (id.clone(), 0)).collect();
    let mut adjacency: BTreeMap<String, Vec<String>> =
        node_ids.iter().map(|id| (id.clone(), Vec::new())).collect();
    let mut rels: Vec<&Relationship> = diagram
        .relationships
        .iter()
        .filter(|rel| {
            rel.from != rel.to && node_ids.contains(&rel.from) && node_ids.contains(&rel.to)
        })
        .collect();
    rels.sort_by(|a, b| a.id.cmp(&b.id));
    for rel in &rels {
        if let Some(list) = adjacency.get_mut(&rel.from) {
            if !list.contains(&rel.to) {
                list.push(rel.to.clone());
                *indegree.entry(rel.to.clone()).or_insert(0) += 1;
            }
        }
    }
    let mut ready: Vec<String> = indegree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| id.clone())
        .collect();
    ready.sort();
    let mut layer: BTreeMap<String, usize> = node_ids.iter().map(|id| (id.clone(), 0)).collect();
    let mut processed = 0usize;
    while let Some(id) = ready.first().cloned() {
        ready.remove(0);
        processed += 1;
        let current_layer = *layer.get(&id).unwrap_or(&0);
        let mut targets = adjacency.get(&id).cloned().unwrap_or_default();
        targets.sort();
        for target in targets {
            let entry = layer.entry(target.clone()).or_insert(0);
            if *entry < current_layer + 1 {
                *entry = current_layer + 1;
            }
            if let Some(degree) = indegree.get_mut(&target) {
                if *degree > 0 {
                    *degree -= 1;
                }
                if *degree == 0 && !ready.contains(&target) {
                    ready.push(target);
                    ready.sort();
                }
            }
        }
    }
    if processed < node_ids.len() {
        // Cycle leftovers: place them after the deepest processed layer.
        let base = layer.values().copied().max().unwrap_or(0) + 1;
        let mut leftovers: Vec<String> = node_ids
            .iter()
            .filter(|id| {
                !adjacency.contains_key(*id) || indegree.get(*id).copied().unwrap_or(0) > 0
            })
            .cloned()
            .collect();
        leftovers.sort();
        for (offset, id) in leftovers.into_iter().enumerate() {
            layer.insert(id, base + offset / 3);
        }
    }

    // Group by layer, sort rows by original position for stability.
    let mut columns: BTreeMap<usize, Vec<(f64, String)>> = BTreeMap::new();
    for (_, id) in &nodes {
        let el = diagram.element(id).expect("indexed");
        let col = *layer.get(id).unwrap_or(&0);
        columns.entry(col).or_default().push((el.y, id.clone()));
    }
    for entries in columns.values_mut() {
        entries.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        });
    }

    let margin = options.node_node.max(24.0);
    let sweep_gap = (options.node_node + 48.0).max(72.0);
    let origin_x = diagram
        .elements
        .iter()
        .filter(|el| !is_exempt_element(el))
        .map(|el| el.x)
        .fold(f64::INFINITY, f64::min);
    let origin_y = diagram
        .elements
        .iter()
        .filter(|el| !is_exempt_element(el))
        .map(|el| el.y)
        .fold(f64::INFINITY, f64::min);
    let origin_x = if origin_x.is_finite() { origin_x } else { 60.0 };
    let origin_y = if origin_y.is_finite() { origin_y } else { 60.0 };

    // Snapshot original geometry so attached/contained elements can follow
    // their container when automatic layout moves it.
    let original: BTreeMap<String, Rect> = diagram
        .elements
        .iter()
        .map(|el| (el.id.clone(), Rect::of(el)))
        .collect();

    // Locked nodes stay put and reserve space.
    let mut occupied: Vec<Rect> = diagram
        .elements
        .iter()
        .filter(|el| !is_exempt_element(el) && el.locked)
        .map(Rect::of)
        .collect();

    let gap = (options.node_node + 36.0).max(60.0);
    let mut cursor_primary = match direction {
        LayoutDirection::LeftToRight => origin_x,
        LayoutDirection::TopToBottom => origin_y,
    };
    let mut lanes: Vec<(usize, Vec<String>)> = columns
        .into_iter()
        .map(|(col, entries)| (col, entries.into_iter().map(|(_, id)| id).collect()))
        .collect();
    lanes.sort_by_key(|(col, _)| *col);

    for (_, ids) in lanes {
        let max_primary = ids
            .iter()
            .filter_map(|id| diagram.element(id))
            .map(|el| match direction {
                LayoutDirection::LeftToRight => el.width,
                LayoutDirection::TopToBottom => el.height,
            })
            .fold(0.0_f64, f64::max);
        let mut cursor_secondary = match direction {
            LayoutDirection::LeftToRight => origin_y,
            LayoutDirection::TopToBottom => origin_x,
        };
        // Keep same column aligned even if nodes are locked.
        for id in ids {
            let (w, h, locked, current_x, current_y) = {
                let el = diagram.element(&id).expect("indexed");
                (el.width, el.height, el.locked, el.x, el.y)
            };
            if locked {
                let primary_end = match direction {
                    LayoutDirection::LeftToRight => current_x + w,
                    LayoutDirection::TopToBottom => current_y + h,
                };
                let expected_primary = match direction {
                    LayoutDirection::LeftToRight => cursor_primary,
                    LayoutDirection::TopToBottom => cursor_primary,
                };
                let _ = expected_primary;
                let _ = primary_end;
                let secondary_end = match direction {
                    LayoutDirection::LeftToRight => current_y + h,
                    LayoutDirection::TopToBottom => current_x + w,
                };
                // Both directions advance the secondary cursor identically.
                cursor_secondary = cursor_secondary.max(secondary_end + gap);
                continue;
            }
            let (mut x, mut y) = match direction {
                LayoutDirection::LeftToRight => (cursor_primary, cursor_secondary),
                LayoutDirection::TopToBottom => (cursor_secondary, cursor_primary),
            };
            let mut attempts = 0;
            while !rect_free(Rect { x, y, w, h }, &occupied, margin) && attempts < 400 {
                match direction {
                    LayoutDirection::LeftToRight => y += (options.node_node + 24.0).max(48.0),
                    LayoutDirection::TopToBottom => x += (options.node_node + 24.0).max(48.0),
                }
                attempts += 1;
            }
            if let Some(el) = diagram.element_mut(&id) {
                el.x = x.round();
                el.y = y.round();
                occupied.push(Rect::of(el));
                match direction {
                    LayoutDirection::LeftToRight => {
                        cursor_secondary = el.y + el.height + gap;
                    }
                    LayoutDirection::TopToBottom => {
                        cursor_secondary = el.x + el.width + gap;
                    }
                }
            }
        }
        cursor_primary += max_primary + sweep_gap;
    }

    // Translate parented children and border-attached ports with their
    // container so nested compositions survive automatic layout.
    let moved_nodes: Vec<String> = nodes
        .iter()
        .map(|(_, id)| id.clone())
        .filter(|id| {
            original
                .get(id)
                .zip(diagram.element(id).map(Rect::of))
                .map(|(before, after)| {
                    (before.x - after.x).abs() > 0.01 || (before.y - after.y).abs() > 0.01
                })
                .unwrap_or(false)
        })
        .collect();
    let delta_of = |id: &str| -> (f64, f64) {
        let Some(before) = original.get(id) else {
            return (0.0, 0.0);
        };
        let Some(el) = diagram.element(id) else {
            return (0.0, 0.0);
        };
        (el.x - before.x, el.y - before.y)
    };
    let root_active = |mut id: String| -> Option<String> {
        let mut guard = 0;
        while guard < 32 {
            guard += 1;
            let parent = diagram.element(&id).and_then(|el| el.parent.clone())?;
            if node_ids.contains(&parent) {
                return Some(parent);
            }
            diagram.element(&parent)?;
            id = parent;
        }
        None
    };
    // Pending (id, dx, dy) so we read original positions consistently.
    let mut translations: Vec<(String, f64, f64)> = Vec::new();
    for el in &diagram.elements {
        if node_ids.contains(&el.id) || el.locked {
            continue;
        }
        if el.parent.is_some() {
            if let Some(root) = root_active(el.id.clone()) {
                if moved_nodes.contains(&root) {
                    let (dx, dy) = delta_of(&root);
                    if dx.abs() > 0.01 || dy.abs() > 0.01 {
                        translations.push((el.id.clone(), dx, dy));
                    }
                }
            }
        } else if el.kind.as_str() == "port" {
            // Ports drawn on a container border have no parent field in
            // hand-written files: attach them to the smallest original node
            // they overlapped.
            let Some(port_rect) = original.get(&el.id).copied() else {
                continue;
            };
            let owner = nodes
                .iter()
                .filter_map(|(_, node_id)| {
                    let rect = *original.get(node_id)?;
                    let intersects =
                        !matches!(rect_relation(port_rect, rect), RectRelation::Clearance(_));
                    intersects.then_some((rect.w * rect.h, node_id.clone()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)))
                .map(|(_, id)| id);
            if let Some(owner) = owner {
                if moved_nodes.contains(&owner) {
                    let (dx, dy) = delta_of(&owner);
                    if dx.abs() > 0.01 || dy.abs() > 0.01 {
                        translations.push((el.id.clone(), dx, dy));
                    }
                }
            }
        }
    }
    for (id, dx, dy) in translations {
        if let Some(el) = diagram.element_mut(&id) {
            el.x = (el.x + dx).round();
            el.y = (el.y + dy).round();
        }
    }
    route_structural_relationships(diagram, options);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;
    use crate::model::{Element, Relationship};

    fn class_diagram() -> Diagram {
        Diagram::new(DiagramKind::Class, "Layout")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 300.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 600.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "b", "c"),
            ])
    }

    #[test]
    fn detects_overlap_and_small_margins() {
        let mut diagram = class_diagram();
        diagram.elements[1].x = diagram.elements[0].x + diagram.elements[0].width - 10.0;
        diagram.elements[1].y = 20.0;
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeOverlap));

        diagram.elements[1].x = diagram.elements[0].x + diagram.elements[0].width + 8.0;
        diagram.elements[1].y = diagram.elements[0].y;
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeTooClose));
    }

    #[test]
    fn exempts_background_parent_and_ports() {
        let diagram = Diagram::new(DiagramKind::UseCase, "Use cases").with_elements([
            Element::with_catalog_size("boundary", "system_boundary", "System", 0.0, 0.0),
            Element::with_catalog_size("uc", "use_case", "Buy", 100.0, 100.0),
            Element::with_catalog_size("port", "port", "p", 100.0, 115.0),
        ]);
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeOverlap));
    }

    #[test]
    fn detects_edge_near_unrelated_node_and_parallel_edges() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Edges")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 100.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 100.0),
                Element::with_catalog_size("c", "class", "C", 300.0, 110.0),
                Element::with_catalog_size("d", "class", "D", 900.0, 110.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "c", "d"),
            ]);
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeOverlap
                || issue.kind == LayoutIssueKind::EdgeTooClose));

        // A third node sitting on the route of r1 triggers EdgeNearNode.
        diagram.elements.push(Element::with_catalog_size(
            "blocker", "class", "Blocker", 380.0, 410.0,
        ));
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeNearNode));
    }

    #[test]
    fn crossing_edges_are_allowed() {
        let diagram = Diagram::new(DiagramKind::UseCase, "Cross")
            .with_elements([
                Element::with_catalog_size("a", "actor", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "actor", "B", 400.0, 300.0),
                Element::with_catalog_size("c", "actor", "C", 400.0, 0.0),
                Element::with_catalog_size("d", "actor", "D", 0.0, 300.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b").with_waypoint(200.0, 150.0),
                Relationship::new("r2", "association", "c", "d").with_waypoint(200.0, 150.0),
            ]);
        let issues = check_layout(&diagram, &LayoutOptions::default().without_isolated());
        assert!(!issues.iter().any(|issue| {
            matches!(
                issue.kind,
                LayoutIssueKind::EdgeOverlap | LayoutIssueKind::EdgeTooClose
            )
        }));
    }

    #[test]
    fn reports_isolated_elements() {
        let diagram = class_diagram().with_elements([
            Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
            Element::with_catalog_size("z", "class", "Z", 300.0, 0.0),
        ]);
        let ids: Vec<String> = isolated_elements(&diagram)
            .into_iter()
            .map(|el| el.id.clone())
            .collect();
        assert!(ids.contains(&"z".to_owned()));
        assert!(check_layout(&diagram, &LayoutOptions::default())
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::IsolatedElement));
    }

    #[test]
    fn auto_layout_is_deterministic_and_respects_gaps_and_locks() {
        let mut diagram = class_diagram();
        diagram.elements[0].locked = true;
        diagram.elements[0].x = 40.0;
        diagram.elements[0].y = 50.0;
        let first = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let second = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        assert_eq!(first, second);
        assert_eq!(first.elements[0].x, 40.0);
        assert_eq!(first.elements[0].y, 50.0);
        let issues = check_layout(&first, &LayoutOptions::default());
        assert!(
            !issues.iter().any(|issue| matches!(
                issue.kind,
                LayoutIssueKind::NodeOverlap
                    | LayoutIssueKind::NodeTooClose
                    | LayoutIssueKind::EdgeNearNode
            )),
            "unexpected issues: {issues:?}"
        );
        // Layers move left-to-right.
        assert!(first.elements[1].x > first.elements[0].x);
        assert!(first.elements[2].x > first.elements[1].x);
    }

    #[test]
    fn find_free_position_avoids_occupied_area() {
        let diagram = class_diagram();
        let free = find_free_position(&diagram, 200.0, 100.0, 0.0, 0.0, &LayoutOptions::default());
        assert!(free.x > 0.0 || free.y > 0.0);
        let mut candidate_diagram = diagram.clone();
        candidate_diagram.elements.push(Element::new(
            "new", "class", "New", free.x, free.y, 200.0, 100.0,
        ));
        let issues = check_layout(
            &candidate_diagram,
            &LayoutOptions::default().without_isolated(),
        );
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeOverlap
                || (issue.kind == LayoutIssueKind::NodeTooClose
                    && issue.elements.contains(&"new".to_owned()))));
    }

    #[test]
    fn auto_layout_handles_sequence_and_timing() {
        let sequence = Diagram::new(DiagramKind::Sequence, "Seq").with_elements([
            Element::with_catalog_size("a", "lifeline", "A", 300.0, 60.0),
            Element::with_catalog_size("b", "lifeline", "B", 10.0, 80.0),
        ]);
        let laid = auto_layout(
            &sequence,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let a = laid.element("a").unwrap();
        let b = laid.element("b").unwrap();
        assert!(a.y == b.y);
        assert!((a.x - b.x).abs() >= a.width);

        let timing = Diagram::new(DiagramKind::Timing, "Timing").with_elements([
            Element::with_catalog_size("lane", "timing_lifeline", "Lane", 10.0, 10.0),
            Element::with_catalog_size("s1", "timing_state", "Idle", 200.0, 10.0)
                .with_parent("lane"),
            Element::with_catalog_size("s2", "timing_state", "Busy", 500.0, 10.0)
                .with_parent("lane"),
        ]);
        let laid = auto_layout(
            &timing,
            &LayoutOptions::default(),
            LayoutDirection::TopToBottom,
        );
        let s1 = laid.element("s1").unwrap();
        let s2 = laid.element("s2").unwrap();
        assert!(s2.x >= s1.x + s1.width);
        assert_eq!(s1.y, s2.y);
    }
}
