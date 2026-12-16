//! FlexUML domain: pure UML 2.5 sketch model, catalogue and validation.
//!
//! Hexagonal rule: this crate has zero dependencies and knows nothing about
//! Markdown, files, Tauri, SVG or any other adapter technology.

pub mod catalog;
pub mod model;

pub use catalog::{
    all_elements, all_relationships, element_allowed, find_element, find_relationship,
    relationship_allowed, DiagramKind, DiagramSpec, ElementSpec, RelationshipSpec, DIAGRAM_SPECS,
    ELEMENT_SPECS, RELATIONSHIP_SPECS,
};
pub use model::{
    Diagram, Element, ElementKind, Relationship, RelationshipKind, ValidationIssue,
};
