//! Placement and checks of the texts drawn along relationships.
//!
//! A relationship label is placed where it covers no element text area (the
//! relationship's own endpoints included, container title bands included),
//! no other label or multiplicity, and, when possible, no line of another
//! relationship; among equal spots the one closest to the middle of the route
//! wins. Multiplicities sit at fixed places near the ends of the route and are
//! treated as text boxes too.

use super::outline;
use super::structural::{header_of, title_text_boxes};
use super::*;

/// Font size of a multiplicity text in the renderer.
const MULTIPLICITY_FONT: f64 = 11.0;

/// Geometry that texts must keep clear of.
pub(super) struct TextObstacles {
    /// Area of the elements that are neither containers nor background
    /// layers: one box each, several for an ellipse.
    pub leaves: Vec<(String, Rect)>,
    /// Title bands of containers (elements that have children).
    pub bands: Vec<(String, Rect)>,
    /// Title text boxes of containers (see `title_text_boxes`).
    pub titles: Vec<(String, Rect)>,
    /// Whole boxes of containers. A label must not straddle their border.
    pub borders: Vec<Rect>,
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
        let mut titles = Vec::new();
        let mut borders = Vec::new();
        for el in &diagram.elements {
            if el.kind.as_str() == "port"
                || !(finite(el.x) && finite(el.y) && finite(el.width) && finite(el.height))
            {
                continue;
            }
            let rect = Rect::of(el);
            if parents.contains(el.id.as_str()) {
                borders.push(rect);
                titles.extend(
                    title_text_boxes(el, rect)
                        .into_iter()
                        .map(|text| (el.id.clone(), text)),
                );
                bands.push((
                    el.id.clone(),
                    Rect {
                        h: header_of(el).min(rect.h),
                        ..rect
                    },
                ));
            } else if is_back_kind(el.kind.as_str()) {
                borders.push(rect);
            } else {
                leaves.extend(
                    outline::covered(el)
                        .into_iter()
                        .map(|(x, y, w, h)| (el.id.clone(), Rect { x, y, w, h })),
                );
            }
        }
        Self {
            leaves,
            bands,
            titles,
            borders,
        }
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

/// Baseline anchor (text centred on its x) of a multiplicity text of `text`
/// at the start (`at_start`) or the end of `points`. It sits next to the end
/// point: above a horizontal end segment, to the right of a vertical one, and
/// always past the arrowhead or diamond, never on the line. On a self-loop the
/// source text goes to the left of a vertical end segment and the target text
/// to the right, so both stay outside the loop. On an end segment too short to
/// hold the text before the route turns toward the side the text is on, it goes
/// to the other side so the own line does not cover it. The SVG export and
/// the canvas (`multiplicityAnchor` in shapes.js) use the same rule.
pub fn multiplicity_anchor(
    points: &[Point],
    text: &str,
    at_start: bool,
    self_loop: bool,
) -> Option<Point> {
    if points.len() < 2 {
        return None;
    }
    let (p0, p1) = if at_start {
        (points[0], points[1])
    } else {
        (points[points.len() - 1], points[points.len() - 2])
    };
    let len = segment_length(p0, p1);
    if len == 0.0 {
        return None;
    }
    let (dx, dy) = ((p1.x - p0.x) / len, (p1.y - p0.y) / len);
    let w = text::text_width(text, MULTIPLICITY_FONT);
    let horizontal = dx.abs() >= dy.abs();
    let wanted = if horizontal { 18.0 + w / 2.0 } else { 20.0 };
    let along = wanted.min((len - 4.0).max(len / 2.0));
    let (cx, cy) = (p0.x + dx * along, p0.y + dy * along);
    // Where the route goes after the end segment.
    let next = (points.len() > 2).then(|| {
        if at_start {
            points[2]
        } else {
            points[points.len() - 3]
        }
    });
    Some(if horizontal {
        let turns_up = next.is_some_and(|p| p.y < p1.y - 0.5);
        if turns_up && len < along + w / 2.0 + 2.0 {
            Point::new(cx, cy + 14.0)
        } else {
            Point::new(cx, cy - 6.0)
        }
    } else {
        let mut side = if self_loop && at_start { -1.0 } else { 1.0 };
        if !self_loop && len < 30.0 && next.is_some_and(|p| p.x > p1.x + 0.5) {
            side = -1.0;
        }
        Point::new(p0.x + side * (w / 2.0 + 6.0), cy + 4.0)
    })
}

/// Boxes of the source and target multiplicity of `rel` along `points`, as the
/// renderer draws them (see [`multiplicity_anchor`]).
pub(super) fn multiplicity_boxes(rel: &Relationship, points: &[Point]) -> Vec<Rect> {
    let mut out = Vec::new();
    for (text, at_start) in [
        (&rel.source_multiplicity, true),
        (&rel.target_multiplicity, false),
    ] {
        if let Some(text) = text.as_ref().filter(|t| !t.trim().is_empty()) {
            if let Some(anchor) = multiplicity_anchor(points, text, at_start, rel.from == rel.to) {
                out.push(text_box(text, MULTIPLICITY_FONT, anchor));
            }
        }
    }
    out
}

/// Estimated box of a relationship label drawn at `anchor`.
pub(super) fn label_box(text: &str, anchor: Point) -> Rect {
    text_box(text, text::LABEL_FONT_SIZE, anchor)
}

/// Room the source and the target multiplicity of `rel` take to the side of a
/// vertical end segment (see [`multiplicity_anchor`]), with a little air.
pub(crate) fn multiplicity_room(rel: &Relationship) -> [f64; 2] {
    [&rel.source_multiplicity, &rel.target_multiplicity].map(|m| {
        m.as_ref()
            .filter(|t| !t.trim().is_empty())
            .map_or(0.0, |t| text::text_width(t, MULTIPLICITY_FONT) + 14.0)
    })
}

/// Distance two parallel routes need to carry the texts of `rel` between them:
/// the tallest text of the relationship plus a small margin on both sides
/// (zero for a relationship without label or multiplicity).
pub(crate) fn text_lane_gap(rel: &Relationship) -> f64 {
    let mut height = 0.0_f64;
    if !relationship_label(rel).trim().is_empty() {
        height = height.max(text::block_height(1, text::LABEL_FONT_SIZE) + 4.0);
    }
    for text in [&rel.source_multiplicity, &rel.target_multiplicity]
        .into_iter()
        .flatten()
    {
        if !text.trim().is_empty() {
            height = height.max(text::block_height(1, MULTIPLICITY_FONT) + 4.0);
        }
    }
    if height > 0.0 {
        height + 10.0
    } else {
        0.0
    }
}

/// Fractions along a segment tried for a label in the coarse set, in order.
const LABEL_T_STEPS: [f64; 3] = [0.5, 0.25, 0.75];

/// One place a label could go.
pub(super) struct LabelCandidate {
    pub anchor: Point,
    /// Fixed cost of the kind of spot (a second ring is worse than the first).
    pub penalty: f64,
    /// Signed distance of the spot from the middle of the route.
    pub from_middle: f64,
}

/// Candidate anchors along every segment of one polyline, segments nearest to
/// the middle of the route first: above and below a horizontal segment, left
/// and right of a vertical one, each with a farther ring in the fine set.
fn label_candidates(points: &[Point], w: f64, fine: bool) -> Vec<LabelCandidate> {
    // A stored middle point on a straight run would cut it in two pieces too
    // short for a wide label: candidates are taken along whole runs.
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
    let points = merged.as_slice();
    let lens: Vec<f64> = points
        .windows(2)
        .map(|pair| segment_length(pair[0], pair[1]))
        .collect();
    let total: f64 = lens.iter().sum();
    let mut order: Vec<(f64, usize, f64)> = Vec::new();
    let mut start = 0.0;
    for (i, len) in lens.iter().enumerate() {
        if *len > 0.0 {
            order.push(((start + len / 2.0 - total / 2.0).abs(), i, start));
        }
        start += len;
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Beside a vertical line the label keeps a clear gap from it.
    let side = w / 2.0 + 5.0;
    let steps: Vec<f64> = if fine {
        (1..20).map(|k| f64::from(k) / 20.0).collect()
    } else {
        LABEL_T_STEPS.to_vec()
    };
    let mut out = Vec::new();
    for (_, i, seg_start) in order {
        let (p, q) = (points[i], points[i + 1]);
        let horizontal = (q.x - p.x).abs() >= (q.y - p.y).abs();
        let offsets: Vec<(f64, f64, f64)> = match (horizontal, fine) {
            (true, false) => vec![(0.0, -9.0, 0.0), (0.0, 16.2, 0.0)],
            (true, true) => vec![
                (0.0, -9.0, 0.0),
                (0.0, 16.2, 0.0),
                (0.0, -27.0, 20.0),
                (0.0, 34.2, 20.0),
            ],
            (false, false) => vec![(side, 4.0, 0.0), (-side, 4.0, 0.0)],
            (false, true) => vec![
                (side, 4.0, 0.0),
                (-side, 4.0, 0.0),
                (side + 16.0, 4.0, 20.0),
                (-side - 16.0, 4.0, 20.0),
            ],
        };
        for t in &steps {
            let m = lerp_point(p, q, *t);
            for (dx, dy, penalty) in &offsets {
                out.push(LabelCandidate {
                    anchor: Point::new(m.x + dx, m.y + dy),
                    penalty: *penalty,
                    from_middle: seg_start + lens[i] * t - total / 2.0,
                });
            }
        }
    }
    out
}

/// Cost of a label candidate whose box is clear of everything: nothing above
/// this is accepted without trying the finer candidate set.
const ACCEPT_COST: f64 = 12.0;

/// The four sides of `rect` as segments.
fn border_segments(rect: Rect) -> [(Point, Point); 4] {
    let (l, t, r, b) = (rect.x, rect.y, rect.right(), rect.bottom());
    [
        (Point::new(l, t), Point::new(r, t)),
        (Point::new(r, t), Point::new(r, b)),
        (Point::new(r, b), Point::new(l, b)),
        (Point::new(l, b), Point::new(l, t)),
    ]
}

fn inflate(rect: Rect, by: f64) -> Rect {
    Rect {
        x: rect.x - by,
        y: rect.y - by,
        w: rect.w + 2.0 * by,
        h: rect.h + 2.0 * by,
    }
}

/// Deterministic label anchors for every drawn relationship label.
///
/// Relationships are processed in id order. Every candidate (see
/// `label_candidates`, taken along every segment of the final route, on both
/// sides and on the line) gets a cost: covering element text areas, container
/// title bands or already placed texts is very expensive, so is straddling a
/// container border, sitting on the arrowhead or the tail of its own route, or
/// having lines of other relationships through (or within 3 units of) its box.
/// Being on its own line, off to a second ring or far from the middle of the
/// route costs a little. The cheapest wins. Coarse candidates are tried first
/// and the fine set only when no coarse one is good enough.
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
    let borders: Vec<(Point, Point)> = obstacles
        .borders
        .iter()
        .flat_map(|rect| border_segments(*rect))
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
        let ends = [points[0], points[points.len() - 1]];
        let total: f64 = points
            .windows(2)
            .map(|pair| segment_length(pair[0], pair[1]))
            .sum();
        let cost = |c: &LabelCandidate| -> f64 {
            let boxed = label_box(&text, c.anchor);
            let area: f64 = fixed
                .iter()
                .chain(placed.iter())
                .map(|other| overlap_area(boxed, *other))
                .sum();
            let mut cost = c.penalty;
            if area > 0.0 {
                cost += 1000.0 + area;
            }
            let wide = inflate(boxed, 3.0);
            let crossing = lines
                .iter()
                .filter(|(id, a, b)| *id != rel.id && segment_intersects_rect(*a, *b, wide))
                .count();
            cost += 150.0 * crossing as f64;
            let straddled = borders
                .iter()
                .filter(|(a, b)| segment_intersects_rect(*a, *b, boxed))
                .count();
            cost += 60.0 * straddled as f64;
            let near = inflate(boxed, 4.0);
            if ends.iter().any(|p| {
                p.x >= near.x && p.x <= near.right() && p.y >= near.y && p.y <= near.bottom()
            }) {
                cost += 200.0;
            }
            let core = Rect {
                x: boxed.x + 10.0,
                w: (boxed.w - 20.0).max(1.0),
                ..boxed
            };
            if points
                .windows(2)
                .any(|pair| segment_intersects_rect(pair[0], pair[1], core))
            {
                cost += 6.0;
            }
            cost
        };
        let pick = |candidates: &[LabelCandidate]| -> Option<(Point, f64)> {
            let mut best: Option<(Point, f64)> = None;
            for candidate in candidates {
                let c = cost(candidate) + 0.02 * candidate.from_middle.abs().min(total);
                if best.as_ref().is_none_or(|(_, b)| c < *b) {
                    best = Some((candidate.anchor, c));
                }
                if c <= 3.0 {
                    break;
                }
            }
            best
        };
        let coarse = pick(&label_candidates(points, width, false));
        let best = match coarse {
            Some((_, c)) if c <= ACCEPT_COST => coarse,
            _ => {
                let fine = pick(&label_candidates(points, width, true));
                match (coarse, fine) {
                    (Some(a), Some(b)) => Some(if b.1 < a.1 { b } else { a }),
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
        let hit: BTreeSet<&String> = obstacles
            .leaves
            .iter()
            .filter(|(_, rect)| matches!(rect_relation(text.rect, *rect), RectRelation::Overlap))
            .map(|(id, _)| id)
            .collect();
        for id in hit {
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
    // Relationship labels straddling the border of a container.
    let border_segments: Vec<(Point, Point)> = obstacles
        .borders
        .iter()
        .flat_map(|rect| border_segments(*rect))
        .collect();
    for text in texts.iter().filter(|t| t.is_label) {
        if border_segments
            .iter()
            .any(|(a, b)| segment_intersects_rect(*a, *b, text.rect))
        {
            issues.push(issue(
                LayoutIssueKind::LabelOverBorder,
                format!(
                    "label of relationship `{}` sits on a container border",
                    text.rel
                ),
                Vec::new(),
                vec![text.rel.clone()],
            ));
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
                // Actors and ports write their name below the figure, where
                // route ends that reach the figure must not run over it.
                let (y, h) = outline::name_band(el, lines.len()).unwrap_or_else(|| {
                    let h = text::block_height(lines.len(), 13.0);
                    (c.y - h / 2.0, h)
                });
                let mut band = Rect {
                    x: c.x - widest / 2.0,
                    y,
                    w: widest,
                    h,
                };
                // A vertical text runs along the height.
                if crate::neural::is_vertical_text(el) {
                    band = Rect {
                        x: c.x - h / 2.0,
                        y: c.y - widest / 2.0,
                        w: h,
                        h: widest,
                    };
                }
                (el.id.clone(), band)
            })
        })
        .collect();
    for (rel, points) in routed {
        let segments = segments_of(points);
        // A multiplicity also has to stay clear of its own line: it sits
        // beside its end segment, but a later turn can run through it.
        for text in texts.iter().filter(|t| t.rel != rel.id || !t.is_label) {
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
        for (id, band) in &obstacles.bands {
            if rel.from == *id || rel.to == *id {
                continue;
            }
            let lengthwise = segments.iter().any(|(a, b)| {
                (a.y - b.y).abs() < 0.05
                    && a.y > band.y
                    && a.y < band.bottom()
                    && a.x.max(b.x).min(band.right()) - a.x.min(b.x).max(band.x) > 2.0
            });
            if lengthwise {
                issues.push(issue(
                    LayoutIssueKind::EdgeAlongBand,
                    format!(
                        "relationship `{}` runs lengthwise inside the title band of `{id}`",
                        rel.id
                    ),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
        let own_title = |id: &String| rel.from == *id || rel.to == *id;
        for (id, rect) in obstacles
            .titles
            .iter()
            .filter(|(id, _)| !own_title(id))
            .chain(name_boxes.iter())
        {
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
