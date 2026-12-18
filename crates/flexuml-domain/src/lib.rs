//! FlexUML domain: pure UML 2.5 sketch model, catalogue and validation.
//!
//! Hexagonal rule: this crate has zero dependencies and knows nothing about
//! Markdown, files, Tauri, SVG or any other adapter technology.

pub mod catalog;
pub mod layout;
pub mod model;
pub mod palette;
pub mod text;

pub use catalog::{
    all_elements, all_relationships, element_allowed, find_element, find_relationship,
    relationship_allowed, DiagramKind, DiagramSpec, ElementSpec, RelationshipSpec, DIAGRAM_SPECS,
    ELEMENT_SPECS, RELATIONSHIP_SPECS,
};
pub use layout::{
    auto_layout, auto_size, check_layout, find_free_position, isolated_elements,
    place_new_elements, relationship_label, relationship_label_anchors, relationship_points,
    reroute_attached, reroute_relationships, route_is_clean, route_relationship, AutoSizeOptions,
    LayoutDirection, LayoutIssue, LayoutIssueKind, LayoutOptions,
};
pub use model::{
    effective_line_weight, Diagram, DiagramMeta, Element, ElementKind, LineWeight, Point,
    Relationship, RelationshipKind, ValidationIssue,
};
pub use palette::{
    apply_palette, effective_element_color, effective_relationship_color, find_palette,
    nested_shade, normalize_color, plan_palette, Palette, PaletteAssignment, PALETTES,
};
