//! Syntax coverage per Mermaid diagram family, malformed input and Markdown
//! handling. Tests go through the public importer port only.

use flexuml_application::{DiagramImporter, ImportFormat, ImportReport};
use flexuml_domain::{DiagramKind, LayoutDirection};
use flexuml_import::MermaidImporter;

fn import(source: &str) -> ImportReport {
    MermaidImporter::new()
        .import(source, ImportFormat::Mermaid, "source")
        .expect("importer must not fail on a Mermaid file")
}

fn single(source: &str) -> flexuml_domain::Diagram {
    let report = import(source);
    assert!(
        report.issues.iter().all(|issue| !issue.fatal),
        "unexpected fatal issues: {:?}",
        report.issues
    );
    assert_eq!(report.diagrams.len(), 1, "one diagram expected");
    report.diagrams.into_iter().next().unwrap().diagram
}

fn element<'a>(diagram: &'a flexuml_domain::Diagram, name: &str) -> &'a flexuml_domain::Element {
    diagram
        .elements
        .iter()
        .find(|element| element.name == name)
        .unwrap_or_else(|| panic!("no element named `{name}` in {:?}", diagram.elements))
}

#[test]
fn flowchart_with_decision_becomes_activity() {
    let diagram = single(
        "flowchart TD\n  A([Start]) --> B{Valid?}\n  B -->|yes| C[Save]\n  B -- no --> D[Reject]\n  C & D --> E((End))",
    );
    assert_eq!(diagram.kind, DiagramKind::Activity);
    assert_eq!(element(&diagram, "Valid?").kind.as_str(), "decision_node");
    assert_eq!(element(&diagram, "Save").kind.as_str(), "action");
    assert_eq!(element(&diagram, "End").kind.as_str(), "final_node");
    assert_eq!(diagram.relationships.len(), 5, "chained edges and & groups");
    assert!(diagram
        .relationships
        .iter()
        .any(|rel| rel.label.as_deref() == Some("yes")));
    assert!(diagram
        .relationships
        .iter()
        .any(|rel| rel.label.as_deref() == Some("no")));
}

#[test]
fn flowchart_lr_sets_direction_and_plain_graph_kind() {
    let report = import("graph LR\n  A[Web] ==> B(App)\n  B -.-> C[(DB)]\n  B --- D{{Hub}}\n");
    let imported = &report.diagrams[0];
    assert_eq!(imported.direction, Some(LayoutDirection::LeftToRight));
    assert_eq!(imported.diagram.kind, DiagramKind::Graph);
    let db = element(&imported.diagram, "DB");
    assert_eq!(db.props.get("shape").map(String::as_str), Some("database"));
    let rels = &imported.diagram.relationships;
    assert_eq!(rels[0].kind.as_str(), "graph_edge");
    assert_eq!(
        rels[0].props.get("style").map(String::as_str),
        Some("thick")
    );
    assert_eq!(
        rels[1].props.get("style").map(String::as_str),
        Some("dotted")
    );
    assert_eq!(rels[2].kind.as_str(), "graph_link");
}

#[test]
fn flowchart_subgraphs_become_groups_with_parents() {
    let diagram = single(
        "flowchart LR\n  subgraph Backend[Backend services]\n    api[API] --> db[(Store)]\n  end\n  user --> api\n  style api fill:#f9f\n",
    );
    let group = element(&diagram, "Backend services");
    assert_eq!(group.kind.as_str(), "graph_group");
    assert_eq!(
        element(&diagram, "API").parent.as_deref(),
        Some(group.id.as_str())
    );
    assert!(element(&diagram, "user").parent.is_none());
}

#[test]
fn sequence_messages_fragments_and_notes() {
    let diagram = single(
        "sequenceDiagram\n  title Checkout\n  actor C as Customer\n  participant S as Shop\n  C->>+S: place order\n  alt paid\n    S-->>C: receipt\n  else unpaid\n    S-)C: reminder\n  end\n  loop every day\n    S->>S: sync\n  end\n  Note over C,S: happy path\n  S->>-C: done\n",
    );
    assert_eq!(diagram.kind, DiagramKind::Sequence);
    assert_eq!(diagram.title, "Checkout");
    assert_eq!(
        element(&diagram, "Customer").kind.as_str(),
        "actor_lifeline"
    );
    let fragments: Vec<_> = diagram
        .elements
        .iter()
        .filter(|e| e.kind.as_str() == "fragment")
        .collect();
    assert_eq!(fragments.len(), 2);
    let alt = element(&diagram, "paid");
    assert_eq!(alt.props.get("operator").map(String::as_str), Some("alt"));
    assert_eq!(alt.attributes, vec!["paid".to_owned(), "unpaid".to_owned()]);
    let receipt = diagram
        .relationships
        .iter()
        .find(|r| r.label.as_deref() == Some("receipt"))
        .unwrap();
    assert_eq!(receipt.kind.as_str(), "message_reply");
    assert_eq!(
        receipt.props.get("fragment").map(String::as_str),
        Some(alt.id.as_str())
    );
    assert_eq!(receipt.props.get("branch").map(String::as_str), Some("0"));
    let reminder = diagram
        .relationships
        .iter()
        .find(|r| r.label.as_deref() == Some("reminder"))
        .unwrap();
    assert_eq!(reminder.props.get("branch").map(String::as_str), Some("1"));
    assert_eq!(reminder.kind.as_str(), "message_async");
    let order = diagram
        .relationships
        .iter()
        .find(|r| r.label.as_deref() == Some("place order"))
        .unwrap();
    assert_eq!(order.props.get("activate").map(String::as_str), Some("S"));
    assert!(diagram
        .elements
        .iter()
        .any(|e| e.kind.as_str() == "note" && e.name == "happy path"));
}

#[test]
fn sequence_guard_is_split_from_label() {
    let diagram = single("sequenceDiagram\n  A->>B: [amount > 0] authorize(amount)\n");
    let message = &diagram.relationships[0];
    assert_eq!(
        message.props.get("guard").map(String::as_str),
        Some("amount > 0")
    );
    assert_eq!(message.label.as_deref(), Some("authorize(amount)"));
}

#[test]
fn class_diagram_members_annotations_and_relations() {
    let diagram = single(
        "classDiagram\n  class Shape {\n    <<interface>>\n    +area() float\n    -id: int\n  }\n  class Order[\"Customer order\"]\n  Animal <|-- Duck\n  Order \"1\" *-- \"*\" Line : contains\n  Shape ..|> Printable\n  Duck : +swim()\n  Order --> Customer\n",
    );
    assert_eq!(diagram.kind, DiagramKind::Class);
    let shape = element(&diagram, "Shape");
    assert_eq!(shape.kind.as_str(), "interface");
    assert_eq!(shape.methods, vec!["+area(): float".to_owned()]);
    assert_eq!(shape.attributes, vec!["-id: int".to_owned()]);
    assert_eq!(element(&diagram, "Customer order").kind.as_str(), "class");
    let generalization = diagram
        .relationships
        .iter()
        .find(|r| r.kind.as_str() == "generalization")
        .unwrap();
    assert_eq!(diagram.element(&generalization.from).unwrap().name, "Duck");
    assert_eq!(diagram.element(&generalization.to).unwrap().name, "Animal");
    let composition = diagram
        .relationships
        .iter()
        .find(|r| r.kind.as_str() == "composition")
        .unwrap();
    assert_eq!(composition.source_multiplicity.as_deref(), Some("1"));
    assert_eq!(composition.target_multiplicity.as_deref(), Some("*"));
    assert_eq!(composition.label.as_deref(), Some("contains"));
    assert_eq!(
        element(&diagram, "Duck").methods,
        vec!["+swim()".to_owned()]
    );
}

#[test]
fn class_only_objects_become_object_diagram() {
    let diagram =
        single("classDiagram\n  class alice {\n    <<object>>\n    name = \"Alice\"\n  }\n");
    assert_eq!(diagram.kind, DiagramKind::Object);
}

#[test]
fn state_diagram_pseudo_states_composites_and_choices() {
    let diagram = single(
        "stateDiagram-v2\n  state \"Waiting for payment\" as Wait\n  state Choose <<choice>>\n  [*] --> Wait\n  Wait --> Choose : paid [ok]\n  Choose --> Done\n  state Active {\n    [*] --> Idle\n    Idle --> Busy : job\n  }\n  Done --> [*]\n  Wait : entry / lock()\n  note right of Done : archived\n",
    );
    assert_eq!(diagram.kind, DiagramKind::StateMachine);
    assert_eq!(
        element(&diagram, "Waiting for payment").kind.as_str(),
        "state"
    );
    assert_eq!(element(&diagram, "Choose").kind.as_str(), "choice_pseudo");
    assert_eq!(element(&diagram, "Active").kind.as_str(), "composite_state");
    let idle = element(&diagram, "Idle");
    assert_eq!(
        idle.parent.as_deref(),
        Some(element(&diagram, "Active").id.as_str())
    );
    assert_eq!(
        element(&diagram, "Waiting for payment").attributes,
        vec!["entry / lock()".to_owned()]
    );
    assert!(diagram
        .elements
        .iter()
        .any(|e| e.kind.as_str() == "initial_pseudo"));
    assert!(diagram
        .elements
        .iter()
        .any(|e| e.kind.as_str() == "final_state"));
    assert!(diagram
        .elements
        .iter()
        .any(|e| e.kind.as_str() == "note" && e.name == "archived"));
}

#[test]
fn c4_context_container_and_relations() {
    let diagram = single(
        "C4Container\n  title Shop\n  Person(customer, \"Customer\", \"Buys things\")\n  System_Boundary(shop, \"Shop\") {\n    Container(web, \"Web app\", \"React\", \"UI\")\n    ContainerDb(db, \"Orders DB\", \"PostgreSQL\", \"Stores orders\")\n  }\n  System_Ext(pay, \"Payments\")\n  Rel(customer, web, \"Uses\", \"HTTPS\")\n  Rel(web, db, \"Reads\")\n  Rel(web, pay, \"Charges\")\n",
    );
    assert_eq!(diagram.kind, DiagramKind::C4Container);
    assert_eq!(diagram.title, "Shop");
    assert_eq!(element(&diagram, "Orders DB").kind.as_str(), "c4_database");
    assert_eq!(
        element(&diagram, "Orders DB")
            .props
            .get("technology")
            .map(String::as_str),
        Some("PostgreSQL")
    );
    assert_eq!(
        element(&diagram, "Web app").parent.as_deref(),
        Some(element(&diagram, "Shop").id.as_str())
    );
    assert_eq!(
        element(&diagram, "Payments").kind.as_str(),
        "c4_external_system"
    );
    assert_eq!(diagram.relationships.len(), 3);
}

#[test]
fn front_matter_title_is_used() {
    let report = import("---\ntitle: Release flow\n---\nflowchart LR\n  A --> B\n");
    assert_eq!(report.diagrams[0].diagram.title, "Release flow");
}

#[test]
fn unsupported_types_and_malformed_blocks_are_fatal_issues_with_line_numbers() {
    let report = import("erDiagram\n  CUSTOMER ||--o{ ORDER : places\n");
    assert!(report.diagrams.is_empty());
    assert!(report.issues[0].fatal);
    assert_eq!(report.issues[0].line, 1);
    assert!(report.issues[0].message.contains("entity-relationship"));

    let report = import("flowchart LR\n  A[unclosed --> B\n");
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].line, 2);

    let report = import("sequenceDiagram\n  alt yes\n  A->>B: hi\n");
    assert_eq!(report.issues.len(), 1);
    assert!(report.issues[0].message.contains("never closed"));

    let report = import("pie\n  title Pets\n");
    assert!(report.issues[0].message.contains("unsupported"));
}

#[test]
fn unknown_statements_are_warnings_not_failures() {
    let report = import("flowchart TD\n  A --> B\n  linkStyle 0 stroke:#f00\n  click A callback\n");
    assert_eq!(report.diagrams.len(), 1);
    assert_eq!(report.issues.len(), 2);
    assert!(report.issues.iter().all(|issue| !issue.fatal));
}

#[test]
fn truncated_input_never_panics() {
    let sources = [
        "flowchart TD\n  subgraph S[x\n    A[(a) --> B((b)) ==> C{c}\n  end\n",
        "sequenceDiagram\n  participant A as \"x\n  A->>+B: a [b\n  alt\n  end\n  end\n",
        "classDiagram\n  class X {\n    +a(\n  X \"1\" <|-- \n  X : \n",
        "stateDiagram-v2\n  state X {\n  [*] -->\n  --\n  }\n  }\n",
        "C4Context\n  Rel(a\n  System_Boundary(b, \"x\") {\n",
    ];
    for source in sources {
        for cut in 0..=source.len() {
            if source.is_char_boundary(cut) {
                let _ = import(&source[..cut]);
            }
        }
    }
}

#[test]
fn markdown_blocks_are_imported_with_headings_and_partial_success() {
    let markdown = "# Architecture\n\nIntro text.\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n## Sequence\n\n```mermaid\nsequenceDiagram\n  A->>B: hi\n```\n\n```rust\n# not a heading\nfn main() {}\n```\n\n## Broken\n\n```mermaid\npie\n```\n";
    let report = MermaidImporter::new()
        .import(markdown, ImportFormat::MermaidMarkdown, "guide")
        .unwrap();
    let labels: Vec<&str> = report.diagrams.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(labels, vec!["Architecture", "Sequence"]);
    assert_eq!(report.diagrams[0].diagram.title, "Architecture");
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].block, "Broken");
    assert_eq!(report.issues[0].line, 25);
    assert!(report.issues[0].fatal);
}

#[test]
fn markdown_without_mermaid_is_an_error() {
    let error = MermaidImporter::new()
        .import("# just text\n", ImportFormat::MermaidMarkdown, "x")
        .unwrap_err();
    assert!(error.to_string().contains("no ```mermaid"));
}

#[test]
fn markdown_untitled_blocks_get_numbered_labels() {
    let markdown =
        "```mermaid\nflowchart TD\n  A --> B\n```\n```mermaid\nflowchart TD\n  C --> D\n```\n";
    let report = MermaidImporter::new()
        .import(markdown, ImportFormat::MermaidMarkdown, "notes")
        .unwrap();
    let labels: Vec<&str> = report.diagrams.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(labels, vec!["notes diagram 1", "notes diagram 2"]);
}
