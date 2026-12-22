//! The layout check skips distant pairs of routes. It must report the same
//! issues as the check of every pair.

#[path = "../../flexuml-domain/tests/fixtures/benchmarks.rs"]
#[allow(dead_code)]
mod benchmarks;

use flexuml_domain::{
    auto_layout, check_layout, check_layout_all_pairs, Diagram, LayoutDirection, LayoutOptions,
};

fn compare(diagram: &Diagram) {
    for margin in [4.0, 16.0, 80.0, 200.0] {
        let options = LayoutOptions {
            node_edge: margin,
            edge_edge: margin,
            ..LayoutOptions::default()
        };
        assert_eq!(
            format!("{:?}", check_layout(diagram, &options)),
            format!("{:?}", check_layout_all_pairs(diagram, &options)),
            "{} at margin {margin}",
            diagram.title
        );
    }
}

#[test]
fn samples_report_the_same_issues() {
    for diagram in flexuml_samples::all_samples() {
        compare(&diagram);
    }
}

#[test]
fn benchmark_fixtures_report_the_same_issues() {
    for fixture in benchmarks::all() {
        compare(&fixture.diagram);
        compare(&auto_layout(
            &fixture.diagram,
            &LayoutOptions::default(),
            LayoutDirection::LeftToRight,
        ));
    }
}
