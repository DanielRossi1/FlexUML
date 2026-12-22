//! Regression test for the title band rule of the router, run on the stored
//! sample `examples/sample-state.md`.
//!
//! The transition `cancel [unpaid]` leaves `confirmed`, which sits inside the
//! composite `processing` and its region, and enters `cancelled`, which is
//! outside. The route the CLI `flexuml route --apply` produces must not run
//! lengthwise inside the title band of a container it does not connect, must
//! not be flagged `EdgeAlongBand`, and must stay close to the straight distance
//! between the two outlines.

use std::collections::HashMap;

use flexuml_domain::layout::{check_layout, reroute_relationships};
use flexuml_domain::{Diagram, Element, LayoutIssueKind, LayoutOptions, Point};
use flexuml_markdown::FlexMarkdownCodec;

const LABEL: &str = "cancel [unpaid]";

/// Title band heights of the containers, as drawn (see `header_height`).
const COMPOSITE_BAND: f64 = 38.0;
const REGION_BAND: f64 = 28.0;

/// Outline of a box given as (x, y, width, height).
type Rect = (f64, f64, f64, f64);

fn outline(element: &Element) -> Rect {
    (element.x, element.y, element.width, element.height)
}

/// Closest point of a box outline to `p` (clamping onto the box).
fn clamp_to(rect: Rect, p: Point) -> Point {
    Point::new(
        p.x.clamp(rect.0, rect.0 + rect.2),
        p.y.clamp(rect.1, rect.1 + rect.3),
    )
}

/// Manhattan distance between two axis-aligned boxes (zero when they touch or overlap).
fn outline_manhattan(a: Rect, b: Rect) -> f64 {
    let dx = (b.0 - (a.0 + a.2)).max(a.0 - (b.0 + b.2)).max(0.0);
    let dy = (b.1 - (a.1 + a.3)).max(a.1 - (b.1 + b.3)).max(0.0);
    dx + dy
}

/// Ids of `id` and all its ancestors.
fn chain(diagram: &Diagram, id: &str) -> Vec<String> {
    let parents: HashMap<&str, Option<&str>> = diagram
        .elements
        .iter()
        .map(|e| (e.id.as_str(), e.parent.as_deref()))
        .collect();
    let mut out = vec![id.to_owned()];
    let mut current = parents.get(id).copied().flatten();
    while let Some(parent) = current {
        out.push(parent.to_owned());
        current = parents.get(parent).copied().flatten();
    }
    out
}

#[test]
fn stored_sample_cancel_unpaid_route_avoids_foreign_bands_and_stays_direct() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/sample-state.md"
    );
    let markdown = std::fs::read_to_string(path).expect("the stored sample is readable");
    let mut diagram = FlexMarkdownCodec::new()
        .decode_diagram(&markdown)
        .expect("the stored sample parses");

    // Start from the stored element positions with every route cleared, so the
    // result is what the router finds on its own, then run the same re-route
    // `flexuml route --apply` performs over every relationship.
    for rel in &mut diagram.relationships {
        rel.waypoints.clear();
    }
    let options = LayoutOptions::for_diagram(&diagram);
    let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
    reroute_relationships(&mut diagram, &ids, &options);

    let rel = diagram
        .relationships
        .iter()
        .find(|r| r.label.as_deref() == Some(LABEL))
        .expect("the sample has the cancel [unpaid] transition")
        .clone();
    let source = diagram
        .elements
        .iter()
        .find(|e| e.id == rel.from)
        .expect("source exists");
    let target = diagram
        .elements
        .iter()
        .find(|e| e.id == rel.to)
        .expect("target exists");
    let (source_box, target_box) = (outline(source), outline(target));

    // Drawn polyline: the stored waypoints, with each end joined to its outline.
    assert!(!rel.waypoints.is_empty(), "the route has waypoints");
    let waypoints = &rel.waypoints;
    let mut polyline = vec![clamp_to(source_box, waypoints[0])];
    polyline.extend(waypoints.iter().copied());
    polyline.push(clamp_to(target_box, waypoints[waypoints.len() - 1]));

    // Foreign containers: every composite or region that is not an ancestor of
    // both ends. Their title bands must not be run through lengthwise.
    let common: Vec<String> = {
        let from_chain = chain(&diagram, &rel.from);
        let to_chain = chain(&diagram, &rel.to);
        from_chain
            .into_iter()
            .filter(|id| to_chain.contains(id))
            .collect()
    };
    let bands: Vec<(&str, Rect)> = diagram
        .elements
        .iter()
        .filter_map(|e| {
            let band = match e.kind.as_str() {
                "composite_state" => COMPOSITE_BAND,
                "state_region" => REGION_BAND,
                _ => return None,
            };
            (!common.contains(&e.id)).then_some((e.id.as_str(), (e.x, e.y, e.width, band)))
        })
        .collect();
    assert!(!bands.is_empty(), "the sample has foreign containers");
    for pair in polyline.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.y - b.y).abs() >= 0.05 {
            continue;
        }
        for (id, (bx, by, bw, bh)) in &bands {
            let inside_y = a.y > *by && a.y < by + bh;
            let overlap = a.x.max(b.x).min(bx + bw) - a.x.min(b.x).max(*bx);
            assert!(
                !(inside_y && overlap > 2.0),
                "segment {a:?}-{b:?} runs inside the title band of `{id}`"
            );
        }
    }

    let issues = check_layout(&diagram, &options);
    assert!(
        !issues.iter().any(|issue| {
            issue.kind == LayoutIssueKind::EdgeAlongBand && issue.relationships.contains(&rel.id)
        }),
        "the cancel [unpaid] route runs along a title band"
    );

    // Length of the drawn route against the Manhattan distance between the outlines.
    let outline_distance = outline_manhattan(source_box, target_box);
    let length: f64 = polyline
        .windows(2)
        .map(|pair| (pair[1].x - pair[0].x).abs() + (pair[1].y - pair[0].y).abs())
        .sum();
    assert!(
        length < 1.5 * outline_distance,
        "route length {length} is not below 1.5 x {outline_distance}"
    );
}
