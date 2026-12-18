//! `flexuml import --in-place`: migrates the ```mermaid blocks of Markdown
//! files to FlexUML diagrams. Each supported block is imported to a FlexUML
//! document, exported to SVG, and replaced in the source by an image link plus
//! a link to the diagram. Everything else in the source is kept byte for byte.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use flexuml_application::{DocumentStore, ExportFormat, ImportFormat};
use flexuml_import::{mermaid_blocks, MermaidBlock};
use flexuml_storage::FileDocumentStore;

use crate::{file_slug, positional, service, take_option, unique_path};

const SKIPPED_DIRECTORIES: &[&str] = &["target", ".git", "node_modules"];

#[derive(Default)]
struct Counts {
    migrated: usize,
    skipped: usize,
    failed: usize,
    errors: usize,
}

struct Options {
    diagrams_dir: Option<PathBuf>,
    dry_run: bool,
    force: bool,
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let input = positional(
        args,
        &["--diagrams-dir", "-o", "--out", "--out-dir", "--direction"],
    )
    .first()
    .cloned()
    .ok_or_else(|| "specify the Markdown file or directory to migrate".to_owned())?;
    let options = Options {
        diagrams_dir: take_option(args, "--diagrams-dir").map(PathBuf::from),
        dry_run: args.iter().any(|arg| arg == "--dry-run"),
        force: args.iter().any(|arg| arg == "--force"),
    };
    let root = Path::new(&input);
    let mut files = Vec::new();
    if root.is_dir() {
        collect_markdown(root, &mut files)?;
        files.sort();
    } else if root.is_file() {
        files.push(root.to_path_buf());
    } else {
        return Err(format!("`{input}` is not a file or directory"));
    }

    let mut counts = Counts::default();
    let mut taken: BTreeSet<PathBuf> = BTreeSet::new();
    let mut touched = 0;
    for file in &files {
        if root.is_dir() && is_flexuml_document(file) {
            continue;
        }
        if migrate_file(file, &options, &mut taken, &mut counts)? {
            touched += 1;
        }
    }
    let verb = if options.dry_run {
        "would migrate"
    } else {
        "migrated"
    };
    println!(
        "{verb} {} block(s) in {touched} file(s); skipped {}; failed {}",
        counts.migrated, counts.skipped, counts.failed
    );
    if counts.errors > 0 {
        return Err(format!(
            "{} error(s) while migrating; see the warnings above",
            counts.errors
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
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot read `{}`: {error}", path.display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if file_type.is_dir() {
            if !SKIPPED_DIRECTORIES.contains(&name.as_str()) {
                collect_markdown(&path, out)?;
            }
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// True when the opening front matter declares `flexuml: 1`.
fn is_flexuml_document(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return false;
    }
    lines
        .take_while(|line| line.trim() != "---")
        .any(|line| line.trim() == "flexuml: 1")
}

/// Migrates one file; returns whether it had blocks to migrate.
fn migrate_file(
    file: &Path,
    options: &Options,
    taken: &mut BTreeSet<PathBuf>,
    counts: &mut Counts,
) -> Result<bool, String> {
    let Ok(source) = std::fs::read_to_string(file) else {
        eprintln!(
            "warning: {}: not readable as UTF-8 text, skipped",
            file.display()
        );
        return Ok(false);
    };
    if !source.contains("mermaid") {
        return Ok(false);
    }
    let blocks = mermaid_blocks(&source);
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let stem = file
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_owned());
    let base_dir = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let diagrams_dir = options
        .diagrams_dir
        .clone()
        .unwrap_or_else(|| base_dir.join("diagrams"));

    // line index (0-based) of an opening fence -> (closing index, replacement)
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    for (number, block) in blocks.iter().enumerate() {
        let shown = format!("{}:{}", file.display(), block.open_line);
        if !block.supported {
            eprintln!("warning: {shown}: unsupported Mermaid diagram type, left untouched");
            counts.skipped += 1;
            continue;
        }
        let outcome = migrate_block(
            file,
            &stem,
            number + 1,
            block,
            &diagrams_dir,
            options,
            taken,
        );
        match outcome {
            Err(error) => {
                eprintln!("error: {shown}: {error}, left untouched");
                counts.failed += 1;
                counts.errors += 1;
            }
            Ok(Outcome::Replaced(link)) => {
                let open = block.open_line - 1;
                let close = block.close_line - 1;
                replacements.push((open, close, link));
                counts.migrated += 1;
            }
            Ok(Outcome::Skipped(reason)) => {
                eprintln!("warning: {shown}: {reason}, left untouched");
                counts.skipped += 1;
            }
            Ok(Outcome::Failed(reason)) => {
                eprintln!("warning: {shown}: {reason}, left untouched");
                counts.failed += 1;
            }
        }
    }
    if replacements.is_empty() {
        return Ok(false);
    }

    let mut rewritten = String::with_capacity(source.len());
    let mut index = 0;
    let mut pending = replacements.into_iter().peekable();
    while index < lines.len() {
        match pending.peek() {
            Some(&(open, close, _)) if open == index => {
                let (_, _, link) = pending.next().unwrap_or((0, 0, String::new()));
                rewritten.push_str(&render_replacement(&lines[open..=close], &link));
                index = close + 1;
            }
            _ => {
                rewritten.push_str(lines[index]);
                index += 1;
            }
        }
    }
    if options.dry_run {
        println!("would rewrite {}", file.display());
    } else {
        if let Err(error) = FileDocumentStore::new().write(&file.to_string_lossy(), &rewritten) {
            eprintln!("error: {error}; `{}` left unchanged", file.display());
            counts.errors += 1;
            return Ok(false);
        }
        println!("Updated {}", file.display());
    }
    Ok(true)
}

enum Outcome {
    /// The two Markdown lines (without line endings) that replace the block.
    Replaced(String),
    Skipped(String),
    Failed(String),
}

fn migrate_block(
    file: &Path,
    stem: &str,
    number: usize,
    block: &MermaidBlock,
    diagrams_dir: &Path,
    options: &Options,
    taken: &mut BTreeSet<PathBuf>,
) -> Result<Outcome, String> {
    let fallback = format!("{stem}-{number}");
    let name_source = block.heading.clone().unwrap_or_else(|| fallback.clone());
    let report = service()
        .import_mermaid(&block.source, ImportFormat::Mermaid, &name_source, None)
        .map_err(|error| error.to_string())?;
    let body_start = block.open_line;
    for issue in &report.issues {
        let level = if issue.fatal { "error" } else { "warning" };
        eprintln!(
            "{level}: {}:{}: {}",
            file.display(),
            body_start + issue.line.max(1),
            issue.message
        );
    }
    let [imported] = &report.diagrams[..] else {
        let reason = report.issues.iter().find(|issue| issue.fatal).map_or_else(
            || "import produced no diagram".to_owned(),
            |i| i.message.clone(),
        );
        return Ok(Outcome::Failed(format!("import failed ({reason})")));
    };

    let slug = match &block.heading {
        Some(heading) => file_slug(heading, number - 1),
        None => file_slug(&fallback, number - 1),
    };
    let document = unique_path(&diagrams_dir.join(format!("{slug}.flexuml.md")), taken);
    let image = svg_path(&document);
    if !options.force {
        for target in [&document, &image] {
            if target.exists() {
                return Ok(Outcome::Skipped(format!(
                    "`{}` already exists (use --force)",
                    target.display()
                )));
            }
        }
    }
    taken.insert(document.clone());

    let base_dir = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let title = imported.label.replace(['[', ']'], "");
    let document_name = document
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let link = format!(
        "![{title}]({})\n<sub>Source: [{document_name}]({}) (FlexUML)</sub>",
        relative_link(base_dir, &image),
        relative_link(base_dir, &document)
    );
    if options.dry_run {
        println!(
            "would create {} and {}, replacing lines {}-{} of {}",
            document.display(),
            image.display(),
            block.open_line,
            block.close_line,
            file.display()
        );
        return Ok(Outcome::Replaced(link));
    }
    if let Some(parent) = document.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create `{}`: {error}", parent.display()))?;
    }
    let service = service();
    service
        .save(&document.to_string_lossy(), &imported.diagram)
        .map_err(|error| error.to_string())?;
    service
        .save_export(
            &image.to_string_lossy(),
            &imported.diagram,
            ExportFormat::Svg,
        )
        .map_err(|error| error.to_string())?;
    println!("Created {} and {}", document.display(), image.display());
    Ok(Outcome::Replaced(link))
}

fn svg_path(document: &Path) -> PathBuf {
    let name = document
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = name.strip_suffix(".flexuml.md").unwrap_or(&name);
    document.with_file_name(format!("{stem}.svg"))
}

/// Replacement text for the block lines, using the block's own line endings
/// and the indentation of its opening fence.
fn render_replacement(block_lines: &[&str], link: &str) -> String {
    let open = block_lines.first().copied().unwrap_or("");
    let last = block_lines.last().copied().unwrap_or("");
    let indent: String = open
        .chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect();
    let ending = |line: &str| {
        if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        }
    };
    let separator = match ending(open) {
        "" => "\n",
        other => other,
    };
    let mut out = String::new();
    let mut rows = link.split('\n').peekable();
    while let Some(row) = rows.next() {
        out.push_str(&indent);
        out.push_str(row);
        out.push_str(if rows.peek().is_some() {
            separator
        } else {
            ending(last)
        });
    }
    out
}

/// Relative path from `from_dir` to `target` with forward slashes, escaped for
/// a Markdown link destination.
fn relative_link(from_dir: &Path, target: &Path) -> String {
    let from = std::path::absolute(from_dir).unwrap_or_else(|_| from_dir.to_path_buf());
    let to = std::path::absolute(target).unwrap_or_else(|_| target.to_path_buf());
    let from: Vec<Component> = from.components().collect();
    let to: Vec<Component> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = Vec::new();
    for _ in common..from.len() {
        parts.push("..".to_owned());
    }
    for component in &to[common..] {
        parts.push(component.as_os_str().to_string_lossy().to_string());
    }
    parts
        .join("/")
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
}
