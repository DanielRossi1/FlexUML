//! `flexuml import --in-place` on temporary directories.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flexuml-inplace-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flexuml"))
        .arg("import")
        .args(args)
        .output()
        .unwrap()
}

const DOC: &str = "# Title\n\nIntro text.\n\n## Flow\n\n```mermaid\ngraph TD\nA-->B\n```\n\nBetween.\n\n```mermaid\ngantt\n  title x\n```\n\nEnd without newline";

fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                out.push(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn block_is_replaced_by_image_and_source_link() {
    let dir = fresh("replace");
    let file = dir.join("doc.md");
    std::fs::write(&file, DOC).unwrap();
    let output = run(&[file.to_str().unwrap(), "--in-place"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&file).unwrap();
    let expected = "Intro text.\n\n## Flow\n\n![Flow](diagrams/flow.svg)\n<sub>Source: [flow.flexuml.md](diagrams/flow.flexuml.md) (FlexUML)</sub>\n\nBetween.\n\n```mermaid\ngantt\n  title x\n```\n\nEnd without newline";
    assert!(text.ends_with(expected), "{text}");
    assert!(text.starts_with("# Title\n"));
    assert!(dir.join("diagrams/flow.flexuml.md").exists());
    assert!(std::fs::read_to_string(dir.join("diagrams/flow.svg"))
        .unwrap()
        .contains("<svg"));
    // the unsupported block stayed and was reported
    assert!(String::from_utf8_lossy(&output.stderr).contains("left untouched"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("migrated 1 block(s)"));
}

#[test]
fn bare_file_name_links_to_relative_diagram_paths() {
    let dir = fresh("bare");
    std::fs::write(dir.join("alpha.md"), DOC).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_flexuml"))
        .current_dir(&dir)
        .args(["import", "alpha.md", "--in-place"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(dir.join("alpha.md")).unwrap();
    assert!(text.contains("![Flow](diagrams/flow.svg)"), "{text}");
    assert!(
        text.contains("[flow.flexuml.md](diagrams/flow.flexuml.md)"),
        "{text}"
    );
}

#[test]
fn crlf_line_endings_are_preserved() {
    let dir = fresh("crlf");
    let file = dir.join("doc.md");
    std::fs::write(&file, DOC.replace('\n', "\r\n")).unwrap();
    assert!(run(&[file.to_str().unwrap(), "--in-place"])
        .status
        .success());
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        text.matches('\n').count(),
        text.matches("\r\n").count(),
        "{text:?}"
    );
    assert!(text.contains("![Flow](diagrams/flow.svg)\r\n<sub>"));
}

#[test]
fn dry_run_writes_nothing() {
    let dir = fresh("dry");
    let file = dir.join("doc.md");
    std::fs::write(&file, DOC).unwrap();
    let output = run(&[file.to_str().unwrap(), "--in-place", "--dry-run"]);
    assert!(output.status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), DOC);
    assert_eq!(tree(&dir), vec!["doc.md"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("would create"));
}

#[test]
fn second_run_changes_nothing() {
    let dir = fresh("idem");
    let file = dir.join("doc.md");
    std::fs::write(&file, "# T\n\n```mermaid\ngraph TD\nA-->B\n```\n").unwrap();
    assert!(run(&[file.to_str().unwrap(), "--in-place"])
        .status
        .success());
    let first = std::fs::read_to_string(&file).unwrap();
    let files = tree(&dir);
    assert!(run(&[file.to_str().unwrap(), "--in-place"])
        .status
        .success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
    assert_eq!(tree(&dir), files);
}

#[test]
fn existing_targets_are_not_overwritten_without_force() {
    let dir = fresh("force");
    let file = dir.join("doc.md");
    let source = "# T\n\n```mermaid\ngraph TD\nA-->B\n```\n";
    std::fs::write(&file, source).unwrap();
    std::fs::create_dir_all(dir.join("diagrams")).unwrap();
    std::fs::write(dir.join("diagrams/t.svg"), "keep").unwrap();
    assert!(run(&[file.to_str().unwrap(), "--in-place"])
        .status
        .success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
    assert_eq!(
        std::fs::read_to_string(dir.join("diagrams/t.svg")).unwrap(),
        "keep"
    );
    assert!(run(&[file.to_str().unwrap(), "--in-place", "--force"])
        .status
        .success());
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("![T](diagrams/t.svg)"));
}

#[test]
fn directory_mode_recurses_skips_excluded_and_flexuml_documents() {
    let dir = fresh("tree");
    let block = "```mermaid\nsequenceDiagram\nA->>B: hi\n```\n";
    std::fs::create_dir_all(dir.join("docs/sub")).unwrap();
    std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
    std::fs::write(dir.join("docs/a.md"), format!("# One\n\n{block}")).unwrap();
    std::fs::write(dir.join("docs/sub/b.md"), format!("# One\n\n{block}")).unwrap();
    std::fs::write(dir.join("node_modules/x/c.md"), block).unwrap();
    std::fs::write(
        dir.join("docs/f.md"),
        format!("---\nflexuml: 1\n---\n{block}"),
    )
    .unwrap();
    let output = run(&[
        dir.to_str().unwrap(),
        "--in-place",
        "--diagrams-dir",
        dir.join("out").to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // same heading in two files: unique names in the shared directory
    assert!(dir.join("out/one.svg").exists() && dir.join("out/one-2.svg").exists());
    assert!(std::fs::read_to_string(dir.join("docs/sub/b.md"))
        .unwrap()
        .contains("../../out/"));
    assert!(std::fs::read_to_string(dir.join("node_modules/x/c.md"))
        .unwrap()
        .contains("```mermaid"));
    assert!(std::fs::read_to_string(dir.join("docs/f.md"))
        .unwrap()
        .contains("```mermaid"));
}
