//! Read-only inspection tools: `render_diagram`, `preview_batch` and
//! `diff_document`. None of them commits to the editor or the document cache.

use base64::Engine as _;
use flexuml_export::CompositeExporter;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::mcp::pictures;

use super::reply::{validation_summary, validation_value};
use super::{check_semantics, parse_diagram, plan_batch, ApplyBatchRequest, FlexUmlServer};
use crate::dto::DiagramDto;
use crate::mcp::diff::diff_diagrams;

/// Largest SVG returned inline, in bytes.
const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;
/// Largest PNG returned inline, in bytes.
const MAX_PNG_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_SCALE: f64 = 1.0;
const MIN_SCALE: f64 = 0.25;
const MAX_SCALE: f64 = 4.0;
const DEFAULT_MAX_DIMENSION: u32 = 2048;
const MIN_MAX_DIMENSION: u32 = 128;
const MAX_MAX_DIMENSION: u32 = 4096;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequest {
    #[schemars(description = "png (default, returned as an image) or svg (returned as text)")]
    pub format: Option<String>,
    #[schemars(
        description = "PNG scale factor, 0.25 to 4 (default 1). Reduced automatically so the image fits maxDimension"
    )]
    pub scale: Option<f64>,
    #[schemars(description = "Largest PNG width or height in pixels, 128 to 4096 (default 2048)")]
    pub max_dimension: Option<u32>,
    #[schemars(description = "Optional full diagram object; defaults to the live document")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub diagram: Option<Value>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the UML frame with its name tag (default: follows the diagram, normally true)"
    )]
    pub frame: Option<bool>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the centred title above the diagram (default: follows the diagram, normally true)"
    )]
    pub show_title: Option<bool>,
    #[schemars(
        description = "SVG/PNG/PDF only: false hides the title block at the bottom right (default: follows the diagram, normally true)"
    )]
    pub title_block: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiffRequest {
    #[schemars(
        description = "History snapshot id (see availableSnapshots in the result); defaults to the last saved version on disk"
    )]
    pub snapshot_id: Option<u64>,
}

/// Width and height of the root `<svg>` element.
fn svg_size(svg: &str) -> Option<(f64, f64)> {
    let root = &svg[svg.find("<svg")?..];
    let root = &root[..root.find('>')?];
    let attribute = |name: &str| -> Option<f64> {
        let start = root.find(&format!(" {name}=\""))? + name.len() + 3;
        let value = &root[start..];
        value[..value.find('"')?].parse().ok()
    };
    Some((attribute("width")?, attribute("height")?))
}

fn error_result(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

impl FlexUmlServer {
    pub(super) async fn render_diagram_impl(&self, request: RenderRequest) -> CallToolResult {
        match self.render_blocks(request).await {
            Ok(blocks) => CallToolResult::success(blocks),
            Err(message) => error_result(message),
        }
    }

    async fn render_blocks(&self, request: RenderRequest) -> Result<Vec<ContentBlock>, String> {
        let png = match request
            .format
            .as_deref()
            .map(|format| format.trim().to_ascii_lowercase())
            .as_deref()
        {
            None | Some("png") => true,
            Some("svg") => false,
            Some(other) => return Err(format!("unknown render format `{other}`; use png or svg")),
        };
        let provided = parse_diagram(&request.diagram)?;
        let document = self.manager.load_document(provided).await?;
        let diagram = document.domain()?;
        check_semantics(&diagram)?;
        let options = self.manager.app_settings().export_options(
            document.path.as_deref(),
            flexuml_export::DecorSwitches {
                frame: request.frame,
                title: request.show_title,
                title_block: request.title_block,
            },
        );
        let svg = CompositeExporter::new().export_svg_with(&diagram, &options);
        if !png {
            if svg.len() > MAX_SVG_BYTES {
                return Err(format!(
                    "the SVG is {} bytes, over the {MAX_SVG_BYTES} byte limit; use export_diagram with a path to save it to a file",
                    svg.len()
                ));
            }
            let meta =
                json!({"format": "svg", "mimeType": "image/svg+xml", "byteLength": svg.len()});
            return Ok(vec![
                ContentBlock::text(pictures::shorten(&svg).into_owned()),
                ContentBlock::text(meta.to_string()),
            ]);
        }

        let (width, height) =
            svg_size(&svg).ok_or_else(|| "cannot determine the diagram size".to_owned())?;
        let requested = request
            .scale
            .filter(|scale| scale.is_finite())
            .unwrap_or(DEFAULT_SCALE)
            .clamp(MIN_SCALE, MAX_SCALE);
        let limit = f64::from(
            request
                .max_dimension
                .unwrap_or(DEFAULT_MAX_DIMENSION)
                .clamp(MIN_MAX_DIMENSION, MAX_MAX_DIMENSION),
        );
        let scale = requested
            .min(limit / width.max(1.0))
            .min(limit / height.max(1.0));
        let bytes = tokio::task::spawn_blocking(move || {
            CompositeExporter::new().export_png_with(&diagram, scale as f32, &options)
        })
        .await
        .map_err(|error| format!("render task failed: {error}"))??;
        if bytes.len() > MAX_PNG_BYTES {
            return Err(format!(
                "the PNG is {} bytes, over the {MAX_PNG_BYTES} byte limit; lower scale or maxDimension",
                bytes.len()
            ));
        }
        let meta = json!({
            "format": "png",
            "mimeType": "image/png",
            "scale": scale,
            "width": (width * scale).ceil(),
            "height": (height * scale).ceil(),
            "byteLength": bytes.len(),
        });
        Ok(vec![
            ContentBlock::image(
                base64::engine::general_purpose::STANDARD.encode(&bytes),
                "image/png",
            ),
            ContentBlock::text(meta.to_string()),
        ])
    }

    /// Dry run of `apply_batch`: same operations on a copy, nothing committed.
    pub(super) async fn preview_batch_impl(
        &self,
        request: ApplyBatchRequest,
    ) -> Result<Value, String> {
        let request_include = request.include_document.unwrap_or(false);
        let provided = parse_diagram(&request.diagram)?;
        let document = self.manager.load_document(provided).await?;
        let base = document.domain()?;
        let operations = request.operations;
        let batch_override = request.r#override.unwrap_or(false);
        let plan = super::blocking(move || plan_batch(base, operations, batch_override)).await??;
        // The commit path rejects documents the service finds invalid.
        self.manager
            .service()
            .validate(&plan.diagram)
            .map_err(|error| format!("batch would be rejected: {error}"))?;
        let (mut fields, report) = plan.result_parts();
        fields.insert(
            "validation".to_owned(),
            if request_include {
                validation_value(&report)
            } else {
                validation_summary(&report)
            },
        );
        fields.insert("ok".to_owned(), Value::Bool(true));
        fields.insert("preview".to_owned(), Value::Bool(true));
        fields.insert("committed".to_owned(), Value::Bool(false));
        fields.insert(
            "changes".to_owned(),
            diff_diagrams(&document.diagram, &DiagramDto::from(&plan.diagram)),
        );
        Ok(Value::Object(fields))
    }

    /// Changes of the open document against a baseline.
    pub(super) async fn diff_document_impl(&self, request: DiffRequest) -> Result<Value, String> {
        let document = self.manager.load_document(None).await?;
        let (baseline, description) = if let Some(id) = request.snapshot_id {
            let snapshot = self.manager.history_snapshot(id).ok_or_else(|| {
                format!(
                    "unknown snapshot id {id}. See availableSnapshots in a diff_document result"
                )
            })?;
            (
                snapshot.document.diagram,
                json!({"type": "snapshot", "id": id, "label": snapshot.label}),
            )
        } else {
            let path = document.path.clone().ok_or_else(|| {
                "the document has no saved file to compare with: save it first or pass snapshotId"
                    .to_owned()
            })?;
            let opened = self
                .manager
                .service()
                .open(&path)
                .map_err(|error| error.to_string())?;
            (
                DiagramDto::from(&opened.diagram),
                json!({"type": "disk", "path": path}),
            )
        };
        let mut value = diff_diagrams(&baseline, &document.diagram);
        if let Some(object) = value.as_object_mut() {
            object.insert("baseline".to_owned(), description);
            object.insert(
                "availableSnapshots".to_owned(),
                Value::Array(self.manager.history_entries()),
            );
        }
        Ok(value)
    }
}
