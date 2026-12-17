//! Pure, deterministic layout guardrails and automatic layout.
//!
//! The guardrails protect collaboration between humans and AI agents:
//!
//! * nodes never overlap each other and keep at least `node_node` apart;
//! * relationships keep `node_edge` clear of unrelated nodes;
//! * relationship segments never pass through an unrelated element and never
//!   overlap or run closer than `edge_edge` (crossings are reported as
//!   warnings and only fail when `count_crossings_as_errors` is set);
//! * background layers (`system_boundary`, `partition`, `fragment`,
//!   `timing_lifeline`), children with a `parent` and `port` elements placed on
//!   a container border are exempt from node/node and node/edge checks.
//!
//! Default margins are 24 (node-node), 16 (node-edge) and 12 (edge-edge).

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::find_element;
use crate::model::{Diagram, Element, Point, Relationship};
use crate::text;

/// Layout guardrail margins in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutOptions {
    pub node_node: f64,
    pub node_edge: f64,
    pub edge_edge: f64,
    /// Include elements without relationships in the report.
    pub include_isolated: bool,
    /// Report edge crossings as blocking (strict checks and edit guards).
    /// Crossings are informational by default because they can be unavoidable.
    pub count_crossings_as_errors: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            node_node: 24.0,
            node_edge: 16.0,
            edge_edge: 12.0,
            include_isolated: true,
            count_crossings_as_errors: false,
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
            count_crossings_as_errors: false,
        }
    }

    pub fn without_isolated(mut self) -> Self {
        self.include_isolated = false;
        self
    }

    pub fn with_crossings_as_errors(mut self) -> Self {
        self.count_crossings_as_errors = true;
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
    EdgeThroughNode,
    EdgeNearNode,
    EdgeOverlap,
    EdgeTooClose,
    EdgeCrossing,
    IsolatedElement,
    TextTruncated,
    LabelOverlap,
    LabelOverNode,
}

impl LayoutIssueKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::NodeOverlap => "node_overlap",
            Self::NodeTooClose => "node_too_close",
            Self::EdgeThroughNode => "edge_through_node",
            Self::EdgeNearNode => "edge_near_node",
            Self::EdgeOverlap => "edge_overlap",
            Self::EdgeTooClose => "edge_too_close",
            Self::EdgeCrossing => "edge_crossing",
            Self::IsolatedElement => "isolated_element",
            Self::TextTruncated => "text_truncated",
            Self::LabelOverlap => "label_overlap",
            Self::LabelOverNode => "label_over_node",
        }
    }

    /// True when the issue makes strict checks and edit guards fail. Edge
    /// crossings only block when `count_crossings_as_errors` is set.
    pub fn is_blocking(self, options: &LayoutOptions) -> bool {
        match self {
            Self::EdgeCrossing => options.count_crossings_as_errors,
            _ => true,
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

/// Anchor where a route leaves or enters an element, toward its first or last
/// waypoint. A waypoint level with a side of a plain rectangle projects onto
/// that side, so ports placed on a side keep their exact position and the first
/// leg stays orthogonal.
fn waypoint_anchor(element: &Element, target: Point) -> Point {
    if is_plain_rect(element) {
        let rect = Rect::of(element);
        let within_x = target.x >= rect.x && target.x <= rect.right();
        let within_y = target.y >= rect.y && target.y <= rect.bottom();
        if within_y && target.x < rect.x {
            return Point::new(rect.x, target.y);
        }
        if within_y && target.x > rect.right() {
            return Point::new(rect.right(), target.y);
        }
        if within_x && target.y < rect.y {
            return Point::new(target.x, rect.y);
        }
        if within_x && target.y > rect.bottom() {
            return Point::new(target.x, rect.bottom());
        }
    }
    anchor_point(element, target)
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
        let start = waypoint_anchor(from, first);
        let end = waypoint_anchor(to, last);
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

/// Penalty for each already routed segment a candidate move runs parallel to
/// (overlap or too close) or crosses.
const ROUTE_MIN_OVERLAP: f64 = 0.5;
/// Routed segments farther than this from the terminals add no grid lines.
const ROUTE_CORRIDOR: f64 = 256.0;
/// Edge length of the buckets of the spatial indexes.
const INDEX_CELL: f64 = 128.0;

/// Small multiplicative hasher for the router's integer-keyed maps (never
/// iterated, so the hash order cannot leak into results).
#[derive(Default, Clone, Copy)]
struct FastHasher(u64);

impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(*byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    fn write_usize(&mut self, value: usize) {
        self.0 = (self.0.rotate_left(5) ^ value as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_i64(&mut self, value: i64) {
        self.0 = (self.0.rotate_left(5) ^ value as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type FastMap<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<FastHasher>>;

/// Bucket index over bounding boxes: queries return candidate ids in sorted
/// order, so every consumer is deterministic.
#[derive(Default)]
struct BoxIndex {
    buckets: FastMap<(i64, i64), Vec<usize>>,
}

impl BoxIndex {
    fn cells(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> (i64, i64, i64, i64) {
        (
            (min_x / INDEX_CELL).floor() as i64,
            (min_y / INDEX_CELL).floor() as i64,
            (max_x / INDEX_CELL).floor() as i64,
            (max_y / INDEX_CELL).floor() as i64,
        )
    }

    fn insert(&mut self, id: usize, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let (x0, y0, x1, y1) = Self::cells(min_x, min_y, max_x, max_y);
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                self.buckets.entry((cx, cy)).or_default().push(id);
            }
        }
    }

    fn query(&self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Vec<usize> {
        let (x0, y0, x1, y1) = Self::cells(min_x, min_y, max_x, max_y);
        let mut out = Vec::new();
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                if let Some(ids) = self.buckets.get(&(cx, cy)) {
                    out.extend_from_slice(ids);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

struct CtxSegment {
    rel: usize,
    a: Point,
    b: Point,
    alive: bool,
}

/// Obstacle and routed-segment structures built once and reused by every
/// route of a batch. Routed segments are indexed spatially and updated as
/// relationships are re-routed.
struct RoutingContext {
    node_edge: f64,
    element_slot: std::collections::HashMap<String, usize>,
    element_rects: Vec<Rect>,
    /// Obstacle outlines inflated by the check margin (`None` for exempt or
    /// non-finite elements).
    obstacles: Vec<Option<Rect>>,
    obstacle_index: BoxIndex,
    obstacle_xs: Vec<f64>,
    obstacle_ys: Vec<f64>,
    rel_slot: std::collections::HashMap<String, usize>,
    rels_of_element: std::collections::HashMap<String, Vec<usize>>,
    segments: Vec<CtxSegment>,
    rel_segments: Vec<Vec<usize>>,
    segment_index: BoxIndex,
}

/// Per-route view: the relationship being routed, the elements that are not
/// obstacles for it and the zones shared with other relationships.
struct RouteQuery {
    rel: usize,
    excluded: Vec<usize>,
    zones: std::collections::HashMap<usize, Vec<Rect>>,
}

impl RoutingContext {
    fn new(diagram: &Diagram, options: &LayoutOptions) -> Self {
        let check_margin = options.node_edge + 0.25;
        let grid_margin = options.node_edge + 1.0;
        let mut element_slot = std::collections::HashMap::new();
        let mut element_rects = Vec::with_capacity(diagram.elements.len());
        let mut obstacles = Vec::with_capacity(diagram.elements.len());
        let mut obstacle_index = BoxIndex::default();
        let mut obstacle_xs = Vec::new();
        let mut obstacle_ys = Vec::new();
        for (slot, element) in diagram.elements.iter().enumerate() {
            element_slot.entry(element.id.clone()).or_insert(slot);
            let rect = Rect::of(element);
            element_rects.push(rect);
            let usable = !is_exempt_element(element)
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height);
            if usable {
                let inflated = rect.inflate(check_margin);
                obstacle_index.insert(
                    slot,
                    inflated.x,
                    inflated.y,
                    inflated.right(),
                    inflated.bottom(),
                );
                obstacles.push(Some(inflated));
                let grid = rect.inflate(grid_margin);
                obstacle_xs.push(grid.x);
                obstacle_xs.push(grid.right());
                obstacle_ys.push(grid.y);
                obstacle_ys.push(grid.bottom());
            } else {
                obstacles.push(None);
            }
        }
        let mut rel_slot = std::collections::HashMap::new();
        let mut rels_of_element: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        for (slot, rel) in diagram.relationships.iter().enumerate() {
            rel_slot.entry(rel.id.clone()).or_insert(slot);
            rels_of_element
                .entry(rel.from.clone())
                .or_default()
                .push(slot);
            if rel.to != rel.from {
                rels_of_element
                    .entry(rel.to.clone())
                    .or_default()
                    .push(slot);
            }
        }
        obstacle_xs.sort_by(|a, b| a.total_cmp(b));
        obstacle_ys.sort_by(|a, b| a.total_cmp(b));
        Self {
            node_edge: options.node_edge,
            element_slot,
            element_rects,
            obstacles,
            obstacle_index,
            obstacle_xs,
            obstacle_ys,
            rel_slot,
            rels_of_element,
            segments: Vec::new(),
            rel_segments: vec![Vec::new(); diagram.relationships.len()],
            segment_index: BoxIndex::default(),
        }
    }

    /// Context that already sees the stored route of every relationship.
    fn with_all_routes(diagram: &Diagram, options: &LayoutOptions) -> Self {
        let mut ctx = Self::new(diagram, options);
        for slot in 0..diagram.relationships.len() {
            ctx.refresh_rel(diagram, slot);
        }
        ctx
    }

    /// Replaces the indexed segments of one relationship by its current route.
    fn refresh_rel(&mut self, diagram: &Diagram, slot: usize) {
        for id in std::mem::take(&mut self.rel_segments[slot]) {
            self.segments[id].alive = false;
        }
        let points = relationship_points(diagram, &diagram.relationships[slot]);
        if points.len() < 2 {
            return;
        }
        for (a, b) in segments_of(&points) {
            let id = self.segments.len();
            self.segments.push(CtxSegment {
                rel: slot,
                a,
                b,
                alive: true,
            });
            self.rel_segments[slot].push(id);
            self.segment_index
                .insert(id, a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        }
    }

    fn query_for(&self, diagram: &Diagram, slot: usize) -> RouteQuery {
        let rel = &diagram.relationships[slot];
        let mut excluded: Vec<usize> = Vec::new();
        for end in [&rel.from, &rel.to] {
            let mut cursor = end.as_str();
            let mut guard = 0usize;
            loop {
                if let Some(index) = self.element_slot.get(cursor) {
                    if !excluded.contains(index) {
                        excluded.push(*index);
                    }
                }
                guard += 1;
                let Some(parent) = diagram
                    .element(cursor)
                    .and_then(|element| element.parent.as_deref())
                else {
                    break;
                };
                if guard > diagram.elements.len() {
                    break;
                }
                cursor = parent;
            }
        }
        let mut zones: std::collections::HashMap<usize, Vec<Rect>> =
            std::collections::HashMap::new();
        let ends = [rel.from.as_str(), rel.to.as_str()];
        for (position, end) in ends.iter().enumerate() {
            if position == 1 && ends[0] == ends[1] {
                continue;
            }
            for other in self.rels_of_element.get(*end).into_iter().flatten() {
                if *other == slot {
                    continue;
                }
                if let Some(index) = self.element_slot.get(*end) {
                    let zone = self.element_rects[*index].inflate(self.node_edge);
                    zones.entry(*other).or_default().push(zone);
                }
            }
        }
        RouteQuery {
            rel: slot,
            excluded,
            zones,
        }
    }

    fn hits_obstacle(&self, query: &RouteQuery, a: Point, b: Point) -> bool {
        let candidates =
            self.obstacle_index
                .query(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        candidates.into_iter().any(|slot| {
            !query.excluded.contains(&slot)
                && self.obstacles[slot].is_some_and(|rect| segment_intersects_rect(a, b, rect))
        })
    }

    /// Penalty for a candidate move against the indexed routes, using the
    /// checker's rules: the stretch within `node_edge` of a shared node is
    /// ignored, parallel overlap or closeness costs `ROUTE_PARALLEL_PENALTY`
    /// and a crossing `ROUTE_CROSSING_PENALTY`.
    fn penalty(&self, query: &RouteQuery, a: Point, b: Point, margin: f64) -> f64 {
        let candidates = self.segment_index.query(
            a.x.min(b.x) - margin,
            a.y.min(b.y) - margin,
            a.x.max(b.x) + margin,
            a.y.max(b.y) + margin,
        );
        let mut total = 0.0;
        for id in candidates {
            let segment = &self.segments[id];
            if !segment.alive || segment.rel == query.rel {
                continue;
            }
            let zones: &[Rect] = query
                .zones
                .get(&segment.rel)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mine = trimmed_pair(a, b, zones);
            let theirs = trimmed_pair(segment.a, segment.b, zones);
            let mut parallel = false;
            let mut crossing = false;
            for (p, q) in &mine {
                for (c, d) in &theirs {
                    if parallel_segment_violation(*p, *q, *c, *d, margin, ROUTE_MIN_OVERLAP)
                        .is_some()
                    {
                        parallel = true;
                    } else if segments_cross(*p, *q, *c, *d) {
                        crossing = true;
                    }
                }
            }
            if parallel {
                total += ROUTE_PARALLEL_PENALTY;
            } else if crossing {
                total += ROUTE_CROSSING_PENALTY;
            }
        }
        total
    }
}

fn coord_index(coords: &[f64], value: f64) -> Option<usize> {
    let index = coords.partition_point(|candidate| *candidate < value - 0.05);
    coords
        .get(index)
        .filter(|candidate| (**candidate - value).abs() < 0.05)
        .map(|_| index)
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
    f: f64,
    g: f64,
    state: usize,
}

impl PartialEq for RouteHeap {
    fn eq(&self, other: &Self) -> bool {
        self.f.total_cmp(&other.f) == std::cmp::Ordering::Equal
            && self.g.total_cmp(&other.g) == std::cmp::Ordering::Equal
            && self.state == other.state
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
        // Reverse ordering for a min-heap: lowest f first, then the deepest
        // (largest g), then the lowest state for determinism.
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| self.g.total_cmp(&other.g))
            .then_with(|| other.state.cmp(&self.state))
    }
}

/// Penalty for each parallel overlap or closeness with an already routed edge.
const ROUTE_PARALLEL_PENALTY: f64 = 400.0;
/// Penalty for each crossing with an already routed edge.
const ROUTE_CROSSING_PENALTY: f64 = 60.0;
/// Maximum number of states expanded by one search; a route that needs more is
/// reported as not found.
const ROUTE_EXPANSION_LIMIT: usize = 40_000;
/// Penalty for each bend of a route.
const ROUTE_BEND_PENALTY: f64 = 12.0;
/// A route through a hint point wins while it costs at most this factor of the
/// unconstrained best route.
const ROUTE_HINT_FACTOR: f64 = 1.5;
/// Fractions of a side offered as candidate ports, centre first.
const PORT_FRACTIONS: [f64; 3] = [0.5, 1.0 / 3.0, 2.0 / 3.0];

/// Shapes whose outline is not the bounding rectangle keep midpoint ports.
fn is_plain_rect(element: &Element) -> bool {
    !matches!(
        element.kind.as_str(),
        "decision_node" | "merge_node" | "actor"
    )
}

/// Candidate ports of an element. Plain rectangles offer the centre and the
/// thirds of every side so that several relationships can leave one node
/// without sharing a single point.
fn element_ports(element: &Element) -> Vec<(Side, Point)> {
    if !is_plain_rect(element) {
        return SIDES
            .iter()
            .map(|side| (*side, side_point(element, *side)))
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
            ports.push((side, point));
        }
    }
    ports
}

/// One end of a route. `anchors` are (outward direction, point) candidates: a
/// route leaves an anchor along its outward direction and arrives at it moving
/// against that direction. `rect` is the outline the route must not re-enter.
struct Terminal {
    anchors: Vec<(usize, Point)>,
    rect: Option<Rect>,
}

impl Terminal {
    fn of_element(element: &Element) -> Self {
        Self {
            anchors: element_ports(element)
                .into_iter()
                .map(|(side, point)| (outward_dir(side), point))
                .collect(),
            rect: Some(Rect::of(element)),
        }
    }

    /// A fixed point used as a bend of a hint route: entered and left from any
    /// direction.
    fn of_point(point: Point) -> Self {
        Self {
            anchors: (0..4).map(|dir| (dir, point)).collect(),
            rect: None,
        }
    }
}

/// Full polyline of a route, including both terminal anchors, with its cost.
struct RoutedPath {
    cost: f64,
    points: Vec<Point>,
}

fn step_point(point: Point, dir: usize, distance: f64) -> Point {
    match dir {
        DIR_RIGHT => Point::new(point.x + distance, point.y),
        DIR_LEFT => Point::new(point.x - distance, point.y),
        DIR_DOWN => Point::new(point.x, point.y + distance),
        _ => Point::new(point.x, point.y - distance),
    }
}

fn shrink_rect(rect: Rect) -> Option<Rect> {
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
}

/// Cost-driven orthogonal router: A* over a sparse grid of cell-and-direction
/// states (grid lines come from obstacle outlines, ports and routed
/// segments). Obstacles (inflated by `node_edge`) are forbidden; parallel
/// closeness and crossings with the routes indexed in `ctx` are penalised
/// with the checker's own rules so that a route is found whenever the
/// geometry allows one.
fn route_terminals(
    source: &Terminal,
    target: &Terminal,
    ctx: &RoutingContext,
    query: &RouteQuery,
    options: &LayoutOptions,
) -> Option<RoutedPath> {
    let grid_margin = options.node_edge + 1.0;
    let edge_grid_gap = options.edge_edge + 2.0;
    let edge_check_margin = options.edge_edge + 1.0;

    let source_shrunk = source.rect.and_then(shrink_rect);
    let target_shrunk = target.rect.and_then(shrink_rect);
    let hits = |a: Point, b: Point| -> bool {
        if ctx.hits_obstacle(query, a, b) {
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
    };

    let mut xs: Vec<f64> = ctx.obstacle_xs.clone();
    let mut ys: Vec<f64> = ctx.obstacle_ys.clone();
    for terminal in [source, target] {
        for (dir, point) in &terminal.anchors {
            xs.push(point.x);
            ys.push(point.y);
            let beyond = step_point(*point, *dir, grid_margin);
            xs.push(beyond.x);
            ys.push(beyond.y);
        }
        if let Some(rect) = terminal.rect {
            xs.push(rect.x);
            xs.push(rect.right());
            ys.push(rect.y);
            ys.push(rect.bottom());
        }
    }
    // Routed segments contribute grid lines only near the route: far from it
    // the obstacle outlines already offer every detour.
    let mut corridor = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for terminal in [source, target] {
        for (_, point) in &terminal.anchors {
            corridor.0 = corridor.0.min(point.x);
            corridor.1 = corridor.1.min(point.y);
            corridor.2 = corridor.2.max(point.x);
            corridor.3 = corridor.3.max(point.y);
        }
    }
    corridor = (
        corridor.0 - ROUTE_CORRIDOR,
        corridor.1 - ROUTE_CORRIDOR,
        corridor.2 + ROUTE_CORRIDOR,
        corridor.3 + ROUTE_CORRIDOR,
    );
    for (slot, ids) in ctx.rel_segments.iter().enumerate() {
        if slot == query.rel {
            continue;
        }
        for id in ids {
            let segment = &ctx.segments[*id];
            let (a, b) = (segment.a, segment.b);
            if a.x.max(b.x) < corridor.0
                || a.x.min(b.x) > corridor.2
                || a.y.max(b.y) < corridor.1
                || a.y.min(b.y) > corridor.3
            {
                continue;
            }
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
    // State index layout: ((ix * ny + iy) * 4 + dir).
    let state_of = |ix: usize, iy: usize, dir: usize| (ix * ny + iy) * 4 + dir;

    // A target is reached when the route arrives at its anchor moving against
    // the anchor's outward direction.
    let target_cells: Vec<(usize, usize, usize, usize)> = target
        .anchors
        .iter()
        .enumerate()
        .filter_map(|(anchor, (dir, point))| {
            let ix = coord_index(&xs, point.x)?;
            let iy = coord_index(&ys, point.y)?;
            // The last move runs from the neighbouring grid line to the
            // anchor; when that is blocked the anchor can never be reached.
            let (nix, niy) = next_coord_index(ix, iy, *dir, nx, ny)?;
            if hits(Point::new(xs[nix], ys[niy]), *point) {
                return None;
            }
            Some((ix, iy, (*dir + 2) % 4, anchor))
        })
        .collect();
    if target_cells.is_empty() {
        return None;
    }
    // Manhattan distance to the nearest target anchor never exceeds the
    // remaining cost, so A* returns the same optimum as plain Dijkstra.
    let heuristic = |point: Point| -> f64 {
        let mut best = f64::INFINITY;
        for (_, anchor) in &target.anchors {
            let distance = (point.x - anchor.x).abs() + (point.y - anchor.y).abs();
            if distance < best {
                best = distance;
            }
        }
        if best.is_finite() {
            best
        } else {
            0.0
        }
    };

    // state -> (cost so far, parent state, seed anchor)
    let mut known: FastMap<usize, (f64, usize, usize)> = FastMap::default();
    let mut heap: std::collections::BinaryHeap<RouteHeap> = std::collections::BinaryHeap::new();

    // Seed moves: leave each source anchor along its outward direction.
    for (anchor, (dir, point)) in source.anchors.iter().enumerate() {
        let (Some(ix), Some(iy)) = (coord_index(&xs, point.x), coord_index(&ys, point.y)) else {
            continue;
        };
        let Some((nix, niy)) = next_coord_index(ix, iy, *dir, nx, ny) else {
            continue;
        };
        let next = Point::new(xs[nix], ys[niy]);
        if hits(*point, next) {
            continue;
        }
        let cost =
            segment_length(*point, next) + ctx.penalty(query, *point, next, edge_check_margin);
        let state = state_of(nix, niy, *dir);
        let better = known.get(&state).is_none_or(|entry| cost < entry.0);
        if better {
            known.insert(state, (cost, usize::MAX, anchor));
            heap.push(RouteHeap {
                f: cost + heuristic(next),
                g: cost,
                state,
            });
        }
    }

    let mut move_costs: FastMap<usize, Option<f64>> = FastMap::default();
    let mut best_end: Option<(f64, usize, usize)> = None;
    let mut expanded = 0usize;
    while let Some(item) = heap.pop() {
        let Some(entry) = known.get(&item.state) else {
            continue;
        };
        if item.g > entry.0 + 1e-9 {
            continue;
        }
        if let Some((best_cost, ..)) = best_end {
            if item.f >= best_cost {
                break;
            }
        }
        expanded += 1;
        if expanded > ROUTE_EXPANSION_LIMIT {
            break;
        }
        let state = item.state;
        let dir = state % 4;
        let cell = state / 4;
        let ix = cell / ny;
        let iy = cell % ny;
        let point = Point::new(xs[ix], ys[iy]);
        for &(tix, tiy, tdir, anchor) in &target_cells {
            let arrives = tix == ix && tiy == iy && tdir == dir;
            if arrives && best_end.is_none_or(|(cost, ..)| item.g < cost) {
                best_end = Some((item.g, state, anchor));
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
            let length = segment_length(point, next);
            if length < 0.01 {
                continue;
            }
            // The cost of a grid move does not depend on how it is reached.
            let move_key = state_of(ix, iy, ndir);
            let penalty = match move_costs.get(&move_key) {
                Some(cached) => *cached,
                None => {
                    let computed = if hits(point, next) {
                        None
                    } else {
                        Some(ctx.penalty(query, point, next, edge_check_margin))
                    };
                    move_costs.insert(move_key, computed);
                    computed
                }
            };
            let Some(penalty) = penalty else {
                continue;
            };
            let bend = if ndir != dir { ROUTE_BEND_PENALTY } else { 0.0 };
            let cost = item.g + length + bend + penalty;
            let next_state = state_of(nix, niy, ndir);
            let better = known
                .get(&next_state)
                .is_none_or(|entry| cost < entry.0 - 1e-9);
            if better {
                let seed = known.get(&state).map_or(usize::MAX, |entry| entry.2);
                known.insert(next_state, (cost, state, seed));
                heap.push(RouteHeap {
                    f: cost + heuristic(next),
                    g: cost,
                    state: next_state,
                });
            }
        }
    }
    let (best_cost, end_state, end_anchor) = best_end?;
    // Reconstruct states from the end back to the seed.
    let mut chain: Vec<usize> = Vec::new();
    let mut cursor = end_state;
    let mut guard = 0usize;
    while guard < known.len() + 8 {
        chain.push(cursor);
        let entry = known.get(&cursor)?;
        if entry.1 == usize::MAX {
            break;
        }
        cursor = entry.1;
        guard += 1;
    }
    let seed_state = *chain.last()?;
    let start_anchor = known.get(&seed_state)?.2;
    let mut points: Vec<Point> = vec![source.anchors.get(start_anchor)?.1];
    for state in chain.iter().rev() {
        let cell = *state / 4;
        let ix = cell / ny;
        let iy = cell % ny;
        points.push(Point::new(xs[ix], ys[iy]));
    }
    points.push(target.anchors.get(end_anchor)?.1);
    let points = simplify_path(points);
    if points.len() < 2 {
        return None;
    }
    Some(RoutedPath {
        cost: best_cost,
        points,
    })
}

/// Interior vertices of a full polyline (the two anchors are implied by the
/// elements). A straight route keeps one midpoint so it is stored explicitly.
fn interior_waypoints(points: &[Point]) -> Vec<Point> {
    if points.len() < 2 {
        return Vec::new();
    }
    let first = points[0];
    let last = points[points.len() - 1];
    let mut interior = points[1..points.len() - 1].to_vec();
    if interior.is_empty() {
        interior.push(Point::new(
            (first.x + last.x) / 2.0,
            (first.y + last.y) / 2.0,
        ));
    }
    interior
}

/// Inflated outlines of the nodes that two relationships share. Segments of
/// the other edge inside these zones are ignored when comparing routes, so
/// edges leaving one node are only reported where they really run together.
fn shared_endpoint_zones(
    diagram: &Diagram,
    a: (&str, &str),
    b: (&str, &str),
    options: &LayoutOptions,
) -> Vec<Rect> {
    let mut ids: Vec<&str> = Vec::new();
    for id in [a.0, a.1] {
        if (id == b.0 || id == b.1) && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.into_iter()
        .filter_map(|id| diagram.element(id))
        .map(|element| Rect::of(element).inflate(options.node_edge))
        .collect()
}

/// `trimmed_segments` of one segment, without allocating when there is no
/// zone to cut.
fn trimmed_pair(a: Point, b: Point, zones: &[Rect]) -> Vec<(Point, Point)> {
    if zones.is_empty() {
        return if segment_length(a, b) > 0.5 {
            vec![(a, b)]
        } else {
            Vec::new()
        };
    }
    trimmed_segments(&[a, b], zones)
}

/// Segments of a polyline with the parts inside `zones` removed.
fn trimmed_segments(points: &[Point], zones: &[Rect]) -> Vec<(Point, Point)> {
    let mut segments = Vec::new();
    for (a, b) in segments_of(points) {
        let mut pieces = vec![(a, b)];
        for zone in zones {
            pieces = pieces
                .iter()
                .flat_map(|(p, q)| segment_outside_rect(*p, *q, *zone))
                .collect();
        }
        for (p, q) in pieces {
            if segment_length(p, q) > 0.5 {
                segments.push((p, q));
            }
        }
    }
    segments
}

/// Routes one relationship against the routes indexed in `ctx`. With a hint,
/// the route through the hint point is used while its cost stays within
/// `ROUTE_HINT_FACTOR`.
fn compute_route(
    ctx: &RoutingContext,
    diagram: &Diagram,
    slot: usize,
    hint: Option<Point>,
    options: &LayoutOptions,
) -> Option<Vec<Point>> {
    let rel = &diagram.relationships[slot];
    let from = diagram.element(&rel.from)?;
    let to = diagram.element(&rel.to)?;
    let query = ctx.query_for(diagram, slot);
    let source = Terminal::of_element(from);
    let target = Terminal::of_element(to);
    let direct = route_terminals(&source, &target, ctx, &query, options)?;
    let mut best = direct;
    if let Some(point) = hint {
        let via = Terminal::of_point(point);
        let first = route_terminals(&source, &via, ctx, &query, options);
        let second = route_terminals(&via, &target, ctx, &query, options);
        if let (Some(first), Some(second)) = (first, second) {
            let cost = first.cost + second.cost;
            if cost <= best.cost * ROUTE_HINT_FACTOR + 1e-9 {
                let mut points = first.points;
                points.extend(second.points.into_iter().skip(1));
                best = RoutedPath {
                    cost,
                    points: simplify_path(points),
                };
            }
        }
    }
    Some(interior_waypoints(&best.points))
}

fn is_routable_kind(diagram: &Diagram) -> bool {
    !matches!(
        diagram.kind,
        crate::catalog::DiagramKind::Sequence | crate::catalog::DiagramKind::Timing
    )
}

/// Computes the stored waypoints of one relationship, routed around every
/// unrelated element and away from every other relationship.
///
/// `hint` forces a bend through the point when that route costs at most
/// 1.5 times the best route. Returns `None` when the relationship cannot be
/// routed (unknown id, sequence or timing diagram, or no free path). Self-loops
/// return an empty list, which keeps their default loop shape.
pub fn route_relationship(
    diagram: &Diagram,
    rel_id: &str,
    hint: Option<Point>,
    options: &LayoutOptions,
) -> Option<Vec<Point>> {
    if !is_routable_kind(diagram) {
        return None;
    }
    let slot = diagram
        .relationships
        .iter()
        .position(|rel| rel.id == rel_id)?;
    let rel = &diagram.relationships[slot];
    if rel.from == rel.to {
        return Some(Vec::new());
    }
    let ctx = RoutingContext::with_all_routes(diagram, options);
    compute_route(&ctx, diagram, slot, hint, options)
}

/// True when the stored route of a relationship has no through-node,
/// near-node, overlap or too-close issue.
pub fn route_is_clean(diagram: &Diagram, rel_id: &str, options: &LayoutOptions) -> bool {
    !check_layout(diagram, options).iter().any(|issue| {
        is_route_issue(issue.kind) && issue.relationships.iter().any(|id| id == rel_id)
    })
}

fn is_route_issue(kind: LayoutIssueKind) -> bool {
    matches!(
        kind,
        LayoutIssueKind::EdgeThroughNode
            | LayoutIssueKind::EdgeNearNode
            | LayoutIssueKind::EdgeOverlap
            | LayoutIssueKind::EdgeTooClose
    )
}

/// Re-routes the given relationships in id order. Each route sees the routes
/// already stored, so edges spread apart instead of running together. A
/// relationship that cannot be routed keeps its previous waypoints. The
/// obstacle and segment structures are built once for the whole batch.
pub fn reroute_relationships(diagram: &mut Diagram, ids: &[String], options: &LayoutOptions) {
    if !is_routable_kind(diagram) {
        return;
    }
    let mut ordered: Vec<String> = ids.to_vec();
    ordered.sort();
    ordered.dedup();
    if ordered.is_empty() {
        return;
    }
    let mut ctx = RoutingContext::with_all_routes(diagram, options);
    for id in ordered {
        let Some(&slot) = ctx.rel_slot.get(&id) else {
            continue;
        };
        let rel = &diagram.relationships[slot];
        let points = if rel.from == rel.to {
            Vec::new()
        } else {
            match compute_route(&ctx, diagram, slot, None, options) {
                Some(points) => points,
                None => continue,
            }
        };
        diagram.relationships[slot].waypoints = points;
        ctx.refresh_rel(diagram, slot);
    }
}

/// Re-routes the relationships attached to moved elements (or to their
/// descendants), plus any relationship that the move left violating a
/// through-node, near-node, overlap or too-close rule.
pub fn reroute_attached(diagram: &mut Diagram, moved_ids: &[String], options: &LayoutOptions) {
    let dirty: BTreeSet<String> = check_layout(diagram, options)
        .iter()
        .filter(|issue| is_route_issue(issue.kind))
        .flat_map(|issue| issue.relationships.clone())
        .collect();
    let ids: Vec<String> = {
        let view: &Diagram = diagram;
        view.relationships
            .iter()
            .filter(|rel| {
                dirty.contains(&rel.id)
                    || moved_ids.iter().any(|moved| {
                        is_same_or_ancestor(view, moved, &rel.from)
                            || is_same_or_ancestor(view, moved, &rel.to)
                    })
            })
            .map(|rel| rel.id.clone())
            .collect()
    };
    reroute_relationships(diagram, &ids, options);
}

fn is_same_or_ancestor(diagram: &Diagram, ancestor: &str, id: &str) -> bool {
    id == ancestor || is_ancestor_element(diagram, ancestor, id)
}

fn route_structural_relationships(diagram: &mut Diagram, options: &LayoutOptions) {
    let total = diagram.relationships.len();
    // Each relationship only sees the ones before it.
    let mut ctx = RoutingContext::new(diagram, options);
    for index in 0..total {
        let rel = diagram.relationships[index].clone();
        if rel.from != rel.to {
            let routed = compute_route(&ctx, diagram, index, None, options);
            diagram.relationships[index].waypoints = routed.unwrap_or_default();
        }
        ctx.refresh_rel(diagram, index);
    }
}

/// Liang-Barsky clipping: the parameter interval of segment `a`-`b` inside `rect`.
fn clip_interval(a: Point, b: Point, rect: Rect) -> Option<(f64, f64)> {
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
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    if t0 <= t1 {
        Some((t0, t1))
    } else {
        None
    }
}

fn segment_intersects_rect(a: Point, b: Point, rect: Rect) -> bool {
    clip_interval(a, b, rect).is_some()
}

fn lerp_point(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The parts of segment `a`-`b` that lie outside `rect`.
fn segment_outside_rect(a: Point, b: Point, rect: Rect) -> Vec<(Point, Point)> {
    match clip_interval(a, b, rect) {
        None => vec![(a, b)],
        Some((t0, t1)) => {
            let mut pieces = Vec::new();
            if t0 > 1e-9 {
                pieces.push((a, lerp_point(a, b, t0)));
            }
            if t1 < 1.0 - 1e-9 {
                pieces.push((lerp_point(a, b, t1), b));
            }
            pieces
        }
    }
}

fn orientation(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// True when two segments cross at a point interior to both. Touching at an
/// endpoint or collinear overlap does not count (overlap is checked
/// separately).
fn segments_cross(a1: Point, a2: Point, b1: Point, b2: Point) -> bool {
    const EPS: f64 = 1e-6;
    let d1 = orientation(b1, b2, a1);
    let d2 = orientation(b1, b2, a2);
    let d3 = orientation(a1, a2, b1);
    let d4 = orientation(a1, a2, b2);
    ((d1 > EPS && d2 < -EPS) || (d1 < -EPS && d2 > EPS))
        && ((d3 > EPS && d4 < -EPS) || (d3 < -EPS && d4 > EPS))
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
    min_overlap: f64,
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
    if overlap <= min_overlap {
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

    // Node / edge spacing. A segment crossing the outline of an unrelated
    // element is a through-node problem; a segment only inside the node_edge
    // clearance is reported as too close.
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
            let outline = Rect::of(element);
            if segments
                .iter()
                .any(|(a, b)| segment_intersects_rect(*a, *b, outline))
            {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeThroughNode,
                    format!(
                        "relationship `{}` passes through element `{}`",
                        rel.id, element.id
                    ),
                    vec![element.id.clone()],
                    vec![rel.id.clone()],
                ));
                continue;
            }
            let zone = outline.inflate(options.node_edge);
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

    // Text fit: any name, stereotype or compartment line that the renderer
    // would cut with an ellipsis.
    for element in &active {
        if let Some(detail) = truncation_detail(element) {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::TextTruncated,
                format!("element `{}` has truncated text ({detail})", element.id),
                vec![element.id.clone()],
                Vec::new(),
            ));
        }
    }

    // Relationship labels: boxes must not collide with each other or with an
    // unrelated element.
    let anchors = label_anchors_for(diagram, &routed);
    let labels: Vec<(&Relationship, Rect)> = routed
        .iter()
        .filter_map(|(rel, _)| {
            let anchor = anchors.get(&rel.id)?;
            Some((*rel, label_box(&relationship_label(rel), *anchor)))
        })
        .collect();
    for i in 0..labels.len() {
        for j in (i + 1)..labels.len() {
            let (ra, a) = labels[i];
            let (rb, b) = labels[j];
            if matches!(rect_relation(a, b), RectRelation::Overlap) {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::LabelOverlap,
                    format!(
                        "labels of relationships `{}` and `{}` overlap",
                        ra.id, rb.id
                    ),
                    Vec::new(),
                    vec![ra.id.clone(), rb.id.clone()],
                ));
            }
        }
    }
    for (rel, label) in &labels {
        for element in &active {
            if is_ancestor_element(diagram, &element.id, &rel.from)
                || is_ancestor_element(diagram, &element.id, &rel.to)
            {
                continue;
            }
            if matches!(
                rect_relation(*label, Rect::of(element)),
                RectRelation::Overlap
            ) {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::LabelOverNode,
                    format!(
                        "label of relationship `{}` overlaps element `{}`",
                        rel.id, element.id
                    ),
                    vec![element.id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }

    // Edge / edge overlap, spacing and crossings. Edges sharing an endpoint are
    // compared too, ignoring the stretch within node_edge of the shared node.
    for i in 0..routed.len() {
        for j in (i + 1)..routed.len() {
            let (ra, pa) = &routed[i];
            let (rb, pb) = &routed[j];
            let zones = shared_endpoint_zones(
                diagram,
                (ra.from.as_str(), ra.to.as_str()),
                (rb.from.as_str(), rb.to.as_str()),
                options,
            );
            let seg_a = trimmed_segments(pa, &zones);
            let seg_b = trimmed_segments(pb, &zones);
            let mut reported = false;
            for (a1, a2) in &seg_a {
                for (b1, b2) in &seg_b {
                    if reported {
                        break;
                    }
                    if let Some((overlap, distance)) =
                        parallel_segment_violation(*a1, *a2, *b1, *b2, options.edge_edge, 4.0)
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
            let crossings: usize = seg_a
                .iter()
                .map(|(a1, a2)| {
                    seg_b
                        .iter()
                        .filter(|(b1, b2)| segments_cross(*a1, *a2, *b1, *b2))
                        .count()
                })
                .sum();
            if crossings > 0 {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeCrossing,
                    format!(
                        "relationships `{}` and `{}` cross {} time(s)",
                        ra.id, rb.id, crossings
                    ),
                    Vec::new(),
                    vec![ra.id.clone(), rb.id.clone()],
                ));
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

    // Size elements to their text before placement so spacing uses real widths.
    let unlocked: Vec<String> = nodes
        .iter()
        .filter(|(i, _)| !diagram.elements[*i].locked)
        .map(|(_, id)| id.clone())
        .collect();
    auto_size(diagram, &unlocked, &AutoSizeOptions::default());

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
    let lane_rels: Vec<&Relationship> = rels.clone();
    barycenter_sweeps(&mut lanes, &lane_rels, 4);

    // Room for relationship labels: the gap after each lane is at least the
    // widest label of an edge touching that lane (and its successor).
    let lane_of: BTreeMap<String, usize> = lanes
        .iter()
        .enumerate()
        .flat_map(|(li, (_, ids))| ids.iter().map(move |id| (id.clone(), li)))
        .collect();
    let label_extent = |rel: &Relationship| -> f64 {
        let text = relationship_label(rel);
        if text.trim().is_empty() {
            return 0.0;
        }
        match direction {
            LayoutDirection::LeftToRight => text::text_width(&text, text::LABEL_FONT_SIZE),
            LayoutDirection::TopToBottom => text::block_height(1, text::LABEL_FONT_SIZE),
        }
    };
    let mut lane_extra = vec![0.0_f64; lanes.len()];
    for rel in &rels {
        if let (Some(a), Some(b)) = (lane_of.get(&rel.from), lane_of.get(&rel.to)) {
            let lo = (*a).min(*b);
            let hi = (*a).max(*b);
            for slot in lane_extra.iter_mut().take(hi).skip(lo) {
                *slot = slot.max(label_extent(rel));
            }
        }
    }
    let secondary_label = match direction {
        LayoutDirection::LeftToRight => text::block_height(1, text::LABEL_FONT_SIZE),
        LayoutDirection::TopToBottom => rels
            .iter()
            .map(|rel| text::text_width(&relationship_label(rel), text::LABEL_FONT_SIZE))
            .fold(0.0_f64, f64::max),
    };
    let gap = gap.max(secondary_label + margin);

    for (lane_index, (_, ids)) in lanes.into_iter().enumerate() {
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
        let lane_gap = if lane_extra[lane_index] > 0.0 {
            sweep_gap.max(lane_extra[lane_index] + margin)
        } else {
            sweep_gap
        };
        cursor_primary += max_primary + lane_gap;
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

// ---------------------------------------------------------------------------
// Text fit, label geometry, auto-size and incremental placement.
// ---------------------------------------------------------------------------

/// Narrowest width auto-size will consider.
const MIN_AUTO_WIDTH: f64 = 24.0;
/// Upper bound when growing an element to fit its text.
const AUTO_SIZE_LIMIT: f64 = 900.0;

/// Default label text for relationship kinds that draw a stereotype-like label.
pub fn default_relationship_label(kind: &str) -> Option<&'static str> {
    match kind {
        "usage" => Some("«use»"),
        "import" => Some("«import»"),
        "access" => Some("«access»"),
        "merge" => Some("«merge»"),
        "include" => Some("«include»"),
        "extend" => Some("«extend»"),
        "deployment" => Some("«deploy»"),
        "manifest" => Some("«manifest»"),
        "extension" => Some("«extension»"),
        "exception_handler" => Some("«exception»"),
        "interface_provided" => Some("«provided»"),
        "interface_required" => Some("«required»"),
        _ => None,
    }
}

/// Text drawn on a relationship: its label (or the kind default) plus the
/// protocol, technology and direction annotations.
pub fn relationship_label(rel: &Relationship) -> String {
    let base = rel
        .label
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| default_relationship_label(rel.kind.as_str()).map(str::to_owned))
        .unwrap_or_default();
    relationship_label_with_base(rel, &base)
}

/// Appends the technology, protocol and direction props to `base`.
pub fn relationship_label_with_base(rel: &Relationship, base: &str) -> String {
    let mut label = base.trim().to_owned();
    if let Some(technology) = rel
        .props
        .get("technology")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        if rel.kind.as_str() == "c4_uses" {
            if label.is_empty() {
                label = format!("[{technology}]");
            } else {
                label = format!("{label} [{technology}]");
            }
        }
    }
    if let Some(protocol) = rel
        .props
        .get("protocol")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        if !label.contains(protocol) {
            if label.is_empty() {
                label = protocol.to_owned();
            } else {
                label = format!("{label} [{protocol}]");
            }
        }
    }
    if let Some(direction) = rel
        .props
        .get("direction")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        if direction == "bidirectional" && !label.to_ascii_lowercase().contains("bidirectional") {
            if label.is_empty() {
                label = "bidirectional".to_owned();
            } else {
                label = format!("{label} [bidirectional]");
            }
        }
    }
    label
}

/// Plain anchor (text baseline position) of a relationship label: the
/// midpoint of the polyline, lifted 9 units above the line. This is the
/// fallback of [`relationship_label_anchors`].
pub fn relationship_label_midpoint(points: &[Point]) -> Point {
    let Some(&first) = points.first() else {
        return Point::new(0.0, 0.0);
    };
    let total: f64 = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .sum();
    let mut remaining = total / 2.0;
    for pair in points.windows(2) {
        let len = segment_length(pair[0], pair[1]);
        if remaining <= len || len == 0.0 {
            let t = if len > 0.0 {
                (remaining / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Point::new(
                pair[0].x + (pair[1].x - pair[0].x) * t,
                pair[0].y + (pair[1].y - pair[0].y) * t - 9.0,
            );
        }
        remaining -= len;
    }
    first
}

/// Fractions along a segment tried for a label, in order.
const LABEL_T_STEPS: [f64; 3] = [0.5, 0.25, 0.75];

/// Candidate anchors for one polyline, most preferred first: segments ordered
/// by the distance of their middle from the middle of the whole line (ties go
/// to the earlier segment); on each segment the fractions 0.5, 0.25, 0.75; at
/// each point: above the line (dy -9), below (dy +16.2), right of it
/// (dx +(w/2+8), dy +4), left of it (dx -(w/2+8), dy +4). `w` is the label
/// text width.
fn label_candidates(points: &[Point], w: f64) -> Vec<Point> {
    let lens: Vec<f64> = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .collect();
    let total: f64 = lens.iter().sum();
    let mut order: Vec<(f64, usize, f64)> = Vec::new();
    let mut start = 0.0;
    for (i, len) in lens.iter().enumerate() {
        if *len > 0.0 {
            order.push(((start + len / 2.0 - total / 2.0).abs(), i, *len));
        }
        start += len;
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let side = w / 2.0 + 8.0;
    let mut out = Vec::new();
    for (_, i, _) in order {
        let (p, q) = (points[i], points[i + 1]);
        for t in LABEL_T_STEPS {
            let m = lerp_point(p, q, t);
            for (dx, dy) in [(0.0, -9.0), (0.0, 16.2), (side, 4.0), (-side, 4.0)] {
                out.push(Point::new(m.x + dx, m.y + dy));
            }
        }
    }
    out
}

/// Deterministic label anchors for every drawn relationship label.
///
/// Relationships are processed in id order. For each, the first candidate
/// (see `label_candidates`) whose label box touches neither an element (the
/// endpoints included; ancestors of the endpoints and background containers
/// excepted) nor an already placed label wins; when none is free the plain
/// midpoint ([`relationship_label_midpoint`]) is used. Sequence-diagram
/// messages are not included (the renderer lays them out on fixed rows).
pub fn relationship_label_anchors(diagram: &Diagram) -> BTreeMap<String, Point> {
    let routed: Vec<(&Relationship, Vec<Point>)> = diagram
        .relationships
        .iter()
        .filter(|rel| !(diagram.kind == crate::catalog::DiagramKind::Sequence && is_message(rel)))
        .filter_map(|rel| {
            let points = relationship_points(diagram, rel);
            (points.len() >= 2).then_some((rel, points))
        })
        .collect();
    label_anchors_for(diagram, &routed)
}

fn label_anchors_for(
    diagram: &Diagram,
    routed: &[(&Relationship, Vec<Point>)],
) -> BTreeMap<String, Point> {
    let mut sorted: Vec<&(&Relationship, Vec<Point>)> = routed.iter().collect();
    sorted.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    let rects: Vec<(&Element, Rect)> = diagram
        .elements
        .iter()
        .filter(|el| {
            !is_exempt_element(el)
                && finite(el.x)
                && finite(el.y)
                && finite(el.width)
                && finite(el.height)
        })
        .map(|el| (el, Rect::of(el)))
        .collect();
    let mut placed: Vec<Rect> = Vec::new();
    let mut anchors = BTreeMap::new();
    for (rel, points) in sorted {
        let text = relationship_label(rel);
        if text.trim().is_empty() {
            continue;
        }
        let width = text::text_width(&text, text::LABEL_FONT_SIZE);
        let blockers: Vec<Rect> = rects
            .iter()
            .filter(|(el, _)| {
                !is_ancestor_element(diagram, &el.id, &rel.from)
                    && !is_ancestor_element(diagram, &el.id, &rel.to)
            })
            .map(|(_, rect)| *rect)
            .collect();
        let free = |anchor: Point| {
            let boxed = label_box(&text, anchor);
            !blockers
                .iter()
                .chain(placed.iter())
                .any(|other| matches!(rect_relation(boxed, *other), RectRelation::Overlap))
        };
        let anchor = label_candidates(points, width)
            .into_iter()
            .find(|candidate| free(*candidate))
            .unwrap_or_else(|| relationship_label_midpoint(points));
        placed.push(label_box(&text, anchor));
        anchors.insert(rel.id.clone(), anchor);
    }
    anchors
}

/// Estimated box of a relationship label drawn at `anchor`.
fn label_box(text: &str, anchor: Point) -> Rect {
    let size = text::LABEL_FONT_SIZE;
    let w = text::text_width(text, size);
    Rect {
        x: anchor.x - w / 2.0 - 2.0,
        y: anchor.y - size * 0.9 - 2.0,
        w: w + 4.0,
        h: text::block_height(1, size) + 4.0,
    }
}

/// Names the kinds of text of `element` that the renderer would cut with an
/// ellipsis (see [`text::text_blocks`]).
fn truncation_detail(element: &Element) -> Option<String> {
    let roles = text::truncated_roles(element, element.width);
    (!roles.is_empty()).then(|| roles.join(", "))
}

/// Smallest element width, starting from `start_width` and never above
/// `AUTO_SIZE_LIMIT`, at which no text block of the element is truncated.
fn required_width(element: &Element, start_width: f64) -> f64 {
    let mut width = start_width.max(1.0).ceil();
    while width < AUTO_SIZE_LIMIT && !text::truncated_roles(element, width).is_empty() {
        width += 4.0;
    }
    width.min(AUTO_SIZE_LIMIT)
}

/// Options for [`auto_size`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoSizeOptions {
    /// Shrink elements back to the tightest width that still fits their text,
    /// never below the catalog default. Without `fit`, elements only grow.
    pub fit: bool,
}

/// Grows elements (never below their catalog width unless `fit` is set) so
/// their name, stereotype, attribute and operation lines are not truncated.
/// Returns the ids whose width changed. Geometry of other elements is untouched.
pub fn auto_size(diagram: &mut Diagram, ids: &[String], options: &AutoSizeOptions) -> Vec<String> {
    let mut targets: Vec<String> = ids.to_vec();
    targets.sort();
    targets.dedup();
    let mut changed = Vec::new();
    for id in targets {
        let Some(element) = diagram.element(&id) else {
            continue;
        };
        if !finite(element.width) || element.width <= 0.0 {
            continue;
        }
        let current = element.width;
        let catalog_min = element
            .kind
            .spec()
            .map(|spec| spec.width)
            .unwrap_or(current);
        let start = if options.fit {
            catalog_min.min(current)
        } else {
            current
        };
        let needed = required_width(element, start.max(MIN_AUTO_WIDTH));
        let target = if options.fit {
            needed.max(catalog_min).ceil()
        } else {
            needed.max(current).ceil()
        };
        if (target - current).abs() > 0.01 {
            if let Some(element) = diagram.element_mut(&id) {
                element.width = target;
                changed.push(id.clone());
            }
        }
    }
    changed
}

/// Lays out nodes of each layer in an order that reduces crossings: a few
/// deterministic barycenter sweeps down and up the layers.
fn barycenter_sweeps(lanes: &mut [(usize, Vec<String>)], rels: &[&Relationship], sweeps: usize) {
    let mut neighbours: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rel in rels {
        neighbours
            .entry(rel.from.clone())
            .or_default()
            .push(rel.to.clone());
        neighbours
            .entry(rel.to.clone())
            .or_default()
            .push(rel.from.clone());
    }
    let count = lanes.len();
    for sweep in 0..sweeps {
        let downward = sweep % 2 == 0;
        let order: Vec<usize> = if downward {
            (0..count).collect()
        } else {
            (0..count).rev().collect()
        };
        for li in order {
            let reference = if downward {
                li.checked_sub(1)
            } else {
                (li + 1 < count).then_some(li + 1)
            };
            let Some(ri) = reference else {
                continue;
            };
            let keyed: Vec<(f64, usize, String)> = {
                let pos: BTreeMap<&str, f64> = lanes[ri]
                    .1
                    .iter()
                    .enumerate()
                    .map(|(i, id)| (id.as_str(), i as f64))
                    .collect();
                lanes[li]
                    .1
                    .iter()
                    .enumerate()
                    .map(|(i, id)| {
                        let refs: Vec<f64> = neighbours
                            .get(id)
                            .map(|ns| {
                                ns.iter()
                                    .filter_map(|n| pos.get(n.as_str()).copied())
                                    .collect()
                            })
                            .unwrap_or_default();
                        let key = if refs.is_empty() {
                            i as f64
                        } else {
                            refs.iter().sum::<f64>() / refs.len() as f64
                        };
                        (key, i, id.clone())
                    })
                    .collect()
            };
            let mut keyed = keyed;
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            lanes[li].1 = keyed.into_iter().map(|(_, _, id)| id).collect();
        }
    }
}

/// Places elements that were just added (`new_ids`) near the barycenter of
/// their already placed neighbours, in the nearest free spot that respects
/// the margins. Existing elements never move. The new elements are sized to
/// their text first, and their relationships are rerouted afterwards.
pub fn place_new_elements(diagram: &mut Diagram, new_ids: &[String], options: &LayoutOptions) {
    let mut pending: Vec<String> = new_ids
        .iter()
        .filter(|id| diagram.element(id).is_some())
        .cloned()
        .collect();
    pending.sort();
    pending.dedup();
    if pending.is_empty() {
        return;
    }
    auto_size(diagram, &pending, &AutoSizeOptions::default());

    let margin = options.node_node.max(24.0);
    for id in pending.clone() {
        let Some(element) = diagram.element(&id).cloned() else {
            continue;
        };
        let remaining: BTreeSet<String> = pending.iter().cloned().collect();
        let centers: Vec<Point> = diagram
            .relationships
            .iter()
            .filter_map(|rel| {
                let other = if rel.from == id {
                    rel.to.as_str()
                } else if rel.to == id {
                    rel.from.as_str()
                } else {
                    return None;
                };
                if other == id || remaining.contains(other) {
                    return None;
                }
                diagram.element(other).map(|el| Rect::of(el).center())
            })
            .collect();
        let (preferred_x, preferred_y) = if centers.is_empty() {
            let right = diagram
                .elements
                .iter()
                .filter(|el| !remaining.contains(&el.id) && !is_exempt_element(el))
                .map(|el| el.x + el.width)
                .fold(f64::NEG_INFINITY, f64::max);
            let top = diagram
                .elements
                .iter()
                .filter(|el| !remaining.contains(&el.id) && !is_exempt_element(el))
                .map(|el| el.y)
                .fold(f64::INFINITY, f64::min);
            (
                if right.is_finite() {
                    right + margin * 2.0
                } else {
                    0.0
                },
                if top.is_finite() { top } else { 0.0 },
            )
        } else {
            let n = centers.len() as f64;
            let cx = centers.iter().map(|p| p.x).sum::<f64>() / n;
            let cy = centers.iter().map(|p| p.y).sum::<f64>() / n;
            (cx - element.width / 2.0, cy - element.height / 2.0)
        };
        let mut temp = diagram.clone();
        temp.elements.retain(|el| !remaining.contains(&el.id));
        let spot = find_free_position(
            &temp,
            element.width,
            element.height,
            preferred_x,
            preferred_y,
            options,
        );
        if let Some(el) = diagram.element_mut(&id) {
            el.x = spot.x.round();
            el.y = spot.y.round();
        }
        pending.retain(|other| other != &id);
    }
    reroute_attached(diagram, new_ids, options);
}

#[cfg(test)]
mod text_fit_tests {
    use super::*;
    use crate::catalog::DiagramKind;
    use crate::model::{Element, Relationship};

    fn class(id: &str, name: &str, x: f64, y: f64) -> Element {
        Element::with_catalog_size(id, "class", name, x, y)
    }

    fn kinds(diagram: &Diagram) -> Vec<LayoutIssueKind> {
        check_layout(diagram, &LayoutOptions::default())
            .into_iter()
            .map(|issue| issue.kind)
            .collect()
    }

    #[test]
    fn text_truncated_is_reported_and_fixed_by_auto_size() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Text").with_elements([Element::new(
            "a",
            "class",
            "A very long class name that cannot possibly fit",
            0.0,
            0.0,
            120.0,
            80.0,
        )]);
        assert!(kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
        let changed = auto_size(&mut diagram, &["a".to_owned()], &AutoSizeOptions::default());
        assert_eq!(changed, vec!["a".to_owned()]);
        assert!(diagram.element("a").unwrap().width > 120.0);
        assert!(!kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
    }

    #[test]
    fn auto_size_never_shrinks_without_fit() {
        let mut diagram =
            Diagram::new(DiagramKind::Class, "Shrink").with_elements([class("a", "A", 0.0, 0.0)]);
        diagram.element_mut("a").unwrap().width = 400.0;
        let changed = auto_size(&mut diagram, &["a".to_owned()], &AutoSizeOptions::default());
        assert!(changed.is_empty());
        assert_eq!(diagram.element("a").unwrap().width, 400.0);
        auto_size(
            &mut diagram,
            &["a".to_owned()],
            &AutoSizeOptions { fit: true },
        );
        let catalog = crate::model::ElementKind::from("class")
            .spec()
            .unwrap()
            .width;
        assert!(diagram.element("a").unwrap().width >= catalog);
        assert!(diagram.element("a").unwrap().width < 400.0);
    }

    #[test]
    fn label_overlap_is_reported() {
        let diagram = Diagram::new(DiagramKind::Class, "Labels")
            .with_elements([class("a", "A", 0.0, 0.0), class("b", "B", 400.0, 0.0)])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b")
                    .with_label("a long relationship label"),
                Relationship::new("r2", "association", "a", "b")
                    .with_label("another long relationship label"),
            ]);
        assert!(kinds(&diagram).contains(&LayoutIssueKind::LabelOverlap));
    }

    #[test]
    fn label_over_node_is_reported() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Label node")
            .with_elements([class("a", "A", 0.0, 0.0), class("b", "B", 400.0, 0.0)])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b").with_label("lbl")
            ]);
        for id in ["a", "b"] {
            let el = diagram.element_mut(id).unwrap();
            el.width = 100.0;
            el.height = 60.0;
        }
        // A node filling the whole gap leaves no free candidate, so the
        // fallback midpoint lands on it.
        let mut blocker = class("m", "M", 100.0, -300.0);
        blocker.width = 300.0;
        blocker.height = 600.0;
        diagram.elements.push(blocker);
        assert!(kinds(&diagram).contains(&LayoutIssueKind::LabelOverNode));
    }

    #[test]
    fn label_anchor_avoids_nodes_and_other_labels() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Label free")
            .with_elements([class("a", "A", 0.0, 0.0), class("b", "B", 400.0, 0.0)])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b").with_label("first"),
                Relationship::new("r2", "association", "a", "b").with_label("second"),
            ]);
        for id in ["a", "b"] {
            let el = diagram.element_mut(id).unwrap();
            el.width = 100.0;
            el.height = 60.0;
        }
        let anchors = relationship_label_anchors(&diagram);
        assert_eq!(anchors.len(), 2);
        let again = relationship_label_anchors(&diagram);
        assert_eq!(anchors, again);
        let boxes: Vec<Rect> = ["r1", "r2"]
            .iter()
            .map(|id| {
                let rel = diagram.relationships.iter().find(|r| &r.id == id).unwrap();
                label_box(&relationship_label(rel), anchors[*id])
            })
            .collect();
        assert!(!matches!(
            rect_relation(boxes[0], boxes[1]),
            RectRelation::Overlap
        ));
        for b in &boxes {
            for el in &diagram.elements {
                assert!(!matches!(
                    rect_relation(*b, Rect::of(el)),
                    RectRelation::Overlap
                ));
            }
        }
    }

    #[test]
    fn note_with_long_text_is_truncated_until_auto_size() {
        let mut note = Element::with_catalog_size("n", "note", "x", 0.0, 0.0);
        note.name = "word ".repeat(80);
        let mut diagram = Diagram::new(DiagramKind::Class, "Note").with_elements([note]);
        assert!(kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
        auto_size(&mut diagram, &["n".to_owned()], &AutoSizeOptions::default());
        assert!(!kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
    }

    #[test]
    fn class_with_long_attribute_is_fixed_by_auto_size() {
        let mut el = class("c", "C", 0.0, 0.0);
        el.attributes =
            vec!["veryLongAttributeName: Map<String, List<Integer>> = defaultValue".to_owned()];
        let mut diagram = Diagram::new(DiagramKind::Class, "Attr").with_elements([el]);
        assert!(kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
        auto_size(&mut diagram, &["c".to_owned()], &AutoSizeOptions::default());
        assert!(!kinds(&diagram).contains(&LayoutIssueKind::TextTruncated));
    }

    #[test]
    fn auto_layout_removes_crossings_and_separates_labels() {
        // A and B on the left, C and D on the right; A->D and B->C cross when
        // C is listed above D.
        let mut a = class("a", "A", 0.0, 0.0);
        let mut b = class("b", "B", 0.0, 200.0);
        let mut c = class("c", "C", 300.0, 0.0);
        let mut d = class("d", "D", 300.0, 200.0);
        for el in [&mut a, &mut b, &mut c, &mut d] {
            el.width = 120.0;
            el.height = 60.0;
        }
        let diagram = Diagram::new(DiagramKind::Class, "Cross")
            .with_elements([a, b, c, d])
            .with_relationships([
                Relationship::new("r1", "association", "a", "d").with_label("first label"),
                Relationship::new("r2", "association", "b", "c").with_label("second label"),
            ]);
        let laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let issues = check_layout(&laid, &LayoutOptions::default());
        assert!(!issues
            .iter()
            .any(|i| i.kind == LayoutIssueKind::EdgeCrossing));
        assert!(!issues
            .iter()
            .any(|i| i.kind == LayoutIssueKind::LabelOverlap));
        assert!(!issues
            .iter()
            .any(|i| i.kind == LayoutIssueKind::TextTruncated));
    }

    #[test]
    fn new_element_is_placed_next_to_its_neighbour() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Place")
            .with_elements([class("a", "A", 0.0, 0.0), class("b", "B", 400.0, 0.0)])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        diagram.elements.push(class("c", "C", 0.0, 0.0));
        diagram
            .relationships
            .push(Relationship::new("r2", "association", "a", "c"));
        let before: Vec<(f64, f64)> = ["a", "b"]
            .iter()
            .map(|id| {
                let el = diagram.element(id).unwrap();
                (el.x, el.y)
            })
            .collect();
        place_new_elements(&mut diagram, &["c".to_owned()], &LayoutOptions::default());
        let after: Vec<(f64, f64)> = ["a", "b"]
            .iter()
            .map(|id| {
                let el = diagram.element(id).unwrap();
                (el.x, el.y)
            })
            .collect();
        assert_eq!(before, after);
        let a = Rect::of(diagram.element("a").unwrap());
        let c = Rect::of(diagram.element("c").unwrap());
        let RectRelation::Clearance(distance) = rect_relation(a, c) else {
            panic!("new element overlaps its neighbour");
        };
        assert!(distance <= 120.0, "distance {distance}");
        let blocking: Vec<_> = check_layout(&diagram, &LayoutOptions::default())
            .into_iter()
            .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
            .filter(|issue| issue.kind.is_blocking(&LayoutOptions::default()))
            .collect();
        assert!(blocking.is_empty(), "{blocking:?}");
    }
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

        // A third node sitting on the route of r1 is a through-node problem.
        diagram.elements.push(Element::with_catalog_size(
            "blocker", "class", "Blocker", 380.0, 410.0,
        ));
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeThroughNode));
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

    fn polyline_of(diagram: &Diagram, id: &str) -> Vec<Point> {
        let rel = diagram.relationship(id).expect("relationship exists");
        relationship_points(diagram, rel)
    }

    fn passes_near(points: &[Point], target: Point, tolerance: f64) -> bool {
        let zone = Rect {
            x: target.x - tolerance,
            y: target.y - tolerance,
            w: tolerance * 2.0,
            h: tolerance * 2.0,
        };
        segments_of(points)
            .iter()
            .any(|(a, b)| segment_intersects_rect(*a, *b, zone))
    }

    fn route_by_id(diagram: &mut Diagram, id: &str, options: &LayoutOptions) {
        let points = route_relationship(diagram, id, None, options).expect("routable");
        diagram
            .relationships
            .iter_mut()
            .find(|rel| rel.id == id)
            .expect("relationship exists")
            .waypoints = points;
    }

    #[test]
    fn element_on_route_is_reported_as_through_node() {
        let diagram = Diagram::new(DiagramKind::Class, "Through")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 280.0, -10.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        let issues = check_layout(&diagram, &LayoutOptions::default());
        let through: Vec<&LayoutIssue> = issues
            .iter()
            .filter(|issue| issue.kind == LayoutIssueKind::EdgeThroughNode)
            .collect();
        assert_eq!(through.len(), 1);
        assert_eq!(through[0].elements, vec!["c".to_owned()]);
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeNearNode));
    }

    #[test]
    fn crossings_are_informational_unless_counted() {
        let diagram = Diagram::new(DiagramKind::Class, "Cross")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 300.0, -300.0),
                Element::with_catalog_size("d", "class", "D", 300.0, 300.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "c", "d"),
            ]);
        let options = LayoutOptions::default();
        let issues = check_layout(&diagram, &options);
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeCrossing));
        assert!(!LayoutIssueKind::EdgeCrossing.is_blocking(&options));
        assert!(LayoutIssueKind::EdgeCrossing.is_blocking(&options.with_crossings_as_errors()));
        assert!(LayoutIssueKind::EdgeThroughNode.is_blocking(&options));
    }

    #[test]
    fn long_overlap_from_a_shared_node_is_reported() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Shared")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 600.0, 300.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "a", "c"),
            ]);
        let centre_y = diagram.elements[0].y + diagram.elements[0].height / 2.0;
        diagram.relationships[1].waypoints = vec![
            Point::new(300.0, centre_y),
            Point::new(300.0, 300.0 + diagram.elements[2].height / 2.0),
        ];
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeOverlap
                && issue.relationships == vec!["r1".to_owned(), "r2".to_owned()]));
    }

    #[test]
    fn route_avoids_a_node_between_the_endpoints() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Avoid")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 280.0, -10.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        let options = LayoutOptions::default();
        route_by_id(&mut diagram, "r1", &options);
        assert!(route_is_clean(&diagram, "r1", &options));
        assert!(!diagram.relationships[0].waypoints.is_empty());
    }

    #[test]
    fn parallel_edges_between_the_same_nodes_do_not_overlap() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Parallel")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "a", "b"),
            ]);
        let options = LayoutOptions::default();
        reroute_relationships(&mut diagram, &["r1".to_owned(), "r2".to_owned()], &options);
        let issues = check_layout(&diagram, &options);
        assert!(!issues.iter().any(|issue| matches!(
            issue.kind,
            LayoutIssueKind::EdgeOverlap | LayoutIssueKind::EdgeTooClose
        )));
    }

    #[test]
    fn hint_forces_a_bend_when_the_detour_is_cheap() {
        let diagram = Diagram::new(DiagramKind::Class, "Hint")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        let options = LayoutOptions::default();
        let hint = Point::new(300.0, 100.0);
        let mut hinted = diagram.clone();
        let points =
            route_relationship(&hinted, "r1", Some(hint), &options).expect("routable with hint");
        hinted.relationships[0].waypoints = points;
        assert!(passes_near(&polyline_of(&hinted, "r1"), hint, 0.5));
        assert!(route_is_clean(&hinted, "r1", &options));
    }

    #[test]
    fn reroute_attached_clears_a_node_moved_onto_a_route() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Moved")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 280.0, 300.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        let options = LayoutOptions::default();
        route_by_id(&mut diagram, "r1", &options);
        assert!(route_is_clean(&diagram, "r1", &options));

        let index = diagram.elements.iter().position(|el| el.id == "c").unwrap();
        diagram.elements[index].y = -10.0;
        assert!(!route_is_clean(&diagram, "r1", &options));
        reroute_attached(&mut diagram, &["c".to_owned()], &options);
        assert!(route_is_clean(&diagram, "r1", &options));
    }

    #[test]
    fn routing_is_deterministic() {
        let mut first = Diagram::new(DiagramKind::Class, "Deterministic")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, 0.0),
                Element::with_catalog_size("c", "class", "C", 280.0, -10.0),
                Element::with_catalog_size("d", "class", "D", 300.0, 200.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "a", "d"),
                Relationship::new("r3", "association", "d", "b"),
            ]);
        let options = LayoutOptions::default();
        let ids: Vec<String> = ["r1", "r2", "r3"].iter().map(|s| s.to_string()).collect();
        let mut second = first.clone();
        reroute_relationships(&mut first, &ids, &options);
        reroute_relationships(&mut second, &ids, &options);
        assert_eq!(first, second);
    }
}
