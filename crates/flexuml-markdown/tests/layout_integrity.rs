//! Auto layout changes geometry only: on every stored example and layout
//! benchmark, in both directions, the model (elements, relationships, kinds,
//! endpoints, parents, labels, members, order) comes out as it went in, the
//! geometry is finite, and children stay inside their parents.

use std::path::PathBuf;

use flexuml_domain::{auto_layout, Diagram, LayoutDirection, LayoutOptions};
use flexuml_markdown::FlexMarkdownCodec;

fn documents() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    for dir in [
        "examples",
        "crates/flexuml-domain/tests/fixtures/benchmarks",
    ] {
        for entry in std::fs::read_dir(root.join(dir)).expect("directory is readable") {
            let path = entry.expect("entry is readable").path();
            if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The diagram without anything auto layout may change.
fn model_of(diagram: &Diagram) -> Diagram {
    let mut out = diagram.clone();
    for element in &mut out.elements {
        element.x = 0.0;
        element.y = 0.0;
        element.width = 0.0;
        element.height = 0.0;
    }
    for rel in &mut out.relationships {
        rel.waypoints.clear();
    }
    out
}

#[test]
fn auto_layout_changes_geometry_only() {
    let documents = documents();
    assert!(documents.len() > 20, "the examples are found");
    for path in documents {
        let name = path.display().to_string();
        let markdown = std::fs::read_to_string(&path).expect("document is readable");
        let diagram = FlexMarkdownCodec::new()
            .decode_diagram(&markdown)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let options = LayoutOptions::for_diagram(&diagram);
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
            let laid = auto_layout(&diagram, &options, direction);
            assert_eq!(
                model_of(&laid),
                model_of(&diagram),
                "{name} {direction:?}: the model changed"
            );
            for e in &laid.elements {
                assert!(
                    [e.x, e.y, e.width, e.height].iter().all(|v| v.is_finite())
                        && e.width >= 0.0
                        && e.height >= 0.0,
                    "{name} {direction:?}: bad geometry of `{}`",
                    e.id
                );
                // Ports sit on the border of their owner.
                if e.kind.as_str() == "port" {
                    continue;
                }
                let Some(parent) = e.parent.as_deref().and_then(|id| laid.element(id)) else {
                    continue;
                };
                assert!(
                    e.x >= parent.x - 0.5
                        && e.y >= parent.y - 0.5
                        && e.x + e.width <= parent.x + parent.width + 0.5
                        && e.y + e.height <= parent.y + parent.height + 0.5,
                    "{name} {direction:?}: `{}` leaves its parent `{}`",
                    e.id,
                    parent.id
                );
            }
            assert!(
                laid.relationships
                    .iter()
                    .flat_map(|r| &r.waypoints)
                    .all(|p| p.x.is_finite() && p.y.is_finite()),
                "{name} {direction:?}: non-finite waypoint"
            );
        }
    }
}
