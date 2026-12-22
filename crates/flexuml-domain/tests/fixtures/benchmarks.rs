//! Synthetic layout benchmark fixtures.
//!
//! Only generic names are used (app, core, plugins, Service, Engine, Store...).
//! Every element starts unplaced: x = y = 0, catalogue default sizes and no
//! waypoints, so the engine under test has to lay the diagram out itself.
//! The same builders generate the committed `.md` files in
//! `tests/fixtures/benchmarks/`.

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

pub struct Fixture {
    pub name: &'static str,
    pub diagram: Diagram,
}

pub fn all() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "large-compound",
            diagram: large_compound(),
        },
        Fixture {
            name: "medium",
            diagram: medium(),
        },
        Fixture {
            name: "flat-dense",
            diagram: flat_dense(),
        },
        Fixture {
            name: "chain",
            diagram: chain(),
        },
        Fixture {
            name: "hub-packages",
            diagram: hub_packages(),
        },
    ]
}

fn unplaced(id: &str, kind: &str, name: &str, parent: Option<&str>) -> Element {
    let mut element = Element::with_catalog_size(id, kind, name, 0.0, 0.0);
    element.parent = parent.map(str::to_owned);
    element
}

fn edge(id: &str, kind: &str, from: &str, to: &str, label: Option<&str>) -> Relationship {
    let relationship = Relationship::new(id, kind, from, to);
    match label {
        Some(text) => relationship.with_label(text),
        None => relationship,
    }
}

const TOP_PACKAGES: [&str; 16] = [
    "app",
    "core",
    "plugins",
    "gateway",
    "store",
    "registry",
    "auth",
    "orders",
    "billing",
    "catalog",
    "telemetry",
    "scheduler",
    "ui",
    "search",
    "queue",
    "audit",
];

/// Nested sub-packages: (parent package, sub-package name). `core/engine`
/// hosts the hub component `engine`.
const SUB_PACKAGES: [(&str, &str); 6] = [
    ("core", "engine"),
    ("plugins", "vendor_a"),
    ("store", "cache"),
    ("app", "views"),
    ("orders", "pricing"),
    ("billing", "invoices"),
];

const COMPONENT_BASES: [&str; 6] = [
    "Service", "Store", "Registry", "Gateway", "Adapter", "Worker",
];

/// About 90 elements: 16 packages, 6 nested packages, 54 components, 12
/// interfaces and one note. The hub `engine` has fan-in of 10 and 12
/// interfaces carry realizations.
pub fn large_compound() -> Diagram {
    let mut elements = Vec::new();
    for (index, pkg) in TOP_PACKAGES.iter().enumerate() {
        elements.push(unplaced(pkg, "package", &title_case(pkg), None));
        for k in 0..3 {
            let base = COMPONENT_BASES[(index + k) % COMPONENT_BASES.len()];
            elements.push(unplaced(
                &format!("{pkg}_c{k}"),
                "component",
                &format!("{base} {k}"),
                Some(pkg),
            ));
        }
    }
    for (parent, sub) in SUB_PACKAGES {
        let sub_id = format!("{parent}_{sub}");
        elements.push(unplaced(&sub_id, "package", sub, Some(parent)));
        if sub == "engine" {
            elements.push(unplaced("engine", "component", "Engine", Some(&sub_id)));
        } else {
            elements.push(unplaced(
                &format!("{sub_id}_svc"),
                "component",
                "Service",
                Some(&sub_id),
            ));
        }
    }
    for (i, pkg) in TOP_PACKAGES.iter().take(12).enumerate() {
        elements.push(unplaced(
            &format!("iport_{:02}", i + 1),
            "interface",
            &format!("IPort{:02}", i + 1),
            Some(pkg),
        ));
    }
    elements.push(unplaced(
        "note_1",
        "note",
        "Hot path: keep latency low",
        None,
    ));

    let mut relationships = Vec::new();
    let mut next = counter();
    for pkg in TOP_PACKAGES.iter().take(10) {
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c0"),
            "engine",
            Some("rpc"),
        ));
    }
    for (i, pkg) in TOP_PACKAGES.iter().take(12).enumerate() {
        relationships.push(edge(
            &next(),
            "realization",
            &format!("{pkg}_c1"),
            &format!("iport_{:02}", i + 1),
            None,
        ));
    }
    for (i, pkg) in TOP_PACKAGES.iter().enumerate() {
        let label = if i % 2 == 0 { "sql" } else { "evt" };
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c0"),
            &format!("{pkg}_c1"),
            Some(label),
        ));
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c1"),
            &format!("{pkg}_c2"),
            Some("bus"),
        ));
    }
    for (parent, sub) in SUB_PACKAGES.iter().filter(|(_, s)| *s != "engine") {
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{parent}_c2"),
            &format!("{parent}_{sub}_svc"),
            Some("api"),
        ));
    }
    for (i, pkg) in TOP_PACKAGES.iter().enumerate() {
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c2"),
            &format!("{}_c0", TOP_PACKAGES[(i + 5) % TOP_PACKAGES.len()]),
            Some("evt"),
        ));
    }
    for target in ["store_c0", "registry_c0", "queue_c0"] {
        relationships.push(edge(&next(), "dependency", "engine", target, Some("sql")));
    }
    relationships.push(edge(&next(), "association", "note_1", "engine", None));

    Diagram::new(DiagramKind::Component, "Large compound (synthetic)")
        .with_elements(elements)
        .with_relationships(relationships)
}

/// About 30 elements in 5 packages: each package holds 4 components and one
/// interface.
pub fn medium() -> Diagram {
    const PACKAGES: [&str; 5] = ["app", "core", "plugins", "store", "gateway"];
    let mut elements = Vec::new();
    let mut relationships = Vec::new();
    let mut next = counter();
    for (i, pkg) in PACKAGES.iter().enumerate() {
        elements.push(unplaced(pkg, "package", &title_case(pkg), None));
        for (k, base) in COMPONENT_BASES.iter().take(4).enumerate() {
            elements.push(unplaced(
                &format!("{pkg}_c{k}"),
                "component",
                &format!("{base} {k}"),
                Some(pkg),
            ));
        }
        elements.push(unplaced(
            &format!("{pkg}_if"),
            "provided_interface",
            &format!("I{}", title_case(pkg)),
            Some(pkg),
        ));
        for k in 0..3 {
            relationships.push(edge(
                &next(),
                "dependency",
                &format!("{pkg}_c{k}"),
                &format!("{pkg}_c{}", k + 1),
                Some(if k == 0 { "call" } else { "event" }),
            ));
        }
        relationships.push(edge(
            &next(),
            "interface_provided",
            &format!("{pkg}_c1"),
            &format!("{pkg}_if"),
            None,
        ));
        let other = PACKAGES[(i + 1) % PACKAGES.len()];
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c3"),
            &format!("{other}_c0"),
            Some("rpc"),
        ));
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("{pkg}_c0"),
            "app_c0",
            None,
        ));
    }
    Diagram::new(DiagramKind::Component, "Medium (synthetic)")
        .with_elements(elements)
        .with_relationships(relationships)
}

/// 25 classes with no containers and 60 directed relationships.
pub fn flat_dense() -> Diagram {
    const KINDS: [&str; 4] = ["association", "dependency", "aggregation", "usage"];
    let mut elements = Vec::new();
    for i in 0..25 {
        let base = COMPONENT_BASES[i % COMPONENT_BASES.len()];
        elements.push(unplaced(
            &format!("node_{:02}", i),
            "class",
            &format!("{base} {i}"),
            None,
        ));
    }
    let mut relationships = Vec::new();
    let mut next = counter();
    'outer: for i in 0..25 {
        for step in [1, 4, 9] {
            if relationships.len() == 60 {
                break 'outer;
            }
            let from = format!("node_{:02}", i);
            let to = format!("node_{:02}", (i + step) % 25);
            let kind = KINDS[relationships.len() % KINDS.len()];
            relationships.push(edge(&next(), kind, &from, &to, None));
        }
    }
    Diagram::new(DiagramKind::Class, "Flat dense (synthetic)")
        .with_elements(elements)
        .with_relationships(relationships)
}

/// A 24-step dependency chain with a two-step branch hanging off every
/// fifth node.
pub fn chain() -> Diagram {
    let mut elements = Vec::new();
    let mut relationships = Vec::new();
    let mut next = counter();
    for i in 0..24 {
        elements.push(unplaced(
            &format!("step_{:02}", i),
            "component",
            &format!("Stage {i}"),
            None,
        ));
    }
    for i in 0..23 {
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("step_{:02}", i),
            &format!("step_{:02}", i + 1),
            Some(if i % 3 == 0 { "sync" } else { "async" }),
        ));
    }
    for anchor in (0..24).step_by(5) {
        let first = format!("branch_{:02}_a", anchor);
        let second = format!("branch_{:02}_b", anchor);
        elements.push(unplaced(&first, "component", "Adapter", None));
        elements.push(unplaced(&second, "component", "Store", None));
        relationships.push(edge(
            &next(),
            "dependency",
            &format!("step_{:02}", anchor),
            &first,
            Some("fan-out"),
        ));
        relationships.push(edge(&next(), "dependency", &first, &second, None));
    }
    Diagram::new(DiagramKind::Component, "Chain with branches (synthetic)")
        .with_elements(elements)
        .with_relationships(relationships)
}

fn counter() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("r{n:02}")
    }
}

fn title_case(id: &str) -> String {
    id.split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// About 125 elements and 126 relationships: 21 packages (3 nested), hub
/// components with a wide fan-in, interfaces realized from several
/// packages, a package that is reached only by generalizations, cross-package
/// dependencies with labels and three notes. Mirrors the shape of a real
/// component diagram with many packages; every name is generic.
pub fn hub_packages() -> Diagram {
    const PACKAGES: usize = 17;
    let pkg = |i: usize| format!("pkg{:02}", i + 1);
    let leaf = |i: usize, k: usize| format!("pkg{:02}_n{k}", i + 1);
    let count = |i: usize| 4 + i % 3 + usize::from(i < 2);
    let is_iface = |i: usize, k: usize| matches!(i, 3 | 5 | 7 | 9 | 11 | 13) && k == count(i) - 1;
    let mut elements = Vec::new();
    for i in 0..PACKAGES {
        elements.push(unplaced(
            &pkg(i),
            "package",
            &format!("Pkg {}", i + 1),
            None,
        ));
        for k in 0..count(i) {
            let (kind, base) = if is_iface(i, k) {
                ("interface", "IPort")
            } else {
                (
                    "component",
                    COMPONENT_BASES[(i + k) % COMPONENT_BASES.len()],
                )
            };
            elements.push(unplaced(
                &leaf(i, k),
                kind,
                &format!("{base} {i}-{k}"),
                Some(&pkg(i)),
            ));
        }
    }
    for (i, parent) in [(1usize, 1usize), (4, 4), (8, 8)] {
        let sub = format!("sub{i:02}");
        elements.push(unplaced(
            &sub,
            "package",
            &format!("Sub {i}"),
            Some(&pkg(parent)),
        ));
        for k in 0..2 {
            elements.push(unplaced(
                &format!("{sub}_n{k}"),
                "component",
                &format!("Engine {i}-{k}"),
                Some(&sub),
            ));
        }
    }
    elements.push(unplaced("perr", "package", "Errors", None));
    for k in 0..8 {
        elements.push(unplaced(
            &format!("perr_n{k}"),
            "component",
            &format!("Fault {k}"),
            Some("perr"),
        ));
    }
    for k in 0..3 {
        elements.push(unplaced(
            &format!("note{k}"),
            "note",
            "Remark about the design",
            None,
        ));
    }

    let mut relationships = Vec::new();
    let mut next = counter();
    let mut dep = |from: String, to: String, label: Option<&str>| {
        relationships.push(edge(&next(), "dependency", &from, &to, label));
    };
    for i in 0..PACKAGES {
        for k in 0..count(i) - 2 {
            let label = if k == 0 { Some("call") } else { None };
            dep(leaf(i, k), leaf(i, k + 1), label);
        }
    }
    for (i, parent) in [(1usize, 1usize), (4, 4), (8, 8)] {
        let sub = format!("sub{i:02}");
        dep(leaf(parent, 0), format!("{sub}_n0"), Some("api"));
        dep(format!("{sub}_n0"), format!("{sub}_n1"), None);
    }
    for i in 1..14 {
        dep(leaf(i, 0), leaf(0, 0), Some("rpc"));
    }
    for i in 2..12 {
        dep(leaf(i, 1), leaf(14, 0), Some("evt"));
    }
    for i in 0..PACKAGES {
        dep(leaf(i, 2), leaf((i + 5) % PACKAGES, 0), Some("sql"));
    }
    for i in [0usize, 3, 6, 9, 12, 15] {
        dep(leaf(i, 1), leaf(i + 1, 1), Some("bus"));
    }
    let mut more = Vec::new();
    for (n, i) in [3usize, 5, 7, 9, 11, 13].into_iter().enumerate() {
        let target = leaf(i, count(i) - 1);
        more.push(("realization", leaf((i + 1) % PACKAGES, 2), target.clone()));
        more.push(("realization", leaf((i + 3 + n) % PACKAGES, 1), target));
    }
    for i in 2..10 {
        more.push(("generalization", leaf(i, 1), format!("perr_n{}", i % 4)));
    }
    for k in 0..3 {
        more.push(("association", format!("note{k}"), leaf(k * 5, 0)));
    }
    for (kind, from, to) in more {
        relationships.push(edge(&next(), kind, &from, &to, None));
    }
    Diagram::new(DiagramKind::Component, "Hub packages (synthetic)")
        .with_elements(elements)
        .with_relationships(relationships)
}

/// The two stored class models of a commerce platform (a flat one with 69
/// classifiers and 84 relationships, its core with 34 and 35, and the flat
/// one again inside seven packages).
#[allow(dead_code)] // Not every test binary that includes this file reads them.
pub fn commerce() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "commerce-flat",
            diagram: stored(include_str!("benchmarks/commerce-flat.md")),
        },
        Fixture {
            name: "commerce-mid",
            diagram: stored(include_str!("benchmarks/commerce-mid.md")),
        },
        Fixture {
            name: "commerce-pack",
            diagram: stored(include_str!("benchmarks/commerce-pack.md")),
        },
    ]
}

/// Reads the block of a stored class fixture (only the fields these use; the
/// domain tests have no Markdown codec).
#[allow(dead_code)]
fn stored(markdown: &str) -> Diagram {
    let block = markdown
        .split("```flexuml\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("a flexuml block");
    let (elements, relationships) = block
        .split_once("relationships:\n")
        .expect("elements and relationships");
    let mut diagram = Diagram::new(DiagramKind::Class, "Commerce platform");
    let records = |text: &str| -> Vec<Vec<(String, String)>> {
        let mut out: Vec<Vec<(String, String)>> = Vec::new();
        let mut list = String::new();
        for line in text.lines() {
            let value = |v: &str| v.trim().trim_matches('\'').to_owned();
            if let Some(id) = line.strip_prefix("- id: ") {
                out.push(vec![("id".to_owned(), value(id))]);
            } else if let (Some(record), Some(item)) = (out.last_mut(), line.strip_prefix("  - ")) {
                record.push((list.clone(), value(item)));
            } else if let Some(record) = out.last_mut() {
                if let Some((key, v)) = line.trim().split_once(':') {
                    list = key.to_owned();
                    record.push((key.to_owned(), value(v)));
                }
            }
        }
        out
    };
    let get = |record: &[(String, String)], key: &str| {
        record
            .iter()
            .find(|(k, v)| k == key && !v.is_empty())
            .map(|(_, v)| v.clone())
    };
    for record in records(elements) {
        let number = |key: &str| {
            get(&record, key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0)
        };
        let mut element = Element::new(
            get(&record, "id").expect("id"),
            get(&record, "kind").expect("kind").as_str(),
            get(&record, "name").expect("name"),
            0.0,
            0.0,
            number("width"),
            number("height"),
        );
        let members = |key: &str| -> Vec<String> {
            record
                .iter()
                .filter(|(k, v)| k == key && !v.is_empty())
                .map(|(_, v)| v.clone())
                .collect()
        };
        element.attributes = members("attributes");
        element.methods = members("methods");
        element.parent = get(&record, "parent");
        diagram.push_element(element);
    }
    for record in records(relationships) {
        let mut rel = edge(
            &get(&record, "id").expect("id"),
            &get(&record, "kind").expect("kind"),
            &get(&record, "from").expect("from"),
            &get(&record, "to").expect("to"),
            get(&record, "label").as_deref(),
        );
        rel.source_multiplicity = get(&record, "source_multiplicity");
        rel.target_multiplicity = get(&record, "target_multiplicity");
        diagram.push_relationship(rel);
    }
    diagram
}
