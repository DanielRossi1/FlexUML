//! FlexUML desktop shell: Tauri driving adapter + composition root.
//!
//! This crate is the only place where the hexagon is assembled: it injects
//! the Markdown codec, filesystem store and exporter adapters into the
//! application service, then exposes the driving port as Tauri commands.

mod dto;
mod commands;

use std::sync::Arc;

use flexuml_application::{
    DiagramExporter, DiagramService, DiagramUseCases, DocumentStore, MarkdownCodec,
};
use flexuml_export::CompositeExporter;
use flexuml_markdown::FlexMarkdownCodec;
use flexuml_storage::FileDocumentStore;

use commands::AppState;

/// Composition root: the single place that wires driven adapters into the
/// application core. Swapping Markdown, storage or exporter is a one-line change.
pub fn build_service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    Arc::new(DiagramService::new(codec, store, exporter))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            service: build_service(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_catalog,
            commands::new_diagram,
            commands::encode_markdown,
            commands::parse_markdown,
            commands::open_document,
            commands::save_document,
            commands::export_diagram,
            commands::save_export_file,
            commands::get_example,
        ])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di FlexUML");
}
