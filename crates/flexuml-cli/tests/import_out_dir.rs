//! `flexuml import` with several blocks that share a heading.

use std::process::Command;

#[test]
fn blocks_under_one_heading_get_numbered_files() {
    let dir = std::env::temp_dir().join(format!("flexuml-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("doc.md");
    std::fs::write(
        &source,
        "# Same\n```mermaid\ngraph TD\nA-->B\n```\n```mermaid\ngraph TD\nC-->D\n```\n",
    )
    .unwrap();
    let out = dir.join("out");
    let status = Command::new(env!("CARGO_BIN_EXE_flexuml"))
        .args([
            "import",
            source.to_str().unwrap(),
            "--out-dir",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(out.join("same.flexuml.md").exists());
    assert!(out.join("same-2.flexuml.md").exists());
    std::fs::remove_dir_all(&dir).ok();
}
