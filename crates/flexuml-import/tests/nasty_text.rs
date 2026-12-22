//! Nasty text in every place it can sit: element names, members, relationship
//! labels, notes, guards and stereotypes. Each diagram is exported to Mermaid,
//! imported, and exported again. The second export must equal the first, and
//! every text must come back as it was written.

use flexuml_application::{DiagramImporter, ImportFormat};
use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;
use flexuml_import::MermaidImporter;

/// Every character class the exporter has to escape or pass through.
/// Entity codes typed by the author (`#lt;`, `#59;`) must come back as text.
const NASTY: &str = "a<b> {c} [d] (e) #f; g: h \"i\" 'j' | k & l % m ~n => o -> p x < y \
                     List<T> Map<K, List<V>> int[] #lt; #59; 🚀";
/// A member with generics, an arrow and an array type.
const MEMBER: &str = "+ run(a: List<T>): Map<K, List<V>>";
const ATTRIBUTE: &str = "- tags: int[] #hash; {set} <x>";

fn element(id: &str, kind: &str, name: &str) -> Element {
    Element::new(id, kind, name, 0.0, 0.0, 120.0, 60.0)
}

fn export(diagram: &Diagram) -> String {
    CompositeExporter::new().export_mermaid(diagram)
}

fn import(source: &str, title: &str) -> Diagram {
    let report = MermaidImporter::new()
        .import(source, ImportFormat::Mermaid, title)
        .expect("the export must import");
    assert!(
        report.issues.iter().all(|issue| !issue.fatal),
        "fatal issues: {:?}",
        report.issues
    );
    report
        .diagrams
        .into_iter()
        .next()
        .expect("one diagram")
        .diagram
}

/// Every text field of a diagram, so that a lost or changed text is found.
fn texts(diagram: &Diagram) -> Vec<String> {
    let mut out = Vec::new();
    for element in &diagram.elements {
        out.push(element.name.clone());
        out.extend(element.attributes.iter().cloned());
        out.extend(element.methods.iter().cloned());
        out.extend(element.stereotype.iter().cloned());
    }
    for relationship in &diagram.relationships {
        out.extend(relationship.label.iter().cloned());
    }
    out
}

/// The texts the source wrote, in the form the importer must give back.
/// Members lose nothing. A generic is read back with angle brackets.
fn check_round_trip(diagram: &Diagram, expected: &[&str]) {
    let first = export(diagram);
    let imported = import(&first, &diagram.title);
    let second = export(&imported);
    assert_eq!(
        first, second,
        "second export differs\n--- first\n{first}\n--- second\n{second}"
    );
    let found = texts(&imported);
    for text in expected {
        assert!(
            found.iter().any(|found| found == text),
            "`{text}` does not come back. Imported texts: {found:#?}\n{first}"
        );
    }
}

#[test]
fn class_nasty_text_survives_export_import_export() {
    let mut class = element("order", "class", NASTY);
    class.attributes = vec![ATTRIBUTE.to_owned()];
    class.methods = vec![MEMBER.to_owned()];
    class.stereotype = Some("st<x> #1".to_owned());
    let mut other = element("line", "class", "Line");
    other.attributes = vec!["+ qty: int".to_owned()];
    let mut rel = Relationship::new("r1", "association", "order", "line");
    rel = rel.with_label(NASTY);
    let note = element("n1", "note", "note").with_text(NASTY);
    let diagram = Diagram::new(DiagramKind::Class, "Class nasty")
        .with_elements([class, other, note])
        .with_relationships([rel]);
    check_round_trip(
        &diagram,
        &[NASTY, ATTRIBUTE, MEMBER, "st<x> #1", "+ qty: int"],
    );
}

#[test]
fn sequence_nasty_text_survives_export_import_export() {
    let portal = element("portal", "lifeline", NASTY);
    let pay = element("pay", "lifeline", "Payments");
    let mut alt = element("alt", "fragment", NASTY);
    alt.attributes = vec![NASTY.to_owned()];
    alt.props.insert("operator".to_owned(), "alt".to_owned());
    let rel = Relationship::new("m1", "message_sync", "portal", "pay").with_label(NASTY);
    let note = element("n1", "note", "note").with_text(NASTY);
    let diagram = Diagram::new(DiagramKind::Sequence, "Sequence nasty")
        .with_elements([portal, pay, alt, note])
        .with_relationships([rel]);
    check_round_trip(&diagram, &[NASTY]);
}

#[test]
fn state_nasty_text_survives_export_import_export() {
    let idle = element("idle", "state", NASTY);
    let busy = element("busy", "state", "Busy");
    let rel = Relationship::new("t1", "transition", "idle", "busy").with_label(NASTY);
    let note = element("n1", "note", "note").with_text(NASTY);
    let diagram = Diagram::new(DiagramKind::StateMachine, "State nasty")
        .with_elements([idle, busy, note])
        .with_relationships([rel]);
    check_round_trip(&diagram, &[NASTY]);
}

// Notes are left out here: a flowchart has no note, so the exporter draws one
// as a node, and that node comes back as an action rather than a note.
#[test]
fn flowchart_nasty_text_survives_export_import_export() {
    let start = element("start", "action", NASTY);
    let end = element("end", "action", "Done");
    let rel = Relationship::new("f1", "directed_association", "start", "end").with_label(NASTY);
    let diagram = Diagram::new(DiagramKind::Graph, "Flow nasty")
        .with_elements([start, end])
        .with_relationships([rel]);
    check_round_trip(&diagram, &[NASTY]);
}
