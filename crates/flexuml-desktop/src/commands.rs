//! Tauri commands = driving adapter methods. Each command translates a JSON
//! payload into domain types, invokes the application driving port and maps
//! the result back to DTOs. No business logic lives here.

use std::sync::Arc;

use flexuml_application::{DiagramUseCases, ExportFormat};
use flexuml_domain::DiagramKind;
use flexuml_samples::sample_diagram;
use tauri::State;

use crate::dto::{
    build_catalog, CatalogDto, DiagramDto, OpenedDocumentDto, SavedDocumentDto,
};

pub struct AppState {
    pub service: Arc<dyn DiagramUseCases>,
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
        .ok_or_else(|| format!("tipo di diagramma sconosciuto `{kind}`"))?;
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

#[tauri::command]
pub fn open_document(state: State<'_, AppState>, path: String) -> Result<OpenedDocumentDto, String> {
    let opened = state.service.open(&path).map_err(|error| error.to_string())?;
    Ok(OpenedDocumentDto {
        path: Some(opened.location),
        markdown: opened.markdown,
        diagram: DiagramDto::from(&opened.diagram),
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
    Ok(SavedDocumentDto {
        path: saved.location,
        markdown: saved.markdown,
    })
}

#[tauri::command]
pub fn export_diagram(
    state: State<'_, AppState>,
    diagram: DiagramDto,
    format: String,
) -> Result<String, String> {
    let diagram = diagram.into_domain()?;
    let format = ExportFormat::from_id(&format)
        .ok_or_else(|| format!("formato di esportazione sconosciuto `{format}`"))?;
    state
        .service
        .export(&diagram, format)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_export_file(
    state: State<'_, AppState>,
    path: String,
    diagram: DiagramDto,
    format: String,
) -> Result<String, String> {
    let diagram = diagram.into_domain()?;
    let format = ExportFormat::from_id(&format)
        .ok_or_else(|| format!("formato di esportazione sconosciuto `{format}`"))?;
    let saved = state
        .service
        .save_export(&path, &diagram, format)
        .map_err(|error| error.to_string())?;
    Ok(saved.location)
}

#[tauri::command]
pub fn get_example(state: State<'_, AppState>, kind: String) -> Result<OpenedDocumentDto, String> {
    let kind = DiagramKind::from_id(kind.trim())
        .ok_or_else(|| format!("tipo di diagramma sconosciuto `{kind}`"))?;
    let diagram = sample_diagram(kind);
    let markdown = state
        .service
        .encode_markdown(&diagram)
        .map_err(|error| error.to_string())?;
    Ok(OpenedDocumentDto {
        path: None,
        markdown,
        diagram: DiagramDto::from(&diagram),
    })
}
