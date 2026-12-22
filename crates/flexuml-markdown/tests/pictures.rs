use std::sync::Arc;

use flexuml_domain::{Diagram, DiagramKind, Element};
use flexuml_markdown::FlexMarkdownCodec;

/// A 1x1 PNG.
const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

fn diagram() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Class, "Pictures");
    let mut element = Element::with_catalog_size("a", "image", "", 0.0, 0.0);
    element.props.insert("image".to_owned(), "p".to_owned());
    diagram.elements.push(element);
    diagram
}

#[test]
fn pictures_are_the_last_key_and_round_trip() {
    let codec = FlexMarkdownCodec::new();
    let mut diagram = diagram();
    diagram.images = Arc::new(
        [("p", PNG), ("unused", PNG)]
            .map(|(id, uri)| (id.to_owned(), uri.to_owned()))
            .into(),
    );
    let markdown = codec.encode_diagram(&diagram).unwrap();
    let images = markdown.find("\nimages:\n  p: data:image/png").unwrap();
    assert!(images > markdown.find("\nrelationships:").unwrap());
    assert!(!markdown.contains("unused"), "{markdown}");
    let read = codec.decode_diagram(&markdown).unwrap();
    assert_eq!(read.images.len(), 1);
    assert_eq!(read.images["p"], PNG);
    assert_eq!(codec.encode_diagram(&read).unwrap(), markdown);
}

#[test]
fn a_document_without_pictures_has_no_images_key() {
    let markdown = FlexMarkdownCodec::new().encode_diagram(&diagram()).unwrap();
    assert!(!markdown.contains("images:"), "{markdown}");
}

#[test]
fn a_path_or_url_is_only_text_and_fails_validation() {
    let codec = FlexMarkdownCodec::new();
    let markdown = codec.encode_diagram(&diagram()).unwrap();
    for hostile in ["/etc/passwd", "https://example.org/a.png"] {
        let text = markdown.replace(
            "relationships: []",
            &format!("relationships: []\nimages:\n  p: {hostile}"),
        );
        let read = codec.decode_diagram(&text).unwrap();
        assert_eq!(read.images["p"], hostile);
        assert!(read.validate().is_err());
    }
}
