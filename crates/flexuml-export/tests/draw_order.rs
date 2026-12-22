//! SVG draw order: containers under relationships, leaf elements above them.

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;

#[test]
fn routes_inside_a_container_are_drawn_over_its_fill() {
    let diagram = Diagram::new(DiagramKind::Component, "Order")
        .with_elements([
            Element::new("outer", "package", "outer", 0.0, 0.0, 600.0, 300.0),
            Element::new("a", "component", "First", 40.0, 100.0, 200.0, 100.0).with_parent("outer"),
            Element::new("b", "component", "Second", 360.0, 100.0, 200.0, 100.0)
                .with_parent("outer"),
        ])
        .with_relationships([Relationship::new("r", "dependency", "a", "b")]);
    let svg = CompositeExporter::new().export_svg(&diagram);
    let at = |needle: &str| {
        svg.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is not drawn"))
    };
    let container = at(">outer</text>");
    let route = at("<path d=\"M 240");
    let leaf = at(">First</text>");
    assert!(container < route, "container fill is drawn over the route");
    assert!(route < leaf, "route is drawn over a leaf element");
}

#[test]
fn routes_are_drawn_over_every_level_of_nested_containers() {
    let package =
        |id: &str, inset: f64| Element::new(id, "package", id, inset, inset, 900.0, 600.0);
    let diagram = Diagram::new(DiagramKind::Component, "Nested")
        .with_elements([
            Element::new("a", "component", "First", 120.0, 200.0, 200.0, 100.0)
                .with_parent("third"),
            Element::new("b", "component", "Second", 520.0, 200.0, 200.0, 100.0)
                .with_parent("third"),
            // Listed inside out, so document order cannot make this pass.
            package("third", 80.0).with_parent("second"),
            package("second", 40.0).with_parent("first"),
            package("first", 0.0),
        ])
        .with_relationships([Relationship::new("r", "dependency", "a", "b")]);
    let svg = CompositeExporter::new().export_svg(&diagram);
    let at = |needle: &str| {
        svg.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is not drawn"))
    };
    let (first, second, third) = (
        at(">first</text>"),
        at(">second</text>"),
        at(">third</text>"),
    );
    let route = at("<path d=\"M 320");
    assert!(
        first < second && second < third,
        "outer containers go first"
    );
    assert!(third < route, "a container is drawn over the route");
    assert!(route < at(">First</text>"), "route is drawn over a leaf");
}

/// The canvas paints in the same order (`renderCanvas` in `ui/js/main.js`).
#[test]
fn canvas_draws_containers_under_the_edges() {
    let main = include_str!("../../flexuml-desktop/ui/js/main.js");
    let at = |layer: &str| {
        main.find(&format!("<g class=\"{layer}\">"))
            .unwrap_or_else(|| panic!("`{layer}` is not drawn"))
    };
    let edges = at("layer-edges");
    for under in [
        "layer-back",
        "layer-containers",
        "layer-back-inner",
        "layer-bars",
    ] {
        assert!(at(under) < edges, "{under} must be under the edges");
    }
    assert!(edges < at("layer-nodes"), "leaf elements go over the edges");
}
