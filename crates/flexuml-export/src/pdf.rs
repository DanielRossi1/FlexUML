//! Export diagrams to PDF: the SVG drawing as vector shapes on one page, with
//! the fonts embedded so the text stays selectable.

use std::fmt::Write as _;
use std::sync::{Arc, OnceLock};

use flexuml_application::ExportOptions;
use flexuml_domain::Diagram;
use krilla::geom::Size;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::Document;
use krilla_svg::{SurfaceExt, SvgSettings};
use usvg047::fontdb::Database;
use usvg047::roxmltree;
use usvg047::tiny_skia_path::PathSegment;

use crate::svg::{export_with, FONTS};

/// Largest page side that PDF readers accept. Bigger drawings are scaled down.
const MAX_SIDE: f32 = 14400.0;

/// The same fonts as the PNG renderer, in the database type of usvg 0.47.
fn font_database() -> Arc<Database> {
    static DATABASE: OnceLock<Arc<Database>> = OnceLock::new();
    DATABASE
        .get_or_init(|| {
            let mut fonts = Database::new();
            for font in FONTS {
                fonts.load_font_data(font.to_vec());
            }
            fonts.load_system_fonts();
            Arc::new(fonts)
        })
        .clone()
}

/// As the PNG renderer: a picture is read from its `data:` URI only, never
/// from a file or a URL.
fn parse_options() -> usvg047::Options<'static> {
    usvg047::Options {
        fontdb: font_database(),
        image_href_resolver: usvg047::ImageHrefResolver {
            resolve_data: usvg047::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    }
}

/// One page as large as the SVG drawing, one SVG unit per point.
pub(crate) fn render_pdf(diagram: &Diagram, options: &ExportOptions) -> Result<Vec<u8>, String> {
    let svg = export_with(diagram, options);
    let parse = parse_options();
    let svg = outline_halos(&svg, &parse)?;
    let tree = usvg047::Tree::from_str(&svg, &parse)
        .map_err(|error| format!("cannot parse generated SVG: {error}"))?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = (MAX_SIDE / width.max(height)).min(1.0);
    let (width, height) = (width * scale, height * scale);

    let size = Size::from_wh(width, height).ok_or_else(|| "empty drawing".to_owned())?;
    let page_settings =
        PageSettings::from_wh(width, height).ok_or_else(|| "empty drawing".to_owned())?;
    let mut document = Document::new();
    document.set_metadata(Metadata::new().title(flexuml_domain::text::rich::plain(&diagram.title)));
    let mut page = document.start_page_with(page_settings);
    let mut surface = page.surface();
    surface
        .draw_svg(&tree, size, SvgSettings::default())
        .ok_or_else(|| "cannot draw the SVG".to_owned())?;
    surface.finish();
    page.finish();
    document
        .finish()
        .map_err(|error| format!("cannot write PDF: {error:?}"))
}

/// krilla-svg paints the halo (`paint-order="stroke"`) and the fill one glyph
/// at a time, so the halo of a letter covers the one before it. Here the halo of
/// a whole text becomes a path drawn first, and the text keeps only its fill, so
/// it is written once and stays selectable.
fn outline_halos(svg: &str, parse: &usvg047::Options) -> Result<String, String> {
    let document = roxmltree::Document::parse(svg)
        .map_err(|error| format!("cannot parse generated SVG: {error}"))?;
    let root = document.root_element();
    // Markup from `<` to the first `>`. Attribute values have it escaped.
    let start_tag = |node: roxmltree::Node| {
        let source = &svg[node.range()];
        &source[..=source.find('>').unwrap_or(source.len() - 1)]
    };
    let mut out = String::with_capacity(svg.len());
    let mut done = 0;
    for text in root.descendants().filter(|n| n.tag_name().name() == "text") {
        let halo = text.ancestors().find_map(|n| n.attribute("paint-order")) == Some("stroke");
        if !halo {
            continue;
        }
        // The text alone, inside copies of its groups so it inherits the same
        // font and anchor.
        let parents: Vec<_> = text
            .ancestors()
            .skip(1)
            .take_while(|n| *n != root)
            .collect();
        let mut single = start_tag(root).to_owned();
        parents
            .iter()
            .rev()
            .for_each(|n| single.push_str(start_tag(*n)));
        single.push_str(&svg[text.range()]);
        for node in &parents {
            let _ = write!(single, "</{}>", node.tag_name().name());
        }
        single.push_str("</svg>");
        let tree = usvg047::Tree::from_str(&single, parse)
            .map_err(|error| format!("cannot outline a label: {error}"))?;
        let mut data = String::new();
        outlines(tree.root(), &mut data);
        if data.is_empty() {
            continue;
        }

        out.push_str(&svg[done..text.range().start]);
        out.push_str("<path fill=\"none\"");
        let mut kept = String::new();
        for attribute in text.attributes() {
            let name = attribute.name();
            let raw = &svg[attribute.range()];
            if name.starts_with("stroke") || name == "transform" || name == "opacity" {
                let _ = write!(out, " {raw}");
            }
            if name != "stroke" && name != "paint-order" {
                let _ = write!(kept, " {raw}");
            }
        }
        let _ = write!(out, " d=\"{data}\"/><text{kept} stroke=\"none\">");
        done = text.range().start + start_tag(text).len();
    }
    out.push_str(&svg[done..]);
    Ok(out)
}

/// Appends the glyph outlines of every text under `group` as SVG path data, in
/// the coordinates of the text element.
fn outlines(group: &usvg047::Group, data: &mut String) {
    fn paths(group: &usvg047::Group, data: &mut String) {
        for node in group.children() {
            match node {
                usvg047::Node::Group(group) => paths(group, data),
                usvg047::Node::Path(path) => {
                    for segment in path.data().segments() {
                        let _ = match segment {
                            PathSegment::MoveTo(p) => write!(data, "M{:.2} {:.2}", p.x, p.y),
                            PathSegment::LineTo(p) => write!(data, "L{:.2} {:.2}", p.x, p.y),
                            PathSegment::QuadTo(a, p) => {
                                write!(data, "Q{:.2} {:.2} {:.2} {:.2}", a.x, a.y, p.x, p.y)
                            }
                            PathSegment::CubicTo(a, b, p) => write!(
                                data,
                                "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                                a.x, a.y, b.x, b.y, p.x, p.y
                            ),
                            PathSegment::Close => write!(data, "Z"),
                        };
                    }
                }
                _ => {}
            }
        }
    }
    for node in group.children() {
        match node {
            usvg047::Node::Group(group) => outlines(group, data),
            usvg047::Node::Text(text) => paths(text.flattened(), data),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CompositeExporter;
    use flexuml_application::{DiagramExporter, ExportFormat};

    fn find(bytes: &[u8], needle: &str) -> usize {
        bytes
            .windows(needle.len())
            .filter(|window| *window == needle.as_bytes())
            .count()
    }

    /// Width and height of the SVG root element.
    fn svg_size(svg: &str) -> (f32, f32) {
        let attribute = |name: &str| -> f32 {
            let start = svg.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
            let end = start + svg[start..].find('"').unwrap();
            svg[start..end].parse().unwrap()
        };
        (attribute("width"), attribute("height"))
    }

    fn media_box(pdf: &[u8]) -> (f32, f32) {
        let text = String::from_utf8_lossy(pdf);
        let start = text.find("/MediaBox[").expect("page box") + "/MediaBox[".len();
        let end = start + text[start..].find(']').unwrap();
        let values: Vec<f32> = text[start..end]
            .split_whitespace()
            .map(|value| value.parse().unwrap())
            .collect();
        (values[2] - values[0], values[3] - values[1])
    }

    #[test]
    fn every_sample_is_a_one_page_vector_pdf() {
        let exporter = CompositeExporter::new();
        for diagram in flexuml_samples::all_samples() {
            let kind = diagram.kind;
            let options = ExportOptions::default();
            let pdf = exporter
                .export_bytes_with(&diagram, ExportFormat::Pdf, &options)
                .unwrap();
            assert!(pdf.starts_with(b"%PDF"), "{kind:?}");
            assert_eq!(find(&pdf, "/MediaBox"), 1, "one page for {kind:?}");
            let svg = exporter.export_svg_with(&diagram, &options);
            let ((width, height), (page_w, page_h)) = (svg_size(&svg), media_box(&pdf));
            assert!(
                (width - page_w).abs() < 0.01 && (height - page_h).abs() < 0.01,
                "{kind:?}: SVG {width}x{height}, page {page_w}x{page_h}"
            );
            assert!(find(&pdf, "/FontFile") > 0, "embedded fonts for {kind:?}");
            assert!(find(&pdf, "/ToUnicode") > 0, "text for {kind:?}");
            assert_eq!(find(&pdf, "/Subtype/Image"), 0, "raster in {kind:?}");
        }
    }

    #[test]
    fn huge_drawings_fit_the_largest_page() {
        let diagram = Diagram::new(flexuml_domain::DiagramKind::Component, "far").with_elements([
            flexuml_domain::Element::new("a", "component", "A", 0.0, 0.0, 230.0, 140.0),
            flexuml_domain::Element::new("b", "component", "B", 60000.0, 0.0, 230.0, 140.0),
        ]);
        let pdf = render_pdf(&diagram, &ExportOptions::default()).unwrap();
        let (width, _) = media_box(&pdf);
        assert!((width - MAX_SIDE).abs() < 1.0, "{width}");
    }

    #[test]
    fn halos_are_drawn_before_their_text() {
        let parse = usvg047::Options {
            fontdb: font_database(),
            ..Default::default()
        };
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"40\" \
                   font-family=\"Inter\"><g paint-order=\"stroke\" stroke=\"#fff\" \
                   stroke-width=\"5\"><text x=\"10\" y=\"20\">places</text></g></svg>";
        let out = outline_halos(svg, &parse).unwrap();
        let halo = out.find("<path fill=\"none\" d=\"M").expect("halo path");
        let text = out.find("<text x=\"10\" y=\"20\" stroke=\"none\">places</text>");
        assert!(halo < text.expect("filled text"), "{out}");
    }

    #[test]
    fn pictures_never_open_files() {
        // The crate that runs the tests has a manifest: a file that exists.
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../flexuml-desktop/icons/icon.png"
        );
        assert!(std::path::Path::new(file).exists());
        for href in [file, "https://example.invalid/a.png"] {
            let svg = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\">\
                 <image href=\"{href}\" width=\"4\" height=\"4\"/></svg>"
            );
            let tree = usvg047::Tree::from_str(&svg, &parse_options()).unwrap();
            assert!(!tree.root().has_children(), "{href}");
        }
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\">\
             <image href=\"{file}\" width=\"4\" height=\"4\"/></svg>"
        );
        let tree = usvg047::Tree::from_str(&svg, &Default::default()).unwrap();
        assert!(tree.root().has_children());
    }

    #[test]
    fn text_export_of_pdf_is_an_error() {
        let diagram = Diagram::new(flexuml_domain::DiagramKind::Class, "t");
        assert!(CompositeExporter::new()
            .export(&diagram, ExportFormat::Pdf)
            .is_err());
    }
}
