//! Unit tests of the routing stages.

use super::index::BoxIndex;

#[test]
fn index_ignores_non_finite_boxes_and_answers_wide_queries() {
    let mut index = BoxIndex::default();
    index.insert(7, 0.0, 0.0, 1e12, 1e12);
    index.insert(8, f64::NAN, 0.0, 1.0, 1.0);
    assert_eq!(index.query(0.0, 0.0, 10.0, 10.0), vec![7]);
    assert_eq!(
        index.query(f64::NEG_INFINITY, 0.0, f64::INFINITY, 1.0),
        vec![7]
    );
}

#[test]
fn two_routes_from_one_actor_side_get_separate_ports() {
    use crate::catalog::DiagramKind;
    use crate::layout::{check_layout, reroute_relationships, LayoutIssueKind, LayoutOptions};
    use crate::model::{Diagram, Element, Relationship};

    let mut diagram = Diagram::new(DiagramKind::UseCase, "Actor")
        .with_elements([
            Element::with_catalog_size("who", "actor", "Who", 0.0, 160.0),
            Element::with_catalog_size("one", "use_case", "One", 330.0, 40.0),
            Element::with_catalog_size("two", "use_case", "Two", 330.0, 260.0),
        ])
        .with_relationships([
            Relationship::new("r1", "association", "who", "one"),
            Relationship::new("r2", "association", "who", "two"),
        ]);
    let options = LayoutOptions::default();
    reroute_relationships(&mut diagram, &["r1".to_owned(), "r2".to_owned()], &options);
    let y_of = |id: &str| diagram.relationship(id).unwrap().waypoints[0].y;
    assert!(
        (y_of("r1") - y_of("r2")).abs() >= options.edge_edge,
        "{} {}",
        y_of("r1"),
        y_of("r2")
    );
    let issues = check_layout(&diagram, &options);
    assert!(!issues
        .iter()
        .any(|i| i.kind == LayoutIssueKind::EdgeOverlap));
}
