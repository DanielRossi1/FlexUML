//! Ports of the hexagon.
//!
//! * Driving port: [`DiagramUseCases`] — implemented by the application service,
//!   called by GUI, CLI and tests.
//! * Driven ports: [`MarkdownCodec`], [`DocumentStore`], [`DiagramExporter`] —
//!   implemented by adapters (Markdown, filesystem, Mermaid/PlantUML...).

use std::fmt;

use flexuml_domain::{Diagram, ValidationIssue};

/// Errors crossing the application boundary. Adapters translate their
/// technology-specific errors into this small, stable vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Validation(Vec<ValidationIssue>),
    Codec(String),
    Storage(String),
    Export(String),
    InvalidInput(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Validation(issues) => {
                write!(f, "Diagramma non valido:")?;
                for issue in issues {
                    write!(f, "\n  • {issue}")?;
                }
                Ok(())
            }
            AppError::Codec(message) => write!(f, "Markdown non valido: {message}"),
            AppError::Storage(message) => write!(f, "Errore di salvataggio: {message}"),
            AppError::Export(message) => write!(f, "Errore di esportazione: {message}"),
            AppError::InvalidInput(message) => write!(f, "Input non valido: {message}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Export notations offered by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    Mermaid,
    PlantUml,
}

impl ExportFormat {
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "mermaid" | "mmd" => Some(ExportFormat::Mermaid),
            "plantuml" | "puml" => Some(ExportFormat::PlantUml),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "mermaid",
            ExportFormat::PlantUml => "plantuml",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "Mermaid",
            ExportFormat::PlantUml => "PlantUML",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "mmd",
            ExportFormat::PlantUml => "puml",
        }
    }
}

/// Driven port: serialize/parse the canonical Markdown representation.
pub trait MarkdownCodec: Send + Sync {
    fn encode(&self, diagram: &Diagram) -> Result<String, AppError>;
    fn decode(&self, markdown: &str) -> Result<Diagram, AppError>;
}

/// Driven port: persist and retrieve Markdown documents.
/// `location` is opaque to the application (a path, a key, a URL...).
pub trait DocumentStore: Send + Sync {
    fn read(&self, location: &str) -> Result<String, AppError>;
    fn write(&self, location: &str, contents: &str) -> Result<(), AppError>;
}

/// Driven port: export a diagram to an external notation.
pub trait DiagramExporter: Send + Sync {
    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError>;
}

/// Result of opening a document from a store.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedDocument {
    pub location: String,
    pub markdown: String,
    pub diagram: Diagram,
}

/// Result of saving a document.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedDocument {
    pub location: String,
    pub markdown: String,
}

/// Result of exporting a diagram to a file.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedExport {
    pub location: String,
    pub contents: String,
}

/// Driving port: everything the outside world can ask FlexUML to do.
pub trait DiagramUseCases: Send + Sync {
    fn new_diagram(&self, kind: flexuml_domain::DiagramKind, title: Option<String>)
        -> Result<Diagram, AppError>;
    fn validate(&self, diagram: &Diagram) -> Result<(), AppError>;
    fn encode_markdown(&self, diagram: &Diagram) -> Result<String, AppError>;
    fn parse_markdown(&self, markdown: &str) -> Result<Diagram, AppError>;
    fn open(&self, location: &str) -> Result<OpenedDocument, AppError>;
    fn save(&self, location: &str, diagram: &Diagram) -> Result<SavedDocument, AppError>;
    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError>;
    fn save_export(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
    ) -> Result<SavedExport, AppError>;
}
