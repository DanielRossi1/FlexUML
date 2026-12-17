//! Gives children of containers (composite states, subgraphs, boundaries)
//! coordinates relative to their container, so that the domain layout can
//! translate each container together with its content. Children are stacked
//! in source order and every container is sized to fit its children.

use std::collections::BTreeMap;

use flexuml_domain::{Diagram, Element};

const PADDING: f64 = 24.0;
const HEADER: f64 = 40.0;
const GAP: f64 = 20.0;

pub(crate) fn pack_containers(diagram: &mut Diagram) {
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
        let mut y = HEADER;
        let mut width: f64 = 0.0;
        for position in child_positions {
            let child: &mut Element = &mut diagram.elements[position];
            child.x = PADDING;
            child.y = y;
            y += child.height + GAP;
            width = width.max(child.width);
        }
        let parent = &mut diagram.elements[parent_position];
        parent.width = (width + 2.0 * PADDING)
            .max(parent.width.min(220.0))
            .max(160.0);
        parent.height = (y - GAP + PADDING).max(parent.height).max(120.0);
    }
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
