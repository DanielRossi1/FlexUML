//! UML sketch model: diagrams, elements, relationships and their layout.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::catalog::{
    element_allowed, find_element, find_relationship, relationship_allowed, DiagramKind,
    ElementSpec, RelationshipSpec,
};
use crate::images::{self, Images};
use crate::style;
use crate::text::rich;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementKind(String);

impl ElementKind {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn spec(&self) -> Option<&'static ElementSpec> {
        find_element(&self.0)
    }
}

impl From<&str> for ElementKind {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl fmt::Display for ElementKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RelationshipKind(String);

impl RelationshipKind {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn spec(&self) -> Option<&'static RelationshipSpec> {
        find_relationship(&self.0)
    }
}

impl From<&str> for RelationshipKind {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl fmt::Display for RelationshipKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: String,
    pub kind: ElementKind,
    pub name: String,
    /// Multi-line body shown by `note` elements. Empty means "show the name".
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub stereotype: Option<String>,
    /// Explicit abstract classifier flag (italic name). The stereotype
    /// `abstract`, the kind `abstract_class` and the legacy property
    /// `abstract: true` also count (see [`Element::is_abstract`]).
    pub is_abstract: bool,
    /// Attributes / slots / internal activities, one entry per line.
    pub attributes: Vec<String>,
    /// Operations, one entry per line (class-like elements).
    pub methods: Vec<String>,
    /// Optional accent colour (hex string such as `#6366f1`).
    pub color: Option<String>,
    /// Optional containment reference (e.g. a part inside a structured classifier).
    pub parent: Option<String>,
    /// When true the element's geometry is protected from accidental edits and
    /// from automatic layout.
    pub locked: bool,
    /// Extensible adapter/UI properties (e.g. `operator` for a sequence fragment).
    pub props: BTreeMap<String, String>,
}

impl Element {
    pub fn new(
        id: impl Into<String>,
        kind: impl Into<ElementKind>,
        name: impl Into<String>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            name: name.into(),
            text: String::new(),
            x,
            y,
            width,
            height,
            stereotype: None,
            is_abstract: false,
            attributes: Vec::new(),
            methods: Vec::new(),
            color: None,
            parent: None,
            locked: false,
            props: BTreeMap::new(),
        }
    }

    /// Creates an element with the catalogue's default size for its kind.
    pub fn with_catalog_size(
        id: impl Into<String>,
        kind: impl Into<ElementKind>,
        name: impl Into<String>,
        x: f64,
        y: f64,
    ) -> Self {
        let kind = kind.into();
        let (width, height) = kind
            .spec()
            .map(|spec| (spec.width, spec.height))
            .unwrap_or((200.0, 100.0));
        Self::new(id, kind, name, x, y, width, height)
    }

    pub fn with_stereotype(mut self, stereotype: impl Into<String>) -> Self {
        self.stereotype = Some(stereotype.into());
        self
    }

    pub fn with_attributes<I, S>(mut self, attributes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.attributes = attributes.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_methods<I, S>(mut self, methods: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.methods = methods.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn with_parent(mut self, parent: impl Into<String>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    /// Sets the multi-line body of a `note`.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_abstract(mut self, is_abstract: bool) -> Self {
        self.is_abstract = is_abstract;
        self
    }

    /// Text a `note` shows: the body when set, otherwise the name (old files).
    pub fn display_text(&self) -> &str {
        if self.text.trim().is_empty() {
            &self.name
        } else {
            &self.text
        }
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn with_prop(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    /// UML abstract classifier: an `abstract_class`, a stereotype `abstract`
    /// or the property `abstract: true`. Rendered with an italic name.
    pub fn is_abstract(&self) -> bool {
        self.is_abstract
            || self.kind.as_str() == "abstract_class"
            || self.stereotype.as_deref().is_some_and(|s| {
                s.trim()
                    .trim_matches(['«', '»'])
                    .eq_ignore_ascii_case("abstract")
            })
            || self
                .props
                .get("abstract")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
    }

    pub fn matches(&self) -> bool {
        self.kind
            .spec()
            .map(|spec| spec.compartments)
            .unwrap_or(false)
    }
}

/// A side of an element. Relationships may be pinned to leave or enter an
/// element on one side (`Relationship::source_side` / `target_side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// Parses the file and UI spelling (`top`, `right`, `bottom`, `left`, any
    /// case).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "top" => Some(Self::Top),
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            "left" => Some(Self::Left),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Right => "right",
            Self::Bottom => "bottom",
            Self::Left => "left",
        }
    }
}

/// Stroke weight of a relationship line. `Normal` is the historical width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineWeight {
    Thin,
    Normal,
    Bold,
}

impl LineWeight {
    /// Parses the file and UI spelling (`thin`, `normal`, `bold`, any case).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "thin" => Some(Self::Thin),
            "normal" => Some(Self::Normal),
            "bold" => Some(Self::Bold),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Thin => "thin",
            Self::Normal => "normal",
            Self::Bold => "bold",
        }
    }

    /// Stroke width in canvas units. Mirrored by `lineWeightStroke` in shapes.js.
    pub fn stroke_width(self) -> f64 {
        match self {
            Self::Thin => 1.3,
            Self::Normal => 1.6,
            Self::Bold => 2.6,
        }
    }

    /// Multiplier for arrowhead and triangle size. Mirrored in shapes.js.
    pub fn marker_scale(self) -> f64 {
        match self {
            Self::Thin => 0.85,
            Self::Normal => 1.0,
            Self::Bold => 1.2,
        }
    }
}

/// Nearest top-level ancestor of an element (the element itself when it has
/// no parent). `None` when the id is unknown.
fn top_level_ancestor<'a>(diagram: &'a Diagram, id: &str) -> Option<&'a str> {
    let mut current = diagram.element(id)?;
    for _ in 0..diagram.elements.len() {
        match current.parent.as_deref().and_then(|p| diagram.element(p)) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    Some(current.id.as_str())
}

/// Line weight actually drawn: the explicit `line_weight` when set, else
/// `Thin` when both endpoints share the same top-level container (intra
/// package) and `Normal` otherwise. Mirrored by `effectiveLineWeight` in shapes.js.
pub fn effective_line_weight(diagram: &Diagram, rel: &Relationship) -> LineWeight {
    if let Some(weight) = rel.line_weight {
        return weight;
    }
    match (
        top_level_ancestor(diagram, &rel.from),
        top_level_ancestor(diagram, &rel.to),
    ) {
        (Some(a), Some(b)) if a == b => LineWeight::Thin,
        _ => LineWeight::Normal,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Relationship {
    pub id: String,
    pub kind: RelationshipKind,
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub source_multiplicity: Option<String>,
    pub target_multiplicity: Option<String>,
    pub stereotype: Option<String>,
    /// Message order in sequence diagrams (lower values are drawn first).
    pub order: Option<u32>,
    /// Optional intermediate route points chosen by the user. When empty the
    /// renderer derives an automatic orthogonal route.
    pub waypoints: Vec<Point>,
    /// Optional line colour (hex string such as `#6366f1`). When absent the
    /// renderer inherits the colour of the source element.
    pub color: Option<String>,
    /// Explicit stroke weight. `None` means automatic (see
    /// [`effective_line_weight`]).
    pub line_weight: Option<LineWeight>,
    /// When true the route is the user's: moves, settle, re-route and
    /// auto-layout never recompute its waypoints (it still acts as an obstacle
    /// for the other routes). Only an end that moves alone is re-attached.
    pub locked: bool,
    /// Side of the source element the route leaves from. `None` is automatic.
    pub source_side: Option<Side>,
    /// Side of the target element the route arrives at. `None` is automatic.
    pub target_side: Option<Side>,
    pub props: BTreeMap<String, String>,
}

impl Relationship {
    pub fn new(
        id: impl Into<String>,
        kind: impl Into<RelationshipKind>,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            from: from.into(),
            to: to.into(),
            label: None,
            source_multiplicity: None,
            target_multiplicity: None,
            stereotype: None,
            order: None,
            waypoints: Vec::new(),
            color: None,
            line_weight: None,
            locked: false,
            source_side: None,
            target_side: None,
            props: BTreeMap::new(),
        }
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn with_sides(mut self, source: Option<Side>, target: Option<Side>) -> Self {
        self.source_side = source;
        self.target_side = target;
        self
    }

    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn with_line_weight(mut self, weight: LineWeight) -> Self {
        self.line_weight = Some(weight);
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_source_multiplicity(mut self, multiplicity: impl Into<String>) -> Self {
        self.source_multiplicity = Some(multiplicity.into());
        self
    }

    pub fn with_target_multiplicity(mut self, multiplicity: impl Into<String>) -> Self {
        self.target_multiplicity = Some(multiplicity.into());
        self
    }

    pub fn with_stereotype(mut self, stereotype: impl Into<String>) -> Self {
        self.stereotype = Some(stereotype.into());
        self
    }

    pub fn with_order(mut self, order: u32) -> Self {
        self.order = Some(order);
        self
    }

    pub fn with_waypoints<I>(mut self, waypoints: I) -> Self
    where
        I: IntoIterator<Item = Point>,
    {
        self.waypoints = waypoints.into_iter().collect();
        self
    }

    pub fn with_waypoint(mut self, x: f64, y: f64) -> Self {
        self.waypoints.push(Point::new(x, y));
        self
    }

    pub fn with_prop(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub id: String,
    pub title: String,
    pub kind: DiagramKind,
    /// Free-form Markdown description stored in the body of the `.md` file.
    pub description: String,
    /// Document metadata and export decoration switches (front matter).
    pub meta: DiagramMeta,
    /// Layout spacing stored in the document. `None` means the defaults.
    pub layout: Option<LayoutMargins>,
    pub elements: Vec<Element>,
    pub relationships: Vec<Relationship>,
    /// Embedded pictures, id to data URI. An element names one with the
    /// `image` prop.
    pub images: Images,
}

/// Layout spacing carried by the document, in world units, so every tool
/// (GUI, CLI, MCP, CI) lays out and checks the same diagram the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutMargins {
    /// Minimum distance between nodes (`nodeSpacing`).
    pub node_node: f64,
    /// Minimum distance between a route and an unrelated node (`nodeClearance`).
    pub node_edge: f64,
    /// Minimum distance between routes (`edgeClearance`).
    pub edge_edge: f64,
}

/// Metadata stored in the front matter and used by the SVG/PNG export to
/// draw the UML frame, the centred title and the title block. Empty strings
/// mean "not set"; the three switches default to `true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramMeta {
    pub subtitle: String,
    pub project: String,
    pub author: String,
    pub organization: String,
    pub version: String,
    pub status: String,
    /// Free text, normally `YYYY-MM-DD`.
    pub date: String,
    /// Draw the UML 2.5 frame with its name tag (`frame`).
    pub frame: bool,
    /// Draw the centred title above the diagram (`showTitle`).
    pub show_title: bool,
    /// Draw the title block at the bottom right (`titleBlock`).
    pub title_block: bool,
}

impl Default for DiagramMeta {
    fn default() -> Self {
        Self {
            subtitle: String::new(),
            project: String::new(),
            author: String::new(),
            organization: String::new(),
            version: String::new(),
            status: String::new(),
            date: String::new(),
            frame: true,
            show_title: true,
            title_block: true,
        }
    }
}

impl Diagram {
    pub fn new(kind: DiagramKind, title: impl Into<String>) -> Self {
        Self {
            id: "diagram".to_owned(),
            title: title.into(),
            kind,
            description: String::new(),
            meta: DiagramMeta::default(),
            layout: None,
            elements: Vec::new(),
            relationships: Vec::new(),
            images: Images::default(),
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn with_elements<I>(mut self, elements: I) -> Self
    where
        I: IntoIterator<Item = Element>,
    {
        self.elements = elements.into_iter().collect();
        self
    }

    pub fn with_relationships<I>(mut self, relationships: I) -> Self
    where
        I: IntoIterator<Item = Relationship>,
    {
        self.relationships = relationships.into_iter().collect();
        self
    }

    pub fn push_element(&mut self, element: Element) {
        self.elements.push(element);
    }

    pub fn push_relationship(&mut self, relationship: Relationship) {
        self.relationships.push(relationship);
    }

    pub fn element(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|element| element.id == id)
    }

    pub fn element_mut(&mut self, id: &str) -> Option<&mut Element> {
        self.elements.iter_mut().find(|element| element.id == id)
    }

    pub fn relationship(&self, id: &str) -> Option<&Relationship> {
        self.relationships
            .iter()
            .find(|relationship| relationship.id == id)
    }

    /// Sequence diagrams order messages explicitly; other diagrams keep insertion order.
    pub fn sorted_messages(&self) -> Vec<&Relationship> {
        let mut messages: Vec<&Relationship> = self.relationships.iter().collect();
        messages.sort_by(|a, b| {
            let order_a = a.order.unwrap_or(u32::MAX);
            let order_b = b.order.unwrap_or(u32::MAX);
            order_a.cmp(&order_b).then_with(|| a.id.cmp(&b.id))
        });
        messages
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for ValidationIssue {}

/// Largest absolute coordinate (or size) a diagram may use. Beyond this the
/// layout arithmetic loses precision and overflows to infinity.
const COORDINATE_LIMIT: f64 = 1e7;

/// Finite and within `COORDINATE_LIMIT` in absolute value.
fn coordinate(value: f64) -> bool {
    value.is_finite() && value.abs() <= COORDINATE_LIMIT
}

impl Diagram {
    /// Validates UML semantics and sketch geometry. Returns every issue found
    /// so that hand-edited Markdown can be fixed in one pass.
    pub fn validate(&self) -> Result<(), Vec<ValidationIssue>> {
        let mut issues = Vec::new();

        if self.title.trim().is_empty() {
            issues.push(ValidationIssue::new("title", "title cannot be empty"));
        }
        if self.id.trim().is_empty() {
            issues.push(ValidationIssue::new("id", "identifier cannot be empty"));
        }

        let mut element_ids: BTreeSet<&str> = BTreeSet::new();
        for (index, element) in self.elements.iter().enumerate() {
            let path = format!("elements[{index}] ({})", element.id);
            if element.id.trim().is_empty() {
                issues.push(ValidationIssue::new(&path, "missing id"));
            } else if !element_ids.insert(element.id.as_str()) {
                issues.push(ValidationIssue::new(&path, "duplicate id"));
            }

            match element.kind.spec() {
                None => issues.push(ValidationIssue::new(
                    &path,
                    format!("unknown element kind `{}`", element.kind),
                )),
                Some(spec) => {
                    if !element_allowed(self.kind, element.kind.as_str()) {
                        issues.push(ValidationIssue::new(
                            &path,
                            format!(
                                "`{}` is not valid in a diagram of kind `{}`",
                                element.kind,
                                self.kind.id()
                            ),
                        ));
                    }
                    if element.name.trim().is_empty() && !spec.default_name.is_empty() {
                        issues.push(ValidationIssue::new(&path, "missing name"));
                    }
                }
            }

            if !coordinate(element.x) || !coordinate(element.y) {
                issues.push(ValidationIssue::new(
                    &path,
                    "invalid coordinates (must be finite and within ±1e7)",
                ));
            }
            if !coordinate(element.width) || element.width < 8.0 || element.width > 20000.0 {
                issues.push(ValidationIssue::new(
                    &path,
                    "invalid width (minimum 8, maximum 20000)",
                ));
            }
            if !coordinate(element.height) || element.height < 8.0 || element.height > 20000.0 {
                issues.push(ValidationIssue::new(
                    &path,
                    "invalid height (minimum 8, maximum 20000)",
                ));
            }

            if let Some(parent) = &element.parent {
                if parent == &element.id {
                    issues.push(ValidationIssue::new(
                        &path,
                        "an element cannot be its own child",
                    ));
                } else if !self
                    .elements
                    .iter()
                    .any(|candidate| &candidate.id == parent)
                {
                    issues.push(ValidationIssue::new(
                        &path,
                        format!("container element `{parent}` does not exist"),
                    ));
                } else {
                    // Walk the containment chain to reject parent cycles.
                    let mut cursor = parent.as_str();
                    let mut steps = 0usize;
                    while steps < self.elements.len() + 1 {
                        steps += 1;
                        let Some(container) = self.elements.iter().find(|c| c.id == cursor) else {
                            break;
                        };
                        let Some(next) = container.parent.as_deref() else {
                            break;
                        };
                        if next == element.id.as_str() {
                            issues.push(ValidationIssue::new(
                                &path,
                                format!("containment cycle through `{parent}`"),
                            ));
                            break;
                        }
                        cursor = next;
                    }
                }
            }
        }

        let mut relationship_ids: BTreeSet<&str> = BTreeSet::new();
        for (index, relationship) in self.relationships.iter().enumerate() {
            let path = format!("relationships[{index}] ({})", relationship.id);
            if relationship.id.trim().is_empty() {
                issues.push(ValidationIssue::new(&path, "missing id"));
            } else if !relationship_ids.insert(relationship.id.as_str()) {
                issues.push(ValidationIssue::new(&path, "duplicate id"));
            }

            match relationship.kind.spec() {
                None => issues.push(ValidationIssue::new(
                    &path,
                    format!("unknown relationship kind `{}`", relationship.kind),
                )),
                Some(spec) => {
                    if !relationship_allowed(self.kind, relationship.kind.as_str()) {
                        issues.push(ValidationIssue::new(
                            &path,
                            format!(
                                "`{}` is not valid in a diagram of kind `{}`",
                                relationship.kind,
                                self.kind.id()
                            ),
                        ));
                    }
                    if relationship.from == relationship.to && !spec.allow_self {
                        issues.push(ValidationIssue::new(
                            &path,
                            format!(
                                "`{}` cannot connect an element to itself",
                                relationship.kind
                            ),
                        ));
                    }
                }
            }

            if !element_ids.contains(relationship.from.as_str()) {
                issues.push(ValidationIssue::new(
                    &path,
                    format!("source element `{}` does not exist", relationship.from),
                ));
            }
            if !element_ids.contains(relationship.to.as_str()) {
                issues.push(ValidationIssue::new(
                    &path,
                    format!("target element `{}` does not exist", relationship.to),
                ));
            }
            for (point_index, point) in relationship.waypoints.iter().enumerate() {
                if !coordinate(point.x) || !coordinate(point.y) {
                    issues.push(ValidationIssue::new(
                        &path,
                        format!(
                            "waypoint {point_index} has invalid coordinates (must be finite and within ±1e7)"
                        ),
                    ));
                }
            }
        }

        if self.kind == DiagramKind::Dag {
            // Kahn's algorithm: DAG diagrams must not contain dependency cycles.
            let mut indegree: BTreeMap<&str, usize> =
                element_ids.iter().copied().map(|id| (id, 0usize)).collect();
            let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for rel in &self.relationships {
                if rel.from == rel.to {
                    issues.push(ValidationIssue::new(
                        format!("relationships ({})", rel.id),
                        "DAG dependencies cannot be self-referential",
                    ));
                    continue;
                }
                indegree.entry(rel.to.as_str()).and_modify(|d| *d += 1);
                adjacency
                    .entry(rel.from.as_str())
                    .or_default()
                    .push(rel.to.as_str());
            }
            let mut ready: Vec<&str> = indegree
                .iter()
                .filter(|(_, degree)| **degree == 0)
                .map(|(id, _)| *id)
                .collect();
            let mut visited = 0usize;
            while let Some(id) = ready.pop() {
                visited += 1;
                if let Some(targets) = adjacency.get(id) {
                    for target in targets {
                        if let Some(degree) = indegree.get_mut(target) {
                            if *degree > 0 {
                                *degree -= 1;
                                if *degree == 0 {
                                    ready.push(target);
                                }
                            }
                        }
                    }
                }
            }
            // Dangling relationships are skipped above (they have no indegree
            // entry), so this count only reflects the cycle itself.
            if visited < element_ids.len() {
                issues.push(ValidationIssue::new(
                    "diagram",
                    "a DAG diagram cannot contain dependency cycles",
                ));
            }
        }

        for (id, message) in images::store_errors(&self.images) {
            issues.push(ValidationIssue::new(format!("images.{id}"), message));
        }

        if issues.is_empty() {
            Ok(())
        } else {
            Err(issues)
        }
    }

    /// Design advice that never makes a diagram invalid. Only AI architecture
    /// diagrams have rules, limited to what is nearly always a mistake:
    ///
    /// * a delegation whose source or target is not an agent,
    /// * an agent whose internals are modelled (it has children or invokes,
    ///   retrieves or delegates) but that reaches no model, directly or through
    ///   services and guardrails. A black-box agent is not reported.
    pub fn warnings(&self) -> Vec<ValidationIssue> {
        let mut warnings = self.style_warnings();
        for (index, el) in self.elements.iter().enumerate() {
            let path = format!("elements[{index}] ({})", el.id);
            for problem in images::element_problems(self, el)
                .into_iter()
                .chain(crate::neural::element_problems(el))
            {
                warnings.push(ValidationIssue::new(&path, problem));
            }
        }
        if self.kind == DiagramKind::NeuralArchitecture {
            self.add_warnings(&mut warnings);
        }
        if self.kind != DiagramKind::AiArchitecture {
            return warnings;
        }
        let kind_of = |id: &str| self.element(id).map(|e| e.kind.as_str());
        for (index, rel) in self.relationships.iter().enumerate() {
            if rel.kind.as_str() != "ai_delegates" {
                continue;
            }
            let not_agent = [&rel.from, &rel.to]
                .into_iter()
                .any(|end| kind_of(end).is_some_and(|kind| kind != "ai_agent"));
            if not_agent {
                warnings.push(ValidationIssue::new(
                    format!("relationships[{index}] ({})", rel.id),
                    "delegation connects two agents. Use `ai_invokes` for models and tools",
                ));
            }
        }
        for (index, agent) in self.elements.iter().enumerate() {
            if agent.kind.as_str() != "ai_agent" {
                continue;
            }
            let has_internals = self
                .elements
                .iter()
                .any(|e| e.parent.as_deref() == Some(agent.id.as_str()))
                || self.relationships.iter().any(|rel| {
                    rel.from == agent.id
                        && matches!(
                            rel.kind.as_str(),
                            "ai_invokes" | "ai_retrieves" | "ai_delegates"
                        )
                });
            if has_internals && !self.agent_reaches_model(&agent.id) {
                warnings.push(ValidationIssue::new(
                    format!("elements[{index}] ({})", agent.id),
                    format!("agent `{}` has no model: it invokes none", agent.name),
                ));
            }
        }
        warnings
    }

    /// Style keys that are ignored when drawing.
    fn style_warnings(&self) -> Vec<ValidationIssue> {
        let elements = self.elements.iter().enumerate().flat_map(|(index, el)| {
            style::element_problems(el).into_iter().map(move |problem| {
                ValidationIssue::new(format!("elements[{index}] ({})", el.id), problem)
            })
        });
        let relationships = self
            .relationships
            .iter()
            .enumerate()
            .flat_map(|(index, rel)| {
                style::relationship_problems(rel)
                    .into_iter()
                    .map(move |problem| {
                        ValidationIssue::new(
                            format!("relationships[{index}] ({})", rel.id),
                            problem,
                        )
                    })
            });
        elements.chain(relationships).collect()
    }

    /// Additions whose inputs have shapes that cannot be summed.
    fn add_warnings(&self, warnings: &mut Vec<ValidationIssue>) {
        for (index, op) in self.elements.iter().enumerate() {
            if op.kind.as_str() != "nn_op" {
                continue;
            }
            let adds = match op.props.get("op").map_or("", |value| value.trim()) {
                "add" => true,
                "" => op.name.trim().is_empty(),
                _ => false,
            };
            if !adds {
                continue;
            }
            let inputs: Vec<(&str, Vec<u64>)> = self
                .relationships
                .iter()
                .filter(|rel| rel.to == op.id && matches!(rel.kind.as_str(), "nn_flow" | "nn_skip"))
                .filter_map(|rel| self.element(&rel.from))
                .filter_map(|source| {
                    let text = source.props.get("dims")?.trim();
                    Some((text, numeric_dims(text)?))
                })
                .collect();
            let mismatch = inputs.iter().enumerate().find_map(|(i, a)| {
                inputs[i + 1..]
                    .iter()
                    .find(|b| !broadcastable(&a.1, &b.1))
                    .map(|b| (a.0, b.0))
            });
            if let Some((a, b)) = mismatch {
                warnings.push(ValidationIssue::new(
                    format!("elements[{index}] ({})", op.id),
                    format!("cannot add inputs of dims `{a}` and `{b}`"),
                ));
            }
        }
    }

    /// True when a model is inside the agent (or an enclosing agent) or can be
    /// reached from them by calls that only pass through services and
    /// guardrails.
    fn agent_reaches_model(&self, agent: &str) -> bool {
        let mut pending = vec![agent];
        let mut ancestor = self.element(agent);
        for _ in 0..self.elements.len() {
            ancestor = ancestor
                .and_then(|e| e.parent.as_deref())
                .and_then(|id| self.element(id));
            match ancestor {
                Some(e) if e.kind.as_str() == "ai_agent" => pending.push(&e.id),
                Some(_) => {}
                None => break,
            }
        }
        let mut seen: BTreeSet<&str> = pending.iter().copied().collect();
        while let Some(id) = pending.pop() {
            let children = self
                .elements
                .iter()
                .filter(|e| e.parent.as_deref() == Some(id))
                .map(|e| e.id.as_str());
            let called = self
                .relationships
                .iter()
                .filter(|rel| {
                    rel.from == id && matches!(rel.kind.as_str(), "ai_invokes" | "data_flow")
                })
                .map(|rel| rel.to.as_str());
            for next in children.chain(called) {
                match self.element(next).map(|e| e.kind.as_str()) {
                    Some("ai_model") => return true,
                    Some("component" | "ai_guardrail") if seen.insert(next) => pending.push(next),
                    _ => {}
                }
            }
        }
        false
    }
}

/// The sizes of `dims` when all are whole numbers.
fn numeric_dims(dims: &str) -> Option<Vec<u64>> {
    rich::plain(dims)
        .split(['×', 'x', '*', ','])
        .map(|part| part.trim().parse().ok())
        .collect()
}

/// Shapes aligned from the last dimension are equal or 1.
fn broadcastable(a: &[u64], b: &[u64]) -> bool {
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .all(|(x, y)| x == y || *x == 1 || *y == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_a_simple_class_diagram() {
        let diagram = Diagram::new(DiagramKind::Class, "Orders")
            .with_elements([
                Element::with_catalog_size("a", "class", "Customer", 10.0, 10.0),
                Element::with_catalog_size("b", "class", "Order", 300.0, 10.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")
                .with_source_multiplicity("1")
                .with_target_multiplicity("0..*")]);
        assert!(diagram.validate().is_ok());
    }

    #[test]
    fn rejects_coordinates_beyond_the_limit() {
        let far = Diagram::new(DiagramKind::Class, "Far")
            .with_elements([Element::with_catalog_size("a", "class", "A", 1e8, 0.0)]);
        let issues = far.validate().unwrap_err();
        assert!(issues.iter().any(|issue| issue.message.contains("1e7")));

        let limit = Diagram::new(DiagramKind::Class, "Limit")
            .with_elements([Element::with_catalog_size("a", "class", "A", 1e7, -1e7)]);
        assert!(limit.validate().is_ok());

        let mut waypoint = Diagram::new(DiagramKind::Class, "Way")
            .with_elements([
                Element::with_catalog_size("a", "class", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "class", "B", 300.0, 0.0),
            ])
            .with_relationships([Relationship::new("r1", "association", "a", "b")]);
        waypoint.relationships[0].waypoints = vec![Point::new(1e300, 0.0)];
        assert!(waypoint.validate().is_err());
    }

    #[test]
    fn rejects_unknown_relationship_endpoints() {
        let diagram = Diagram::new(DiagramKind::Class, "Broken")
            .with_elements([Element::with_catalog_size("a", "class", "A", 0.0, 0.0)])
            .with_relationships([Relationship::new("r1", "association", "a", "missing")]);
        let issues = diagram.validate().unwrap_err();
        assert!(issues
            .iter()
            .any(|issue| issue.message.contains("does not exist")));
    }

    #[test]
    fn rejects_elements_from_other_diagram_kinds() {
        let diagram = Diagram::new(DiagramKind::UseCase, "U")
            .with_elements([Element::with_catalog_size("a", "class", "A", 0.0, 0.0)]);
        let issues = diagram.validate().unwrap_err();
        assert!(issues
            .iter()
            .any(|issue| issue.message.contains("is not valid")));
    }

    #[test]
    fn reports_cycle_alongside_dangling_edge() {
        let diagram = Diagram::new(DiagramKind::Dag, "Build")
            .with_elements([
                Element::with_catalog_size("a", "graph_node", "A", 0.0, 0.0),
                Element::with_catalog_size("b", "graph_node", "B", 100.0, 0.0),
            ])
            .with_relationships([
                Relationship::new("r1", "dag_dependency", "a", "b"),
                Relationship::new("r2", "dag_dependency", "b", "a"),
                Relationship::new("r3", "dag_dependency", "a", "missing"),
            ]);
        let issues = diagram.validate().unwrap_err();
        assert!(issues
            .iter()
            .any(|issue| issue.message.contains("does not exist")));
        assert!(issues.iter().any(|issue| issue.message.contains("cycles")));
    }

    #[test]
    fn rejects_self_generalization() {
        let diagram = Diagram::new(DiagramKind::Class, "C")
            .with_elements([Element::with_catalog_size("a", "class", "A", 0.0, 0.0)])
            .with_relationships([Relationship::new("r", "generalization", "a", "a")]);
        assert!(diagram.validate().is_err());
    }

    #[test]
    fn allows_self_message_and_sorts_by_order() {
        let diagram = Diagram::new(DiagramKind::Sequence, "S")
            .with_elements([Element::with_catalog_size("l", "lifeline", "A", 0.0, 0.0)])
            .with_relationships([
                Relationship::new("r2", "message_sync", "l", "l").with_order(2),
                Relationship::new("r1", "message_reply", "l", "l").with_order(1),
            ]);
        assert!(diagram.validate().is_ok());
        let ids: Vec<&str> = diagram
            .sorted_messages()
            .into_iter()
            .map(|message| message.id.as_str())
            .collect();
        assert_eq!(ids, vec!["r1", "r2"]);
    }

    #[test]
    fn every_diagram_kind_has_valid_catalog_entries() {
        for kind in DiagramKind::ALL {
            let spec = kind.spec();
            assert_eq!(spec.kind, kind);
            assert!(!spec.elements.is_empty(), "{kind:?} has no elements");
            assert!(
                !spec.relationships.is_empty(),
                "{kind:?} has no relationships"
            );
            for element in spec.elements {
                assert!(find_element(element).is_some(), "unknown element {element}");
            }
            for relationship in spec.relationships {
                assert!(
                    find_relationship(relationship).is_some(),
                    "unknown relationship {relationship}"
                );
            }
            assert!(spec.relationships.contains(&spec.default_relationship));
        }
    }

    fn ai(elements: &[(&str, &str)], rels: &[(&str, &str, &str)]) -> Diagram {
        Diagram::new(DiagramKind::AiArchitecture, "AI")
            .with_elements(
                elements
                    .iter()
                    .map(|(id, kind)| Element::with_catalog_size(*id, *kind, *id, 0.0, 0.0)),
            )
            .with_relationships(
                rels.iter().enumerate().map(|(i, (kind, from, to))| {
                    Relationship::new(format!("r{i}"), *kind, *from, *to)
                }),
            )
    }

    #[test]
    fn warns_about_an_agent_that_uses_tools_but_no_model() {
        let d = ai(
            &[("a", "ai_agent"), ("t", "ai_tool")],
            &[("ai_invokes", "a", "t")],
        );
        assert!(d.validate().is_ok(), "warnings never invalidate");
        let warnings = d.warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].message.contains("no model"));
    }

    #[test]
    fn a_model_behind_a_service_or_in_an_enclosing_agent_satisfies_an_agent() {
        let through = ai(
            &[("a", "ai_agent"), ("g", "component"), ("m", "ai_model")],
            &[("ai_invokes", "a", "g"), ("ai_invokes", "g", "m")],
        );
        assert!(through.warnings().is_empty());
        let mut nested = ai(
            &[
                ("outer", "ai_agent"),
                ("inner", "ai_agent"),
                ("m", "ai_model"),
                ("t", "ai_tool"),
            ],
            &[("ai_invokes", "outer", "m"), ("ai_invokes", "inner", "t")],
        );
        nested.element_mut("inner").unwrap().parent = Some("outer".to_owned());
        assert!(nested.warnings().is_empty());
        // A black-box agent is left alone.
        assert!(ai(&[("a", "ai_agent")], &[]).warnings().is_empty());
    }

    #[test]
    fn warns_about_delegation_to_something_that_is_not_an_agent() {
        let bad = ai(
            &[("a", "ai_agent"), ("m", "ai_model"), ("t", "ai_tool")],
            &[("ai_invokes", "a", "m"), ("ai_delegates", "a", "t")],
        );
        assert_eq!(bad.warnings().len(), 1);
        let good = ai(
            &[("a", "ai_agent"), ("b", "ai_agent"), ("m", "ai_model")],
            &[("ai_invokes", "a", "m"), ("ai_delegates", "a", "b")],
        );
        assert!(good.warnings().is_empty());
    }

    #[test]
    fn effective_line_weight_is_thin_inside_one_container_only() {
        let d = Diagram::new(DiagramKind::Component, "t").with_elements([
            Element::new("a", "package", "A", 0.0, 0.0, 300.0, 200.0),
            Element::new("a1", "component", "A1", 10.0, 10.0, 80.0, 40.0).with_parent("a"),
            Element::new("a2", "component", "A2", 10.0, 60.0, 80.0, 40.0).with_parent("a1"),
            Element::new("b", "package", "B", 400.0, 0.0, 300.0, 200.0),
            Element::new("b1", "component", "B1", 410.0, 10.0, 80.0, 40.0).with_parent("b"),
            Element::new("top", "component", "Top", 800.0, 0.0, 80.0, 40.0),
        ]);
        let inside = Relationship::new("r1", "dependency", "a1", "a2");
        let across = Relationship::new("r2", "dependency", "a1", "b1");
        let to_root = Relationship::new("r3", "dependency", "a", "a2");
        let loose = Relationship::new("r4", "dependency", "top", "a1");
        assert_eq!(effective_line_weight(&d, &inside), LineWeight::Thin);
        assert_eq!(effective_line_weight(&d, &across), LineWeight::Normal);
        assert_eq!(effective_line_weight(&d, &to_root), LineWeight::Thin);
        assert_eq!(effective_line_weight(&d, &loose), LineWeight::Normal);
        let explicit = inside.clone().with_line_weight(LineWeight::Bold);
        assert_eq!(effective_line_weight(&d, &explicit), LineWeight::Bold);
        assert_eq!(LineWeight::parse(" Thin "), Some(LineWeight::Thin));
        assert_eq!(LineWeight::parse("heavy"), None);
    }
}
