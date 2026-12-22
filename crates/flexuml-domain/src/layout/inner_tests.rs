//! Lines between a container and its own content.

use super::*;
use crate::catalog::DiagramKind;

fn element(id: &str, parent: Option<&str>, rect: (f64, f64, f64, f64)) -> Element {
    let kind = if parent.is_none() {
        "ai_agent"
    } else {
        "ai_tool"
    };
    let mut element = Element::new(id, kind, id, rect.0, rect.1, rect.2, rect.3);
    element.parent = parent.map(str::to_owned);
    element
}

fn diagram(elements: Vec<Element>, pairs: &[(&str, &str)]) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::AiArchitecture, "d");
    diagram.elements = elements;
    diagram.relationships = pairs
        .iter()
        .enumerate()
        .map(|(i, (from, to))| Relationship::new(format!("r{i}"), "invokes", *from, *to))
        .collect();
    diagram
}

fn route_all(diagram: &mut Diagram) {
    let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
    reroute_relationships(diagram, &ids, &LayoutOptions::default());
}

/// Every route is one straight line inside the container, and nothing is
/// reported about it.
fn assert_clean(diagram: &Diagram, outer: &str) {
    let area = Rect::of(diagram.element(outer).unwrap());
    for rel in &diagram.relationships {
        let points = relationship_points(diagram, rel);
        assert_eq!(points.len(), 3 - usize::from(rel.waypoints.is_empty()));
        let (a, b) = (points[0], points[points.len() - 1]);
        assert!(
            (a.x - b.x).abs() < 0.01 || (a.y - b.y).abs() < 0.01,
            "{points:?}"
        );
        for p in &points {
            assert!(area.inflate(0.5).x <= p.x && p.x <= area.right() + 0.5);
            assert!(area.y - 0.5 <= p.y && p.y <= area.bottom() + 0.5);
        }
    }
    let issues: Vec<LayoutIssue> = check_layout(diagram, &LayoutOptions::default())
        .into_iter()
        .filter(|i| !i.relationships.is_empty())
        .collect();
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_child_on_each_side_gets_a_short_line_in_both_directions() {
    let outer = || element("a", None, (0.0, 0.0, 600.0, 500.0));
    for (x, y) in [(40.0, 210.0), (400.0, 210.0), (220.0, 390.0)] {
        for pair in [("a", "c"), ("c", "a")] {
            let child = element("c", Some("a"), (x, y, 160.0, 80.0));
            let mut d = diagram(vec![outer(), child], &[pair]);
            assert_clean(&d, "a");
            route_all(&mut d);
            assert_eq!(d.relationships[0].waypoints.len(), 1);
            assert_clean(&d, "a");
            let points = relationship_points(&d, &d.relationships[0]);
            let to_outer = if pair.0 == "a" { points[0] } else { points[2] };
            let on_border = to_outer.x.abs() < 0.01
                || (to_outer.x - 600.0).abs() < 0.01
                || (to_outer.y - 500.0).abs() < 0.01;
            assert!(on_border, "{points:?}");
        }
    }
}

#[test]
fn several_children_and_a_grandchild_get_their_own_lines() {
    let mut d = diagram(
        vec![
            element("a", None, (0.0, 0.0, 700.0, 600.0)),
            element("c1", Some("a"), (40.0, 90.0, 160.0, 80.0)),
            element("c2", Some("a"), (40.0, 220.0, 160.0, 80.0)),
            element("b", Some("a"), (300.0, 300.0, 340.0, 260.0)),
            element("g", Some("b"), (360.0, 390.0, 160.0, 80.0)),
        ],
        &[("a", "c1"), ("a", "c2"), ("g", "a"), ("a", "c1")],
    );
    assert_clean(&d, "a");
    route_all(&mut d);
    assert_clean(&d, "a");
    let first = relationship_points(&d, &d.relationships[0]);
    let second = relationship_points(&d, &d.relationships[3]);
    assert!(
        (first[0].y - second[0].y).abs() >= 15.9,
        "{first:?} {second:?}"
    );
}

#[test]
fn a_sibling_in_the_way_and_the_title_band_are_avoided() {
    let d = diagram(
        vec![
            element("a", None, (0.0, 0.0, 700.0, 400.0)),
            element("c", Some("a"), (260.0, 100.0, 160.0, 80.0)),
            element("s", Some("a"), (40.0, 100.0, 160.0, 80.0)),
        ],
        &[("a", "c")],
    );
    let points = relationship_points(&d, &d.relationships[0]);
    // Left is blocked and top is the title: down is shorter than right.
    assert!((points[0].y - 400.0).abs() < 0.01, "{points:?}");
}

#[test]
fn old_waypoints_are_dropped_when_the_child_moves_in_and_out() {
    let mut d = diagram(
        vec![
            element("a", None, (0.0, 0.0, 600.0, 500.0)),
            element("c", Some("a"), (40.0, 210.0, 160.0, 80.0)),
        ],
        &[("a", "c")],
    );
    d.relationships[0].waypoints = vec![Point::new(1100.0, 700.0)];
    // Drawn cleanly even before routing.
    let points = relationship_points(&d, &d.relationships[0]);
    assert_eq!(points.len(), 2, "{points:?}");
    reroute_attached(&mut d, &["a".to_owned()], &LayoutOptions::default());
    assert_clean(&d, "a");

    // The container moves.
    for element in &mut d.elements {
        element.x += 900.0;
    }
    reroute_attached(&mut d, &["a".to_owned()], &LayoutOptions::default());
    assert_clean(&d, "a");

    // The child moves out again.
    let inside = d.relationships[0].waypoints.clone();
    d.elements[1].parent = None;
    d.elements[1].x = 100.0;
    reroute_attached(&mut d, &["c".to_owned()], &LayoutOptions::default());
    assert_ne!(d.relationships[0].waypoints, inside);
    let issues = check_layout(&d, &LayoutOptions::default());
    assert!(
        issues.iter().all(|i| i.relationships.is_empty()),
        "{issues:?}"
    );
}

#[test]
fn a_locked_route_that_leaves_the_container_is_kept_and_reported() {
    let mut d = diagram(
        vec![
            element("a", None, (0.0, 0.0, 600.0, 500.0)),
            element("c", Some("a"), (40.0, 210.0, 160.0, 80.0)),
        ],
        &[("a", "c")],
    );
    d.relationships[0].waypoints = vec![Point::new(900.0, 250.0)];
    d.relationships[0].locked = true;
    route_all(&mut d);
    assert_eq!(d.relationships[0].waypoints, [Point::new(900.0, 250.0)]);
    let issues = check_layout(&d, &LayoutOptions::default());
    assert!(issues
        .iter()
        .any(|i| i.kind == LayoutIssueKind::EdgeReentersContainer));
}

#[test]
fn auto_layout_leaves_room_for_the_line() {
    let mut d = diagram(
        vec![
            element("a", None, (0.0, 0.0, 200.0, 100.0)),
            element("c1", Some("a"), (0.0, 0.0, 160.0, 80.0)),
            element("c2", Some("a"), (0.0, 0.0, 160.0, 80.0)),
            element("c3", Some("a"), (0.0, 0.0, 160.0, 80.0)),
        ],
        &[("a", "c1"), ("a", "c2"), ("c3", "a")],
    );
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        d = auto_layout(&d, &LayoutOptions::default(), direction);
        assert_clean(&d, "a");
    }
}
