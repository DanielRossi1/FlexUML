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

use super::placement::{arrange, group_notes, Edge, LevelGraph, Spacing, Variant};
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

pub(super) fn header_height(kind: &str) -> f64 {
    match kind {
        "package" | "profile" => 56.0,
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
fn label_extent(rel: &Relationship, lr: bool) -> f64 {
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

/// Relationships lifted to the boxes of one level, merged per direction: the
/// weight is the number of underlying relationships.
fn weighted_edges(
    diagram: &Diagram,
    ctx: &Ctx,
    node_ids: &BTreeSet<String>,
    index: &BTreeMap<&str, usize>,
    lr: bool,
) -> Vec<Edge> {
    let mut merged: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
    for rel in &diagram.relationships {
        let end = |id: &str| {
            let id = ctx.port_owner.get(id).map_or(id, String::as_str);
            lift_to_node(diagram, node_ids, id)
        };
        let (Some(from), Some(to)) = (end(&rel.from), end(&rel.to)) else {
            continue;
        };
        let (a, b) = (index[from.as_str()], index[to.as_str()]);
        if a == b {
            continue;
        }
        let slot = merged.entry((a, b)).or_insert((0.0, 0.0));
        slot.0 += 1.0;
        slot.1 = slot.1.max(label_extent(rel, lr));
    }
    merged
        .into_iter()
        .map(|((from, to), (weight, label))| Edge {
            from,
            to,
            weight,
            label,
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
    let pad = ctx.options.node_node.max(24.0);
    let header = diagram
        .element(id)
        .map_or_else(|| header_height(&kind), header_of);
    let [el_, et_, er_, eb_] = ctx.extra.get(id).copied().unwrap_or([0.0; 4]);
    place_level(
        diagram,
        ctx,
        &kids,
        (cx + pad + el_, cy + header + et_),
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
        cy.min(bounds.y - header - et_)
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

fn layout_pass(diagram: &mut Diagram, options: &LayoutOptions, ctx: &Ctx, draft: bool) {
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
        return;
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
    let bend = if ctx.variant.bend > 0.0 {
        ctx.variant.bend
    } else {
        routing::BEND_COST
    };
    route_structural_relationships(diagram, options, draft, bend);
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
    let (extra, mut drafted) = fit_rounds(
        &base,
        options,
        direction,
        variant,
        BTreeMap::new(),
        FIT_ROUNDS,
        true,
    );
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

/// Routes the chosen draft for real (all relationships, negotiated).
pub(super) fn finish_variant(draft: Draft, options: &LayoutOptions) -> Diagram {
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
