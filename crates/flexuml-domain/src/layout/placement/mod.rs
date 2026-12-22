//! Placement engine: layered drawing of one hierarchy level.
//!
//! The graph handed in has one node per box (containers are already sized
//! boxes, so the compound structure is handled bottom-up by the caller) and
//! weighted edges (the multiplicity of the relationships lifted to this
//! level). Stages, one file each:
//!
//! 1. `cycles`: greedy feedback arc set makes the graph acyclic;
//! 2. `layering`: network simplex minimises weight x length, so strongly
//!    connected boxes sit in neighbouring layers;
//! 3. `crossings`: sweeps with barycenter/median and transpose on the proper
//!    layered graph (long edges split with dummy nodes);
//! 4. `coords`: Brandes-Koepf coordinates with the real box extents;
//! 5. `holes` / `packing`: boxes without any relationship fill free holes of
//!    the drawing, the rest is packed in a grid below it.
//!
//! Everything works in an abstract frame: the *primary* axis runs along the
//! layers (the flow direction), the *secondary* axis along each layer. The
//! caller maps it to x/y for left-to-right or top-to-bottom flow.

mod bands;
mod compaction;
mod coords;
mod crossings;
mod cycles;
mod fold;
mod grid;
mod holes;
pub(super) mod joint;
mod layering;
mod notes;
mod packing;
mod shelves;
mod wrap;

pub(super) use grid::{MAX_NODES as GRID_MAX_NODES, MIN_NODES as GRID_MIN_NODES};
pub(super) use notes::group_notes;

use std::collections::BTreeMap;

/// Directed relationship between two boxes of the level.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    pub from: usize,
    pub to: usize,
    /// Number of underlying relationships.
    pub weight: f64,
    /// Extent of the widest label along the primary axis (0 when none).
    pub label: f64,
    /// `to` specializes `from`.
    pub hierarchy: bool,
}

/// One level to arrange. Extents are `(primary, secondary)`.
pub(super) struct LevelGraph<'a> {
    pub extents: &'a [(f64, f64)],
    pub edges: &'a [Edge],
    /// Preferred secondary position (previous layout) to keep the order stable.
    pub seed: &'a [f64],
    /// Rank of the node id, final tie-breaker.
    pub rank: &'a [usize],
    /// Signed pull of relationships to the outside of the level: negative
    /// toward the start of the secondary axis, positive toward the end.
    pub pull: &'a [f64],
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Spacing {
    /// Minimum distance between boxes.
    pub margin: f64,
    /// Minimum distance between layers.
    pub layer_gap: f64,
    /// Room along the secondary axis that edge labels need.
    pub secondary_label: f64,
    /// Minimum distance between two boxes that are not in neighbouring layers.
    pub node_gap: f64,
    /// Distance between parallel routes.
    pub track: f64,
    /// Gap that leaves a route room between two packed boxes.
    pub pack_gap: f64,
    /// Unconnected boxes may fill holes inside the drawing (top level only).
    pub fill_holes: bool,
    /// Wanted primary / secondary size ratio of a layered block (wider than
    /// tall for left-to-right flow); longer blocks are wrapped into bands.
    pub target_aspect: f64,
    /// Search lever chosen by the caller (see `Variant`).
    pub variant: Variant,
}

/// How many bands a drawing is cut into, relative to the engine default.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Bands {
    /// The engine's own choice.
    #[default]
    Auto,
    /// One unwrapped band.
    Single,
    /// The default choice shifted by this many candidates (clamped).
    Shift(i8),
}

/// Levers the candidate selection varies; the default is the plain engine.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Variant {
    pub bands: Bands,
    /// Grow the gap between bands with the number of routes passing through.
    pub widen_bands: bool,
    /// Multiplier of the gaps between boxes and layers (0 means 1).
    pub spread: f64,
    /// Router penalty of a bend (0 means the router default): a higher one
    /// gives straighter routes, a lower one lets routes bend to avoid crossings.
    pub bend: f64,
    /// Levels of at least `grid::MIN_LEVEL` boxes are placed in a grid with
    /// this wanted width over height, in tenths. 0 keeps the layered drawing.
    pub grid: u8,
    /// Levels of containers are packed in columns of their own heights
    /// instead of grid cells (only with `grid`).
    pub shelves: bool,
    /// Packages and their content are searched together (see `joint`). The
    /// value picks the search, 0 is off.
    pub joint: u8,
}

/// Dummy nodes only reserve a corridor for the edge passing through.
const DUMMY_EXTENT: f64 = 6.0;
const DUMMY_GAP: f64 = 16.0;
/// Most parallel routes a channel is widened for.
const MAX_TRACKS: usize = 10;

/// Top-left `(primary, secondary)` of every box, with the block's minimum at 0.
pub(super) fn arrange(g: &LevelGraph, sp: &Spacing) -> Vec<(f64, f64)> {
    let n = g.extents.len();
    let mut out = vec![(0.0, 0.0); n];
    // Merge parallel edges per direction.
    let mut merged: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
    for e in g.edges.iter().filter(|e| e.from != e.to) {
        let slot = merged.entry((e.from, e.to)).or_insert((0.0, 0.0));
        slot.0 += e.weight;
        slot.1 = slot.1.max(e.label);
    }
    let mut connected = vec![false; n];
    for (a, b) in merged.keys() {
        connected[*a] = true;
        connected[*b] = true;
    }
    // A box whose only partners are outside the level is packed with the
    // unconnected ones (a column of them wastes the width of the level); the
    // ones pulled toward the start of the secondary axis come first.
    let real: Vec<usize> = (0..n).filter(|v| connected[*v]).collect();
    let mut isolated: Vec<usize> = (0..n).filter(|v| !connected[*v]).collect();
    isolated.sort_by(|a, b| g.pull[*a].total_cmp(&g.pull[*b]).then(a.cmp(b)));

    let mut layered_size = (0.0, 0.0);
    if !real.is_empty() {
        let (positions, size) = if sp.variant.grid > 0 && real.len() >= grid::MIN_LEVEL {
            let edges: Vec<Edge> = g.edges.iter().filter(|e| e.from != e.to).copied().collect();
            let wide = f64::from(sp.variant.grid) / 10.0;
            let aspect = if sp.target_aspect > 1.0 {
                wide
            } else {
                1.0 / wide
            };
            if sp.variant.shelves && uneven(g, &real) {
                shelves::arrange(g, sp, &real, &edges, aspect)
            } else {
                grid::arrange(g, sp, &real, &edges, aspect)
            }
        } else {
            layered(g, sp, &real, &merged)
        };
        for (v, p) in real.iter().zip(positions) {
            out[*v] = p;
        }
        layered_size = size;
    }
    if !isolated.is_empty() {
        let ext: Vec<(f64, f64)> = isolated.iter().map(|v| g.extents[*v]).collect();
        let row = if real.is_empty() {
            packing::target_row_width(&ext, sp.pack_gap)
        } else {
            layered_size
                .0
                .max(packing::target_row_width(&ext, sp.pack_gap) * 0.75)
        };
        // Holes of the layered drawing first, the rest in a grid below it.
        let mut spot: Vec<Option<(f64, f64)>> = vec![None; isolated.len()];
        let mut drawn = layered_size;
        if sp.fill_holes && !real.is_empty() {
            let boxes: Vec<(f64, f64, f64, f64)> = real
                .iter()
                .map(|v| (out[*v].0, out[*v].1, g.extents[*v].0, g.extents[*v].1))
                .collect();
            let bounds = boxes.iter().fold((0.0_f64, 0.0_f64), |b, r| {
                (b.0.max(r.0 + r.2), b.1.max(r.1 + r.3))
            });
            drawn = bounds;
            spot = holes::fill_holes(&ext, &boxes, bounds, sp.pack_gap * 2.0);
        }
        let rest: Vec<usize> = (0..isolated.len()).filter(|i| spot[*i].is_none()).collect();
        let rest_ext: Vec<(f64, f64)> = rest.iter().map(|i| ext[*i]).collect();
        let (cells, _) = packing::pack_grid(&rest_ext, row, sp.pack_gap);
        let offset = if real.is_empty() {
            0.0
        } else {
            drawn.1 + sp.pack_gap * 2.0
        };
        for (i, c) in rest.iter().zip(cells) {
            spot[*i] = Some((c.0, c.1 + offset));
        }
        for (v, c) in isolated.iter().zip(spot) {
            out[*v] = c.unwrap_or_default();
        }
    }
    out
}

/// Boxes of very different sizes (containers), few enough to be searched as
/// columns.
fn uneven(g: &LevelGraph, real: &[usize]) -> bool {
    let areas = real.iter().map(|v| g.extents[*v].0 * g.extents[*v].1);
    let (small, large) = areas.fold((f64::INFINITY, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
    real.len() <= 24 && large > 1.5 * small && large > 250_000.0
}

/// Layered drawing of the connected boxes `real` (indices into the level).
fn layered(
    g: &LevelGraph,
    sp: &Spacing,
    real: &[usize],
    merged: &BTreeMap<(usize, usize), (f64, f64)>,
) -> (Vec<(f64, f64)>, (f64, f64)) {
    let m = real.len();
    let local: BTreeMap<usize, usize> = real.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    let directed: Vec<(usize, usize, f64, f64)> = merged
        .iter()
        .map(|((a, b), (w, l))| (local[a], local[b], *w, *l))
        .collect();
    let probe: Vec<(usize, usize, f64)> = directed.iter().map(|e| (e.0, e.1, e.2)).collect();
    let flip = cycles::reversed_edges(m, &probe);
    let mut oriented: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
    for (e, f) in directed.iter().zip(&flip) {
        let (a, b) = if *f { (e.1, e.0) } else { (e.0, e.1) };
        let slot = oriented.entry((a, b)).or_insert((0.0, 0.0));
        slot.0 += e.2;
        slot.1 = slot.1.max(e.3);
    }
    let dag: Vec<(usize, usize, f64)> = oriented
        .iter()
        .map(|((a, b), (w, _))| (*a, *b, *w))
        .collect();
    let layer = layering::network_simplex(m, &dag);
    let layer = {
        let prim: Vec<f64> = real.iter().map(|v| g.extents[*v].0).collect();
        let sec: Vec<f64> = real.iter().map(|v| g.extents[*v].1).collect();
        let order: Vec<f64> = real.iter().map(|v| g.seed[*v]).collect();
        fold::fold_layers(&layer, &prim, &sec, &order, sp.target_aspect, sp.margin)
    };
    let layer_count = layer.iter().copied().max().unwrap_or(0) + 1;

    // Proper layered graph: real nodes first, then one dummy per crossed layer.
    let mut layer_of: Vec<usize> = layer.clone();
    let mut is_dummy = vec![false; m];
    let mut seed_key: Vec<f64> = real.iter().map(|v| g.seed[*v]).collect();
    let mut tie: Vec<usize> = real.iter().map(|v| g.rank[*v]).collect();
    let mut segs: Vec<(usize, usize, f64)> = Vec::new();
    let mut boundary_label = vec![0.0_f64; layer_count];
    let mut boundary_tracks = vec![0usize; layer_count];
    let mut boundary_weight = vec![0.0_f64; layer_count];
    for ((a, b), (w, label)) in &oriented {
        let (la, lb) = (layer[*a], layer[*b]);
        let mut prev = *a;
        for l in (la + 1)..lb {
            let d = layer_of.len();
            layer_of.push(l);
            is_dummy.push(true);
            seed_key.push((seed_key[*a] + seed_key[*b]) / 2.0);
            tie.push(tie[*a]);
            segs.push((prev, d, *w));
            prev = d;
        }
        segs.push((prev, *b, *w));
        for l in la..lb {
            boundary_tracks[l] += w.sqrt().ceil() as usize;
            boundary_weight[l] += *w;
        }
        let at = la + (lb - la - 1) / 2;
        boundary_label[at] = boundary_label[at].max(*label);
    }
    let total = layer_of.len();

    // Starting orders: previous layout order, and a flow-first depth walk.
    let mut by_seed: Vec<Vec<usize>> = vec![Vec::new(); layer_count];
    for v in 0..total {
        by_seed[layer_of[v]].push(v);
    }
    for lane in &mut by_seed {
        lane.sort_by(|a, b| {
            seed_key[*a]
                .total_cmp(&seed_key[*b])
                .then(tie[*a].cmp(&tie[*b]))
                .then(a.cmp(b))
        });
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); total];
    let mut has_parent = vec![false; total];
    for (u, v, _) in &segs {
        children[*u].push(*v);
        has_parent[*v] = true;
    }
    let mut visit = vec![usize::MAX; total];
    let mut counter = 0;
    let mut roots: Vec<usize> = (0..total).filter(|v| !has_parent[*v]).collect();
    roots.sort_by(|a, b| seed_key[*a].total_cmp(&seed_key[*b]).then(a.cmp(b)));
    for root in roots {
        let mut stack = vec![root];
        while let Some(v) = stack.pop() {
            if visit[v] != usize::MAX {
                continue;
            }
            visit[v] = counter;
            counter += 1;
            for c in children[v].iter().rev() {
                stack.push(*c);
            }
        }
    }
    let mut by_walk = by_seed.clone();
    for lane in &mut by_walk {
        lane.sort_by_key(|v| (visit[*v], *v));
    }
    let lane_pull: Vec<f64> = (0..total)
        .map(|v| if v < m { g.pull[real[v]] } else { 0.0 })
        .collect();
    let (lanes, _) = crossings::minimise(vec![by_seed, by_walk], &segs, &layer_of, &lane_pull);

    // Secondary coordinates (Brandes-Koepf) with the real extents.
    let extent: Vec<f64> = (0..total)
        .map(|v| {
            if is_dummy[v] {
                DUMMY_EXTENT
            } else {
                g.extents[real[v]].1
            }
        })
        .collect();
    let sec = coords::assign(&coords::Layout {
        lanes: &lanes,
        segs: &segs,
        extent: &extent,
        dummy: &is_dummy,
        gap_real: sp.margin.max(sp.secondary_label + sp.margin * 0.5),
        gap_dummy: DUMMY_GAP,
    });

    // Primary coordinates: layers one after another, each as thick as its
    // largest box; the gap grows with the labels and parallel routes between.
    let mut thick = vec![0.0_f64; layer_count];
    for v in 0..m {
        thick[layer_of[v]] = thick[layer_of[v]].max(g.extents[real[v]].0);
    }
    let mut boundary_gap = vec![0.0_f64; layer_count];
    let mut start = vec![0.0_f64; layer_count];
    for l in 1..layer_count {
        // Every route in the channel needs its own track.
        let tracks = boundary_tracks[l - 1].min(MAX_TRACKS) as f64;
        let mut gap = sp.layer_gap.max(boundary_label[l - 1] + sp.margin);
        if tracks > 0.0 {
            gap = gap.max(sp.pack_gap + (tracks - 1.0) * sp.track);
        }
        if thick[l - 1] == 0.0 || thick[l] == 0.0 {
            gap = gap.min(sp.margin);
        }
        boundary_gap[l - 1] = gap;
        start[l] = start[l - 1] + thick[l - 1] + gap;
    }
    // Long edges that run between two neighbours of a lane need room there too.
    let mut lane_extra: Vec<(usize, usize, f64)> = Vec::new();
    for lane in &lanes {
        let (mut last, mut passing) = (None, 0usize);
        for &v in lane {
            if v >= m {
                passing += 1;
                continue;
            }
            if let (Some(a), true) = (last, passing > 0) {
                lane_extra.push((a, v, passing.min(MAX_TRACKS) as f64 * sp.track));
            }
            last = Some(v);
            passing = 0;
        }
    }
    let widen = if sp.variant.widen_bands {
        boundary_tracks
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .min(MAX_TRACKS) as f64
            * sp.track
    } else {
        0.0
    };
    let node_pull: Vec<f64> = real.iter().map(|v| g.pull[*v]).collect();
    let node_extents: Vec<(f64, f64)> = real.iter().map(|v| g.extents[*v]).collect();
    let geometry = bands::Layers {
        extents: &node_extents,
        layer_of: &layer_of[..m],
        sec: &sec[..m],
        start: &start,
        thick: &thick,
        boundary_gap: &boundary_gap,
        edges: &dag,
        pull: &node_pull,
        lane_extra: &lane_extra,
        node_gap: sp.node_gap,
        sec_gap: sp.node_gap.max(sp.secondary_label + sp.margin),
        band_gap: sp.layer_gap.max(sp.secondary_label + 2.0 * sp.margin) + widen,
    };
    // Wrapping is only tried for blocks clearly longer than wanted; every
    // candidate is judged on its real (compacted) size.
    let all = wrap::candidates(&start, &thick, &boundary_weight);
    let pick = pick_band(&all, &geometry, &boundary_weight, sp);
    let cells = bands::arrange_bands(&geometry, &all[pick]).0;
    let mut positions = Vec::with_capacity(m);
    let (mut max_p, mut max_s) = (0.0_f64, 0.0_f64);
    for c in &cells {
        max_p = max_p.max(c.prim + c.prim_ext);
        max_s = max_s.max(c.sec + c.sec_ext);
        positions.push((c.prim, c.sec));
    }
    (positions, (max_p, max_s))
}

/// Index of the band assignment to use: the engine's own pick (the unwrapped
/// drawing when clearly not too long, else the best score), moved by the variant.
fn pick_band(
    all: &[Vec<usize>],
    geometry: &bands::Layers,
    boundary_weight: &[f64],
    sp: &Spacing,
) -> usize {
    let last = all.len() - 1;
    let by_default = || {
        let mut best: Option<(f64, usize)> = None;
        for (k, band_of) in all.iter().enumerate() {
            let size = bands::arrange_bands(geometry, band_of).1;
            if k == 0 && size.0 < size.1 * sp.target_aspect * wrap::UNWRAPPED_LIMIT {
                return 0;
            }
            let s = wrap::score(band_of, size, boundary_weight, sp.target_aspect);
            if best.is_none_or(|(b, _)| s + 1e-9 < b) {
                best = Some((s, k));
            }
        }
        best.map_or(0, |b| b.1)
    };
    match sp.variant.bands {
        Bands::Single => 0,
        Bands::Auto => by_default(),
        Bands::Shift(d) => (by_default() as i64 + i64::from(d)).clamp(0, last as i64) as usize,
    }
}

#[cfg(test)]
mod tests;
