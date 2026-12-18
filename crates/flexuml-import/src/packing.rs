//! Gives children of containers (composite states, subgraphs, boundaries)
//! coordinates relative to their container, so that the domain layout can
//! translate each container together with its content. Children are stacked
//! in source order and every container is sized to fit its children.

use std::collections::BTreeMap;

use flexuml_domain::{
    auto_layout, Diagram, DiagramKind, Element, LayoutDirection, LayoutOptions, Relationship,
};

const PADDING: f64 = 24.0;
const HEADER: f64 = 40.0;
const GAP: f64 = 20.0;

pub(crate) fn pack_containers(diagram: &mut Diagram, direction: LayoutDirection) {
    let index: BTreeMap<String, usize> = diagram
        .elements
        .iter()
        .enumerate()
        .map(|(position, element)| (element.id.clone(), position))
        .collect();
    let mut children: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (position, element) in diagram.elements.iter().enumerate() {
        if let Some(parent) = element.parent.as_deref() {
            if index.contains_key(parent) {
                children
                    .entry(parent.to_owned())
                    .or_default()
                    .push(position);
            }
        }
    }
    // Deepest containers first so that nested sizes are known when their
    // parents are packed.
    let mut containers: Vec<String> = children.keys().cloned().collect();
    containers.sort_by_key(|id| std::cmp::Reverse(depth(diagram, id)));
    for container in containers {
        let Some(&parent_position) = index.get(&container) else {
            continue;
        };
        let child_positions = children.get(&container).cloned().unwrap_or_default();
        let placed = arrange(diagram, &container, &child_positions, direction);
        let mut width: f64 = 0.0;
        let mut bottom: f64 = HEADER;
        for (position, x, y, w) in placed {
            let child: &mut Element = &mut diagram.elements[position];
            child.x = x;
            child.y = y;
            child.width = w;
            width = width.max(x + w - PADDING);
            bottom = bottom.max(y + child.height);
        }
        let parent = &mut diagram.elements[parent_position];
        parent.width = (width + 2.0 * PADDING)
            .max(parent.width.min(220.0))
            .max(160.0);
        parent.height = (bottom + PADDING).max(parent.height).max(120.0);
    }
}

/// Positions of a container's direct children as `(index, x, y, width)`,
/// relative to the container. Children linked to each other are arranged with
/// the domain auto-layout on a stand-in diagram (nested containers appear as
/// fixed-size boxes); unlinked children are stacked in source order.
fn arrange(
    diagram: &Diagram,
    container: &str,
    children: &[usize],
    direction: LayoutDirection,
) -> Vec<(usize, f64, f64, f64)> {
    let mut links: Vec<(String, String)> = Vec::new();
    for rel in &diagram.relationships {
        let (Some(from), Some(to)) = (
            direct_child(diagram, &rel.from, container),
            direct_child(diagram, &rel.to, container),
        ) else {
            continue;
        };
        let pair = (from, to);
        if pair.0 != pair.1 && !links.contains(&pair) {
            links.push(pair);
        }
    }
    if links.is_empty() {
        return stack(diagram, children);
    }
    let mut probe = Diagram::new(diagram.kind, "probe");
    for &position in children {
        let mut stand_in = diagram.elements[position].clone();
        stand_in.parent = None;
        if is_container(diagram, &stand_in.id) {
            stand_in.kind = "note".into();
            stand_in.name = String::new();
        }
        probe.elements.push(stand_in);
    }
    for (number, (from, to)) in links.iter().enumerate() {
        let kind = match diagram.kind {
            DiagramKind::Sequence | DiagramKind::Timing => continue,
            _ => diagram.kind.spec().default_relationship,
        };
        probe.relationships.push(Relationship::new(
            format!("link-{number}"),
            kind,
            from.clone(),
            to.clone(),
        ));
    }
    let laid = auto_layout(&probe, &LayoutOptions::default(), direction);
    let min_x = laid.elements.iter().map(|el| el.x).fold(f64::MAX, f64::min);
    let min_y = laid.elements.iter().map(|el| el.y).fold(f64::MAX, f64::min);
    children
        .iter()
        .filter_map(|&position| {
            let el = laid.element(&diagram.elements[position].id)?;
            let width = if is_container(diagram, &el.id) {
                diagram.elements[position].width
            } else {
                el.width
            };
            Some((
                position,
                PADDING + el.x - min_x,
                HEADER + el.y - min_y,
                width,
            ))
        })
        .collect()
}

fn stack(diagram: &Diagram, children: &[usize]) -> Vec<(usize, f64, f64, f64)> {
    let mut y = HEADER;
    children
        .iter()
        .map(|&position| {
            let child = &diagram.elements[position];
            let placed = (position, PADDING, y, child.width);
            y += child.height + GAP;
            placed
        })
        .collect()
}

fn is_container(diagram: &Diagram, id: &str) -> bool {
    diagram
        .elements
        .iter()
        .any(|el| el.parent.as_deref() == Some(id))
}

/// The direct child of `container` that holds `id` (or is `id`).
fn direct_child(diagram: &Diagram, id: &str, container: &str) -> Option<String> {
    let mut current = id.to_owned();
    for _ in 0..=diagram.elements.len() {
        let parent = diagram.element(&current)?.parent.clone()?;
        if parent == container {
            return Some(current);
        }
        current = parent;
    }
    None
}

fn depth(diagram: &Diagram, id: &str) -> usize {
    let mut depth = 0;
    let mut cursor = diagram.element(id).and_then(|el| el.parent.clone());
    while let Some(parent) = cursor {
        if depth > diagram.elements.len() {
            break;
        }
        depth += 1;
        cursor = diagram.element(&parent).and_then(|el| el.parent.clone());
    }
    depth
}
