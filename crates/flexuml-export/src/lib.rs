//! Driven adapter: exports diagrams to Mermaid, PlantUML, SVG, PNG and PDF.

mod decor;
mod mermaid;
mod pdf;
mod plantuml;
mod svg;
mod theme;
mod util;

use flexuml_application::{AppError, DiagramExporter, ExportFormat, ExportOptions};

pub use decor::{export_options, frame_abbreviation, iso_from_unix, today_iso, DecorSwitches};
use flexuml_domain::Diagram;
pub(crate) use svg::{esc as svg_esc, num as svg_num};

/// Composite exporter adapter implementing the [`DiagramExporter`] port.
#[derive(Debug, Default, Clone, Copy)]
pub struct CompositeExporter;

impl CompositeExporter {
    pub fn new() -> Self {
        Self
    }

    pub fn export_mermaid(&self, diagram: &Diagram) -> String {
        mermaid::export(diagram)
    }

    pub fn export_plantuml(&self, diagram: &Diagram) -> String {
        plantuml::export(diagram)
    }

    pub fn export_svg(&self, diagram: &Diagram) -> String {
        svg::export(diagram)
    }

    /// SVG with the frame, title and title block resolved from `options`.
    pub fn export_svg_with(&self, diagram: &Diagram, options: &ExportOptions) -> String {
        svg::export_with(diagram, options)
    }

    pub fn export_png(&self, diagram: &Diagram, scale: f32) -> Result<Vec<u8>, String> {
        svg::render_png(diagram, scale, &ExportOptions::default())
    }

    pub fn export_png_with(
        &self,
        diagram: &Diagram,
        scale: f32,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, String> {
        svg::render_png(diagram, scale, options)
    }

    /// One-page vector PDF with selectable text.
    pub fn export_pdf(&self, diagram: &Diagram) -> Result<Vec<u8>, String> {
        pdf::render_pdf(diagram, &ExportOptions::default())
    }

    /// PDF with the same decorations as [`Self::export_svg_with`].
    pub fn export_pdf_with(
        &self,
        diagram: &Diagram,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, String> {
        pdf::render_pdf(diagram, options)
    }
}

impl DiagramExporter for CompositeExporter {
    fn export(&self, diagram: &Diagram, format: ExportFormat) -> Result<String, AppError> {
        Ok(match format {
            ExportFormat::Mermaid => self.export_mermaid(diagram),
            ExportFormat::PlantUml => self.export_plantuml(diagram),
            ExportFormat::Svg => self.export_svg(diagram),
            ExportFormat::Png => {
                return Err(AppError::Export(
                    "PNG is binary: use export_bytes".to_owned(),
                ))
            }
            ExportFormat::Pdf => {
                return Err(AppError::Export(
                    "PDF is binary: use export_bytes".to_owned(),
                ))
            }
        })
    }

    fn export_bytes_with(
        &self,
        diagram: &Diagram,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, AppError> {
        match format {
            ExportFormat::Svg => Ok(self.export_svg_with(diagram, options).into_bytes()),
            ExportFormat::Png => self
                .export_png_with(
                    diagram,
                    options.scale.unwrap_or(2.0).clamp(0.5, 8.0),
                    options,
                )
                .map_err(|message| AppError::Export(format!("PNG export failed: {message}"))),
            ExportFormat::Pdf => self
                .export_pdf_with(diagram, options)
                .map_err(|message| AppError::Export(format!("PDF export failed: {message}"))),
            other => self.export(diagram, other).map(String::into_bytes),
        }
    }

    fn export_bytes(&self, diagram: &Diagram, format: ExportFormat) -> Result<Vec<u8>, AppError> {
        match format {
            ExportFormat::Png => self
                .export_png(diagram, 2.0)
                .map_err(|message| AppError::Export(format!("PNG export failed: {message}"))),
            ExportFormat::Pdf => self
                .export_pdf(diagram)
                .map_err(|message| AppError::Export(format!("PDF export failed: {message}"))),
            other => self.export(diagram, other).map(String::into_bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::{DiagramKind, Element, Relationship};

    fn class_diagram() -> Diagram {
        Diagram::new(DiagramKind::Class, "Orders")
            .with_elements([
                Element::with_catalog_size("a", "class", "Customer", 0.0, 0.0)
                    .with_attributes(["+ id: UUID"])
                    .with_methods(["+ placeOrder(): Order"]),
                Element::with_catalog_size("b", "interface", "Payable", 300.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b")
                    .with_label("pays")
                    .with_source_multiplicity("1")
                    .with_target_multiplicity("0..*"),
                Relationship::new("r2", "realization", "a", "b"),
            ])
    }

    #[test]
    fn mermaid_class_diagram_is_valid_looking() {
        let output = CompositeExporter.export_mermaid(&class_diagram());
        assert!(output.starts_with("classDiagram\n"));
        assert!(output.contains("class Customer"));
        assert!(output.contains("<<interface>>"));
        assert!(output.contains("Customer \"1\" -- \"0..*\" Payable : pays"));
        assert!(output.contains("Customer ..|> Payable"));
    }

    #[test]
    fn plantuml_class_diagram_is_valid_looking() {
        let output = CompositeExporter.export_plantuml(&class_diagram());
        assert!(output.starts_with("@startuml\n"));
        assert!(output.ends_with("@enduml\n"));
        assert!(output.contains("class \"Customer\" as Customer {"));
        assert!(output.contains("interface \"Payable\" as Payable"));
        assert!(output.contains("Customer \"1\" -- \"0..*\" Payable : pays"));
        assert!(output.contains("Customer ..|> Payable"));
    }

    #[test]
    fn sequence_diagrams_export_messages_in_order() {
        let diagram = Diagram::new(DiagramKind::Sequence, "Checkout")
            .with_elements([
                Element::with_catalog_size("a", "lifeline", "Client", 0.0, 0.0),
                Element::with_catalog_size("b", "lifeline", "Server", 250.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("m2", "message_reply", "b", "a")
                    .with_label("ok")
                    .with_order(2),
                Relationship::new("m1", "message_sync", "a", "b")
                    .with_label("checkout()")
                    .with_order(1),
            ]);
        let mermaid = CompositeExporter.export_mermaid(&diagram);
        let mermaid_call = mermaid.find("Client->>Server: checkout()").unwrap();
        let mermaid_reply = mermaid.find("Server-->>Client: ok").unwrap();
        assert!(mermaid_call < mermaid_reply);

        let plantuml = CompositeExporter.export_plantuml(&diagram);
        let call = plantuml.find("Client -> Server : checkout()").unwrap();
        let reply = plantuml.find("Server --> Client : ok").unwrap();
        assert!(call < reply);
    }

    #[test]
    fn every_diagram_kind_exports_to_both_formats() {
        for kind in DiagramKind::ALL {
            let diagram = Diagram::new(kind, "Test title");
            let mermaid = CompositeExporter.export_mermaid(&diagram);
            let plantuml = CompositeExporter.export_plantuml(&diagram);
            assert!(!mermaid.trim().is_empty(), "empty Mermaid for {kind:?}");
            assert!(
                plantuml.starts_with("@startuml\n") && plantuml.ends_with("@enduml\n"),
                "bad PlantUML wrapper for {kind:?}"
            );
        }
    }

    #[test]
    fn state_diagram_maps_pseudostates_to_star_syntax() {
        let diagram = Diagram::new(DiagramKind::StateMachine, "Cycle")
            .with_elements([
                Element::with_catalog_size("i", "initial_pseudo", "", 0.0, 0.0),
                Element::with_catalog_size("s", "state", "Active", 100.0, 0.0),
                Element::with_catalog_size("f", "final_state", "", 300.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("t1", "transition", "i", "s"),
                Relationship::new("t2", "transition", "s", "f").with_label("stop"),
            ]);
        let mermaid = CompositeExporter.export_mermaid(&diagram);
        assert!(mermaid.contains("[*] --> Active"));
        assert!(mermaid.contains("Active --> [*] : stop"));
        let plantuml = CompositeExporter.export_plantuml(&diagram);
        assert!(plantuml.contains("[*] --> Active"));
        assert!(plantuml.contains("Active --> [*] : stop"));
    }

    #[test]
    fn timing_diagram_generates_time_markers() {
        let diagram = Diagram::new(DiagramKind::Timing, "Latency").with_elements([
            Element::with_catalog_size("lane", "timing_lifeline", "Network", 0.0, 100.0),
            Element::with_catalog_size("s1", "timing_state", "Idle", 100.0, 110.0)
                .with_parent("lane"),
            Element::with_catalog_size("s2", "timing_state", "Busy", 360.0, 110.0)
                .with_parent("lane"),
        ]);
        let plantuml = CompositeExporter.export_plantuml(&diagram);
        assert!(plantuml.contains("robust \"Network\" as Network"));
        assert!(plantuml.contains("@100\nNetwork is Idle"));
        assert!(plantuml.contains("@360\nNetwork is Busy"));
    }
}
