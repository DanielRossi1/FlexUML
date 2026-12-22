//! Tests of relationship text placement and the text checks.

use super::*;
use crate::catalog::DiagramKind;

fn el(id: &str, x: f64, y: f64, w: f64, h: f64) -> Element {
    Element::new(id, "component", id, x, y, w, h)
}

fn kinds(diagram: &Diagram) -> Vec<LayoutIssueKind> {
    check_layout(diagram, &LayoutOptions::default())
        .into_iter()
        .map(|i| i.kind)
        .collect()
}

#[test]
fn label_that_cannot_avoid_its_endpoints_is_reported() {
    let mut rel = Relationship::new("r1", "dependency", "a", "b");
    rel.label = Some("a long label that is wider than the gap between the boxes".to_owned());
    let diagram = Diagram::new(DiagramKind::Component, "Own")
        .with_elements([
            el("a", 0.0, 0.0, 200.0, 70.0),
            el("b", 224.0, 0.0, 200.0, 70.0),
        ])
        .with_relationships([rel]);
    assert!(kinds(&diagram).contains(&LayoutIssueKind::LabelOverOwnEndpoint));
    assert!(LayoutIssueKind::LabelOverOwnEndpoint.is_blocking(&LayoutOptions::default()));
}

#[test]
fn text_over_a_container_title_is_reported() {
    let mut rel = Relationship::new("r1", "dependency", "a", "b");
    rel.label = Some("label inside the title band".to_owned());
    let mut a = el("a", 20.0, 16.0, 60.0, 20.0);
    let mut b = el("b", 300.0, 16.0, 60.0, 20.0);
    a.parent = Some("box".to_owned());
    b.parent = Some("box".to_owned());
    let diagram = Diagram::new(DiagramKind::Component, "Title")
        .with_elements([
            Element::new("box", "package", "box", 0.0, 0.0, 400.0, 300.0),
            a,
            b,
        ])
        .with_relationships([rel]);
    let all = check_layout(&diagram, &LayoutOptions::default());
    assert!(
        kinds(&diagram).contains(&LayoutIssueKind::LabelOverTitle),
        "{all:?} {:?}",
        relationship_label_anchors(&diagram)
    );
}

#[test]
fn placement_avoids_multiplicity_text() {
    let mut rel = Relationship::new("r1", "association", "a", "b");
    rel.label = Some("uses".to_owned());
    rel.source_multiplicity = Some("0..*".to_owned());
    let diagram = Diagram::new(DiagramKind::Class, "Mult")
        .with_elements([
            Element::new("a", "class", "A", 0.0, 0.0, 100.0, 60.0),
            Element::new("b", "class", "B", 400.0, 0.0, 100.0, 60.0),
        ])
        .with_relationships([rel]);
    let laid = auto_layout(
        &diagram,
        &LayoutOptions::default(),
        LayoutDirection::LeftToRight,
    );
    let rel = laid.relationship("r1").unwrap();
    let points = relationship_points(&laid, rel);
    let anchor = relationship_label_anchors(&laid)["r1"];
    let label = label_box("uses", anchor);
    for mult in texts::multiplicity_boxes(rel, &points) {
        assert!(!matches!(rect_relation(label, mult), RectRelation::Overlap));
    }
    assert!(!kinds(&laid).contains(&LayoutIssueKind::LabelOverlap));
}

#[test]
fn placement_prefers_a_spot_without_lines_over_it() {
    // A vertical line crosses the middle of a long horizontal route; the label
    // goes to a spot away from it.
    let mut rel = Relationship::new("r1", "dependency", "a", "b");
    rel.label = Some("far from the crossing".to_owned());
    let diagram = Diagram::new(DiagramKind::Component, "Lines")
        .with_elements([
            el("a", 0.0, 100.0, 40.0, 40.0),
            el("b", 1000.0, 100.0, 40.0, 40.0),
            el("c", 500.0, -400.0, 40.0, 40.0),
            el("d", 500.0, 600.0, 40.0, 40.0),
        ])
        .with_relationships([rel, Relationship::new("r2", "dependency", "c", "d")]);
    let anchor = relationship_label_anchors(&diagram)["r1"];
    let label = label_box("far from the crossing", anchor);
    let r2 = diagram.relationship("r2").unwrap();
    let crossed = segments_of(&relationship_points(&diagram, r2))
        .iter()
        .any(|(a, b)| segment_intersects_rect(*a, *b, label));
    assert!(!crossed, "{anchor:?}");
    assert!(!kinds(&diagram).contains(&LayoutIssueKind::EdgeOverText));
}

#[test]
fn a_line_over_a_label_is_a_non_blocking_warning() {
    let mut rel = Relationship::new("r1", "dependency", "a", "b");
    rel.label = Some("label that no spot can keep clear of the line".to_owned());
    let diagram = Diagram::new(DiagramKind::Component, "Over")
        .with_elements([
            el("a", 0.0, 100.0, 40.0, 40.0),
            el("b", 80.0, 100.0, 40.0, 40.0),
            el("c", 40.0, -500.0, 40.0, 40.0),
            el("d", 40.0, 700.0, 40.0, 40.0),
        ])
        .with_relationships([rel, Relationship::new("r2", "dependency", "c", "d")]);
    assert!(kinds(&diagram).contains(&LayoutIssueKind::EdgeOverText));
    assert!(!LayoutIssueKind::EdgeOverText.is_blocking(&LayoutOptions::default()));
}

#[test]
fn a_line_over_a_container_title_is_a_non_blocking_warning() {
    let mut child = el("c", 300.0, 200.0, 120.0, 60.0);
    child.parent = Some("box".to_owned());
    let mut r1 = Relationship::new("r1", "dependency", "a", "b");
    // Runs along the top of the container, where its name is drawn.
    r1.waypoints = vec![Point::new(60.0, 224.0), Point::new(640.0, 224.0)];
    let diagram = Diagram::new(DiagramKind::Component, "Title")
        .with_elements([
            Element::new(
                "box",
                "component",
                "Container title",
                260.0,
                200.0,
                200.0,
                160.0,
            ),
            child,
            el("a", 0.0, 200.0, 60.0, 50.0),
            el("b", 640.0, 200.0, 60.0, 50.0),
        ])
        .with_relationships([r1]);
    let issues = check_layout(&diagram, &LayoutOptions::default());
    assert!(issues
        .iter()
        .any(|i| i.kind == LayoutIssueKind::EdgeOverText && i.elements == vec!["box".to_owned()]));
    assert!(!LayoutIssueKind::EdgeOverText.is_blocking(&LayoutOptions::default()));
}

#[test]
fn the_empty_corners_of_an_ellipse_are_free_for_texts() {
    let oval = Element::new("u", "use_case", "Pay", 0.0, 0.0, 200.0, 84.0);
    let diagram = Diagram::new(DiagramKind::UseCase, "Ellipse").with_elements([oval]);
    let obstacles = texts::TextObstacles::new(&diagram);
    let covers = |x: f64, y: f64| {
        let text = Rect {
            x,
            y,
            w: 12.0,
            h: 8.0,
        };
        obstacles
            .leaves
            .iter()
            .any(|(_, strip)| matches!(rect_relation(text, *strip), RectRelation::Overlap))
    };
    for (x, y) in [(0.0, 0.0), (188.0, 0.0), (0.0, 76.0), (188.0, 76.0)] {
        assert!(!covers(x, y), "corner {x},{y}");
    }
    for (x, y) in [(94.0, 0.0), (0.0, 38.0), (188.0, 38.0), (94.0, 76.0)] {
        assert!(covers(x, y), "outline {x},{y}");
    }
}
