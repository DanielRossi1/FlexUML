//! FlexUML desktop shell: Tauri driving adapter + composition root.
//!
//! This crate is the only place where the hexagon is assembled: it injects
//! the Markdown codec, filesystem store and exporter adapters into the
//! application service, then exposes the driving port as Tauri commands and
//! hosts the embedded MCP server.

mod commands;
mod dto;
mod layout_commands;
mod mcp;
mod settings;
mod window_state;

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
    let settings = mcp.app_settings().clone();
    AppState {
        service,
        mcp,
        settings,
    }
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
                state.settings.configure(config_dir.join("settings.json"));
            }
            window_state::restore(app);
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
        .on_window_event(|window, event| {
            window_state::track(window, event);
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<AppState>().mcp.detach();
            }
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
            commands::settings_get,
            commands::settings_save,
            settings::save_blocks_file,
            commands::layout_diagram,
            commands::apply_palette_command,
            commands::poll_document,
            commands::mcp_status,
            commands::mcp_attach,
            commands::mcp_detach,
            commands::mcp_set_enabled,
            commands::mcp_set_port,
            commands::mcp_regenerate_token,
            commands::mcp_guide,
            commands::mcp_respond,
            layout_commands::analyze_layout,
            layout_commands::settle_move,
            layout_commands::fit_container_command,
            layout_commands::route_relationship_command,
            layout_commands::find_free_position_command,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start FlexUML");
}
