//! No sample, as shipped or laid out again, draws a route end that touches
//! nothing.

use flexuml_domain::{
    auto_layout, check_layout, Diagram, LayoutDirection, LayoutIssueKind, LayoutOptions,
};
use flexuml_samples::all_samples;

fn detached(diagram: &Diagram) -> Vec<String> {
    check_layout(diagram, &LayoutOptions::for_diagram(diagram))
        .into_iter()
        .filter(|issue| issue.kind == LayoutIssueKind::EdgeEndDetached)
        .map(|issue| issue.message)
        .collect()
}

#[test]
fn samples_have_no_detached_ends() {
    let mut failures = Vec::new();
    for sample in all_samples() {
        let found = detached(&sample);
        if !found.is_empty() {
            failures.push(format!("{:?} as shipped: {found:?}", sample.kind));
        }
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
            let options = LayoutOptions::for_diagram(&sample);
            let found = detached(&auto_layout(&sample, &options, direction));
            if !found.is_empty() {
                failures.push(format!("{:?} {direction:?}: {found:?}", sample.kind));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
