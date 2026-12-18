//! Layout quality metrics: a pure oracle for comparing layout engines.
//!
//! Every function here reads a diagram and its options and returns numbers;
//! nothing is written and no adapter is involved. Lower is better for every
//! field except `density`, which is only informative, and `proximity_ratio`,
//! where values below 1.0 mean directly connected containers sit closer than
//! unrelated ones.

use std::collections::{BTreeMap, BTreeSet};

use super::containers::container_fits;
use super::LayoutOptions;
use super::{check_layout, relationship_label, relationship_label_anchors, relationship_points};
use crate::model::{Diagram, Element, Point, Relationship};

/// Bends above this count are reported separately as hard-to-read routes.
const MANY_BENDS: usize = 4;
/// Tolerance for collinearity and orientation tests, in world units.
const EPS: f64 = 1e-9;

/// Quality numbers for one laid-out diagram.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutMetrics {
    pub elements: usize,
    pub relationships: usize,
    /// Relationships with a usable route (at least two points).
    pub routed_relationships: usize,
    /// Proper crossing points between segments of different routes.
    pub crossings: usize,
    pub total_edge_length: f64,
    pub max_edge_length: f64,
    /// Diagonal of the bounding box of all elements.
    pub diagonal: f64,
    /// Longest route relative to the diagonal; large values reveal perimeter detours.
    pub max_edge_length_over_diagonal: f64,
    pub mean_bends: f64,
    pub max_bends: usize,
    pub edges_over_4_bends: usize,
    /// Bounding box of leaf elements divided by the sum of their areas.
    pub density: f64,
    pub containers: usize,
    /// Sum of (container area - tight area) / tight area over containers, where
    /// tight is the children's bounding box plus padding and title band (routes
    /// excluded, so detours cannot hide a loose container).
    pub container_slack_sum: f64,
    pub container_slack_max: f64,
    /// Per container: bounding box of its children over the sum of their
    /// areas (1.0 = children fill the box). A box can fit its children's
    /// bounding box exactly and still be mostly empty; this exposes that.
    pub container_inner_density_mean: f64,
    pub container_inner_density_max: f64,
    /// Mean centre distance of directly connected top-level containers, over the diagonal.
    pub connected_container_distance: f64,
    /// Mean centre distance of all top-level container pairs, over the diagonal.
    pub all_container_distance: f64,
    /// connected / all mean distance (lower is better; 0 when undefined).
    pub proximity_ratio: f64,
    /// Distance from each labelled relationship's label anchor to its own route.
    pub label_route_distance_max: f64,
    pub label_route_distance_mean: f64,
    /// Blocking issues grouped by issue id.
    pub blocking_by_kind: BTreeMap<String, usize>,
    /// Non-blocking issues grouped by issue id.
    pub warnings_by_kind: BTreeMap<String, usize>,
}

/// Computes every layout metric for `diagram` under `options`.
pub fn layout_metrics(diagram: &Diagram, options: &LayoutOptions) -> LayoutMetrics {
    let routes: Vec<(&Relationship, Vec<Point>)> = diagram
        .relationships
        .iter()
        .map(|rel| (rel, finite_route(diagram, rel)))
        .filter(|(_, points)| points.len() >= 2)
        .collect();

    let mut metrics = LayoutMetrics {
        elements: diagram.elements.len(),
        relationships: diagram.relationships.len(),
        routed_relationships: routes.len(),
        ..LayoutMetrics::default()
    };

    let lengths: Vec<f64> = routes.iter().map(|(_, p)| polyline_length(p)).collect();
    let bends: Vec<usize> = routes.iter().map(|(_, p)| polyline_bends(p)).collect();
    metrics.total_edge_length = lengths.iter().fold(0.0, |a, b| a + b);
    metrics.max_edge_length = lengths.iter().copied().fold(0.0, f64::max);
    metrics.diagonal = diagonal(diagram);
    metrics.max_edge_length_over_diagonal = ratio(metrics.max_edge_length, metrics.diagonal);
    if !bends.is_empty() {
        metrics.mean_bends = bends.iter().sum::<usize>() as f64 / bends.len() as f64;
    }
    metrics.max_bends = bends.iter().copied().max().unwrap_or(0);
    metrics.edges_over_4_bends = bends.iter().filter(|&&b| b > MANY_BENDS).count();
    metrics.crossings = count_route_crossings(&routes);
    metrics.density = leaf_density(diagram);
    add_container_metrics(diagram, options, &mut metrics);
    add_label_metrics(diagram, &mut metrics);

    for issue in check_layout(diagram, options) {
        let key = issue.kind.id().to_owned();
        let bucket = if issue.kind.is_blocking(options) {
            &mut metrics.blocking_by_kind
        } else {
            &mut metrics.warnings_by_kind
        };
        *bucket.entry(key).or_insert(0) += 1;
    }
    metrics
}

fn ratio(value: f64, base: f64) -> f64 {
    if base > EPS {
        value / base
    } else {
        0.0
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

fn polyline_length(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|w| dist(w[0], w[1]))
        .fold(0.0, |a, b| a + b)
}

/// Counts interior vertices where the direction changes (collinear vertices
/// and repeated points do not count).
fn polyline_bends(points: &[Point]) -> usize {
    let mut unique: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if unique.last().is_none_or(|last| dist(*last, p) > EPS) {
            unique.push(p);
        }
    }
    unique
        .windows(3)
        .filter(|w| {
            let (d1x, d1y) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let (d2x, d2y) = (w[2].x - w[1].x, w[2].y - w[1].y);
            let cross = d1x * d2y - d1y * d2x;
            let dot = d1x * d2x + d1y * d2y;
            cross.abs() > EPS || dot < 0.0
        })
        .count()
}

fn segments(points: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    points.windows(2).map(|w| (w[0], w[1]))
}

fn orientation(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// True when the open segments cross at a single interior point.
fn properly_cross(a: (Point, Point), b: (Point, Point)) -> bool {
    let o1 = orientation(a.0, a.1, b.0);
    let o2 = orientation(a.0, a.1, b.1);
    let o3 = orientation(b.0, b.1, a.0);
    let o4 = orientation(b.0, b.1, a.1);
    ((o1 > EPS && o2 < -EPS) || (o1 < -EPS && o2 > EPS))
        && ((o3 > EPS && o4 < -EPS) || (o3 < -EPS && o4 > EPS))
}

fn count_route_crossings(routes: &[(&Relationship, Vec<Point>)]) -> usize {
    let mut total = 0;
    for (i, (_, first)) in routes.iter().enumerate() {
        for (_, second) in routes.iter().skip(i + 1) {
            for a in segments(first) {
                total += segments(second).filter(|b| properly_cross(a, *b)).count();
            }
        }
    }
    total
}

fn point_segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len_sq = dx * dx + dy * dy;
    if len_sq <= EPS {
        return dist(p, a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    dist(p, Point::new(a.x + t * dx, a.y + t * dy))
}

/// Route points of `rel` without non-finite ones, so a broken waypoint cannot
/// put NaN into the totals.
fn finite_route(diagram: &Diagram, rel: &Relationship) -> Vec<Point> {
    relationship_points(diagram, rel)
        .into_iter()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect()
}

fn finite_box(element: &Element) -> Option<(f64, f64, f64, f64)> {
    let ok = [element.x, element.y, element.width, element.height]
        .iter()
        .all(|v| v.is_finite());
    ok.then(|| {
        (
            element.x,
            element.y,
            element.x + element.width.max(0.0),
            element.y + element.height.max(0.0),
        )
    })
}

fn diagonal(diagram: &Diagram) -> f64 {
    let boxes: Vec<_> = diagram.elements.iter().filter_map(finite_box).collect();
    if boxes.is_empty() {
        return 0.0;
    }
    let min_x = boxes.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
    let min_y = boxes.iter().map(|b| b.1).fold(f64::INFINITY, f64::min);
    let max_x = boxes.iter().map(|b| b.2).fold(f64::NEG_INFINITY, f64::max);
    let max_y = boxes.iter().map(|b| b.3).fold(f64::NEG_INFINITY, f64::max);
    (max_x - min_x).hypot(max_y - min_y)
}

fn parent_ids(diagram: &Diagram) -> BTreeSet<&str> {
    diagram
        .elements
        .iter()
        .filter_map(|e| e.parent.as_deref())
        .collect()
}

fn leaf_density(diagram: &Diagram) -> f64 {
    let parents = parent_ids(diagram);
    let leaves: Vec<(f64, f64, f64, f64)> = diagram
        .elements
        .iter()
        .filter(|e| !parents.contains(e.id.as_str()) && e.kind.as_str() != "port")
        .filter_map(finite_box)
        .collect();
    if leaves.is_empty() {
        return 0.0;
    }
    let min_x = leaves.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
    let min_y = leaves.iter().map(|b| b.1).fold(f64::INFINITY, f64::min);
    let max_x = leaves.iter().map(|b| b.2).fold(f64::NEG_INFINITY, f64::max);
    let max_y = leaves.iter().map(|b| b.3).fold(f64::NEG_INFINITY, f64::max);
    let area = leaves
        .iter()
        .fold(0.0, |a, b| a + (b.2 - b.0) * (b.3 - b.1));
    ratio((max_x - min_x) * (max_y - min_y), area)
}

/// Top-level ancestor of `id` (the element itself when it has no parent).
fn top_ancestor<'a>(diagram: &'a Diagram, id: &'a str) -> &'a str {
    let mut current = id;
    for _ in 0..diagram.elements.len() {
        match diagram.element(current).and_then(|e| e.parent.as_deref()) {
            Some(parent) if diagram.element(parent).is_some() => current = parent,
            _ => break,
        }
    }
    current
}

fn add_container_metrics(diagram: &Diagram, options: &LayoutOptions, metrics: &mut LayoutMetrics) {
    let fits = container_fits(diagram, options);
    metrics.containers = fits.len();
    let mut slacks = Vec::with_capacity(fits.len());
    for fit in &fits {
        let required = fit.tight.0 * fit.tight.1;
        slacks.push(ratio(fit.width * fit.height - required, required));
    }
    metrics.container_slack_sum = slacks.iter().fold(0.0, |a, b| a + b);
    metrics.container_slack_max = slacks.iter().copied().fold(0.0, f64::max);
    let inner: Vec<f64> = fits
        .iter()
        .filter_map(|fit| {
            let kids: Vec<_> = diagram
                .elements
                .iter()
                .filter(|e| {
                    e.parent.as_deref() == Some(fit.id.as_str()) && e.kind.as_str() != "port"
                })
                .filter_map(finite_box)
                .collect();
            let area: f64 = kids.iter().map(|b| (b.2 - b.0) * (b.3 - b.1)).sum();
            let min_x = kids.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
            let min_y = kids.iter().map(|b| b.1).fold(f64::INFINITY, f64::min);
            let max_x = kids.iter().map(|b| b.2).fold(f64::NEG_INFINITY, f64::max);
            let max_y = kids.iter().map(|b| b.3).fold(f64::NEG_INFINITY, f64::max);
            (area > EPS).then(|| (max_x - min_x) * (max_y - min_y) / area)
        })
        .collect();
    if !inner.is_empty() {
        metrics.container_inner_density_mean = inner.iter().sum::<f64>() / inner.len() as f64;
        metrics.container_inner_density_max = inner.iter().copied().fold(0.0, f64::max);
    }

    // Top-level containers: root elements that have children.
    let parents = parent_ids(diagram);
    let containers: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| {
            e.parent.is_none() && parents.contains(e.id.as_str()) && finite_box(e).is_some()
        })
        .collect();
    let centre = |e: &Element| Point::new(e.x + e.width / 2.0, e.y + e.height / 2.0);
    let index: BTreeMap<&str, usize> = containers
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();

    let mut connected: BTreeSet<(usize, usize)> = BTreeSet::new();
    for rel in &diagram.relationships {
        let a = index.get(top_ancestor(diagram, &rel.from));
        let b = index.get(top_ancestor(diagram, &rel.to));
        if let (Some(&a), Some(&b)) = (a, b) {
            if a != b {
                connected.insert((a.min(b), a.max(b)));
            }
        }
    }
    let diag = metrics.diagonal;
    let mut all_sum = 0.0;
    let mut all_count = 0usize;
    let mut connected_sum = 0.0;
    for a in 0..containers.len() {
        for b in (a + 1)..containers.len() {
            let d = dist(centre(containers[a]), centre(containers[b]));
            all_sum += d;
            all_count += 1;
            if connected.contains(&(a, b)) {
                connected_sum += d;
            }
        }
    }
    if all_count > 0 {
        metrics.all_container_distance = ratio(all_sum / all_count as f64, diag);
    }
    if !connected.is_empty() {
        metrics.connected_container_distance = ratio(connected_sum / connected.len() as f64, diag);
    }
    metrics.proximity_ratio = ratio(
        metrics.connected_container_distance,
        metrics.all_container_distance,
    );
}

/// Gap between a label box and a segment (0 when they touch): the label is
/// attached to its route when the box nearly touches it, wherever the text
/// is centred.
fn box_segment_distance(rect: super::Rect, a: Point, b: Point) -> f64 {
    if super::segment_intersects_rect(a, b, rect) {
        return 0.0;
    }
    let corners = [
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.x, rect.bottom()),
        Point::new(rect.right(), rect.bottom()),
    ];
    let to_corner = corners
        .iter()
        .map(|c| point_segment_distance(*c, a, b))
        .fold(f64::INFINITY, f64::min);
    let to_end = [a, b]
        .iter()
        .map(|p| {
            let dx = (rect.x - p.x).max(0.0).max(p.x - rect.right());
            let dy = (rect.y - p.y).max(0.0).max(p.y - rect.bottom());
            dx.hypot(dy)
        })
        .fold(f64::INFINITY, f64::min);
    to_corner.min(to_end)
}

fn add_label_metrics(diagram: &Diagram, metrics: &mut LayoutMetrics) {
    let anchors = relationship_label_anchors(diagram);
    let mut distances = Vec::new();
    for (id, anchor) in &anchors {
        let Some(rel) = diagram.relationship(id) else {
            continue;
        };
        if relationship_label(rel).trim().is_empty() {
            continue;
        }
        let points = finite_route(diagram, rel);
        if points.len() < 2 {
            continue;
        }
        let boxed = super::label_box(&relationship_label(rel), *anchor);
        let nearest = segments(&points)
            .map(|(a, b)| box_segment_distance(boxed, a, b))
            .fold(f64::INFINITY, f64::min);
        distances.push(nearest);
    }
    if distances.is_empty() {
        return;
    }
    metrics.label_route_distance_max = distances.iter().copied().fold(0.0, f64::max);
    metrics.label_route_distance_mean =
        distances.iter().fold(0.0, |a, b| a + b) / distances.len() as f64;
}
