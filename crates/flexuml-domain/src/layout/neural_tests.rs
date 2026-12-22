use super::{auto_layout, check_layout, outline, reroute_relationships, route_relationship};
use super::{LayoutDirection, LayoutOptions};
use crate::catalog::DiagramKind;
use crate::model::{Diagram, Element, Point, Relationship, Side};

const BOTH: [LayoutDirection; 2] = [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom];

fn size(kind: &str) -> (f64, f64) {
    match kind {
        "nn_tokens" => (180.0, 74.0),
        "nn_tensor" => (120.0, 150.0),
        "nn_op" => (44.0, 44.0),
        _ => (150.0, 56.0),
    }
}

/// A diagram with the nodes in a row, as a user would roughly place them.
fn diagram(nodes: &[(&str, &str)], lines: &[(&str, &str, &str)]) -> Diagram {
    let mut x = 0.0;
    let elements: Vec<Element> = nodes
        .iter()
        .map(|(id, kind)| {
            let (w, h) = size(kind);
            let el = Element::new(*id, *kind, *id, x, 200.0 - h / 2.0, w, h);
            x += w + 60.0;
            el
        })
        .collect();
    let relationships = lines
        .iter()
        .enumerate()
        .map(|(i, (kind, from, to))| Relationship::new(format!("r{i}"), *kind, *from, *to));
    Diagram::new(DiagramKind::NeuralArchitecture, "test")
        .with_elements(elements)
        .with_relationships(relationships)
}

fn residual(skips: &[(&str, &str)]) -> Diagram {
    let nodes = [
        ("t", "nn_tokens"),
        ("n1", "nn_norm"),
        ("a", "nn_attention"),
        ("p1", "nn_op"),
        ("n2", "nn_norm"),
        ("m", "nn_linear"),
        ("p2", "nn_op"),
        ("o", "nn_data"),
    ];
    let mut lines: Vec<(&str, &str, &str)> = nodes
        .windows(2)
        .map(|pair| ("nn_flow", pair[0].0, pair[1].0))
        .collect();
    lines.extend(skips.iter().map(|(from, to)| ("nn_skip", *from, *to)));
    diagram(&nodes, &lines)
}

fn chain() -> Diagram {
    residual(&[("t", "p1"), ("p1", "p2")])
}

fn long() -> Diagram {
    residual(&[("t", "p1"), ("p1", "p2"), ("t", "p2")])
}

fn laid(diagram: &Diagram, direction: LayoutDirection) -> Diagram {
    auto_layout(diagram, &LayoutOptions::default(), direction)
}

/// The same positions with every line routed anew.
fn routed(diagram: &Diagram) -> Diagram {
    let mut next = diagram.clone();
    let ids: Vec<String> = next.relationships.iter().map(|r| r.id.clone()).collect();
    reroute_relationships(&mut next, &ids, &LayoutOptions::default());
    next
}

fn clean(diagram: &Diagram) {
    let options = LayoutOptions {
        count_crossings_as_errors: true,
        ..LayoutOptions::default()
    };
    let issues = check_layout(diagram, &options);
    assert!(issues.is_empty(), "{issues:#?}");
}

fn across(diagram: &Diagram, id: &str, direction: LayoutDirection) -> f64 {
    let centre = outline::port_center(diagram.element(id).unwrap());
    match direction {
        LayoutDirection::LeftToRight => centre.y,
        LayoutDirection::TopToBottom => centre.x,
    }
}

fn on_one_line(diagram: &Diagram, ids: &[&str], direction: LayoutDirection) {
    let first = across(diagram, ids[0], direction);
    for id in ids {
        let at = across(diagram, id, direction);
        assert!((at - first).abs() < 0.6, "{id} at {at}, not on {first}");
    }
}

fn in_order(diagram: &Diagram, ids: &[&str], direction: LayoutDirection) {
    let at: Vec<f64> = ids
        .iter()
        .map(|id| {
            let el = diagram.element(id).unwrap();
            match direction {
                LayoutDirection::LeftToRight => el.x,
                LayoutDirection::TopToBottom => el.y,
            }
        })
        .collect();
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{at:?}");
}

const CHAIN: [&str; 8] = ["t", "n1", "a", "p1", "n2", "m", "p2", "o"];

#[test]
fn residual_chains_are_one_line_with_clean_skips() {
    for diagram in [chain(), long()] {
        for direction in BOTH {
            let next = laid(&diagram, direction);
            on_one_line(&next, &CHAIN, direction);
            in_order(&next, &CHAIN, direction);
            clean(&next);
            clean(&routed(&next));
        }
    }
}

#[test]
fn routing_an_aligned_chain_keeps_the_skips_apart() {
    // Positions as drawn by hand, without layout.
    for diagram in [chain(), long()] {
        let next = routed(&diagram);
        clean(&next);
        // Every skip is a bracket above the main line.
        for rel in next
            .relationships
            .iter()
            .filter(|r| r.kind.as_str() == "nn_skip")
        {
            assert!(rel.waypoints.len() == 2, "{rel:?}");
            assert!(rel.waypoints.iter().all(|p| p.y < 175.0), "{rel:?}");
        }
    }
}

#[test]
fn nested_skips_take_outer_lanes() {
    let next = laid(&long(), LayoutDirection::LeftToRight);
    let lane = |id: &str| next.relationship(id).unwrap().waypoints[0].y;
    assert!(lane("r9") < lane("r7"));
    assert!(lane("r9") < lane("r8"));
}

#[test]
fn a_new_skip_is_a_bracket_and_a_pinned_side_wins() {
    let mut diagram = chain();
    let points = route_relationship(&diagram, "r7", None, &LayoutOptions::default()).unwrap();
    assert!(points.iter().all(|p| p.y < 175.0), "{points:?}");
    diagram.relationships[7].source_side = Some(Side::Bottom);
    diagram.relationships[7].target_side = Some(Side::Bottom);
    let points = route_relationship(&diagram, "r7", None, &LayoutOptions::default()).unwrap();
    assert!(points.iter().all(|p| p.y > 225.0), "{points:?}");
}

#[test]
fn a_locked_skip_is_not_moved() {
    let mut diagram = chain();
    let points = vec![Point::new(90.0, 60.0), Point::new(712.0, 60.0)];
    diagram.relationships[7].waypoints = points.clone();
    diagram.relationships[7].locked = true;
    assert_eq!(routed(&diagram).relationships[7].waypoints, points);
}

#[test]
fn a_group_with_two_residual_blocks_lies_on_the_outer_line() {
    let mut diagram = long();
    let mut group = Element::new("g", "nn_group", "Encoder block", 200.0, 100.0, 900.0, 220.0);
    group.props.insert("repeat".to_owned(), "12".to_owned());
    for el in &mut diagram.elements {
        if !matches!(el.id.as_str(), "t" | "o") {
            el.parent = Some("g".to_owned());
        }
    }
    diagram.elements.push(group);
    for direction in BOTH {
        let next = laid(&diagram, direction);
        on_one_line(&next, &CHAIN, direction);
        in_order(&next, &CHAIN, direction);
        clean(&next);
        clean(&routed(&next));
    }
}

#[test]
fn parallel_encoders_are_stacked_around_the_join() {
    let diagram = diagram(
        &[
            ("a", "nn_data"),
            ("a1", "nn_linear"),
            ("a2", "nn_norm"),
            ("b", "nn_data"),
            ("b1", "nn_linear"),
            ("b2", "nn_norm"),
            ("join", "nn_op"),
            ("out", "nn_loss"),
        ],
        &[
            ("nn_flow", "a", "a1"),
            ("nn_flow", "a1", "a2"),
            ("nn_flow", "a2", "join"),
            ("nn_flow", "b", "b1"),
            ("nn_flow", "b1", "b2"),
            ("nn_flow", "b2", "join"),
            ("nn_flow", "join", "out"),
        ],
    );
    for direction in BOTH {
        let next = laid(&diagram, direction);
        on_one_line(&next, &["a", "a1", "a2"], direction);
        on_one_line(&next, &["b", "b1", "b2"], direction);
        on_one_line(&next, &["join", "out"], direction);
        let at = |id| across(&next, id, direction);
        assert!(at("a") < at("join") && at("join") < at("b"));
        assert!((at("a") + at("b") - 2.0 * at("join")).abs() < 1.0);
        clean(&next);
        clean(&routed(&next));
    }
}

#[test]
fn facing_skips_of_a_u_net_stay_straight() {
    // Encoder on the left going down, decoder on the right going up.
    let at = |id: &str, x: f64, y: f64| Element::new(id, "nn_conv", id, x, y, 60.0, 80.0);
    let elements = vec![
        at("e1", 0.0, 0.0),
        at("e2", 100.0, 140.0),
        at("mid", 250.0, 280.0),
        at("d2", 400.0, 140.0),
        at("d1", 500.0, 0.0),
    ];
    let line = |id: &str, kind: &str, from: &str, to: &str| Relationship::new(id, kind, from, to);
    let diagram = Diagram::new(DiagramKind::NeuralArchitecture, "u")
        .with_elements(elements)
        .with_relationships([
            line("f1", "nn_flow", "e1", "e2"),
            line("f2", "nn_flow", "e2", "mid"),
            line("f3", "nn_flow", "mid", "d2"),
            line("f4", "nn_flow", "d2", "d1"),
            line("s1", "nn_skip", "e1", "d1"),
            line("s2", "nn_skip", "e2", "d2"),
        ]);
    let next = routed(&diagram);
    for (id, y) in [("s1", 40.0), ("s2", 180.0)] {
        let points = &next.relationship(id).unwrap().waypoints;
        assert_eq!(points.len(), 1, "{points:?}");
        assert!((points[0].y - y).abs() < 0.5, "{points:?}");
    }
    clean(&next);
}
