//! FlexUML domain: pure UML 2.5 sketch model, catalogue and validation.
//!
//! Hexagonal rule: this crate has zero dependencies and knows nothing about
//! Markdown, files, Tauri, SVG or any other adapter technology.

pub mod blocks;
pub mod catalog;
pub mod images;
pub mod layout;
pub mod model;
pub mod neural;
pub mod palette;
pub mod style;
pub mod text;

pub use catalog::{
    all_elements, all_relationships, element_allowed, find_element, find_relationship,
    relationship_allowed, DiagramKind, DiagramSpec, ElementSpec, RelationshipSpec, DIAGRAM_SPECS,
    ELEMENT_SPECS, RELATIONSHIP_SPECS,
};
pub use images::Images;
pub use layout::{
    auto_layout, auto_size, check_layout, check_layout_all_pairs, check_margin, clamp_margin,
    find_free_position, fit_container, isolated_elements, node_spacing_issues, place_new_elements,
    reattach_locked_routes, relationship_label, relationship_label_anchors, relationship_points,
    reroute_after_move, reroute_attached, reroute_relationships, route_is_clean,
    route_relationship, AutoSizeOptions, LayoutDirection, LayoutIssue, LayoutIssueKind,
    LayoutOptions, MARGIN_RANGE,
};
pub use model::{
    effective_line_weight, Diagram, DiagramMeta, Element, ElementKind, LayoutMargins, LineWeight,
    Point, Relationship, RelationshipKind, Side, ValidationIssue,
};
pub use palette::{
    apply_palette, effective_element_color, effective_relationship_color, find_palette,
    nested_shade, normalize_color, plan_palette, Palette, PaletteAssignment, PALETTES,
};
