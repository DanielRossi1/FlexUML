use std::collections::BTreeSet;

use crate::layout::{check_layout, relationship_points, LayoutIssueKind, LayoutOptions};
use crate::model::{Diagram, Element, Point, Relationship};

fn element(id: &str, kind: &str, name: &str, at: (f64, f64), size: (f64, f64)) -> Element {
    Element::new(id, kind, name, at.0, at.1, size.0, size.1)
}

/// Runs every case of `family` through `relationship_points`.
fn check(family: &str) {
    let mut seen = 0;
    for line in include_str!("outline_cases.txt").lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.first() != Some(&family) {
            continue;
        }
        let number = |i: usize| fields[i].parse::<f64>().expect("number");
        let (lat, expected) = (number(7), number(8));
        let size = (number(4), number(5));
        let mut tested = element("a", fields[1], fields[3], (100.0, 200.0), size);
        for (index, entry) in fields[2].split(';').enumerate() {
            match entry.split_once('=') {
                Some((key, value)) => {
                    tested.props.insert(key.to_owned(), value.replace('_', " "));
                }
                None if index == 0 && entry != "-" => {
                    tested.props.insert("shape".to_owned(), entry.to_owned());
                }
                None => {}
            }
        }
        let other = element("b", "class", "b", (900.0, 900.0), (100.0, 60.0));
        let waypoint = match fields[6] {
            "left" => Point::new(0.0, lat),
            "right" => Point::new(1000.0, lat),
            "top" => Point::new(lat, 0.0),
            _ => Point::new(lat, 1000.0),
        };
        let mut diagram = Diagram::new(crate::catalog::DiagramKind::Class, "d");
        diagram.elements = vec![tested, other];
        let mut rel = Relationship::new("r", "association", "a", "b");
        rel.waypoints = vec![waypoint];
        let end = relationship_points(&diagram, &rel)[0];
        let (along, across) = match fields[6] {
            "left" | "right" => (end.y, end.x),
            _ => (end.x, end.y),
        };
        assert!(
            (along - lat).abs() < 1e-6,
            "{line}: end {end:?} left the line"
        );
        assert!((across - expected).abs() < 1e-3, "{line}: got {across}");
        seen += 1;
    }
    assert!(seen > 0, "no case for {family}");
}

macro_rules! families {
    ($($name:ident),*) => {
        $(#[test]
        fn $name() {
            check(stringify!($name));
        })*

        #[test]
        fn every_family_is_tested() {
            let listed: BTreeSet<&str> = [$(stringify!($name)),*].into();
            let used: BTreeSet<&str> = include_str!("outline_cases.txt")
                .lines()
                .filter(|line| !line.starts_with('#'))
                .filter_map(|line| line.split_whitespace().next())
                .filter(|family| !["bent", "inside"].contains(family))
                .collect();
            assert_eq!(listed, used);
        }
    };
}

families!(
    ellipse, circle, interface, actor, port, diamond, bar, cube, fold, signal, rounded, package,
    store, graph, ai, shape, trapezoid, cuboid, tensor, tokens, neurons, polygon, matrix, image
);

#[test]
fn bent_ends_reach_the_figure_with_right_angles() {
    let mut seen = 0;
    for line in include_str!("outline_cases.txt").lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.first() != Some(&"bent") {
            continue;
        }
        let number = |text: &str| text.parse::<f64>().expect("number");
        let lat = number(fields[7]);
        let tested = element(
            "a",
            fields[1],
            fields[3],
            (100.0, 200.0),
            (number(fields[4]), number(fields[5])),
        );
        let other = element("b", "class", "b", (900.0, 900.0), (100.0, 60.0));
        let waypoints = match fields[6] {
            "left" => [Point::new(0.0, lat), Point::new(0.0, 930.0)],
            "right" => [Point::new(1100.0, lat), Point::new(1100.0, 930.0)],
            "top" => [Point::new(lat, 0.0), Point::new(950.0, 0.0)],
            _ => [Point::new(lat, 1100.0), Point::new(950.0, 1100.0)],
        };
        let mut diagram = Diagram::new(crate::catalog::DiagramKind::Class, "d");
        diagram.elements = vec![tested, other];
        let mut rel = Relationship::new("r", "association", "a", "b");
        rel.waypoints = waypoints.to_vec();
        let points = relationship_points(&diagram, &rel);
        for (point, pair) in points.iter().zip(&fields[8..]) {
            let (x, y) = pair.split_once(',').expect("x,y");
            assert!(
                (point.x - number(x)).abs() < 1e-3 && (point.y - number(y)).abs() < 1e-3,
                "{line}: {points:?}"
            );
        }
        for leg in points.windows(2) {
            let (dx, dy) = (leg[0].x - leg[1].x, leg[0].y - leg[1].y);
            assert!(dx.abs() < 1e-6 || dy.abs() < 1e-6, "{line}: {points:?}");
        }
        assert_eq!(rel.waypoints, waypoints, "stored route changed");
        seen += 1;
    }
    assert!(seen > 0);
}

#[test]
fn a_container_and_its_content_are_joined_inside() {
    let mut seen = 0;
    for line in include_str!("outline_cases.txt").lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.first() != Some(&"inside") {
            continue;
        }
        let number = |i: usize| fields[i].parse::<f64>().expect("number");
        let outer = element("a", fields[1], "a", (100.0, 200.0), (number(2), number(3)));
        let mut content = element(
            "b",
            fields[4],
            "b",
            (number(5), number(6)),
            (number(7), number(8)),
        );
        content.parent = Some("a".to_owned());
        let mut diagram = Diagram::new(crate::catalog::DiagramKind::Class, "d");
        diagram.elements = vec![outer, content];
        let mut rel = Relationship::new("r", "association", "a", "b");
        let point = |text: &str| {
            let (x, y) = text.split_once(',').expect("x,y");
            Point::new(x.parse().expect("x"), y.parse().expect("y"))
        };
        if fields[9] != "-" {
            rel.waypoints = vec![point(fields[9])];
        }
        diagram.relationships = vec![rel.clone()];
        let points = relationship_points(&diagram, &rel);
        let expected: Vec<Point> = fields[10..].iter().map(|text| point(text)).collect();
        assert_eq!(points.len(), expected.len(), "{line}: {points:?}");
        for (p, q) in points.iter().zip(&expected) {
            assert!(
                (p.x - q.x).abs() < 1e-3 && (p.y - q.y).abs() < 1e-3,
                "{line}: {points:?}"
            );
        }
        seen += 1;
    }
    assert!(seen > 0);
}

/// A port on the right border of a classifier and three parts beside it: the
/// only free side of the port is shorter than three routes at the usual margin.
fn crowded_port() -> Diagram {
    let mut diagram = Diagram::new(crate::catalog::DiagramKind::CompositeStructure, "d");
    diagram.elements = vec![
        element(
            "owner",
            "structured_classifier",
            "Owner",
            (60.0, 120.0),
            (330.0, 270.0),
        ),
        element("p", "port", "ignition", (363.0, 135.0), (54.0, 54.0)),
        element("a", "part", "a", (620.0, 75.0), (190.0, 110.0)),
        element("b", "part", "b", (620.0, 245.0), (190.0, 110.0)),
        element("c", "part", "c", (620.0, 415.0), (190.0, 110.0)),
    ];
    diagram.relationships = ["a", "b", "c"]
        .map(|to| Relationship::new(format!("to_{to}"), "connector", "p", to))
        .to_vec();
    diagram
}

fn issues_of(diagram: &Diagram, kind: LayoutIssueKind) -> usize {
    check_layout(diagram, &LayoutOptions::default())
        .iter()
        .filter(|issue| issue.kind == kind)
        .count()
}

#[test]
fn crowded_small_figure_keeps_every_end_on_it_without_overlaps() {
    let mut diagram = crowded_port();
    let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
    crate::layout::reroute_relationships(&mut diagram, &ids, &LayoutOptions::default());
    for kind in [
        LayoutIssueKind::EdgeEndDetached,
        LayoutIssueKind::EdgeOverlap,
        LayoutIssueKind::EdgeTooClose,
    ] {
        assert_eq!(issues_of(&diagram, kind), 0, "{kind:?}: {diagram:?}");
    }
}

#[test]
fn an_end_beside_the_name_is_detached_and_blocking() {
    let mut diagram = crowded_port();
    diagram.relationships.truncate(1);
    // Level with the port square: attached.
    diagram.relationships[0].waypoints = vec![Point::new(500.0, 153.0)];
    assert_eq!(issues_of(&diagram, LayoutIssueKind::EdgeEndDetached), 0);
    // Level with the name below it: touches nothing.
    diagram.relationships[0].waypoints = vec![Point::new(500.0, 179.5)];
    assert_eq!(issues_of(&diagram, LayoutIssueKind::EdgeEndDetached), 1);
    assert!(LayoutIssueKind::EdgeEndDetached.is_blocking(&LayoutOptions::default()));
}

#[test]
fn ends_off_an_outline_are_detached_for_any_shape() {
    for (kind, size, waypoint, detached) in [
        // Beside the circle of a final node.
        ("final_node", (46.0, 46.0), Point::new(0.0, 244.0), true),
        ("final_node", (46.0, 46.0), Point::new(0.0, 223.0), false),
        // A slanted last leg into the empty corner of a diamond.
        ("decision_node", (80.0, 60.0), Point::new(0.0, 150.0), false),
        // Over the open end of a data store.
        (
            "dfd_data_store",
            (180.0, 60.0),
            Point::new(110.0, 0.0),
            true,
        ),
        ("class", (180.0, 60.0), Point::new(110.0, 0.0), false),
    ] {
        let mut diagram = Diagram::new(crate::catalog::DiagramKind::Class, "d");
        diagram.elements = vec![
            element("a", kind, "", (100.0, 200.0), size),
            element("b", "class", "b", (900.0, 900.0), (100.0, 60.0)),
        ];
        let mut rel = Relationship::new("r", "association", "a", "b");
        rel.waypoints = vec![waypoint, Point::new(waypoint.x, 930.0)];
        diagram.relationships = vec![rel];
        let found = check_layout(&diagram, &LayoutOptions::default())
            .iter()
            .any(|i| i.kind == LayoutIssueKind::EdgeEndDetached && i.elements == ["a"]);
        assert_eq!(found, detached, "{kind} toward {waypoint:?}");
    }
}
