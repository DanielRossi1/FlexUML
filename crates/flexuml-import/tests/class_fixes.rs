//! Second review of the Mermaid class importer: packages, package classes and
//! entity codes that are decoded once.

use flexuml_application::{DiagramImporter, ImportFormat};
use flexuml_domain::{Diagram, ElementKind};
use flexuml_import::MermaidImporter;

fn import(source: &str) -> Diagram {
    let report = MermaidImporter::new()
        .import(source, ImportFormat::Mermaid, "t")
        .expect("the source must import");
    report
        .diagrams
        .into_iter()
        .next()
        .expect("one diagram")
        .diagram
}

#[test]
fn a_namespace_declared_twice_is_one_package() {
    let diagram = import(
        "classDiagram\n    namespace Shop {\n        class Cart\n    }\n    namespace Shop {\n        class Order\n    }\n",
    );
    let packages: Vec<_> = diagram
        .elements
        .iter()
        .filter(|element| element.kind.as_str() == "package")
        .collect();
    assert_eq!(packages.len(), 1, "two packages were made: {packages:?}");
    assert_eq!(packages[0].name, "Shop");
    let members: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|element| element.parent.as_deref() == Some(packages[0].id.as_str()))
        .map(|element| element.name.as_str())
        .collect();
    assert_eq!(members, ["Cart", "Order"]);
}

#[test]
fn a_package_class_is_a_package_element() {
    let diagram = import("classDiagram\n    class Billing {\n        <<package>>\n    }\n");
    let billing = diagram
        .elements
        .iter()
        .find(|element| element.name == "Billing")
        .expect("the package is kept");
    assert_eq!(billing.kind, ElementKind::from("package"));
}

#[test]
fn entity_codes_in_a_class_label_are_decoded_once() {
    // `#35;` is `#`, so `#35;lt#59;` is the text `#lt;`, not `<`.
    let diagram = import("classDiagram\n    class A[\"#35;lt#59;\"]\n    class B[\"a#lt;b\"]\n");
    let names: Vec<&str> = diagram.elements.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"#lt;"), "{names:?}");
    assert!(names.contains(&"a<b"), "{names:?}");
}
