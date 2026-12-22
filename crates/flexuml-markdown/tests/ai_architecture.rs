//! Markdown round trip of the AI architecture kinds and their properties.

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_markdown::FlexMarkdownCodec;

#[test]
fn ai_architecture_survives_a_round_trip() {
    let diagram = Diagram::new(DiagramKind::AiArchitecture, "Assistant")
        .with_elements([
            Element::with_catalog_size("a", "ai_agent", "Planner", 0.0, 0.0),
            Element::with_catalog_size("m", "ai_model", "Chat", 300.0, 0.0)
                .with_prop("provider", "vendor")
                .with_prop("model", "large"),
        ])
        .with_relationships([
            Relationship::new("r", "ai_invokes", "a", "m").with_prop("protocol", "http")
        ]);
    let codec = FlexMarkdownCodec::new();
    let markdown = codec.encode_diagram(&diagram).expect("encode");
    assert!(markdown.contains("type: ai-architecture"));
    let back = codec.decode_diagram(&markdown).expect("decode");
    assert_eq!(back.kind, diagram.kind);
    assert_eq!(back.elements, diagram.elements);
    assert_eq!(back.relationships, diagram.relationships);
}
