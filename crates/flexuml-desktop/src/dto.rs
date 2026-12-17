//! Data transfer objects of the desktop driving adapter.
//!
//! DTOs belong to the adapter boundary: they use JSON-friendly camelCase and
//! are translated to/from the pure domain model. The domain never depends on
//! serde or on the shape of the UI payload.

use std::collections::BTreeMap;

use flexuml_domain::{
    find_element, find_relationship, Diagram, DiagramKind, Element, LayoutIssue, LayoutOptions,
    Point, Relationship, DIAGRAM_SPECS,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementDto {
    pub id: String,
    pub kind: String,
    pub name: String,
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
    pub elements: Vec<ElementDto>,
    #[serde(default)]
    pub relationships: Vec<RelationshipDto>,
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
            elements: self
                .elements
                .into_iter()
                .map(|element| Element {
                    id: element.id,
                    kind: element.kind.as_str().into(),
                    name: element.name,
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
                .map(|relationship| Relationship {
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
                    props: relationship.props,
                })
                .collect(),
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
            elements: diagram
                .elements
                .iter()
                .map(|element| ElementDto {
                    id: element.id.clone(),
                    kind: element.kind.as_str().to_owned(),
                    name: element.name.clone(),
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
                    props: relationship.props.clone(),
                })
                .collect(),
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
pub struct CatalogDto {
    pub format: u32,
    pub diagrams: Vec<DiagramCatalogDto>,
    pub element_count: usize,
    pub relationship_count: usize,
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
    24.0
}
fn default_node_edge() -> f64 {
    16.0
}
fn default_edge_edge() -> f64 {
    12.0
}
fn default_true() -> bool {
    true
}

impl Default for LayoutOptionsDto {
    fn default() -> Self {
        Self {
            node_node: 24.0,
            node_edge: 16.0,
            edge_edge: 12.0,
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
