//! Data transfer objects of the desktop driving adapter.
//!
//! DTOs belong to the adapter boundary: they use JSON-friendly camelCase and
//! are translated to/from the pure domain model. The domain never depends on
//! serde or on the shape of the UI payload.

use std::collections::BTreeMap;

use flexuml_domain::{
    find_element, find_relationship, Diagram, DiagramKind, Element, Relationship, DIAGRAM_SPECS,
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
    pub props: BTreeMap<String, String>,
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
            .ok_or_else(|| format!("tipo di diagramma sconosciuto `{}`", self.kind))?;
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDocumentDto {
    pub path: Option<String>,
    pub markdown: String,
    pub diagram: DiagramDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDocumentDto {
    pub path: String,
    pub markdown: String,
}
