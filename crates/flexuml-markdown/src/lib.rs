//! Driven adapter: canonical FlexUML Markdown codec.
//!
//! A FlexUML document is a normal Markdown file:
//!
//! ````markdown
//! ---
//! flexuml: 1
//! type: class
//! title: Order system
//! ---
//!
//! # Order system
//!
//! Free-form Markdown description.
//!
//! ```flexuml
//! id: diagram-...
//! elements:
//!   - id: customer
//!     kind: class
//!     ...
//! relationships:
//!   - ...
//! ```
//! ````
//!
//! Frontmatter carries document metadata and the diagram type; the Markdown
//! body carries the human description; the fenced YAML block is the lossless
//! sketch model (elements, relationships and layout). Humans and LLMs can edit
//! any part by hand and FlexUML will load it back bidirectionally.

use std::collections::BTreeMap;
use std::fmt;

use flexuml_application::{AppError, MarkdownCodec};
use flexuml_domain::layout::{DEFAULT_EDGE_EDGE, DEFAULT_NODE_EDGE, DEFAULT_NODE_NODE};
use flexuml_domain::{
    Diagram, DiagramKind, DiagramMeta, Element, ElementKind, LayoutMargins, LineWeight, Point,
    Relationship, RelationshipKind, Side,
};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;
pub const FENCE_LANGUAGE: &str = "flexuml";

/// Errors produced while decoding a Markdown document. Kept separate from
/// `AppError` so the codec can also be used directly (tests, tooling).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownError {
    MissingFrontMatter,
    InvalidFrontMatter(String),
    UnsupportedVersion(u32),
    UnknownDiagramType(String),
    MissingModelBlock,
    UnterminatedModelBlock,
    InvalidModelBlock(String),
}

impl fmt::Display for MarkdownError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MarkdownError::MissingFrontMatter => write!(
                f,
                "missing YAML front matter: the file must start with a `---` line"
            ),
            MarkdownError::InvalidFrontMatter(message) => {
                write!(f, "invalid YAML front matter: {message}")
            }
            MarkdownError::UnsupportedVersion(version) => write!(
                f,
                "unsupported FlexUML format version: {version} (supported: {FORMAT_VERSION})"
            ),
            MarkdownError::UnknownDiagramType(kind) => write!(
                f,
                "unknown diagram type `{kind}` (valid: class, object, component, composite, package, deployment, profile, usecase, activity, state, sequence, communication, interaction-overview, timing, c4-context, c4-container, c4-component, c4-code, dag, dfd, graph, ai-architecture, neural-architecture)"
            ),
            MarkdownError::MissingModelBlock => write!(
                f,
                "missing ```{FENCE_LANGUAGE} code block in the Markdown body"
            ),
            MarkdownError::UnterminatedModelBlock => {
                write!(f, "unterminated ```{FENCE_LANGUAGE} block (missing closing ``` line)")
            }
            MarkdownError::InvalidModelBlock(message) => {
                write!(f, "invalid ```{FENCE_LANGUAGE} block: {message}")
            }
        }
    }
}

impl std::error::Error for MarkdownError {}

impl From<MarkdownError> for AppError {
    fn from(error: MarkdownError) -> Self {
        AppError::Codec(error.to_string())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct FrontMatter {
    flexuml: u32,
    #[serde(rename = "type")]
    kind: String,
    title: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    subtitle: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    project: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    author: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    organization: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    version: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    status: String,
    #[serde(
        default,
        deserialize_with = "de_text",
        skip_serializing_if = "String::is_empty"
    )]
    date: String,
    /// Export decoration switches; written only when turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frame: Option<bool>,
    #[serde(default, rename = "showTitle", skip_serializing_if = "Option::is_none")]
    show_title: Option<bool>,
    #[serde(
        default,
        rename = "titleBlock",
        skip_serializing_if = "Option::is_none"
    )]
    title_block: Option<bool>,
    /// Layout spacing. Written only when the document sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layout: Option<LayoutFront>,
}

/// `layout:` front matter mapping. Missing keys fall back to the defaults.
#[derive(Debug, Serialize, Deserialize)]
struct LayoutFront {
    #[serde(
        default,
        rename = "nodeSpacing",
        skip_serializing_if = "Option::is_none"
    )]
    node_spacing: Option<f64>,
    #[serde(
        default,
        rename = "nodeClearance",
        skip_serializing_if = "Option::is_none"
    )]
    node_clearance: Option<f64>,
    #[serde(
        default,
        rename = "edgeClearance",
        skip_serializing_if = "Option::is_none"
    )]
    edge_clearance: Option<f64>,
}

/// Reads a scalar as text, so `version: 1.0` or `date: 2026-12-17` need no quotes.
fn de_text<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    struct TextVisitor;
    impl Visitor<'_> for TextVisitor {
        type Value = String;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a text or number value")
        }
        fn visit_str<E>(self, value: &str) -> Result<String, E> {
            Ok(value.trim().to_owned())
        }
        fn visit_f64<E>(self, value: f64) -> Result<String, E> {
            Ok(value.to_string())
        }
        fn visit_i64<E>(self, value: i64) -> Result<String, E> {
            Ok(value.to_string())
        }
        fn visit_u64<E>(self, value: u64) -> Result<String, E> {
            Ok(value.to_string())
        }
        fn visit_bool<E>(self, value: bool) -> Result<String, E> {
            Ok(value.to_string())
        }
        fn visit_unit<E>(self) -> Result<String, E> {
            Ok(String::new())
        }
    }
    deserializer.deserialize_any(TextVisitor)
}

#[derive(Debug, Serialize, Deserialize)]
struct ModelBlock {
    #[serde(default = "default_diagram_id")]
    id: String,
    #[serde(default)]
    elements: Vec<ElementBlock>,
    #[serde(default)]
    relationships: Vec<RelationshipBlock>,
    /// Embedded pictures, id to data URI. Last, so elements stay readable.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    images: BTreeMap<String, String>,
}

fn default_diagram_id() -> String {
    "diagram".to_owned()
}

#[derive(Debug, Serialize, Deserialize)]
struct ElementBlock {
    id: String,
    kind: String,
    name: String,
    /// Multi-line note body; absent means "show the name".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    text: String,
    /// Explicit abstract classifier flag.
    #[serde(default, rename = "abstract", skip_serializing_if = "is_false")]
    is_abstract: bool,
    #[serde(deserialize_with = "de_f64_lenient")]
    x: f64,
    #[serde(deserialize_with = "de_f64_lenient")]
    y: f64,
    #[serde(deserialize_with = "de_f64_lenient")]
    width: f64,
    #[serde(deserialize_with = "de_f64_lenient")]
    height: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    stereotype: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    attributes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    methods: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    color: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    parent: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    locked: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    props: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PointBlock {
    #[serde(deserialize_with = "de_f64_lenient")]
    x: f64,
    #[serde(deserialize_with = "de_f64_lenient")]
    y: f64,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Serialize, Deserialize)]
struct RelationshipBlock {
    id: String,
    kind: String,
    from: String,
    to: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    label: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    source_multiplicity: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    target_multiplicity: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    stereotype: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_u32_lenient"
    )]
    order: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    waypoints: Vec<PointBlock>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    color: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    line_weight: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    locked: bool,
    #[serde(
        default,
        alias = "sourceSide",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    source_side: Option<String>,
    #[serde(
        default,
        alias = "targetSide",
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_string_lenient"
    )]
    target_side: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    props: BTreeMap<String, String>,
}

fn de_f64_lenient<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    struct F64Visitor;
    impl Visitor<'_> for F64Visitor {
        type Value = f64;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a number (e.g. 120 or 120.5)")
        }
        fn visit_f64<E>(self, value: f64) -> Result<f64, E> {
            Ok(value)
        }
        fn visit_i64<E>(self, value: i64) -> Result<f64, E> {
            Ok(value as f64)
        }
        fn visit_u64<E>(self, value: u64) -> Result<f64, E> {
            Ok(value as f64)
        }
        fn visit_str<E: de::Error>(self, value: &str) -> Result<f64, E> {
            value
                .trim()
                .parse::<f64>()
                .map_err(|_| E::custom(format!("invalid number `{value}`")))
        }
    }
    deserializer.deserialize_any(F64Visitor)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LenientScalar {
    String(String),
    Int(i64),
    UInt(u64),
    Float(f64),
    Bool(bool),
}

fn de_opt_string_lenient<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<LenientScalar> = Option::deserialize(deserializer)?;
    Ok(value.map(|scalar| match scalar {
        LenientScalar::String(text) => text,
        LenientScalar::Int(number) => number.to_string(),
        LenientScalar::UInt(number) => number.to_string(),
        LenientScalar::Float(number) => {
            if number.fract() == 0.0 {
                format!("{number:.0}")
            } else {
                number.to_string()
            }
        }
        LenientScalar::Bool(flag) => flag.to_string(),
    }))
}

fn de_opt_u32_lenient<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<LenientScalar> = Option::deserialize(deserializer)?;
    match value {
        None => Ok(None),
        Some(LenientScalar::UInt(number)) => u32::try_from(number)
            .map(Some)
            .map_err(|_| de::Error::custom(format!("order out of range: {number}"))),
        Some(LenientScalar::Int(number)) => u32::try_from(number)
            .map(Some)
            .map_err(|_| de::Error::custom(format!("invalid order: {number}"))),
        Some(LenientScalar::String(text)) => text
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| de::Error::custom(format!("invalid order: `{text}`"))),
        Some(_) => Err(de::Error::custom("invalid order")),
    }
}

/// The Markdown codec adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct FlexMarkdownCodec;

impl FlexMarkdownCodec {
    pub fn new() -> Self {
        Self
    }

    /// Encodes a diagram to the canonical Markdown representation.
    pub fn encode_diagram(&self, diagram: &Diagram) -> Result<String, MarkdownError> {
        let front = FrontMatter {
            flexuml: FORMAT_VERSION,
            kind: diagram.kind.id().to_owned(),
            title: diagram.title.clone(),
            subtitle: diagram.meta.subtitle.trim().to_owned(),
            project: diagram.meta.project.trim().to_owned(),
            author: diagram.meta.author.trim().to_owned(),
            organization: diagram.meta.organization.trim().to_owned(),
            version: diagram.meta.version.trim().to_owned(),
            status: diagram.meta.status.trim().to_owned(),
            date: diagram.meta.date.trim().to_owned(),
            frame: (!diagram.meta.frame).then_some(false),
            show_title: (!diagram.meta.show_title).then_some(false),
            title_block: (!diagram.meta.title_block).then_some(false),
            layout: diagram.layout.map(|margins| LayoutFront {
                node_spacing: Some(margins.node_node),
                node_clearance: Some(margins.node_edge),
                edge_clearance: Some(margins.edge_edge),
            }),
        };
        let front_yaml = serde_yaml::to_string(&front)
            .map_err(|error| MarkdownError::InvalidFrontMatter(error.to_string()))?;

        let block = ModelBlock {
            id: if diagram.id.trim().is_empty() {
                default_diagram_id()
            } else {
                diagram.id.clone()
            },
            elements: diagram
                .elements
                .iter()
                .map(|element| ElementBlock {
                    id: element.id.clone(),
                    kind: element.kind.as_str().to_owned(),
                    name: element.name.clone(),
                    text: element.text.clone(),
                    is_abstract: element.is_abstract,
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
                .map(|relationship| RelationshipBlock {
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
                        .map(|point| PointBlock {
                            x: point.x,
                            y: point.y,
                        })
                        .collect(),
                    color: relationship.color.clone(),
                    line_weight: relationship.line_weight.map(|w| w.as_str().to_owned()),
                    locked: relationship.locked,
                    source_side: relationship.source_side.map(|s| s.as_str().to_owned()),
                    target_side: relationship.target_side.map(|s| s.as_str().to_owned()),
                    props: relationship.props.clone(),
                })
                .collect(),
            images: flexuml_domain::images::used(diagram)
                .into_iter()
                .map(|(id, uri)| (id.to_owned(), uri.to_owned()))
                .collect(),
        };
        let block_yaml = serde_yaml::to_string(&block)
            .map_err(|error| MarkdownError::InvalidModelBlock(error.to_string()))?;

        let heading = title_heading(&diagram.title);
        let description = diagram.description.trim();
        let mut output = String::new();
        output.push_str("---\n");
        output.push_str(front_yaml.trim_end());
        output.push('\n');
        output.push_str("---\n\n");
        output.push_str(&heading);
        output.push_str("\n\n");
        if !description.is_empty() {
            output.push_str(description);
            output.push_str("\n\n");
        }
        output.push_str("```");
        output.push_str(FENCE_LANGUAGE);
        output.push('\n');
        output.push_str(block_yaml.trim_end());
        output.push('\n');
        output.push_str("```\n");
        Ok(output)
    }

    /// Decodes a Markdown document into a domain diagram.
    pub fn decode_diagram(&self, markdown: &str) -> Result<Diagram, MarkdownError> {
        let normalized = markdown.replace("\r\n", "\n").replace('\r', "\n");
        let text = normalized.strip_prefix('\u{feff}').unwrap_or(&normalized);

        let (front_text, body) = split_front_matter(text)?;
        let front: FrontMatter = serde_yaml::from_str(front_text)
            .map_err(|error| MarkdownError::InvalidFrontMatter(error.to_string()))?;
        if front.flexuml != FORMAT_VERSION {
            return Err(MarkdownError::UnsupportedVersion(front.flexuml));
        }
        let kind = DiagramKind::from_id(front.kind.trim())
            .ok_or_else(|| MarkdownError::UnknownDiagramType(front.kind.clone()))?;

        let (block_text, description) = extract_model_block(body, &front.title)?;
        let block: ModelBlock = serde_yaml::from_str(&block_text)
            .map_err(|error| MarkdownError::InvalidModelBlock(error.to_string()))?;

        let line_weights = block
            .relationships
            .iter()
            .map(|relationship| {
                relationship
                    .line_weight
                    .as_deref()
                    .map(|text| {
                        LineWeight::parse(text).ok_or_else(|| {
                            MarkdownError::InvalidModelBlock(format!(
                                "unknown line_weight `{text}` on relationship `{}` (use thin, normal or bold)",
                                relationship.id
                            ))
                        })
                    })
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;

        let side_of = |text: &Option<String>, field: &str, id: &str| {
            text.as_deref()
                .map(|text| {
                    Side::parse(text).ok_or_else(|| {
                        MarkdownError::InvalidModelBlock(format!(
                            "unknown {field} `{text}` on relationship `{id}` (use top, right, bottom or left)"
                        ))
                    })
                })
                .transpose()
        };
        let sides = block
            .relationships
            .iter()
            .map(|relationship| {
                Ok((
                    side_of(&relationship.source_side, "source_side", &relationship.id)?,
                    side_of(&relationship.target_side, "target_side", &relationship.id)?,
                ))
            })
            .collect::<Result<Vec<_>, MarkdownError>>()?;

        let diagram = Diagram {
            id: block.id,
            title: front.title,
            kind,
            description,
            meta: DiagramMeta {
                subtitle: front.subtitle,
                project: front.project,
                author: front.author,
                organization: front.organization,
                version: front.version,
                status: front.status,
                date: front.date,
                frame: front.frame.unwrap_or(true),
                show_title: front.show_title.unwrap_or(true),
                title_block: front.title_block.unwrap_or(true),
            },
            layout: front
                .layout
                .map(|layout| {
                    let value = |field: &str, value: Option<f64>, default: f64| {
                        flexuml_domain::check_margin(
                            &format!("layout.{field}"),
                            value.unwrap_or(default),
                        )
                        .map_err(MarkdownError::InvalidFrontMatter)
                    };
                    Ok(LayoutMargins {
                        node_node: value("nodeSpacing", layout.node_spacing, DEFAULT_NODE_NODE)?,
                        node_edge: value(
                            "nodeClearance",
                            layout.node_clearance,
                            DEFAULT_NODE_EDGE,
                        )?,
                        edge_edge: value(
                            "edgeClearance",
                            layout.edge_clearance,
                            DEFAULT_EDGE_EDGE,
                        )?,
                    })
                })
                .transpose()?,
            elements: block
                .elements
                .into_iter()
                .map(|element| Element {
                    id: element.id,
                    kind: ElementKind::new(element.kind),
                    name: element.name,
                    text: element.text,
                    is_abstract: element.is_abstract,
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
            relationships: block
                .relationships
                .into_iter()
                .zip(line_weights.into_iter().zip(sides))
                .map(
                    |(relationship, (line_weight, (source_side, target_side)))| Relationship {
                        id: relationship.id,
                        kind: RelationshipKind::new(relationship.kind),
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
                        color: relationship.color,
                        line_weight,
                        locked: relationship.locked,
                        source_side,
                        target_side,
                        props: relationship.props,
                    },
                )
                .collect(),
            images: block.images.into(),
        };
        Ok(diagram)
    }
}

impl MarkdownCodec for FlexMarkdownCodec {
    fn encode(&self, diagram: &Diagram) -> Result<String, AppError> {
        self.encode_diagram(diagram).map_err(AppError::from)
    }

    fn decode(&self, markdown: &str) -> Result<Diagram, AppError> {
        self.decode_diagram(markdown).map_err(AppError::from)
    }
}

fn split_front_matter(text: &str) -> Result<(&str, &str), MarkdownError> {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
        .ok_or(MarkdownError::MissingFrontMatter)?;

    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if trimmed.trim() == "---" {
            let front = &rest[..offset];
            let body = &rest[offset + line.len()..];
            return Ok((front, body));
        }
        offset += line.len();
    }
    Err(MarkdownError::MissingFrontMatter)
}

/// Returns the YAML inside the first ```flexuml fence and the Markdown
/// description (body text without the first H1 heading and the model block).
/// The title heading the encoder writes below the front matter.
fn title_heading(title: &str) -> String {
    format!("# {}", title.replace(['\r', '\n'], " ").trim())
        .trim_end()
        .to_owned()
}

fn extract_model_block(body: &str, title: &str) -> Result<(String, String), MarkdownError> {
    let lines: Vec<&str> = body.split('\n').collect();
    let mut start: Option<usize> = None;
    let mut end: Option<usize> = None;

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if start.is_none() {
            let is_open = trimmed
                .strip_prefix("```")
                .map(|rest| rest.trim_start().starts_with(FENCE_LANGUAGE))
                .unwrap_or(false);
            if is_open {
                start = Some(index);
            }
        } else if line.trim() == "```" {
            end = Some(index);
            break;
        }
    }

    let (Some(start), Some(end)) = (start, end) else {
        return if start.is_some() {
            Err(MarkdownError::UnterminatedModelBlock)
        } else {
            Err(MarkdownError::MissingModelBlock)
        };
    };

    let block_text = lines[start + 1..end].join("\n");
    let mut remaining: Vec<&str> = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        if index == start || index == end || (index > start && index < end) {
            continue;
        }
        remaining.push(line);
    }

    // Drop the title heading written by the encoder; other `#` lines (such as
    // a description heading) are user content and are kept.
    let heading = title_heading(title);
    if let Some(position) = remaining.iter().position(|line| line.trim_end() == heading) {
        remaining.remove(position);
    }

    let description = remaining.join("\n").trim().to_owned();
    Ok((block_text, description))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_diagram() -> Diagram {
        Diagram::new(DiagramKind::Class, "Order system: \"v1\"")
            .with_id("diagram-test")
            .with_description("Order **domain** diagram.\n\nSecond line.")
            .with_elements([
                Element::new("customer", "class", "Customer", 80.0, 100.0, 230.0, 150.0)
                    .with_locked(true)
                    .with_stereotype("entity")
                    .with_attributes(["+ id: UUID", "+ name: String"])
                    .with_methods(["+ placeOrder(): Order"])
                    .with_color("#6366f1"),
                Element::new("order", "class", "Order", 460.0, 100.0, 240.0, 160.0)
                    .with_attributes(["- total: Money"]),
            ])
            .with_relationships([Relationship::new("r1", "association", "customer", "order")
                .with_label("places")
                .with_source_multiplicity("1")
                .with_target_multiplicity("0..*")
                .with_color("#d97706")
                .with_waypoints([Point::new(360.0, 180.0), Point::new(360.0, 240.0)])])
    }

    #[test]
    fn encode_produces_markdown_document() {
        let markdown = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        assert!(markdown.starts_with("---\nflexuml: 1\ntype: class\ntitle:"));
        assert!(markdown.contains("# Order system"));
        assert!(markdown.contains("```flexuml\n"));
        assert!(markdown.contains("kind: association"));
        assert!(markdown.contains("color: '#d97706'") || markdown.contains("color: \"#d97706\""));
        assert!(markdown.ends_with("```\n"));
    }

    #[test]
    fn roundtrip_is_lossless() {
        let original = sample_diagram();
        let markdown = FlexMarkdownCodec.encode_diagram(&original).unwrap();
        let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        assert_eq!(original, decoded);
        // Encoding twice is stable.
        let again = FlexMarkdownCodec.encode_diagram(&decoded).unwrap();
        assert_eq!(markdown, again);
    }

    #[test]
    fn note_text_and_abstract_flag_roundtrip_and_stay_out_of_plain_files() {
        let plain = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        assert!(!plain.contains("text:") && !plain.contains("abstract:"));
        let body = "First line of the note.\nSecond line: with a colon\n\n  indented third line";
        let diagram = sample_diagram().with_elements([
            Element::new("note-1", "note", "retry-note", 0.0, 0.0, 200.0, 100.0).with_text(body),
            Element::new("base", "class", "Base", 0.0, 200.0, 200.0, 100.0).with_abstract(true),
        ]);
        let markdown = FlexMarkdownCodec.encode_diagram(&diagram).unwrap();
        assert!(markdown.contains("text:"), "{markdown}");
        assert!(markdown.contains("abstract: true"), "{markdown}");
        let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        assert_eq!(decoded.element("note-1").unwrap().text, body);
        assert!(decoded.element("base").unwrap().is_abstract);
        assert_eq!(diagram, decoded);
    }

    #[test]
    fn old_note_files_without_text_still_decode() {
        let markdown = FlexMarkdownCodec
            .encode_diagram(&sample_diagram().with_elements([Element::new(
                "n", "note", "Old note", 0.0, 0.0, 200.0, 100.0,
            )]))
            .unwrap();
        let note = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        let note = note.element("n").unwrap();
        assert_eq!(note.text, "");
        assert_eq!(note.display_text(), "Old note");
    }
    #[test]
    fn line_weight_roundtrips_and_is_written_only_when_set() {
        let plain = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        assert!(!plain.contains("line_weight"));
        let weighted = sample_diagram().with_relationships([Relationship::new(
            "r1",
            "association",
            "customer",
            "order",
        )
        .with_line_weight(LineWeight::Bold)]);
        let markdown = FlexMarkdownCodec.encode_diagram(&weighted).unwrap();
        assert!(markdown.contains("line_weight: bold"));
        let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        assert_eq!(decoded.relationships[0].line_weight, Some(LineWeight::Bold));
        assert_eq!(weighted, decoded);
    }

    #[test]
    fn route_lock_and_sides_roundtrip_and_are_written_only_when_set() {
        let plain = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        let plain_locks = plain.matches("locked: true").count();
        assert!(!plain.contains("source_side") && !plain.contains("target_side"));
        let pinned = sample_diagram().with_relationships([Relationship::new(
            "r1",
            "association",
            "customer",
            "order",
        )
        .with_locked(true)
        .with_sides(Some(Side::Bottom), Some(Side::Top))]);
        let markdown = FlexMarkdownCodec.encode_diagram(&pinned).unwrap();
        assert!(markdown.contains("source_side: bottom"), "{markdown}");
        assert!(markdown.contains("target_side: top"));
        assert_eq!(markdown.matches("locked: true").count(), plain_locks + 1);
        let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        assert!(decoded.relationships[0].locked);
        assert_eq!(decoded.relationships[0].source_side, Some(Side::Bottom));
        assert_eq!(decoded.relationships[0].target_side, Some(Side::Top));
        assert_eq!(pinned, decoded);
        // The camelCase spelling of the JSON API is accepted too.
        let camel = markdown
            .replace("source_side", "sourceSide")
            .replace("target_side", "targetSide");
        assert_eq!(FlexMarkdownCodec.decode_diagram(&camel).unwrap(), pinned);
    }

    #[test]
    fn unknown_side_is_rejected() {
        let markdown = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        let broken = markdown.replace(
            "kind: association",
            "kind: association\n  source_side: middle",
        );
        let error = FlexMarkdownCodec.decode_diagram(&broken).unwrap_err();
        assert!(
            error.to_string().contains("source_side `middle`"),
            "{error}"
        );
    }

    #[test]
    fn unknown_line_weight_is_rejected() {
        let markdown = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        let broken = markdown.replace(
            "kind: association",
            "kind: association\n  line_weight: heavy",
        );
        let error = FlexMarkdownCodec.decode_diagram(&broken).unwrap_err();
        assert!(error.to_string().contains("line_weight `heavy`"), "{error}");
    }

    #[test]
    fn roundtrip_keeps_user_heading_in_description() {
        let original = sample_diagram().with_description("# Overview\n\nDetails here.");
        let markdown = FlexMarkdownCodec.encode_diagram(&original).unwrap();
        let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
        assert_eq!(decoded.description, "# Overview\n\nDetails here.");
        assert_eq!(original, decoded);
    }

    #[test]
    fn metadata_roundtrips_and_defaults_stay_out_of_the_file() {
        let codec = FlexMarkdownCodec::new();
        let plain = codec.encode_diagram(&sample_diagram()).unwrap();
        for key in ["author:", "frame:", "showTitle:", "titleBlock:", "date:"] {
            assert!(!plain.contains(key), "{key} leaked into a default document");
        }
        let mut diagram = sample_diagram();
        diagram.meta = DiagramMeta {
            subtitle: "Release candidate".into(),
            project: "Orders".into(),
            author: "A. Writer".into(),
            organization: "Example Org".into(),
            version: "1.2".into(),
            status: "draft".into(),
            date: "2026-01-31".into(),
            frame: false,
            show_title: false,
            title_block: false,
        };
        let text = codec.encode_diagram(&diagram).unwrap();
        assert!(text.contains("titleBlock: false"));
        assert_eq!(codec.decode_diagram(&text).unwrap().meta, diagram.meta);
        let unquoted = text
            .replace("version: '1.2'", "version: 1.2")
            .replace("date: '2026-01-31'", "date: 2026-01-31");
        assert_eq!(codec.decode_diagram(&unquoted).unwrap().meta, diagram.meta);
    }

    #[test]
    fn layout_margins_roundtrip_and_stay_out_of_default_files() {
        let codec = FlexMarkdownCodec::new();
        let plain = codec.encode_diagram(&sample_diagram()).unwrap();
        assert!(!plain.contains("layout:"));
        let mut diagram = sample_diagram();
        diagram.layout = Some(LayoutMargins {
            node_node: 40.0,
            node_edge: 28.5,
            edge_edge: 32.0,
        });
        let text = codec.encode_diagram(&diagram).unwrap();
        assert!(text.contains("edgeClearance: 32"), "{text}");
        assert_eq!(codec.decode_diagram(&text).unwrap(), diagram);
        let partial = text
            .replace("  nodeSpacing: 40.0\n", "")
            .replace("  nodeSpacing: 40\n", "");
        let decoded = codec.decode_diagram(&partial).unwrap().layout.unwrap();
        assert_eq!(decoded.node_node, DEFAULT_NODE_NODE);
        assert_eq!(decoded.edge_edge, 32.0);
        let bad = text.replace("edgeClearance: 32", "edgeClearance: -1");
        assert!(codec.decode_diagram(&bad).is_err());
        let huge = text.replace("edgeClearance: 32", "edgeClearance: 1000000000");
        let message = codec.decode_diagram(&huge).unwrap_err().to_string();
        assert!(
            message.contains("layout.edgeClearance must be a number between 4 and 200"),
            "{message}"
        );
        let tiny = text.replace("edgeClearance: 32", "edgeClearance: 1");
        assert!(codec.decode_diagram(&tiny).is_err());
    }

    #[test]
    fn every_diagram_kind_roundtrips_frontmatter() {
        for kind in DiagramKind::ALL {
            let diagram = Diagram::new(kind, "Title").with_id("d");
            let markdown = FlexMarkdownCodec.encode_diagram(&diagram).unwrap();
            let decoded = FlexMarkdownCodec.decode_diagram(&markdown).unwrap();
            assert_eq!(decoded.kind, kind);
        }
    }

    #[test]
    fn accepts_hand_edited_yaml_with_integers_and_missing_optional_fields() {
        let markdown = r#"---
flexuml: 1
type: usecase
title: "Online shopping"
---

# Online shopping

Hand-edited version.

```flexuml
id: hand-made
elements:
  - id: customer
    kind: actor
    name: Customer
    x: 40
    y: 120
    width: 90
    height: 120
  - id: buy
    kind: use_case
    name: Buy
    x: 320
    y: 130
    width: 200
    height: 84
relationships:
  - id: r1
    kind: association
    from: customer
    to: buy
    target_multiplicity: 1..*
```
"#;
        let diagram = FlexMarkdownCodec.decode_diagram(markdown).unwrap();
        assert_eq!(diagram.kind, DiagramKind::UseCase);
        assert_eq!(diagram.title, "Online shopping");
        assert_eq!(diagram.description, "Hand-edited version.");
        assert_eq!(diagram.elements.len(), 2);
        assert_eq!(diagram.elements[0].x, 40.0);
        assert_eq!(
            diagram.relationships[0].target_multiplicity.as_deref(),
            Some("1..*")
        );
        assert!(diagram.validate().is_ok());
    }

    #[test]
    fn accepts_crlf_and_bom() {
        let markdown = FlexMarkdownCodec.encode_diagram(&sample_diagram()).unwrap();
        let windows = format!("\u{feff}{}", markdown.replace('\n', "\r\n"));
        let decoded = FlexMarkdownCodec.decode_diagram(&windows).unwrap();
        assert_eq!(decoded, sample_diagram());
    }

    #[test]
    fn reports_helpful_errors() {
        assert_eq!(
            FlexMarkdownCodec
                .decode_diagram("# markdown only")
                .unwrap_err(),
            MarkdownError::MissingFrontMatter
        );
        let missing_block = "---\nflexuml: 1\ntype: class\ntitle: X\n---\n\n# X\n";
        assert_eq!(
            FlexMarkdownCodec.decode_diagram(missing_block).unwrap_err(),
            MarkdownError::MissingModelBlock
        );
        let bad_kind = "---\nflexuml: 1\ntype: gantt\ntitle: X\n---\n\n```flexuml\nid: x\n```\n";
        assert_eq!(
            FlexMarkdownCodec.decode_diagram(bad_kind).unwrap_err(),
            MarkdownError::UnknownDiagramType("gantt".into())
        );
        let version = "---\nflexuml: 9\ntype: class\ntitle: X\n---\n";
        assert_eq!(
            FlexMarkdownCodec.decode_diagram(version).unwrap_err(),
            MarkdownError::UnsupportedVersion(9)
        );
    }
}
