//! Export of every AI architecture element and relationship kind.

use flexuml_application::{DiagramExporter, ExportFormat};
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;

const SHAPES: [(&str, &str); 7] = [
    ("ai_agent", "agent"),
    ("ai_model", "model"),
    ("ai_tool", "tool"),
    ("ai_knowledge_store", "knowledge store"),
    ("ai_data_source", "data source"),
    ("ai_memory", "memory"),
    ("ai_guardrail", "guardrail"),
];

fn every_kind() -> Diagram {
    let mut elements: Vec<Element> = SHAPES
        .iter()
        .enumerate()
        .map(|(i, (kind, _))| {
            Element::with_catalog_size(*kind, *kind, *kind, i as f64 * 300.0, 0.0)
        })
        .collect();
    elements.push(Element::with_catalog_size(
        "who", "actor", "User", 0.0, 300.0,
    ));
    elements.push(
        Element::with_catalog_size("app", "component", "App", 300.0, 300.0)
            .with_stereotype("application"),
    );
    Diagram::new(DiagramKind::AiArchitecture, "All")
        .with_elements(elements)
        .with_relationships([
            Relationship::new("r1", "ai_invokes", "ai_agent", "ai_model")
                .with_prop("protocol", "mcp"),
            Relationship::new("r2", "ai_retrieves", "ai_agent", "ai_knowledge_store"),
            Relationship::new("r3", "ai_delegates", "ai_tool", "ai_agent"),
            Relationship::new("r4", "data_flow", "ai_data_source", "ai_knowledge_store"),
            Relationship::new("r5", "ai_guards", "ai_guardrail", "ai_model"),
        ])
}

fn export(diagram: &Diagram, format: ExportFormat) -> String {
    CompositeExporter::new()
        .export(diagram, format)
        .expect("export")
}

#[test]
fn svg_draws_each_shape_with_its_keyword_and_each_line_style() {
    let svg = CompositeExporter::new().export_svg(&every_kind());
    for (_, keyword) in SHAPES {
        assert!(svg.contains(&format!("«{keyword}»")), "{keyword}");
    }
    for text in [
        "«application»",
        "«retrieve»",
        "«delegate»",
        "«guard»",
        "mcp",
    ] {
        assert!(svg.contains(text), "{text}");
    }
    assert!(
        svg.contains("stroke-dasharray=\"2 4\""),
        "guards are dotted"
    );
    assert!(svg.contains("stroke-dasharray=\"7 5\""));
}

#[test]
fn text_exporters_keep_kinds_and_relationships_apart() {
    let diagram = every_kind();
    let mermaid = export(&diagram, ExportFormat::Mermaid);
    let plantuml = export(&diagram, ExportFormat::PlantUml);
    for (_, keyword) in SHAPES {
        assert!(mermaid.contains(&format!("«{keyword}»")), "{mermaid}");
        assert!(plantuml.contains(&format!("<<{keyword}>>")), "{plantuml}");
    }
    for text in ["«retrieve»", "«delegate»", "«guard»", "mcp"] {
        assert!(mermaid.contains(text), "{mermaid}");
        assert!(plantuml.contains(text), "{plantuml}");
    }
}

#[test]
fn an_agent_holding_parts_wraps_them() {
    let diagram = Diagram::new(DiagramKind::AiArchitecture, "Nested").with_elements([
        Element::new("a", "ai_agent", "Planner", 0.0, 0.0, 400.0, 250.0),
        Element::new("t", "ai_tool", "Search", 40.0, 90.0, 200.0, 90.0).with_parent("a"),
    ]);
    assert!(export(&diagram, ExportFormat::Mermaid).contains("subgraph"));
    assert!(export(&diagram, ExportFormat::PlantUml).contains("<<agent>> {"));
}
