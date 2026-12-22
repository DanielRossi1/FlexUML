//! Driving adapter (CLI) for FlexUML.
//!
//! Demonstrates that the application core is delivery-agnostic: the same use
//! cases are driven here from a terminal and from the desktop GUI.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use flexuml_application::{
    AppError, DiagramExporter, DiagramImporter, DiagramUseCases, DocumentStore, ExportFormat,
    ImportFormat, MarkdownCodec, ProfileDefaults,
};
use flexuml_domain::{
    all_elements, all_relationships, auto_layout, check_layout, find_element, find_relationship,
    isolated_elements, relationship_label_anchors, reroute_relationships, DiagramKind,
    LayoutDirection, LayoutOptions, DIAGRAM_SPECS,
};
use flexuml_export::{export_options, CompositeExporter, DecorSwitches};
use flexuml_import::MermaidImporter;
use flexuml_markdown::FlexMarkdownCodec;
use flexuml_samples::{all_samples, sample_diagram};
use flexuml_storage::FileDocumentStore;

mod check_all;
mod import_in_place;
mod layout_metrics;

fn service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    let importer: Arc<dyn DiagramImporter> = Arc::new(MermaidImporter::new());
    Arc::new(flexuml_application::DiagramService::new(
        codec, store, exporter, importer,
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> String {
    [
        concat!(
            "FlexUML CLI ",
            env!("CARGO_PKG_VERSION"),
            " — diagrams in Markdown"
        ),
        "",
        "Usage:",
        "  flexuml catalog [--out <file>]               Export the UML catalog as JSON",
        "  flexuml new <kind> [--title <title>] [-o <file>] [--sample] [--force]",
        "  flexuml validate <file.md> [--strict] [--json] [--no-isolated]",
        "  flexuml check <file.md> [--strict] [--json] [--no-isolated] [--metrics [--auto-layout]]",
        "  flexuml layout <file.md> [--apply] [--direction <lr|tb>] [--json]",
        "  flexuml route <file.md> [--apply] [--json]   Re-route every relationship around elements",
        "  flexuml palette <file.md> --name <default|pastel|vivid|colorblind> [--overwrite] [--apply]",
        "                                               Assign palette colours to top-level containers (dry run without --apply)",
        "  flexuml export <file.md> --format <mermaid|plantuml|svg|png|pdf> [-o <file>]",
        "                      [--no-frame] [--no-title] [--no-title-block]   SVG/PNG/PDF decorations",
        "  flexuml examples <directory> [--force]       Create the 23 example diagrams",
        "  flexuml check-all [dir] [--strict] [--format text|json|github] [--fix] [--include-crossings]",
        "                                               Check every FlexUML document under dir",
        "                                               (--format github: Actions annotations; --fix: re-route)",
        "  flexuml import <file.(mmd|md)> [-o <file> | --out-dir <dir>] [--force] [--direction <lr|tb>]",
        "                                              Import Mermaid (or Markdown Mermaid blocks)",
        "  flexuml import <file.md|dir> --in-place [--diagrams-dir <dir>] [--dry-run] [--force]",
        "                                              Replace Mermaid blocks by FlexUML diagrams (SVG + link)",
        "",
        "  flexuml <command> --help                    Show the usage of one command",
        "  flexuml --version                           Print the version (also -V)",
        "",
        "Layout margins (validate/check/layout/route/check-all, range 4-200):",
        "  (override the margins stored in the document front matter `layout:`)",
        "  --node-margin <units>       Minimum node-to-node distance (default 24)",
        "  --edge-margin <units>       Minimum node-to-edge distance (default 24)",
        "  --edge-edge-margin <units>  Minimum edge-to-edge distance (default 16)",
        "  --no-isolated               Do not report elements without relationships",
        "  --count-crossings           Treat edge crossings as blocking under --strict",
        "",
        "Diagram kinds:",
        "  UML: class, object, component, composite, package, deployment, profile,",
        "       usecase, activity, state, sequence, communication,",
        "       interaction-overview, timing",
        "  C4:  c4-context, c4-container, c4-component, c4-code",
        "  Other: dag, dfd, graph, ai-architecture",
    ]
    .join("\n")
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        println!("{}", usage());
        return Ok(());
    };
    match command {
        "--version" | "-V" => {
            println!("flexuml {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "help" | "--help" | "-h" => {
            match args
                .get(1)
                .and_then(|topic| flag_spec(topic, &[]).map(|spec| (topic, spec)))
            {
                Some((topic, spec)) => println!("{}", command_help(topic, &spec)),
                None => println!("{}", usage()),
            }
            return Ok(());
        }
        _ => {}
    }
    let rest = &args[1..];
    if let Some(spec) = flag_spec(command, rest) {
        if rest.iter().any(|arg| arg == "--help" || arg == "-h") {
            println!("{}", command_help(command, &spec));
            return Ok(());
        }
        check_flags(command, rest, &spec)?;
    }
    if matches!(
        command,
        "validate" | "check" | "layout" | "route" | "check-all"
    ) {
        check_margin_flags(rest)?;
    }
    match command {
        "catalog" => cmd_catalog(rest),
        "new" => cmd_new(rest),
        "validate" | "check" => cmd_validate(rest),
        "layout" => cmd_layout(rest),
        "route" => cmd_route(rest),
        "palette" => cmd_palette(rest),
        "export" => cmd_export(rest),
        "examples" => cmd_examples(rest),
        "check-all" => check_all::cmd_check_all(rest),
        "import" => cmd_import(rest),
        other => Err(format!("unknown command `{other}`\n\n{}", usage())),
    }
}

const MARGINS: &[&str] = &["--node-margin", "--edge-margin", "--edge-edge-margin"];
const LAYOUT_SWITCHES: &[&str] = &["--no-isolated", "--ignore-isolated", "--count-crossings"];

/// The options one command accepts. Each value option takes the next argument.
struct FlagSpec {
    values: Vec<&'static str>,
    switches: Vec<&'static str>,
}

impl FlagSpec {
    fn takes_value(&self, arg: &str) -> bool {
        self.values.contains(&arg)
    }

    fn takes_switch(&self, arg: &str) -> bool {
        self.switches.contains(&arg)
    }
}

fn spec(values: &[&[&'static str]], switches: &[&[&'static str]]) -> FlagSpec {
    FlagSpec {
        values: values
            .iter()
            .flat_map(|group| group.iter().copied())
            .collect(),
        switches: switches
            .iter()
            .flat_map(|group| group.iter().copied())
            .collect(),
    }
}

/// The options of a command, or `None` when the name is not a command.
fn flag_spec(command: &str, args: &[String]) -> Option<FlagSpec> {
    let in_place = args.iter().any(|arg| arg == "--in-place");
    let spec = match command {
        "catalog" => spec(&[&["--out"]], &[]),
        "new" => spec(&[&["--title", "-o"]], &[&["--sample", "--force"]]),
        "validate" | "check" => spec(
            &[MARGINS],
            &[
                &["--strict", "--json", "--metrics", "--auto-layout"],
                LAYOUT_SWITCHES,
            ],
        ),
        "layout" => spec(
            &[&["--direction"], MARGINS],
            &[&["--apply", "--json"], LAYOUT_SWITCHES],
        ),
        "route" => spec(&[MARGINS], &[&["--apply", "--json"], LAYOUT_SWITCHES]),
        "palette" => spec(&[&["--name"]], &[&["--overwrite", "--apply"]]),
        "export" => spec(
            &[&["--format", "-o"]],
            &[&["--no-frame", "--no-title", "--no-title-block"]],
        ),
        "examples" => spec(&[], &[&["--force"]]),
        "check-all" => spec(
            &[&["--format"], MARGINS],
            &[
                &["--strict", "--fix", "--json", "--include-crossings"],
                LAYOUT_SWITCHES,
            ],
        ),
        "import" if in_place => spec(
            &[&["--diagrams-dir"]],
            &[&["--in-place", "--dry-run", "--force"]],
        ),
        "import" => spec(
            &[&["-o", "--out", "--out-dir", "--direction"]],
            &[&["--force"]],
        ),
        _ => return None,
    };
    Some(spec)
}

/// Rejects options the command does not take and values given without one.
fn check_flags(command: &str, args: &[String], spec: &FlagSpec) -> Result<(), String> {
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg.len() > 1 && arg.starts_with('-') {
            if spec.takes_value(arg) {
                if index + 1 >= args.len() {
                    return Err(format!(
                        "`{arg}` needs a value (see `flexuml {command} --help`)"
                    ));
                }
                index += 2;
                continue;
            }
            if !spec.takes_switch(arg) {
                return Err(format!(
                    "unknown option `{arg}` for `flexuml {command}` (see `flexuml {command} --help`)"
                ));
            }
        }
        index += 1;
    }
    Ok(())
}

/// The usage of one command: its lines from `usage()` and, for commands
/// that take layout margins, the margin block.
fn command_help(command: &str, spec: &FlagSpec) -> String {
    let text = usage();
    let prefix = format!("  flexuml {command} ");
    let mut lines = vec!["Usage:".to_owned()];
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with("  flexuml ") {
            inside = line.starts_with(&prefix);
        } else if !line.starts_with("                ") {
            inside = false;
        }
        if inside {
            lines.push(line.to_owned());
        }
    }
    if spec.takes_value("--node-margin") {
        lines.push(String::new());
        let mut in_margins = false;
        for line in text.lines() {
            if line.starts_with("Layout margins") {
                in_margins = true;
            } else if line.is_empty() {
                in_margins = false;
            }
            if in_margins {
                lines.push(line.to_owned());
            }
        }
    }
    lines.join("\n")
}

/// Rejects margin flags that are not numbers inside the allowed range.
fn check_margin_flags(args: &[String]) -> Result<(), String> {
    for name in ["--node-margin", "--edge-margin", "--edge-edge-margin"] {
        if let Some(raw) = take_option(args, name) {
            let value: f64 = raw
                .parse()
                .map_err(|_| format!("{name} must be a number, got `{raw}`"))?;
            flexuml_domain::check_margin(name, value)?;
        }
    }
    Ok(())
}

fn take_option(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn positional(args: &[String], skip: &[&str]) -> Vec<String> {
    let mut result = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if skip.contains(&arg.as_str()) {
            index += 2;
            continue;
        }
        if !arg.starts_with('-') {
            result.push(arg.clone());
        }
        index += 1;
    }
    result
}

/// A block in the camelCase shape of the desktop diagram DTO.
fn block_json(block: &flexuml_domain::blocks::Block) -> serde_json::Value {
    let elements: Vec<serde_json::Value> = block
        .elements
        .iter()
        .map(|el| {
            serde_json::json!({
                "id": el.id,
                "kind": el.kind.as_str(),
                "name": el.name,
                "text": el.text,
                "isAbstract": el.is_abstract,
                "x": el.x,
                "y": el.y,
                "width": el.width,
                "height": el.height,
                "stereotype": el.stereotype,
                "attributes": el.attributes,
                "methods": el.methods,
                "color": el.color,
                "parent": el.parent,
                "locked": el.locked,
                "props": el.props,
            })
        })
        .collect();
    let relationships: Vec<serde_json::Value> = block
        .relationships
        .iter()
        .map(|rel| {
            let waypoints: Vec<serde_json::Value> = rel
                .waypoints
                .iter()
                .map(|point| serde_json::json!({"x": point.x, "y": point.y}))
                .collect();
            serde_json::json!({
                "id": rel.id,
                "kind": rel.kind.as_str(),
                "from": rel.from,
                "to": rel.to,
                "label": rel.label,
                "sourceMultiplicity": rel.source_multiplicity,
                "targetMultiplicity": rel.target_multiplicity,
                "stereotype": rel.stereotype,
                "order": rel.order,
                "waypoints": waypoints,
                "color": rel.color,
                "lineWeight": rel.line_weight.map(|weight| weight.as_str()),
                "locked": rel.locked,
                "sourceSide": rel.source_side.map(|side| side.as_str()),
                "targetSide": rel.target_side.map(|side| side.as_str()),
                "props": rel.props,
            })
        })
        .collect();
    serde_json::json!({
        "id": block.id,
        "label": block.label,
        "group": block.group,
        "diagrams": block.diagrams.iter().map(|kind| kind.id()).collect::<Vec<_>>(),
        "elements": elements,
        "relationships": relationships,
    })
}

fn cmd_catalog(args: &[String]) -> Result<(), String> {
    let mut diagrams = Vec::new();
    for spec in DIAGRAM_SPECS {
        let elements: Vec<serde_json::Value> = spec
            .elements
            .iter()
            .filter_map(|id| find_element(id))
            .map(|element| {
                serde_json::json!({
                    "id": element.id,
                    "label": element.label,
                    "defaultName": element.default_name,
                    "width": element.width,
                    "height": element.height,
                    "compartments": element.compartments,
                    "backLayer": element.back_layer,
                    "hasText": element.has_text,
                    "shapeable": flexuml_domain::style::is_shapeable(element.id),
                    "rounded": flexuml_domain::style::has_corner_radius(element.id),
                })
            })
            .collect();
        let relationships: Vec<serde_json::Value> = spec
            .relationships
            .iter()
            .filter_map(|id| find_relationship(id))
            .map(|relationship| {
                serde_json::json!({
                    "id": relationship.id,
                    "label": relationship.label,
                    "defaultLabel": relationship.default_label,
                    "allowSelf": relationship.allow_self,
                })
            })
            .collect();
        diagrams.push(serde_json::json!({
            "id": spec.kind.id(),
            "label": spec.label,
            "description": spec.description,
            "defaultRelationship": spec.default_relationship,
            "elements": elements,
            "relationships": relationships,
        }));
    }
    let palettes: Vec<serde_json::Value> = flexuml_domain::PALETTES
        .iter()
        .map(|p| serde_json::json!({"id": p.id, "label": p.label, "colors": p.colors}))
        .collect();
    let blocks: Vec<serde_json::Value> = flexuml_domain::blocks::blocks()
        .iter()
        .map(block_json)
        .collect();
    let catalog = serde_json::json!({
        "format": 1,
        "diagrams": diagrams,
        "palettes": palettes,
        "shapes": flexuml_domain::style::Shape::ALL
            .iter()
            .map(|shape| shape.as_str())
            .collect::<Vec<_>>(),
        "blocks": blocks,
        "elementCount": all_elements().len(),
        "relationshipCount": all_relationships().len(),
    });
    let text = serde_json::to_string_pretty(&catalog).map_err(|error| error.to_string())?;
    if let Some(out) = take_option(args, "--out") {
        std::fs::write(&out, format!("{text}\n"))
            .map_err(|error| format!("cannot write `{out}`: {error}"))?;
        println!("Catalog written to {out}");
    } else {
        println!("{text}");
    }
    Ok(())
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    let positional = positional(args, &["--title", "-o"]);
    let kind_id = positional
        .first()
        .ok_or_else(|| "specify the diagram kind".to_owned())?;
    let kind =
        DiagramKind::from_id(kind_id).ok_or_else(|| format!("unknown diagram kind `{kind_id}`"))?;
    let title = take_option(args, "--title");
    let use_sample = args.iter().any(|arg| arg == "--sample");
    let force = args.iter().any(|arg| arg == "--force");
    let output = take_option(args, "-o").unwrap_or_else(|| format!("{kind_id}.md"));
    if !force && Path::new(&output).exists() {
        return Err(format!(
            "`{output}` already exists (use --force to overwrite)"
        ));
    }

    let diagram = if use_sample {
        sample_diagram(kind)
    } else {
        service()
            .new_diagram(kind, title)
            .map_err(|error| error.to_string())?
    };
    service()
        .save(&output, &diagram)
        .map_err(|error| error.to_string())?;
    println!("Created {output} ({})", diagram.kind.label());
    Ok(())
}

/// Layout options for a command: the document margins when it carries them,
/// the defaults otherwise, with explicit `--node-margin`, `--edge-margin` and
/// `--edge-edge-margin` flags overriding either.
fn layered_options(args: &[String], diagram: Option<&flexuml_domain::Diagram>) -> LayoutOptions {
    let flag = |name: &str| take_option(args, name).and_then(|value| value.parse::<f64>().ok());
    let base = match diagram {
        Some(diagram) => LayoutOptions::for_diagram(diagram),
        None => LayoutOptions::default(),
    };
    let mut options = LayoutOptions::with_margins(
        flag("--node-margin").unwrap_or(base.node_node),
        flag("--edge-margin").unwrap_or(base.node_edge),
        flag("--edge-edge-margin").unwrap_or(base.edge_edge),
    );
    if args
        .iter()
        .any(|arg| arg == "--no-isolated" || arg == "--ignore-isolated")
    {
        options = options.without_isolated();
    }
    if args.iter().any(|arg| arg == "--count-crossings") {
        options = options.with_crossings_as_errors();
    }
    options
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let file = positional(
        args,
        &["--node-margin", "--edge-margin", "--edge-edge-margin"],
    )
    .first()
    .cloned()
    .ok_or_else(|| "specify the Markdown file".to_owned())?;
    let strict = args.iter().any(|arg| arg == "--strict");
    let json = args.iter().any(|arg| arg == "--json");
    let raw =
        std::fs::read_to_string(&file).map_err(|error| format!("cannot read `{file}`: {error}"))?;
    let codec = FlexMarkdownCodec::new();
    let diagram = match codec.decode_diagram(&raw) {
        Ok(diagram) => diagram,
        Err(error) => {
            if json {
                let report = serde_json::json!({
                    "file": file,
                    "valid": false,
                    "errors": [error.to_string()],
                    "warnings": [],
                });
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                eprintln!("Error: {error}");
            }
            return Err(format!("invalid document `{file}`"));
        }
    };
    let options = layered_options(args, Some(&diagram));

    if args.iter().any(|arg| arg == "--metrics") {
        let auto = args.iter().any(|arg| arg == "--auto-layout");
        return layout_metrics::print_metrics(&file, &diagram, &options, json, auto);
    }

    // Check semantic validity (missing endpoints, duplicate ids, ...).
    let semantic_errors: Vec<String> = match diagram.validate() {
        Ok(()) => Vec::new(),
        Err(issues) => issues.iter().map(|issue| issue.to_string()).collect(),
    };

    let issues = check_layout(&diagram, &options);
    // Design advice (AI architecture). Never affects the exit status.
    let advice = diagram.warnings();
    // Isolated elements are listed only when the check is on (`--no-isolated` turns it off).
    let isolated: Vec<String> = if options.include_isolated {
        isolated_elements(&diagram)
            .into_iter()
            .map(|element| element.id.clone())
            .collect()
    } else {
        Vec::new()
    };

    if json {
        let report = serde_json::json!({
            "file": file,
            "title": diagram.title,
            "kind": diagram.kind.id(),
            "valid": semantic_errors.is_empty(),
            "errors": semantic_errors,
            "designWarnings": advice.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "warnings": issues.iter().map(|issue| serde_json::json!({
                "kind": issue.kind.id(),
                "message": issue.message,
                "elements": issue.elements,
                "relationships": issue.relationships,
            })).collect::<Vec<_>>(),
            "layout": {
                "issues": issues.iter().map(|issue| serde_json::json!({
                    "kind": issue.kind.id(),
                    "message": issue.message,
                    "elements": issue.elements,
                    "relationships": issue.relationships,
                })).collect::<Vec<_>>(),
                "isolated": isolated,
                "options": {
                    "nodeNode": options.node_node,
                    "nodeEdge": options.node_edge,
                    "edgeEdge": options.edge_edge,
                    "includeIsolated": options.include_isolated,
                },
            },
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
    } else {
        if semantic_errors.is_empty() {
            println!(
                "Semantic validation OK: {} — {} ({} elements, {} relationships)",
                file,
                diagram.title,
                diagram.elements.len(),
                diagram.relationships.len()
            );
        } else {
            println!("Semantic validation failed for {file}:");
            for error in &semantic_errors {
                println!("  error: {error}");
            }
        }
        for warning in &advice {
            println!("  warning: [design] {warning}");
        }
        if !semantic_errors.is_empty() {
            println!("Layout check skipped: fix the semantic errors above first.");
        } else if issues.is_empty() && isolated.is_empty() {
            println!(
                "Layout check OK (margins: node-node {}, node-edge {}, edge-edge {})",
                options.node_node, options.node_edge, options.edge_edge
            );
        } else {
            println!("Layout report for {file}:");
            for issue in &issues {
                let level = match issue.kind {
                    flexuml_domain::LayoutIssueKind::IsolatedElement => "warning",
                    _ => "warning",
                };
                println!("  {level}: [{}] {}", issue.kind.id(), issue.message);
            }
            if options.include_isolated && isolated.is_empty() {
                // isolated issues already included in `issues`
            }
        }
    }

    if !semantic_errors.is_empty() {
        return Err(format!(
            "{} semantic validation error(s) in `{file}`",
            semantic_errors.len()
        ));
    }
    let blocking = issues
        .iter()
        .filter(|issue| issue.kind.is_blocking(&options))
        .count();
    if strict && blocking > 0 {
        return Err(format!(
            "{blocking} layout issue(s) in `{file}` (strict mode)"
        ));
    }
    Ok(())
}

fn cmd_layout(args: &[String]) -> Result<(), String> {
    let file = positional(
        args,
        &[
            "--direction",
            "--node-margin",
            "--edge-margin",
            "--edge-edge-margin",
        ],
    )
    .first()
    .cloned()
    .ok_or_else(|| "specify the Markdown file".to_owned())?;
    let direction_id = take_option(args, "--direction").unwrap_or_else(|| "lr".to_owned());
    let direction = LayoutDirection::from_id(&direction_id)
        .ok_or_else(|| format!("unknown layout direction `{direction_id}` (use lr or tb)"))?;
    let apply = args.iter().any(|arg| arg == "--apply");
    let json = args.iter().any(|arg| arg == "--json");

    let opened = service().open(&file).map_err(|error| error.to_string())?;
    let options = layered_options(args, Some(&opened.diagram));
    let laid_out = auto_layout(&opened.diagram, &options, direction);
    let remaining = check_layout(&laid_out, &options);
    if apply {
        service()
            .save(&file, &laid_out)
            .map_err(|error| error.to_string())?;
    }
    if json {
        let report = serde_json::json!({
            "file": file,
            "direction": direction.id(),
            "applied": apply,
            "remainingIssues": remaining.iter().map(|issue| serde_json::json!({
                "kind": issue.kind.id(),
                "message": issue.message,
                "elements": issue.elements,
                "relationships": issue.relationships,
            })).collect::<Vec<_>>(),
            "elements": laid_out.elements.iter().map(|el| serde_json::json!({
                "id": el.id,
                "x": el.x,
                "y": el.y,
                "width": el.width,
                "height": el.height,
            })).collect::<Vec<_>>(),
            "routes": laid_out.relationships.iter().map(|rel| serde_json::json!({
                "id": rel.id,
                "waypoints": rel.waypoints.iter().map(|point| serde_json::json!({
                    "x": point.x,
                    "y": point.y,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
    } else if apply {
        println!(
            "Applied {} layout to {file} ({} remaining layout issue(s))",
            direction.id(),
            remaining.len()
        );
        for issue in &remaining {
            println!("  warning: [{}] {}", issue.kind.id(), issue.message);
        }
    } else {
        println!(
            "{}",
            service()
                .encode_markdown(&laid_out)
                .map_err(|error| error.to_string())?
        );
    }
    Ok(())
}

fn cmd_palette(args: &[String]) -> Result<(), String> {
    let file = positional(args, &["--name"])
        .first()
        .cloned()
        .ok_or_else(|| "specify the Markdown file".to_owned())?;
    let name = take_option(args, "--name").unwrap_or_else(|| "default".to_owned());
    let overwrite = args.iter().any(|arg| arg == "--overwrite");
    let apply = args.iter().any(|arg| arg == "--apply");
    let opened = service().open(&file).map_err(|error| error.to_string())?;
    let mut diagram = opened.diagram.clone();
    let plan = flexuml_domain::apply_palette(&mut diagram, &name, overwrite)?;
    for assignment in &plan {
        println!("{} -> {}", assignment.element_id, assignment.color);
    }
    if plan.is_empty() {
        println!("No element to colour (explicit colours are kept, use --overwrite).");
    }
    if apply {
        service()
            .save(&file, &diagram)
            .map_err(|error| error.to_string())?;
        println!("Palette `{name}` applied to {file}");
    } else {
        println!("Dry run: pass --apply to write {file}");
    }
    Ok(())
}

fn cmd_route(args: &[String]) -> Result<(), String> {
    let file = positional(
        args,
        &["--node-margin", "--edge-margin", "--edge-edge-margin"],
    )
    .first()
    .cloned()
    .ok_or_else(|| "specify the Markdown file".to_owned())?;
    let apply = args.iter().any(|arg| arg == "--apply");
    let json = args.iter().any(|arg| arg == "--json");

    let opened = service().open(&file).map_err(|error| error.to_string())?;
    let options = layered_options(args, Some(&opened.diagram));
    let mut routed = opened.diagram.clone();
    let ids: Vec<String> = routed
        .relationships
        .iter()
        .map(|rel| rel.id.clone())
        .collect();
    reroute_relationships(&mut routed, &ids, &options);
    let remaining = check_layout(&routed, &options);
    if apply {
        service()
            .save(&file, &routed)
            .map_err(|error| error.to_string())?;
    }
    if json {
        let report = serde_json::json!({
            "file": file,
            "applied": apply,
            "remainingIssues": remaining.iter().map(|issue| serde_json::json!({
                "kind": issue.kind.id(),
                "message": issue.message,
                "elements": issue.elements,
                "relationships": issue.relationships,
            })).collect::<Vec<_>>(),
            "labels": relationship_label_anchors(&routed).iter().map(|(id, point)| serde_json::json!({
                "id": id,
                "x": point.x,
                "y": point.y,
            })).collect::<Vec<_>>(),
            "routes": routed.relationships.iter().map(|rel| serde_json::json!({
                "id": rel.id,
                "waypoints": rel.waypoints.iter().map(|point| serde_json::json!({
                    "x": point.x,
                    "y": point.y,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "Routed {} relationship(s) in {file}{} ({} remaining layout issue(s))",
            ids.len(),
            if apply { " and saved" } else { "" },
            remaining.len()
        );
        for issue in &remaining {
            println!("  warning: [{}] {}", issue.kind.id(), issue.message);
        }
    }
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    let positional = positional(args, &["--format", "-o"]);
    let file = positional
        .first()
        .cloned()
        .ok_or_else(|| "specify the Markdown file".to_owned())?;
    let format_id = take_option(args, "--format").unwrap_or_else(|| "mermaid".to_owned());
    let format =
        ExportFormat::from_id(&format_id).ok_or_else(|| format!("unknown format `{format_id}`"))?;
    let opened = service().open(&file).map_err(|error| error.to_string())?;
    let off = |flag: &str| args.iter().any(|arg| arg == flag).then_some(false);
    let options = export_options(
        Some(&file),
        ProfileDefaults::default(),
        DecorSwitches {
            frame: off("--no-frame"),
            title: off("--no-title"),
            title_block: off("--no-title-block"),
        },
    );
    if let Some(out) = take_option(args, "-o") {
        service()
            .save_export_with(&out, &opened.diagram, format, &options)
            .map_err(|error| error.to_string())?;
        println!("Exported {out} ({})", format.label());
    } else if format.is_binary() {
        return Err(format!(
            "{} export is binary: specify an output file with -o <file>",
            format.label()
        ));
    } else {
        let bytes = service()
            .export_bytes_with(&opened.diagram, format, &options)
            .map_err(|error| error.to_string())?;
        print!("{}", String::from_utf8_lossy(&bytes));
    }
    Ok(())
}

fn cmd_examples(args: &[String]) -> Result<(), String> {
    let dir = positional(args, &[])
        .first()
        .cloned()
        .ok_or_else(|| "specify the destination directory".to_owned())?;
    let force = args.iter().any(|arg| arg == "--force");
    let samples = all_samples();
    if !force {
        let existing: Vec<String> = samples
            .iter()
            .map(|diagram| PathBuf::from(&dir).join(format!("{}.md", diagram.id)))
            .filter(|path| path.exists())
            .map(|path| path.display().to_string())
            .collect();
        if !existing.is_empty() {
            return Err(format!(
                "refusing to overwrite existing example files (use --force): {}",
                existing.join(", ")
            ));
        }
    }
    std::fs::create_dir_all(&dir).map_err(|error| format!("cannot create `{dir}`: {error}"))?;
    let service = service();
    let count = samples.len();
    for diagram in samples {
        let path = PathBuf::from(&dir).join(format!("{}.md", diagram.id));
        let location = path.to_string_lossy().to_string();
        service
            .save(&location, &diagram)
            .map_err(|error| error.to_string())?;
        println!("  {location}");
    }
    println!("Created {count} examples in {dir}");
    Ok(())
}

fn cmd_import(args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--in-place") {
        return import_in_place::run(args);
    }
    let input = positional(args, &["-o", "--out", "--out-dir", "--direction"])
        .first()
        .cloned()
        .ok_or_else(|| "specify the Mermaid file (.mmd) or Markdown file (.md)".to_owned())?;
    let format = ImportFormat::from_path(&input)
        .ok_or_else(|| format!("`{input}` must have a .mmd or .md extension"))?;
    let force = args.iter().any(|arg| arg == "--force");
    let direction = match take_option(args, "--direction").map(|value| value.to_ascii_lowercase()) {
        None => None,
        Some(value) if value == "lr" => Some(LayoutDirection::LeftToRight),
        Some(value) if value == "tb" => Some(LayoutDirection::TopToBottom),
        Some(value) => return Err(format!("unknown direction `{value}` (use lr or tb)")),
    };
    let source = std::fs::read_to_string(&input)
        .map_err(|error| format!("cannot read `{input}`: {error}"))?;
    let stem = Path::new(&input)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "diagram".to_owned());

    let report = service()
        .import_mermaid(&source, format, &stem, direction)
        .map_err(|error| error.to_string())?;
    for issue in &report.issues {
        let level = if issue.fatal { "error" } else { "warning" };
        eprintln!(
            "{level}: {} (line {}): {}",
            issue.block, issue.line, issue.message
        );
    }
    if report.diagrams.is_empty() {
        return Err(format!("no diagram could be imported from `{input}`"));
    }

    let single = report.diagrams.len() == 1;
    let explicit_out = take_option(args, "-o").or_else(|| take_option(args, "--out"));
    let out_dir = take_option(args, "--out-dir");
    if !single && explicit_out.is_some() {
        return Err("use --out-dir when the source contains several diagrams".to_owned());
    }
    let mut targets: Vec<(PathBuf, usize)> = Vec::new();
    for (index, imported) in report.diagrams.iter().enumerate() {
        let path = match (&explicit_out, &out_dir) {
            (Some(out), _) => PathBuf::from(out),
            (None, Some(dir)) => {
                PathBuf::from(dir).join(format!("{}.flexuml.md", file_slug(&imported.label, index)))
            }
            (None, None) => PathBuf::from(format!("{stem}.flexuml.md")),
        };
        targets.push((path, index));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (path, _) in &mut targets {
        if out_dir.is_some() && explicit_out.is_none() {
            *path = unique_path(path, &seen);
        }
        if !seen.insert(path.clone()) {
            return Err(format!(
                "several diagrams would be written to `{}`",
                path.display()
            ));
        }
    }
    if !force {
        let existing: Vec<String> = targets
            .iter()
            .filter(|(path, _)| path.exists())
            .map(|(path, _)| path.display().to_string())
            .collect();
        if !existing.is_empty() {
            return Err(format!(
                "refusing to overwrite existing files (use --force): {}",
                existing.join(", ")
            ));
        }
    }
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).map_err(|error| format!("cannot create `{dir}`: {error}"))?;
    }

    let service = service();
    for (path, index) in targets {
        let location = path.to_string_lossy().to_string();
        let diagram = &report.diagrams[index].diagram;
        service
            .save(&location, diagram)
            .map_err(|error| error.to_string())?;
        println!("Created {location} ({})", diagram.kind.label());
    }
    Ok(())
}

/// `name.flexuml.md` -> `name-2.flexuml.md`, `name-3...` until it is unused
/// among `taken` (blocks that share a heading get the same file name).
fn unique_path(path: &Path, taken: &std::collections::BTreeSet<PathBuf>) -> PathBuf {
    if !taken.contains(path) {
        return path.to_path_buf();
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let (stem, extension) = match name.split_once('.') {
        Some((stem, extension)) => (stem.to_owned(), format!(".{extension}")),
        None => (name, String::new()),
    };
    (2..=u32::MAX)
        .map(|n| path.with_file_name(format!("{stem}-{n}{extension}")))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_else(|| path.to_path_buf())
}

/// File-name friendly form of a diagram label; falls back to `diagram-N`.
fn file_slug(label: &str, index: usize) -> String {
    let slug: String = label
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-');
    let collapsed = trimmed
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if collapsed.is_empty() {
        format!("diagram-{}", index + 1)
    } else {
        collapsed
    }
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AppError>();
};
