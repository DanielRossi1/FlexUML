//! Integration tests for `flexuml check-all` against a temporary directory tree.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VALID_CLASS: &str = "---
flexuml: 1
type: class
title: Valid
---

# Valid

```flexuml
id: valid
elements:
- id: customer
  kind: class
  name: Customer
  x: 0.0
  y: 0.0
  width: 120.0
  height: 60.0
- id: order
  kind: class
  name: Order
  x: 300.0
  y: 0.0
  width: 120.0
  height: 60.0
relationships:
- id: placed
  kind: association
  from: customer
  to: order
```
";

const INVALID_REFERENCE: &str = "---
flexuml: 1
type: class
title: Invalid
---

# Invalid

```flexuml
id: invalid
elements:
- id: customer
  kind: class
  name: Customer
  x: 0.0
  y: 0.0
  width: 120.0
  height: 60.0
relationships:
- id: broken
  kind: association
  from: customer
  to: ghost
```
";

const OVERLAPPING: &str = "---
flexuml: 1
type: class
title: Overlapping
---

# Overlapping

```flexuml
id: overlapping
elements:
- id: first
  kind: class
  name: First
  x: 0.0
  y: 0.0
  width: 120.0
  height: 60.0
- id: second
  kind: class
  name: Second
  x: 10.0
  y: 10.0
  width: 120.0
  height: 60.0
```
";

const CROSSING_FLOWS: &str = "---
flexuml: 1
type: dfd
title: Crossing
---

# Crossing

```flexuml
id: crossing
elements:
- id: p1
  kind: dfd_process
  name: P1
  x: 0.0
  y: 200.0
  width: 100.0
  height: 60.0
- id: p2
  kind: dfd_process
  name: P2
  x: 300.0
  y: 200.0
  width: 100.0
  height: 60.0
- id: p3
  kind: dfd_process
  name: P3
  x: 150.0
  y: 0.0
  width: 100.0
  height: 60.0
- id: p4
  kind: dfd_process
  name: P4
  x: 150.0
  y: 400.0
  width: 100.0
  height: 60.0
relationships:
- id: horizontal
  kind: data_flow
  from: p1
  to: p2
- id: vertical
  kind: data_flow
  from: p3
  to: p4
```
";

const PLAIN_MARKDOWN: &str =
    "# Notes\n\nNot a diagram. The word flexuml: 1 appears only in the body.\n";

/// A temporary directory tree removed when dropped.
struct Tree {
    root: PathBuf,
}

impl Tree {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("flexuml-check-all-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flexuml"))
        .args(args)
        .output()
        .expect("run flexuml")
}

fn json_report(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("JSON report on stdout")
}

fn documents(report: &serde_json::Value) -> Vec<String> {
    report["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|document| document["path"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn valid_document_passes_and_invalid_document_fails() {
    let tree = Tree::new("semantic");
    tree.write("valid.md", VALID_CLASS);
    let dir = tree.path().to_str().unwrap();

    let passing = run(&["check-all", dir, "--format", "json"]);
    assert!(
        passing.status.success(),
        "{}",
        String::from_utf8_lossy(&passing.stderr)
    );
    let report = json_report(&passing);
    assert_eq!(report["totals"]["documents"], 1);
    assert_eq!(report["totals"]["semanticErrors"], 0);
    assert_eq!(report["totals"]["passed"], true);
    assert_eq!(report["documents"][0]["kind"], "class");

    tree.write("invalid.md", INVALID_REFERENCE);
    let failing = run(&["check-all", dir, "--format", "json"]);
    assert_eq!(failing.status.code(), Some(1));
    let report = json_report(&failing);
    assert_eq!(report["totals"]["documents"], 2);
    assert_eq!(report["totals"]["documentsWithSemanticErrors"], 1);
    assert_eq!(report["totals"]["passed"], false);
    let invalid = report["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|document| document["path"].as_str().unwrap().ends_with("invalid.md"))
        .unwrap();
    assert!(!invalid["semanticErrors"].as_array().unwrap().is_empty());
}

#[test]
fn non_flexuml_markdown_is_ignored() {
    let tree = Tree::new("plain");
    tree.write("valid.md", VALID_CLASS);
    tree.write("README.md", PLAIN_MARKDOWN);
    let output = run(&[
        "check-all",
        tree.path().to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success());
    let report = json_report(&output);
    assert_eq!(report["totals"]["markdownFiles"], 2);
    assert_eq!(report["totals"]["documents"], 1);
    assert_eq!(documents(&report).len(), 1);
    assert!(documents(&report)[0].ends_with("valid.md"));
}

#[test]
fn skips_build_output_dependencies_and_hidden_directories() {
    let tree = Tree::new("skipped");
    tree.write("valid.md", VALID_CLASS);
    tree.write("target/invalid.md", INVALID_REFERENCE);
    tree.write("node_modules/pkg/invalid.md", INVALID_REFERENCE);
    tree.write(".git/invalid.md", INVALID_REFERENCE);
    tree.write(".hidden/invalid.md", INVALID_REFERENCE);
    let output = run(&[
        "check-all",
        tree.path().to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = json_report(&output);
    assert_eq!(report["totals"]["documents"], 1);
    assert_eq!(report["totals"]["semanticErrors"], 0);
}

#[test]
fn layout_issues_fail_only_in_strict_mode() {
    let tree = Tree::new("strict");
    tree.write("overlap.md", OVERLAPPING);
    let dir = tree.path().to_str().unwrap();

    let lenient = run(&["check-all", dir]);
    assert!(lenient.status.success());
    let text = String::from_utf8_lossy(&lenient.stdout);
    assert!(text.contains("WARN"), "{text}");
    assert!(text.contains("node_overlap"), "{text}");

    let strict = run(&["check-all", dir, "--strict"]);
    assert_eq!(strict.status.code(), Some(1));
}

#[test]
fn include_crossings_reports_crossing_edges() {
    let tree = Tree::new("crossings");
    tree.write("crossing.md", CROSSING_FLOWS);
    let dir = tree.path().to_str().unwrap();

    let without = json_report(&run(&["check-all", dir, "--format", "json"]));
    assert_eq!(without["totals"]["layoutIssues"], 0);

    let with = json_report(&run(&[
        "check-all",
        dir,
        "--format",
        "json",
        "--include-crossings",
    ]));
    assert_eq!(with["totals"]["layoutIssues"], 1);
    assert_eq!(
        with["documents"][0]["layoutIssues"][0]["kind"],
        "edge_crossing"
    );
}

#[test]
fn rejects_missing_directory_and_unknown_format() {
    let missing = run(&["check-all", "/nonexistent/flexuml-check-all"]);
    assert_eq!(missing.status.code(), Some(1));
    let tree = Tree::new("format");
    let bad = run(&[
        "check-all",
        tree.path().to_str().unwrap(),
        "--format",
        "xml",
    ]);
    assert_eq!(bad.status.code(), Some(1));
}
