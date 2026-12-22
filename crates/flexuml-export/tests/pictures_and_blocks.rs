//! Picture elements, pictures on tensors, the shapes of the block library and
//! the relationship styles of Mermaid.

use std::collections::BTreeMap;
use std::sync::Arc;

use flexuml_application::{DiagramExporter, ExportFormat};
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;

/// Tiny red pictures, 4 by 4.
const PICTURES: [(&str, &str); 5] = [
    ("image/png", "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAEAQMAAACTPww9AAAAA1BMVEX/AAAZ4gk3AAAAC0lEQVQI12NggAAAAAgAAS8g3TEAAAAASUVORK5CYII="),
    ("image/jpeg", "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wAARCAAEAAQDAREAAhEBAxEB/8QAFAABAAAAAAAAAAAAAAAAAAAACP/EABQQAQAAAAAAAAAAAAAAAAAAAAD/xAAVAQEBAAAAAAAAAAAAAAAAAAAICf/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/ABeKa/j/2Q=="),
    ("image/webp", "UklGRhwAAABXRUJQVlA4TA8AAAAvA8AAAAcQ/Y/+ByKi/wEA"),
    ("image/gif", "R0lGODlhBAAEAPAAAP8AAAAAACH5BAAAAAAALAAAAAAEAAQAAAIEhI8JBQA7"),
    ("image/svg+xml", "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI0IiBoZWlnaHQ9IjQiPjxyZWN0IHdpZHRoPSI0IiBoZWlnaHQ9IjQiIGZpbGw9IiNmZjAwMDAiLz48L3N2Zz4="),
];

fn uri((media, data): (&str, &str)) -> String {
    format!("data:{media};base64,{data}")
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut word = [0u8; 4];
        word[1..=chunk.len()].copy_from_slice(chunk);
        let word = u32::from_be_bytes(word);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(word >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn element(id: &str, kind: &str, name: &str, props: &[(&str, &str)]) -> Element {
    let mut el = Element::new(id, kind, name, 0.0, 0.0, 200.0, 150.0);
    for (key, value) in props {
        el.props.insert((*key).to_owned(), (*value).to_owned());
    }
    el
}

fn diagram(elements: Vec<Element>, picture: Option<String>) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::NeuralArchitecture, "d").with_elements(elements);
    if let Some(picture) = picture {
        diagram.images = Arc::new(BTreeMap::from([("p1".to_owned(), picture)]));
    }
    diagram
}

fn red_pixels(diagram: &Diagram) -> usize {
    let png = CompositeExporter::new().export_png(diagram, 1.0).unwrap();
    let map = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    map.pixels()
        .iter()
        .filter(|p| p.red() > 240 && p.green() < 20 && p.blue() < 20)
        .count()
}

fn rasters(diagram: &Diagram) -> usize {
    let pdf = CompositeExporter::new().export_pdf(diagram).unwrap();
    pdf.windows(14)
        .filter(|window| *window == b"/Subtype/Image")
        .count()
}

fn text(diagram: &Diagram, format: ExportFormat) -> String {
    CompositeExporter::new().export(diagram, format).unwrap()
}

#[test]
fn every_accepted_format_is_drawn_in_svg_png_and_pdf() {
    for picture in PICTURES {
        let (media, _) = picture;
        let image = element("a", "image", "Photo", &[("image", "p1")]);
        let diagram = diagram(vec![image], Some(uri(picture)));
        let svg = CompositeExporter::new().export_svg(&diagram);
        assert!(
            svg.contains(&format!("href=\"data:{media};base64,")),
            "{media}"
        );
        // Contained in 200 by 130: a square of about 130.
        assert!(red_pixels(&diagram) > 10_000, "{media}");
        // A vector picture stays vector.
        let raster = media != "image/svg+xml";
        assert_eq!(rasters(&diagram) > 0, raster, "{media}");
    }
}

#[test]
fn fit_opacity_radius_and_keys_of_a_picture() {
    let image = |props: &[(&str, &str)]| {
        let mut all = vec![("image", "p1")];
        all.extend_from_slice(props);
        let diagram = diagram(
            vec![element("a b", "image", "", &all)],
            Some(uri(PICTURES[0])),
        );
        (CompositeExporter::new().export_svg(&diagram), diagram)
    };
    let (plain, contained) = image(&[]);
    assert!(plain.contains("preserveAspectRatio=\"xMidYMid meet\""));
    assert!(!plain.contains("clipPath") && !plain.contains("opacity=\"0.5\""));
    let (cover, covered) = image(&[("fit", "cover")]);
    assert!(cover.contains("xMidYMid slice"));
    assert!(red_pixels(&covered) > red_pixels(&contained));
    assert!(image(&[("fit", "stretch")])
        .0
        .contains("preserveAspectRatio=\"none\""));
    let (styled, _) = image(&[
        ("radius", "12"),
        ("opacity", "0.5"),
        ("alt", "a <cat>"),
        ("stroke", "#123456"),
        ("fill", "#abcdef"),
        ("shadow", "soft"),
    ]);
    assert!(styled.contains("<clipPath id=\"pic-a_b-"), "{styled}");
    assert!(styled.contains("clip-path=\"url(#pic-a_b-"));
    assert!(styled.contains("opacity=\"0.5\""));
    assert!(styled.contains("<title>a &lt;cat&gt;</title>"));
    assert!(styled.contains("stroke=\"#123456\"") && styled.contains("fill=\"#abcdef\""));
}

#[test]
fn a_missing_or_broken_picture_is_a_dashed_box() {
    for picture in [None, Some("file:///etc/passwd".to_owned())] {
        let diagram = diagram(
            vec![element("a", "image", "Gone", &[("image", "p1")])],
            picture,
        );
        let svg = CompositeExporter::new().export_svg(&diagram);
        assert!(svg.contains("stroke-dasharray=\"6 4\""));
        assert!(!svg.contains("<image"));
        assert!(svg.contains(">Gone</text>"));
        assert_eq!(rasters(&diagram), 0);
    }
}

#[test]
fn a_tensor_shows_its_picture_on_the_front_face() {
    for (look, shown) in [("volume", true), ("sheets", true), ("flat", false)] {
        let tensor = element("t", "nn_tensor", "x", &[("image", "p1"), ("look", look)]);
        let diagram = diagram(vec![tensor], Some(uri(PICTURES[0])));
        let svg = CompositeExporter::new().export_svg(&diagram);
        assert_eq!(svg.contains("<image"), shown, "{look}");
        assert_eq!(red_pixels(&diagram) > 1000, shown, "{look}");
    }
}

#[test]
fn an_embedded_svg_reads_no_files_or_urls() {
    let path = std::env::temp_dir().join(format!("flexuml-red-{}.png", std::process::id()));
    let mut red = resvg::tiny_skia::Pixmap::new(4, 4).unwrap();
    red.fill(resvg::tiny_skia::Color::from_rgba8(255, 0, 0, 255));
    red.save_png(&path).unwrap();
    let wrap = |href: &str| {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\">\
             <image href=\"{href}\" width=\"4\" height=\"4\"/></svg>"
        )
    };
    let data = |svg: &str| format!("data:image/svg+xml;base64,{}", base64(svg.as_bytes()));
    let draw = |href: &str| {
        let image = element("a", "image", "", &[("image", "p1")]);
        diagram(vec![image], Some(data(&wrap(href))))
    };
    let file = path.display().to_string();
    for href in [
        file.clone(),
        format!("file://{file}"),
        "https://example.invalid/a.png".to_owned(),
        data(&wrap(&file)),
    ] {
        let diagram = draw(&href);
        assert_eq!(red_pixels(&diagram), 0, "{href}");
        assert_eq!(rasters(&diagram), 0, "{href}");
    }
    // A data URI inside the embedded SVG is drawn.
    let inner = draw(&uri(PICTURES[0]));
    assert!(red_pixels(&inner) > 10_000);
    assert!(rasters(&inner) > 0);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn text_formats_name_a_picture() {
    // Sequence, state and C4 text only declare their own kinds of element.
    for kind in [
        DiagramKind::Class,
        DiagramKind::Component,
        DiagramKind::Deployment,
        DiagramKind::NeuralArchitecture,
    ] {
        let mut diagram = diagram(
            vec![element(
                "a",
                "image",
                "",
                &[("image", "p1"), ("alt", "Input photo")],
            )],
            Some(uri(PICTURES[0])),
        );
        diagram.kind = kind;
        for format in [ExportFormat::Mermaid, ExportFormat::PlantUml] {
            let out = text(&diagram, format);
            assert!(out.contains("Input photo"), "{kind:?} {format:?}: {out}");
            assert!(!out.contains("base64"), "{kind:?} {format:?}");
        }
    }
}

#[test]
fn layer_marks_lines_and_operators() {
    let layer = |id: &str, kind: &str, props: &[(&str, &str)]| element(id, kind, "L", props);
    let mut attention = layer(
        "a",
        "nn_attention",
        &[
            ("params", "8 heads | d=512 | pre | norm | extra"),
            ("state", "frozen"),
        ],
    );
    attention.stereotype = Some("custom".to_owned());
    let svg = CompositeExporter::new().export_svg(&diagram(vec![attention.clone()], None));
    assert!(svg.contains("«custom»"));
    for line in ["8 heads", "d=512", ">pre<", ">norm<"] {
        assert!(svg.contains(line), "{line}");
    }
    assert!(!svg.contains("extra"));
    assert!(svg.contains("stroke-linecap=\"round\""), "snowflake");
    let diagram_of = |el| diagram(vec![el], None);
    assert!(text(&diagram_of(attention.clone()), ExportFormat::Mermaid)
        .contains("«custom»<br/>L<br/>8 heads<br/>d=512"));
    assert!(text(&diagram_of(attention), ExportFormat::PlantUml).contains("L\\n8 heads\\nd=512"));
    let trained = layer("t", "nn_linear", &[("state", "trainable")]);
    assert!(CompositeExporter::new()
        .export_svg(&diagram_of(trained))
        .contains("r=\"3.2\""));

    for (op, glyph) in [("wave", "∿"), ("split", "⑂"), ("hadamard", "⊙")] {
        let el = element("o", "nn_op", "", &[("op", op)]);
        let svg = CompositeExporter::new().export_svg(&diagram_of(el));
        assert!(!svg.contains(glyph), "{op} is drawn with strokes");
    }
    let free = element("o", "nn_op", "", &[("op", "KL")]);
    assert!(CompositeExporter::new()
        .export_svg(&diagram_of(free))
        .contains(">KL</text>"));
}

#[test]
fn matrix_patterns_fill_their_cells() {
    // Filled cells of 5 by 5, on top of the body and the outline.
    for (pattern, filled) in [
        ("none", 0),
        ("causal", 15),
        ("diagonal", 5),
        ("banded", 13),
        ("full", 25),
        ("random", 25),
    ] {
        let el = element("m", "nn_matrix", "", &[("pattern", pattern)]);
        let svg = CompositeExporter::new().export_svg(&diagram(vec![el], None));
        // Body, outline and the background of the page are the other rects.
        let none = element("m", "nn_matrix", "", &[("pattern", "none")]);
        let base = CompositeExporter::new().export_svg(&diagram(vec![none], None));
        let rects = |svg: &str| svg.matches("<rect ").count();
        assert_eq!(rects(&svg) - rects(&base), filled, "{pattern}");
    }
}

#[test]
fn mermaid_link_styles_count_the_written_links() {
    let link = |id: &str, to: &str, props: &[(&str, &str)]| {
        let mut rel = Relationship::new(id, "nn_flow", "a", to);
        for (key, value) in props {
            rel.props.insert((*key).to_owned(), (*value).to_owned());
        }
        rel
    };
    let coloured = |mut rel: Relationship| {
        rel.color = Some("#ff0000".to_owned());
        rel
    };
    let diagram = diagram(
        vec![
            element("a", "nn_linear", "A", &[]),
            element("b", "nn_linear", "B", &[]),
        ],
        None,
    )
    .with_relationships([
        link("r1", "b", &[]),
        link("r2", "nowhere", &[("stroke_width", "5")]),
        coloured(link(
            "r3",
            "b",
            &[("stroke_width", "3"), ("stroke_style", "dashed")],
        )),
    ]);
    let out = text(&diagram, ExportFormat::Mermaid);
    let line = out
        .lines()
        .find(|line| line.trim_start().starts_with("linkStyle"))
        .expect("a linkStyle line");
    assert!(
        line.trim()
            .starts_with("linkStyle 1 stroke:#ff0000,stroke-width:3px,stroke-dasharray:"),
        "{line}"
    );
    assert_eq!(out.matches("linkStyle").count(), 1);
}

#[test]
fn every_library_block_exports_in_every_format() {
    let blocks = flexuml_domain::blocks::blocks();
    assert_eq!(blocks.len(), 108);
    let exporter = CompositeExporter::new();
    for block in blocks {
        let diagram = Diagram::new(block.diagrams[0], block.label)
            .with_elements(block.elements.clone())
            .with_relationships(block.relationships.clone());
        for format in [
            ExportFormat::Mermaid,
            ExportFormat::PlantUml,
            ExportFormat::Svg,
            ExportFormat::Png,
            ExportFormat::Pdf,
        ] {
            let out = exporter
                .export_bytes(&diagram, format)
                .unwrap_or_else(|error| panic!("{} {format:?}: {error}", block.id));
            assert!(!out.is_empty(), "{} {format:?}", block.id);
        }
    }
}
