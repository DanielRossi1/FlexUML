//! Recursive layered layout of structural diagrams.
//!
//! Containers (any element that has children through `parent`) are laid out
//! bottom-up: the children of a container are layered like top-level nodes
//! (using the relationships among them, lifted from their descendants), the
//! container is sized to its content plus padding and a header for its name,
//! and is then placed as one node of the level above. Locked elements keep
//! their position; a container that holds a locked element is anchored and
//! keeps its own origin.

use std::collections::{BTreeMap, BTreeSet};

use super::placement::{arrange, group_notes, joint, Edge, LevelGraph, Spacing, Variant};
use super::*;

/// Wanted primary / secondary size ratio of a layered block (wider than tall
/// for left-to-right flow). Tall layers are folded and blocks longer than
/// this are wrapped into bands; a wide drawing keeps the columns short and
/// lets the containers shrink to their content.
const TARGET_ASPECT: f64 = 2.2;

/// Height reserved for the name of a container, by kind.
/// Title band of container `el`: its kind's band plus its attribute lines.
pub(super) fn header_of(el: &Element) -> f64 {
    header_height(el.kind.as_str()) + text::package_attr_height(el)
}

/// Boxes of the title text of a container (name lines and stereotype), as
/// the renderers draw it: left-aligned and centred kinds are both covered, so
/// the box list is a safe superset. A state region carries a "region:" tag.
pub(super) fn title_text_boxes(el: &Element, rect: Rect) -> Vec<Rect> {
    let band = header_of(el).min(rect.h);
    if el.kind.as_str() == "state_region" {
        if el.name.trim().is_empty() {
            return Vec::new();
        }
        let width = text::text_width(&format!("region: {}", el.name.trim()), 10.5);
        return vec![Rect {
            x: rect.x + 10.0,
            y: rect.y + 3.0,
            w: width,
            h: 16.0_f64.min(band),
        }];
    }
    let lines = text::name_lines(el);
    let widest = lines
        .iter()
        .map(|line| text::text_width(line, 13.5))
        .fold(0.0_f64, f64::max);
    if widest <= 0.0 {
        return Vec::new();
    }
    let stereo = el
        .stereotype
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    let height = 8.0 + 17.0 * lines.len() as f64 + if stereo { 12.0 } else { 0.0 };
    let width = widest.min(rect.w);
    let y = rect.y + 2.0;
    let h = height.min(band);
    let mut boxes = vec![Rect {
        x: rect.x + 10.0,
        y,
        w: width,
        h,
    }];
    // A group of layers only writes its title on the left.
    if el.kind.as_str() != "nn_group" {
        boxes.push(Rect {
            x: rect.x + (rect.w - width) / 2.0,
            y,
            w: width,
            h,
        });
    }
    boxes
}

/// Height of the folder tab drawn above the body of a package.
pub(super) const PACKAGE_TAB_H: f64 = 17.0;

/// A straight stretch of the visible outline of a container.
#[derive(Clone, Copy, Debug)]
pub(super) struct OutlineBorder {
    pub horiz: bool,
    /// Coordinate across the border (y of a horizontal one).
    pub c: f64,
    pub lo: f64,
    pub hi: f64,
    /// Lower edge of the title band (routes only keep out of its far side).
    pub band: bool,
}

/// The lines routes must keep `edge_edge` away from when running along a
/// container: its drawn outline (a package has a tab, so its body starts
/// below the top of its rectangle) and the lower edge of its title band.
pub(super) fn outline_borders(el: &Element, rect: Rect) -> Vec<OutlineBorder> {
    let b = |horiz, c, lo, hi, band| OutlineBorder {
        horiz,
        c,
        lo,
        hi,
        band,
    };
    let mut top = Vec::new();
    let mut body_top = rect.y;
    if matches!(el.kind.as_str(), "package" | "profile") {
        let tab_w = (rect.w * 0.46).min(118.0) + 8.0;
        body_top = rect.y + PACKAGE_TAB_H.min(rect.h);
        top.push(b(true, rect.y, rect.x, rect.x + tab_w.min(rect.w), false));
        top.push(b(
            false,
            rect.x + tab_w.min(rect.w),
            rect.y,
            body_top,
            false,
        ));
    }
    let mut out = vec![
        b(true, body_top, rect.x, rect.right(), false),
        b(true, rect.bottom(), rect.x, rect.right(), false),
        b(false, rect.x, rect.y, rect.bottom(), false),
        b(false, rect.right(), rect.y, rect.bottom(), false),
    ];
    out.extend(top);
    out.push(b(
        true,
        rect.y + header_of(el).min(rect.h),
        rect.x,
        rect.right(),
        true,
    ));
    out
}

pub(super) fn header_height(kind: &str) -> f64 {
    match kind {
        "package" | "profile" => 56.0,
        // Drawn bands are 30 and 20 tall. The rest is a small margin.
        "composite_state" => 38.0,
        "state_region" => 28.0,
        _ if find_element(kind).map(|s| s.back_layer).unwrap_or(false) => 44.0,
        _ => 64.0,
    }
}

pub(super) struct Ctx {
    pub options: LayoutOptions,
    direction: LayoutDirection,
    /// Non-port children of each container, in document order.
    pub children: BTreeMap<String, Vec<String>>,
    /// Every descendant (ports included) of each parent.
    pub descendants: BTreeMap<String, Vec<String>>,
    /// Locked elements and the containers that hold one.
    pinned: BTreeSet<String>,
    /// Vertical position before layout, to keep the initial order stable.
    original_y: BTreeMap<String, f64>,
    /// Smallest node each parentless port overlapped before layout; the port
    /// follows it and its relationships belong to it.
    port_owner: BTreeMap<String, String>,
    /// Centre of every element before layout.
    original_center: BTreeMap<String, (f64, f64)>,
    /// Extra room (left, top, right, bottom) a container needs for its internal routes and labels.
    extra: BTreeMap<String, [f64; 4]>,
    /// Placement lever set by the candidate selection.
    variant: Variant,
}

impl Ctx {
    pub fn new(
        diagram: &Diagram,
        options: &LayoutOptions,
        direction: LayoutDirection,
        extra: BTreeMap<String, [f64; 4]>,
        variant: Variant,
    ) -> Self {
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for el in &diagram.elements {
            let Some(parent) = el.parent.as_deref() else {
                continue;
            };
            if diagram.element(parent).is_none() {
                continue;
            }
            all.entry(parent.to_owned())
                .or_default()
                .push(el.id.clone());
            if el.kind.as_str() != "port" {
                children
                    .entry(parent.to_owned())
                    .or_default()
                    .push(el.id.clone());
            }
        }
        let mut descendants: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in all.keys() {
            let mut out = Vec::new();
            let mut stack: Vec<String> = all[id].iter().rev().cloned().collect();
            while let Some(next) = stack.pop() {
                if out.len() > diagram.elements.len() {
                    break;
                }
                if let Some(more) = all.get(&next) {
                    stack.extend(more.iter().rev().cloned());
                }
                out.push(next);
            }
            descendants.insert(id.clone(), out);
        }
        let mut pinned: BTreeSet<String> = diagram
            .elements
            .iter()
            .filter(|el| el.locked)
            .map(|el| el.id.clone())
            .collect();
        for (id, below) in &descendants {
            if below.iter().any(|d| pinned.contains(d)) {
                pinned.insert(id.clone());
            }
        }
        Self {
            options: *options,
            direction,
            children,
            descendants,
            pinned,
            original_y: diagram
                .elements
                .iter()
                .map(|el| (el.id.clone(), el.y))
                .collect(),
            port_owner: port_owners(diagram),
            original_center: diagram
                .elements
                .iter()
                .map(|el| {
                    let c = Rect::of(el).center();
                    (el.id.clone(), (c.x, c.y))
                })
                .collect(),
            extra,
            variant,
        }
    }
}

/// For every parentless port, the smallest non-port element it overlapped.
fn port_owners(diagram: &Diagram) -> BTreeMap<String, String> {
    let mut owners = BTreeMap::new();
    for port in diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() == "port" && el.parent.is_none() && !el.locked)
    {
        let port_rect = Rect::of(port);
        let owner = diagram
            .elements
            .iter()
            .filter(|node| node.kind.as_str() != "port")
            .filter(|node| {
                !matches!(
                    rect_relation(port_rect, Rect::of(node)),
                    RectRelation::Clearance(_)
                )
            })
            .min_by(|a, b| {
                (a.width * a.height)
                    .total_cmp(&(b.width * b.height))
                    .then_with(|| a.id.cmp(&b.id))
            });
        if let Some(owner) = owner {
            owners.insert(port.id.clone(), owner.id.clone());
        }
    }
    owners
}

/// Moves `id` to (`x`, `y`) together with everything inside it.
fn move_node(diagram: &mut Diagram, ctx: &Ctx, id: &str, x: f64, y: f64) {
    let Some(el) = diagram.element(id) else {
        return;
    };
    let (dx, dy) = (x - el.x, y - el.y);
    if let Some(el) = diagram.element_mut(id) {
        el.x = x;
        el.y = y;
    }
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    for below in ctx.descendants.get(id).into_iter().flatten() {
        if let Some(el) = diagram.element_mut(below) {
            el.x = (el.x + dx).round();
            el.y = (el.y + dy).round();
        }
    }
}

fn bounds_of(diagram: &Diagram, ids: &[String]) -> Option<Rect> {
    let mut found: Option<(f64, f64, f64, f64)> = None;
    for rect in ids
        .iter()
        .filter_map(|id| diagram.element(id))
        .map(Rect::of)
    {
        found = Some(match found {
            None => (rect.x, rect.y, rect.right(), rect.bottom()),
            Some((a, b, c, d)) => (
                a.min(rect.x),
                b.min(rect.y),
                c.max(rect.right()),
                d.max(rect.bottom()),
            ),
        });
    }
    found.map(|(a, b, c, d)| Rect {
        x: a,
        y: b,
        w: c - a,
        h: d - b,
    })
}

/// The placed node an endpoint belongs to: the element itself when it is a
/// node, else its nearest ancestor that is one.
pub(super) fn lift_to_node(
    diagram: &Diagram,
    node_ids: &BTreeSet<String>,
    id: &str,
) -> Option<String> {
    let mut cursor = id.to_owned();
    for _ in 0..32 {
        if node_ids.contains(&cursor) {
            return Some(cursor);
        }
        cursor = diagram.element(&cursor)?.parent.clone()?;
    }
    None
}

/// Extent of the label (and multiplicities) of `rel` along the flow axis: the
/// gap between two layers must be at least that wide.
pub(super) fn label_extent(rel: &Relationship, lr: bool) -> f64 {
    let text = relationship_label(rel);
    // The drawn label box is a little wider than the text itself.
    let label = if text.trim().is_empty() {
        0.0
    } else if lr {
        text::text_width(&text, text::LABEL_FONT_SIZE) + 16.0
    } else {
        text::block_height(1, text::LABEL_FONT_SIZE)
    };
    // A multiplicity sits at 18% / 82% of the route and must fit in the gap.
    let has = |m: &Option<String>| m.as_ref().is_some_and(|t| !t.trim().is_empty());
    let mult = if lr {
        [&rel.source_multiplicity, &rel.target_multiplicity]
            .iter()
            .filter_map(|m| m.as_ref().filter(|t| !t.trim().is_empty()))
            .map(|t| (text::text_width(t, 11.0) + 4.0) / 0.36)
            .fold(0.0_f64, f64::max)
    } else if has(&rel.source_multiplicity) || has(&rel.target_multiplicity) {
        // Vertical flow: the text box above the route point must clear the source.
        20.0 / 0.18
    } else {
        0.0
    };
    label.max(mult)
}

/// Generalization and realization point from the specific to the general
/// element, against the reading order of a hierarchy.
pub(super) fn is_inheritance(rel: &Relationship) -> bool {
    matches!(rel.kind.as_str(), "generalization" | "realization")
}

/// Diagrams that show a structure of types: their hierarchies read from the
/// general element down. Component and deployment drawings read along their
/// dependencies instead, which a reversed realization would fight.
pub(super) fn shows_hierarchy(diagram: &Diagram) -> bool {
    use crate::catalog::DiagramKind as Kind;
    matches!(
        diagram.kind,
        Kind::Class | Kind::Object | Kind::Package | Kind::Profile | Kind::UseCase | Kind::C4Code
    )
}

/// Relationships lifted to the boxes of one level, merged per direction: the
/// weight is the number of underlying relationships.
fn weighted_edges(
    diagram: &Diagram,
    ctx: &Ctx,
    node_ids: &BTreeSet<String>,
    index: &BTreeMap<&str, usize>,
    lr: bool,
) -> Vec<Edge> {
    // Per pair: (weight, label extent, label width, widest multiplicity pad).
    let mut merged: BTreeMap<(usize, usize), (f64, f64, f64, f64)> = BTreeMap::new();
    let mut hierarchy: BTreeSet<(usize, usize)> = BTreeSet::new();
    for rel in &diagram.relationships {
        let end = |id: &str| {
            let id = ctx.port_owner.get(id).map_or(id, String::as_str);
            lift_to_node(diagram, node_ids, id)
        };
        let (Some(from), Some(to)) = (end(&rel.from), end(&rel.to)) else {
            continue;
        };
        let (mut a, mut b) = (index[from.as_str()], index[to.as_str()]);
        if a == b {
            continue;
        }
        // Layering only: the general element comes first (above in top-to-bottom
        // flow, left in left-to-right), whichever way the arrow points.
        if is_inheritance(rel) && shows_hierarchy(diagram) {
            std::mem::swap(&mut a, &mut b);
            hierarchy.insert((a, b));
        }
        let slot = merged.entry((a, b)).or_insert((0.0, 0.0, 0.0, 0.0));
        slot.0 += 1.0;
        slot.1 = slot.1.max(label_extent(rel, lr));
        let text = relationship_label(rel);
        if !text.trim().is_empty() {
            slot.2 = slot
                .2
                .max(text::text_width(&text, text::LABEL_FONT_SIZE) + 16.0);
        }
        for m in [&rel.source_multiplicity, &rel.target_multiplicity]
            .into_iter()
            .flatten()
            .filter(|t| !t.trim().is_empty())
        {
            // The multiplicity sits 18 units off the end plus its width.
            slot.3 = slot.3.max(text::text_width(m, 11.0) + 22.0);
        }
    }
    merged
        .into_iter()
        .map(|((from, to), (weight, label, label_w, mult_pad))| {
            Edge {
                from,
                to,
                weight,
                // Parallel routes stack their texts: the label then needs the
                // stretch between the multiplicities at both ends of its own run.
                hierarchy: hierarchy.contains(&(from, to)),
                label: if lr && weight >= 2.0 && mult_pad > 0.0 {
                    label.max(label_w + 2.0 * mult_pad)
                } else {
                    label
                },
            }
        })
        .collect()
}

/// How strongly the relationships that leave `container` pull `node` toward
/// the start (negative) or the end (positive) of the secondary axis: each
/// outside partner counts one, signed by which side of the container it was
/// on before the layout. It keeps children that talk to something above the
/// container near the top, which avoids crossings between outgoing routes.
fn external_pull(diagram: &Diagram, ctx: &Ctx, container: &str, node: &str, lr: bool) -> f64 {
    let axis = |id: &str| -> Option<f64> {
        let c = ctx.original_center.get(id)?;
        Some(if lr { c.1 } else { c.0 })
    };
    let Some(mid) = axis(container) else {
        return 0.0;
    };
    let inside = |id: &str| is_same_or_ancestor(diagram, container, id);
    let mut pull = 0.0;
    for rel in &diagram.relationships {
        let partner = if is_same_or_ancestor(diagram, node, &rel.from) && !inside(&rel.to) {
            &rel.to
        } else if is_same_or_ancestor(diagram, node, &rel.to) && !inside(&rel.from) {
            &rel.from
        } else {
            continue;
        };
        if let Some(p) = axis(partner) {
            if (p - mid).abs() > 1.0 {
                pull += (p - mid).signum();
            }
        }
    }
    pull
}

/// Places the nodes `ids` of one level starting at `origin`.
fn place_level(
    diagram: &mut Diagram,
    ctx: &Ctx,
    ids: &[String],
    origin: (f64, f64),
    container: Option<&str>,
) {
    let inside_container = container.is_some();
    let options = &ctx.options;
    let lr = ctx.direction == LayoutDirection::LeftToRight;
    let count = ids.len();
    if count == 0 {
        return;
    }
    let node_ids: BTreeSet<String> = ids.iter().cloned().collect();
    let index: BTreeMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut sorted: Vec<usize> = (0..count).collect();
    sorted.sort_by(|a, b| ids[*a].cmp(&ids[*b]));
    let mut rank = vec![0usize; count];
    for (r, i) in sorted.into_iter().enumerate() {
        rank[i] = r;
    }
    let edges = weighted_edges(diagram, ctx, &node_ids, &index, lr);
    let size: Vec<(f64, f64)> = ids
        .iter()
        .map(|id| {
            diagram
                .element(id)
                .map(|e| (e.width, e.height))
                .unwrap_or((0.0, 0.0))
        })
        .collect();
    // (primary, secondary) extents: primary runs along the flow.
    let extents: Vec<(f64, f64)> = size
        .iter()
        .map(|&(w, h)| if lr { (w, h) } else { (h, w) })
        .collect();
    let pinned: Vec<bool> = ids.iter().map(|id| ctx.pinned.contains(id)).collect();
    let is_note: Vec<bool> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            !pinned[i]
                && diagram
                    .element(id)
                    .map(|e| e.kind.as_str() == "note")
                    .unwrap_or(false)
        })
        .collect();

    // A note tied to another element travels with it as one box.
    let mut anchor: Vec<Option<usize>> = vec![None; count];
    for e in &edges {
        if is_note[e.from] && !is_note[e.to] && anchor[e.from].is_none() {
            anchor[e.from] = Some(e.to);
        }
        if is_note[e.to] && !is_note[e.from] && anchor[e.to].is_none() {
            anchor[e.to] = Some(e.from);
        }
    }
    let margin = options.node_node.max(24.0);
    let grouping = group_notes(&extents, &anchor, margin);
    let groups = grouping.extents.len();
    let mut seed = vec![0.0_f64; groups];
    let mut group_rank = vec![usize::MAX; groups];
    for i in 0..count {
        let g = grouping.group_of[i];
        if anchor[i].is_none() {
            seed[g] = ctx.original_y.get(&ids[i]).copied().unwrap_or(0.0);
        }
        group_rank[g] = group_rank[g].min(rank[i]);
    }
    let group_edges: Vec<Edge> = edges
        .iter()
        .map(|e| Edge {
            from: grouping.group_of[e.from],
            to: grouping.group_of[e.to],
            ..*e
        })
        .filter(|e| e.from != e.to)
        .collect();
    let secondary_label = if lr {
        text::block_height(1, text::LABEL_FONT_SIZE)
    } else {
        diagram
            .relationships
            .iter()
            .map(|rel| text::text_width(&relationship_label(rel), text::LABEL_FONT_SIZE))
            .fold(0.0_f64, f64::max)
    };
    let mut pull = vec![0.0_f64; groups];
    if let Some(container) = container {
        for (i, id) in ids.iter().enumerate() {
            pull[grouping.group_of[i]] += external_pull(diagram, ctx, container, id, lr);
        }
    }
    let spread = if ctx.variant.spread > 0.0 {
        ctx.variant.spread
    } else {
        1.0
    };
    // Two boxes closer than this leave no corridor a route could use.
    let pack_gap = margin.max(2.0 * options.node_edge + 8.0);
    let spacing = Spacing {
        margin,
        layer_gap: (if inside_container { 28.0_f64 } else { 48.0 }).max(pack_gap) * spread,
        secondary_label,
        node_gap: (margin
            + if inside_container {
                0.0
            } else {
                2.0 * options.node_edge.min(DEFAULT_NODE_EDGE)
            })
        .max(pack_gap)
            * spread,
        track: options.edge_edge.max(DEFAULT_EDGE_EDGE),
        pack_gap,
        fill_holes: !inside_container,
        target_aspect: if lr {
            TARGET_ASPECT
        } else {
            1.0 / TARGET_ASPECT
        },
        variant: ctx.variant,
    };
    let placed = arrange(
        &LevelGraph {
            extents: &grouping.extents,
            edges: &group_edges,
            seed: &seed,
            rank: &group_rank,
            pull: &pull,
        },
        &spacing,
    );

    let (origin_prim, origin_sec) = if lr { origin } else { (origin.1, origin.0) };
    let mut occupied: Vec<Rect> = ids
        .iter()
        .enumerate()
        .filter(|(i, _)| pinned[*i])
        .filter_map(|(_, id)| diagram.element(id).map(Rect::of))
        .collect();
    let mut order: Vec<usize> = (0..count).filter(|i| !pinned[*i]).collect();
    order.sort_by(|a, b| {
        let (pa, pb) = (placed[grouping.group_of[*a]], placed[grouping.group_of[*b]]);
        pa.0.total_cmp(&pb.0)
            .then(pa.1.total_cmp(&pb.1))
            .then(a.cmp(b))
    });
    for i in order {
        let g = grouping.group_of[i];
        let off = grouping.offset[i];
        let p = (origin_prim + placed[g].0 + off.0).round();
        let mut s = (origin_sec + placed[g].1 + off.1).round();
        let (w, h) = size[i];
        if !occupied.is_empty() {
            // Locked boxes stay where they are; whatever touches one slides along the lane.
            for _ in 0..400 {
                let (x, y) = if lr { (p, s) } else { (s, p) };
                if rect_free(Rect { x, y, w, h }, &occupied, margin) {
                    break;
                }
                s += (options.node_node + 24.0).max(48.0);
            }
        }
        let (x, y) = if lr { (p, s) } else { (s, p) };
        if !occupied.is_empty() {
            occupied.push(Rect { x, y, w, h });
        }
        move_node(diagram, ctx, &ids[i], x, y);
    }
}

/// Replaces the placement of the top level and of the content of every
/// container by one search over both (`placement::joint`).
/// Returns the price of the placement.
fn place_jointly(diagram: &mut Diagram, ctx: &Ctx, top: &[String], origin: (f64, f64)) -> f64 {
    let options = &ctx.options;
    let lr = ctx.direction == LayoutDirection::LeftToRight;
    // Primary runs along the flow.
    let turn = |x: f64, y: f64| if lr { (x, y) } else { (y, x) };
    let mut groups = Vec::new();
    let mut inner: Vec<Vec<String>> = Vec::new();
    let mut box_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut boxes = 0;
    for id in top {
        let Some(el) = diagram.element(id) else {
            return 0.0;
        };
        let kids = ctx.children.get(id).cloned().unwrap_or_default();
        let ids = if kids.is_empty() {
            vec![id.clone()]
        } else {
            kids.clone()
        };
        let extents = ids
            .iter()
            .filter_map(|kid| diagram.element(kid))
            .map(|kid| turn(kid.width, kid.height))
            .collect();
        let (before, after, min) = if kids.is_empty() {
            ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0))
        } else {
            let held: Vec<&Element> = kids.iter().filter_map(|kid| diagram.element(kid)).collect();
            let pad = super::containers::placement_pad(el, &held, options);
            let header = header_of(el);
            let [left, up, right, down] = ctx.extra.get(id).copied().unwrap_or([0.0; 4]);
            let catalogue =
                find_element(el.kind.as_str()).map_or((0.0, 0.0), |s| (s.width, s.height));
            let title = text::text_width(&el.name, 13.5) + 2.0 * pad;
            (
                turn(pad + left, header + pad + up),
                turn(pad + right, pad + down),
                turn(catalogue.0.max(title), catalogue.1),
            )
        };
        groups.push(joint::Group {
            boxes: extents,
            before,
            after,
            min,
        });
        for kid in &ids {
            box_of.insert(kid.clone(), boxes);
            boxes += 1;
        }
        inner.push(kids);
    }
    let nodes: BTreeSet<String> = box_of.keys().cloned().collect();
    let hierarchy = shows_hierarchy(diagram);
    let links: Vec<joint::Link> = diagram
        .relationships
        .iter()
        .filter_map(|rel| {
            let a = box_of[&lift_to_node(diagram, &nodes, &rel.from)?];
            let b = box_of[&lift_to_node(diagram, &nodes, &rel.to)?];
            let inherits = hierarchy && is_inheritance(rel);
            // The general element comes first, whichever way the arrow points.
            let (a, b) = if inherits { (b, a) } else { (a, b) };
            Some(joint::Link {
                a,
                b,
                hierarchy: inherits,
            })
        })
        .collect();
    let lanes = options.node_edge * 2.0 + 5.0 * options.edge_edge.max(DEFAULT_EDGE_EDGE);
    let channel = options.node_node.max(2.0 * options.node_edge + 8.0)
        + options.edge_edge.max(DEFAULT_EDGE_EDGE);
    let label = diagram
        .relationships
        .iter()
        .map(|rel| label_extent(rel, lr))
        .fold(0.0_f64, f64::max);
    // Width over height wanted, turned into the primary / secondary ratio.
    let wide = [1.4, 1.0, 1.7][usize::from(ctx.variant.joint) % 3];
    let placed = joint::arrange(
        &groups,
        &links,
        (lanes, lanes),
        (channel.max(label + options.node_edge), channel),
        if lr { wide } else { 1.0 / wide },
        u64::from(ctx.variant.joint),
    );
    let (op, os) = turn(origin.0, origin.1);
    let at = |p: (f64, f64)| turn((op + p.0).round(), (os + p.1).round());
    let mut next = 0;
    for ((id, kids), &(position, size)) in top.iter().zip(&inner).zip(&placed.groups) {
        if kids.is_empty() {
            let (x, y) = at(placed.boxes[next]);
            move_node(diagram, ctx, id, x, y);
            next += 1;
            continue;
        }
        let (x, y) = at(position);
        let (w, h) = turn(size.0, size.1);
        for kid in kids {
            let (x, y) = at(placed.boxes[next]);
            move_node(diagram, ctx, kid, x, y);
            next += 1;
        }
        if let Some(el) = diagram.element_mut(id) {
            el.x = x;
            el.y = y;
            el.width = w.ceil();
            el.height = h.ceil();
        }
        auto_size(
            diagram,
            std::slice::from_ref(id),
            &AutoSizeOptions::default(),
        );
    }
    placed.price
}

/// Lays out the content of container `id` and sizes the container.
fn layout_container(diagram: &mut Diagram, ctx: &Ctx, id: &str) {
    let Some(el) = diagram.element(id) else {
        return;
    };
    if el.locked {
        return;
    }
    let kind = el.kind.as_str().to_owned();
    let anchored = ctx.pinned.contains(id);
    if !anchored {
        move_node(diagram, ctx, id, 0.0, 0.0);
    }
    let kids = ctx.children.get(id).cloned().unwrap_or_default();
    for kid in &kids {
        if ctx.children.contains_key(kid) {
            layout_container(diagram, ctx, kid);
        }
    }
    let (cx, cy) = diagram
        .element(id)
        .map(|e| (e.x, e.y))
        .unwrap_or((0.0, 0.0));
    let pad = {
        let held: Vec<&Element> = kids.iter().filter_map(|kid| diagram.element(kid)).collect();
        diagram.element(id).map_or(0.0, |el| {
            super::containers::placement_pad(el, &held, &ctx.options)
        })
    };
    let header = diagram
        .element(id)
        .map_or_else(|| header_height(&kind), header_of);
    let [el_, et_, er_, eb_] = ctx.extra.get(id).copied().unwrap_or([0.0; 4]);
    place_level(
        diagram,
        ctx,
        &kids,
        (cx + pad + el_, cy + header + pad + et_),
        Some(id),
    );
    let Some(bounds) = bounds_of(diagram, &kids) else {
        return;
    };
    let (min_w, min_h) = find_element(&kind)
        .map(|s| (s.width, s.height))
        .unwrap_or((0.0, 0.0));
    let x = if anchored {
        cx.min(bounds.x - pad - el_)
    } else {
        cx
    };
    let y = if anchored {
        cy.min(bounds.y - header - pad - et_)
    } else {
        cy
    };
    if let Some(el) = diagram.element_mut(id) {
        el.x = x;
        el.y = y;
        el.width = (bounds.right() + pad + er_ - x).max(min_w).ceil();
        el.height = (bounds.bottom() + pad + eb_ - y).max(min_h).ceil();
    }
    auto_size(diagram, &[id.to_owned()], &AutoSizeOptions::default());
}

/// Leaves that face a bundle of parallel relationships (same two elements)
/// grow along the facing side until every route has its own lane, one text
/// gap apart: a shorter side would force the last route into a detour.
fn grow_for_bundles(diagram: &mut Diagram, leaves: &[String], options: &LayoutOptions, lr: bool) {
    let mut bundles: BTreeMap<(String, String), (usize, f64)> = BTreeMap::new();
    for rel in &diagram.relationships {
        if rel.from == rel.to {
            continue;
        }
        let key = if rel.from < rel.to {
            (rel.from.clone(), rel.to.clone())
        } else {
            (rel.to.clone(), rel.from.clone())
        };
        let entry = bundles.entry(key).or_insert((0, 0.0));
        entry.0 += 1;
        entry.1 = entry.1.max(text_lane_gap(rel));
    }
    for ((a, b), (count, text_gap)) in bundles {
        if count < 3 || text_gap <= 0.0 {
            continue;
        }
        let gap = text_gap.max(options.edge_edge + 1.0);
        let needed = (count as f64 * gap + 21.0).ceil();
        for id in [&a, &b] {
            if !leaves.contains(id) {
                continue;
            }
            if let Some(el) = diagram.element_mut(id) {
                if !is_plain_rect(el) {
                    continue;
                }
                let side = if lr { &mut el.height } else { &mut el.width };
                *side = side.max(needed);
            }
        }
    }
}

/// Leaves with more routes leaving (or entering) than their facing side can
/// hold at one lane each grow along that side: a saturated side leaves the
/// last routes sharing a port line, which is an overlap.
fn grow_for_degree(diagram: &mut Diagram, leaves: &[String], options: &LayoutOptions, lr: bool) {
    let mut outgoing: BTreeMap<&str, usize> = BTreeMap::new();
    let mut incoming: BTreeMap<&str, usize> = BTreeMap::new();
    for rel in &diagram.relationships {
        if rel.from != rel.to {
            *outgoing.entry(rel.from.as_str()).or_default() += 1;
            *incoming.entry(rel.to.as_str()).or_default() += 1;
        }
    }
    let gap = options.edge_edge + 1.0;
    let needs: Vec<(String, f64)> = leaves
        .iter()
        .map(|id| {
            let lanes = outgoing
                .get(id.as_str())
                .copied()
                .unwrap_or(0)
                .max(incoming.get(id.as_str()).copied().unwrap_or(0));
            (id.clone(), (lanes as f64 * gap + 21.0).ceil())
        })
        .collect();
    for (id, needed) in needs {
        if let Some(el) = diagram.element_mut(&id) {
            if !is_plain_rect(el) {
                continue;
            }
            let side = if lr { &mut el.height } else { &mut el.width };
            *side = side.max(needed);
        }
    }
}

fn layout_pass(diagram: &mut Diagram, options: &LayoutOptions, ctx: &Ctx, draft: bool) {
    place_pass(diagram, options, ctx);
    route_pass(diagram, options, ctx.variant, draft);
}

fn route_pass(diagram: &mut Diagram, options: &LayoutOptions, variant: Variant, draft: bool) {
    let bend = if variant.bend > 0.0 {
        variant.bend
    } else {
        routing::BEND_COST
    };
    route_structural_relationships(diagram, options, draft, bend);
}

/// Sizes and places every element. Returns the price of a joint placement.
fn place_pass(diagram: &mut Diagram, options: &LayoutOptions, ctx: &Ctx) -> f64 {
    let top: Vec<String> = diagram
        .elements
        .iter()
        .filter(|el| {
            el.parent.is_none()
                && el.kind.as_str() != "port"
                && (!is_back_kind(el.kind.as_str()) || ctx.children.contains_key(&el.id))
        })
        .map(|el| el.id.clone())
        .collect();
    if top.is_empty() {
        return 0.0;
    }
    // Leaves are sized to their text before any placement.
    let leaves: Vec<String> = diagram
        .elements
        .iter()
        .filter(|el| {
            el.kind.as_str() != "port"
                && !el.locked
                && !ctx.children.contains_key(&el.id)
                && (el.parent.is_some() || top.contains(&el.id))
        })
        .map(|el| el.id.clone())
        .collect();
    auto_size(diagram, &leaves, &AutoSizeOptions::default());
    grow_for_bundles(
        diagram,
        &leaves,
        options,
        ctx.direction == LayoutDirection::LeftToRight,
    );
    grow_for_degree(
        diagram,
        &leaves,
        options,
        ctx.direction == LayoutDirection::LeftToRight,
    );

    let origin_of = |coord: fn(&Element) -> f64| -> f64 {
        top.iter()
            .filter_map(|id| diagram.element(id))
            .map(coord)
            .filter(|v| v.is_finite())
            .fold(f64::INFINITY, f64::min)
    };
    let (ox, oy) = (origin_of(|el| el.x), origin_of(|el| el.y));
    let origin = (
        if ox.is_finite() { ox } else { 60.0 },
        if oy.is_finite() { oy } else { 60.0 },
    );
    let original: BTreeMap<String, Rect> = diagram
        .elements
        .iter()
        .map(|el| (el.id.clone(), Rect::of(el)))
        .collect();

    for id in &top {
        if ctx.children.contains_key(id) {
            layout_container(diagram, ctx, id);
        }
    }
    place_level(diagram, ctx, &top, origin, None);
    let price = if ctx.variant.joint > 0 {
        place_jointly(diagram, ctx, &top, origin)
    } else {
        0.0
    };

    // Ports drawn on a border without a `parent` follow the smallest node
    // they overlapped.
    let mut shifts: Vec<(String, f64, f64)> = Vec::new();
    for el in &diagram.elements {
        if el.kind.as_str() != "port" || el.parent.is_some() || el.locked {
            continue;
        }
        let Some(owner) = ctx.port_owner.get(&el.id) else {
            continue;
        };
        if let (Some(before), Some(now)) = (original.get(owner), diagram.element(owner)) {
            let (dx, dy) = (now.x - before.x, now.y - before.y);
            if dx.abs() > 0.01 || dy.abs() > 0.01 {
                shifts.push((el.id.clone(), dx, dy));
            }
        }
    }
    for (id, dx, dy) in shifts {
        if let Some(el) = diagram.element_mut(&id) {
            el.x = (el.x + dx).round();
            el.y = (el.y + dy).round();
        }
    }
    price
}

/// Rounds of re-layout that grow containers around their internal routes.
const FIT_ROUNDS: usize = 2;
/// Corrective rounds allowed after the final (full) routing.
const FINAL_ROUNDS: usize = 0;

/// Extra room (left, top, right, bottom) per container id.
type ExtraRooms = BTreeMap<String, [f64; 4]>;

/// A candidate placement whose containers are already sized: internal routes
/// are drafted, the others still run on the default lines.
#[derive(Clone)]
pub(super) struct Draft {
    base: Diagram,
    adopted: Vec<String>,
    extra: ExtraRooms,
    variant: Variant,
    direction: LayoutDirection,
    /// The drafted drawing (for scoring candidates).
    pub diagram: Diagram,
}

impl Draft {
    /// The same draft, to be routed with another bend penalty.
    pub fn with_bend(&self, bend: f64) -> Draft {
        let mut other = self.clone();
        other.variant.bend = bend;
        other
    }
}

/// Lays `base` out with the containers sized for `extra`, growing the rooms
/// until every container holds its content (bounded). Returns the best
/// rooms and the drawing made with them.
fn fit_rounds(
    base: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
    variant: Variant,
    mut extra: ExtraRooms,
    rounds: usize,
    draft: bool,
) -> (ExtraRooms, Diagram) {
    // Best round so far: (containers too small, containers too loose).
    let mut best: Option<((usize, usize), ExtraRooms, Diagram)> = None;
    for round in 0..=rounds {
        let mut diagram = base.clone();
        let ctx = Ctx::new(&diagram, options, direction, extra.clone(), variant);
        layout_pass(&mut diagram, options, &ctx, draft);
        let fits = super::containers::container_fits(&diagram, options);
        let last = (
            fits.iter().filter(|f| f.too_small()).count(),
            fits.iter()
                .filter(|f| !f.too_small() && f.too_loose_for_check())
                .count(),
        );
        if best.as_ref().is_none_or(|(score, ..)| last < *score) {
            best = Some((last, extra.clone(), diagram));
        }
        if round == rounds || last == (0, 0) {
            break;
        }
        let mut changed = false;
        for fit in fits {
            if !fit.too_small() {
                // Room reserved in an earlier round that the new routes no
                // longer need is given back.
                if fit.too_loose_for_check() {
                    if let Some(slot) = extra.get_mut(&fit.id) {
                        let dw = (fit.width - fit.required.0).max(0.0);
                        let dh = (fit.height - fit.required.1).max(0.0);
                        let (right, bottom) = (slot[2].min(dw), slot[3].min(dh));
                        let (left, top) = (slot[0].min(dw - right), slot[1].min(dh - bottom));
                        if right > 0.0 || bottom > 0.0 || left > 0.0 || top > 0.0 {
                            slot[0] -= left;
                            slot[1] -= top;
                            slot[2] -= right;
                            slot[3] -= bottom;
                            changed = true;
                        }
                    }
                }
                continue;
            }
            let slot = extra.entry(fit.id.clone()).or_insert([0.0; 4]);
            slot[0] += (fit.inner.x - fit.content.x).max(0.0).ceil();
            slot[1] += (fit.inner.y - fit.content.y).max(0.0).ceil();
            slot[2] += (fit.content.right() - fit.inner.right()).max(0.0).ceil();
            slot[3] += (fit.content.bottom() - fit.inner.bottom()).max(0.0).ceil();
            changed = true;
        }
        if !changed {
            break;
        }
    }
    match best {
        Some((_, extra, diagram)) => (extra, diagram),
        None => (extra, base.clone()),
    }
}

/// Places `diagram` under one placement `variant` with cheap routes: the
/// routes and labels of a container's internal relationships are only known
/// after routing, so a container that comes out too small is given the
/// missing room and the layout is run again (bounded).
pub(super) fn draft_variant(
    diagram: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
    variant: Variant,
) -> Draft {
    let mut base = diagram.clone();
    let adopted = super::boundaries::adopt_members(&mut base);
    let (extra, mut drafted) = super::routing::scoped(|| {
        fit_rounds(
            &base,
            options,
            direction,
            variant,
            BTreeMap::new(),
            FIT_ROUNDS,
            true,
        )
    });
    super::boundaries::release_members(&mut drafted, &adopted);
    Draft {
        base,
        adopted,
        extra,
        variant,
        direction,
        diagram: drafted,
    }
}

/// Places and routes `diagram` for real under `variant`. A diagram without
/// containers needs no draft first: its placement would only be done twice.
pub(super) fn run_variant(
    diagram: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
    variant: Variant,
) -> Diagram {
    let mut base = diagram.clone();
    let adopted = super::boundaries::adopt_members(&mut base);
    if base.elements.iter().any(|el| el.parent.is_some()) {
        return finish_variant(draft_variant(diagram, options, direction, variant), options);
    }
    let draft = Draft {
        diagram: Diagram::clone(&base),
        base,
        adopted,
        extra: BTreeMap::new(),
        variant,
        direction,
    };
    finish_variant(draft, options)
}

/// A joint placement that is not routed yet.
pub(super) struct Placement {
    /// How bad the search finds it (lower is better).
    pub price: f64,
    diagram: Diagram,
    adopted: Vec<String>,
    variant: Variant,
}

/// Places `diagram` under a joint `variant`: routing is by far the larger
/// cost, so several searches are compared before any of them is routed.
pub(super) fn place_variant(
    diagram: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
    variant: Variant,
) -> Placement {
    let mut placed = diagram.clone();
    let adopted = super::boundaries::adopt_members(&mut placed);
    let ctx = Ctx::new(&placed, options, direction, BTreeMap::new(), variant);
    let price = place_pass(&mut placed, options, &ctx);
    Placement {
        price,
        diagram: placed,
        adopted,
        variant,
    }
}

impl Placement {
    pub fn route(&self, options: &LayoutOptions) -> Diagram {
        super::routing::scoped(|| self.route_within_budget(options))
    }

    fn route_within_budget(&self, options: &LayoutOptions) -> Diagram {
        let mut done = self.diagram.clone();
        route_pass(&mut done, options, self.variant, false);
        grow_in_place(&mut done, options);
        super::boundaries::release_members(&mut done, &self.adopted);
        super::repair::repair_routes(&mut done, options);
        done
    }
}

/// Routes the chosen draft for real (all relationships, negotiated).
pub(super) fn finish_variant(draft: Draft, options: &LayoutOptions) -> Diagram {
    super::routing::scoped(|| finish_within_budget(draft, options))
}

fn finish_within_budget(draft: Draft, options: &LayoutOptions) -> Diagram {
    let (_, mut done) = fit_rounds(
        &draft.base,
        options,
        draft.direction,
        draft.variant,
        draft.extra,
        FINAL_ROUNDS,
        false,
    );
    grow_in_place(&mut done, options);
    super::boundaries::release_members(&mut done, &draft.adopted);
    super::repair::repair_routes(&mut done, options);
    done
}

/// Containers the final routes left a little too small are grown where they
/// are (inner containers first, so every parent sees the new size); a new
/// layout round would cost another full routing for a few units.
fn grow_in_place(diagram: &mut Diagram, options: &LayoutOptions) {
    for _ in 0..8 {
        let fits = super::containers::container_fits(diagram, options);
        let small: Vec<_> = fits.iter().filter(|f| f.too_small()).collect();
        if small.is_empty() {
            return;
        }
        for fit in small {
            let left = (fit.inner.x - fit.content.x).max(0.0).ceil();
            let top = (fit.inner.y - fit.content.y).max(0.0).ceil();
            let right = (fit.content.right() - fit.inner.right()).max(0.0).ceil();
            let bottom = (fit.content.bottom() - fit.inner.bottom()).max(0.0).ceil();
            if let Some(el) = diagram.element_mut(&fit.id) {
                el.x -= left;
                el.y -= top;
                el.width += left + right;
                el.height += top + bottom;
            }
        }
    }
}
