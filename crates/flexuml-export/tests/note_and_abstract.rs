//! SVG rendering of multi-line notes and of abstract classifiers.

use flexuml_domain::text::note_size;
use flexuml_domain::{Diagram, DiagramKind, Element};
use flexuml_export::CompositeExporter;

const BODY: &str = "Retries use exponential backoff and stop after five attempts.\nFailed messages stay in the dead letter queue for seven days.";

fn svg_of(diagram: &Diagram) -> String {
    CompositeExporter::new().export_svg(diagram)
}

/// The `<text ...>` element whose content is exactly `content`.
fn text_element<'a>(svg: &'a str, content: &str) -> &'a str {
    let end = svg
        .find(&format!(">{content}</text>"))
        .unwrap_or_else(|| panic!("`{content}` is not drawn"));
    let start = svg[..end].rfind("<text").expect("text element start");
    &svg[start..end]
}

#[test]
fn note_text_is_drawn_wrapped_on_several_lines_without_ellipsis() {
    let (w, h) = note_size(BODY);
    let diagram = Diagram::new(DiagramKind::Class, "Notes").with_elements([Element::new(
        "n",
        "note",
        "retry-note",
        20.0,
        20.0,
        w,
        h,
    )
    .with_text(BODY)]);
    let svg = svg_of(&diagram);
    assert!(svg.contains("Retries use exponential"), "{svg}");
    assert!(svg.contains("Failed messages stay in the dead letter"));
    assert!(svg.contains("queue for seven days."));
    assert!(!svg.contains('…'), "the note body must not be truncated");
    assert!(
        !svg.contains(">retry-note<"),
        "the name is only the identifier"
    );
    let note_lines = svg.matches("font-weight=\"500\"").count();
    assert!(note_lines >= 4, "{note_lines} lines");
}

#[test]
fn note_without_text_still_shows_its_name() {
    let diagram = Diagram::new(DiagramKind::Class, "Notes").with_elements([Element::new(
        "n",
        "note",
        "Cache is optional",
        20.0,
        20.0,
        200.0,
        100.0,
    )]);
    assert!(svg_of(&diagram).contains("Cache is optional"));
}

#[test]
fn abstract_flag_renders_the_name_in_italic() {
    let diagram = Diagram::new(DiagramKind::Class, "Shapes").with_elements([
        Element::with_catalog_size("a", "class", "Shape", 20.0, 20.0).with_abstract(true),
        Element::with_catalog_size("b", "class", "Circle", 320.0, 20.0),
    ]);
    let svg = svg_of(&diagram);
    assert!(text_element(&svg, "Shape").contains("font-style=\"italic\""));
    assert!(!text_element(&svg, "Circle").contains("font-style=\"italic\""));
}

#[test]
fn legacy_abstract_spellings_still_render_in_italic() {
    let diagram = Diagram::new(DiagramKind::Class, "Shapes").with_elements([
        Element::with_catalog_size("a", "class", "ByProp", 20.0, 20.0)
            .with_prop("abstract", "true"),
        Element::with_catalog_size("b", "abstract_class", "ByKind", 320.0, 20.0),
    ]);
    let svg = svg_of(&diagram);
    assert!(text_element(&svg, "ByProp").contains("font-style=\"italic\""));
    assert!(text_element(&svg, "ByKind").contains("font-style=\"italic\""));
}
