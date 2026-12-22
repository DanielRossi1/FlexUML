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
//! Default margins are 24 (node-node), 24 (node-edge) and 16 (edge-edge).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::catalog::find_element;
use crate::model::{Diagram, Element, Point, Relationship};
use crate::text;

mod boundaries;
mod containers;
mod inner;
#[cfg(test)]
mod inner_tests;
mod locked;
pub mod metrics;
#[cfg(test)]
mod nested_tests;
mod neural;
#[cfg(test)]
mod neural_tests;
mod outline;
mod placement;
mod repair;
mod routing;
mod select;
mod structural;
mod texts;
#[cfg(test)]
mod texts_tests;
mod widen;
pub use locked::reattach_locked_routes;
use select::layout_structural;
#[doc(hidden)]
pub use select::{with_thread_count, worker_count};
pub use texts::multiplicity_anchor;
use texts::{label_anchors_for, label_box};
pub(crate) use texts::{multiplicity_room, text_lane_gap};

/// Default minimum distance between nodes.
pub const DEFAULT_NODE_NODE: f64 = 24.0;
/// Default minimum distance between a route and a node it does not attach to.
pub const DEFAULT_NODE_EDGE: f64 = 24.0;
/// Default minimum distance between parallel routes.
pub const DEFAULT_EDGE_EDGE: f64 = 16.0;

/// Allowed range for every layout margin (document, CLI, MCP and GUI).
pub const MARGIN_RANGE: std::ops::RangeInclusive<f64> = 4.0..=200.0;

/// Checks one margin against [`MARGIN_RANGE`], with a message naming it.
pub fn check_margin(name: &str, value: f64) -> Result<f64, String> {
    if value.is_finite() && MARGIN_RANGE.contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name} must be a number between {} and {}",
            MARGIN_RANGE.start(),
            MARGIN_RANGE.end()
        ))
    }
}

/// Clamps a margin into [`MARGIN_RANGE`] (non-finite values become `default`).
pub fn clamp_margin(value: f64, default: f64) -> f64 {
    if value.is_finite() {
        value.clamp(*MARGIN_RANGE.start(), *MARGIN_RANGE.end())
    } else {
        default
    }
}

impl crate::model::LayoutMargins {
    /// `None` when the margins equal the defaults, so a document never stores
    /// a `layout:` block that changes nothing.
    pub fn normalized(self) -> Option<Self> {
        let default = (DEFAULT_NODE_NODE, DEFAULT_NODE_EDGE, DEFAULT_EDGE_EDGE);
        ((self.node_node, self.node_edge, self.edge_edge) != default).then_some(self)
    }
}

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
            node_node: DEFAULT_NODE_NODE,
            node_edge: DEFAULT_NODE_EDGE,
            edge_edge: DEFAULT_EDGE_EDGE,
            include_isolated: true,
            count_crossings_as_errors: false,
        }
    }
}

impl LayoutOptions {
    pub fn with_margins(node_node: f64, node_edge: f64, edge_edge: f64) -> Self {
        Self {
            node_node: clamp_margin(node_node, DEFAULT_NODE_NODE),
            node_edge: clamp_margin(node_edge, DEFAULT_NODE_EDGE),
            edge_edge: clamp_margin(edge_edge, DEFAULT_EDGE_EDGE),
            include_isolated: true,
            count_crossings_as_errors: false,
        }
    }

    /// Options for a diagram: the document margins when it carries them,
    /// the defaults otherwise.
    pub fn for_diagram(diagram: &Diagram) -> Self {
        Self::default().with_diagram(diagram)
    }

    /// Replaces the three margins with the document's, when it has any.
    pub fn with_diagram(mut self, diagram: &Diagram) -> Self {
        if let Some(margins) = diagram.layout {
            self.node_node = clamp_margin(margins.node_node, DEFAULT_NODE_NODE);
            self.node_edge = clamp_margin(margins.node_edge, DEFAULT_NODE_EDGE);
            self.edge_edge = clamp_margin(margins.edge_edge, DEFAULT_EDGE_EDGE);
        }
        self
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
    EdgeAlongBorder,
    EdgeShortStub,
    EdgeJog,
    EdgeOverlap,
    EdgeTooClose,
    EdgeCrossing,
    IsolatedElement,
    TextTruncated,
    LabelOverlap,
    LabelOverNode,
    ContainerTooSmall,
    ContainerTooLoose,
    LabelOverOwnEndpoint,
    LabelOverTitle,
    EdgeOverText,
    EdgeAlongBand,
    EdgeSideIgnored,
    LabelOverBorder,
    EdgeReentersContainer,
    EdgeEndDetached,
}

impl LayoutIssueKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::NodeOverlap => "node_overlap",
            Self::NodeTooClose => "node_too_close",
            Self::EdgeThroughNode => "edge_through_node",
            Self::EdgeNearNode => "edge_near_node",
            Self::EdgeAlongBorder => "edge_along_border",
            Self::EdgeShortStub => "edge_short_stub",
            Self::EdgeJog => "edge_jog",
            Self::EdgeOverlap => "edge_overlap",
            Self::EdgeTooClose => "edge_too_close",
            Self::EdgeCrossing => "edge_crossing",
            Self::IsolatedElement => "isolated_element",
            Self::TextTruncated => "text_truncated",
            Self::LabelOverlap => "label_overlap",
            Self::LabelOverNode => "label_over_node",
            Self::ContainerTooSmall => "container_too_small",
            Self::ContainerTooLoose => "container_too_loose",
            Self::LabelOverOwnEndpoint => "label_over_own_endpoint",
            Self::LabelOverTitle => "label_over_title",
            Self::EdgeOverText => "edge_over_text",
            Self::EdgeAlongBand => "edge_along_band",
            Self::EdgeSideIgnored => "edge_side_ignored",
            Self::LabelOverBorder => "label_over_border",
            Self::EdgeReentersContainer => "edge_reenters_container",
            Self::EdgeEndDetached => "edge_end_detached",
        }
    }

    /// True when the issue makes strict checks and edit guards fail. Edge
    /// crossings only block when `count_crossings_as_errors` is set.
    pub fn is_blocking(self, options: &LayoutOptions) -> bool {
        match self {
            Self::EdgeCrossing => options.count_crossings_as_errors,
            Self::ContainerTooLoose
            | Self::EdgeOverText
            | Self::EdgeAlongBand
            | Self::EdgeShortStub
            | Self::EdgeJog
            | Self::EdgeSideIgnored
            | Self::EdgeReentersContainer
            | Self::LabelOverBorder => false,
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

/// True for a nested element that has to keep its distance from the other
/// children of its container. Bars, lifelines and timing states touch each
/// other on purpose.
fn keeps_sibling_margin(element: &Element) -> bool {
    let kind = element.kind.as_str();
    element.parent.is_some()
        && kind != "port"
        && kind != "activation"
        && kind != "timing_state"
        && !kind.ends_with("lifeline")
        && !is_back_kind(kind)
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

/// Boundary anchor of an element toward a target point, on its bounding box
/// (ellipses, diamonds and actors have their own). [`relationship_points`]
/// then moves orthogonal ends onto the drawn outline.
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
    if let Some(point) = outline::figure_anchor(element, target) {
        return point;
    }
    match element.kind.as_str() {
        "decision_node" | "merge_node" | "choice_pseudo" => {
            // The diamond is drawn 2 inside its box.
            let t = 1.0 / (dx.abs() / (hw - 2.0).max(1.0) + dy.abs() / (hh - 2.0).max(1.0));
            Point::new(c.x + dx * t, c.y + dy * t)
        }
        _ => {
            let t = boundary_t(hw, hh, dx, dy);
            Point::new(c.x + dx * t, c.y + dy * t)
        }
    }
}

/// The box of an actor that routes attach to: the figure without the name
/// under it.
fn actor_figure(element: &Element) -> Option<Rect> {
    (element.kind.as_str() == "actor").then(|| {
        let rect = Rect::of(element);
        Rect {
            x: rect.x,
            y: rect.y + 12.0,
            w: rect.w,
            h: rect.h.min(72.0),
        }
    })
}

/// Anchor where a route leaves or enters an element's box, toward its first or
/// last waypoint. A waypoint level with a side projects onto that side, so
/// ports keep their exact position and the first leg stays orthogonal. An
/// actor's box is its figure.
fn waypoint_anchor(element: &Element, target: Point) -> Point {
    let rect = actor_figure(element).unwrap_or_else(|| Rect::of(element));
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
    // Nearly aligned ends give one straight run.
    if dx.abs() < 10.0 {
        let x = (start.x + end.x) / 2.0;
        return vec![Point::new(x, start.y), Point::new(x, end.y)];
    }
    if dy.abs() < 10.0 {
        let y = (start.y + end.y) / 2.0;
        return vec![Point::new(start.x, y), Point::new(end.x, y)];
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
/// user-defined waypoints: the route between the element boxes with both ends
/// moved onto the drawn outlines. The renderer mirrors this logic.
pub fn relationship_points(diagram: &Diagram, rel: &Relationship) -> Vec<Point> {
    let mut points = box_points(diagram, rel);
    if let Some((outer, inner)) = inner::pair(diagram, rel) {
        let outer_first = rel.from == outer.id;
        outline::nested_route(&mut points, outer, inner, outer_first, true);
    } else if let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) {
        outline::reach_route(&mut points, from, to);
        outline::clip_route(&mut points, from, to);
    }
    points
}

/// The stored route on the outlines, without the bends that
/// [`relationship_points`] adds where an end passes beside a figure.
fn stored_points(diagram: &Diagram, rel: &Relationship) -> Vec<Point> {
    let mut points = box_points(diagram, rel);
    if let Some((outer, inner)) = inner::pair(diagram, rel) {
        let outer_first = rel.from == outer.id;
        outline::nested_route(&mut points, outer, inner, outer_first, false);
    } else if let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) {
        outline::clip_route(&mut points, from, to);
    }
    points
}

/// The polyline between the bounding boxes, as the router plans it.
fn box_points(diagram: &Diagram, rel: &Relationship) -> Vec<Point> {
    let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) else {
        return Vec::new();
    };
    let has_waypoints = rel
        .waypoints
        .iter()
        .any(|p| p.x.is_finite() && p.y.is_finite());
    if rel.from == rel.to && !has_waypoints {
        // Default shape of a self-loop that was never routed.
        let r = Rect::of(from);
        let x0 = r.right();
        let y0 = r.y + r.h * 0.32;
        let top = r.y - 6.0;
        return vec![
            Point::new(x0, y0),
            Point::new(x0 + 42.0, y0),
            Point::new(x0 + 42.0, top),
            Point::new(r.x + r.w * 0.62, top),
            Point::new(r.x + r.w * 0.62, r.y),
        ];
    }
    let nested = inner::pair(diagram, rel);
    if let Some((outer, child)) = nested {
        if !has_waypoints || inner::stale(rel, outer) {
            if let Some(points) = inner::default_route(diagram, rel, (outer, child)) {
                return points;
            }
        }
    }
    // Non-finite waypoints are dropped (the JS mirror does the same).
    let waypoints: Vec<Point> = rel
        .waypoints
        .iter()
        .copied()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    if !waypoints.is_empty() {
        let first = waypoints[0];
        let last = waypoints[waypoints.len() - 1];
        let mut start = waypoint_anchor(from, first);
        let mut end = waypoint_anchor(to, last);
        if let Some((outer, _)) = nested {
            if outer.id == rel.from {
                let next = waypoints.get(1).copied().unwrap_or(end);
                start = inner::outer_anchor(outer, first, next);
            } else {
                let next = waypoints.len().checked_sub(2).map(|i| waypoints[i]);
                end = inner::outer_anchor(outer, last, next.unwrap_or(start));
            }
        }
        let mut points = Vec::with_capacity(waypoints.len() + 2);
        points.push(start);
        points.extend(waypoints);
        points.push(end);
        return points;
    }
    let cf = Rect::of(from).center();
    let ct = Rect::of(to).center();
    let start = anchor_point(from, ct);
    let end = anchor_point(to, cf);
    orthogonal_route(start, end)
}

/// Small or pointed figures keep midpoint ports. Every other shape offers
/// several ports per side.
fn is_plain_rect(element: &Element) -> bool {
    match element.kind.as_str() {
        "decision_node" | "merge_node" | "choice_pseudo" | "actor" | "initial_node"
        | "initial_pseudo" | "final_node" | "final_state" | "flow_final_node"
        | "history_pseudo" | "provided_interface" | "required_interface" | "port" | "nn_op" => {
            false
        }
        _ => !matches!(
            crate::style::explicit_shape(element),
            Some(crate::style::Shape::Diamond | crate::style::Shape::Polygon)
        ),
    }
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
/// routed (unknown id, sequence or timing diagram, or no free path). A
/// self-loop is routed as a loop on a free side of its element.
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
    routing::route_batch(diagram, &[slot], hint.map(|point| (slot, point)), options)
        .into_iter()
        .next()
        .map(|(_, points)| points)
}

/// True when the stored route of a relationship has no through-node,
/// near-node, overlap, too-close or crossing issue.
pub fn route_is_clean(diagram: &Diagram, rel_id: &str, options: &LayoutOptions) -> bool {
    !check_layout(diagram, options).iter().any(|issue| {
        is_route_issue(issue.kind) && issue.relationships.iter().any(|id| id == rel_id)
    })
}

/// Splits `text` into alternating runs of ASCII digits and other characters.
fn natural_chunks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut previous: Option<bool> = None;
    for (index, ch) in text.char_indices() {
        let digit = ch.is_ascii_digit();
        if previous.is_some_and(|p| p != digit) {
            chunks.push(&text[start..index]);
            start = index;
        }
        previous = Some(digit);
    }
    if start < text.len() {
        chunks.push(&text[start..]);
    }
    chunks
}

/// Natural string order: digit runs compare by value, so `r2` sorts before
/// `r10`. Falls back to plain string order for ties. The JS mirror is
/// `naturalCmp`.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (ca, cb) = (natural_chunks(a), natural_chunks(b));
    for (x, y) in ca.iter().zip(cb.iter()) {
        let both_digits = x.starts_with(|c: char| c.is_ascii_digit())
            && y.starts_with(|c: char| c.is_ascii_digit());
        let order = if both_digits {
            let (tx, ty) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
            tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty))
        } else {
            x.cmp(y)
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    ca.len().cmp(&cb.len()).then_with(|| a.cmp(b))
}

/// Box around a route, to skip pairs that cannot touch each other.
struct RouteBounds {
    min: (f64, f64),
    max: (f64, f64),
    longest: f64,
}

impl RouteBounds {
    fn of(points: &[Point]) -> Self {
        let mut bounds = RouteBounds {
            min: (f64::INFINITY, f64::INFINITY),
            max: (f64::NEG_INFINITY, f64::NEG_INFINITY),
            longest: 0.0,
        };
        for p in points {
            bounds.min = (bounds.min.0.min(p.x), bounds.min.1.min(p.y));
            bounds.max = (bounds.max.0.max(p.x), bounds.max.1.max(p.y));
        }
        for (a, b) in segments_of(points) {
            bounds.longest = bounds.longest.max(segment_length(a, b));
        }
        bounds
    }

    /// The reach grows with the segment length because almost parallel
    /// segments may drift apart by a few percent.
    fn far_from(&self, other: &Self, margin: f64) -> bool {
        let reach = margin.max(0.0) + 8.0 + 0.05 * self.longest.max(other.longest);
        self.min.0 - other.max.0 > reach
            || other.min.0 - self.max.0 > reach
            || self.min.1 - other.max.1 > reach
            || other.min.1 - self.max.1 > reach
    }
}

fn is_route_issue(kind: LayoutIssueKind) -> bool {
    matches!(
        kind,
        LayoutIssueKind::EdgeThroughNode
            | LayoutIssueKind::EdgeNearNode
            | LayoutIssueKind::EdgeAlongBorder
            | LayoutIssueKind::EdgeOverlap
            | LayoutIssueKind::EdgeTooClose
            | LayoutIssueKind::EdgeCrossing
            | LayoutIssueKind::EdgeEndDetached
    )
}

/// Re-routes the given relationships together (see `routing::route_batch`):
/// the result depends on the element geometry and on the routes that are not
/// re-routed, never on the previous waypoints of the batch. A relationship
/// that cannot be routed is left with the default line.
pub fn reroute_relationships(diagram: &mut Diagram, ids: &[String], options: &LayoutOptions) {
    if !is_routable_kind(diagram) {
        return;
    }
    let mut slots: Vec<usize> = Vec::new();
    for id in ids {
        if let Some(slot) = diagram.relationships.iter().position(|rel| rel.id == *id) {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    slots.retain(|slot| !diagram.relationships[*slot].locked);
    for slot in &slots {
        if diagram.relationships[*slot].from == diagram.relationships[*slot].to {
            diagram.relationships[*slot].waypoints = Vec::new();
        }
    }
    let routed = routing::route_batch(diagram, &slots, None, options);
    // Without a new route the old waypoints may belong to an old position, so
    // the default line is drawn and the checker reports what it breaks.
    for slot in &slots {
        diagram.relationships[*slot].waypoints = Vec::new();
    }
    for (slot, points) in routed {
        diagram.relationships[slot].waypoints = points;
    }
}

/// Sets the box of container `id` to its content (children, internal routes
/// and labels) plus padding and title band, keeping the content in place: only
/// the container's own x, y, width and height change. Returns `None` when the
/// element is missing, locked, has no children or is not in a diagram kind
/// with containers. The relationships attached to the container or inside it
/// are re-routed (locked routes stay).
pub fn fit_container(diagram: &Diagram, id: &str, options: &LayoutOptions) -> Option<Diagram> {
    if diagram.element(id)?.locked {
        return None;
    }
    let fit = containers::container_fits(diagram, options)
        .into_iter()
        .find(|fit| fit.id == id)?;
    let container = diagram.element(id)?;
    let header = structural::header_of(container);
    let mut next = diagram.clone();
    let target = next.elements.iter_mut().find(|el| el.id == id)?;
    target.x = fit.placed.x - options.edge_edge;
    target.y = fit.placed.y - header;
    target.width = fit.required.0;
    target.height = fit.required.1;
    reattach_locked_routes(diagram, &mut next);
    reroute_attached(&mut next, &[id.to_owned()], options);
    Some(next)
}

/// Re-routes the relationships attached to moved elements (or to their
/// descendants), plus any relationship that the move left violating a
/// through-node, near-node, overlap, too-close or crossing rule.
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
            .filter(|rel| dirty.contains(&rel.id) || is_attached(view, moved_ids, rel))
            .map(|rel| rel.id.clone())
            .collect()
    };
    reroute_relationships(diagram, &ids, options);
}

/// `reroute_attached` for a move whose start is known. Only the attached
/// relationships and those the move itself made worse are routed again. An
/// issue that was already there before the move is left as it is.
pub fn reroute_after_move(
    previous: &Diagram,
    diagram: &mut Diagram,
    moved_ids: &[String],
    options: &LayoutOptions,
) {
    let old: HashSet<_> = check_layout(previous, options)
        .into_iter()
        .filter(|issue| is_route_issue(issue.kind))
        .map(issue_identity)
        .collect();
    let attached: HashSet<String> = diagram
        .relationships
        .iter()
        .filter(|rel| is_attached(diagram, moved_ids, rel))
        .map(|rel| rel.id.clone())
        .collect();
    let mut ids = attached.clone();
    for issue in check_layout(diagram, options) {
        // An issue with an attached route goes away with that route, so the
        // other side of it stays.
        if !is_route_issue(issue.kind) || issue.relationships.iter().any(|id| attached.contains(id))
        {
            continue;
        }
        let identity = issue_identity(issue);
        if !old.contains(&identity) {
            ids.extend(identity.2);
        }
    }
    let ids: Vec<String> = diagram
        .relationships
        .iter()
        .filter(|rel| ids.contains(&rel.id))
        .map(|rel| rel.id.clone())
        .collect();
    reroute_relationships(diagram, &ids, options);
}

/// What makes two issues the same one: kind, elements and relationships.
fn issue_identity(issue: LayoutIssue) -> (&'static str, Vec<String>, Vec<String>) {
    let LayoutIssue {
        kind,
        mut elements,
        mut relationships,
        ..
    } = issue;
    elements.sort();
    relationships.sort();
    (kind.id(), elements, relationships)
}

fn is_attached(diagram: &Diagram, moved_ids: &[String], rel: &Relationship) -> bool {
    moved_ids.iter().any(|moved| {
        is_same_or_ancestor(diagram, moved, &rel.from)
            || is_same_or_ancestor(diagram, moved, &rel.to)
    })
}

fn is_same_or_ancestor(diagram: &Diagram, ancestor: &str, id: &str) -> bool {
    id == ancestor || is_ancestor_element(diagram, ancestor, id)
}

/// True when some container holds both ends of the relationship.
fn is_internal(diagram: &Diagram, rel: &Relationship) -> bool {
    let mut cursor = diagram.element(&rel.from).and_then(|e| e.parent.as_deref());
    while let Some(id) = cursor {
        if is_ancestor_element(diagram, id, &rel.to) {
            return true;
        }
        cursor = diagram.element(id).and_then(|e| e.parent.as_deref());
    }
    false
}

/// Routes every relationship of a freshly placed diagram. A relationship that
/// cannot be routed keeps the default orthogonal line; the checker evaluates
/// that line, so whatever it breaks is still reported.
fn route_structural_relationships(
    diagram: &mut Diagram,
    options: &LayoutOptions,
    draft: bool,
    bend: f64,
) {
    let slots: Vec<usize> = (0..diagram.relationships.len())
        .filter(|slot| !diagram.relationships[*slot].locked)
        .collect();
    for slot in &slots {
        diagram.relationships[*slot].waypoints = Vec::new();
    }
    // A draft routes only what a container has to hold; the rest keeps the
    // default line until the final pass.
    let batch: Vec<usize> = if draft {
        slots
            .iter()
            .copied()
            .filter(|slot| is_internal(diagram, &diagram.relationships[*slot]))
            .collect()
    } else {
        slots
    };
    for (slot, points) in routing::route_batch_with(diagram, &batch, None, options, !draft, bend) {
        diagram.relationships[slot].waypoints = points;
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

/// Signed distance of `p` from the line through `a`-`b` (0 for a degenerate
/// line).
fn line_distance(a: Point, b: Point, p: Point) -> f64 {
    let length = segment_length(a, b);
    if length < 1e-12 {
        0.0
    } else {
        orientation(a, b, p) / length
    }
}

/// Tolerance, in layout units, for "lies on the line" tests.
const ON_LINE_TOL: f64 = 0.05;

/// Crossing test for one routing move `a`-`b` against a routed segment
/// `c`-`d`, with a half-open rule: the move counts when it passes through the
/// interior of `c`-`d` or when it ENDS on that interior (arriving from one
/// side); starting on it does not count, so consecutive moves of one route
/// never count the same crossing twice.
fn move_crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let da = line_distance(c, d, a);
    let db = line_distance(c, d, b);
    let dc = line_distance(a, b, c);
    let dd = line_distance(a, b, d);
    let b_straddles_move_line =
        (dc > ON_LINE_TOL && dd < -ON_LINE_TOL) || (dc < -ON_LINE_TOL && dd > ON_LINE_TOL);
    if !b_straddles_move_line {
        return false;
    }
    let start_off = da.abs() > ON_LINE_TOL;
    let passes = (da > ON_LINE_TOL && db < -ON_LINE_TOL) || (da < -ON_LINE_TOL && db > ON_LINE_TOL);
    passes || (start_off && db.abs() <= ON_LINE_TOL)
}

/// Crossings between two sets of trimmed segments (each in polyline order):
/// proper interior crossings, plus vertex crossings where a polyline vertex
/// lies on the interior of a segment of the other and its two neighbouring
/// segments are on opposite sides of it.
fn count_crossings(seg_a: &[(Point, Point)], seg_b: &[(Point, Point)]) -> usize {
    let mut count = 0;
    for (a1, a2) in seg_a {
        for (b1, b2) in seg_b {
            if segments_cross(*a1, *a2, *b1, *b2) {
                count += 1;
            }
        }
    }
    count + vertex_crossings(seg_a, seg_b) + vertex_crossings(seg_b, seg_a)
}

/// Vertex crossings of the vertices of `mine` over the segments of `other`.
fn vertex_crossings(mine: &[(Point, Point)], other: &[(Point, Point)]) -> usize {
    let mut count = 0;
    for pair in mine.windows(2) {
        let (p, v) = pair[0];
        let (n0, n) = pair[1];
        if segment_length(v, n0) > 1e-6 {
            continue;
        }
        for (c, d) in other {
            if segments_cross(p, v, *c, *d) || segments_cross(n0, n, *c, *d) {
                continue;
            }
            let length = segment_length(*c, *d);
            let along = ((v.x - c.x) * (d.x - c.x) + (v.y - c.y) * (d.y - c.y)) / length;
            if along <= 0.5 || along >= length - 0.5 || line_distance(*c, *d, v).abs() > 1e-3 {
                continue;
            }
            let before = line_distance(*c, *d, p);
            let after = line_distance(*c, *d, n);
            if (before > 1e-3 && after < -1e-3) || (before < -1e-3 && after > 1e-3) {
                count += 1;
            }
        }
    }
    count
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
    // Perpendicular distance from the line of a to the nearer end of b.
    let perp_of = |p: Point| ((p.x - a1.x) * -uy + (p.y - a1.y) * ux).abs();
    let perp = perp_of(b1).min(perp_of(b2));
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

/// Routes that run parallel to the visible border of a container (or to the
/// lower edge of its title band) closer than `edge_edge`. Crossing a border at a
/// right angle is fine.
fn border_issues(
    diagram: &Diagram,
    routed: &[(&Relationship, Vec<Point>)],
    options: &LayoutOptions,
) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for container in &diagram.elements {
        let has_children = diagram.elements.iter().any(|other| {
            other.parent.as_deref() == Some(container.id.as_str()) && other.kind.as_str() != "port"
        });
        if !has_children
            || container.kind.as_str() == "port"
            || !(finite(container.x)
                && finite(container.y)
                && finite(container.width)
                && finite(container.height))
        {
            continue;
        }
        let borders = structural::outline_borders(container, Rect::of(container));
        for (rel, points) in routed {
            let near = segments_of(points).iter().any(|(a, b)| {
                let horiz = (a.y - b.y).abs() < 0.05;
                if !horiz && (a.x - b.x).abs() >= 0.05 {
                    return false;
                }
                let (c, lo, hi) = if horiz {
                    (a.y, a.x.min(b.x), a.x.max(b.x))
                } else {
                    (a.x, a.y.min(b.y), a.y.max(b.y))
                };
                borders.iter().any(|ob| {
                    ob.horiz == horiz
                        && (ob.c - c).abs() < options.edge_edge
                        && ob.hi.min(hi) - ob.lo.max(lo) > 2.0
                })
            });
            if near {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeAlongBorder,
                    format!(
                        "relationship `{}` runs along the border of container `{}` closer than {:.1}",
                        rel.id, container.id, options.edge_edge
                    ),
                    vec![container.id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}

/// Number of times a route crosses the border of `rect` (a run along the
/// border does not count).
fn border_crossings(points: &[Point], rect: Rect) -> usize {
    let strictly = |v: f64, lo: f64, hi: f64| v > lo + 0.05 && v < hi - 0.05;
    segments_of(points)
        .iter()
        .map(|(a, b)| {
            let mut count = 0;
            if (a.y - b.y).abs() < 0.05 {
                if strictly(a.y, rect.y, rect.bottom()) {
                    let (lo, hi) = (a.x.min(b.x), a.x.max(b.x));
                    count += [rect.x, rect.right()]
                        .iter()
                        .filter(|x| strictly(**x, lo, hi))
                        .count();
                }
            } else if (a.x - b.x).abs() < 0.05 && strictly(a.x, rect.x, rect.right()) {
                let (lo, hi) = (a.y.min(b.y), a.y.max(b.y));
                count += [rect.y, rect.bottom()]
                    .iter()
                    .filter(|y| strictly(**y, lo, hi))
                    .count();
            }
            count
        })
        .sum()
}

/// Routes that cross the border of a container more often than their ends
/// need: once to enter a container that holds only the target, once to leave
/// one that holds only the source, never for a container that holds both or
/// neither end (warning).
fn reentry_issues(diagram: &Diagram, routed: &[(&Relationship, Vec<Point>)]) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, points) in routed {
        let Some((outer, _)) = inner::pair(diagram, rel) else {
            continue;
        };
        let area = Rect::of(outer).inflate(0.5);
        let outside = |p: &Point| p.x < area.x || p.x > area.right() || p.y < area.y;
        if points.iter().any(|p| outside(p) || p.y > area.bottom()) {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::EdgeReentersContainer,
                format!(
                    "relationship `{}` leaves container `{}`, which holds both ends",
                    rel.id, outer.id
                ),
                vec![outer.id.clone()],
                vec![rel.id.clone()],
            ));
        }
    }
    for container in &diagram.elements {
        if container.kind.as_str() == "port"
            || !(finite(container.x)
                && finite(container.y)
                && finite(container.width)
                && finite(container.height))
            || !diagram
                .elements
                .iter()
                .any(|other| other.parent.as_deref() == Some(container.id.as_str()))
        {
            continue;
        }
        let rect = Rect::of(container);
        for (rel, points) in routed {
            let ends = [&rel.from, &rel.to];
            if rel.from == rel.to
                || ends.iter().any(|id| {
                    **id == container.id
                        || diagram
                            .element(id)
                            .is_none_or(|element| element.kind.as_str() == "port")
                })
            {
                continue;
            }
            let inside = |id: &str| is_ancestor_element(diagram, &container.id, id);
            let needed = usize::from(inside(&rel.from) != inside(&rel.to));
            if border_crossings(points, rect) > needed {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeReentersContainer,
                    format!(
                        "relationship `{}` crosses the border of container `{}` more often than needed",
                        rel.id, container.id
                    ),
                    vec![container.id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}

/// Overshoot a route may turn back on, and depth a leg may reach into its own
/// end, before it is reported.
const BACKTRACK: f64 = 4.0;

/// Short terminal stubs and tiny jogs of every route (both warnings).
/// Ends drawn farther than this from the outline of their element are broken.
const ATTACH_TOLERANCE: f64 = 1.0;

/// Route ends that touch nothing: every drawn end must lie on the outline its
/// element draws. Ends on one small figure may sit closer than `edge_edge`
/// for that reason: the spacing rule ignores the stretch within `node_edge`
/// of a shared element.
fn detached_issues(diagram: &Diagram, routed: &[(&Relationship, Vec<Point>)]) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, drawn) in routed {
        let points = stored_points(diagram, rel);
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        for (id, point, shown) in [
            (&rel.from, *first, drawn.first()),
            (&rel.to, *last, drawn.last()),
        ] {
            let Some(element) = diagram.element(id) else {
                continue;
            };
            if !outline::attached(element, point, ATTACH_TOLERANCE) {
                // Say so when the picture already makes up for it.
                let bent = shown.is_some_and(|p| outline::attached(element, *p, ATTACH_TOLERANCE));
                let note = if bent {
                    " (the drawing is adjusted, route it again to store it)"
                } else {
                    ""
                };
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeEndDetached,
                    format!(
                        "relationship `{}` ends at ({:.0}, {:.0}) without touching element `{id}`{note}",
                        rel.id, point.x, point.y
                    ),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}

/// Routes that turn around and run back over their own line.
fn backtrack_issues(boxed: &[(&Relationship, Vec<Point>)]) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, points) in boxed {
        let mut legs = segments_of(points);
        legs.retain(|(a, b)| segment_length(*a, *b) > 0.5);
        let back = legs.windows(2).any(|pair| {
            let ((a, b), (c, d)) = (pair[0], pair[1]);
            let (ux, uy) = (b.x - a.x, b.y - a.y);
            let (vx, vy) = (d.x - c.x, d.y - c.y);
            let shorter = segment_length(a, b).min(segment_length(c, d));
            shorter > BACKTRACK
                && (ux * vy - uy * vx).abs() < 1e-6 * segment_length(a, b) * segment_length(c, d)
                && ux * vx + uy * vy < 0.0
        });
        if back {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::EdgeOverlap,
                format!("relationship `{}` doubles back on itself", rel.id),
                Vec::new(),
                vec![rel.id.clone()],
            ));
        }
    }
    issues
}

/// Routes with a leg that is neither horizontal nor vertical, as drawn. Only
/// typed waypoints do that, so it warns with the other faults of shape.
fn slant_issues(routed: &[(&Relationship, Vec<Point>)]) -> Vec<LayoutIssue> {
    routed
        .iter()
        .filter(|(_, points)| {
            segments_of(points)
                .iter()
                .any(|(a, b)| (a.x - b.x).abs() > 0.5 && (a.y - b.y).abs() > 0.5)
        })
        .map(|(rel, _)| {
            LayoutIssue::new(
                LayoutIssueKind::EdgeJog,
                format!("relationship `{}` has a slanted leg", rel.id),
                Vec::new(),
                vec![rel.id.clone()],
            )
        })
        .collect()
}

/// Routes with a straight leg through the inside of one of their own ends.
/// Diagonal lines are left out: they are already plain to see.
fn own_end_issues(diagram: &Diagram, boxed: &[(&Relationship, Vec<Point>)]) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, points) in boxed {
        let (Some(from), Some(to)) = (diagram.element(&rel.from), diagram.element(&rel.to)) else {
            continue;
        };
        // A route between a container and its content runs inside it, so only
        // the content end can be crossed.
        let ends = if let Some((_, content)) = inner::pair(diagram, rel) {
            vec![content]
        } else if is_ancestor_element(diagram, &from.id, &to.id)
            || is_ancestor_element(diagram, &to.id, &from.id)
            || (from.id != to.id
                && matches!(
                    rect_relation(Rect::of(from), Rect::of(to)),
                    RectRelation::Overlap
                ))
        {
            continue;
        } else if to.id == from.id {
            vec![from]
        } else {
            vec![from, to]
        };
        for element in ends {
            let inside = actor_figure(element)
                .unwrap_or_else(|| Rect::of(element))
                .inflate(-BACKTRACK);
            if inside.w <= 0.0 || inside.h <= 0.0 {
                continue;
            }
            let through = segments_of(points).into_iter().any(|(a, b)| {
                ((a.x - b.x).abs() < 0.05 || (a.y - b.y).abs() < 0.05)
                    && segment_intersects_rect(a, b, inside)
            });
            if through {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeThroughNode,
                    format!(
                        "relationship `{}` runs through its own end `{}`",
                        rel.id, element.id
                    ),
                    vec![element.id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}

/// Stubs and jogs are measured between the element boxes: the stretch from a
/// box to the drawn outline inside it is not part of the stub.
fn shape_issues(
    routed: &[(&Relationship, Vec<Point>)],
    options: &LayoutOptions,
) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, points) in routed {
        // A stored midpoint on a straight run is not a bend.
        let mut merged: Vec<Point> = Vec::with_capacity(points.len());
        for p in points {
            let len = merged.len();
            if len >= 2 {
                let (a, b) = (merged[len - 2], merged[len - 1]);
                let cross = (b.x - a.x) * (p.y - b.y) - (b.y - a.y) * (p.x - b.x);
                let dot = (b.x - a.x) * (p.x - b.x) + (b.y - a.y) * (p.y - b.y);
                if cross.abs() < 1e-6 && dot > 0.0 {
                    merged[len - 1] = *p;
                    continue;
                }
            }
            merged.push(*p);
        }
        let segments = segments_of(&merged);
        let n = segments.len();
        // A straight run between facing ports has no stub to speak of.
        if n >= 2 {
            let first = segment_length(segments[0].0, segments[0].1);
            let last = segment_length(segments[n - 1].0, segments[n - 1].1);
            if first < options.node_edge - 0.5 || last < options.node_edge - 0.5 {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeShortStub,
                    format!(
                        "relationship `{}` leaves or enters an element with a segment shorter than {:.1}",
                        rel.id, options.node_edge
                    ),
                    Vec::new(),
                    vec![rel.id.clone()],
                ));
            }
        }
        let axis = |a: Point, b: Point| -> Option<bool> {
            if (a.y - b.y).abs() < 0.05 && (a.x - b.x).abs() >= 0.05 {
                Some(true)
            } else if (a.x - b.x).abs() < 0.05 && (a.y - b.y).abs() >= 0.05 {
                Some(false)
            } else {
                None
            }
        };
        let jog = (1..n.saturating_sub(1)).any(|j| {
            let (a, b) = segments[j];
            let length = segment_length(a, b);
            let (Some(prev), Some(mid), Some(next)) = (
                axis(segments[j - 1].0, segments[j - 1].1),
                axis(a, b),
                axis(segments[j + 1].0, segments[j + 1].1),
            ) else {
                return false;
            };
            prev == next && prev != mid && length < options.edge_edge / 2.0 - 0.01
        });
        if jog {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::EdgeJog,
                format!(
                    "relationship `{}` has a leg shorter than {:.1} between two parallel segments",
                    rel.id,
                    options.edge_edge / 2.0
                ),
                Vec::new(),
                vec![rel.id.clone()],
            ));
        }
    }
    issues
}

/// Overlapping or crowded elements. A move only needs these, and they are far
/// cheaper than the full check.
pub fn node_spacing_issues(diagram: &Diagram, options: &LayoutOptions) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    let active = active_elements(diagram);

    // Node / node spacing: between top-level elements, and between the
    // children of one container. What a container holds stays inside it, so
    // its distance to anything outside is the container's.
    let nested: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| {
            keeps_sibling_margin(element)
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
        })
        .collect();
    for group in [&active, &nested] {
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                if a.parent != b.parent {
                    continue;
                }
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
    }

    issues
}

fn active_elements(diagram: &Diagram) -> Vec<&Element> {
    diagram
        .elements
        .iter()
        .filter(|element| {
            !is_exempt_element(element)
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
        })
        .collect()
}

/// Runs the layout guardrails and returns every issue found, in deterministic
/// order.
pub fn check_layout(diagram: &Diagram, options: &LayoutOptions) -> Vec<LayoutIssue> {
    check_layout_with(diagram, options, true)
}

/// `check_layout` comparing every pair of routes, as a reference for tests.
#[doc(hidden)]
pub fn check_layout_all_pairs(diagram: &Diagram, options: &LayoutOptions) -> Vec<LayoutIssue> {
    check_layout_with(diagram, options, false)
}

/// `skip_far` leaves out pairs of routes that are too far apart to matter.
/// Tests turn it off to compare the results.
fn check_layout_with(
    diagram: &Diagram,
    options: &LayoutOptions,
    skip_far: bool,
) -> Vec<LayoutIssue> {
    let mut issues = node_spacing_issues(diagram, options);
    let active = active_elements(diagram);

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
    // Obstacles for routes: the top-level nodes plus every container, nested
    // ones included (a route may enter a container only when one of its ends
    // is inside it).
    let has_children = |element: &Element| {
        diagram
            .elements
            .iter()
            .any(|e| e.parent.as_deref() == Some(element.id.as_str()))
    };
    let obstacles: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| {
            element.kind.as_str() != "port"
                && !is_back_kind(element.kind.as_str())
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height)
                && (element.parent.is_none() || has_children(element))
        })
        .collect();
    // Clearances and stubs are measured on the route between the element
    // boxes: the stretch from a box to the drawn outline inside it belongs to
    // that end (a port sits on the border of its classifier).
    let boxed: Vec<(&Relationship, Vec<Point>)> = routed
        .iter()
        .map(|(rel, _)| (*rel, box_points(diagram, rel)))
        .collect();
    for (rel, points) in &boxed {
        let segments = segments_of(points);
        if segments.is_empty() {
            continue;
        }
        for element in &obstacles {
            if element.id == rel.from || element.id == rel.to {
                // The stubs leave the element. Any other segment keeps the
                // node-edge clearance (just under it: a run exactly at the
                // stub length beside the element is fine).
                let nested = is_ancestor_element(diagram, &rel.from, &rel.to)
                    || is_ancestor_element(diagram, &rel.to, &rel.from);
                let inner = if segments.len() > 2 {
                    &segments[1..segments.len() - 1]
                } else {
                    &segments[..0]
                };
                let zone = Rect::of(element).inflate((options.node_edge - 0.5).max(0.0));
                if !nested
                    && inner
                        .iter()
                        .any(|(a, b)| segment_intersects_rect(*a, *b, zone))
                {
                    issues.push(LayoutIssue::new(
                        LayoutIssueKind::EdgeNearNode,
                        format!(
                            "relationship `{}` runs closer than {:.1} to its own end `{}`",
                            rel.id, options.node_edge, element.id
                        ),
                        vec![element.id.clone()],
                        vec![rel.id.clone()],
                    ));
                }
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

    if is_routable_kind(diagram) {
        issues.extend(detached_issues(diagram, &routed));
        issues.extend(backtrack_issues(&boxed));
        issues.extend(own_end_issues(diagram, &boxed));
        issues.extend(slant_issues(&routed));
    }
    issues.extend(border_issues(diagram, &routed, options));
    issues.extend(shape_issues(&boxed, options));
    issues.extend(reentry_issues(diagram, &routed));
    issues.extend(locked::side_issues(diagram, &boxed));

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

    // Texts of relationships: labels and multiplicities.
    issues.extend(texts::text_issues(diagram, &routed));

    // Edge / edge overlap, spacing and crossings. Edges sharing an endpoint are
    // compared too, ignoring the stretch within node_edge of the shared node.
    let bounds: Vec<RouteBounds> = routed.iter().map(|(_, p)| RouteBounds::of(p)).collect();
    for i in 0..routed.len() {
        for j in (i + 1)..routed.len() {
            if skip_far && bounds[i].far_from(&bounds[j], options.edge_edge) {
                continue;
            }
            let (ra, pa) = &routed[i];
            let (rb, pb) = &routed[j];
            // A loop shares both ends with every route at its element, and
            // its ports must stay apart there too: nothing is trimmed.
            let zones = if ra.from == ra.to || rb.from == rb.to {
                Vec::new()
            } else {
                shared_endpoint_zones(
                    diagram,
                    (ra.from.as_str(), ra.to.as_str()),
                    (rb.from.as_str(), rb.to.as_str()),
                    options,
                )
            };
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
            // The stretch next to a shared node is exempt from the spacing
            // rule, but two routes leaving the same port along one line are
            // still one trunk.
            if !reported && !zones.is_empty() {
                let (full_a, full_b) = (segments_of(pa), segments_of(pb));
                let trunk = full_a.iter().any(|(a1, a2)| {
                    full_b.iter().any(|(b1, b2)| {
                        parallel_segment_violation(*a1, *a2, *b1, *b2, options.edge_edge, 4.0)
                            .is_some_and(|(overlap, _)| overlap)
                    })
                });
                if trunk {
                    issues.push(LayoutIssue::new(
                        LayoutIssueKind::EdgeOverlap,
                        format!(
                            "relationships `{}` and `{}` overlap along the same route",
                            ra.id, rb.id
                        ),
                        Vec::new(),
                        vec![ra.id.clone(), rb.id.clone()],
                    ));
                }
            }
            let crossings = count_crossings(&seg_a, &seg_b);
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
            if !connected
                && can_connect(diagram, element)
                && !contains_other_element(diagram, element)
            {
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

    // Containers must hold their content (children, internal routes and
    // labels) with padding, and not be much larger than needed.
    for fit in containers::container_fits(diagram, options) {
        if fit.too_small() {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::ContainerTooSmall,
                format!(
                    "container `{}` is too small: its content reaches outside the area inside its padding and title",
                    fit.id
                ),
                vec![fit.id.clone()],
                Vec::new(),
            ));
        } else if fit.too_loose_for_check() {
            issues.push(LayoutIssue::new(
                LayoutIssueKind::ContainerTooLoose,
                format!(
                    "container `{}` is {:.0} x {:.0} but its content needs only {:.0} x {:.0}",
                    fit.id, fit.width, fit.height, fit.required.0, fit.required.1
                ),
                vec![fit.id.clone()],
                Vec::new(),
            ));
        }
    }

    issues
}

/// False when the diagram kind offers no relationship that could connect the
/// element. Kinds whose only relationships are messages (sequence diagrams)
/// connect lifelines only, so notes, fragments and activations can never be
/// linked and are not "isolated".
fn can_connect(diagram: &Diagram, element: &Element) -> bool {
    let relationships = diagram.kind.spec().relationships;
    let messages_only =
        !relationships.is_empty() && relationships.iter().all(|id| id.starts_with("message_"));
    !messages_only || element.kind.as_str().ends_with("lifeline")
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
                && can_connect(diagram, element)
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

/// First `x` on the grid `start + k * step` (k >= 0) where a `w` x `h` rect at
/// height `y` is free of `occupied` with clearance `margin`. Same answer as
/// stepping one grid point at a time, but a blocked rect is jumped past its
/// blocker: the candidate stays blocked while its right edge is closer than
/// `margin` (less the vertical gap) to the blocker's right edge, so every grid
/// point before that is skipped untested. Each jump takes the candidate past
/// one blocker for good, which bounds the search by `occupied.len()` jumps.
fn first_free_x(
    start: f64,
    y: f64,
    w: f64,
    h: f64,
    occupied: &[Rect],
    margin: f64,
    step: f64,
) -> f64 {
    let mut x = start;
    loop {
        let candidate = Rect { x, y, w, h };
        let blocker = occupied
            .iter()
            .find(|other| match rect_relation(candidate, **other) {
                RectRelation::Overlap => true,
                RectRelation::Clearance(distance) => distance < margin,
            });
        let Some(blocker) = blocker else {
            return x;
        };
        let gap_y = (candidate.y - blocker.bottom())
            .max(blocker.y - candidate.bottom())
            .max(0.0);
        let reach = (margin * margin - gap_y * gap_y).max(0.0).sqrt();
        let target = blocker.right() + reach;
        let next = x + ((target - x) / step).ceil().max(1.0) * step;
        if next <= x {
            // The coordinate is too large to move by one step; give up here.
            return x;
        }
        x = next;
    }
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
        if !relationship.locked {
            relationship.waypoints.clear();
        }
    }

    match diagram.kind {
        crate::catalog::DiagramKind::Sequence => layout_sequence(&mut next, options),
        crate::catalog::DiagramKind::Timing => layout_timing(&mut next, options),
        // Locked elements and routes are kept by the general engine.
        crate::catalog::DiagramKind::NeuralArchitecture
            if !next.elements.iter().any(|el| el.locked) && locked_route_ends(&next).is_empty() =>
        {
            neural::layout(&mut next, options, direction);
        }
        _ => {
            // A locked route was drawn around where its ends are now, so they
            // stay put like locked elements.
            let held = locked_route_ends(&next);
            for slot in &held {
                next.elements[*slot].locked = true;
            }
            layout_structural(&mut next, options, direction);
            for slot in held {
                next.elements[slot].locked = false;
            }
        }
    }
    reattach_locked_routes(diagram, &mut next);
    next
}

/// Unlocked elements at an end of a locked route with stored waypoints.
fn locked_route_ends(diagram: &Diagram) -> Vec<usize> {
    let ends: BTreeSet<&str> = diagram
        .relationships
        .iter()
        .filter(|rel| rel.locked && !rel.waypoints.is_empty())
        .flat_map(|rel| [rel.from.as_str(), rel.to.as_str()])
        .collect();
    (0..diagram.elements.len())
        .filter(|slot| {
            let element = &diagram.elements[*slot];
            !element.locked && ends.contains(element.id.as_str())
        })
        .collect()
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
        let x = first_free_x(
            cursor,
            row_y,
            el.width,
            60.0,
            &occupied,
            options.node_node,
            40.0,
        );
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
        if !el.locked
            && matches!(
                el.kind.as_str(),
                "lifeline"
                    | "actor_lifeline"
                    | "boundary_lifeline"
                    | "control_lifeline"
                    | "entity_lifeline"
            )
        {
            el.height = el.height.max(lifeline_bottom - row_y).round();
        }
    }
    stack_sequence_notes(diagram, max_x + 64.0, note_y);
}

/// Stacks the top-level notes in the free column right of the lifelines, so
/// they never cover a participant or a message label and never overlap each
/// other. Notes anchored to a lifeline (`anchor` prop) are ordered by the
/// position of that lifeline, the rest keep their order. Locked notes stay put
/// and their space is skipped.
fn stack_sequence_notes(diagram: &mut Diagram, column_x: f64, start_y: f64) {
    const NOTE_GAP: f64 = 40.0;
    let anchor_x = |diagram: &Diagram, el: &Element| -> f64 {
        el.props
            .get("anchor")
            .and_then(|anchor| anchor.split(',').next())
            .and_then(|id| diagram.element(id))
            .map_or(f64::MAX, |lifeline| lifeline.x)
    };
    let mut notes: Vec<(f64, usize, String)> = diagram
        .elements
        .iter()
        .enumerate()
        .filter(|(_, el)| matches!(el.kind.as_str(), "note" | "image") && el.parent.is_none())
        .map(|(index, el)| (anchor_x(diagram, el), index, el.id.clone()))
        .collect();
    notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut occupied: Vec<Rect> = diagram
        .elements
        .iter()
        .filter(|el| {
            matches!(el.kind.as_str(), "note" | "image") && el.parent.is_none() && el.locked
        })
        .map(Rect::of)
        .collect();
    let mut y = start_y;
    for (_, _, id) in notes {
        let Some(el) = diagram.element_mut(&id) else {
            continue;
        };
        if el.locked {
            continue;
        }
        el.x = column_x.round();
        let mut attempts = 0;
        while attempts < 200
            && !rect_free(
                Rect {
                    x: el.x,
                    y,
                    w: el.width,
                    h: el.height,
                },
                &occupied,
                NOTE_GAP,
            )
        {
            y += 20.0;
            attempts += 1;
        }
        el.y = y.round();
        occupied.push(Rect::of(el));
        y = el.y + el.height + NOTE_GAP;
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
        let (lane_x, lane_y, lane_h, locked) = {
            let lane = diagram.element(&lane_id).expect("indexed");
            (lane.x, lane.y, lane.height, lane.locked)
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
        // Lane width comes from the packed states only, never from the
        // previous width, so applying the layout again changes nothing.
        let mut max_right = new_x;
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
            let x = first_free_x(
                cursor_x,
                y,
                w,
                h,
                &occupied,
                options.node_node.min(12.0),
                24.0,
            );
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
                lane.width = (max_right - new_x + 28.0).max(620.0);
            }
        }
    }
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
        "ai_retrieves" => Some("«retrieve»"),
        "ai_delegates" => Some("«delegate»"),
        "ai_guards" => Some("«guard»"),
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

fn overlap_area(a: Rect, b: Rect) -> f64 {
    let w = a.right().min(b.right()) - a.x.max(b.x);
    let h = a.bottom().min(b.bottom()) - a.y.max(b.y);
    if w > 0.0 && h > 0.0 {
        w * h
    } else {
        0.0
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
        // A vertical text runs along the height, so a wider box does not help.
        if !finite(element.width)
            || element.width <= 0.0
            || crate::neural::is_vertical_text(element)
        {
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
        let height_before = element.height;
        let needed_height = text::content_height(element, target).ceil();
        let target_height = if height_before.is_finite() {
            height_before.max(needed_height)
        } else {
            height_before
        };
        let width_changed = (target - current).abs() > 0.01;
        let height_changed = (target_height - height_before).abs() > 0.01;
        if width_changed || height_changed {
            if let Some(element) = diagram.element_mut(&id) {
                element.width = target;
                element.height = target_height;
                changed.push(id.clone());
            }
        }
    }
    changed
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
            .with_relationships((0..16).map(|i| {
                Relationship::new(format!("r{i}"), "association", "a", "b")
                    .with_label("a long relationship label")
            }));
        // More identical routes than free label positions along them.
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

    /// Two arrows that already cross, and a third element far away.
    fn crossed() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Class, "Move")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 800.0, 600.0),
                Element::with_catalog_size("c", "class", "C", 800.0, 0.0),
                Element::with_catalog_size("d", "class", "D", 0.0, 600.0),
                Element::with_catalog_size("e", "class", "E", 1400.0, 0.0),
                Element::with_catalog_size("f", "class", "F", 1400.0, 600.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "c", "d"),
                Relationship::new("r3", "association", "e", "f"),
            ]);
        // Waypoints no router would pick, so a new route is visible.
        diagram.relationships[0].waypoints =
            vec![Point::new(400.0, 40.0), Point::new(400.0, 640.0)];
        diagram.relationships[1].waypoints = vec![
            Point::new(600.0, 40.0),
            Point::new(600.0, 330.0),
            Point::new(300.0, 330.0),
            Point::new(300.0, 640.0),
        ];
        diagram
    }

    fn shift(diagram: &Diagram, id: &str, dx: f64, dy: f64) -> Diagram {
        let mut next = diagram.clone();
        let element = next.elements.iter_mut().find(|el| el.id == id).unwrap();
        element.x += dx;
        element.y += dy;
        next
    }

    fn points<'a>(diagram: &'a Diagram, id: &str) -> &'a [Point] {
        &diagram.relationship(id).unwrap().waypoints
    }

    #[test]
    fn a_move_keeps_an_old_crossing_and_routes_the_attached_arrow() {
        let previous = crossed();
        let options = LayoutOptions::default();
        assert!(check_layout(&previous, &options)
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeCrossing));
        let mut next = shift(&previous, "e", 60.0, 0.0);
        let before = next.clone();
        reroute_after_move(&previous, &mut next, &["e".to_owned()], &options);
        assert_eq!(points(&next, "r1"), points(&previous, "r1"));
        assert_eq!(points(&next, "r2"), points(&previous, "r2"));
        assert_ne!(points(&next, "r3"), points(&before, "r3"), "attached arrow");
    }

    #[test]
    fn a_move_routes_an_arrow_the_element_now_covers() {
        let previous = crossed();
        let options = LayoutOptions::default();
        // E lands on the vertical run of r1.
        let mut next = shift(&previous, "e", -1050.0, 450.0);
        reroute_after_move(&previous, &mut next, &["e".to_owned()], &options);
        assert_ne!(points(&next, "r1"), points(&previous, "r1"));
        assert!(!check_layout(&next, &options).iter().any(|issue| {
            issue.kind == LayoutIssueKind::EdgeThroughNode
                && issue.relationships.iter().any(|id| id == "r1")
        }));
    }

    #[test]
    fn a_container_move_routes_the_arrows_of_its_content() {
        let mut previous = crossed();
        previous.elements.push(Element::new(
            "box", "package", "Box", 1360.0, -80.0, 340.0, 260.0,
        ));
        previous.elements[4].parent = Some("box".to_owned());
        previous.relationships[2].waypoints = vec![Point::new(1900.0, 300.0)];
        let mut next = shift(&shift(&previous, "box", 0.0, -40.0), "e", 0.0, -40.0);
        reroute_after_move(
            &previous,
            &mut next,
            &["box".to_owned()],
            &LayoutOptions::default(),
        );
        assert_ne!(points(&next, "r3"), points(&previous, "r3"));
        assert_eq!(points(&next, "r1"), points(&previous, "r1"));
        assert_eq!(points(&next, "r2"), points(&previous, "r2"));
    }

    /// Long, almost parallel and slanted segments, spread over a wide area.
    fn scattered(seed: u64) -> Diagram {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = move |range: f64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % 10_000) as f64 / 10_000.0 * range
        };
        let mut diagram = Diagram::new(DiagramKind::Class, "Scattered");
        for i in 0..14 {
            let (x, y) = (next(2400.0).round(), next(2400.0).round());
            let id = format!("n{i}");
            diagram
                .elements
                .push(Element::with_catalog_size(&id, "class", &id, x, y));
        }
        for i in 0..24 {
            let from = format!("n{}", next(14.0) as usize);
            let to = format!("n{}", next(14.0) as usize);
            let mut rel = Relationship::new(format!("r{i}"), "association", from, to);
            // A shared lane with a small drift along a long run.
            let lane = 200.0 + next(6.0).floor() * 300.0;
            let off = next(230.0);
            let start = next(900.0);
            let end = start + next(2200.0);
            let drift = (end - start) * (next(0.08) - 0.04);
            rel.waypoints = if i % 2 == 0 {
                vec![
                    Point::new(start, lane + off),
                    Point::new(end, lane + off + drift),
                ]
            } else {
                vec![
                    Point::new(lane + off, start),
                    Point::new(lane + off + drift, end),
                ]
            };
            diagram.relationships.push(rel);
        }
        diagram
    }

    #[test]
    fn skipping_distant_routes_changes_no_issue() {
        let mut diagrams: Vec<Diagram> = (0..300).map(scattered).collect();
        diagrams.push(crossed());
        let found = diagrams
            .iter()
            .flat_map(|diagram| check_layout(diagram, &LayoutOptions::default()))
            .filter(|issue| {
                matches!(
                    issue.kind,
                    LayoutIssueKind::EdgeOverlap
                        | LayoutIssueKind::EdgeTooClose
                        | LayoutIssueKind::EdgeCrossing
                )
            })
            .count();
        assert!(
            found > 300,
            "the diagrams must have issues to compare: {found}"
        );
        for diagram in &diagrams {
            for margin in [4.0, 16.0, 80.0, 200.0] {
                let options = LayoutOptions {
                    node_edge: margin,
                    edge_edge: margin,
                    ..LayoutOptions::default()
                };
                assert_eq!(
                    format!("{:?}", check_layout(diagram, &options)),
                    format!("{:?}", check_layout_all_pairs(diagram, &options)),
                );
            }
        }
    }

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
    fn self_loop_cost_does_not_grow_with_the_element_size() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Loop")
            .with_elements([Element::new(
                "big", "class", "Big", 0.0, 0.0, 20000.0, 20000.0,
            )])
            .with_relationships([Relationship::new("r1", "association", "big", "big")]);
        let started = std::time::Instant::now();
        let points = route_relationship(&diagram, "r1", None, &LayoutOptions::default())
            .expect("a loop exists on a huge element");
        assert!(!points.is_empty());
        diagram.relationships[0].waypoints = points;
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "took {:?}",
            started.elapsed()
        );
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
    fn a_route_that_leaves_and_re_enters_a_container_is_reported() {
        let mut pkg = Element::with_catalog_size("pkg", "package", "Pkg", 300.0, 0.0);
        pkg.width = 400.0;
        pkg.height = 300.0;
        let mut target = Element::with_catalog_size("t", "class", "T", 400.0, 100.0);
        target.width = 100.0;
        target.height = 60.0;
        target.parent = Some("pkg".into());
        let diagram = Diagram::new(DiagramKind::Component, "Reenter").with_elements([
            Element::with_catalog_size("s", "class", "S", 0.0, 330.0),
            pkg,
            target,
        ]);
        let rel = Relationship::new("r1", "association", "s", "t");
        let p = |x: f64, y: f64| Point::new(x, y);
        // Enters once, goes down out of the package and comes back in.
        let wandering = vec![
            p(100.0, 360.0),
            p(350.0, 360.0),
            p(350.0, 200.0),
            p(380.0, 200.0),
            p(380.0, 320.0),
            p(450.0, 320.0),
            p(450.0, 160.0),
        ];
        let issues = reentry_issues(&diagram, &[(&rel, wandering)]);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, LayoutIssueKind::EdgeReentersContainer);
        assert!(!issues[0].kind.is_blocking(&LayoutOptions::default()));
        // Entering once is what the ends need.
        let clean = vec![p(100.0, 360.0), p(450.0, 360.0), p(450.0, 160.0)];
        assert!(reentry_issues(&diagram, &[(&rel, clean)]).is_empty());
    }

    #[test]
    fn route_through_foreign_nested_container_is_blocking() {
        let mut shell = Element::with_catalog_size("shell", "package", "Shell", 300.0, 0.0);
        shell.width = 600.0;
        shell.height = 400.0;
        let mut inner = Element::with_catalog_size("inner", "package", "Inner", 340.0, 80.0);
        inner.width = 200.0;
        inner.height = 200.0;
        inner.parent = Some("shell".into());
        let mut leaf = Element::with_catalog_size("leaf", "class", "Leaf", 360.0, 150.0);
        leaf.width = 100.0;
        leaf.height = 60.0;
        leaf.parent = Some("inner".into());
        let diagram = Diagram::new(DiagramKind::Component, "Nested")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 300.0),
                Element::with_catalog_size("b", "class", "B", 1000.0, 300.0),
                shell,
                inner,
                leaf,
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")
                .with_waypoint(100.0, 160.0)
                .with_waypoint(1100.0, 160.0)]);
        let issues = check_layout(&diagram, &LayoutOptions::default().without_isolated());
        assert!(issues.iter().any(|issue| {
            issue.kind == LayoutIssueKind::EdgeThroughNode
                && issue.elements.contains(&"inner".to_string())
        }));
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
                // Another kind, to show the overlap does not depend on the kinds.
                Relationship::new("r2", "dependency", "a", "c"),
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
    fn routes_leaving_one_port_along_one_line_are_one_trunk() {
        // Both routes leave the same point of `a` and share the first stretch,
        // which lies within the node margin of the shared node.
        let mut diagram = Diagram::new(DiagramKind::Class, "Trunk")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 600.0, -300.0),
                Element::with_catalog_size("c", "class", "C", 600.0, 300.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "a", "c"),
            ]);
        let a = &diagram.elements[0];
        let y = a.y + a.height / 2.0;
        let x = a.x + a.width + 20.0;
        let (b_y, c_y) = (
            diagram.elements[1].y + diagram.elements[1].height / 2.0,
            diagram.elements[2].y + diagram.elements[2].height / 2.0,
        );
        diagram.relationships[0].waypoints = vec![Point::new(x, y), Point::new(x, b_y)];
        diagram.relationships[1].waypoints = vec![Point::new(x, y), Point::new(x, c_y)];
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeOverlap));
    }

    #[test]
    fn former_bundle_mates_overlap_is_reported() {
        let mut diagram = Diagram::new(DiagramKind::Class, "Bundle")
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
            .any(|issue| issue.kind == LayoutIssueKind::EdgeOverlap));
    }

    /// A composite state `c` with one child, `a` and `b` on the outside, and
    /// the route waypoints of `r1` given by the caller.
    fn band_fixture(from: &str, to: &str, waypoints: &[Point]) -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::StateMachine, "Band")
            .with_elements([
                Element::new("c", "composite_state", "C", 0.0, 0.0, 400.0, 300.0),
                Element::new("inner", "state", "Inner", 20.0, 60.0, 200.0, 92.0).with_parent("c"),
                Element::with_catalog_size("a", "state", "A", -400.0, 200.0),
                Element::with_catalog_size("b", "state", "B", 600.0, 200.0),
            ])
            .with_relationships([Relationship::new("r1", "transition", from, to)
                .with_waypoints(waypoints.iter().copied())]);
        diagram.relationships[0].waypoints = waypoints.to_vec();
        diagram
    }

    #[test]
    fn horizontal_run_inside_foreign_band_is_reported_as_non_blocking() {
        // Up from `a`, along y = 19 (inside the 38 px title band of `c`), down to `b`.
        let diagram = band_fixture(
            "a",
            "b",
            &[
                Point::new(-300.0, 200.0),
                Point::new(-300.0, 19.0),
                Point::new(700.0, 19.0),
                Point::new(700.0, 200.0),
            ],
        );
        let options = LayoutOptions::default();
        let issues = check_layout(&diagram, &options);
        let issue = issues
            .iter()
            .find(|issue| issue.kind == LayoutIssueKind::EdgeAlongBand)
            .expect("lengthwise run in a foreign title band is reported");
        assert_eq!(issue.elements, vec!["c".to_owned()]);
        assert_eq!(issue.relationships, vec!["r1".to_owned()]);
        assert_eq!(issue.kind.id(), "edge_along_band");
        assert!(!issue.kind.is_blocking(&options));
    }

    #[test]
    fn vertical_crossing_of_foreign_band_is_not_reported() {
        // `a` above `c`, `b` below it. The route crosses the band only vertically.
        let mut diagram = band_fixture("a", "b", &[]);
        diagram.elements[2] = Element::with_catalog_size("a", "state", "A", 250.0, -300.0);
        diagram.elements[3] = Element::with_catalog_size("b", "state", "B", 250.0, 400.0);
        diagram.relationships[0].waypoints =
            vec![Point::new(350.0, -208.0), Point::new(350.0, 400.0)];
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeAlongBand));
    }

    #[test]
    fn run_inside_own_end_band_is_not_reported() {
        // `c` is the source of r1, so the run along its title band is not a foreign band.
        let diagram = band_fixture(
            "c",
            "b",
            &[
                Point::new(200.0, 19.0),
                Point::new(700.0, 19.0),
                Point::new(700.0, 200.0),
            ],
        );
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeAlongBand));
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

    fn wall_diagram() -> Diagram {
        // r2 is a vertical wall at x = 300 (-40..400); r1 runs left to right.
        let mut top = Element::with_catalog_size("top", "class", "T", 0.0, -400.0);
        let mut bottom = Element::with_catalog_size("bottom", "class", "B", 0.0, 450.0);
        top.x = 300.0 - top.width / 2.0;
        bottom.x = 300.0 - bottom.width / 2.0;
        let mut left = Element::with_catalog_size("left", "class", "L", 0.0, 0.0);
        let mut right = Element::with_catalog_size("right", "class", "R", 0.0, 0.0);
        left.x = 150.0 - left.width;
        left.y = 130.0 - left.height / 2.0;
        right.x = 450.0;
        right.y = 130.0 - right.height / 2.0;
        let mut r2 = Relationship::new("r2", "association", "bottom", "top");
        r2.waypoints = vec![Point::new(300.0, 400.0), Point::new(300.0, -40.0)];
        let mut r1 = Relationship::new("r1", "association", "left", "right");
        r1.waypoints = vec![
            Point::new(200.0, 130.0),
            Point::new(300.0, 130.0),
            Point::new(400.0, 130.0),
        ];
        Diagram::new(DiagramKind::Class, "Wall")
            .with_elements([top, bottom, left, right])
            .with_relationships([r1, r2])
    }

    #[test]
    fn crossing_at_a_polyline_vertex_is_reported() {
        let diagram = wall_diagram();
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(
            issues
                .iter()
                .any(|issue| issue.kind == LayoutIssueKind::EdgeCrossing),
            "{issues:?}"
        );
        // A touch that turns back is not a crossing.
        let p = |x: f64, y: f64| Point::new(x, y);
        let wall = [(p(300.0, -40.0), p(300.0, 400.0))];
        let touch = [
            (p(200.0, 130.0), p(300.0, 130.0)),
            (p(300.0, 130.0), p(250.0, 200.0)),
        ];
        assert_eq!(count_crossings(&touch, &wall), 0);
        let pass = [
            (p(200.0, 130.0), p(300.0, 130.0)),
            (p(300.0, 130.0), p(400.0, 130.0)),
        ];
        assert_eq!(count_crossings(&pass, &wall), 1);
        assert_eq!(count_crossings(&wall, &pass), 1);
    }

    #[test]
    fn far_out_waypoints_are_bounded() {
        let started = std::time::Instant::now();
        let mut diagram = wall_diagram();
        diagram.relationships[0].waypoints =
            vec![Point::new(300.0, 1e12), Point::new(f64::NAN, 5.0)];
        let points = relationship_points(&diagram, &diagram.relationships[0]);
        assert!(points.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        assert_eq!(points.len(), 3);
        let options = LayoutOptions::default();
        let _ = check_layout(&diagram, &options);
        reroute_relationships(&mut diagram, &["r1".to_owned(), "r2".to_owned()], &options);
        assert!(started.elapsed().as_secs() < 10);
    }

    #[test]
    fn metrics_ignore_non_finite_waypoints() {
        let mut diagram = wall_diagram();
        diagram.relationships[0].waypoints =
            vec![Point::new(f64::NAN, 5.0), Point::new(300.0, f64::INFINITY)];
        let metrics = metrics::layout_metrics(&diagram, &LayoutOptions::default());
        assert!(metrics.total_edge_length.is_finite());
        assert!(metrics.max_edge_length.is_finite());
        assert!(metrics.density.is_finite());
        assert!(metrics.label_route_distance_mean.is_finite());
    }

    #[test]
    fn free_x_search_matches_stepping_and_terminates() {
        let occupied = [
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 60.0,
            },
            Rect {
                x: 130.0,
                y: 10.0,
                w: 50.0,
                h: 200.0,
            },
            Rect {
                x: 190.0,
                y: 0.0,
                w: 80.0,
                h: 40.0,
            },
            Rect {
                x: 400.0,
                y: 70.0,
                w: 30.0,
                h: 30.0,
            },
        ];
        for (y, margin, step) in [(0.0, 24.0, 40.0), (50.0, 12.0, 24.0), (75.0, 24.0, 40.0)] {
            for start in [-20.0, 0.0, 37.5, 95.0, 250.0] {
                let mut stepped = start;
                while !rect_free(
                    Rect {
                        x: stepped,
                        y,
                        w: 60.0,
                        h: 60.0,
                    },
                    &occupied,
                    margin,
                ) {
                    stepped += step;
                }
                let jumped = first_free_x(start, y, 60.0, 60.0, &occupied, margin, step);
                assert_eq!(jumped, stepped, "start {start}, y {y}, margin {margin}");
            }
        }
    }

    #[test]
    fn free_x_search_terminates_at_huge_coordinates() {
        let occupied = [Rect {
            x: 1e18,
            y: 60.0,
            w: 170.0,
            h: 540.0,
        }];
        let x = first_free_x(1e18, 60.0, 170.0, 60.0, &occupied, 24.0, 40.0);
        assert!(x.is_finite());
    }

    #[test]
    fn sequence_lifelines_far_away_terminate() {
        let mut a = Element::with_catalog_size("a", "lifeline", "A", 170.0, 540.0);
        let mut b = Element::with_catalog_size("b", "lifeline", "B", 170.0, 540.0);
        a.x = 1e18;
        b.x = 1e18;
        a.y = 60.0;
        b.y = 60.0;
        a.locked = true;
        let diagram = Diagram::new(DiagramKind::Sequence, "Far")
            .with_elements([a, b])
            .with_relationships([]);
        let laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        assert_eq!(laid.elements.len(), 2);
    }

    #[test]
    fn natural_order_sorts_numbers_by_value() {
        let mut ids = vec!["r10", "r2", "r1", "r02", "a"];
        ids.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(ids, vec!["a", "r1", "r02", "r2", "r10"]);
    }

    #[test]
    fn auto_layout_lifts_nested_endpoints_to_their_container() {
        let mut inner = Element::with_catalog_size("inner", "class", "In", 20.0, 20.0);
        inner.parent = Some("box".to_owned());
        let mut diagram = Diagram::new(DiagramKind::Class, "Nested")
            .with_elements([
                Element::with_catalog_size("box", "class", "Box", 0.0, 0.0),
                inner,
                Element::with_catalog_size("other", "class", "Other", 0.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "inner", "other"),
                Relationship::new("r2", "association", "inner", "box"),
            ]);
        let options = LayoutOptions::default();
        layout_structural(&mut diagram, &options, LayoutDirection::LeftToRight);
        let x = |id: &str| diagram.element(id).unwrap().x;
        // r1 (lifted to box -> other) separates the two layers; r2 is a
        // self-loop after lifting and is ignored.
        assert!(
            x("box") < x("other"),
            "box {} other {}",
            x("box"),
            x("other")
        );
    }

    #[test]
    fn auto_layout_places_top_level_containers_with_their_children() {
        let mut elements = vec![
            Element::new("cloud", "graph_group", "Cloud", 0.0, 0.0, 400.0, 200.0),
            Element::new("edge", "graph_group", "Edge", 0.0, 0.0, 300.0, 200.0),
        ];
        for (id, parent, x) in [("api", "cloud", 24.0), ("cam", "edge", 24.0)] {
            let mut node = Element::with_catalog_size(id, "graph_node", id, x, 40.0);
            node.parent = Some(parent.to_owned());
            elements.push(node);
        }
        let diagram = Diagram::new(DiagramKind::Graph, "Containers")
            .with_elements(elements)
            .with_relationships([Relationship::new("r1", "graph_edge", "cam", "api")]);
        let laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let (cloud, edge) = (
            laid.element("cloud").unwrap(),
            laid.element("edge").unwrap(),
        );
        // The relationship cam -> api lifts to edge -> cloud: edge comes first.
        assert!(edge.x + edge.width <= cloud.x, "{edge:?} {cloud:?}");
        // Children moved with their container.
        let api = laid.element("api").unwrap();
        assert_eq!(
            api.x - cloud.x,
            containers::container_pad(&LayoutOptions::default())
        );
        let issues = check_layout(&laid, &LayoutOptions::default());
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn locked_container_does_not_move() {
        let mut locked = Element::new("cloud", "graph_group", "Cloud", 500.0, 300.0, 400.0, 200.0);
        locked.locked = true;
        let mut child = Element::with_catalog_size("api", "graph_node", "api", 524.0, 340.0);
        child.parent = Some("cloud".to_owned());
        let diagram = Diagram::new(DiagramKind::Graph, "Locked").with_elements([
            locked,
            child,
            Element::with_catalog_size("other", "graph_node", "other", 0.0, 0.0),
        ]);
        let laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        );
        let cloud = laid.element("cloud").unwrap();
        assert_eq!((cloud.x, cloud.y), (500.0, 300.0));
        assert_eq!(laid.element("api").unwrap().x, 524.0);
    }

    #[test]
    fn fit_container_wraps_the_content_and_keeps_children_in_place() {
        let mut cloud = Element::new("cloud", "graph_group", "Cloud", 0.0, 0.0, 900.0, 700.0);
        cloud.locked = false;
        let mut api = Element::with_catalog_size("api", "graph_node", "api", 300.0, 250.0);
        api.parent = Some("cloud".to_owned());
        let mut db = Element::with_catalog_size("db", "graph_node", "db", 520.0, 260.0);
        db.parent = Some("cloud".to_owned());
        let diagram = Diagram::new(DiagramKind::Graph, "Fit").with_elements([cloud, api, db]);
        let options = LayoutOptions::default();
        let fitted = fit_container(&diagram, "cloud", &options).expect("fits");
        let cloud = fitted.element("cloud").unwrap();
        assert!(cloud.width < 900.0 && cloud.height < 700.0, "{cloud:?}");
        assert_eq!(fitted.element("api").unwrap().x, 300.0);
        assert_eq!(fitted.element("db").unwrap().y, 260.0);
        for id in ["api", "db"] {
            let child = fitted.element(id).unwrap();
            assert!(child.x >= cloud.x && child.y >= cloud.y, "{id}");
            assert!(child.x + child.width <= cloud.x + cloud.width, "{id}");
            assert!(child.y + child.height <= cloud.y + cloud.height, "{id}");
        }
        // Fitting twice changes nothing.
        let again = fit_container(&fitted, "cloud", &options).unwrap();
        assert_eq!(again.element("cloud").unwrap().width, cloud.width);
        // Locked containers and leaves are refused.
        let mut locked = diagram.clone();
        locked.elements[0].locked = true;
        assert!(fit_container(&locked, "cloud", &options).is_none());
        assert!(fit_container(&diagram, "api", &options).is_none());
    }

    #[test]
    fn sequence_notes_are_not_isolated_but_unlinked_lifelines_are() {
        let diagram = Diagram::new(DiagramKind::Sequence, "Seq").with_elements([
            Element::with_catalog_size("a", "lifeline", "A", 0.0, 0.0),
            Element::with_catalog_size("n", "note", "note", 400.0, 0.0),
        ]);
        let issues = check_layout(&diagram, &LayoutOptions::default());
        let isolated: Vec<&str> = issues
            .iter()
            .filter(|issue| issue.kind == LayoutIssueKind::IsolatedElement)
            .flat_map(|issue| issue.elements.iter().map(String::as_str))
            .collect();
        assert_eq!(isolated, vec!["a"]);
        let listed: Vec<&str> = isolated_elements(&diagram)
            .iter()
            .map(|el| el.id.as_str())
            .collect();
        assert_eq!(listed, vec!["a"]);
        // A class diagram still reports its note.
        let class = Diagram::new(DiagramKind::Class, "C")
            .with_elements([Element::with_catalog_size("n", "note", "note", 0.0, 0.0)]);
        assert_eq!(isolated_elements(&class).len(), 1);
    }

    #[test]
    fn sequence_notes_are_stacked_without_overlap_and_locked_ones_stay() {
        let mut fixed = Element::with_catalog_size("fixed", "note", "fixed", 900.0, 300.0);
        fixed.locked = true;
        let mut elements = vec![
            Element::with_catalog_size("a", "lifeline", "A", 0.0, 0.0),
            Element::with_catalog_size("b", "lifeline", "B", 300.0, 0.0),
            fixed,
        ];
        for id in ["n1", "n2", "n3"] {
            elements.push(Element::with_catalog_size(id, "note", id, 0.0, 0.0));
        }
        let diagram = Diagram::new(DiagramKind::Sequence, "Seq")
            .with_elements(elements)
            .with_relationships([Relationship::new("m1", "message_sync", "a", "b")]);
        let laid = auto_layout(
            &diagram,
            &LayoutOptions::default(),
            LayoutDirection::TopToBottom,
        );
        let lifeline_right = laid.element("b").map(|el| el.x + el.width).unwrap();
        let ids = ["fixed", "n1", "n2", "n3"];
        for (i, a) in ids.iter().enumerate() {
            let ea = laid.element(a).unwrap();
            if *a != "fixed" {
                assert!(ea.x > lifeline_right, "{a} not right of the lifelines");
            }
            for b in &ids[i + 1..] {
                let eb = laid.element(b).unwrap();
                assert!(
                    matches!(
                        rect_relation(Rect::of(ea), Rect::of(eb)),
                        RectRelation::Clearance(_)
                    ),
                    "{a} overlaps {b}"
                );
            }
        }
        let fixed = laid.element("fixed").unwrap();
        assert_eq!((fixed.x, fixed.y), (900.0, 300.0));
        assert!(!laid.element("n1").unwrap().locked);
    }

    #[test]
    fn options_follow_the_document_margins() {
        let mut diagram = Diagram::new(crate::DiagramKind::Class, "T");
        assert_eq!(
            LayoutOptions::for_diagram(&diagram),
            LayoutOptions::default()
        );
        diagram.layout = Some(crate::LayoutMargins {
            node_node: 40.0,
            node_edge: 30.0,
            edge_edge: 32.0,
        });
        let options = LayoutOptions::for_diagram(&diagram);
        assert_eq!(
            (options.node_node, options.node_edge, options.edge_edge),
            (40.0, 30.0, 32.0)
        );
        assert!(options.include_isolated);
    }

    #[test]
    fn label_avoids_unrelated_nodes_when_coarse_positions_are_blocked() {
        let mut elements = vec![
            Element::new("a", "class", "A", 0.0, 0.0, 100.0, 60.0),
            Element::new("b", "class", "B", 1000.0, 0.0, 100.0, 60.0),
        ];
        for (id, x) in [("c1", 170.0), ("c2", 420.0), ("c3", 670.0)] {
            elements.push(Element::new(id, "class", id, x, -80.0, 160.0, 220.0));
        }
        let mut rel = Relationship::new("r1", "association", "a", "b");
        rel.label = Some("uses".to_owned());
        let diagram = Diagram::new(DiagramKind::Class, "Labels")
            .with_elements(elements)
            .with_relationships([rel]);
        let issues = check_layout(&diagram, &LayoutOptions::default());
        assert!(
            !issues
                .iter()
                .any(|issue| issue.kind == LayoutIssueKind::LabelOverNode),
            "{issues:?}"
        );
    }
}
