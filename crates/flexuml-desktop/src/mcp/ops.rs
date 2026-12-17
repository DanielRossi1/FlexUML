//! Pure helpers shared by the MCP tool handlers. They translate DTOs to domain
//! types and wrap the domain layout guardrails.

use std::collections::{BTreeMap, BTreeSet};

use flexuml_domain::{
    auto_layout, check_layout, isolated_elements, Diagram, Element, LayoutDirection, LayoutIssue,
    LayoutIssueKind, LayoutOptions, Relationship,
};

use crate::dto::{LayoutIssueDto, LayoutOptionsDto, LayoutReportDto, ValidationReportDto};

pub fn layout_report(diagram: &Diagram, options: &LayoutOptions) -> LayoutReportDto {
    LayoutReportDto {
        issues: check_layout(diagram, options)
            .iter()
            .map(LayoutIssueDto::from)
            .collect(),
        isolated: isolated_elements(diagram)
            .into_iter()
            .map(|element| element.id.clone())
            .collect(),
        options: LayoutOptionsDto::from(options),
    }
}

pub fn validation_report(diagram: &Diagram, options: &LayoutOptions) -> ValidationReportDto {
    validation_report_from(diagram, options, &check_layout(diagram, options))
}

/// Same as [`validation_report`] but reuses layout issues the caller already computed.
pub fn validation_report_from(
    diagram: &Diagram,
    options: &LayoutOptions,
    all_issues: &[LayoutIssue],
) -> ValidationReportDto {
    let (semantic_valid, errors) = match diagram.validate() {
        Ok(()) => (true, Vec::new()),
        Err(issues) => (
            false,
            issues.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ),
    };
    let layout_issues = all_issues
        .iter()
        .map(LayoutIssueDto::from)
        .collect::<Vec<_>>();
    let warnings = all_issues
        .iter()
        .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
        .map(LayoutIssueDto::from)
        .collect::<Vec<_>>();
    let isolated = isolated_elements(diagram)
        .into_iter()
        .map(|element| element.id.clone())
        .collect();
    ValidationReportDto {
        semantic_valid,
        errors,
        warnings,
        layout_issues,
        isolated,
        options: LayoutOptionsDto::from(options),
    }
}

pub fn run_auto_layout(
    diagram: &Diagram,
    direction: LayoutDirection,
    options: &LayoutOptions,
) -> (Diagram, LayoutReportDto, bool) {
    let laid_out = auto_layout(diagram, options, direction);
    let changed = laid_out != *diagram;
    let report = layout_report(&laid_out, options);
    (laid_out, report, changed)
}

/// Filters layout issues that involve a specific element or relationship.
/// Isolated-element notices are informational and never block an edit.
pub fn geometry_issues_for(
    diagram: &Diagram,
    element_id: Option<&str>,
    relationship_id: Option<&str>,
    options: &LayoutOptions,
) -> Vec<LayoutIssue> {
    check_layout(diagram, options)
        .into_iter()
        .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
        .filter(|issue| {
            let touches_element = element_id
                .map(|id| issue.elements.iter().any(|entry| entry == id))
                .unwrap_or(false);
            let touches_relationship = relationship_id
                .map(|id| issue.relationships.iter().any(|entry| entry == id))
                .unwrap_or(false);
            touches_element || touches_relationship
        })
        .collect()
}

/// Placement and routing step for the ids touched by a batch.
///
/// Elements without coordinates are already placed by `add_element` at a free
/// position next to the diagram as it stands, and relationships without
/// waypoints keep automatic routing. This returns the blocking layout issues
/// (ignoring isolated-element notices) that involve the touched ids.
pub fn place_and_route(
    issues: &[LayoutIssue],
    element_ids: &BTreeSet<String>,
    relationship_ids: &BTreeSet<String>,
) -> Vec<LayoutIssue> {
    issues
        .iter()
        .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
        .filter(|issue| {
            issue.elements.iter().any(|id| element_ids.contains(id))
                || issue
                    .relationships
                    .iter()
                    .any(|id| relationship_ids.contains(id))
        })
        .cloned()
        .collect()
}

/// Finds a free position that satisfies both node spacing and edge clearance.
/// `find_free_position` only avoids node rectangles, so this helper retries
/// further to the right until the candidate is also clear of unrelated edges.
pub fn find_clear_position(
    diagram: &Diagram,
    template: &Element,
    preferred: (f64, f64),
    options: &LayoutOptions,
) -> Option<(f64, f64)> {
    let mut preferred_x = preferred.0;
    let mut preferred_y = preferred.1;
    for _ in 0..80 {
        let position = flexuml_domain::find_free_position(
            diagram,
            template.width,
            template.height,
            preferred_x,
            preferred_y,
            options,
        );
        if !position.x.is_finite() || !position.y.is_finite() {
            return None;
        }
        let mut candidate = template.clone();
        candidate.x = position.x;
        candidate.y = position.y;
        let mut trial = diagram.clone();
        trial.elements.push(candidate);
        let issues = geometry_issues_for(&trial, Some(&template.id), None, options);
        if issues.is_empty() {
            return Some((position.x, position.y));
        }
        preferred_x = position.x + template.width + options.node_node.max(24.0) + 16.0;
        preferred_y = position.y;
    }
    None
}

pub fn format_geometry_issues(issues: &[LayoutIssue]) -> String {
    let details = issues
        .iter()
        .map(|issue| format!("  - [{}] {}", issue.kind.id(), issue.message))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "the requested position violates the layout guardrails:\n{details}\n\
         Choose different coordinates, omit x/y for automatic placement, or pass override:true."
    )
}

pub fn next_element_id(diagram: &Diagram, kind: &str, explicit: Option<String>) -> String {
    if let Some(id) = explicit {
        return id;
    }
    let base = kind.replace('_', "-");
    let existing: std::collections::BTreeSet<&str> =
        diagram.elements.iter().map(|el| el.id.as_str()).collect();
    for index in 1.. {
        let candidate = format!("{base}-{index}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
    }
    unreachable!()
}

pub fn next_relationship_id(diagram: &Diagram, kind: &str, explicit: Option<String>) -> String {
    if let Some(id) = explicit {
        return id;
    }
    let base = if kind.starts_with("message_") {
        "msg".to_owned()
    } else {
        kind.replace('_', "-")
    };
    let existing: std::collections::BTreeSet<&str> = diagram
        .relationships
        .iter()
        .map(|rel| rel.id.as_str())
        .collect();
    for index in 1.. {
        let candidate = format!("{base}-{index}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
    }
    unreachable!()
}

pub fn next_message_order(diagram: &Diagram) -> u32 {
    diagram
        .relationships
        .iter()
        .filter(|rel| rel.kind.as_str().starts_with("message_"))
        .filter_map(|rel| rel.order)
        .max()
        .unwrap_or(0)
        + 1
}

pub fn element_default_name(kind: &str) -> String {
    flexuml_domain::find_element(kind)
        .map(|spec| spec.default_name.to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| kind.replace('_', " "))
}

/// Fields needed to build a relationship from MCP tool arguments.
pub struct RelationshipFields {
    pub id: String,
    pub kind: String,
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub source_multiplicity: Option<String>,
    pub target_multiplicity: Option<String>,
    pub stereotype: Option<String>,
    pub order: Option<u32>,
    pub waypoints: Vec<(f64, f64)>,
    pub props: BTreeMap<String, String>,
}

pub fn relationship_from_fields(fields: RelationshipFields) -> Relationship {
    let RelationshipFields {
        id,
        kind,
        from,
        to,
        label,
        source_multiplicity,
        target_multiplicity,
        stereotype,
        order,
        waypoints,
        props,
    } = fields;
    let mut relationship = Relationship::new(id, kind.as_str(), from, to);
    relationship.label = non_empty(label);
    relationship.source_multiplicity = non_empty(source_multiplicity);
    relationship.target_multiplicity = non_empty(target_multiplicity);
    relationship.stereotype = non_empty(stereotype);
    relationship.order = order;
    relationship.waypoints = waypoints
        .into_iter()
        .map(|(x, y)| flexuml_domain::Point::new(x, y))
        .collect();
    relationship.props = props;
    relationship
}

/// Fields needed to build an element from MCP tool arguments.
pub struct ElementFields {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub stereotype: Option<String>,
    pub attributes: Vec<String>,
    pub methods: Vec<String>,
    pub color: Option<String>,
    pub parent: Option<String>,
    pub locked: bool,
    pub props: BTreeMap<String, String>,
}

pub fn element_from_fields(fields: ElementFields) -> Element {
    let ElementFields {
        id,
        kind,
        name,
        x,
        y,
        width,
        height,
        stereotype,
        attributes,
        methods,
        color,
        parent,
        locked,
        props,
    } = fields;
    Element {
        id,
        kind: kind.as_str().into(),
        name,
        x,
        y,
        width,
        height,
        stereotype: non_empty(stereotype),
        attributes,
        methods,
        color: non_empty(color),
        parent: non_empty(parent),
        locked,
        props,
    }
}

pub fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flexuml_domain::{DiagramKind, Element};

    #[test]
    fn generates_sequential_ids() {
        let diagram = Diagram::new(DiagramKind::Class, "Demo")
            .with_elements([Element::new("class-1", "class", "A", 0.0, 0.0, 100.0, 60.0)]);
        assert_eq!(next_element_id(&diagram, "class", None), "class-2");
        assert_eq!(
            next_element_id(&diagram, "class", Some("custom".into())),
            "custom"
        );
    }

    #[test]
    fn reports_overlaps_for_element() {
        let diagram = Diagram::new(DiagramKind::Class, "Demo").with_elements([
            Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
            Element::with_catalog_size("b", "class", "B", 10.0, 10.0),
        ]);
        let issues = geometry_issues_for(&diagram, Some("b"), None, &LayoutOptions::default());
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeOverlap));
    }
}
