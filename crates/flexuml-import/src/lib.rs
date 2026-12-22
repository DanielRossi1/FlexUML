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

use flexuml_domain::LayoutDirection;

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
    /// Absolute line of the opening fence (1 for a plain `.mmd` file).
    start: usize,
    /// Absolute line of the closing fence, when the block is closed.
    end: Option<usize>,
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
                start: 1,
                end: None,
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
            match parse_block(&block.lines, block.start) {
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

/// Parses a CommonMark code fence line: the fence character, its run length
/// and the info string. Fences indented four or more columns are indented
/// code, not fences.
fn fence_of(raw: &str) -> Option<(char, usize, &str)> {
    let indent = raw.len() - raw.trim_start_matches(' ').len();
    if indent >= 4 || raw.starts_with('\t') {
        return None;
    }
    let body = raw.trim_start_matches(' ').trim_end();
    let ch = body.chars().next().filter(|ch| *ch == '`' || *ch == '~')?;
    let len = body.chars().take_while(|c| *c == ch).count();
    if len < 3 {
        return None;
    }
    let info = body[len..].trim();
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some((ch, len, info))
}

/// Collects the ```mermaid fenced blocks of a Markdown document, remembering
/// the nearest preceding heading. Other fenced code is skipped entirely.
/// A fence is closed only by a fence of the same character, at least as long
/// as the opening one, with no info string.
fn markdown_blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut heading: Option<String> = None;
    let mut open: Option<Block> = None;
    // Character and length of the opening fence of the code block being read.
    let mut fence: Option<(char, usize)> = None;
    for (index, raw) in source.lines().enumerate() {
        let no = index + 1;
        if let Some((ch, len)) = fence {
            let closes =
                fence_of(raw).is_some_and(|(c, n, info)| c == ch && n >= len && info.is_empty());
            if closes {
                fence = None;
                if let Some(mut done) = open.take() {
                    done.end = Some(no);
                    blocks.push(done);
                }
            } else if let Some(block) = open.as_mut() {
                block.lines.push(Line {
                    no,
                    text: raw.to_owned(),
                });
            }
            continue;
        }
        if let Some((ch, len, info)) = fence_of(raw) {
            fence = Some((ch, len));
            if info.eq_ignore_ascii_case("mermaid") {
                open = Some(Block {
                    heading: heading.clone(),
                    start: no,
                    end: None,
                    lines: Vec::new(),
                });
            }
            continue;
        }
        let trimmed = raw.trim();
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

/// A closed ```mermaid fenced block of a Markdown document, located by line.
#[derive(Debug, Clone)]
pub struct MermaidBlock {
    /// Nearest heading above the block.
    pub heading: Option<String>,
    /// 1-based line of the opening fence.
    pub open_line: usize,
    /// 1-based line of the closing fence.
    pub close_line: usize,
    /// The Mermaid source between the fences (lines joined with `\n`).
    pub source: String,
    /// Whether the diagram type is one the importer can handle.
    pub supported: bool,
}

/// Lists the closed ```mermaid blocks of a Markdown document with their
/// positions, so that callers can replace them in place. Unclosed blocks are
/// not listed.
pub fn mermaid_blocks(markdown: &str) -> Vec<MermaidBlock> {
    markdown_blocks(markdown)
        .into_iter()
        .filter_map(|block| {
            let close_line = block.end?;
            let (_, body) = body_lines(&block.lines);
            let keyword = body
                .first()
                .and_then(|line| line.text.split_whitespace().next())
                .unwrap_or("");
            let supported = matches!(
                keyword,
                "flowchart"
                    | "graph"
                    | "sequenceDiagram"
                    | "classDiagram"
                    | "stateDiagram"
                    | "stateDiagram-v2"
                    | "C4Context"
                    | "C4Container"
                    | "C4Component"
            );
            let source = block
                .lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            Some(MermaidBlock {
                heading: block.heading,
                open_line: block.start,
                close_line,
                source,
                supported,
            })
        })
        .collect()
}

/// Dispatches one block to the parser of its diagram type.
fn parse_block(lines: &[Line], start: usize) -> Parse<Outcome> {
    let (front_title, body) = body_lines(lines);
    let Some(header) = body.first() else {
        return Err(Failure::new(
            lines.first().map_or(start, |line| line.no),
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
            format!("`{keyword}` is not supported. Use C4Context, C4Container or C4Component"),
        )),
        other => Err(Failure::new(
            header.no,
            format!("unsupported or unknown Mermaid diagram type `{other}`"),
        )),
    }?;
    if outcome.title.is_none() {
        outcome.title = front_title;
    }
    packing::pack_containers(
        &mut outcome.diagram,
        outcome.direction.unwrap_or(LayoutDirection::TopToBottom),
    );
    Ok(outcome)
}
