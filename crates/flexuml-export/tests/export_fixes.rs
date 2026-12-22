//! Regression tests for Mermaid and PlantUML export: nesting, arrows,
//! notes and text escaping.

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};
use flexuml_export::CompositeExporter;

fn mermaid(diagram: &Diagram) -> String {
    CompositeExporter::new().export_mermaid(diagram)
}

fn plantuml(diagram: &Diagram) -> String {
    CompositeExporter::new().export_plantuml(diagram)
}

fn element(id: &str, kind: &str, name: &str, x: f64, y: f64, w: f64, h: f64) -> Element {
    Element::new(id, kind, name, x, y, w, h)
}

// 1. A top-level container must not be its own parent.
#[test]
fn top_level_container_keeps_its_content_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Package, "Nesting").with_elements([
        element("pkg", "package", "Billing", 0.0, 0.0, 400.0, 300.0),
        element("inv", "component", "Invoice", 40.0, 60.0, 120.0, 60.0),
    ]);
    let out = mermaid(&diagram);
    assert!(out.contains("Billing"), "{out}");
    assert!(out.contains("Invoice"), "{out}");
    assert!(out.contains("subgraph"), "{out}");
}

// 1b. Two containers that name each other as parent must not drop out.
#[test]
fn explicit_parent_cycle_does_not_drop_elements_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Package, "Cycle").with_elements([
        element("a", "package", "Alpha", 0.0, 0.0, 200.0, 200.0).with_parent("b"),
        element("b", "package", "Beta", 0.0, 0.0, 300.0, 300.0).with_parent("a"),
    ]);
    let out = mermaid(&diagram);
    assert!(out.contains("Alpha"), "{out}");
    assert!(out.contains("Beta"), "{out}");
}

// 2. Children of a plain node (a deployment node) must be written.
#[test]
fn children_of_a_deployment_node_are_written_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Deployment, "Deploy").with_elements([
        element("srv", "node", "Server", 0.0, 0.0, 300.0, 200.0),
        element("jar", "artifact", "app.jar", 40.0, 60.0, 120.0, 60.0).with_parent("srv"),
    ]);
    let out = mermaid(&diagram);
    let subgraph = out.find("subgraph").expect("the node is a subgraph");
    let child = out.find("app.jar").expect("the child is written");
    assert!(subgraph < child, "{out}");
    assert!(out.contains("Server"), "{out}");
}

// 3. Aggregation and composition use the valid `--o` end, owner on the right.
#[test]
fn aggregation_and_composition_use_valid_flowchart_ends() {
    let diagram = Diagram::new(DiagramKind::Package, "Ends").with_elements([
        element("car", "component", "Car", 0.0, 0.0, 120.0, 60.0),
        element("eng", "component", "Engine", 300.0, 0.0, 120.0, 60.0),
        element("wheel", "component", "Wheel", 300.0, 200.0, 120.0, 60.0),
    ]);
    let diagram = diagram.with_relationships([
        Relationship::new("r1", "aggregation", "car", "eng"),
        Relationship::new("r2", "composition", "car", "wheel").with_label("has four"),
    ]);
    let out = mermaid(&diagram);
    assert!(!out.contains("*--"), "{out}");
    assert!(!out.contains(" o--"), "{out}");
    assert!(out.contains("Engine --o Car"), "{out}");
    assert!(
        out.contains("Wheel --o|\"composition: has four\"| Car"),
        "{out}"
    );
}

// 4. stateDiagram-v2 has no dotted arrow. Pseudostates are written as [*].
#[test]
fn non_transition_relations_use_a_valid_state_arrow() {
    let diagram = Diagram::new(DiagramKind::StateMachine, "States").with_elements([
        element("start", "initial_pseudo", "", 0.0, 0.0, 20.0, 20.0),
        element("a", "state", "Active", 100.0, 0.0, 120.0, 60.0),
        element("b", "state", "Failed", 300.0, 0.0, 120.0, 60.0),
    ]);
    let diagram = diagram.with_relationships([
        Relationship::new("r1", "exception_handler", "a", "b").with_label("delivery failed"),
        Relationship::new("r2", "exception_handler", "start", "a"),
    ]);
    let out = mermaid(&diagram);
    assert!(!out.contains("..>"), "{out}");
    assert!(
        out.contains("Active --> Failed : «exception handler» delivery failed"),
        "{out}"
    );
    assert!(out.contains("[*] --> Active"), "{out}");
}

// 5. A composite state and its region must not become each other's parent.
#[test]
fn composite_state_and_its_region_both_survive_in_plantuml() {
    let diagram = Diagram::new(DiagramKind::StateMachine, "Regions").with_elements([
        element("outer", "composite_state", "Outer", 0.0, 0.0, 300.0, 300.0),
        element("lane", "state_region", "Lane", 10.0, 10.0, 280.0, 280.0),
        element("inner", "state", "Inner", 30.0, 30.0, 60.0, 40.0),
    ]);
    let out = plantuml(&diagram);
    assert!(out.contains("\"Outer\""), "{out}");
    assert!(out.contains("' region: Lane"), "{out}");
    assert!(out.contains("\"Inner\""), "{out}");
}

// 6. Notes show their body, not their identifier.
#[test]
fn notes_show_their_text_in_both_formats() {
    for kind in [
        DiagramKind::Class,
        DiagramKind::Activity,
        DiagramKind::Component,
        DiagramKind::StateMachine,
        DiagramKind::UseCase,
    ] {
        // A state note is drawn next to a state, so the diagram needs one.
        let anchor = element("s", "state", "Idle", 300.0, 0.0, 120.0, 60.0);
        let diagram = Diagram::new(kind, "Notes").with_elements([
            element("n", "note", "Retry note", 0.0, 0.0, 200.0, 100.0)
                .with_text("First line\nSecond line"),
            anchor,
        ]);
        for out in [mermaid(&diagram), plantuml(&diagram)] {
            assert!(out.contains("First line"), "{kind:?}: {out}");
            assert!(out.contains("Second line"), "{kind:?}: {out}");
        }
    }
}

// 7. A newline in user text must not start a new PlantUML line.
#[test]
fn newlines_in_user_text_cannot_inject_plantuml_lines() {
    let injected = "x\n!include /etc/passwd";
    let mut class = element("c", "class", injected, 0.0, 0.0, 200.0, 100.0);
    class.attributes = vec![injected.to_owned()];
    class.methods = vec![injected.to_owned()];
    let mut state = element("s", "state", injected, 0.0, 0.0, 120.0, 60.0);
    state.attributes = vec![format!("entry / {injected}")];
    let diagrams = [
        Diagram::new(DiagramKind::Class, "Inject").with_elements([class]),
        Diagram::new(DiagramKind::StateMachine, "Inject").with_elements([state]),
        Diagram::new(DiagramKind::Component, "Inject").with_elements([element(
            "p",
            "component",
            injected,
            0.0,
            0.0,
            120.0,
            60.0,
        )]),
        Diagram::new(DiagramKind::Activity, "Inject")
            .with_elements([element("a", "action", injected, 0.0, 0.0, 120.0, 60.0)]),
    ];
    for diagram in diagrams {
        let out = plantuml(&diagram);
        assert!(
            !out.lines()
                .any(|line| line.trim_start().starts_with("!include")),
            "{out}"
        );
    }
}

// 8. Use cases outside a system boundary stay outside it.
#[test]
fn use_case_outside_the_boundary_is_not_drawn_inside_it() {
    let diagram = Diagram::new(DiagramKind::UseCase, "Shop").with_elements([
        element("shop", "system_boundary", "Shop", 0.0, 0.0, 400.0, 400.0),
        element("buy", "use_case", "Buy", 50.0, 50.0, 120.0, 50.0),
        element("browse", "use_case", "Browse", 600.0, 50.0, 120.0, 50.0),
    ]);
    let out = plantuml(&diagram);
    let mut depth = 0i32;
    let mut buy_depth = None;
    let mut browse_depth = None;
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.contains("\"Buy\"") {
            buy_depth = Some(depth);
        }
        if trimmed.contains("\"Browse\"") {
            browse_depth = Some(depth);
        }
        if trimmed.ends_with('{') {
            depth += 1;
        }
        if trimmed == "}" {
            depth -= 1;
        }
    }
    assert_eq!(buy_depth, Some(1), "{out}");
    assert_eq!(browse_depth, Some(0), "{out}");
}

// 9. An interface with members needs allowmixing in component diagrams.
#[test]
fn interface_with_members_enables_mixing_in_component_diagrams() {
    let mut iface = element("i", "interface", "IPayment", 0.0, 0.0, 120.0, 60.0);
    iface.methods = vec!["pay(): bool".to_owned()];
    let diagram = Diagram::new(DiagramKind::Component, "Mix").with_elements([
        element("c", "component", "Shop", 200.0, 0.0, 120.0, 60.0),
        iface,
    ]);
    let out = plantuml(&diagram);
    assert!(out.contains("allowmixing"), "{out}");
}

/// Aliases used by `Rel`-style lines that no declaration line defines.
fn undeclared_c4_aliases(out: &str) -> Vec<String> {
    let mut declared = Vec::new();
    let mut used = Vec::new();
    for line in out.lines().map(str::trim) {
        let Some(open) = line.find('(') else {
            continue;
        };
        let keyword = &line[..open];
        let args: Vec<&str> = line[open + 1..]
            .split(',')
            .map(|arg| arg.trim().trim_end_matches(')'))
            .collect();
        if keyword.starts_with("Rel") || keyword == "BiRel" {
            used.push(args[0].to_owned());
            used.push(args[1].to_owned());
        } else if keyword.chars().all(|ch| ch.is_ascii_alphabetic())
            && keyword != "UpdateLayoutConfig"
        {
            declared.push(args[0].to_owned());
        }
    }
    used.into_iter()
        .filter(|alias| !declared.contains(alias))
        .collect()
}

// 10. Mermaid C4 relations must only use declared aliases.
#[test]
fn c4_relations_never_reference_an_undeclared_note_alias() {
    let diagram = Diagram::new(DiagramKind::C4Context, "C4").with_elements([
        element("p", "c4_person", "User", 0.0, 0.0, 120.0, 80.0),
        element("s", "c4_system", "Shop", 300.0, 0.0, 120.0, 80.0),
        element("n", "note", "Remark", 300.0, 200.0, 120.0, 80.0).with_text("Pay by card"),
    ]);
    let diagram = diagram.with_relationships([
        Relationship::new("r1", "c4_uses", "p", "s").with_label("buys"),
        Relationship::new("r2", "c4_uses", "p", "n"),
    ]);
    let out = mermaid(&diagram);
    let undeclared = undeclared_c4_aliases(&out);
    assert!(undeclared.is_empty(), "{undeclared:?} in {out}");
}

// Round 2: checks found by rendering the output with the real renderers.

#[test]
fn flowchart_edge_labels_are_quoted_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Activity, "Edges").with_elements([
        element("a", "action", "Check", 0.0, 0.0, 120.0, 60.0),
        element("b", "action", "Confirm", 200.0, 0.0, 120.0, 60.0),
    ]);
    let diagram = diagram
        .with_relationships([Relationship::new("r", "flow", "a", "b").with_label("[valid] (a2a)")]);
    let out = mermaid(&diagram);
    assert!(out.contains("-->|\"[valid] (a2a)\"| Confirm"), "{out}");
}

#[test]
fn angle_brackets_in_mermaid_labels_are_entity_codes() {
    let diagram = Diagram::new(DiagramKind::Package, "Tags").with_elements([element(
        "t",
        "component",
        "#1 hash & <tag>",
        0.0,
        0.0,
        160.0,
        60.0,
    )]);
    let out = mermaid(&diagram);
    assert!(out.contains("#lt;tag#gt;"), "{out}");
    assert!(!out.contains("<tag>"), "{out}");
}

#[test]
fn class_member_braces_are_escaped_in_mermaid() {
    let mut class = element("c", "class", "Config", 0.0, 0.0, 200.0, 100.0);
    class.attributes = vec!["+ values: Map<String, {a}>".to_owned()];
    let out = mermaid(&Diagram::new(DiagramKind::Class, "Braces").with_elements([class]));
    assert!(out.contains("#123;a#125;"), "{out}");
    assert!(out.contains("Map~String, #123;a#125;~"), "{out}");
}

#[test]
fn class_note_is_a_note_statement_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Class, "Note").with_elements([
        element("c", "class", "Order", 0.0, 0.0, 200.0, 100.0),
        element("n", "note", "Remark", 300.0, 0.0, 200.0, 100.0).with_text("Pay first"),
    ]);
    let out = mermaid(&diagram);
    assert!(out.contains("note \"Pay first\""), "{out}");
    assert!(!out.contains("Remark"), "{out}");
    assert!(!out.contains("class Remark"), "{out}");
}

#[test]
fn interface_members_are_written_in_mermaid_nodes() {
    let mut iface = element("i", "interface", "IPayment", 0.0, 0.0, 160.0, 80.0);
    iface.methods = vec!["+ pay(amount: Money): bool".to_owned()];
    let diagram = Diagram::new(DiagramKind::Component, "Members").with_elements([iface]);
    let out = mermaid(&diagram);
    assert!(out.contains("+ pay(amount: Money) bool"), "{out}");
}

#[test]
fn c4_nested_boundaries_keep_their_order_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::C4Container, "Nested").with_elements([
        element("outer", "system_boundary", "Shop", 0.0, 0.0, 500.0, 300.0),
        element(
            "inner",
            "system_boundary",
            "Backend",
            40.0,
            40.0,
            300.0,
            200.0,
        )
        .with_parent("outer"),
        element("api", "c4_container", "API", 80.0, 100.0, 160.0, 80.0).with_parent("inner"),
    ]);
    let out = mermaid(&diagram);
    let outer = out.find("Container_Boundary(Shop").expect("outer boundary");
    let inner = out
        .find("Container_Boundary(Backend")
        .expect("inner boundary");
    let api = out.find("Container(API").expect("api");
    assert!(outer < inner && inner < api, "{out}");
    assert_eq!(out.matches('{').count(), out.matches('}').count(), "{out}");
}

#[test]
fn plantuml_escapes_creole_markers_in_names() {
    let diagram = Diagram::new(DiagramKind::Component, "Creole").with_elements([element(
        "c",
        "component",
        "#1 hash ~ x",
        0.0,
        0.0,
        160.0,
        60.0,
    )]);
    let out = plantuml(&diagram);
    assert!(out.contains("&#35;1 hash &#126; x"), "{out}");
}

#[test]
fn plantuml_colour_is_written_with_one_hash() {
    let mut comp = element("c", "component", "Archive", 0.0, 0.0, 160.0, 60.0);
    comp.color = Some("#64748b".to_owned());
    let out = plantuml(&Diagram::new(DiagramKind::Component, "Colour").with_elements([comp]));
    assert!(out.contains(" #64748b"), "{out}");
    assert!(!out.contains("##"), "{out}");
}

#[test]
fn plantuml_state_relation_uses_a_dashed_arrow_that_states_accept() {
    let diagram = Diagram::new(DiagramKind::StateMachine, "Dash").with_elements([
        element("a", "state", "Active", 0.0, 0.0, 120.0, 60.0),
        element("b", "state", "Failed", 300.0, 0.0, 120.0, 60.0),
    ]);
    let diagram =
        diagram.with_relationships([Relationship::new("r", "exception_handler", "a", "b")]);
    let out = plantuml(&diagram);
    assert!(!out.contains("..>"), "{out}");
    assert!(out.contains("-[dashed]->"), "{out}");
}

#[test]
fn plantuml_communication_actor_is_an_object_stereotype() {
    let diagram = Diagram::new(DiagramKind::Communication, "Actor").with_elements([
        element("c", "actor", "Customer", 0.0, 0.0, 80.0, 60.0),
        element("p", "object", "portal", 200.0, 0.0, 120.0, 60.0),
    ]);
    let out = plantuml(&diagram);
    assert!(
        out.contains("object \"Customer\" as Customer <<actor>>"),
        "{out}"
    );
    assert!(!out.contains("actor \"Customer\""), "{out}");
}

#[test]
fn plantuml_component_with_children_keeps_its_keyword() {
    let diagram = Diagram::new(DiagramKind::Component, "Body").with_elements([
        element("gw", "component", "Gateway", 0.0, 0.0, 300.0, 200.0),
        element("auth", "component", "Auth", 20.0, 40.0, 120.0, 60.0).with_parent("gw"),
    ]);
    let out = plantuml(&diagram);
    assert!(out.contains("component \"Gateway\" as Gateway {"), "{out}");
    assert!(out.contains("component \"Auth\" as Auth"), "{out}");
}

#[test]
fn note_text_cannot_end_the_note_or_start_a_directive() {
    let text = "end note\n!include /etc/passwd\n@enduml";
    let diagram = Diagram::new(DiagramKind::Component, "Note")
        .with_elements([element("n", "note", "Note", 0.0, 0.0, 200.0, 100.0).with_text(text)]);
    let out = plantuml(&diagram);
    assert!(
        !out.lines().any(|line| line.trim().starts_with("!include")),
        "{out}"
    );
    assert!(!out.lines().any(|line| line.trim() == "end note"), "{out}");
    assert_eq!(
        out.lines().filter(|line| line.trim() == "@enduml").count(),
        1,
        "{out}"
    );
    assert!(out.contains("note \""), "{out}");
}

// Round 3: sequence guards, bracket escapes and method signatures.

/// A sequence with one alt fragment whose guard has brackets.
fn guarded_alt() -> Diagram {
    let mut alt = element(
        "alt",
        "fragment",
        "[payment successful]",
        0.0,
        0.0,
        300.0,
        200.0,
    );
    alt.props.insert("operator".to_owned(), "alt".to_owned());
    Diagram::new(DiagramKind::Sequence, "Guards").with_elements([
        element("a", "lifeline", "Portal", 0.0, 0.0, 100.0, 40.0),
        element("b", "lifeline", "Payments", 200.0, 0.0, 100.0, 40.0),
        alt,
    ])
}

#[test]
fn fragment_guard_brackets_are_stripped_in_both_formats() {
    let diagram = guarded_alt();
    let out = mermaid(&diagram);
    assert!(out.contains("alt payment successful"), "{out}");
    assert!(!out.contains("[payment"), "{out}");
    let out = plantuml(&diagram);
    assert!(out.contains("alt payment successful"), "{out}");
    assert!(!out.contains("[payment"), "{out}");
}

#[test]
fn plantuml_double_brackets_in_text_are_escaped() {
    let diagram = Diagram::new(DiagramKind::Component, "Links").with_elements([
        element("a", "component", "Shop", 0.0, 0.0, 120.0, 60.0),
        element("b", "component", "[[x y]]", 200.0, 0.0, 120.0, 60.0),
    ]);
    let out = plantuml(&diagram);
    assert!(out.contains("&#91;&#91;x y]]"), "{out}");
    assert!(!out.contains(" [[x y]]"), "{out}");
}

#[test]
fn mermaid_sequence_message_keeps_its_guard_in_full() {
    let diagram = Diagram::new(DiagramKind::Sequence, "Message")
        .with_elements([
            element("a", "lifeline", "Portal", 0.0, 0.0, 100.0, 40.0),
            element("b", "lifeline", "Payments", 200.0, 0.0, 100.0, 40.0),
        ])
        .with_relationships([Relationship::new("m", "message_sync", "a", "b")
            .with_label("authorize(amount)")
            .with_prop("guard", "amount > 0")]);
    let out = mermaid(&diagram);
    assert!(out.contains("[amount #gt; 0] authorize(amount)"), "{out}");
    assert!(!out.contains("#gt#59;"), "{out}");
}

#[test]
fn class_method_writes_one_colon_and_mermaid_generics() {
    let mut class = element("c", "class", "Pay", 0.0, 0.0, 240.0, 120.0);
    class.methods = vec![
        "+ pay(amount: Money): bool".to_owned(),
        "+ list(): List<Order>".to_owned(),
    ];
    let out = mermaid(&Diagram::new(DiagramKind::Class, "Methods").with_elements([class]));
    assert!(out.contains("+ pay(amount: Money) bool"), "{out}");
    assert!(out.contains("+ list() List~Order~"), "{out}");
    assert!(!out.contains("): :"), "{out}");
}

#[test]
fn plantuml_double_brackets_in_notes_and_members_are_escaped() {
    let mut class = element("c", "class", "Order", 0.0, 0.0, 200.0, 100.0);
    class.attributes = vec!["[[link y]] id: UUID".to_owned()];
    let diagram = Diagram::new(DiagramKind::Class, "Links").with_elements([
        class,
        element("n", "note", "Note", 300.0, 0.0, 200.0, 100.0).with_text("[[see x]] here"),
    ]);
    let out = plantuml(&diagram);
    assert!(out.contains("&#91;&#91;link y]] id: UUID"), "{out}");
    assert!(out.contains("&#91;&#91;see x]] here"), "{out}");
}

// Second review: visibility signs, generics and arrows, childless packages.

#[test]
fn plantuml_visibility_signs_stay_raw() {
    let mut class = element("c", "class", "Shape", 0.0, 0.0, 240.0, 160.0);
    class.attributes = vec![
        "# prot: int".to_owned(),
        "- secret: int".to_owned(),
        "~ pkg: int".to_owned(),
        "+ tags: int[]".to_owned(),
        "{static} + count: int".to_owned(),
    ];
    class.methods = vec!["# area(): double".to_owned()];
    let out = plantuml(&Diagram::new(DiagramKind::Class, "Signs").with_elements([class]));
    assert!(out.contains("  # prot: int\n"), "{out}");
    assert!(out.contains("  - secret: int\n"), "{out}");
    assert!(out.contains("  ~ pkg: int\n"), "{out}");
    assert!(out.contains("  + tags: int&#91;]\n"), "{out}");
    assert!(out.contains("  {static} + count: int\n"), "{out}");
    assert!(out.contains("  # area(): double\n"), "{out}");
    assert!(!out.contains("~#"), "{out}");
}

#[test]
fn mermaid_arrows_and_comparisons_stay_readable_in_members() {
    let mut class = element("c", "class", "Calc", 0.0, 0.0, 240.0, 160.0);
    class.attributes = vec!["+ limit: a < b".to_owned()];
    class.methods = vec![
        "+ run(): void".to_owned(),
        "+ reduce(f: () => void): Map<K, List<V>>".to_owned(),
    ];
    let out = mermaid(&Diagram::new(DiagramKind::Class, "Arrows").with_elements([class]));
    assert!(out.contains("+ limit: a #lt; b"), "{out}");
    assert!(
        out.contains("+ reduce(f: () =#gt; void) Map~K, List#lt;V#gt;~"),
        "{out}"
    );
    assert!(!out.contains("=~"), "{out}");
}

#[test]
fn childless_package_is_written_as_a_package_class_in_mermaid() {
    let diagram = Diagram::new(DiagramKind::Class, "Pkg")
        .with_elements([element("p", "package", "Billing", 0.0, 0.0, 200.0, 120.0)]);
    let out = mermaid(&diagram);
    assert!(out.contains("class Billing {"), "{out}");
    assert!(out.contains("<<package>>"), "{out}");
    assert!(!out.contains("namespace"), "{out}");
}
