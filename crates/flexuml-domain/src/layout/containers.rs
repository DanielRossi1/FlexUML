//! Fit of containers around their content.
//!
//! The content of a container is the union of its children (nested containers
//! included), the routes of the relationships whose both ends are inside it
//! and the label boxes of those relationships. A container fits when the
//! content stays inside its inner area (box minus padding and the title
//! band); it is loose when it is much larger than the content needs.

use std::collections::BTreeMap;

use super::structural::header_of;
use super::*;

/// Space kept between a container's children and its border (and below its
/// title band): wide enough for a route lane next to a child, which keeps the
/// node-edge margin from the child and the edge-edge margin from the border.
pub(super) fn container_pad(options: &LayoutOptions) -> f64 {
    options
        .node_node
        .max(24.0)
        .max(options.node_edge + options.edge_edge + 1.0)
}

/// Padding the placement leaves inside container `el` whose children are
/// `kids`: a composite state that only holds concurrent regions needs no
/// corridor (the regions' own padding provides it) and states keep to the plain
/// node margin. The fit rounds give back what routes inside need beyond it.
pub(super) fn placement_pad(el: &Element, kids: &[&Element], options: &LayoutOptions) -> f64 {
    let only_regions = !kids.is_empty() && kids.iter().all(|k| k.kind.as_str() == "state_region");
    if only_regions {
        12.0
    } else if el.kind.as_str() == "composite_state" {
        options.node_node.max(24.0)
    } else {
        container_pad(options)
    }
}

/// Slack (beyond twice the padding) above which a container is loose.
const LOOSE_SLACK: f64 = 40.0;

pub(super) struct ContainerFit {
    pub id: String,
    /// Union of children, internal routes and internal labels.
    pub content: Rect,
    /// Area the content must stay inside.
    pub inner: Rect,
    /// Union of children, internal routes and labels with the padding the
    /// placement leaves around the children (used by `fit_container`).
    pub placed: Rect,
    /// Smallest box (width, height) that holds the content with its padding.
    pub required: (f64, f64),
    /// Same as `required` but counting the children only (no routes or labels):
    /// the size the container would have if its content were packed tightly.
    /// Routes that wander to the border make `required` as large as the box,
    /// so slack is measured against this one.
    pub tight: (f64, f64),
    pub width: f64,
    pub height: f64,
}

impl ContainerFit {
    /// Content outside the inner area (children, routes or labels too close
    /// to the border or inside the title band).
    pub fn too_small(&self) -> bool {
        self.content.x < self.inner.x - 0.5
            || self.content.y < self.inner.y - 0.5
            || self.content.right() > self.inner.right() + 0.5
            || self.content.bottom() > self.inner.bottom() + 0.5
    }

    /// Loose test shared by `check_layout` and the placement fit loop.
    /// `required` already contains the
    /// padding, so only the slack is added here (the padding used to be
    /// counted twice, which hid containers far larger than their content).
    pub fn too_loose_for_check(&self) -> bool {
        self.width > self.required.0 + LOOSE_SLACK || self.height > self.required.1 + LOOSE_SLACK
    }
}

fn union(a: Option<Rect>, b: Rect) -> Option<Rect> {
    Some(match a {
        None => b,
        Some(a) => {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Rect {
                x,
                y,
                w: a.right().max(b.right()) - x,
                h: a.bottom().max(b.bottom()) - y,
            }
        }
    })
}

/// Fit of every unlocked container that has at least one child.
pub(super) fn container_fits(diagram: &Diagram, options: &LayoutOptions) -> Vec<ContainerFit> {
    use crate::catalog::DiagramKind;
    if matches!(diagram.kind, DiagramKind::Sequence | DiagramKind::Timing) {
        return Vec::new();
    }
    let mut kids: BTreeMap<&str, Vec<&Element>> = BTreeMap::new();
    for el in &diagram.elements {
        if el.kind.as_str() == "port" || !(finite(el.x) && finite(el.y)) {
            continue;
        }
        if let Some(parent) = el.parent.as_deref() {
            if diagram.element(parent).is_some() {
                kids.entry(parent).or_default().push(el);
            }
        }
    }
    if kids.is_empty() {
        return Vec::new();
    }
    let anchors = relationship_label_anchors(diagram);
    // Routes and labels keep the edge-edge margin from the border and from
    // the title band. Children are accepted down to the plain padding (so
    // drawings laid out before the lane padding existed still fit). The
    // placement itself leaves `container_pad`.
    let lane = options.edge_edge;
    let grow = (options.node_node.max(24.0) - lane).max(0.0);
    let mut fits = Vec::new();
    for container in &diagram.elements {
        let Some(children) = kids.get(container.id.as_str()) else {
            continue;
        };
        if container.locked || !(finite(container.width) && finite(container.height)) {
            continue;
        }
        let pad = placement_pad(container, children, options);
        let placed_grow = (pad - lane).max(0.0);
        let mut content: Option<Rect> = None;
        let mut placed: Option<Rect> = None;
        for child in children {
            // Old drawings put the children right under the title band.
            let body = Rect::of(child);
            let accepted = Rect {
                x: body.x - grow,
                y: body.y,
                w: body.w + 2.0 * grow,
                h: body.h + grow,
            };
            content = union(content, accepted);
            let body = Rect::of(child);
            placed = union(
                placed,
                Rect {
                    x: body.x - placed_grow,
                    y: body.y - pad,
                    w: body.w + 2.0 * placed_grow,
                    h: body.h + pad + placed_grow,
                },
            );
        }
        let children_box = placed;
        for rel in &diagram.relationships {
            if !is_ancestor_element(diagram, &container.id, &rel.from)
                || !is_ancestor_element(diagram, &container.id, &rel.to)
            {
                continue;
            }
            for point in relationship_points(diagram, rel) {
                let spot = Rect {
                    x: point.x,
                    y: point.y,
                    w: 0.0,
                    h: 0.0,
                };
                content = union(content, spot);
                placed = union(placed, spot);
            }
            if let Some(anchor) = anchors.get(&rel.id) {
                let text = relationship_label(rel);
                if !text.trim().is_empty() {
                    let label = label_box(&text, *anchor);
                    content = union(content, label);
                    placed = union(placed, label);
                }
            }
        }
        let Some(content) = content else { continue };
        let placed = placed.unwrap_or(content);
        let header = header_of(container);
        let (min_w, min_h) = container
            .kind
            .spec()
            .map(|s| (s.width, s.height))
            .unwrap_or((0.0, 0.0));
        let title_w = required_width(container, MIN_AUTO_WIDTH);
        let tight_box = children_box.unwrap_or(content);
        fits.push(ContainerFit {
            id: container.id.clone(),
            content,
            placed,
            inner: Rect {
                x: container.x + lane,
                y: container.y + header,
                w: container.width - 2.0 * lane,
                h: container.height - header - lane,
            },
            required: (
                (placed.w + 2.0 * lane).max(min_w).max(title_w),
                (placed.h + header + lane).max(min_h),
            ),
            tight: (
                (tight_box.w + 2.0 * lane).max(min_w).max(title_w),
                (tight_box.h + header + lane).max(min_h),
            ),
            width: container.width,
            height: container.height,
        });
    }
    fits
}
