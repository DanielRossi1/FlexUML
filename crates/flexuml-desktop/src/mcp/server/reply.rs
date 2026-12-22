//! Tool-result shaping. Mutating tools answer with a compact summary by
//! default; `includeDocument: true` adds the full document (and the full
//! validation report). Every mutating result reports `synced`.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::dto::ValidationReportDto;
use crate::mcp::{LiveDocument, SyncOutcome};

use super::{document_json, validation_report, LayoutOptions};

/// Most errors and warnings listed in a compact validation summary.
pub(super) const MAX_LISTED: usize = 10;

fn counts_by_kind(report: &ValidationReportDto) -> BTreeMap<&'static str, usize> {
    let mut by_kind = BTreeMap::new();
    for issue in &report.layout_issues {
        *by_kind.entry(issue.kind).or_insert(0) += 1;
    }
    by_kind
}

/// Number of layout issues other than isolated elements.
fn warning_count(report: &ValidationReportDto) -> usize {
    report
        .layout_issues
        .iter()
        .filter(|issue| issue.kind != "isolated_element")
        .count()
}

/// Full validation report. Layout issues are listed once, in `layoutIssues`
/// (the former duplicate `warnings` list is gone); `counts` aggregates them.
pub(super) fn validation_value(report: &ValidationReportDto) -> Value {
    let mut value = serde_json::to_value(report).unwrap_or(Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.remove("warnings");
        object.insert(
            "counts".to_owned(),
            json!({
                "errors": report.errors.len(),
                "warnings": warning_count(report),
                "isolated": report.isolated.len(),
                "byKind": counts_by_kind(report),
            }),
        );
    }
    value
}

/// Compact validation summary: counts plus the first [`MAX_LISTED`] errors and
/// warnings (crossings after the more serious issues).
pub(super) fn validation_summary(report: &ValidationReportDto) -> Value {
    let mut warnings: Vec<_> = report
        .layout_issues
        .iter()
        .filter(|issue| issue.kind != "isolated_element")
        .collect();
    warnings.sort_by_key(|issue| issue.kind == "edge_crossing");
    let total = warnings.len();
    let listed: Vec<&&_> = warnings.iter().take(MAX_LISTED).collect();
    let mut summary = json!({
        "semanticValid": report.semantic_valid,
        "errorCount": report.errors.len(),
        "warningCount": total,
        "isolatedCount": report.isolated.len(),
        "byKind": counts_by_kind(report),
        "errors": report.errors.iter().take(MAX_LISTED).collect::<Vec<_>>(),
        "issues": listed,
        "truncated": total > MAX_LISTED || report.errors.len() > MAX_LISTED,
    });
    if !report.design_warnings.is_empty() {
        summary["designWarnings"] = json!(report
            .design_warnings
            .iter()
            .take(MAX_LISTED)
            .collect::<Vec<_>>());
    }
    summary
}

/// Counts of elements and relationships in the document.
pub(super) fn document_counts(document: &LiveDocument) -> Value {
    json!({
        "elements": document.diagram.elements.len(),
        "relationships": document.diagram.relationships.len(),
    })
}

/// Builds a mutating tool's result from the committed `document`.
pub(super) fn reply(
    document: &LiveDocument,
    report: &ValidationReportDto,
    sync: &SyncOutcome,
    include_document: bool,
    extra: Map<String, Value>,
) -> Value {
    let mut value = if include_document {
        let mut value = document_json(document);
        if let Some(object) = value.as_object_mut() {
            object.insert("validation".to_owned(), validation_value(report));
        }
        value
    } else {
        json!({
            "path": document.path,
            "counts": document_counts(document),
            "validation": validation_summary(report),
            "documentIncluded": false,
        })
    };
    if let Some(object) = value.as_object_mut() {
        object.insert("ok".to_owned(), Value::Bool(true));
        object.extend(sync.fields());
        object.extend(extra);
    }
    value
}

/// [`reply`] with a validation report computed from the document.
pub(super) fn reply_validated(
    document: &LiveDocument,
    sync: &SyncOutcome,
    include_document: Option<bool>,
    extra: Map<String, Value>,
) -> Result<Value, String> {
    let report = validation_report(&document.domain()?, &LayoutOptions::default());
    Ok(reply(
        document,
        &report,
        sync,
        include_document.unwrap_or(false),
        extra,
    ))
}

/// Whether committing changed the diagram.
pub(super) fn diagram_changed(before: &LiveDocument, after: &LiveDocument) -> bool {
    serde_json::to_value(&before.diagram).ok() != serde_json::to_value(&after.diagram).ok()
}

/// Result of `get_document`: the full document, or only counts and the
/// validation summary when `summary` is set.
pub(super) fn document_view(document: &LiveDocument, summary: bool) -> Result<Value, String> {
    let report = validation_report(&document.domain()?, &LayoutOptions::default());
    if summary {
        return Ok(json!({
            "path": document.path,
            "title": document.diagram.title,
            "kind": document.diagram.kind,
            "counts": document_counts(document),
            "validation": validation_summary(&report),
            "documentIncluded": false,
        }));
    }
    let mut value = document_json(document);
    if let Some(object) = value.as_object_mut() {
        object.insert("validation".to_owned(), validation_value(&report));
    }
    Ok(value)
}
