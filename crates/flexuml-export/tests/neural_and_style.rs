//! SVG and text exports of the neural architecture kinds, the style keys and
//! math markup.

use flexuml_domain::{
    all_elements, all_relationships, Diagram, DiagramKind, Element, Relationship,
};
use flexuml_export::CompositeExporter;

fn svg(diagram: &Diagram) -> String {
    CompositeExporter.export_svg(diagram)
}

fn diagram(elements: Vec<Element>, relationships: Vec<Relationship>) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::NeuralArchitecture, "d")
        .with_elements(elements)
        .with_relationships(relationships);
    diagram.meta.frame = false;
    diagram.meta.show_title = false;
    diagram.meta.title_block = false;
    diagram
}

fn element(kind: &str, props: &[(&str, &str)]) -> Element {
    let mut element = Element::with_catalog_size("a", kind, "Name", 0.0, 0.0);
    for (key, value) in props {
        element = element.with_prop(*key, *value);
    }
    element
}

fn one(kind: &str, props: &[(&str, &str)]) -> String {
    svg(&diagram(vec![element(kind, props)], vec![]))
}

/// Two layers joined by one relationship.
fn link(rel: Relationship) -> String {
    let a = Element::with_catalog_size("a", "nn_conv", "A", 0.0, 0.0);
    let b = Element::with_catalog_size("b", "nn_linear", "B", 400.0, 0.0);
    svg(&diagram(vec![a, b], vec![rel]))
}

fn has_private_code(text: &str) -> bool {
    text.chars()
        .any(|c| u32::from(c) >= 0xF0000 || ('\u{F8F0}'..='\u{F8F3}').contains(&c))
}

#[test]
fn every_nn_kind_is_drawn() {
    let kinds = all_elements().iter().filter(|e| e.id.starts_with("nn_"));
    for spec in kinds {
        let out = one(spec.id, &[("dims", "8×8")]);
        assert!(out.contains("<g transform=\"translate("), "{}", spec.id);
        if !matches!(spec.id, "nn_op" | "nn_group") {
            assert!(out.contains(">8×8</text>"), "{}\n{out}", spec.id);
            assert!(out.contains(">Name</text>"), "{}", spec.id);
        }
    }
}

#[test]
fn layer_shapes_follow_their_kind_and_shape() {
    assert!(one("nn_conv", &[]).contains("rx=\"8\""));
    assert!(one("nn_pool", &[]).contains("<polygon points=\"0,0 110,19.8 110,70.2 0,90\""));
    assert!(one("nn_upsample", &[]).contains("<polygon points=\"0,19.8 110,0 110,90 0,70.2\""));
    assert!(one("nn_data", &[]).contains("rx=\"28\""));
    assert!(one("nn_module", &[("shape", "cuboid")]).contains("fill-opacity=\"0.45\""));
    assert!(one("nn_module", &[("shape", "cylinder")]).contains(" A 85 "));
    let vertical = one("nn_conv", &[("text_orientation", "vertical")]);
    assert!(vertical.contains("<g transform=\"rotate(-90 75 32)\">"));
}

#[test]
fn operators_draw_their_symbol_or_name() {
    let mut op = element("nn_op", &[]);
    op.name.clear();
    let add = svg(&diagram(vec![op.clone()], vec![]));
    assert!(add.contains("<path d=\"M 11.4 22 H 32.6 M 22 11.4 V 32.6\""));
    let mean = svg(&diagram(vec![op.with_prop("op", "mean")], vec![]));
    assert!(mean.contains(">μ</text>"));
    assert!(one("nn_op", &[]).contains(">Name</text>"));
}

#[test]
fn figures_and_groups_follow_their_props() {
    let sheets = one("nn_tensor", &[("look", "sheets"), ("count", "3")]);
    assert_eq!(sheets.matches("rx=\"2\"").count(), 3);
    let tokens = one("nn_tokens", &[("cells", "[CLS],x_{1}")]);
    assert_eq!(tokens.matches("rx=\"3\" fill=\"#").count(), 4);
    assert!(tokens.contains(">[CLS]</text>"));
    let neurons = one("nn_neurons", &[("units", "512")]);
    assert_eq!(neurons.matches("<circle").count(), 4 + 3);
    assert!(neurons.contains(">512</text>"));
    let group = one("nn_group", &[("repeat", "6")]);
    assert!(group.contains(">×6</text>"));
}

#[test]
fn dense_layers_join_every_circle() {
    let a = Element::with_catalog_size("a", "nn_neurons", "A", 0.0, 0.0)
        .with_prop("count", "3")
        .with_prop("units", "64");
    let b = Element::with_catalog_size("b", "nn_neurons", "B", 300.0, 0.0).with_prop("count", "4");
    let out = svg(&diagram(
        vec![a, b],
        vec![Relationship::new("r", "nn_dense", "a", "b")],
    ));
    let lines = out.split("stroke-opacity=\"0.4\"").next().unwrap();
    let path = &lines[lines.rfind("<path").unwrap()..];
    // The dots slot of the first layer is skipped.
    assert_eq!(path.matches("M ").count(), 2 * 4);
    assert!(!out.contains("<polygon"));
}

#[test]
fn nn_relationships_have_their_look() {
    let of = |kind: &str| link(Relationship::new("r", kind, "a", "b"));
    for kind in all_relationships()
        .iter()
        .filter(|r| r.id.starts_with("nn_"))
    {
        assert!(of(kind.id).contains("<path d=\"M "), "{}", kind.id);
    }
    assert!(of("nn_flow").contains("<polygon") && !of("nn_flow").contains("dasharray"));
    assert!(of("nn_skip").contains("stroke-dasharray=\"7 5\""));
    assert!(of("nn_shared").contains("stroke-dasharray=\"2 4\""));
    assert!(!of("nn_shared").contains("<polygon"));
    assert!(of("nn_condition").contains("stroke-linecap=\"round\"/>"));
    let plain = of("nn_gradient");
    let stopped = link(Relationship::new("r", "nn_gradient", "a", "b").with_prop("stop", "true"));
    assert_eq!(
        stopped.matches("<path").count(),
        plain.matches("<path").count() + 1
    );
}

#[test]
fn relationship_style_keys_are_drawn() {
    let out = link(
        Relationship::new("r", "nn_flow", "a", "b")
            .with_label("go")
            .with_prop("stroke_style", "dotted")
            .with_prop("stroke_width", "4")
            .with_prop("text_color", "#ff0000")
            .with_prop("arrow_start", "circle")
            .with_prop("arrow_end", "bar"),
    );
    assert!(out.contains("stroke-dasharray=\"2 4\""));
    assert!(out.contains("stroke-width=\"4\""));
    assert!(out.contains("fill=\"#ff0000\""));
    assert!(out.contains("<circle cx=") && !out.contains("<polygon"));
}

#[test]
fn sequence_messages_take_style_keys() {
    let elements = vec![
        Element::with_catalog_size("a", "lifeline", "A", 0.0, 0.0),
        Element::with_catalog_size("b", "lifeline", "B", 250.0, 0.0),
    ];
    let message = Relationship::new("m", "message_sync", "a", "b")
        .with_label("x_{i}")
        .with_prop("stroke_style", "dashed")
        .with_prop("stroke_width", "5")
        .with_prop("arrow_end", "triangle")
        .with_prop("arrow_start", "diamond_filled");
    let out = svg(&Diagram::new(DiagramKind::Sequence, "s")
        .with_elements(elements)
        .with_relationships([message]));
    assert!(out.contains("stroke-width=\"5\" stroke-dasharray=\"7 5\""));
    assert_eq!(out.matches("<polygon").count(), 2);
    assert!(out.contains("<tspan dy="));
}

#[test]
fn every_element_kind_takes_fill_or_stroke() {
    for spec in all_elements() {
        let out = one(spec.id, &[("fill", "#123456"), ("stroke", "#654321")]);
        assert!(
            out.contains("#123456") || out.contains("#654321"),
            "{}",
            spec.id
        );
    }
}

#[test]
fn element_style_keys_are_drawn() {
    let out = one(
        "class",
        &[
            ("fill", "#123456"),
            ("stroke", "#654321"),
            ("stroke_width", "4"),
            ("stroke_style", "dotted"),
            ("radius", "20"),
            ("text_color", "#abcdef"),
            ("shadow", "strong"),
        ],
    );
    assert!(out.contains("fill=\"#123456\" stroke=\"#654321\" stroke-width=\"4\""));
    assert!(out.contains("stroke-dasharray=\"2 4\""));
    assert!(out.contains("rx=\"20\""));
    assert!(out.contains("fill=\"#abcdef\">Name</text>"));
    assert!(out.contains("fill-opacity=\"0.13\""));
    for props in [[("shadow", "none")], [("fill", "none")]] {
        assert!(!one("class", &props).contains("fill-opacity=\"0.05\""));
    }
}

#[test]
fn children_do_not_inherit_style_keys() {
    let parent = element("package", &[("fill", "#123456")]);
    let child = Element::with_catalog_size("b", "class", "C", 10.0, 30.0).with_parent("a");
    let out = svg(&diagram(vec![parent, child], vec![]));
    assert_eq!(out.matches("#123456").count(), 1);
}

#[test]
fn invalid_values_are_ignored() {
    let keys = [
        ("fill", "red"),
        ("stroke", "blue"),
        ("stroke_width", "99"),
        ("stroke_style", "wavy"),
        ("shadow", "huge"),
        ("radius", "-1"),
        ("text_color", "none"),
        ("shape", "star"),
        ("fill_opacity", "3"),
    ];
    for kind in ["class", "nn_conv", "graph_node", "note"] {
        assert_eq!(one(kind, &keys), one(kind, &[]), "{kind}");
    }
    let bad = Relationship::new("r", "nn_flow", "a", "b")
        .with_prop("arrow_end", "star")
        .with_prop("stroke_width", "0")
        .with_prop("radius", "99");
    assert_eq!(link(bad), link(Relationship::new("r", "nn_flow", "a", "b")));
}

#[test]
fn math_markup_is_drawn_and_no_private_code_is_written() {
    let mut class = Element::with_catalog_size("a", "class", "x^{(t)} \\alpha", 0.0, 0.0)
        .with_attributes(["+ d_{model}: int"]);
    class.props.insert("technology".into(), "h_{t}".into());
    let other = Element::with_catalog_size("b", "class", "B", 500.0, 0.0);
    let rel = Relationship::new("r", "association", "a", "b")
        .with_label("W_{q}")
        .with_source_multiplicity("n_{1}");
    let mut d = Diagram::new(DiagramKind::Class, "Model d_{k}")
        .with_elements([class, other])
        .with_relationships([rel]);
    d.meta.title_block = true;
    let out = svg(&d);
    assert!(out.contains("aria-label=\"Model d_k\""));
    assert!(out.contains("<title>Model d_k</title>"));
    assert!(out.contains("<tspan dy=\"2.64\" font-size=\"8.4\">model</tspan>"));
    assert!(out.contains("α"));
    assert!(!out.contains("_{") && !out.contains("^{"));
    let exporter = CompositeExporter;
    let mermaid = exporter.export_mermaid(&d);
    let plantuml = exporter.export_plantuml(&d);
    assert!(mermaid.contains("x^(t) α") && mermaid.contains("d_model"));
    assert!(plantuml.contains("d<sub>model</sub>") && plantuml.contains("x<sup>(t)</sup>"));
    for text in [out, mermaid, plantuml] {
        assert!(!has_private_code(&text), "{text}");
    }
}

#[test]
fn neural_text_formats() {
    let conv = element("nn_conv", &[("params", "3×3"), ("dims", "64×8×8")]);
    let mut op = Element::with_catalog_size("o", "nn_op", "", 0.0, 100.0);
    op.name.clear();
    let group =
        Element::with_catalog_size("g", "nn_group", "Block", 300.0, 0.0).with_prop("repeat", "6");
    let d = diagram(
        vec![conv, op, group],
        vec![Relationship::new("r", "nn_skip", "a", "o")],
    );
    let exporter = CompositeExporter;
    let mermaid = exporter.export_mermaid(&d);
    assert!(
        mermaid.contains("[\"Name<br/>3×3<br/>64×8×8\"]"),
        "{mermaid}"
    );
    assert!(mermaid.contains("((\"+\"))") && mermaid.contains("subgraph Block[\"Block ×6\"]"));
    assert!(mermaid.contains("-.->"));
    let plantuml = exporter.export_plantuml(&d);
    assert!(
        plantuml.contains("rectangle \"Name\\n3×3\\n64×8×8\" as Name <<conv>>"),
        "{plantuml}"
    );
    assert!(plantuml.contains("circle \"+\" as nn_op"));
    assert!(plantuml.contains("rectangle \"Block ×6\" as Block {"));
}

#[test]
fn an_empty_neural_diagram_exports() {
    let empty = Diagram::new(DiagramKind::NeuralArchitecture, "");
    assert!(svg(&empty).ends_with("</svg>\n"));
    assert!(CompositeExporter
        .export_mermaid(&empty)
        .starts_with("flowchart LR"));
}
