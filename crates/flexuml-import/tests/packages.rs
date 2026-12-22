//! A class diagram with packages: Markdown round trip and every export.

use flexuml_application::{DiagramExporter, DiagramImporter, ExportFormat, ImportFormat};
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;
use flexuml_import::MermaidImporter;
use flexuml_markdown::FlexMarkdownCodec;

fn packaged() -> Diagram {
    let node =
        |id: &str, kind: &str, name: &str| Element::with_catalog_size(id, kind, name, 0.0, 0.0);
    Diagram::new(DiagramKind::Class, "Shop")
        .with_elements([
            node("kernel", "package", "kernel"),
            node("orders", "package", "orders"),
            node("domain", "package", "domain").with_parent("orders"),
            node("entity", "interface", "Entity").with_parent("kernel"),
            node("order", "class", "Order").with_parent("domain"),
            node("line", "class", "OrderLine").with_parent("domain"),
            node("status", "enum", "Status")
                .with_attributes(["OPEN", "PAID"])
                .with_parent("orders"),
        ])
        .with_relationships([
            Relationship::new("r1", "realization", "order", "entity"),
            Relationship::new("r2", "composition", "order", "line"),
            Relationship::new("r3", "import", "orders", "kernel"),
        ])
}

#[test]
fn packages_round_trip_through_markdown_and_export_everywhere() {
    let diagram = packaged();
    assert!(diagram.validate().is_ok(), "{:?}", diagram.validate());
    let codec = FlexMarkdownCodec::new();
    let back = codec
        .decode_diagram(&codec.encode_diagram(&diagram).unwrap())
        .unwrap();
    assert_eq!(back.elements, diagram.elements);
    assert_eq!(back.relationships, diagram.relationships);

    let exporter = CompositeExporter::new();
    let plantuml = exporter.export(&diagram, ExportFormat::PlantUml).unwrap();
    for text in [
        "package \"kernel\" as kernel {",
        "package \"domain\"",
        "interface \"Entity\"",
        "enum \"Status\"",
        "«import»",
    ] {
        assert!(plantuml.contains(text), "{text}: {plantuml}");
    }
    let mermaid = exporter.export(&diagram, ExportFormat::Mermaid).unwrap();
    for text in ["namespace orders_domain {", "<<package>>", "«import»"] {
        assert!(mermaid.contains(text), "{text}: {mermaid}");
    }
    let svg = exporter.export_svg(&diagram);
    assert!(svg.contains(">kernel</text>") && svg.contains(">Order</text>"));

    let report = MermaidImporter::new()
        .import(&mermaid, ImportFormat::Mermaid, "Shop")
        .unwrap();
    let imported = &report.diagrams[0].diagram;
    assert!(imported.validate().is_ok(), "{:?}", imported.validate());
    let parent_of = |name: &str| {
        let element = imported.elements.iter().find(|e| e.name == name).unwrap();
        element
            .parent
            .as_deref()
            .and_then(|id| imported.element(id))
            .map(|p| p.name.clone())
    };
    assert_eq!(parent_of("Order").as_deref(), Some("orders_domain"));
    assert_eq!(parent_of("Entity").as_deref(), Some("kernel"));
    assert_eq!(imported.relationships.len(), 3);
}

#[test]
fn classes_beside_components_allow_mixing_in_plantuml() {
    let diagram = flexuml_samples::sample_diagram(DiagramKind::C4Code);
    let bytes = CompositeExporter::new()
        .export(&diagram, ExportFormat::PlantUml)
        .unwrap();
    let text = String::from_utf8_lossy(bytes.as_ref());
    assert!(text.contains("\nallowmixing\n"), "{text}");
}

#[test]
fn class_members_come_back_from_mermaid_as_they_were() {
    let members = [
        "+ placeOrder(): List<Order>",
        "- index(key: String): Map<String, List<Order>>",
        "~ reset()",
    ];
    let mut diagram = Diagram::new(DiagramKind::Class, "T");
    let mut class = Element::new("a", "class", "A", 0.0, 0.0, 200.0, 120.0);
    class.methods = members.iter().map(|m| m.to_string()).collect();
    class.attributes = vec!["- lines: List<Line>".to_owned()];
    diagram.push_element(class);
    let source = CompositeExporter::new().export_mermaid(&diagram);
    let report = MermaidImporter::new()
        .import(&source, ImportFormat::Mermaid, "T")
        .expect("import");
    let back = &report.diagrams[0].diagram.elements[0];
    let plain = |text: &str| text.replace(' ', "");
    let methods: Vec<String> = back.methods.iter().map(|m| plain(m)).collect();
    let expected: Vec<String> = members.iter().map(|m| plain(m)).collect();
    assert_eq!(methods, expected);
    assert_eq!(plain(&back.attributes[0]), "-lines:List<Line>");
}
