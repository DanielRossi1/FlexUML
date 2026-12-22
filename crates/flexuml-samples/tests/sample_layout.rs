use flexuml_domain::{
    auto_layout, check_layout, DiagramKind, LayoutDirection, LayoutIssueKind, LayoutOptions,
};
use flexuml_samples::sample_diagram;

#[test]
fn component_events_route_does_not_reenter_core_services() {
    let diagram = sample_diagram(DiagramKind::Component);
    let options = LayoutOptions::default();
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        let laid = auto_layout(&diagram, &options, direction);
        let reentries: Vec<_> = check_layout(&laid, &options)
            .into_iter()
            .filter(|issue| {
                issue.kind == LayoutIssueKind::EdgeReentersContainer
                    && issue.relationships.iter().any(|id| id == "r5")
                    && issue.elements.iter().any(|id| id == "core")
            })
            .collect();
        assert!(
            reentries.is_empty(),
            "{direction:?}: events route re-enters Core services: {reentries:?}"
        );
    }
}
