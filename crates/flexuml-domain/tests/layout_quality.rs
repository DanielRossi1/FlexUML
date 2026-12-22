//! Layout quality benchmark: runs `auto_layout` on synthetic fixtures and
//! reports the metrics from `layout::metrics`.
//!
//! * `cargo test -p flexuml-domain --test layout_quality -- --nocapture`
//!   prints the metrics table.
//! * `FLEXUML_WRITE_BASELINE=1 cargo test ...` rewrites
//!   `tests/layout_quality_baseline.json` with the current numbers.
//!
//! Only hard invariants are asserted (determinism, finite geometry, no
//! blocking issue kinds beyond the known baseline, container looseness
//! detection). Quality numbers are reported, not asserted.

#[path = "fixtures/benchmarks.rs"]
mod benchmarks;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use flexuml_domain::layout::metrics::{layout_metrics, LayoutMetrics};
use flexuml_domain::{
    auto_layout, check_layout, Diagram, Element, LayoutDirection, LayoutIssueKind, LayoutOptions,
};

/// Blocking issue ids the baseline engine leaves behind, per fixture. New
/// blocking kinds fail the test; a fixture that improves should shrink this list.
///
/// Known trade-off: flat-dense (a ring with chords) has more crossings than
/// the previous engine (118 vs 107) but no blocking issue; no layered
/// candidate reaches both.
const KNOWN_BASELINE_BLOCKING: &[(&str, &[&str])] = &[
    ("large-compound", &[]),
    ("medium", &[]),
    ("flat-dense", &[]),
    ("chain", &[]),
    ("hub-packages", &[]),
];

const BASELINE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/layout_quality_baseline.json"
);

fn options() -> LayoutOptions {
    LayoutOptions::default()
}

fn laid_out(diagram: &Diagram) -> Diagram {
    auto_layout(diagram, &options(), LayoutDirection::LeftToRight)
}

fn measure() -> Vec<(&'static str, Diagram, LayoutMetrics)> {
    measure_in(LayoutDirection::LeftToRight)
}

fn measure_in(direction: LayoutDirection) -> Vec<(&'static str, Diagram, LayoutMetrics)> {
    benchmarks::all()
        .into_iter()
        .map(|fixture| {
            let out = auto_layout(&fixture.diagram, &options(), direction);
            let metrics = layout_metrics(&out, &options());
            (fixture.name, out, metrics)
        })
        .collect()
}

fn print_table(rows: &[(&'static str, Diagram, LayoutMetrics)]) {
    println!(
        "{:<15} {:>4} {:>4} {:>5} {:>9} {:>6} {:>5} {:>4} {:>4} {:>7} {:>7} {:>7} {:>6} {:>7} {:>5} {:>5} {:>5}",
        "fixture", "elem", "rels", "cross", "length", "maxLen", "bends", "max", ">4b", "density",
        "inMean", "inMax", "prox", "lblMax", "block", "nodeB", "warn"
    );
    for (name, _, m) in rows {
        println!(
            "{:<15} {:>4} {:>4} {:>5} {:>9.0} {:>6.2} {:>5.2} {:>4} {:>4} {:>7.2} {:>7.2} {:>7.2} {:>6.2} {:>7.1} {:>5} {:>5} {:>5}",
            name,
            m.elements,
            m.relationships,
            m.crossings,
            m.total_edge_length,
            m.max_edge_length_over_diagonal,
            m.mean_bends,
            m.max_bends,
            m.edges_over_4_bends,
            m.density,
            m.container_inner_density_mean,
            m.container_inner_density_max,
            m.proximity_ratio,
            m.label_route_distance_max,
            m.blocking_by_kind.values().sum::<usize>(),
            m.blocking_by_kind.iter().filter(|(k, _)| !k.starts_with("edge_")).map(|(_, v)| *v).sum::<usize>(),
            m.warnings_by_kind.values().sum::<usize>(),
        );
    }
}

fn map_json(map: &std::collections::BTreeMap<String, usize>) -> String {
    let items: Vec<String> = map.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
    format!("{{{}}}", items.join(", "))
}

fn metrics_json(m: &LayoutMetrics) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\"elements\": {}, \"relationships\": {}, \"routed\": {}, \"crossings\": {}, \
         \"total_edge_length\": {:.2}, \"max_edge_length\": {:.2}, \"diagonal\": {:.2}, \
         \"max_edge_length_over_diagonal\": {:.4}, \"mean_bends\": {:.3}, \"max_bends\": {}, \
         \"edges_over_4_bends\": {}, \"density\": {:.4}, \"containers\": {}, \
         \"container_slack_sum\": {:.4}, \"container_slack_max\": {:.4}, \"container_inner_density_mean\": {:.4}, \"container_inner_density_max\": {:.4}, \
         \"connected_container_distance\": {:.4}, \"all_container_distance\": {:.4}, \
         \"proximity_ratio\": {:.4}, \"label_route_distance_max\": {:.2}, \
         \"label_route_distance_mean\": {:.2}, \"blocking_by_kind\": {}, \"warnings_by_kind\": {}}}",
        m.elements,
        m.relationships,
        m.routed_relationships,
        m.crossings,
        m.total_edge_length,
        m.max_edge_length,
        m.diagonal,
        m.max_edge_length_over_diagonal,
        m.mean_bends,
        m.max_bends,
        m.edges_over_4_bends,
        m.density,
        m.containers,
        m.container_slack_sum,
        m.container_slack_max,
        m.container_inner_density_mean,
        m.container_inner_density_max,
        m.connected_container_distance,
        m.all_container_distance,
        m.proximity_ratio,
        m.label_route_distance_max,
        m.label_route_distance_mean,
        map_json(&m.blocking_by_kind),
        map_json(&m.warnings_by_kind),
    );
    out
}

fn write_baseline(rows: &[(&'static str, Diagram, LayoutMetrics)]) {
    let mut json = String::from(
        "{\n  \"engine\": \"auto_layout (layered placement, orthogonal routing, candidate selection)\",\n  \"fixtures\": {\n",
    );
    let entries: Vec<String> = rows
        .iter()
        .map(|(name, _, m)| format!("    \"{name}\": {}", metrics_json(m)))
        .collect();
    json.push_str(&entries.join(",\n"));
    json.push_str("\n  }\n}\n");
    std::fs::write(BASELINE_PATH, json).expect("write baseline json");
}

#[test]
fn metrics_table_for_every_fixture() {
    let rows = measure();
    print_table(&rows);
    if std::env::var_os("FLEXUML_WRITE_BASELINE").is_some() {
        write_baseline(&rows);
    }
    assert_eq!(rows.len(), 5);
    for (name, _, m) in &rows {
        assert!(m.elements > 0, "{name} has no elements");
        assert!(m.total_edge_length.is_finite(), "{name} edge length");
        assert!(
            m.density.is_finite() && m.proximity_ratio.is_finite(),
            "{name} metrics"
        );
    }
}

#[test]
fn layout_is_deterministic() {
    for fixture in benchmarks::all() {
        let first = laid_out(&fixture.diagram);
        let second = laid_out(&fixture.diagram);
        assert_eq!(first, second, "{} is not deterministic", fixture.name);
    }
}

#[test]
fn geometry_is_finite_and_every_element_is_placed() {
    for (name, out, _) in measure() {
        for element in &out.elements {
            assert!(
                element.x.is_finite() && element.y.is_finite(),
                "{name}: `{}` has non-finite position",
                element.id
            );
            assert!(
                element.width > 0.0 && element.height > 0.0,
                "{name}: `{}` has no size",
                element.id
            );
        }
    }
}

#[test]
fn no_blocking_issue_beyond_the_known_baseline() {
    // Both directions: a lane spacing that is right left-to-right can be off
    // by a unit top-to-bottom.
    let rows = measure_in(LayoutDirection::LeftToRight)
        .into_iter()
        .chain(measure_in(LayoutDirection::TopToBottom));
    for (name, out, _) in rows {
        let known: BTreeSet<&str> = KNOWN_BASELINE_BLOCKING
            .iter()
            .find(|(fixture, _)| *fixture == name)
            .map(|(_, kinds)| kinds.iter().copied().collect())
            .unwrap_or_default();
        let found: BTreeSet<&str> = check_layout(&out, &options())
            .iter()
            .filter(|issue| issue.kind.is_blocking(&options()))
            .map(|issue| issue.kind.id())
            .collect();
        let unexpected: Vec<&&str> = found.difference(&known).collect();
        assert!(
            unexpected.is_empty(),
            "{name}: unexpected blocking issues {unexpected:?}"
        );
    }
}

#[test]
fn loose_container_is_reported_when_far_larger_than_content() {
    // Content: a 100 x 60 child. Required size is 200 wide (the catalogue
    // minimum package) and 198 high (title band, the child and a lane of
    // padding around it). A package 320 wide is beyond the 40 unit slack. The
    // old check (padding counted twice, threshold 288) missed it.
    let package = Element::new("pkg", "package", "Package", 0.0, 0.0, 320.0, 200.0);
    let mut child = Element::new("child", "component", "Service", 24.0, 56.0, 100.0, 60.0);
    child.parent = Some("pkg".to_owned());
    let mut diagram = Diagram::new(flexuml_domain::DiagramKind::Component, "loose");
    diagram.push_element(package);
    diagram.push_element(child);
    let kinds: Vec<LayoutIssueKind> = check_layout(&diagram, &options())
        .into_iter()
        .map(|issue| issue.kind)
        .collect();
    assert!(kinds.contains(&LayoutIssueKind::ContainerTooLoose));

    // A package at the catalogue minimum for this content is not loose.
    diagram.element_mut("pkg").unwrap().width = 200.0;
    diagram.element_mut("pkg").unwrap().height = 200.0;
    let tight: Vec<LayoutIssueKind> = check_layout(&diagram, &options())
        .into_iter()
        .map(|issue| issue.kind)
        .collect();
    assert!(!tight.contains(&LayoutIssueKind::ContainerTooLoose));
}

/// Ceilings `(crossings, total length)` of the commerce models in either
/// direction. A layered drawing of the flat one had 294 crossings and 170000
/// units of route.
const COMMERCE_CEILINGS: &[(&str, usize, f64)] = &[
    ("commerce-flat", 40, 52_000.0),
    ("commerce-mid", 8, 18_000.0),
    ("commerce-pack", 45, 58_000.0),
];

#[test]
fn large_class_models_stay_readable() {
    for (fixture, (name, crossings, length)) in
        benchmarks::commerce().into_iter().zip(COMMERCE_CEILINGS)
    {
        assert_eq!(fixture.name, *name);
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
            let out = auto_layout(&fixture.diagram, &options(), direction);
            let metrics = layout_metrics(&out, &options());
            let (w, h) = extent(&out);
            println!(
                "{name} {direction:?}: {} crossings, length {:.0}, {w:.0} x {h:.0}",
                metrics.crossings, metrics.total_edge_length
            );
            assert!(
                metrics.crossings <= *crossings,
                "{name} {direction:?}: {} crossings",
                metrics.crossings
            );
            assert!(
                metrics.total_edge_length <= *length,
                "{name} {direction:?}: length {:.0}",
                metrics.total_edge_length
            );
            assert!(
                (0.5..=2.0).contains(&(w / h)),
                "{name} {direction:?}: aspect {:.2}",
                w / h
            );
            let blocking: Vec<&str> = check_layout(&out, &options())
                .iter()
                .filter(|issue| issue.kind.is_blocking(&options()))
                .map(|issue| issue.kind.id())
                .filter(|id| *id != "isolated_element")
                .collect();
            assert!(blocking.is_empty(), "{name} {direction:?}: {blocking:?}");
        }
    }
}

fn extent(diagram: &Diagram) -> (f64, f64) {
    let edge = |f: fn(&Element) -> f64, pick: fn(f64, f64) -> f64, start: f64| {
        diagram.elements.iter().map(f).fold(start, pick)
    };
    (
        edge(|e| e.x + e.width, f64::max, f64::NEG_INFINITY)
            - edge(|e| e.x, f64::min, f64::INFINITY),
        edge(|e| e.y + e.height, f64::max, f64::NEG_INFINITY)
            - edge(|e| e.y, f64::min, f64::INFINITY),
    )
}

#[test]
fn general_elements_come_before_their_specializations() {
    let mut diagram = Diagram::new(flexuml_domain::DiagramKind::Class, "hierarchy");
    for id in ["base", "first", "second", "third", "contract"] {
        diagram.push_element(Element::new(id, "class", id, 0.0, 0.0, 180.0, 90.0));
    }
    let rel = |id: &str, kind: &str, from: &str, to: &str| {
        flexuml_domain::Relationship::new(id, kind, from, to)
    };
    for (i, child) in ["first", "second", "third"].iter().enumerate() {
        diagram.push_relationship(rel(&format!("g{i}"), "generalization", child, "base"));
    }
    diagram.push_relationship(rel("r", "realization", "base", "contract"));
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        let out = auto_layout(&diagram, &options(), direction);
        let at = |id: &str| {
            let e = out.element(id).expect("element");
            if direction == LayoutDirection::LeftToRight {
                e.x
            } else {
                e.y
            }
        };
        assert!(at("contract") < at("base"), "{direction:?}");
        for child in ["first", "second", "third"] {
            assert!(at("base") < at(child), "{direction:?}: {child}");
        }
        // The arrows themselves are not turned around.
        for (before, after) in diagram.relationships.iter().zip(&out.relationships) {
            assert_eq!((&before.from, &before.to), (&after.from, &after.to));
        }
    }
}

#[test]
fn large_class_layout_does_not_depend_on_the_thread_count() {
    let flat = &benchmarks::commerce()[0].diagram;
    let run = |threads| {
        flexuml_domain::layout::with_thread_count(threads, || {
            auto_layout(flat, &options(), LayoutDirection::TopToBottom)
        })
    };
    assert_eq!(run(1), run(7));
}

/// No route end may be drawn without touching its element, in either direction.
#[test]
fn no_route_end_is_detached() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        for fixture in benchmarks::all().into_iter().chain(benchmarks::commerce()) {
            let out = auto_layout(&fixture.diagram, &options(), direction);
            let detached: Vec<String> = check_layout(&out, &options())
                .into_iter()
                .filter(|issue| issue.kind == LayoutIssueKind::EdgeEndDetached)
                .map(|issue| issue.message)
                .collect();
            assert!(
                detached.is_empty(),
                "{} {direction:?}: {detached:#?}",
                fixture.name
            );
        }
    }
}
