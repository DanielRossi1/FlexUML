//! FlexUML desktop shell: Tauri driving adapter + composition root.
//!
//! This crate is the only place where the hexagon is assembled: it injects
//! the Markdown codec, filesystem store and exporter adapters into the
//! application service, then exposes the driving port as Tauri commands and
//! hosts the embedded MCP server.

mod commands;
mod dto;
mod mcp;

use std::sync::Arc;

use flexuml_application::{
    DiagramExporter, DiagramImporter, DiagramService, DiagramUseCases, DocumentStore, MarkdownCodec,
};
use flexuml_export::CompositeExporter;
use flexuml_import::MermaidImporter;
use flexuml_markdown::FlexMarkdownCodec;
use flexuml_storage::FileDocumentStore;
use tauri::{Emitter, Manager};

use commands::AppState;
use mcp::McpManager;

/// Composition root: the single place that wires driven adapters into the
/// application core. Swapping Markdown, storage or exporter is a one-line change.
pub fn build_service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    let importer: Arc<dyn DiagramImporter> = Arc::new(MermaidImporter::new());
    Arc::new(DiagramService::new(codec, store, exporter, importer))
}

pub fn build_state() -> AppState {
    let service = build_service();
    let mcp = Arc::new(McpManager::new(service.clone()));
    AppState { service, mcp }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(build_state())
        .setup(|app| {
            let state = app.state::<AppState>();
            let manager = state.mcp.clone();
            if let Ok(config_dir) = app.path().app_config_dir() {
                manager.configure_settings_path(config_dir.join("mcp.json"));
            }
            let handle = app.handle().clone();
            manager.set_emitter(Arc::new(move |request| {
                let _ = handle.emit("flexuml-mcp-request", request);
            }));
            if manager.settings().enabled {
                if let Err(error) = manager.start() {
                    eprintln!("FlexUML MCP server not started: {error}");
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_catalog,
            commands::new_diagram,
            commands::encode_markdown,
            commands::parse_markdown,
            commands::open_document,
            commands::import_mermaid,
            commands::import_mermaid_file,
            commands::save_document,
            commands::export_diagram,
            commands::export_diagram_bytes,
            commands::save_export_file,
            commands::get_example,
            commands::validate_diagram,
            commands::layout_diagram,
            commands::layout_report_command,
            commands::poll_document,
            commands::mcp_status,
            commands::mcp_attach,
            commands::mcp_detach,
            commands::mcp_set_enabled,
            commands::mcp_set_port,
            commands::mcp_regenerate_token,
            commands::mcp_guide,
            commands::mcp_respond,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start FlexUML");
}
