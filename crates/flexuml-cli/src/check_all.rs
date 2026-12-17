//! `check-all`: validates every FlexUML document below a directory.
//!
//! Markdown files are walked recursively (skipping `target/`, `node_modules/`
//! and hidden directories). A file is a FlexUML document when its YAML front
//! matter declares `flexuml: 1`; only the front matter is read to decide that.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use flexuml_domain::{
    check_layout, relationship_points, Diagram, LayoutOptions, Point, Relationship,
};
use flexuml_markdown::FlexMarkdownCodec;
use serde_json::{json, Value};

use super::{positional, take_option};

/// Directory names that are never searched.
const SKIPPED_DIRECTORIES: &[&str] = &["target", "node_modules", ".git"];

/// Front matter is short; anything longer is not a FlexUML header.
const FRONT_MATTER_LINES: usize = 32;

/// Layout kind id for edge crossings reported by `--include-crossings`.
const CROSSING_KIND: &str = "edge_crossing";

/// A layout warning in the CLI report. Crossings are not domain layout kinds,
/// so the CLI keeps its own kind ids for them.
struct Issue {
    kind: &'static str,
    message: String,
    elements: Vec<String>,
    relationships: Vec<String>,
}

struct Finding {
    path: String,
    kind: Option<String>,
    semantic_errors: Vec<String>,
    layout_issues: Vec<Value>,
    /// Plain text lines for the human-readable report.
    layout_lines: Vec<String>,
}

pub fn cmd_check_all(args: &[String], options: &LayoutOptions) -> Result<(), String> {
    let directory = positional(
        args,
        &[
            "--format",
            "--node-margin",
            "--edge-margin",
            "--edge-edge-margin",
        ],
    )
    .first()
    .cloned()
    .unwrap_or_else(|| ".".to_owned());
    let strict = args.iter().any(|arg| arg == "--strict");
    let include_crossings = args.iter().any(|arg| arg == "--include-crossings");
    let format = if args.iter().any(|arg| arg == "--json") {
        "json".to_owned()
    } else {
        take_option(args, "--format").unwrap_or_else(|| "text".to_owned())
    };
    if format != "text" && format != "json" {
        return Err(format!(
            "unknown output format `{format}` (use text or json)"
        ));
    }

    let root = PathBuf::from(&directory);
    if !root.is_dir() {
        return Err(format!("`{directory}` is not a directory"));
    }
    let mut markdown = Vec::new();
    collect_markdown(&root, &mut markdown)?;
    markdown.sort();

    let codec = FlexMarkdownCodec::new();
    let mut findings = Vec::new();
    for path in &markdown {
        if !is_flexuml_document(path) {
            continue;
        }
        let display = path.display().to_string();
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read `{display}`: {error}"))?;
        findings.push(check_document(
            &codec,
            &display,
            &text,
            options,
            include_crossings,
        ));
    }

    let documents = findings.len();
    let with_semantic = findings
        .iter()
        .filter(|finding| !finding.semantic_errors.is_empty())
        .count();
    let with_layout = findings
        .iter()
        .filter(|finding| !finding.layout_issues.is_empty())
        .count();
    let semantic_total: usize = findings.iter().map(|f| f.semantic_errors.len()).sum();
    let layout_total: usize = findings.iter().map(|f| f.layout_issues.len()).sum();
    let passed = semantic_total == 0 && !(strict && layout_total > 0);

    if format == "json" {
        let report = json!({
            "directory": directory,
            "strict": strict,
            "documents": findings.iter().map(|finding| json!({
                "path": finding.path,
                "kind": finding.kind,
                "semanticErrors": finding.semantic_errors,
                "layoutIssues": finding.layout_issues,
            })).collect::<Vec<_>>(),
            "totals": {
                "markdownFiles": markdown.len(),
                "documents": documents,
                "documentsWithSemanticErrors": with_semantic,
                "documentsWithLayoutIssues": with_layout,
                "semanticErrors": semantic_total,
                "layoutIssues": layout_total,
                "passed": passed,
            },
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
        );
    } else {
        for finding in &findings {
            let kind = finding.kind.as_deref().unwrap_or("unknown");
            if finding.semantic_errors.is_empty() && finding.layout_issues.is_empty() {
                println!("OK      {} ({kind})", finding.path);
                continue;
            }
            let status = if finding.semantic_errors.is_empty() {
                "WARN"
            } else {
                "FAIL"
            };
            println!("{status}    {} ({kind})", finding.path);
            for error in &finding.semantic_errors {
                println!("  error: {error}");
            }
            for line in &finding.layout_lines {
                println!("  {line}");
            }
        }
        println!();
        println!(
            "Checked {documents} FlexUML document(s) of {} Markdown file(s) under {directory}",
            markdown.len()
        );
        println!(
            "Semantic errors: {semantic_total} in {with_semantic} document(s); layout issues: {layout_total} in {with_layout} document(s){}",
            if strict { " (strict)" } else { "" }
        );
    }

    if semantic_total > 0 {
        return Err(format!(
            "{semantic_total} semantic validation error(s) in {with_semantic} document(s)"
        ));
    }
    if strict && layout_total > 0 {
        return Err(format!(
            "{layout_total} layout issue(s) in {with_layout} document(s) (strict mode)"
        ));
    }
    Ok(())
}

fn collect_markdown(directory: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("cannot read `{}`: {error}", directory.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("cannot read `{}`: {error}", directory.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        // `file_type` does not follow symlinks, so link cycles are not entered.
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot inspect `{}`: {error}", path.display()))?;
        if file_type.is_dir() {
            if name.starts_with('.') || SKIPPED_DIRECTORIES.contains(&name.as_str()) {
                continue;
            }
            collect_markdown(&path, out)?;
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Reads only the opening front matter and looks for `flexuml: 1`.
fn is_flexuml_document(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut lines = BufReader::new(file).lines();
    match lines.next() {
        Some(Ok(first)) if first.trim_end() == "---" => {}
        _ => return false,
    }
    for line in lines.take(FRONT_MATTER_LINES).map_while(Result::ok) {
        let line = line.trim();
        if line == "---" {
            return false;
        }
        if line == "flexuml: 1" {
            return true;
        }
    }
    false
}

fn check_document(
    codec: &FlexMarkdownCodec,
    path: &str,
    text: &str,
    options: &LayoutOptions,
    include_crossings: bool,
) -> Finding {
    let diagram = match codec.decode_diagram(text) {
        Ok(diagram) => diagram,
        Err(error) => {
            return Finding {
                path: path.to_owned(),
                kind: None,
                semantic_errors: vec![error.to_string()],
                layout_issues: Vec::new(),
                layout_lines: Vec::new(),
            };
        }
    };
    let semantic_errors: Vec<String> = match diagram.validate() {
        Ok(()) => Vec::new(),
        Err(issues) => issues.iter().map(|issue| issue.to_string()).collect(),
    };
    let mut issues: Vec<Issue> = check_layout(&diagram, options)
        .into_iter()
        .map(|issue| Issue {
            kind: issue.kind.id(),
            message: issue.message,
            elements: issue.elements,
            relationships: issue.relationships,
        })
        .collect();
    if include_crossings {
        issues.extend(edge_crossings(&diagram));
    }
    let layout_issues = issues
        .iter()
        .map(|issue| {
            json!({
                "kind": issue.kind,
                "message": issue.message,
                "elements": issue.elements,
                "relationships": issue.relationships,
            })
        })
        .collect();
    let layout_lines = issues
        .iter()
        .map(|issue| format!("warning: [{}] {}", issue.kind, issue.message))
        .collect();
    Finding {
        path: path.to_owned(),
        kind: Some(diagram.kind.id().to_owned()),
        semantic_errors,
        layout_issues,
        layout_lines,
    }
}

/// Pairs of routed relationships whose polylines cross at a point interior to
/// both segments. Relationships that share an endpoint are not reported.
fn edge_crossings(diagram: &Diagram) -> Vec<Issue> {
    let routes: Vec<(&Relationship, Vec<Point>)> = diagram
        .relationships
        .iter()
        .map(|relationship| (relationship, relationship_points(diagram, relationship)))
        .filter(|(_, points)| points.len() >= 2)
        .collect();
    let mut issues = Vec::new();
    for (index, (first, first_points)) in routes.iter().enumerate() {
        for (second, second_points) in &routes[index + 1..] {
            let shared_endpoint = first.from == second.from
                || first.from == second.to
                || first.to == second.from
                || first.to == second.to;
            if shared_endpoint || !polylines_cross(first_points, second_points) {
                continue;
            }
            issues.push(Issue {
                kind: CROSSING_KIND,
                message: format!("relationships `{}` and `{}` cross", first.id, second.id),
                elements: Vec::new(),
                relationships: vec![first.id.clone(), second.id.clone()],
            });
        }
    }
    issues
}

fn polylines_cross(first: &[Point], second: &[Point]) -> bool {
    first.windows(2).any(|a| {
        second
            .windows(2)
            .any(|b| proper_intersection(a[0], a[1], b[0], b[1]))
    })
}

fn proper_intersection(a1: Point, a2: Point, b1: Point, b2: Point) -> bool {
    let d1 = orientation(b1, b2, a1);
    let d2 = orientation(b1, b2, a2);
    let d3 = orientation(a1, a2, b1);
    let d4 = orientation(a1, a2, b2);
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

fn orientation(p: Point, q: Point, r: Point) -> f64 {
    (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_segments_are_detected_and_touching_ones_are_not() {
        let p = |x: f64, y: f64| Point::new(x, y);
        assert!(proper_intersection(
            p(0.0, 5.0),
            p(10.0, 5.0),
            p(5.0, 0.0),
            p(5.0, 10.0)
        ));
        // Endpoint touching a segment is not a proper crossing.
        assert!(!proper_intersection(
            p(0.0, 5.0),
            p(5.0, 5.0),
            p(5.0, 0.0),
            p(5.0, 10.0)
        ));
        assert!(!proper_intersection(
            p(0.0, 0.0),
            p(4.0, 0.0),
            p(5.0, -1.0),
            p(5.0, 1.0)
        ));
    }

    #[test]
    fn front_matter_detection_reads_only_the_header() {
        let dir =
            std::env::temp_dir().join(format!("flexuml-check-all-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let flexuml = dir.join("doc.md");
        std::fs::write(&flexuml, "---\nflexuml: 1\ntype: class\n---\n# x\n").unwrap();
        let other = dir.join("notes.md");
        std::fs::write(&other, "# Notes\n\nflexuml: 1 appears in the body only\n").unwrap();
        assert!(is_flexuml_document(&flexuml));
        assert!(!is_flexuml_document(&other));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
