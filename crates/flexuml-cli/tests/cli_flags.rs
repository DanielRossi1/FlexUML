//! Option handling shared by every `flexuml` command: unknown options are
//! rejected, documented options still work, and `--help` and `--version`
//! need no file.

use std::path::PathBuf;
use std::process::{Command, Output};

const DOCUMENT: &str = "---
flexuml: 1
type: class
title: Flags
---

# Flags

```flexuml
id: flags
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

/// Every command with one plain invocation that would succeed.
const COMMANDS: &[&str] = &[
    "catalog",
    "new",
    "validate",
    "check",
    "layout",
    "route",
    "palette",
    "export",
    "examples",
    "check-all",
    "import",
];

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("flexuml-cli-flags-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str, content: &str) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn dir(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn flexuml(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flexuml"))
        .args(args)
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn unknown_option_is_rejected_for_every_command() {
    let scratch = Scratch::new("unknown");
    let file = scratch.file("doc.md", DOCUMENT);
    let mermaid = scratch.file("flow.mmd", "graph TD\nA-->B\n");
    let dir = scratch.dir();
    let cases: Vec<Vec<&str>> = vec![
        vec!["catalog", "--bogus"],
        vec!["new", "class", "--bogus"],
        vec!["validate", &file, "--bogus"],
        vec!["check", &file, "--bogus"],
        vec!["layout", &file, "--bogus"],
        vec!["route", &file, "--bogus"],
        vec!["palette", &file, "--bogus"],
        vec!["export", &file, "--format", "svg", "--bogus"],
        vec!["examples", &dir, "--bogus"],
        vec!["check-all", &dir, "--bogus"],
        vec!["import", &mermaid, "--bogus"],
        vec!["import", &dir, "--in-place", "--bogus"],
    ];
    for args in cases {
        let output = flexuml(&args);
        assert!(!output.status.success(), "{args:?} must fail");
        assert!(
            stderr(&output).contains("unknown option `--bogus`"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn every_command_lists_its_own_unknown_option_error() {
    for command in COMMANDS {
        let output = flexuml(&[command, "--no-such-flag"]);
        assert!(!output.status.success(), "{command} must fail");
        assert!(
            stderr(&output).contains(&format!("for `flexuml {command}`")),
            "{command}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn option_from_another_command_is_rejected() {
    let scratch = Scratch::new("foreign");
    let file = scratch.file("doc.md", DOCUMENT);
    let output = flexuml(&["export", &file, "--format", "svg", "--strict"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unknown option `--strict`"));
    let output = flexuml(&["new", "class", "--format", "svg"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unknown option `--format`"));
}

#[test]
fn value_option_without_value_is_rejected() {
    let scratch = Scratch::new("novalue");
    let file = scratch.file("doc.md", DOCUMENT);
    let output = flexuml(&["export", &file, "--format"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("`--format` needs a value"));
}

#[test]
fn documented_validation_options_still_work() {
    let scratch = Scratch::new("validate");
    let file = scratch.file("doc.md", DOCUMENT);
    let output = flexuml(&[
        "validate",
        &file,
        "--strict",
        "--json",
        "--no-isolated",
        "--count-crossings",
        "--node-margin",
        "24",
        "--edge-margin",
        "24",
        "--edge-edge-margin",
        "16",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["check", &file, "--strict", "--ignore-isolated"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["check", &file, "--metrics", "--auto-layout", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn documented_layout_and_route_options_still_work() {
    let scratch = Scratch::new("layout");
    let file = scratch.file("doc.md", DOCUMENT);
    let output = flexuml(&["layout", &file, "--direction", "tb", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["route", &file, "--json", "--count-crossings"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["palette", &file, "--name", "pastel"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn documented_export_options_still_work() {
    let scratch = Scratch::new("export");
    let file = scratch.file("doc.md", DOCUMENT);
    let out = scratch.path("out.svg");
    let output = flexuml(&[
        "export",
        &file,
        "--format",
        "svg",
        "-o",
        &out,
        "--no-frame",
        "--no-title",
        "--no-title-block",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(std::path::Path::new(&out).exists());
}

#[test]
fn documented_check_all_options_still_work() {
    let scratch = Scratch::new("checkall");
    scratch.file("doc.md", DOCUMENT);
    let dir = scratch.dir();
    let output = flexuml(&[
        "check-all",
        &dir,
        "--strict",
        "--include-crossings",
        "--format",
        "github",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["check-all", &dir, "--format", "json", "--no-isolated"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = flexuml(&["check-all", &dir, "--json", "--fix", "--count-crossings"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn documented_import_options_still_work() {
    let scratch = Scratch::new("import");
    let mermaid = scratch.file("flow.mmd", "graph TD\nA-->B\n");
    let out = scratch.path("flow.flexuml.md");
    let output = flexuml(&[
        "import",
        &mermaid,
        "-o",
        &out,
        "--direction",
        "lr",
        "--force",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let markdown = scratch.file("doc.md", "# Title\n\n```mermaid\ngraph TD\nA-->B\n```\n");
    let output = flexuml(&[
        "import",
        &markdown,
        "--in-place",
        "--dry-run",
        "--force",
        "--diagrams-dir",
        &scratch.path("figures"),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn documented_new_catalog_and_examples_options_still_work() {
    let scratch = Scratch::new("create");
    let out = scratch.path("new.md");
    let output = flexuml(&[
        "new", "class", "--title", "Checkout", "-o", &out, "--sample", "--force",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let catalog = scratch.path("catalog.json");
    let output = flexuml(&["catalog", "--out", &catalog]);
    assert!(output.status.success(), "{}", stderr(&output));
    let examples = scratch.path("examples");
    let output = flexuml(&["examples", &examples, "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn every_command_prints_its_help_without_a_file() {
    for command in COMMANDS {
        for flag in ["--help", "-h"] {
            let output = flexuml(&[command, flag]);
            assert!(
                output.status.success(),
                "{command} {flag}: {}",
                stderr(&output)
            );
            let text = stdout(&output);
            assert!(text.starts_with("Usage:"), "{command}: {text}");
            assert!(
                text.contains(&format!("flexuml {command} ")),
                "{command}: {text}"
            );
        }
    }
}

#[test]
fn help_of_a_command_lists_only_that_command() {
    let output = flexuml(&["export", "--help"]);
    let text = stdout(&output);
    assert!(text.contains("flexuml export"));
    assert!(!text.contains("flexuml catalog"));
    assert!(!text.contains("flexuml check-all"));
}

#[test]
fn help_command_accepts_a_command_name() {
    let output = flexuml(&["help", "check-all"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("flexuml check-all"));
}

#[test]
fn version_flags_print_the_package_version() {
    let expected = format!("flexuml {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let output = flexuml(&[flag]);
        assert!(output.status.success(), "{flag}: {}", stderr(&output));
        assert_eq!(stdout(&output), expected, "{flag}");
    }
}
