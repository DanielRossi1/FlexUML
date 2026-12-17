//! Driven adapter: imports Mermaid sources (`.mmd`) and the Mermaid blocks of
//! Markdown files into FlexUML diagrams.
//!
//! The importer is tolerant by design: unsupported statements become warnings,
//! malformed or unsupported diagram blocks become fatal issues, and nothing
//! panics on malformed input. Each block is reported on its own, so one bad
//! block never prevents the others from being imported.

mod c4;
mod class;
mod common;
mod flowchart;
mod packing;
mod sequence;
mod state;

use flexuml_application::{
    AppError, DiagramImporter, ImportFormat, ImportIssue, ImportReport, ImportedDiagram,
};

use common::{body_lines, Failure, Line, Outcome, Parse};

/// Import adapter implementing the [`DiagramImporter`] port.
#[derive(Debug, Default, Clone, Copy)]
pub struct MermaidImporter;

impl MermaidImporter {
    pub fn new() -> Self {
        Self
    }
}

/// One Mermaid source block with the heading above it (Markdown only).
struct Block {
    heading: Option<String>,
    lines: Vec<Line>,
}

impl DiagramImporter for MermaidImporter {
    fn import(
        &self,
        source: &str,
        format: ImportFormat,
        default_title: &str,
    ) -> Result<ImportReport, AppError> {
        let blocks = match format {
            ImportFormat::Mermaid => vec![Block {
                heading: None,
                lines: source
                    .lines()
                    .enumerate()
                    .map(|(index, text)| Line {
                        no: index + 1,
                        text: text.to_owned(),
                    })
                    .collect(),
            }],
            ImportFormat::MermaidMarkdown => markdown_blocks(source),
        };
        if blocks.is_empty() {
            return Err(AppError::InvalidInput(
                "no ```mermaid block found in the Markdown file".to_owned(),
            ));
        }

        let mut report = ImportReport::default();
        for (index, block) in blocks.iter().enumerate() {
            let fallback = match format {
                ImportFormat::Mermaid => default_title.to_owned(),
                ImportFormat::MermaidMarkdown => format!("{default_title} diagram {}", index + 1),
            };
            let heading = block.heading.clone().unwrap_or_else(|| fallback.clone());
            match parse_block(&block.lines) {
                Ok(outcome) => {
                    let label = outcome.title.clone().unwrap_or(heading);
                    for warning in outcome.warnings {
                        report.issues.push(issue(&label, warning, false));
                    }
                    let mut diagram = outcome.diagram;
                    diagram.title = label.clone();
                    report.diagrams.push(ImportedDiagram {
                        label,
                        diagram,
                        direction: outcome.direction,
                    });
                }
                Err(failure) => report.issues.push(issue(&heading, failure, true)),
            }
        }
        Ok(report)
    }
}

fn issue(block: &str, failure: Failure, fatal: bool) -> ImportIssue {
    ImportIssue {
        block: block.to_owned(),
        line: failure.line,
        message: failure.message,
        fatal,
    }
}

/// Collects the ```mermaid fenced blocks of a Markdown document, remembering
/// the nearest preceding heading. Other fenced code is skipped entirely.
fn markdown_blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut heading: Option<String> = None;
    let mut open: Option<Block> = None;
    let mut in_other_fence = false;
    for (index, raw) in source.lines().enumerate() {
        let no = index + 1;
        let trimmed = raw.trim();
        let fence = trimmed
            .strip_prefix("```")
            .or_else(|| trimmed.strip_prefix("~~~"));
        if let Some(block) = open.as_mut() {
            if fence.is_some() {
                if let Some(done) = open.take() {
                    blocks.push(done);
                }
            } else {
                block.lines.push(Line {
                    no,
                    text: raw.to_owned(),
                });
            }
            continue;
        }
        if in_other_fence {
            if fence.is_some() {
                in_other_fence = false;
            }
            continue;
        }
        if let Some(info) = fence {
            if info.trim().eq_ignore_ascii_case("mermaid") {
                open = Some(Block {
                    heading: heading.clone(),
                    lines: Vec::new(),
                });
            } else {
                in_other_fence = true;
            }
            continue;
        }
        if trimmed.starts_with('#') {
            let text = trimmed.trim_start_matches('#').trim();
            heading = (!text.is_empty()).then(|| text.to_owned());
        }
    }
    if let Some(done) = open {
        blocks.push(done);
    }
    blocks
}

/// Dispatches one block to the parser of its diagram type.
fn parse_block(lines: &[Line]) -> Parse<Outcome> {
    let (front_title, body) = body_lines(lines);
    let Some(header) = body.first() else {
        return Err(Failure::new(
            lines.first().map(|line| line.no).unwrap_or(1),
            "empty Mermaid block",
        ));
    };
    let keyword = header.text.split_whitespace().next().unwrap_or("");
    let mut outcome = match keyword {
        "flowchart" | "graph" => flowchart::parse(&body),
        "sequenceDiagram" => sequence::parse(&body),
        "classDiagram" => class::parse(&body),
        "stateDiagram" | "stateDiagram-v2" => state::parse(&body),
        "C4Context" | "C4Container" | "C4Component" => c4::parse(&body),
        "erDiagram" => Err(Failure::new(
            header.no,
            "entity-relationship diagrams are not supported (FlexUML has no ER kind)",
        )),
        "C4Dynamic" | "C4Deployment" => Err(Failure::new(
            header.no,
            format!("`{keyword}` is not supported; use C4Context, C4Container or C4Component"),
        )),
        other => Err(Failure::new(
            header.no,
            format!("unsupported or unknown Mermaid diagram type `{other}`"),
        )),
    }?;
    if outcome.title.is_none() {
        outcome.title = front_title;
    }
    packing::pack_containers(&mut outcome.diagram);
    Ok(outcome)
}
