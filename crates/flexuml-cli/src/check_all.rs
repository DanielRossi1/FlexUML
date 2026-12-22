//! `check-all`: validates every FlexUML document below a directory.
//!
//! Markdown files are walked recursively (skipping `target/`, `node_modules/`
//! and hidden directories). A file is a FlexUML document when its YAML front
//! matter declares `flexuml: 1`; only the front matter is read to decide that.
//! `--format github` prints GitHub Actions workflow commands, and `--fix`
//! re-routes the relationships of documents whose routes change.

use std::fs::File;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};

use flexuml_domain::{
    check_layout, reroute_relationships, Diagram, LayoutIssueKind, LayoutOptions,
};
use flexuml_markdown::FlexMarkdownCodec;
use serde_json::{json, Value};

use super::{positional, take_option};

/// Directory names that are never searched.
const SKIPPED_DIRECTORIES: &[&str] = &["target", "node_modules", ".git"];

/// Front matter is short; anything longer is not a FlexUML header.
const FRONT_MATTER_LINES: usize = 32;

/// A layout finding in the CLI report.
struct Issue {
    kind: &'static str,
    message: String,
    elements: Vec<String>,
    relationships: Vec<String>,
    /// True when the issue fails `--strict` under the current options.
    blocking: bool,
}

impl Issue {
    fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "message": self.message,
            "elements": self.elements,
            "relationships": self.relationships,
            "blocking": self.blocking,
        })
    }
}

struct Finding {
    path: String,
    kind: Option<String>,
    /// 1-based line of the opening ```flexuml fence (1 when there is none).
    line: usize,
    semantic_errors: Vec<String>,
    layout: Vec<Issue>,
}

/// True when edge crossings are reported and blocking: `--include-crossings`
/// or the global `--count-crossings` (`count_crossings_as_errors`).
fn crossings_included(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--count-crossings")
        || args.iter().any(|arg| arg == "--include-crossings")
}

pub fn cmd_check_all(args: &[String]) -> Result<(), String> {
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
    let fix = args.iter().any(|arg| arg == "--fix");
    // Edge crossings are informational unless `--include-crossings` (or the
    // global `--count-crossings`, which sets the option) makes the domain
    // treat them as blocking (they then fail `--strict`).
    let include_crossings = crossings_included(args);
    let format = if args.iter().any(|arg| arg == "--json") {
        "json".to_owned()
    } else {
        take_option(args, "--format").unwrap_or_else(|| "text".to_owned())
    };
    if !matches!(format.as_str(), "text" | "json" | "github") {
        return Err(format!(
            "unknown output format `{format}` (use text, json or github)"
        ));
    }

    let root = PathBuf::from(&directory);
    if !root.is_dir() {
        return Err(format!("`{directory}` is not a directory"));
    }
    let mut markdown = Vec::new();
    collect_markdown(&root, &mut markdown)?;
    markdown.sort();

    let (fixed, fix_errors) = if fix {
        fix_documents(&markdown, args, format != "json")?
    } else {
        (Vec::new(), Vec::new())
    };

    let codec = FlexMarkdownCodec::new();
    let documents_to_check: Vec<&PathBuf> = markdown
        .iter()
        .filter(|path| is_flexuml_document(path))
        .collect();
    // Documents are independent: check them on several threads, then take
    // the results in path order (the first unreadable file is the error).
    let results = par_map(documents_to_check.len(), |i| {
        let path = documents_to_check[i];
        let display = path.display().to_string();
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read `{display}`: {error}"))?;
        Ok::<Finding, String>(check_document(
            &codec,
            &display,
            &text,
            args,
            include_crossings,
        ))
    });
    let mut findings = Vec::new();
    for result in results {
        findings.push(result?);
    }

    let documents = findings.len();
    let with_semantic = findings
        .iter()
        .filter(|finding| !finding.semantic_errors.is_empty())
        .count();
    let with_layout = findings
        .iter()
        .filter(|finding| !finding.layout.is_empty())
        .count();
    let semantic_total: usize = findings.iter().map(|f| f.semantic_errors.len()).sum();
    let layout_total: usize = findings.iter().map(|f| f.layout.len()).sum();
    // Warnings (non-blocking kinds) never fail `--strict`.
    let blocking_total: usize = findings
        .iter()
        .map(|f| f.layout.iter().filter(|i| i.blocking).count())
        .sum();
    let passed = semantic_total == 0 && !(strict && blocking_total > 0);

    if format == "json" {
        let report = json!({
            "directory": directory,
            "strict": strict,
            "fixed": fixed,
            "documents": findings.iter().map(|finding| json!({
                "path": finding.path,
                "kind": finding.kind,
                "semanticErrors": finding.semantic_errors,
                "layoutIssues": finding.layout.iter().map(Issue::to_json).collect::<Vec<_>>(),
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
        say(&serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?)?;
    } else {
        for finding in &findings {
            if format == "github" {
                for line in github_lines(finding, strict) {
                    say(&line)?;
                }
            } else {
                print_text_finding(finding)?;
            }
        }
        say("")?;
        say(&format!(
            "Checked {documents} FlexUML document(s) of {} Markdown file(s) under {directory}",
            markdown.len()
        ))?;
        say(&format!(
            "Semantic errors: {semantic_total} in {with_semantic} document(s). Layout issues: {layout_total} in {with_layout} document(s){}",
            if strict { " (strict)" } else { "" }
        ))?;
    }

    if !fix_errors.is_empty() {
        return Err(format!(
            "{} document(s) could not be fixed: {}",
            fix_errors.len(),
            fix_errors.join("; ")
        ));
    }
    if semantic_total > 0 {
        return Err(format!(
            "{semantic_total} semantic validation error(s) in {with_semantic} document(s)"
        ));
    }
    if strict && blocking_total > 0 {
        return Err(format!(
            "{blocking_total} blocking layout issue(s) in {with_layout} document(s) (strict mode)"
        ));
    }
    Ok(())
}

/// Writes one line to stdout. A closed pipe (e.g. `| head`) is not an error:
/// the remaining output is dropped and the command keeps its normal status.
fn say(line: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match writeln!(out, "{line}") {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(format!("cannot write to stdout: {error}")),
    }
}

fn print_text_finding(finding: &Finding) -> Result<(), String> {
    let kind = finding.kind.as_deref().unwrap_or("unknown");
    if finding.semantic_errors.is_empty() && finding.layout.is_empty() {
        return say(&format!("OK      {} ({kind})", finding.path));
    }
    let status = if finding.semantic_errors.is_empty() {
        "WARN"
    } else {
        "FAIL"
    };
    say(&format!("{status}    {} ({kind})", finding.path))?;
    for error in &finding.semantic_errors {
        say(&format!("  error: {error}"))?;
    }
    for issue in &finding.layout {
        say(&format!("  warning: [{}] {}", issue.kind, issue.message))?;
    }
    Ok(())
}

/// One GitHub Actions workflow command per issue. `error` only where the
/// command fails: semantic errors always, and layout issues only when
/// `--strict` is set and the issue is blocking. Everything else is `warning`.
fn github_lines(finding: &Finding, strict: bool) -> Vec<String> {
    let mut lines: Vec<String> = finding
        .semantic_errors
        .iter()
        .map(|error| annotation("error", &finding.path, finding.line, "validation", error))
        .collect();
    lines.extend(finding.layout.iter().map(|issue| {
        let level = if strict && issue.blocking {
            "error"
        } else {
            "warning"
        };
        annotation(
            level,
            &finding.path,
            finding.line,
            issue.kind,
            &issue.message,
        )
    }));
    lines
}

fn annotation(level: &str, file: &str, line: usize, title: &str, message: &str) -> String {
    format!(
        "::{level} file={},line={line},title={}::{}",
        escape_property(file),
        escape_property(title),
        escape_data(message)
    )
}

/// Escapes a workflow command message as GitHub Actions expects.
fn escape_data(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes a workflow command property value (file, title, ...).
fn escape_property(value: &str) -> String {
    escape_data(value).replace(':', "%3A").replace(',', "%2C")
}

/// Line of the first ```flexuml fence, or 1 when the text has none.
fn flexuml_fence_line(text: &str) -> usize {
    text.lines()
        .position(|line| line.trim_start().starts_with("```flexuml"))
        .map_or(1, |index| index + 1)
}

/// Re-routes every FlexUML document in `paths` whose relationship routes
/// change, and saves it through the same use case as `flexuml route --apply`.
/// Rerouting only rewrites waypoints, so element positions never change.
/// Documents that cannot be opened or have semantic errors are left alone
/// (the check reports them), and read-only documents are never modified.
/// Returns the paths that were rewritten and the save errors; a failed save
/// does not stop the other documents from being fixed.
fn fix_documents(
    paths: &[PathBuf],
    args: &[String],
    announce: bool,
) -> Result<(Vec<String>, Vec<String>), String> {
    let documents: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| is_flexuml_document(path))
        .collect();
    // Each document is rerouted and saved by one worker. The announcements
    // and the result lists follow path order.
    let outcomes = par_map(documents.len(), |i| fix_document(documents[i], args));
    let mut fixed = Vec::new();
    let mut errors = Vec::new();
    for outcome in outcomes {
        match outcome {
            FixOutcome::Untouched => {}
            FixOutcome::ReadOnly(display) => {
                eprintln!("warning: {display} is read-only, not fixed");
            }
            FixOutcome::Fixed(display) => {
                if announce {
                    say(&format!("FIXED {display}"))?;
                }
                fixed.push(display);
            }
            FixOutcome::SaveFailed(display, error) => {
                eprintln!("error: cannot save `{display}`: {error}");
                errors.push(format!("`{display}`: {error}"));
            }
        }
    }
    Ok((fixed, errors))
}

enum FixOutcome {
    Untouched,
    ReadOnly(String),
    Fixed(String),
    SaveFailed(String, String),
}

fn fix_document(path: &Path, args: &[String]) -> FixOutcome {
    let display = path.display().to_string();
    let Ok(opened) = super::service().open(&display) else {
        return FixOutcome::Untouched;
    };
    let before = opened.diagram;
    if before.validate().is_err() {
        return FixOutcome::Untouched;
    }
    let mut routed = before.clone();
    let ids: Vec<String> = routed
        .relationships
        .iter()
        .map(|rel| rel.id.clone())
        .collect();
    let options = document_options(args, &before);
    reroute_relationships(&mut routed, &ids, &options);
    if waypoints(&before) == waypoints(&routed) {
        return FixOutcome::Untouched;
    }
    let read_only = std::fs::metadata(path).is_ok_and(|meta| meta.permissions().readonly());
    if read_only {
        return FixOutcome::ReadOnly(display);
    }
    match super::service().save(&display, &routed) {
        Ok(_) => FixOutcome::Fixed(display),
        Err(error) => FixOutcome::SaveFailed(display, error.to_string()),
    }
}

/// `(0..n).map(job)` on up to `worker_count()` scoped threads, results in
/// index order.
fn par_map<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let workers = flexuml_domain::layout::worker_count().min(n);
    if workers <= 1 {
        return (0..n).map(job).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: std::sync::Mutex<Vec<Option<T>>> =
        std::sync::Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let value = job(i);
                slots.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(value);
            });
        }
    });
    slots
        .into_inner()
        .unwrap_or_else(|e| e.into_inner())
        .into_iter()
        .map(|v| v.expect("every job ran"))
        .collect()
}

fn waypoints(diagram: &Diagram) -> Vec<Vec<(f64, f64)>> {
    diagram
        .relationships
        .iter()
        .map(|rel| {
            rel.waypoints
                .iter()
                .map(|point| (point.x, point.y))
                .collect()
        })
        .collect()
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

/// Margins from the document, overridden by flags. Crossings blocking when
/// `--include-crossings` is given.
fn document_options(args: &[String], diagram: &flexuml_domain::Diagram) -> LayoutOptions {
    let options = super::layered_options(args, Some(diagram));
    if crossings_included(args) {
        options.with_crossings_as_errors()
    } else {
        options
    }
}

fn check_document(
    codec: &FlexMarkdownCodec,
    path: &str,
    text: &str,
    args: &[String],
    include_crossings: bool,
) -> Finding {
    let line = flexuml_fence_line(text);
    let diagram = match codec.decode_diagram(text) {
        Ok(diagram) => diagram,
        Err(error) => {
            return Finding {
                path: path.to_owned(),
                kind: None,
                line,
                semantic_errors: vec![error.to_string()],
                layout: Vec::new(),
            };
        }
    };
    let semantic_errors: Vec<String> = match diagram.validate() {
        Ok(()) => Vec::new(),
        Err(issues) => issues.iter().map(|issue| issue.to_string()).collect(),
    };
    let options = &document_options(args, &diagram);
    let layout = check_layout(&diagram, options)
        .into_iter()
        .filter(|issue| include_crossings || issue.kind != LayoutIssueKind::EdgeCrossing)
        .map(|issue| Issue {
            kind: issue.kind.id(),
            blocking: issue.kind.is_blocking(options),
            message: issue.message,
            elements: issue.elements,
            relationships: issue.relationships,
        })
        .chain(diagram.warnings().into_iter().map(|warning| Issue {
            kind: "design",
            blocking: false,
            message: warning.to_string(),
            elements: Vec::new(),
            relationships: Vec::new(),
        }))
        .collect();
    Finding {
        path: path.to_owned(),
        kind: Some(diagram.kind.id().to_owned()),
        line,
        semantic_errors,
        layout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::DiagramKind;
    use flexuml_samples::sample_diagram;

    fn fresh_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("flexuml-check-all-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn count_crossings_option_is_an_alias_of_include_crossings() {
        let flag = vec!["dir".to_owned(), "--include-crossings".to_owned()];
        let counted = vec!["dir".to_owned(), "--count-crossings".to_owned()];
        let none = vec!["dir".to_owned()];
        assert!(!crossings_included(&none));
        assert!(crossings_included(&flag));
        assert!(crossings_included(&counted));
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

    #[test]
    fn github_escaping_follows_workflow_command_rules() {
        assert_eq!(escape_data("50%\r\nok"), "50%25%0D%0Aok");
        assert_eq!(escape_property("a:b,c%\n"), "a%3Ab%2Cc%25%0A");
        assert_eq!(
            annotation("error", "docs/a:b,c.md", 7, "edge_crossing", "x\ny"),
            "::error file=docs/a%3Ab%2Cc.md,line=7,title=edge_crossing::x%0Ay"
        );
    }

    #[test]
    fn github_lines_for_a_document_with_a_semantic_error() {
        let text = "---\nflexuml: 1\ntype: gantt\ntitle: X\n---\n\n```flexuml\nid: x\n```\n";
        let codec = FlexMarkdownCodec::new();
        let finding = check_document(&codec, "doc.md", text, &[], false);
        assert!(!finding.semantic_errors.is_empty());
        let lines = github_lines(&finding, false);
        assert_eq!(lines.len(), finding.semantic_errors.len());
        assert!(
            lines[0].starts_with("::error file=doc.md,line=7,title=validation::"),
            "{}",
            lines[0]
        );
    }

    #[test]
    fn github_levels_follow_blocking_flag() {
        let finding = Finding {
            path: "a.md".to_owned(),
            kind: Some("class".to_owned()),
            line: 3,
            semantic_errors: Vec::new(),
            layout: vec![
                Issue {
                    kind: "edge_through_node",
                    message: "blocks".to_owned(),
                    elements: Vec::new(),
                    relationships: Vec::new(),
                    blocking: true,
                },
                Issue {
                    kind: "edge_crossing",
                    message: "info".to_owned(),
                    elements: Vec::new(),
                    relationships: Vec::new(),
                    blocking: false,
                },
            ],
        };
        assert_eq!(
            github_lines(&finding, true),
            vec![
                "::error file=a.md,line=3,title=edge_through_node::blocks",
                "::warning file=a.md,line=3,title=edge_crossing::info",
            ]
        );
    }

    #[test]
    fn github_layout_issues_are_warnings_without_strict() {
        let finding = Finding {
            path: "a.md".to_owned(),
            kind: Some("class".to_owned()),
            line: 3,
            semantic_errors: Vec::new(),
            layout: vec![Issue {
                kind: "edge_through_node",
                message: "blocks".to_owned(),
                elements: Vec::new(),
                relationships: Vec::new(),
                blocking: true,
            }],
        };
        assert_eq!(
            github_lines(&finding, false),
            vec!["::warning file=a.md,line=3,title=edge_through_node::blocks"]
        );
    }

    #[test]
    fn fix_rewrites_only_documents_whose_routes_change() {
        let options = LayoutOptions::default();
        let dir = fresh_dir("fix");

        let mut routed = sample_diagram(DiagramKind::Class);
        let ids: Vec<String> = routed.relationships.iter().map(|r| r.id.clone()).collect();
        reroute_relationships(&mut routed, &ids, &options);
        let routed_path = dir.join("a-routed.md");
        let routed_text = crate::service().encode_markdown(&routed).unwrap();
        std::fs::write(&routed_path, &routed_text).unwrap();

        let mut unrouted = sample_diagram(DiagramKind::Class);
        for rel in &mut unrouted.relationships {
            rel.waypoints.clear();
        }
        let unrouted_path = dir.join("b-unrouted.md");
        let unrouted_text = crate::service().encode_markdown(&unrouted).unwrap();
        std::fs::write(&unrouted_path, &unrouted_text).unwrap();

        let paths = vec![routed_path.clone(), unrouted_path.clone()];
        let (fixed, _) = fix_documents(&paths, &[], false).unwrap();
        assert_eq!(fixed, vec![unrouted_path.display().to_string()]);

        assert_eq!(std::fs::read_to_string(&routed_path).unwrap(), routed_text);
        let after_text = std::fs::read_to_string(&unrouted_path).unwrap();
        assert_ne!(after_text, unrouted_text);
        assert!(after_text.starts_with("---\nflexuml: 1\n"));

        let after = crate::service()
            .open(&unrouted_path.display().to_string())
            .unwrap()
            .diagram;
        let positions = |d: &Diagram| -> Vec<(String, f64, f64)> {
            d.elements
                .iter()
                .map(|el| (el.id.clone(), el.x, el.y))
                .collect()
        };
        assert_eq!(positions(&after), positions(&unrouted));
        assert_ne!(waypoints(&after), waypoints(&unrouted));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
