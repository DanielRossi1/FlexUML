//! SVG rendering of the attribute lines of a package.

use flexuml_domain::{Diagram, DiagramKind, Element};
use flexuml_export::CompositeExporter;

fn svg_of(diagram: &Diagram) -> String {
    CompositeExporter::new().export_svg(diagram)
}

/// Value of the `y` attribute of the `<text>` whose content is `content`.
fn text_y(svg: &str, content: &str) -> f64 {
    let end = svg
        .find(&format!(">{content}</text>"))
        .unwrap_or_else(|| panic!("`{content}` is not drawn"));
    let start = svg[..end].rfind("<text").expect("text element start");
    let tag = &svg[start..end];
    let y = tag.split("y=\"").nth(1).expect("y attribute");
    y.split('"').next().unwrap().parse().unwrap()
}

#[test]
fn package_attributes_are_drawn_under_the_name() {
    let diagram = Diagram::new(DiagramKind::Package, "Packages").with_elements([Element::new(
        "p", "package", "billing", 20.0, 20.0, 220.0, 120.0,
    )
    .with_attributes(["owner: payments", "layer: domain"])]);
    let svg = svg_of(&diagram);
    let (name, first, second) = (
        text_y(&svg, "billing"),
        text_y(&svg, "owner: payments"),
        text_y(&svg, "layer: domain"),
    );
    assert!(name < first && first < second, "{name} {first} {second}");
}
