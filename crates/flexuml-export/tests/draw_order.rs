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
