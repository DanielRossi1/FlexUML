//! Data transfer objects of the desktop driving adapter.
//!
//! DTOs belong to the adapter boundary: they use JSON-friendly camelCase and
//! are translated to/from the pure domain model. The domain never depends on
//! serde or on the shape of the UI payload.

use std::collections::BTreeMap;

use flexuml_domain::{
    find_element, find_relationship, Diagram, DiagramKind, DiagramMeta, Element, LayoutIssue,
    LayoutOptions, Point, Relationship, Side, DIAGRAM_SPECS,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementDto {
    pub id: String,
    pub kind: String,
    pub name: String,
    /// Multi-line note body (empty: the name is shown).
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub is_abstract: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub stereotype: Option<String>,
    #[serde(default)]
    pub attributes: Vec<String>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub props: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PointDto {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipDto {
    pub id: String,
    pub kind: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub source_multiplicity: Option<String>,
    #[serde(default)]
    pub target_multiplicity: Option<String>,
    #[serde(default)]
    pub stereotype: Option<String>,
    #[serde(default)]
    pub order: Option<u32>,
    #[serde(default)]
    pub waypoints: Vec<PointDto>,
    #[serde(default)]
    pub color: Option<String>,
    /// `thin`, `normal` or `bold`; absent means automatic (thin inside one container).
    #[serde(default)]
    pub line_weight: Option<String>,
    /// A locked route is never re-routed automatically.
    #[serde(default)]
    pub locked: bool,
    /// `top`, `right`, `bottom` or `left`. Absent means automatic.
    #[serde(default)]
    pub source_side: Option<String>,
    #[serde(default)]
    pub target_side: Option<String>,
    #[serde(default)]
    pub props: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramDto {
    pub id: String,
    pub title: String,
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub meta: MetaDto,
    /// Layout spacing stored in the document. Absent means the defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMarginsDto>,
    #[serde(default)]
    pub elements: Vec<ElementDto>,
    #[serde(default)]
    pub relationships: Vec<RelationshipDto>,
    /// Embedded pictures, id to data URI. Layout and analysis calls may leave
    /// them out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, String>,
}

/// Per-document layout spacing (`nodeNode`, `nodeEdge`, `edgeEdge`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutMarginsDto {
    pub node_node: f64,
    pub node_edge: f64,
    pub edge_edge: f64,
}

impl From<flexuml_domain::LayoutMargins> for LayoutMarginsDto {
    fn from(margins: flexuml_domain::LayoutMargins) -> Self {
        Self {
            node_node: margins.node_node,
            node_edge: margins.node_edge,
            edge_edge: margins.edge_edge,
        }
    }
}

impl From<LayoutMarginsDto> for flexuml_domain::LayoutMargins {
    fn from(margins: LayoutMarginsDto) -> Self {
        Self {
            node_node: flexuml_domain::clamp_margin(
                margins.node_node,
                flexuml_domain::layout::DEFAULT_NODE_NODE,
            ),
            node_edge: flexuml_domain::clamp_margin(
                margins.node_edge,
                flexuml_domain::layout::DEFAULT_NODE_EDGE,
            ),
            edge_edge: flexuml_domain::clamp_margin(
                margins.edge_edge,
                flexuml_domain::layout::DEFAULT_EDGE_EDGE,
            ),
        }
    }
}

/// Front matter metadata and export decoration switches.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MetaDto {
    pub subtitle: String,
    pub project: String,
    pub author: String,
    pub organization: String,
    pub version: String,
    pub status: String,
    pub date: String,
    pub frame: bool,
    pub show_title: bool,
    pub title_block: bool,
}

impl Default for MetaDto {
    fn default() -> Self {
        DiagramMeta::default().into()
    }
}

impl From<DiagramMeta> for MetaDto {
    fn from(meta: DiagramMeta) -> Self {
        Self {
            subtitle: meta.subtitle,
            project: meta.project,
            author: meta.author,
            organization: meta.organization,
            version: meta.version,
            status: meta.status,
            date: meta.date,
            frame: meta.frame,
            show_title: meta.show_title,
            title_block: meta.title_block,
        }
    }
}

impl From<MetaDto> for DiagramMeta {
    fn from(meta: MetaDto) -> Self {
        Self {
            subtitle: meta.subtitle,
            project: meta.project,
            author: meta.author,
            organization: meta.organization,
            version: meta.version,
            status: meta.status,
            date: meta.date,
            frame: meta.frame,
            show_title: meta.show_title,
            title_block: meta.title_block,
        }
    }
}

impl DiagramDto {
    pub fn into_domain(self) -> Result<Diagram, String> {
        let kind = DiagramKind::from_id(self.kind.trim())
            .ok_or_else(|| format!("unknown diagram kind `{}`", self.kind))?;
        Ok(Diagram {
            id: self.id,
            title: self.title,
            kind,
            description: self.description,
            meta: self.meta.into(),
            layout: self
                .layout
                .map(flexuml_domain::LayoutMargins::from)
                .and_then(flexuml_domain::LayoutMargins::normalized),
            elements: self
                .elements
                .into_iter()
                .map(|element| Element {
                    id: element.id,
                    kind: element.kind.as_str().into(),
                    name: element.name,
                    text: element.text,
                    is_abstract: element.is_abstract,
                    x: element.x,
                    y: element.y,
                    width: element.width,
                    height: element.height,
                    stereotype: element.stereotype,
                    attributes: element.attributes,
                    methods: element.methods,
                    color: element.color,
                    parent: element.parent,
                    locked: element.locked,
                    props: element.props,
                })
                .collect(),
            relationships: self
                .relationships
                .into_iter()
                .map(|relationship| {
                    let line_weight = match relationship.line_weight.as_deref() {
                        None | Some("") => None,
                        Some(text) => Some(flexuml_domain::LineWeight::parse(text).ok_or_else(
                            || {
                                format!(
                                    "unknown lineWeight `{text}` on relationship `{}` (use thin, normal or bold)",
                                    relationship.id
                                )
                            },
                        )?),
                    };
                    let side = |text: &Option<String>, field: &str| match text.as_deref() {
                        None | Some("") => Ok(None),
                        Some(text) => Side::parse(text).map(Some).ok_or_else(|| {
                            format!(
                                "unknown {field} `{text}` on relationship `{}` (use top, right, bottom or left)",
                                relationship.id
                            )
                        }),
                    };
                    let source_side = side(&relationship.source_side, "sourceSide")?;
                    let target_side = side(&relationship.target_side, "targetSide")?;
                    Ok(Relationship {
                    id: relationship.id,
                    kind: relationship.kind.as_str().into(),
                    from: relationship.from,
                    to: relationship.to,
                    label: relationship.label,
                    source_multiplicity: relationship.source_multiplicity,
                    target_multiplicity: relationship.target_multiplicity,
                    stereotype: relationship.stereotype,
                    order: relationship.order,
                    waypoints: relationship
                        .waypoints
                        .into_iter()
                        .map(|point| Point::new(point.x, point.y))
                        .collect(),
                    color: relationship.color,
                    line_weight,
                    locked: relationship.locked,
                    source_side,
                    target_side,
                    props: relationship.props,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            images: self.images.into(),
        })
    }
}

impl From<&Diagram> for DiagramDto {
    fn from(diagram: &Diagram) -> Self {
        Self {
            id: diagram.id.clone(),
            title: diagram.title.clone(),
            kind: diagram.kind.id().to_owned(),
            description: diagram.description.clone(),
            meta: diagram.meta.clone().into(),
            layout: diagram.layout.map(Into::into),
            elements: diagram
                .elements
                .iter()
                .map(|element| ElementDto {
                    id: element.id.clone(),
                    kind: element.kind.as_str().to_owned(),
                    name: element.name.clone(),
                    text: element.text.clone(),
                    is_abstract: element.is_abstract,
                    x: element.x,
                    y: element.y,
                    width: element.width,
                    height: element.height,
                    stereotype: element.stereotype.clone(),
                    attributes: element.attributes.clone(),
                    methods: element.methods.clone(),
                    color: element.color.clone(),
                    parent: element.parent.clone(),
                    locked: element.locked,
                    props: element.props.clone(),
                })
                .collect(),
            relationships: diagram
                .relationships
                .iter()
                .map(|relationship| RelationshipDto {
                    id: relationship.id.clone(),
                    kind: relationship.kind.as_str().to_owned(),
                    from: relationship.from.clone(),
                    to: relationship.to.clone(),
                    label: relationship.label.clone(),
                    source_multiplicity: relationship.source_multiplicity.clone(),
                    target_multiplicity: relationship.target_multiplicity.clone(),
                    stereotype: relationship.stereotype.clone(),
                    order: relationship.order,
                    waypoints: relationship
                        .waypoints
                        .iter()
                        .map(|point| PointDto {
                            x: point.x,
                            y: point.y,
                        })
                        .collect(),
                    color: relationship.color.clone(),
                    line_weight: relationship.line_weight.map(|w| w.as_str().to_owned()),
                    locked: relationship.locked,
                    source_side: relationship.source_side.map(|s| s.as_str().to_owned()),
                    target_side: relationship.target_side.map(|s| s.as_str().to_owned()),
                    props: relationship.props.clone(),
                })
                .collect(),
            images: (*diagram.images).clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSpecDto {
    pub id: &'static str,
    pub label: &'static str,
    pub default_name: &'static str,
    pub width: f64,
    pub height: f64,
    pub compartments: bool,
    pub back_layer: bool,
    pub has_text: bool,
    pub shapeable: bool,
    pub rounded: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipSpecDto {
    pub id: &'static str,
    pub label: &'static str,
    pub default_label: &'static str,
    pub allow_self: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramCatalogDto {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default_relationship: &'static str,
    pub elements: Vec<ElementSpecDto>,
    pub relationships: Vec<RelationshipSpecDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteDto {
    pub id: &'static str,
    pub label: &'static str,
    pub colors: Vec<&'static str>,
}

/// A ready fragment of the block library, positions relative to 0,0.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDto {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// Diagram kinds the block fits.
    pub diagrams: Vec<&'static str>,
    pub elements: Vec<ElementDto>,
    pub relationships: Vec<RelationshipDto>,
}

fn block_dtos() -> Vec<BlockDto> {
    flexuml_domain::blocks::blocks()
        .iter()
        .map(|block| {
            let diagram = Diagram::new(block.diagrams[0], block.label)
                .with_elements(block.elements.clone())
                .with_relationships(block.relationships.clone());
            let dto = DiagramDto::from(&diagram);
            BlockDto {
                id: block.id,
                label: block.label,
                group: block.group,
                diagrams: block.diagrams.iter().map(|kind| kind.id()).collect(),
                elements: dto.elements,
                relationships: dto.relationships,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDto {
    pub format: u32,
    pub diagrams: Vec<DiagramCatalogDto>,
    pub palettes: Vec<PaletteDto>,
    /// Names the `shape` key of a shapeable element accepts.
    pub shapes: Vec<&'static str>,
    /// The block library.
    pub blocks: Vec<BlockDto>,
    pub element_count: usize,
    pub relationship_count: usize,
}

pub fn palette_dtos() -> Vec<PaletteDto> {
    flexuml_domain::PALETTES
        .iter()
        .map(|palette| PaletteDto {
            id: palette.id,
            label: palette.label,
            colors: palette.colors.to_vec(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteAssignmentDto {
    pub element_id: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteResultDto {
    pub diagram: DiagramDto,
    pub assignments: Vec<PaletteAssignmentDto>,
}

pub fn build_catalog() -> CatalogDto {
    let diagrams = DIAGRAM_SPECS
        .iter()
        .map(|spec| DiagramCatalogDto {
            id: spec.kind.id(),
            label: spec.label,
            description: spec.description,
            default_relationship: spec.default_relationship,
            elements: spec
                .elements
                .iter()
                .filter_map(|id| find_element(id))
                .map(|element| ElementSpecDto {
                    id: element.id,
                    label: element.label,
                    default_name: element.default_name,
                    width: element.width,
                    height: element.height,
                    compartments: element.compartments,
                    back_layer: element.back_layer,
                    has_text: element.has_text,
                    shapeable: flexuml_domain::style::is_shapeable(element.id),
                    rounded: flexuml_domain::style::has_corner_radius(element.id),
                })
                .collect(),
            relationships: spec
                .relationships
                .iter()
                .filter_map(|id| find_relationship(id))
                .map(|relationship| RelationshipSpecDto {
                    id: relationship.id,
                    label: relationship.label,
                    default_label: relationship.default_label,
                    allow_self: relationship.allow_self,
                })
                .collect(),
        })
        .collect();
    CatalogDto {
        format: 1,
        diagrams,
        palettes: palette_dtos(),
        shapes: flexuml_domain::style::Shape::ALL
            .iter()
            .map(|shape| shape.as_str())
            .collect(),
        blocks: block_dtos(),
        element_count: flexuml_domain::all_elements().len(),
        relationship_count: flexuml_domain::all_relationships().len(),
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutOptionsDto {
    #[serde(default = "default_node_node")]
    pub node_node: f64,
    #[serde(default = "default_node_edge")]
    pub node_edge: f64,
    #[serde(default = "default_edge_edge")]
    pub edge_edge: f64,
    #[serde(default = "default_true")]
    pub include_isolated: bool,
    #[serde(default)]
    pub count_crossings_as_errors: bool,
}

fn default_node_node() -> f64 {
    flexuml_domain::layout::DEFAULT_NODE_NODE
}
fn default_node_edge() -> f64 {
    flexuml_domain::layout::DEFAULT_NODE_EDGE
}
fn default_edge_edge() -> f64 {
    flexuml_domain::layout::DEFAULT_EDGE_EDGE
}
fn default_true() -> bool {
    true
}

impl Default for LayoutOptionsDto {
    fn default() -> Self {
        Self {
            node_node: flexuml_domain::layout::DEFAULT_NODE_NODE,
            node_edge: flexuml_domain::layout::DEFAULT_NODE_EDGE,
            edge_edge: flexuml_domain::layout::DEFAULT_EDGE_EDGE,
            include_isolated: true,
            count_crossings_as_errors: false,
        }
    }
}

impl From<&LayoutOptionsDto> for LayoutOptions {
    fn from(value: &LayoutOptionsDto) -> Self {
        LayoutOptions {
            node_node: value.node_node.max(0.0),
            node_edge: value.node_edge.max(0.0),
            edge_edge: value.edge_edge.max(0.0),
            include_isolated: value.include_isolated,
            count_crossings_as_errors: value.count_crossings_as_errors,
        }
    }
}

impl From<&LayoutOptions> for LayoutOptionsDto {
    fn from(value: &LayoutOptions) -> Self {
        Self {
            node_node: value.node_node,
            node_edge: value.node_edge,
            edge_edge: value.edge_edge,
            include_isolated: value.include_isolated,
            count_crossings_as_errors: value.count_crossings_as_errors,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutIssueDto {
    pub kind: &'static str,
    pub message: String,
    pub elements: Vec<String>,
    pub relationships: Vec<String>,
}

impl From<&LayoutIssue> for LayoutIssueDto {
    fn from(issue: &LayoutIssue) -> Self {
        Self {
            kind: issue.kind.id(),
            message: issue.message.clone(),
            elements: issue.elements.clone(),
            relationships: issue.relationships.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutReportDto {
    pub issues: Vec<LayoutIssueDto>,
    pub isolated: Vec<String>,
    pub options: LayoutOptionsDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDocumentDto {
    pub path: Option<String>,
    pub markdown: String,
    pub diagram: DiagramDto,
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDocumentDto {
    pub path: String,
    pub markdown: String,
    pub modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReportDto {
    pub semantic_valid: bool,
    pub errors: Vec<String>,
    /// Non-blocking design advice (see `Diagram::warnings`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub design_warnings: Vec<String>,
    pub warnings: Vec<LayoutIssueDto>,
    pub layout_issues: Vec<LayoutIssueDto>,
    pub isolated: Vec<String>,
    pub options: LayoutOptionsDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutResultDto {
    pub diagram: DiagramDto,
    pub direction: &'static str,
    pub report: LayoutReportDto,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedBytesDto {
    pub format: &'static str,
    pub mime_type: &'static str,
    pub base64: String,
    pub byte_length: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentPollDto {
    pub exists: bool,
    pub modified_ms: Option<u64>,
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedDiagramDto {
    pub label: String,
    pub diagram: DiagramDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssueDto {
    pub block: String,
    pub line: usize,
    pub message: String,
    pub fatal: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReportDto {
    pub diagrams: Vec<ImportedDiagramDto>,
    pub issues: Vec<ImportIssueDto>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ui_catalog_file_matches_the_backend() {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../ui/catalog.json")).unwrap();
        let built = serde_json::to_value(build_catalog()).unwrap();
        assert_eq!(file, built);
    }

    #[test]
    fn pictures_may_be_left_out_of_a_payload() {
        let diagram: DiagramDto = serde_json::from_value(serde_json::json!({
            "id": "d", "title": "d", "kind": "class",
            "elements": [{"id": "a", "kind": "image", "name": "", "x": 0, "y": 0,
                          "width": 200, "height": 150, "props": {"image": "p"}}],
        }))
        .unwrap();
        let domain = diagram.clone().into_domain().unwrap();
        assert!(domain.validate().is_ok());
        assert!(domain.warnings().is_empty());
        let back = serde_json::to_value(DiagramDto::from(&domain)).unwrap();
        assert!(back.get("images").is_none());
    }
}
