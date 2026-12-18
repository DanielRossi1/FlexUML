//! Placement and checks of the texts drawn along relationships.
//!
//! A relationship label is placed where it covers no element text area (the
//! relationship's own endpoints included, container title bands included),
//! no other label or multiplicity, and, when possible, no line of another
//! relationship; among equal spots the one closest to the middle of the route
//! wins. Multiplicities sit at fixed places near the ends of the route and are
//! treated as text boxes too.

use super::structural::header_of;
use super::*;

/// Font size of a multiplicity text in the renderer.
const MULTIPLICITY_FONT: f64 = 11.0;

/// Geometry that texts must keep clear of.
pub(super) struct TextObstacles {
    /// Elements drawn as a whole box (not containers, not background layers).
    pub leaves: Vec<(String, Rect)>,
    /// Title bands of containers (elements that have children).
    pub bands: Vec<(String, Rect)>,
}

impl TextObstacles {
    pub fn new(diagram: &Diagram) -> Self {
        let parents: BTreeSet<&str> = diagram
            .elements
            .iter()
            .filter(|el| el.kind.as_str() != "port")
            .filter_map(|el| el.parent.as_deref())
            .collect();
        let mut leaves = Vec::new();
        let mut bands = Vec::new();
        for el in &diagram.elements {
            if el.kind.as_str() == "port"
                || !(finite(el.x) && finite(el.y) && finite(el.width) && finite(el.height))
            {
                continue;
            }
            let rect = Rect::of(el);
            if parents.contains(el.id.as_str()) {
                bands.push((
                    el.id.clone(),
                    Rect {
                        h: header_of(el).min(rect.h),
                        ..rect
                    },
                ));
            } else if !is_back_kind(el.kind.as_str()) {
                leaves.push((el.id.clone(), rect));
            }
        }
        Self { leaves, bands }
    }
}

/// Estimated box of a text of `size` drawn with its baseline anchor at `anchor`.
fn text_box(text: &str, size: f64, anchor: Point) -> Rect {
    let w = text::text_width(text, size);
    Rect {
        x: anchor.x - w / 2.0 - 2.0,
        y: anchor.y - size * 0.9 - 2.0,
        w: w + 4.0,
        h: text::block_height(1, size) + 4.0,
    }
}

/// Boxes of the source and target multiplicity of `rel` along `points`, as the
/// renderer draws them (18% and 82% of the route, 8 units above the line).
pub(super) fn multiplicity_boxes(rel: &Relationship, points: &[Point]) -> Vec<Rect> {
    let total: f64 = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .sum();
    let at = |fraction: f64| -> Point {
        let mut target = total * fraction;
        for pair in points.windows(2) {
            let len = segment_length(pair[0], pair[1]);
            if target <= len || len == 0.0 {
                let t = if len > 0.0 {
                    (target / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Point::new(
                    pair[0].x + (pair[1].x - pair[0].x) * t,
                    pair[0].y + (pair[1].y - pair[0].y) * t - 8.0,
                );
            }
            target -= len;
        }
        points[0]
    };
    let mut out = Vec::new();
    for (text, fraction) in [
        (&rel.source_multiplicity, 0.18),
        (&rel.target_multiplicity, 0.82),
    ] {
        if let Some(text) = text.as_ref().filter(|t| !t.trim().is_empty()) {
            if points.len() >= 2 {
                out.push(text_box(text, MULTIPLICITY_FONT, at(fraction)));
            }
        }
    }
    out
}

/// Estimated box of a relationship label drawn at `anchor`.
pub(super) fn label_box(text: &str, anchor: Point) -> Rect {
    text_box(text, text::LABEL_FONT_SIZE, anchor)
}

/// Deterministic label anchors for every drawn relationship label.
///
/// Relationships are processed in id order. A candidate (see
/// `label_candidates`) is scored by the area it covers of element text areas,
/// container title bands and already placed texts, then by the number of lines
/// of other relationships that cross it, then by its rank (closest to the
/// middle of the route first). Coarse candidates are tried first; the fine set
/// only when no coarse one is perfect.
pub(super) fn label_anchors_for(
    diagram: &Diagram,
    routed: &[(&Relationship, Vec<Point>)],
) -> BTreeMap<String, Point> {
    let mut sorted: Vec<&(&Relationship, Vec<Point>)> = routed.iter().collect();
    sorted.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    let obstacles = TextObstacles::new(diagram);
    let fixed: Vec<Rect> = obstacles
        .leaves
        .iter()
        .chain(obstacles.bands.iter())
        .map(|(_, rect)| *rect)
        .collect();
    let mut placed: Vec<Rect> = sorted
        .iter()
        .flat_map(|(rel, points)| multiplicity_boxes(rel, points))
        .collect();
    let lines: Vec<(&str, Point, Point)> = routed
        .iter()
        .flat_map(|(rel, points)| {
            points
                .windows(2)
                .map(|pair| (rel.id.as_str(), pair[0], pair[1]))
        })
        .collect();
    let mut anchors = BTreeMap::new();
    for (rel, points) in sorted {
        let text = relationship_label(rel);
        if text.trim().is_empty() {
            continue;
        }
        let width = text::text_width(&text, text::LABEL_FONT_SIZE);
        let score = |anchor: Point| -> (f64, usize) {
            let boxed = label_box(&text, anchor);
            let area: f64 = fixed
                .iter()
                .chain(placed.iter())
                .map(|other| overlap_area(boxed, *other))
                .sum();
            let crossing = lines
                .iter()
                .filter(|(id, a, b)| *id != rel.id && segment_intersects_rect(*a, *b, boxed))
                .count();
            (area, crossing)
        };
        let pick = |candidates: &[Point]| -> Option<(Point, (f64, usize))> {
            let mut best: Option<(Point, (f64, usize))> = None;
            for candidate in candidates {
                let s = score(*candidate);
                let better = match &best {
                    None => true,
                    Some((_, b)) => s.0.total_cmp(&b.0).then(s.1.cmp(&b.1)).is_lt(),
                };
                if better {
                    best = Some((*candidate, s));
                }
                if s.0 == 0.0 && s.1 == 0 {
                    break;
                }
            }
            best
        };
        let coarse = pick(&label_candidates(points, width, false));
        let best = match coarse {
            Some((_, (area, crossing))) if area == 0.0 && crossing == 0 => coarse,
            _ => {
                let fine = pick(&label_candidates(points, width, true));
                match (coarse, fine) {
                    (Some(a), Some(b)) => {
                        if b.1 .0.total_cmp(&a.1 .0).then(b.1 .1.cmp(&a.1 .1)).is_lt() {
                            Some(b)
                        } else {
                            Some(a)
                        }
                    }
                    (a, b) => a.or(b),
                }
            }
        };
        let anchor = best
            .map(|(point, _)| point)
            .unwrap_or_else(|| relationship_label_midpoint(points));
        placed.push(label_box(&text, anchor));
        anchors.insert(rel.id.clone(), anchor);
    }
    anchors
}

/// One drawn text of a relationship.
struct DrawnText {
    rel: String,
    rect: Rect,
    is_label: bool,
}

fn issue(
    kind: LayoutIssueKind,
    message: String,
    elements: Vec<String>,
    rels: Vec<String>,
) -> LayoutIssue {
    LayoutIssue::new(kind, message, elements, rels)
}

/// Checks the texts of relationships: overlaps among them, covering the
/// endpoints' own boxes, unrelated elements and container titles, and lines of
/// other relationships running over them.
pub(super) fn text_issues(
    diagram: &Diagram,
    routed: &[(&Relationship, Vec<Point>)],
) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    let anchors = label_anchors_for(diagram, routed);
    let obstacles = TextObstacles::new(diagram);
    let mut texts: Vec<DrawnText> = Vec::new();
    for (rel, points) in routed {
        if let Some(anchor) = anchors.get(&rel.id) {
            texts.push(DrawnText {
                rel: rel.id.clone(),
                rect: label_box(&relationship_label(rel), *anchor),
                is_label: true,
            });
        }
        for rect in multiplicity_boxes(rel, points) {
            texts.push(DrawnText {
                rel: rel.id.clone(),
                rect,
                is_label: false,
            });
        }
    }
    for i in 0..texts.len() {
        for j in (i + 1)..texts.len() {
            let (a, b) = (&texts[i], &texts[j]);
            if matches!(rect_relation(a.rect, b.rect), RectRelation::Overlap) {
                let mut rels = vec![a.rel.clone(), b.rel.clone()];
                rels.dedup();
                let what = if a.is_label && b.is_label {
                    "labels"
                } else {
                    "texts"
                };
                issues.push(issue(
                    LayoutIssueKind::LabelOverlap,
                    format!(
                        "{what} of relationships `{}` and `{}` overlap",
                        a.rel, b.rel
                    ),
                    Vec::new(),
                    rels,
                ));
            }
        }
    }
    let by_id: BTreeMap<&str, &Relationship> = routed
        .iter()
        .map(|(rel, _)| (rel.id.as_str(), *rel))
        .collect();
    for text in &texts {
        let Some(rel) = by_id.get(text.rel.as_str()) else {
            continue;
        };
        for (id, rect) in &obstacles.leaves {
            if !matches!(rect_relation(text.rect, *rect), RectRelation::Overlap) {
                continue;
            }
            if *id == rel.from || *id == rel.to {
                issues.push(issue(
                    LayoutIssueKind::LabelOverOwnEndpoint,
                    format!(
                        "text of relationship `{}` covers its own endpoint `{id}`",
                        rel.id
                    ),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            } else if !is_ancestor_element(diagram, id, &rel.from)
                && !is_ancestor_element(diagram, id, &rel.to)
            {
                issues.push(issue(
                    LayoutIssueKind::LabelOverNode,
                    format!("label of relationship `{}` overlaps element `{id}`", rel.id),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
        for (id, rect) in &obstacles.bands {
            if matches!(rect_relation(text.rect, *rect), RectRelation::Overlap) {
                issues.push(issue(
                    LayoutIssueKind::LabelOverTitle,
                    format!(
                        "text of relationship `{}` covers the title of container `{id}`",
                        rel.id
                    ),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    // Lines of other relationships over texts and over element names.
    let name_boxes: Vec<(String, Rect)> = diagram
        .elements
        .iter()
        .filter(|el| obstacles.leaves.iter().any(|(id, _)| *id == el.id))
        .filter(|el| {
            !matches!(
                el.kind.as_str(),
                "note" | "provided_interface" | "required_interface"
            )
        })
        .filter_map(|el| {
            let lines = text::name_lines(el);
            let widest = lines
                .iter()
                .map(|l| text::text_width(l, 13.0))
                .fold(0.0_f64, f64::max);
            (widest > 0.0).then(|| {
                let c = Rect::of(el).center();
                let h = text::block_height(lines.len(), 13.0);
                (
                    el.id.clone(),
                    Rect {
                        x: c.x - widest / 2.0,
                        y: c.y - h / 2.0,
                        w: widest,
                        h,
                    },
                )
            })
        })
        .collect();
    for (rel, points) in routed {
        let segments = segments_of(points);
        for text in texts.iter().filter(|t| t.rel != rel.id) {
            if segments
                .iter()
                .any(|(a, b)| segment_intersects_rect(*a, *b, text.rect))
            {
                issues.push(issue(
                    LayoutIssueKind::EdgeOverText,
                    format!(
                        "relationship `{}` runs over a text of relationship `{}`",
                        rel.id, text.rel
                    ),
                    Vec::new(),
                    vec![rel.id.clone(), text.rel.clone()],
                ));
            }
        }
        for (id, rect) in &name_boxes {
            if segments
                .iter()
                .any(|(a, b)| segment_intersects_rect(*a, *b, *rect))
            {
                issues.push(issue(
                    LayoutIssueKind::EdgeOverText,
                    format!("relationship `{}` runs over the name of `{id}`", rel.id),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}
