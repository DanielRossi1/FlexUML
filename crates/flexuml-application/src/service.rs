//! Application service implementing the driving port with driven ports injected.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use flexuml_domain::{auto_layout, Diagram, DiagramKind, LayoutDirection, LayoutOptions};

use crate::ports::{
    AppError, DiagramExporter, DiagramImporter, DiagramUseCases, DocumentStore, ExportFormat,
    ExportOptions, ImportFormat, ImportIssue, ImportReport, ImportedDiagram, MarkdownCodec,
    OpenedDocument, SavedDocument, SavedExport,
};

/// Use-case interactor. It orchestrates domain validation and the driven
/// ports; it never touches the filesystem, Markdown syntax or UI directly.
pub struct DiagramService {
    codec: Arc<dyn MarkdownCodec>,
    store: Arc<dyn DocumentStore>,
    exporter: Arc<dyn DiagramExporter>,
    importer: Arc<dyn DiagramImporter>,
    counter: AtomicU64,
}

impl DiagramService {
    pub fn new(
        codec: Arc<dyn MarkdownCodec>,
        store: Arc<dyn DocumentStore>,
        exporter: Arc<dyn DiagramExporter>,
        importer: Arc<dyn DiagramImporter>,
    ) -> Self {
        Self {
            codec,
            store,
            exporter,
            importer,
            counter: AtomicU64::new(1),
        }
    }

    fn ensure_valid(&self, diagram: &Diagram) -> Result<(), AppError> {
        diagram.validate().map_err(AppError::Validation)
    }

    fn next_diagram_id(&self) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let sequence = self.counter.fetch_add(1, Ordering::Relaxed);
        format!("diagram-{nanos:x}-{sequence}")
    }
}

impl DiagramUseCases for DiagramService {
    fn new_diagram(&self, kind: DiagramKind, title: Option<String>) -> Result<Diagram, AppError> {
        let title = title
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| kind.label().to_owned());
        Ok(Diagram::new(kind, title).with_id(self.next_diagram_id()))
    }

    fn validate(&self, diagram: &Diagram) -> Result<(), AppError> {
        self.ensure_valid(diagram)
    }

    fn encode_markdown(&self, diagram: &Diagram) -> Result<String, AppError> {
        self.ensure_valid(diagram)?;
        self.codec.encode(diagram)
    }

    fn parse_markdown(&self, markdown: &str) -> Result<Diagram, AppError> {
        let diagram = self.codec.decode(markdown)?;
        self.ensure_valid(&diagram)?;
        Ok(diagram)
    }

    fn open(&self, location: &str) -> Result<OpenedDocument, AppError> {
        let markdown = self.store.read(location)?;
        let diagram = self.parse_markdown(&markdown)?;
        Ok(OpenedDocument {
            location: location.to_owned(),
            markdown,
            diagram,
        })
    }

    fn save(&self, location: &str, diagram: &Diagram) -> Result<SavedDocument, AppError> {
        self.ensure_valid(diagram)?;
        let markdown = self.codec.encode(diagram)?;
        self.store.write(location, &markdown)?;
        Ok(SavedDocument {
            location: location.to_owned(),
            markdown,
        })
    }

    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError> {
        self.ensure_valid(diagram)?;
        if format.is_binary() {
            return Err(AppError::Export(format!(
                "{} is a binary format: use export_bytes or save_export",
                format.label()
            )));
        }
        self.exporter.export(diagram, format)
    }

    fn export_bytes(&self, diagram: &Diagram, format: ExportFormat) -> Result<Vec<u8>, AppError> {
        self.ensure_valid(diagram)?;
        self.exporter.export_bytes(diagram, format)
    }

    fn export_bytes_with(
        &self,
        diagram: &Diagram,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, AppError> {
        self.ensure_valid(diagram)?;
        self.exporter.export_bytes_with(diagram, format, options)
    }

    fn save_export_with(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<String, AppError> {
        let bytes = self.export_bytes_with(diagram, format, options)?;
        self.store.write_bytes(location, &bytes)?;
        Ok(location.to_owned())
    }

    fn save_export(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
    ) -> Result<SavedExport, AppError> {
        let contents = self.export(diagram, format)?;
        self.store.write(location, &contents)?;
        Ok(SavedExport {
            location: location.to_owned(),
            contents,
        })
    }

    fn save_export_bytes(
        &self,
        location: &str,
        diagram: &Diagram,
        format: ExportFormat,
    ) -> Result<String, AppError> {
        let bytes = self.export_bytes(diagram, format)?;
        self.store.write_bytes(location, &bytes)?;
        Ok(location.to_owned())
    }

    fn import_mermaid(
        &self,
        source: &str,
        format: ImportFormat,
        default_title: &str,
        direction: Option<LayoutDirection>,
    ) -> Result<ImportReport, AppError> {
        let ImportReport {
            diagrams: imported,
            mut issues,
        } = self.importer.import(source, format, default_title)?;
        let mut diagrams = Vec::new();
        for item in imported {
            let target = direction
                .or(item.direction)
                .unwrap_or(LayoutDirection::TopToBottom);
            let placed = auto_layout(
                &item.diagram.with_id(self.next_diagram_id()),
                &LayoutOptions::default(),
                target,
            );
            match placed.validate() {
                Ok(()) => diagrams.push(ImportedDiagram {
                    label: item.label,
                    diagram: placed,
                    direction: Some(target),
                }),
                Err(list) => issues.extend(list.into_iter().map(|issue| ImportIssue {
                    block: item.label.clone(),
                    line: 0,
                    message: format!("{}: {}", issue.path, issue.message),
                    fatal: true,
                })),
            }
        }
        Ok(ImportReport { diagrams, issues })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    use flexuml_domain::{Element, Relationship};

    #[derive(Default)]
    struct MemoryStore {
        files: Mutex<HashMap<String, String>>,
    }

    impl DocumentStore for MemoryStore {
        fn read(&self, location: &str) -> Result<String, AppError> {
            self.files
                .lock()
                .unwrap()
                .get(location)
                .cloned()
                .ok_or_else(|| AppError::Storage(format!("file not found: {location}")))
        }

        fn write(&self, location: &str, contents: &str) -> Result<(), AppError> {
            self.files
                .lock()
                .unwrap()
                .insert(location.to_owned(), contents.to_owned());
            Ok(())
        }
    }

    /// Fake codec proving the service is testable without the Markdown adapter.
    struct FakeCodec;

    impl MarkdownCodec for FakeCodec {
        fn encode(&self, diagram: &Diagram) -> Result<String, AppError> {
            Ok(format!("FAKE:{}:{}", diagram.kind.id(), diagram.title))
        }

        fn decode(&self, markdown: &str) -> Result<Diagram, AppError> {
            let mut parts = markdown.splitn(3, ':');
            let (Some("FAKE"), Some(kind), Some(title)) =
                (parts.next(), parts.next(), parts.next())
            else {
                return Err(AppError::Codec("invalid fake format".into()));
            };
            let kind =
                DiagramKind::from_id(kind).ok_or_else(|| AppError::Codec("unknown kind".into()))?;
            Ok(Diagram::new(kind, title))
        }
    }

    struct FakeExporter;

    impl DiagramExporter for FakeExporter {
        fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError> {
            Ok(format!("{}:{}", format.id(), diagram.title))
        }
    }

    struct FakeImporter;

    impl DiagramImporter for FakeImporter {
        fn import(
            &self,
            _source: &str,
            _format: ImportFormat,
            default_title: &str,
        ) -> Result<ImportReport, AppError> {
            let mut diagram = Diagram::new(DiagramKind::Graph, default_title);
            diagram.push_element(Element::with_catalog_size("a", "graph_node", "A", 0.0, 0.0));
            diagram.push_element(Element::with_catalog_size("b", "graph_node", "B", 0.0, 0.0));
            diagram.push_relationship(Relationship::new("r", "graph_edge", "a", "b"));
            Ok(ImportReport {
                diagrams: vec![ImportedDiagram {
                    label: default_title.to_owned(),
                    diagram,
                    direction: None,
                }],
                issues: Vec::new(),
            })
        }
    }

    fn service() -> DiagramService {
        DiagramService::new(
            Arc::new(FakeCodec),
            Arc::new(MemoryStore::default()),
            Arc::new(FakeExporter),
            Arc::new(FakeImporter),
        )
    }

    #[test]
    fn new_diagram_uses_kind_label_when_title_is_blank() {
        let diagram = service()
            .new_diagram(DiagramKind::UseCase, Some("  ".into()))
            .unwrap();
        assert_eq!(diagram.title, "Use case diagram");
        assert_eq!(diagram.kind, DiagramKind::UseCase);
        assert!(diagram.id.starts_with("diagram-"));
    }

    #[test]
    fn save_then_open_roundtrips_through_ports() {
        let service = service();
        let mut diagram = service
            .new_diagram(DiagramKind::Class, Some("Orders".into()))
            .unwrap();
        diagram.push_element(Element::with_catalog_size(
            "a", "class", "Customer", 10.0, 20.0,
        ));
        diagram.push_relationship(Relationship::new("r", "dependency", "a", "a"));

        let saved = service.save("/tmp/orders.md", &diagram).unwrap();
        assert_eq!(saved.markdown, "FAKE:class:Orders");

        let opened = service.open("/tmp/orders.md").unwrap();
        assert_eq!(opened.location, "/tmp/orders.md");
        assert_eq!(opened.diagram.kind, DiagramKind::Class);
        assert_eq!(opened.diagram.title, "Orders");
    }

    #[test]
    fn invalid_diagram_is_rejected_before_reaching_adapters() {
        let service = service();
        let mut diagram = service
            .new_diagram(DiagramKind::Class, Some("X".into()))
            .unwrap();
        diagram.push_element(Element::with_catalog_size("a", "actor", "Actor", 0.0, 0.0));
        let error = service.save("/tmp/x.md", &diagram).unwrap_err();
        assert!(matches!(error, AppError::Validation(_)));
        assert!(matches!(
            service.open("/tmp/x.md").unwrap_err(),
            AppError::Storage(_)
        ));
    }

    #[test]
    fn import_lays_out_and_validates_imported_diagrams() {
        let report = service()
            .import_mermaid("graph LR", ImportFormat::Mermaid, "flow", None)
            .unwrap();
        assert!(report.issues.is_empty());
        let diagram = &report.diagrams[0].diagram;
        assert!(!diagram.id.is_empty());
        let (a, b) = (diagram.element("a").unwrap(), diagram.element("b").unwrap());
        assert!(a.x != b.x || a.y != b.y, "auto layout must separate nodes");
        assert_eq!(
            report.diagrams[0].direction,
            Some(LayoutDirection::TopToBottom)
        );
    }

    #[test]
    fn export_goes_through_exporter_port() {
        let service = service();
        let diagram = service
            .new_diagram(DiagramKind::Sequence, Some("S".into()))
            .unwrap();
        let output = service.export(&diagram, ExportFormat::Mermaid).unwrap();
        assert_eq!(output, "mermaid:S");
    }
}
