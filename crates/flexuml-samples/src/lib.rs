//! Curated sample diagrams for every diagram kind.
//! Used by the welcome screen ("Open example"), the CLI, the MCP server and
//! tests. The files in `examples/` are the only source: what the app opens is
//! what the repository shows.

use flexuml_domain::{Diagram, DiagramKind};
use flexuml_markdown::FlexMarkdownCodec;

macro_rules! sample {
    ($id:literal) => {
        include_str!(concat!("../../../examples/sample-", $id, ".md"))
    };
}

/// Markdown document of the sample, exactly as stored in `examples/`.
pub fn sample_markdown(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Class => sample!("class"),
        DiagramKind::Object => sample!("object"),
        DiagramKind::Component => sample!("component"),
        DiagramKind::CompositeStructure => sample!("composite"),
        DiagramKind::Package => sample!("package"),
        DiagramKind::Deployment => sample!("deployment"),
        DiagramKind::Profile => sample!("profile"),
        DiagramKind::UseCase => sample!("usecase"),
        DiagramKind::Activity => sample!("activity"),
        DiagramKind::StateMachine => sample!("state"),
        DiagramKind::Sequence => sample!("sequence"),
        DiagramKind::Communication => sample!("communication"),
        DiagramKind::InteractionOverview => sample!("interaction-overview"),
        DiagramKind::Timing => sample!("timing"),
        DiagramKind::C4Context => sample!("c4-context"),
        DiagramKind::C4Container => sample!("c4-container"),
        DiagramKind::C4Component => sample!("c4-component"),
        DiagramKind::C4Code => sample!("c4-code"),
        DiagramKind::Dag => sample!("dag"),
        DiagramKind::Dfd => sample!("dfd"),
        DiagramKind::Graph => sample!("graph"),
        DiagramKind::AiArchitecture => sample!("ai-architecture"),
        DiagramKind::NeuralArchitecture => sample!("neural-architecture"),
    }
}

pub fn sample_diagram(kind: DiagramKind) -> Diagram {
    FlexMarkdownCodec::new()
        .decode_diagram(sample_markdown(kind))
        .unwrap_or_else(|error| panic!("the bundled {} example is invalid: {error}", kind.id()))
}

pub fn all_samples() -> Vec<Diagram> {
    DiagramKind::ALL.into_iter().map(sample_diagram).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_match_their_kind_and_the_ui_copies() {
        for kind in DiagramKind::ALL {
            let diagram = sample_diagram(kind);
            assert_eq!(diagram.kind, kind);
            assert_eq!(diagram.id, format!("sample-{}", kind.id()));
            let copy = format!(
                "{}/../flexuml-desktop/ui/examples/{}.md",
                env!("CARGO_MANIFEST_DIR"),
                diagram.id
            );
            let copy = std::fs::read_to_string(&copy).expect("UI copy of the example");
            assert_eq!(copy, sample_markdown(kind), "{} differs", diagram.id);
        }
    }

    #[test]
    fn saving_an_untouched_sample_reproduces_its_file() {
        for kind in DiagramKind::ALL {
            let saved = FlexMarkdownCodec::new()
                .encode_diagram(&sample_diagram(kind))
                .expect("sample encodes");
            assert_eq!(saved, sample_markdown(kind), "{}", kind.id());
        }
    }

    #[test]
    fn every_sample_is_valid_for_its_diagram_kind() {
        for diagram in all_samples() {
            if let Err(issues) = diagram.validate() {
                panic!("invalid sample diagram ({:?}): {issues:?}", diagram.kind);
            }
            assert!(
                !diagram.elements.is_empty(),
                "{:?} sample has no elements",
                diagram.kind
            );
            assert!(!diagram.title.is_empty());
        }
    }

    #[test]
    fn catalog_covers_all_diagram_kinds() {
        assert_eq!(all_samples().len(), flexuml_domain::DiagramKind::ALL.len());
    }

    #[test]
    fn auto_layout_clears_geometric_issues_for_every_sample() {
        use flexuml_domain::{auto_layout, check_layout, LayoutDirection, LayoutOptions};

        for diagram in all_samples() {
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let laid = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let issues: Vec<_> = check_layout(&laid, &LayoutOptions::default())
                    .into_iter()
                    .filter(|issue| issue.kind.is_geometric())
                    .filter(|issue| issue.kind.is_blocking(&LayoutOptions::default()))
                    .collect();
                assert!(
                    issues.is_empty(),
                    "{:?} ({:?}) left geometric issues: {issues:?}",
                    diagram.kind,
                    direction
                );
            }
        }
    }

    #[test]
    fn auto_layout_is_idempotent_for_timing_and_sequence_samples() {
        use flexuml_domain::{auto_layout, DiagramKind, LayoutDirection, LayoutOptions};

        // Structural layouts (graph, and the top-to-bottom ones below) still
        // move some elements when the layout is applied twice; only the
        // lane and lifeline layouts are checked for now.
        for diagram in all_samples() {
            if !matches!(diagram.kind, DiagramKind::Timing | DiagramKind::Sequence) {
                continue;
            }
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let once = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let twice = auto_layout(&once, &LayoutOptions::default(), direction);
                assert_eq!(
                    once, twice,
                    "{:?} ({:?}) changes when the layout is applied twice",
                    diagram.kind, direction
                );
            }
        }
    }

    #[test]
    fn samples_have_no_truncated_text_or_label_conflicts() {
        use flexuml_domain::{
            auto_layout, check_layout, LayoutDirection, LayoutIssueKind, LayoutOptions,
        };

        for diagram in all_samples() {
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let laid = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let issues: Vec<_> = check_layout(&laid, &LayoutOptions::default())
                    .into_iter()
                    .filter(|issue| {
                        matches!(
                            issue.kind,
                            LayoutIssueKind::TextTruncated
                                | LayoutIssueKind::LabelOverlap
                                | LayoutIssueKind::LabelOverNode
                                | LayoutIssueKind::LabelOverOwnEndpoint
                                | LayoutIssueKind::LabelOverTitle
                        )
                    })
                    .collect();
                assert!(
                    issues.is_empty(),
                    "{:?} ({direction:?}): {issues:?}",
                    diagram.kind
                );
            }
            let plain = check_layout(&diagram, &LayoutOptions::default());
            assert!(
                !plain
                    .iter()
                    .any(|i| i.kind == LayoutIssueKind::TextTruncated),
                "{:?} sample has truncated text",
                diagram.kind
            );
        }
    }

    #[test]
    fn shipped_samples_have_no_blocking_issues_even_with_crossings() {
        use flexuml_domain::{check_layout, LayoutOptions};

        let options = LayoutOptions::default().with_crossings_as_errors();
        for diagram in all_samples() {
            let issues: Vec<_> = check_layout(&diagram, &options)
                .into_iter()
                .filter(|issue| issue.kind.is_blocking(&options))
                .collect();
            assert!(issues.is_empty(), "{:?}: {issues:?}", diagram.kind);
        }
    }

    #[test]
    fn rerouting_every_sample_is_a_fixed_point() {
        use flexuml_domain::{reroute_relationships, LayoutOptions};

        let options = LayoutOptions::default().with_crossings_as_errors();
        for diagram in all_samples() {
            let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
            let mut once = diagram.clone();
            reroute_relationships(&mut once, &ids, &options);
            let mut twice = once.clone();
            reroute_relationships(&mut twice, &ids, &options);
            assert_eq!(once, twice, "{:?} reroute is not idempotent", diagram.kind);
        }
    }
}
