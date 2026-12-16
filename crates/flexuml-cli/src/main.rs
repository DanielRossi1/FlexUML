//! Driving adapter (CLI) for FlexUML.
//!
//! Demonstrates that the application core is delivery-agnostic: the same use
//! cases are driven here from a terminal and from the desktop GUI.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use flexuml_application::{
    AppError, DiagramExporter, DiagramUseCases, DocumentStore, ExportFormat, MarkdownCodec,
};
use flexuml_domain::{
    all_elements, all_relationships, find_element, find_relationship, DiagramKind, DIAGRAM_SPECS,
};
use flexuml_export::CompositeExporter;
use flexuml_markdown::FlexMarkdownCodec;
use flexuml_samples::{all_samples, sample_diagram};
use flexuml_storage::FileDocumentStore;

fn service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    Arc::new(flexuml_application::DiagramService::new(
        codec, store, exporter,
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Errore: {message}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> String {
    [
        "FlexUML CLI — diagrammi UML in Markdown",
        "",
        "Uso:",
        "  flexuml catalog [--out <file>]               Esporta il catalogo UML in JSON",
        "  flexuml new <tipo> [--title <titolo>] [-o <file>] [--sample]",
        "  flexuml validate <file.md>                   Valida un documento Markdown",
        "  flexuml export <file.md> --format <mermaid|plantuml> [-o <file>]",
        "  flexuml examples <cartella>                  Crea i 14 diagrammi di esempio",
        "",
        "Tipi di diagramma: class, object, component, composite, package, deployment,",
        "profile, usecase, activity, state, sequence, communication,",
        "interaction-overview, timing",
    ]
    .join("\n")
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        println!("{}", usage());
        return Ok(());
    };
    match command {
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            Ok(())
        }
        "catalog" => cmd_catalog(&args[1..]),
        "new" => cmd_new(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "examples" => cmd_examples(&args[1..]),
        other => Err(format!("comando sconosciuto `{other}`\n\n{}", usage())),
    }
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
    let catalog = serde_json::json!({
        "format": 1,
        "diagrams": diagrams,
        "elementCount": all_elements().len(),
        "relationshipCount": all_relationships().len(),
    });
    let text = serde_json::to_string_pretty(&catalog).map_err(|error| error.to_string())?;
    if let Some(out) = take_option(args, "--out") {
        std::fs::write(&out, format!("{text}\n"))
            .map_err(|error| format!("impossibile scrivere `{out}`: {error}"))?;
        println!("Catalogo scritto in {out}");
    } else {
        println!("{text}");
    }
    Ok(())
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    let positional = positional(args, &["--title", "-o", "--format"]);
    let kind_id = positional
        .first()
        .ok_or_else(|| "specifica il tipo di diagramma".to_owned())?;
    let kind = DiagramKind::from_id(kind_id)
        .ok_or_else(|| format!("tipo di diagramma sconosciuto `{kind_id}`"))?;
    let title = take_option(args, "--title");
    let use_sample = args.iter().any(|arg| arg == "--sample");
    let output = take_option(args, "-o").unwrap_or_else(|| format!("{kind_id}.md"));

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
    println!("Creato {output} ({})", diagram.kind.label());
    Ok(())
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let file = positional(args, &[])
        .first()
        .cloned()
        .ok_or_else(|| "specifica il file Markdown".to_owned())?;
    let opened = service().open(&file).map_err(|error| error.to_string())?;
    println!(
        "OK: {} — {} ({} elementi, {} relazioni)",
        file,
        opened.diagram.title,
        opened.diagram.elements.len(),
        opened.diagram.relationships.len()
    );
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    let positional = positional(args, &["--format", "-o"]);
    let file = positional
        .first()
        .cloned()
        .ok_or_else(|| "specifica il file Markdown".to_owned())?;
    let format_id = take_option(args, "--format").unwrap_or_else(|| "mermaid".to_owned());
    let format = ExportFormat::from_id(&format_id)
        .ok_or_else(|| format!("formato sconosciuto `{format_id}`"))?;
    let opened = service().open(&file).map_err(|error| error.to_string())?;
    let exported = service()
        .export(&opened.diagram, format)
        .map_err(|error| error.to_string())?;
    if let Some(out) = take_option(args, "-o") {
        std::fs::write(&out, exported).map_err(|error| format!("impossibile scrivere `{out}`: {error}"))?;
        println!("Esportato {out} ({})", format.label());
    } else {
        print!("{exported}");
    }
    Ok(())
}

fn cmd_examples(args: &[String]) -> Result<(), String> {
    let dir = positional(args, &[])
        .first()
        .cloned()
        .ok_or_else(|| "specifica la cartella di destinazione".to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|error| format!("impossibile creare `{dir}`: {error}"))?;
    let service = service();
    for diagram in all_samples() {
        let path = PathBuf::from(&dir).join(format!("{}.md", diagram.id));
        let location = path.to_string_lossy().to_string();
        service
            .save(&location, &diagram)
            .map_err(|error| error.to_string())?;
        println!("  {location}");
    }
    println!("Creati 14 esempi in {dir}");
    Ok(())
}

#[allow(dead_code)]
fn _assert_error_is_send_sync(error: AppError) -> Box<dyn std::error::Error + Send + Sync> {
    Box::new(error)
}
