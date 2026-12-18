//! Tauri commands = driving adapter methods. Each command translates a JSON
//! payload into domain types, invokes the application driving port and maps
//! the result back to DTOs. No business logic lives here.

use std::sync::Arc;
use std::time::UNIX_EPOCH;

use base64::Engine as _;
use flexuml_application::{DiagramUseCases, ExportFormat, ExportOptions, ImportFormat};
use flexuml_domain::{check_layout, DiagramKind, LayoutDirection, LayoutOptions};
use flexuml_export::DecorSwitches;
use flexuml_samples::sample_diagram;
use flexuml_storage::AppSettings;
use serde_json::Value;
use tauri::State;

use crate::dto::{
    build_catalog, CatalogDto, DiagramDto, DocumentPollDto, ExportedBytesDto, ImportIssueDto,
    ImportReportDto, ImportedDiagramDto, LayoutOptionsDto, LayoutReportDto, LayoutResultDto,
    OpenedDocumentDto, SavedDocumentDto, ValidationReportDto,
};
use crate::mcp::ops::{run_auto_layout, validation_report};
use crate::mcp::{BridgeResponse, McpManager, McpStatusDto};
use crate::settings::SettingsState;

pub struct AppState {
    pub service: Arc<dyn DiagramUseCases>,
    pub mcp: Arc<McpManager>,
    pub settings: Arc<SettingsState>,
}

/// Per-export decoration choices sent by the UI.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportOptionsDto {
    pub frame: Option<bool>,
    pub show_title: Option<bool>,
    pub title_block: Option<bool>,
    /// Path of the open document (only its file name and date are used).
    pub source_path: Option<String>,
    /// PNG scale factor.
    pub scale: Option<f32>,
}

fn resolve_options(state: &AppState, options: Option<ExportOptionsDto>) -> ExportOptions {
    let options = options.unwrap_or_default();
    let mut resolved = state.settings.export_options(
        options.source_path.as_deref(),
        DecorSwitches {
            frame: options.frame,
            title: options.show_title,
            title_block: options.title_block,
        },
    );
    resolved.scale = options.scale;
    resolved
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> AppSettings {
    state.settings.get()
}

#[tauri::command]
pub fn settings_save(state: State<'_, AppState>, settings: Value) -> Result<AppSettings, String> {
    let incoming = AppSettings::from_json(&settings.to_string());
    state.settings.save_from_ui(incoming)
}

fn modified_ms(path: &str) -> Option<u64> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_millis() as u64)
}

#[tauri::command]
pub fn get_catalog() -> CatalogDto {
    build_catalog()
}

#[tauri::command]
pub fn new_diagram(
    state: State<'_, AppState>,
    kind: String,
    title: Option<String>,
) -> Result<DiagramDto, String> {
    let kind = DiagramKind::from_id(kind.trim())
        .ok_or_else(|| format!("unknown diagram kind `{kind}`"))?;
    let diagram = state
        .service
        .new_diagram(kind, title)
        .map_err(|error| error.to_string())?;
    Ok(DiagramDto::from(&diagram))
}

#[tauri::command]
pub fn encode_markdown(state: State<'_, AppState>, diagram: DiagramDto) -> Result<String, String> {
    let diagram = diagram.into_domain()?;
    state
        .service
        .encode_markdown(&diagram)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn parse_markdown(state: State<'_, AppState>, markdown: String) -> Result<DiagramDto, String> {
    let diagram = state
        .service
        .parse_markdown(&markdown)
        .map_err(|error| error.to_string())?;
    Ok(DiagramDto::from(&diagram))
}

fn import_report_dto(
    state: &AppState,
    source: &str,
    format: ImportFormat,
    default_title: &str,
) -> Result<ImportReportDto, String> {
    let report = state
        .service
        .import_mermaid(source, format, default_title, None)
        .map_err(|error| error.to_string())?;
    Ok(ImportReportDto {
        diagrams: report
            .diagrams
            .iter()
            .map(|imported| ImportedDiagramDto {
                label: imported.label.clone(),
                diagram: DiagramDto::from(&imported.diagram),
            })
            .collect(),
        issues: report
            .issues
            .iter()
            .map(|issue| ImportIssueDto {
                block: issue.block.clone(),
                line: issue.line,
                message: issue.message.clone(),
                fatal: issue.fatal,
            })
            .collect(),
    })
}

/// Imports pasted Mermaid text (`markdown` = true for Markdown with ```mermaid blocks).
#[tauri::command]
pub fn import_mermaid(
    state: State<'_, AppState>,
    source: String,
    markdown: bool,
) -> Result<ImportReportDto, String> {
    let format = if markdown {
        ImportFormat::MermaidMarkdown
    } else {
        ImportFormat::Mermaid
    };
    import_report_dto(&state, &source, format, "mermaid")
}

/// Imports a `.mmd` or `.md` file chosen with the file dialog.
#[tauri::command]
pub fn import_mermaid_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportReportDto, String> {
    let format = ImportFormat::from_path(&path)
        .ok_or_else(|| format!("`{path}` must have a .mmd or .md extension"))?;
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("cannot read `{path}`: {error}"))?;
    let stem = std::path::Path::new(&path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "diagram".to_owned());
    import_report_dto(&state, &source, format, &stem)
}

#[tauri::command]
pub fn open_document(
    state: State<'_, AppState>,
    path: String,
) -> Result<OpenedDocumentDto, String> {
    let opened = state
        .service
        .open(&path)
        .map_err(|error| error.to_string())?;
    let diagram = DiagramDto::from(&opened.diagram);
    let timestamp = modified_ms(&opened.location);
    state.mcp.record_document(
        Some(opened.location.clone()),
        opened.markdown.clone(),
        diagram.clone(),
    );
    Ok(OpenedDocumentDto {
        path: Some(opened.location),
        markdown: opened.markdown,
        diagram,
        modified_ms: timestamp,
    })
}

#[tauri::command]
pub fn save_document(
    state: State<'_, AppState>,
    path: String,
    diagram: DiagramDto,
) -> Result<SavedDocumentDto, String> {
    let diagram = diagram.into_domain()?;
    let saved = state
        .service
        .save(&path, &diagram)
        .map_err(|error| error.to_string())?;
    let dto = DiagramDto::from(&diagram);
    state
        .mcp
        .record_document(Some(saved.location.clone()), saved.markdown.clone(), dto);
    Ok(SavedDocumentDto {
        modified_ms: modified_ms(&saved.location),
        path: saved.location,
        markdown: saved.markdown,
    })
}

#[tauri::command]
pub fn export_diagram(
    state: State<'_, AppState>,
    diagram: DiagramDto,
    format: String,
    options: Option<ExportOptionsDto>,
) -> Result<String, String> {
    let diagram = diagram.into_domain()?;
    let format = ExportFormat::from_id(&format)
        .ok_or_else(|| format!("unknown export format `{format}`"))?;
    let options = resolve_options(&state, options);
    let bytes = state
        .service
        .export_bytes_with(&diagram, format, &options)
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn export_diagram_bytes(
    state: State<'_, AppState>,
    diagram: DiagramDto,
    format: String,
    options: Option<ExportOptionsDto>,
) -> Result<ExportedBytesDto, String> {
    let diagram = diagram.into_domain()?;
    let format = ExportFormat::from_id(&format)
        .ok_or_else(|| format!("unknown export format `{format}`"))?;
    let options = resolve_options(&state, options);
    let bytes = state
        .service
        .export_bytes_with(&diagram, format, &options)
        .map_err(|error| error.to_string())?;
    let mime_type = match format {
        ExportFormat::Png => "image/png",
        ExportFormat::Svg => "image/svg+xml",
        ExportFormat::Mermaid | ExportFormat::PlantUml => "text/plain; charset=utf-8",
    };
    Ok(ExportedBytesDto {
        format: format.id(),
        mime_type,
        base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        byte_length: bytes.len(),
    })
}

#[tauri::command]
pub fn save_export_file(
    state: State<'_, AppState>,
    path: String,
    diagram: DiagramDto,
    format: String,
    options: Option<ExportOptionsDto>,
) -> Result<String, String> {
    let diagram = diagram.into_domain()?;
    let format = ExportFormat::from_id(&format)
        .ok_or_else(|| format!("unknown export format `{format}`"))?;
    let options = resolve_options(&state, options);
    state
        .service
        .save_export_with(&path, &diagram, format, &options)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_example(state: State<'_, AppState>, kind: String) -> Result<OpenedDocumentDto, String> {
    let kind = DiagramKind::from_id(kind.trim())
        .ok_or_else(|| format!("unknown diagram kind `{kind}`"))?;
    let diagram = sample_diagram(kind);
    let markdown = state
        .service
        .encode_markdown(&diagram)
        .map_err(|error| error.to_string())?;
    Ok(OpenedDocumentDto {
        path: None,
        markdown,
        diagram: DiagramDto::from(&diagram),
        modified_ms: None,
    })
}

#[tauri::command]
pub fn validate_diagram(
    diagram: DiagramDto,
    options: Option<LayoutOptionsDto>,
) -> Result<ValidationReportDto, String> {
    let diagram = diagram.into_domain()?;
    let resolved = options
        .map(|value| LayoutOptions::from(&value))
        .unwrap_or_default();
    Ok(validation_report(&diagram, &resolved))
}

#[tauri::command]
pub fn apply_palette_command(
    diagram: DiagramDto,
    palette: String,
    overwrite: Option<bool>,
) -> Result<crate::dto::PaletteResultDto, String> {
    let mut diagram = diagram.into_domain()?;
    let plan = flexuml_domain::apply_palette(&mut diagram, &palette, overwrite.unwrap_or(false))?;
    Ok(crate::dto::PaletteResultDto {
        diagram: DiagramDto::from(&diagram),
        assignments: plan
            .into_iter()
            .map(|a| crate::dto::PaletteAssignmentDto {
                element_id: a.element_id,
                color: a.color,
            })
            .collect(),
    })
}

#[tauri::command]
pub fn layout_diagram(
    diagram: DiagramDto,
    direction: Option<String>,
    options: Option<LayoutOptionsDto>,
) -> Result<LayoutResultDto, String> {
    let diagram = diagram.into_domain()?;
    diagram.validate().map_err(|issues| {
        let list = issues
            .iter()
            .map(|issue| format!("  • {issue}"))
            .collect::<Vec<_>>()
            .join("\n");
        format!("Invalid diagram:\n{list}")
    })?;
    let direction = match direction.as_deref() {
        None => LayoutDirection::LeftToRight,
        Some(value) => LayoutDirection::from_id(value)
            .ok_or_else(|| format!("unknown layout direction `{value}`"))?,
    };
    let resolved = options
        .map(|value| LayoutOptions::from(&value))
        .unwrap_or_default();
    let (laid_out, report, changed) = run_auto_layout(&diagram, direction, &resolved);
    Ok(LayoutResultDto {
        diagram: DiagramDto::from(&laid_out),
        direction: direction.id(),
        report,
        changed,
    })
}

#[tauri::command]
pub fn layout_report_command(
    diagram: DiagramDto,
    options: Option<LayoutOptionsDto>,
) -> Result<LayoutReportDto, String> {
    let diagram = diagram.into_domain()?;
    let resolved = options
        .map(|value| LayoutOptions::from(&value))
        .unwrap_or_default();
    Ok(LayoutReportDto {
        issues: check_layout(&diagram, &resolved)
            .iter()
            .map(crate::dto::LayoutIssueDto::from)
            .collect(),
        isolated: flexuml_domain::isolated_elements(&diagram)
            .into_iter()
            .map(|element| element.id.clone())
            .collect(),
        options: LayoutOptionsDto::from(&resolved),
    })
}

#[tauri::command]
pub fn poll_document(path: String, since_ms: Option<u64>) -> DocumentPollDto {
    if path.trim().is_empty() || path.starts_with("/mock/") {
        return DocumentPollDto {
            exists: false,
            modified_ms: None,
            changed: false,
            markdown: None,
        };
    }
    let Some(modified) = modified_ms(&path) else {
        return DocumentPollDto {
            exists: false,
            modified_ms: None,
            changed: false,
            markdown: None,
        };
    };
    let changed = since_ms.map(|value| value != modified).unwrap_or(true);
    let markdown = if changed {
        std::fs::read_to_string(&path).ok()
    } else {
        None
    };
    DocumentPollDto {
        exists: true,
        modified_ms: Some(modified),
        changed: changed && markdown.is_some(),
        markdown,
    }
}

#[tauri::command]
pub fn mcp_status(state: State<'_, AppState>) -> McpStatusDto {
    state.mcp.status()
}

#[tauri::command]
pub fn mcp_attach(state: State<'_, AppState>) -> McpStatusDto {
    state.mcp.attach();
    state.mcp.status()
}

#[tauri::command]
pub fn mcp_detach(state: State<'_, AppState>) -> McpStatusDto {
    state.mcp.detach();
    state.mcp.status()
}

#[tauri::command]
pub fn mcp_set_enabled(state: State<'_, AppState>, enabled: bool) -> Result<McpStatusDto, String> {
    state.mcp.set_enabled(enabled)
}

#[tauri::command]
pub fn mcp_set_port(state: State<'_, AppState>, port: u16) -> Result<McpStatusDto, String> {
    state.mcp.set_port(port)
}

#[tauri::command]
pub fn mcp_regenerate_token(state: State<'_, AppState>) -> Result<McpStatusDto, String> {
    state.mcp.regenerate_token()
}

#[tauri::command]
pub fn mcp_guide() -> String {
    format!(
        "{}\n\n{}",
        crate::mcp::server::GUIDE,
        crate::mcp::server::MARKDOWN_FORMAT
    )
}

#[tauri::command]
pub fn mcp_respond(
    state: State<'_, AppState>,
    id: u64,
    ok: bool,
    result: Option<Value>,
    error: Option<String>,
) {
    state.mcp.resolve_bridge_response(BridgeResponse {
        id,
        ok,
        result,
        error,
    });
}
