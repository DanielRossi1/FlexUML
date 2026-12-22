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
        design_warnings: diagram.warnings().iter().map(ToString::to_string).collect(),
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
///
/// Only issues the edit introduces count: an issue of the same kind on the
/// same ids that already existed in `before` (a legacy document) is skipped.
pub fn geometry_issues_for(
    before: &Diagram,
    diagram: &Diagram,
    element_id: Option<&str>,
    relationship_id: Option<&str>,
    options: &LayoutOptions,
) -> Vec<LayoutIssue> {
    let existing = issue_keys(&check_layout(before, options));
    check_layout(diagram, options)
        .into_iter()
        .filter(|issue| !existing.contains(&issue_key(issue)))
        .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
        .filter(|issue| issue.kind.is_blocking(options))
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

/// Identity of an issue across two versions of a diagram: kind and ids.
pub fn issue_key(issue: &LayoutIssue) -> String {
    format!(
        "{}|{:?}|{:?}",
        issue.kind.id(),
        issue.elements,
        issue.relationships
    )
}

pub fn issue_keys(issues: &[LayoutIssue]) -> BTreeSet<String> {
    issues.iter().map(issue_key).collect()
}

/// Returns the blocking layout issues (ignoring isolated-element notices) that
/// involve the ids touched by a batch. Placement and routing run first in the
/// domain, so only what remains after them is reported.
pub fn place_and_route(
    issues: &[LayoutIssue],
    element_ids: &BTreeSet<String>,
    relationship_ids: &BTreeSet<String>,
    options: &LayoutOptions,
) -> Vec<LayoutIssue> {
    issues
        .iter()
        .filter(|issue| issue.kind != LayoutIssueKind::IsolatedElement)
        .filter(|issue| issue.kind.is_blocking(options))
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

/// `base-N` with N one above the highest number already used with that base.
/// Taking the maximum instead of the first gap keeps the gaps left by removed
/// elements from being refilled (the highest number itself is freed again).
fn next_numbered_id<'a>(base: &str, ids: impl Iterator<Item = &'a str>) -> String {
    let prefix = format!("{base}-");
    let highest = ids
        .filter_map(|id| id.strip_prefix(prefix.as_str())?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", highest + 1)
}

pub fn next_element_id(diagram: &Diagram, kind: &str, explicit: Option<String>) -> String {
    if let Some(id) = explicit {
        return id;
    }
    let base = kind.replace('_', "-");
    next_numbered_id(&base, diagram.elements.iter().map(|el| el.id.as_str()))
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
    next_numbered_id(
        &base,
        diagram.relationships.iter().map(|rel| rel.id.as_str()),
    )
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
    // Pictures and operators are drawn without a name.
    if matches!(kind, "image" | "nn_op") {
        return String::new();
    }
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
    pub color: Option<String>,
    pub line_weight: Option<flexuml_domain::LineWeight>,
    pub locked: bool,
    pub source_side: Option<flexuml_domain::Side>,
    pub target_side: Option<flexuml_domain::Side>,
    pub props: BTreeMap<String, String>,
}

/// Validates a port side argument: empty means automatic.
pub fn checked_side(
    field: &str,
    side: Option<String>,
) -> Result<Option<flexuml_domain::Side>, String> {
    match side.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) => flexuml_domain::Side::parse(text).map(Some).ok_or_else(|| {
            format!("invalid {field} `{text}`: use top, right, bottom or left (empty string means automatic)")
        }),
    }
}

/// Validates a line weight argument: empty means automatic.
pub fn checked_line_weight(
    weight: Option<String>,
) -> Result<Option<flexuml_domain::LineWeight>, String> {
    match weight.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) => flexuml_domain::LineWeight::parse(text)
            .map(Some)
            .ok_or_else(|| format!("invalid lineWeight `{text}`: use thin, normal or bold (empty string means automatic)")),
    }
}

/// Validates a colour argument: empty clears it, anything else must be a hex
/// colour (`#rgb`, `#rrggbb`, with optional alpha).
pub fn checked_color(color: Option<String>) -> Result<Option<String>, String> {
    match color.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(text) => flexuml_domain::normalize_color(text).map(Some).ok_or_else(|| {
            format!("invalid color `{text}`: use a hex color such as #4f46e5 (empty string clears it)")
        }),
    }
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
        color,
        line_weight,
        locked,
        source_side,
        target_side,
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
    relationship.color = non_empty(color);
    relationship.line_weight = line_weight;
    relationship.locked = locked;
    relationship.source_side = source_side;
    relationship.target_side = target_side;
    relationship.props = props;
    relationship
}

/// Fields needed to build an element from MCP tool arguments.
pub struct ElementFields {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub stereotype: Option<String>,
    pub is_abstract: bool,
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
        text,
        x,
        y,
        width,
        height,
        stereotype,
        is_abstract,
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
        text: text.trim_end().to_owned(),
        x,
        y,
        width,
        height,
        stereotype: non_empty(stereotype),
        is_abstract,
        attributes,
        methods,
        color: non_empty(color),
        parent: non_empty(parent),
        locked,
        props,
    }
}

/// Moves the legacy `props` spelling of the abstract flag (`isAbstract`,
/// `abstract`) out of `props`. Returns the flag when one was present.
pub fn take_legacy_abstract(props: &mut BTreeMap<String, String>) -> Option<bool> {
    let mut found = None;
    for key in ["isAbstract", "abstract"] {
        if let Some(value) = props.remove(key) {
            found = Some(value.trim().eq_ignore_ascii_case("true"));
        }
    }
    found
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
    fn ids_continue_after_the_highest_number_instead_of_filling_gaps() {
        let diagram = Diagram::new(DiagramKind::Class, "Demo").with_elements([
            Element::new("class-1", "class", "A", 0.0, 0.0, 100.0, 60.0),
            Element::new("class-4", "class", "B", 0.0, 0.0, 100.0, 60.0),
            Element::new("class-x", "class", "C", 0.0, 0.0, 100.0, 60.0),
        ]);
        assert_eq!(next_element_id(&diagram, "class", None), "class-5");
        assert_eq!(next_element_id(&diagram, "interface", None), "interface-1");
    }

    #[test]
    fn legacy_abstract_props_are_moved_out_of_props() {
        let mut props = BTreeMap::from([
            ("isAbstract".to_owned(), "true".to_owned()),
            ("owner".to_owned(), "core".to_owned()),
        ]);
        assert_eq!(take_legacy_abstract(&mut props), Some(true));
        assert_eq!(props.len(), 1);
        assert_eq!(take_legacy_abstract(&mut props), None);
    }

    #[test]
    fn reports_overlaps_for_element() {
        let diagram = Diagram::new(DiagramKind::Class, "Demo").with_elements([
            Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
            Element::with_catalog_size("b", "class", "B", 10.0, 10.0),
        ]);
        let options = LayoutOptions::default();
        let before = Diagram::new(DiagramKind::Class, "Demo");
        let issues = geometry_issues_for(&before, &diagram, Some("b"), None, &options);
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::NodeOverlap));
        // The same overlap already present before the edit is not the edit's.
        assert!(geometry_issues_for(&diagram, &diagram, Some("b"), None, &options).is_empty());
    }
}
