//! Every leg that layout, routing and settling draw is horizontal or vertical,
//! ends included. Locked routes and waypoints typed by the user are left out.
//!
//! The models are the example documents, the benchmark fixtures and a few
//! generated ones. The domain has no dependencies, so the documents are read
//! by the small reader below, which knows just what layout needs.

#[path = "fixtures/benchmarks.rs"]
mod benchmarks;

use flexuml_domain::{
    auto_layout, relationship_points, reroute_attached, reroute_relationships, Diagram,
    DiagramKind, Element, LayoutDirection, LayoutOptions, Point, Relationship,
};

/// Reads the `flexuml` block of a document: elements and relationships
/// without their waypoints.
fn read(text: &str) -> Diagram {
    let kind = text
        .lines()
        .find_map(|line| line.strip_prefix("type: "))
        .and_then(|id| DiagramKind::from_id(id.trim()))
        .expect("diagram type");
    let mut diagram = Diagram::new(kind, "model");
    let mut relationships = false;
    let (mut list, mut waypoints) = (String::new(), false);
    let body = text
        .lines()
        .skip_while(|line| *line != "```flexuml")
        .skip(1)
        .take_while(|line| *line != "```");
    for line in body {
        let unquoted = |v: &str| v.trim().trim_matches(['\'', '"']).to_owned();
        if line == "relationships:" {
            relationships = true;
        } else if let Some(id) = line.strip_prefix("- id: ") {
            (list, waypoints) = (String::new(), false);
            if relationships {
                diagram
                    .relationships
                    .push(Relationship::new(unquoted(id), "association", "", ""));
            } else {
                let element = Element::new(unquoted(id), "class", "", 0.0, 0.0, 160.0, 80.0);
                diagram.elements.push(element);
            }
        } else if let Some(item) = line.strip_prefix("  - ") {
            if let Some(element) = diagram.elements.last_mut().filter(|_| !relationships) {
                match list.as_str() {
                    "attributes" => element.attributes.push(unquoted(item)),
                    "methods" => element.methods.push(unquoted(item)),
                    _ => {}
                }
            }
        } else if let Some(pair) = line.strip_prefix("    ") {
            if let (false, "props", Some((key, value))) =
                (waypoints, list.as_str(), pair.split_once(": "))
            {
                let element = diagram.elements.last_mut().expect("element");
                element.props.insert(key.to_owned(), unquoted(value));
            }
        } else if let Some(pair) = line.strip_prefix("  ") {
            let (key, value) = pair.split_once(':').unwrap_or((pair, ""));
            let value = unquoted(value);
            list = key.to_owned();
            waypoints = key == "waypoints";
            let number = || value.parse::<f64>().expect("number");
            if relationships {
                let rel = diagram.relationships.last_mut().expect("relationship");
                match key {
                    "kind" => rel.kind = value.as_str().into(),
                    "from" => rel.from = value,
                    "to" => rel.to = value,
                    "label" => rel.label = Some(value),
                    "source_multiplicity" => rel.source_multiplicity = Some(value),
                    "target_multiplicity" => rel.target_multiplicity = Some(value),
                    _ => {}
                }
            } else if let Some(element) = diagram.elements.last_mut() {
                match key {
                    "kind" => element.kind = value.as_str().into(),
                    "name" => element.name = value,
                    "parent" => element.parent = Some(value),
                    "stereotype" => element.stereotype = Some(value),
                    "x" => element.x = number(),
                    "y" => element.y = number(),
                    "width" => element.width = number(),
                    "height" => element.height = number(),
                    _ => {}
                }
            }
        }
    }
    assert!(!diagram.elements.is_empty());
    diagram
}

fn documents() -> Vec<(String, Diagram)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths: Vec<_> = [
        root.join("../../examples"),
        root.join("tests/fixtures/benchmarks"),
    ]
    .iter()
    .flat_map(|dir| std::fs::read_dir(dir).expect("models"))
    .map(|entry| entry.expect("entry").path())
    .filter(|path| {
        // The other fixtures are the documents of `benchmarks::all`, which
        // is read below. The flat and mid commerce models add only time.
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.ends_with(".md") && (name.starts_with("sample-") || name == "commerce-pack.md")
    })
    .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let name = path.file_name().expect("name").to_string_lossy();
            let text = std::fs::read_to_string(path).expect("readable");
            (name.into_owned(), read(&text))
        })
        .filter(|(_, d)| !matches!(d.kind, DiagramKind::Sequence | DiagramKind::Timing))
        .collect()
}

/// Boxes of many sizes and shapes with `edges` links picked by a fixed
/// sequence, some of them inside packages.
fn generated(nodes: usize, edges: usize, packages: usize) -> Diagram {
    let kinds = [
        "class",
        "interface",
        "component",
        "provided_interface",
        "class",
        "artifact",
    ];
    let mut state = 0x2545_f491_u64;
    let mut next = move |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as usize % n
    };
    let mut diagram = Diagram::new(DiagramKind::Component, "generated");
    for p in 0..packages {
        let package = Element::with_catalog_size(format!("p{p}"), "package", "p", 0.0, 0.0);
        diagram.elements.push(package);
    }
    for i in 0..nodes {
        let kind = kinds[next(kinds.len())];
        let (x, y) = ((i % 6) as f64 * 320.0, (i / 6) as f64 * 240.0);
        let mut element = Element::with_catalog_size(format!("n{i}"), kind, "node", x, y);
        if kind == "class" {
            element.attributes = vec!["- field: Type".to_owned(); next(6)];
        }
        if packages > 0 {
            element.parent = Some(format!("p{}", next(packages)));
        }
        diagram.elements.push(element);
    }
    for i in 0..edges {
        let (a, b) = (next(nodes), next(nodes));
        let mut rel = Relationship::new(
            format!("r{i}"),
            "dependency",
            format!("n{a}"),
            format!("n{b}"),
        );
        if next(3) == 0 {
            rel.label = Some("uses".to_owned());
            rel.target_multiplicity = Some("0..*".to_owned());
        }
        diagram.relationships.push(rel);
    }
    diagram
}

fn models() -> Vec<(String, Diagram)> {
    let mut all = documents();
    all.extend(
        benchmarks::all()
            .into_iter()
            .map(|f| (f.name.to_owned(), f.diagram)),
    );
    for (name, nodes, edges, packages) in [
        ("sparse", 24, 30, 0),
        ("dense", 20, 90, 0),
        ("nested", 30, 45, 4),
        ("large", 60, 90, 5),
    ] {
        all.push((name.to_owned(), generated(nodes, edges, packages)));
    }
    all
}

/// The first leg that is neither horizontal nor vertical.
fn diagonal(diagram: &Diagram) -> Option<String> {
    diagram
        .relationships
        .iter()
        .filter(|rel| !rel.locked)
        .find_map(|rel| {
            let points = relationship_points(diagram, rel);
            let slanted = points
                .windows(2)
                .any(|w| (w[0].x - w[1].x).abs() > 0.05 && (w[0].y - w[1].y).abs() > 0.05);
            slanted.then(|| format!("{}: {points:?}", rel.id))
        })
}

fn assert_square(name: &str, step: &str, diagram: &Diagram) {
    if let Some(found) = diagonal(diagram) {
        panic!("{name}, after {step}: {found}");
    }
}

#[test]
fn layout_and_route_draw_no_diagonal_leg() {
    let options = LayoutOptions::default();
    for (name, model) in models() {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
            let mut laid = auto_layout(&model, &options, direction);
            assert_square(&name, &format!("{direction:?} layout"), &laid);
            let ids: Vec<String> = laid.relationships.iter().map(|r| r.id.clone()).collect();
            reroute_relationships(&mut laid, &ids, &options);
            assert_square(&name, &format!("{direction:?} route"), &laid);
        }
    }
}

/// Two boxes that keep only a small part of their height (or width) in common.
#[test]
fn settling_after_a_move_stays_orthogonal() {
    let options = LayoutOptions::default();
    for kind in ["class", "use_case", "actor", "provided_interface", "port"] {
        for shared in [28.0, 12.0, 3.0, 0.0, -20.0] {
            for vertical in [false, true] {
                let mut diagram = Diagram::new(DiagramKind::Class, "moved");
                diagram.elements = vec![
                    Element::new("a", "class", "a", 0.0, 0.0, 220.0, 140.0),
                    Element::new("b", kind, "b", 440.0, 0.0, 220.0, 140.0),
                ];
                diagram.relationships = vec![Relationship::new("r", "association", "a", "b")];
                reroute_relationships(&mut diagram, &["r".to_owned()], &options);
                let moved = &mut diagram.elements[1];
                if vertical {
                    (moved.x, moved.y) = (220.0 - shared, 400.0);
                } else {
                    moved.y = 140.0 - shared;
                }
                // The old midpoint is stale, as after a drag in the editor.
                diagram.relationships[0].waypoints = vec![Point::new(330.0, 70.0)];
                reroute_attached(&mut diagram, &["b".to_owned()], &options);
                assert_square(
                    kind,
                    &format!("moving, {shared} shared, {vertical}"),
                    &diagram,
                );
            }
        }
    }
}
