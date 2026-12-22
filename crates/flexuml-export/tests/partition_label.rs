//! SVG rendering of activity partitions: the title must be drawn and readable.

use flexuml_domain::{Diagram, DiagramKind, Element};
use flexuml_export::CompositeExporter;

fn svg_with_partition(orientation: Option<&str>) -> String {
    let mut partition = Element::new(
        "p",
        "partition",
        "Order management",
        20.0,
        20.0,
        260.0,
        200.0,
    )
    .with_color("#4f46e5");
    if let Some(value) = orientation {
        partition = partition.with_prop("orientation", value);
    }
    let diagram = Diagram::new(DiagramKind::Activity, "Partitions").with_elements([partition]);
    CompositeExporter::new().export_svg(&diagram)
}

/// The shape drawn immediately before the text element whose content is `content`,
/// together with the text element itself.
fn shape_before_text(svg: &str, content: &str) -> (String, String) {
    let end = svg
        .find(&format!(">{content}</text>"))
        .unwrap_or_else(|| panic!("`{content}` is not drawn:\n{svg}"));
    let text_start = svg[..end].rfind("<text").expect("text element start");
    let before = &svg[..text_start];
    let shape_start = before
        .rfind("<path")
        .max(before.rfind("<rect"))
        .expect("a shape precedes the label");
    let shape_end = before[shape_start..].find("/>").expect("shape end") + shape_start;
    (
        svg[shape_start..=shape_end + 1].to_owned(),
        svg[text_start..=end + content.len() + 6].to_owned(),
    )
}

fn fill_opacity(tag: &str) -> Option<f64> {
    let start = tag.find("fill-opacity=\"")? + "fill-opacity=\"".len();
    let len = tag[start..].find('"')?;
    tag[start..start + len].parse().ok()
}

#[test]
fn partition_title_is_drawn_on_a_soft_fill_not_an_opaque_tint() {
    let svg = svg_with_partition(None);
    let (shape, text) = shape_before_text(&svg, "Order management");
    assert!(
        text.contains("#4f46e5"),
        "title must use the tint colour: {text}"
    );
    let opacity = fill_opacity(&shape).expect("label shape must carry fill-opacity");
    assert!(opacity < 1.0, "label shape must not be opaque: {shape}");
    assert!(!text.contains("fill=\"#4f46e5\" stroke"), "{text}");
}

#[test]
fn horizontal_partition_draws_a_rotated_title_in_a_left_band() {
    let svg = svg_with_partition(Some("horizontal"));
    let (band, text) = shape_before_text(&svg, "Order management");
    assert!(
        text.contains("rotate(-90)"),
        "title must be rotated: {text}"
    );
    assert_eq!(fill_opacity(&band), Some(0.6), "band: {band}");
}
