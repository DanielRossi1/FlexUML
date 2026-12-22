//! Ports of the hexagon.
//!
//! * Driving port: [`DiagramUseCases`] — implemented by the application service,
//!   called by GUI, CLI and tests.
//! * Driven ports: [`MarkdownCodec`], [`DocumentStore`], [`DiagramExporter`],
//!   [`DiagramImporter`] — implemented by adapters (Markdown, filesystem,
//!   Mermaid/PlantUML export, Mermaid import...).

use std::fmt;

use flexuml_domain::{Diagram, LayoutDirection, ValidationIssue};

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
                write!(f, "Invalid diagram:")?;
                for issue in issues {
                    write!(f, "\n  • {issue}")?;
                }
                Ok(())
            }
            AppError::Codec(message) => write!(f, "Invalid Markdown: {message}"),
            AppError::Storage(message) => write!(f, "Save error: {message}"),
            AppError::Export(message) => write!(f, "Export error: {message}"),
            AppError::InvalidInput(message) => write!(f, "Invalid input: {message}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Export notations offered by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    Mermaid,
    PlantUml,
    Svg,
    Png,
    Pdf,
}

impl ExportFormat {
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "mermaid" | "mmd" => Some(ExportFormat::Mermaid),
            "plantuml" | "puml" => Some(ExportFormat::PlantUml),
            "svg" => Some(ExportFormat::Svg),
            "png" => Some(ExportFormat::Png),
            "pdf" => Some(ExportFormat::Pdf),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "mermaid",
            ExportFormat::PlantUml => "plantuml",
            ExportFormat::Svg => "svg",
            ExportFormat::Png => "png",
            ExportFormat::Pdf => "pdf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "Mermaid",
            ExportFormat::PlantUml => "PlantUML",
            ExportFormat::Svg => "SVG",
            ExportFormat::Png => "PNG",
            ExportFormat::Pdf => "PDF",
        }
    }

    pub fn is_binary(self) -> bool {
        matches!(self, ExportFormat::Png | ExportFormat::Pdf)
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Mermaid => "mmd",
            ExportFormat::PlantUml => "puml",
            ExportFormat::Svg => "svg",
            ExportFormat::Png => "png",
            ExportFormat::Pdf => "pdf",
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
    /// Write raw bytes (used by binary exports such as PNG and PDF).
    fn write_bytes(&self, location: &str, contents: &[u8]) -> Result<(), AppError> {
        let text = std::str::from_utf8(contents).map_err(|_| {
            AppError::Storage(format!("cannot write binary content to `{location}`"))
        })?;
        self.write(location, text)
    }
}

/// Title block fields used when a diagram does not set them itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileDefaults {
    pub author: String,
    pub organization: String,
    pub project: String,
}

/// Per-export choices for the SVG/PNG/PDF decorations (UML frame, centred title,
/// title block). Switches left at `None` follow the diagram front matter;
/// `Some(false)` hides a decoration, `Some(true)` forces it on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportOptions {
    pub frame: Option<bool>,
    pub title: Option<bool>,
    pub title_block: Option<bool>,
    /// Source file name for the title block.
    pub source: Option<String>,
    /// Date for the title block when the diagram has none (`YYYY-MM-DD`).
    pub date: Option<String>,
    /// Fallbacks for author, organization and project.
    pub defaults: ProfileDefaults,
    /// PNG scale factor (default 2).
    pub scale: Option<f32>,
}

/// Driven port: export a diagram to an external notation.
pub trait DiagramExporter: Send + Sync {
    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError>;
    /// Export with decoration options; adapters without decorations ignore them.
    fn export_bytes_with(
        &self,
        diagram: &Diagram,
        format: ExportFormat,
        _options: &ExportOptions,
    ) -> Result<Vec<u8>, AppError> {
        self.export_bytes(diagram, format)
    }
    /// Export to raw bytes. Text formats delegate to [`DiagramExporter::export`];
    /// binary formats such as PNG and PDF override this method.
    fn export_bytes(&self, diagram: &Diagram, format: ExportFormat) -> Result<Vec<u8>, AppError> {
        self.export(diagram, format).map(String::into_bytes)
    }
}

/// Input notations accepted by the importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    /// A plain Mermaid source file (`.mmd`, `.mermaid`).
    Mermaid,
    /// A Markdown file whose ```mermaid fenced blocks are imported.
    MermaidMarkdown,
}

impl ImportFormat {
    /// Chooses the format from a file name, or `None` when the extension is unknown.
    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.trim().to_ascii_lowercase();
        if lower.ends_with(".mmd") || lower.ends_with(".mermaid") {
            Some(ImportFormat::Mermaid)
        } else if lower.ends_with(".md") || lower.ends_with(".markdown") {
            Some(ImportFormat::MermaidMarkdown)
        } else {
            None
        }
    }
}

/// One diagram produced by the importer, before layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedDiagram {
    /// Block label used in reports (title or `<name> diagram N`).
    pub label: String,
    pub diagram: Diagram,
    /// Layout direction suggested by the source (`flowchart LR`, ...).
    pub direction: Option<LayoutDirection>,
}

/// A problem found while importing one source block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue {
    /// Block label the issue belongs to.
    pub block: String,
    /// 1-based line in the imported source (inside the Markdown file for `.md`).
    pub line: usize,
    pub message: String,
    /// True when the block could not be imported; false for warnings.
    pub fatal: bool,
}

/// Result of an import: every block that succeeded plus every issue found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportReport {
    pub diagrams: Vec<ImportedDiagram>,
    pub issues: Vec<ImportIssue>,
}

/// Driven port: parse an external notation into FlexUML diagrams.
pub trait DiagramImporter: Send + Sync {
    /// `default_title` names the source (usually its file stem) and is used for
    /// blocks that carry no title of their own.
    fn import(
        &self,
        source: &str,
        format: ImportFormat,
        default_title: &str,
    ) -> Result<ImportReport, AppError>;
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
    fn new_diagram(
        &self,
        kind: flexuml_domain::DiagramKind,
        title: Option<String>,
    ) -> Result<Diagram, AppError>;
    fn validate(&self, diagram: &Diagram) -> Result<(), AppError>;
    fn encode_markdown(&self, diagram: &Diagram) -> Result<String, AppError>;
    fn parse_markdown(&self, markdown: &str) -> Result<Diagram, AppError>;
    fn open(&self, location: &str) -> Result<OpenedDocument, AppError>;
    fn save(&self, location: &str, diagram: &Diagram) -> Result<SavedDocument, AppError>;
    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError>;
    fn export_bytes(&self, diagram: &Diagram, format: ExportFormat) -> Result<Vec<u8>, AppError>;
    /// Export (text or binary) honouring the decoration options.
    fn export_bytes_with(
        &self,
        diagram: &Diagram,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, AppError>;
    /// Export with options and write the result; returns the location.
    fn save_export_with(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<String, AppError>;
    fn save_export(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
    ) -> Result<SavedExport, AppError>;
    /// Imports Mermaid (or Markdown with Mermaid blocks), lays out every
    /// diagram and validates it. Blocks that fail are reported, not dropped
    /// silently; `direction` overrides the layout direction of the source.
    fn import_mermaid(
        &self,
        source: &str,
        format: ImportFormat,
        default_title: &str,
        direction: Option<LayoutDirection>,
    ) -> Result<ImportReport, AppError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_format_from_path_ignores_extension_case() {
        assert_eq!(
            ImportFormat::from_path("flow.MMD"),
            Some(ImportFormat::Mermaid)
        );
        assert_eq!(
            ImportFormat::from_path("flow.Mermaid"),
            Some(ImportFormat::Mermaid)
        );
        assert_eq!(
            ImportFormat::from_path("notes.MD"),
            Some(ImportFormat::MermaidMarkdown)
        );
        assert_eq!(
            ImportFormat::from_path("notes.Markdown"),
            Some(ImportFormat::MermaidMarkdown)
        );
        assert_eq!(ImportFormat::from_path("notes.txt"), None);
    }

    #[test]
    fn export_format_from_id_ignores_case() {
        assert_eq!(ExportFormat::from_id("PNG"), Some(ExportFormat::Png));
        assert_eq!(ExportFormat::from_id(" Svg "), Some(ExportFormat::Svg));
        assert_eq!(ExportFormat::from_id("PUML"), Some(ExportFormat::PlantUml));
        assert_eq!(ExportFormat::from_id("Pdf"), Some(ExportFormat::Pdf));
        assert!(ExportFormat::Pdf.is_binary());
        assert_eq!(ExportFormat::from_id("jpg"), None);
    }
}
