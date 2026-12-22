//! Tauri commands for the interactive layout services. The GUI keeps no layout
//! code of its own: routing, free placement, label anchors and layout checks
//! all run in `flexuml-domain`; these commands only translate payloads.

use std::collections::BTreeMap;

use flexuml_domain::{
    check_layout, find_element, find_free_position, fit_container, node_spacing_issues,
    reattach_locked_routes, relationship_label_anchors, reroute_after_move, reroute_attached,
    route_relationship, Diagram, LayoutOptions, Point,
};
use serde::Serialize;

use crate::dto::{DiagramDto, LayoutOptionsDto, PointDto};

/// Layout issue as shown in the warnings panel.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueDto {
    pub kind: &'static str,
    pub message: String,
    pub elements: Vec<String>,
    pub relationships: Vec<String>,
    pub blocking: bool,
}

/// Semantic (model) error, with the objects it points at.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelErrorDto {
    pub message: String,
    pub elements: Vec<String>,
    pub relationships: Vec<String>,
    pub missing_link: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisDto {
    pub issues: Vec<IssueDto>,
    pub errors: Vec<ModelErrorDto>,
    /// Anchor of every relationship label as chosen by the domain.
    pub label_anchors: BTreeMap<String, PointDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettledMoveDto {
    pub diagram: DiagramDto,
    /// Node spacing problems that involve the moved elements.
    pub conflicts: Vec<IssueDto>,
}

/// Explicit options when given, the document margins otherwise.
fn options_of(
    options: Option<LayoutOptionsDto>,
    diagram: &flexuml_domain::Diagram,
) -> LayoutOptions {
    options
        .map(|value| LayoutOptions::from(&value))
        .unwrap_or_else(|| LayoutOptions::for_diagram(diagram))
}

fn point_dto(point: Point) -> PointDto {
    PointDto {
        x: point.x,
        y: point.y,
    }
}

fn issue_dto(issue: &flexuml_domain::LayoutIssue, options: &LayoutOptions) -> IssueDto {
    IssueDto {
        kind: issue.kind.id(),
        message: issue.message.clone(),
        elements: issue.elements.clone(),
        relationships: issue.relationships.clone(),
        blocking: issue.kind.is_blocking(options),
    }
}

/// Id between the parentheses of a validation path such as `elements[2] (a)`.
fn path_id(path: &str, prefix: &str) -> Vec<String> {
    if !path.starts_with(prefix) {
        return Vec::new();
    }
    path.rsplit_once('(')
        .and_then(|(_, tail)| tail.strip_suffix(')'))
        .map(|id| vec![id.to_owned()])
        .unwrap_or_default()
}

fn model_errors(diagram: &Diagram) -> Vec<ModelErrorDto> {
    let Err(issues) = diagram.validate() else {
        return Vec::new();
    };
    issues
        .iter()
        .map(|issue| ModelErrorDto {
            message: issue.to_string(),
            elements: path_id(&issue.path, "elements["),
            relationships: path_id(&issue.path, "relationships["),
            missing_link: issue.message.contains("does not exist"),
        })
        .collect()
}

/// Layout issues, model errors and label anchors of a diagram in one call.
#[tauri::command(async)]
pub fn analyze_layout(
    diagram: DiagramDto,
    options: Option<LayoutOptionsDto>,
) -> Result<AnalysisDto, String> {
    let diagram = diagram.into_domain()?;
    let options = options_of(options, &diagram);
    let advice = diagram.warnings().into_iter().map(|warning| IssueDto {
        kind: "design",
        elements: path_id(&warning.path, "elements["),
        relationships: path_id(&warning.path, "relationships["),
        message: warning.message,
        blocking: false,
    });
    Ok(AnalysisDto {
        issues: check_layout(&diagram, &options)
            .iter()
            .map(|issue| issue_dto(issue, &options))
            .chain(advice)
            .collect(),
        errors: model_errors(&diagram),
        label_anchors: relationship_label_anchors(&diagram)
            .into_iter()
            .map(|(id, point)| (id, point_dto(point)))
            .collect(),
    })
}

/// Called when a move or resize ends: reports node spacing conflicts of the
/// moved elements and, with `reroute`, re-routes the arrows attached to them.
#[tauri::command(async)]
pub fn settle_move(
    diagram: DiagramDto,
    ids: Vec<String>,
    reroute: bool,
    previous: Option<DiagramDto>,
    options: Option<LayoutOptionsDto>,
) -> Result<SettledMoveDto, String> {
    let mut diagram = diagram.into_domain()?;
    let options = options_of(options, &diagram);
    // Locked routes are never re-routed. They follow their elements instead.
    let previous = previous.map(DiagramDto::into_domain).transpose()?;
    if let Some(previous) = &previous {
        reattach_locked_routes(previous, &mut diagram);
    }
    if reroute {
        match &previous {
            Some(previous) => reroute_after_move(previous, &mut diagram, &ids, &options),
            None => reroute_attached(&mut diagram, &ids, &options),
        }
    }
    let conflicts = node_spacing_issues(&diagram, &options)
        .iter()
        .filter(|issue| issue.elements.iter().any(|id| ids.contains(id)))
        .map(|issue| issue_dto(issue, &options))
        .collect();
    Ok(SettledMoveDto {
        diagram: DiagramDto::from(&diagram),
        conflicts,
    })
}

/// The diagram with container `id` resized to its content (children stay in
/// place), or `None` when it is locked, missing or has no children.
#[tauri::command(async)]
pub fn fit_container_command(
    diagram: DiagramDto,
    id: String,
    options: Option<LayoutOptionsDto>,
) -> Result<Option<DiagramDto>, String> {
    let diagram = diagram.into_domain()?;
    let options = options_of(options, &diagram);
    Ok(fit_container(&diagram, &id, &options).map(|fitted| DiagramDto::from(&fitted)))
}

/// Waypoints of one relationship routed around the other elements, optionally
/// bent through `hint`. `None` when no route exists (the caller keeps its own).
#[tauri::command(async)]
pub fn route_relationship_command(
    diagram: DiagramDto,
    relationship_id: String,
    hint: Option<PointDto>,
    options: Option<LayoutOptionsDto>,
) -> Result<Option<Vec<PointDto>>, String> {
    let diagram = diagram.into_domain()?;
    let options = options_of(options, &diagram);
    let hint = hint.map(|point| Point::new(point.x, point.y));
    Ok(
        route_relationship(&diagram, &relationship_id, hint, &options)
            .map(|points| points.into_iter().map(point_dto).collect()),
    )
}

/// Free top-left position near the preferred one for a new element of `kind`.
/// Background layers and ports are exempt from spacing and keep the position.
#[tauri::command(async)]
pub fn find_free_position_command(
    diagram: DiagramDto,
    kind: String,
    width: f64,
    height: f64,
    x: f64,
    y: f64,
    options: Option<LayoutOptionsDto>,
) -> Result<PointDto, String> {
    let exempt = kind == "port" || find_element(&kind).is_some_and(|spec| spec.back_layer);
    if exempt {
        return Ok(PointDto { x, y });
    }
    let diagram = diagram.into_domain()?;
    Ok(point_dto(find_free_position(
        &diagram,
        width,
        height,
        x,
        y,
        &options_of(options, &diagram),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_id_reads_the_id_of_the_matching_collection() {
        assert_eq!(
            path_id("relationships[2] (link)", "relationships["),
            vec!["link"]
        );
        assert!(path_id("elements[0] (a)", "relationships[").is_empty());
        assert!(path_id("title", "elements[").is_empty());
    }
}
