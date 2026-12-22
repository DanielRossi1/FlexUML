//! Round trip: every sample diagram is exported to Mermaid and imported back.
//! Element and relationship counts and element names must survive for the
//! Mermaid kinds the importer maps natively.

use flexuml_application::{DiagramImporter, ImportFormat};
use flexuml_domain::DiagramKind;
use flexuml_export::CompositeExporter;
use flexuml_import::MermaidImporter;
use flexuml_samples::all_samples;

#[test]
fn samples_survive_mermaid_round_trip() {
    let exporter = CompositeExporter::new();
    for sample in all_samples() {
        let source = exporter.export_mermaid(&sample);
        let report = MermaidImporter::new()
            .import(&source, ImportFormat::Mermaid, &sample.title)
            .expect("import must not fail");
        // Timing lanes export as subgraphs and their states as nodes, so the
        // states come back by name. The time axis has no Mermaid form.
        if sample.kind == DiagramKind::Timing {
            let diagram = &report
                .diagrams
                .first()
                .expect("the timing lanes import as one diagram")
                .diagram;
            let names: Vec<&str> = diagram.elements.iter().map(|e| e.name.as_str()).collect();
            for lane in sample
                .elements
                .iter()
                .filter(|e| e.kind.as_str() == "timing_lifeline")
            {
                assert!(
                    names.contains(&lane.name.as_str()),
                    "lane `{}` is lost",
                    lane.name
                );
            }
            for state in sample
                .elements
                .iter()
                .filter(|e| e.kind.as_str() == "timing_state")
            {
                assert!(
                    names.contains(&state.name.as_str()),
                    "state `{}` is lost",
                    state.name
                );
            }
            continue;
        }
        let diagram = &report
            .diagrams
            .first()
            .expect("one diagram per sample")
            .diagram;
        match sample.kind {
            // Notes, members and names are kept one to one.
            DiagramKind::Class
            | DiagramKind::Object
            | DiagramKind::C4Context
            | DiagramKind::C4Container
            | DiagramKind::C4Component
            | DiagramKind::C4Code => {
                assert_eq!(
                    diagram.elements.len(),
                    sample.elements.len(),
                    "{:?} elements",
                    sample.kind
                );
            }
            // Activation bars and region names have no Mermaid form (see docs/mermaid-import.md).
            DiagramKind::Sequence | DiagramKind::StateMachine => {
                let expected = sample
                    .elements
                    .iter()
                    .filter(|e| !matches!(e.kind.as_str(), "activation" | "state_region"))
                    .count();
                assert_eq!(
                    diagram.elements.len(),
                    expected,
                    "{:?} elements",
                    sample.kind
                );
            }
            _ => {}
        }
        if sample.kind != DiagramKind::Profile {
            assert_eq!(
                diagram.relationships.len(),
                sample.relationships.len(),
                "{:?} relationships",
                sample.kind
            );
        }
    }
}

#[test]
fn imported_samples_have_no_node_overlaps_after_layout() {
    use flexuml_domain::{
        auto_layout, check_layout, LayoutDirection, LayoutIssueKind, LayoutOptions,
    };

    let exporter = CompositeExporter::new();
    let options = LayoutOptions::default();
    for sample in all_samples() {
        let source = exporter.export_mermaid(&sample);
        let report = MermaidImporter::new()
            .import(&source, ImportFormat::Mermaid, &sample.title)
            .expect("import must not fail");
        for imported in report.diagrams {
            let laid = auto_layout(&imported.diagram, &options, LayoutDirection::TopToBottom);
            let overlaps: Vec<_> = check_layout(&laid, &options)
                .into_iter()
                .filter(|issue| issue.kind == LayoutIssueKind::NodeOverlap)
                .collect();
            assert!(
                overlaps.is_empty(),
                "{:?} overlaps after layout: {overlaps:?}",
                sample.kind
            );
        }
    }
}

#[test]
fn c4_container_technology_survives_mermaid_round_trip() {
    use flexuml_domain::{Diagram, Element, Relationship};

    let diagram = Diagram::new(DiagramKind::C4Container, "Shop")
        .with_elements([
            Element::with_catalog_size("Web", "c4_container", "Web Application", 0.0, 0.0)
                .with_prop("technology", "React")
                .with_attributes(["Single page app"]),
            Element::with_catalog_size("Db", "c4_database", "Orders Database", 0.0, 0.0)
                .with_prop("technology", "PostgreSQL"),
        ])
        .with_relationships([Relationship::new("r1", "c4_uses", "Web", "Db")
            .with_label("Reads")
            .with_prop("technology", "SQL/TCP")]);

    let source = CompositeExporter::new().export_mermaid(&diagram);
    let report = MermaidImporter::new()
        .import(&source, ImportFormat::Mermaid, "Shop")
        .expect("import must not fail");
    let imported = &report.diagrams.first().expect("one diagram").diagram;

    let web = imported
        .elements
        .iter()
        .find(|e| e.name == "Web Application")
        .expect("web element");
    assert_eq!(
        web.props.get("technology").map(String::as_str),
        Some("React")
    );
    assert_eq!(
        web.props.get("description").map(String::as_str),
        Some("Single page app")
    );
    let db = imported
        .elements
        .iter()
        .find(|e| e.name == "Orders Database")
        .expect("database element");
    assert_eq!(
        db.props.get("technology").map(String::as_str),
        Some("PostgreSQL")
    );
    let rel = imported.relationships.first().expect("one relationship");
    assert_eq!(
        rel.props.get("technology").map(String::as_str),
        Some("SQL/TCP")
    );
}
