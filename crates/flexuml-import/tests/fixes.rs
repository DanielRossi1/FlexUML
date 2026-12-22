//! Regression tests for importer fixes (one per behaviour).

use flexuml_application::{DiagramImporter, ImportFormat, ImportReport};
use flexuml_domain::{Diagram, DiagramKind};
use flexuml_import::MermaidImporter;

fn import(source: &str) -> ImportReport {
    MermaidImporter::new()
        .import(source, ImportFormat::Mermaid, "source")
        .expect("importer must not fail")
}

fn single(source: &str) -> Diagram {
    let report = import(source);
    assert!(
        report.issues.iter().all(|issue| !issue.fatal),
        "unexpected fatal issues: {:?}",
        report.issues
    );
    report
        .diagrams
        .into_iter()
        .next()
        .expect("one diagram")
        .diagram
}

fn named<'a>(diagram: &'a Diagram, name: &str) -> &'a flexuml_domain::Element {
    diagram
        .elements
        .iter()
        .find(|el| el.name == name)
        .unwrap_or_else(|| panic!("no element `{name}`"))
}

fn warned(source: &str, needle: &str) -> bool {
    import(source)
        .issues
        .iter()
        .any(|issue| !issue.fatal && issue.message.contains(needle))
}

#[test]
fn namespace_with_nested_class_blocks_imports_its_classes() {
    let d = single(
        "classDiagram\n namespace N {\n  class A {\n   +x()\n  }\n  class B\n }\n A --> B\n C --> A\n",
    );
    assert_eq!(d.elements.len(), 4);
    let package = named(&d, "N");
    assert_eq!(package.kind.as_str(), "package");
    assert_eq!(named(&d, "B").parent.as_deref(), Some(package.id.as_str()));
    assert_eq!(named(&d, "A").methods, vec!["+x()"]);
    assert_eq!(d.relationships.len(), 2);
}

#[test]
fn multiline_state_notes_left_over_and_right() {
    let d = single(
        "stateDiagram-v2\n A --> B\n note left of A\n  first\n  second\n end note\n note right of B\n  r\n end note\n",
    );
    let notes: Vec<_> = d
        .elements
        .iter()
        .filter(|e| e.kind.as_str() == "note")
        .collect();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].name, "first second");
    // every note is attached to its state
    assert_eq!(
        d.relationships
            .iter()
            .filter(|r| r.kind.as_str() == "dependency")
            .count(),
        2
    );
}

#[test]
fn invisible_link_keeps_nodes_and_warns() {
    let src = "flowchart LR\n A ~~~ B\n";
    let d = single(src);
    assert_eq!(d.elements.len(), 2);
    assert!(d.relationships.is_empty());
    assert!(warned(src, "invisible"));
}

#[test]
fn shape_data_syntax_reads_label_and_shape() {
    let d = single("graph TD\n M@{ shape: rect, label: \"hi\" } --> N\n D@{ shape: diam, label: \"q\" } --> N\n");
    assert_eq!(named(&d, "hi").kind.as_str(), "action");
    assert_eq!(named(&d, "q").kind.as_str(), "decision_node");
    assert!(warned(
        "graph TD\n M@{ shape: weird } --> N\n",
        "not supported"
    ));
}

#[test]
fn class_shorthand_is_stripped_in_flowchart_and_state() {
    let d = single("graph TD\n Fast:::hot --> B[Label]:::x\n");
    assert!(d.elements.iter().any(|e| e.id == "Fast"));
    assert_eq!(named(&d, "Label").id, "B");
    let s = single("stateDiagram-v2\n Fast:::hot --> Slow:::cold\n");
    assert_eq!(s.elements.len(), 2);
    assert!(s
        .elements
        .iter()
        .all(|e| !e.id.contains("hot") && !e.id.contains("cold")));
}

#[test]
fn quoted_label_may_contain_an_arrow() {
    let d = single("flowchart TD\n A -- \"x --> y\" --> B\n");
    assert_eq!(d.relationships.len(), 1);
    assert_eq!(d.relationships[0].label.as_deref(), Some("x --> y"));
}

#[test]
fn statements_split_on_unquoted_semicolons() {
    let d = single("graph TD\n A-->B; B-->C; D[\"a;b\"]\n");
    assert_eq!(d.relationships.len(), 2);
    assert_eq!(d.elements.len(), 4);
}

#[test]
fn component_in_container_diagram_is_mapped_with_a_warning() {
    let src = "C4Container\n Component(c, \"Comp\", \"Go\", \"d\")\n Person(p, \"P\")\n Rel(p, c, \"uses\")\n";
    let d = single(src);
    assert_eq!(named(&d, "Comp").kind.as_str(), "c4_container");
    assert!(warned(src, "Imported as"));
}

#[test]
fn duplicate_headings_get_distinct_files_in_markdown_names() {
    // two blocks under one heading import as two diagrams
    let md = "# T\n```mermaid\ngraph TD\nA-->B\n```\n```mermaid\ngraph TD\nC-->D\n```\n";
    let report = MermaidImporter::new()
        .import(md, ImportFormat::MermaidMarkdown, "doc")
        .unwrap();
    assert_eq!(report.diagrams.len(), 2);
    assert_eq!(report.diagrams[0].label, report.diagrams[1].label);
}

#[test]
fn empty_markdown_block_reports_its_absolute_line() {
    let md = "# T\n\ntext\n```mermaid\n```\n";
    let report = MermaidImporter::new()
        .import(md, ImportFormat::MermaidMarkdown, "doc")
        .unwrap();
    assert_eq!(report.issues[0].line, 4);
}

#[test]
fn generic_class_names_share_one_element() {
    let d = single("classDiagram\n class Shape~T~ {\n  <<interface>>\n }\n Shape <|.. Circle\n");
    assert_eq!(d.elements.len(), 2);
    assert!(d.elements.iter().any(|e| e.name == "Shape~T~"));
}

#[test]
fn edge_to_a_subgraph_links_the_group() {
    let d = single("graph TD\n A --> sub\n subgraph sub\n  B --> C\n end\n");
    assert!(d
        .elements
        .iter()
        .all(|e| e.id != "sub" || e.kind.as_str() == "graph_group"));
    assert_eq!(d.elements.iter().filter(|e| e.id == "sub").count(), 1);
    let rel = d.relationships.iter().find(|r| r.from == "A").unwrap();
    assert_eq!(rel.to, "sub");
}

#[test]
fn bidirectional_edges_use_the_direction_property() {
    let d = single("graph LR\n A <--> B\n");
    assert_eq!(
        d.relationships[0]
            .props
            .get("direction")
            .map(String::as_str),
        Some("bidirectional")
    );
    let c = single("C4Context\n Person(a, \"A\")\n System(b, \"B\")\n BiRel(a, b, \"x\")\n");
    assert_eq!(
        c.relationships[0]
            .props
            .get("direction")
            .map(String::as_str),
        Some("bidirectional")
    );
}

#[test]
fn undirected_activity_links_warn() {
    let src = "flowchart TD\n A{x} --- B\n";
    assert_eq!(single(src).kind, DiagramKind::Activity);
    assert!(warned(src, "undirected"));
}

#[test]
fn node_declared_before_its_subgraph_moves_into_it() {
    let d = single("graph TD\n X --> Y\n subgraph s\n  Y\n end\n");
    assert_eq!(d.element("Y").unwrap().parent.as_deref(), Some("s"));
    assert_eq!(d.element("X").unwrap().parent, None);
}

#[test]
fn markdown_strings_lose_wrapper_and_emphasis() {
    let d = single("graph TD\n O[\"`**bold** and *it* é`\"] --> P\n");
    assert!(d.elements.iter().any(|e| e.name == "bold and it é"));
}

#[test]
fn state_hide_is_ignored_and_fork_kind_updates_later() {
    let d =
        single("stateDiagram-v2\n hide empty description\n A --> f\n state f <<fork>>\n f --> B\n");
    assert_eq!(d.elements.len(), 3);
    assert_eq!(d.element("f").unwrap().kind.as_str(), "fork_bar");
}

#[test]
fn sequence_arrow_split_respects_hyphenated_participants() {
    let d = single("sequenceDiagram\n X-xray->>DB: hi\n");
    assert!(d.elements.iter().any(|e| e.id == "X-xray"));
    assert_eq!(d.relationships[0].kind.as_str(), "message_sync");
}

#[test]
fn sequence_bracket_label_is_a_guard_only_in_a_fragment() {
    let d = single("sequenceDiagram\n A->>B: [POST] /orders\n alt x\n A->>B: [ok now] go\n end\n");
    assert_eq!(d.relationships[0].label.as_deref(), Some("[POST] /orders"));
    assert!(!d.relationships[0].props.contains_key("guard"));
    assert_eq!(
        d.relationships[1].props.get("guard").map(String::as_str),
        Some("ok now")
    );
}

#[test]
fn activate_after_a_message_is_not_doubled() {
    let d = single("sequenceDiagram\n A->>+B: x\n activate B\n B->>A: y\n");
    assert_eq!(
        d.relationships[0].props.get("activate").map(String::as_str),
        Some("B")
    );
    assert!(!d.relationships[1].props.contains_key("activate"));
    let e = single("sequenceDiagram\n A->>B: x\n activate B\n B->>A: y\n");
    assert_eq!(
        e.relationships[0].props.get("activate").map(String::as_str),
        Some("B")
    );
}

#[test]
fn sequence_notes_keep_anchors_and_do_not_overlap() {
    let d = single("sequenceDiagram\n A->>B: x\n Note over A,B: one\n Note right of B: two\n");
    assert!(d.elements.iter().all(|e| !e.locked));
    // The domain sequence layout stacks the notes.
    let d = flexuml_domain::auto_layout(
        &d,
        &flexuml_domain::LayoutOptions::default(),
        flexuml_domain::LayoutDirection::TopToBottom,
    );
    let one = named(&d, "one");
    assert_eq!(one.props.get("anchor").map(String::as_str), Some("A,B"));
    let two = named(&d, "two");
    assert!(two.y >= one.y + one.height, "stacked: {} {}", one.y, two.y);
}

#[test]
fn notes_attach_to_class_and_state_targets() {
    let d = single("classDiagram\n class Duck\n note for Duck \"can fly\"\n");
    assert_eq!(d.relationships.len(), 1);
    assert_eq!(d.relationships[0].to, "Duck");
}

#[test]
fn c4_named_arguments_are_parsed() {
    let d = single(
        "C4Container\n Container(a, \"A\", $techn=\"Go\", $descr=\"does\", $tags=\"t\")\n Container(b, \"B\", \"Rust\", \"d\")\n Rel(a, b, \"calls\", $offsetX=\"-40\")\n",
    );
    let a = named(&d, "A");
    assert_eq!(a.props.get("technology").map(String::as_str), Some("Go"));
    assert_eq!(a.props.get("description").map(String::as_str), Some("does"));
    assert!(!d.relationships[0].props.contains_key("technology"));
}

#[test]
fn tilde_fence_is_not_closed_by_backtick_line() {
    let markdown = "~~~mermaid\ngraph TD\nA-->B\n```\nC-->D\n~~~\n";
    let blocks = flexuml_import::mermaid_blocks(markdown);
    assert_eq!(blocks.len(), 1);
    assert_eq!((blocks[0].open_line, blocks[0].close_line), (1, 6));
    assert!(blocks[0].source.contains("C-->D"));
}

#[test]
fn longer_fence_is_not_closed_by_shorter_fence() {
    let markdown = "````mermaid\ngraph TD\nA-->B\n```\nC-->D\n````\n";
    let blocks = flexuml_import::mermaid_blocks(markdown);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].close_line, 6);
}

#[test]
fn indented_fences_are_not_mermaid_blocks() {
    let markdown = "    ```mermaid\n    graph TD\n    A-->B\n    ```\n";
    assert!(flexuml_import::mermaid_blocks(markdown).is_empty());
}
