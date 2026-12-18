//! Turns layer geometry into final box positions for one band assignment:
//! every band is compacted on its own, the bands are stacked along the
//! secondary axis, and odd bands run backwards (snake) so the end of a band
//! sits next to the start of the next one.

use std::collections::BTreeMap;

use super::compaction::{compact, Cell, Rules};

/// Geometry of the layered drawing before compaction.
pub(super) struct Layers<'a> {
    /// `(primary, secondary)` extent and layer of every box.
    pub extents: &'a [(f64, f64)],
    pub layer_of: &'a [usize],
    /// Secondary centre of every box (Brandes-Koepf) and of the dummy-free
    /// lane extents used for the band origin.
    pub sec: &'a [f64],
    /// Primary start and thickness of every layer.
    pub start: &'a [f64],
    pub thick: &'a [f64],
    pub boundary_gap: &'a [f64],
    /// Oriented edges between boxes.
    pub edges: &'a [(usize, usize, f64)],
    /// Pull toward the outside of the level (see `LevelGraph::pull`).
    pub pull: &'a [f64],
    /// Extra secondary room between two neighbours of a lane `(left, right, extra)`.
    pub lane_extra: &'a [(usize, usize, f64)],
    pub node_gap: f64,
    pub sec_gap: f64,
    pub band_gap: f64,
}

/// Cells (boxes with their final position) and the block size.
pub(super) fn arrange_bands(l: &Layers, band_of_layer: &[usize]) -> (Vec<Cell>, (f64, f64)) {
    let m = l.extents.len();
    let bands = band_of_layer.iter().copied().max().unwrap_or(0) + 1;
    let first_layer: Vec<usize> = (0..bands)
        .map(|b| band_of_layer.iter().position(|x| *x == b).unwrap_or(0))
        .collect();
    let mut band_lo = vec![f64::INFINITY; bands];
    for v in 0..m {
        let b = band_of_layer[l.layer_of[v]];
        band_lo[b] = band_lo[b].min(l.sec[v] - l.extents[v].1 / 2.0);
    }
    let mut cells: Vec<Cell> = (0..m)
        .map(|v| {
            let (pe, se) = l.extents[v];
            let layer = l.layer_of[v];
            let band = band_of_layer[layer];
            Cell {
                prim: l.start[layer] - l.start[first_layer[band]] + (l.thick[layer] - pe) / 2.0,
                sec: l.sec[v] - se / 2.0 - band_lo[band],
                prim_ext: pe,
                sec_ext: se,
                layer,
                band,
            }
        })
        .collect();
    let mut band_height = vec![0.0_f64; bands];
    for (b, height) in band_height.iter_mut().enumerate() {
        let members: Vec<usize> = (0..m).filter(|v| cells[*v].band == b).collect();
        let slot: BTreeMap<usize, usize> =
            members.iter().enumerate().map(|(i, v)| (*v, i)).collect();
        let local: Vec<(usize, usize, f64)> = l
            .edges
            .iter()
            .filter_map(|(x, y, w)| Some((*slot.get(x)?, *slot.get(y)?, *w)))
            .collect();
        let local_extra: Vec<(usize, usize, f64)> = l
            .lane_extra
            .iter()
            .filter_map(|(x, y, e)| Some((*slot.get(x)?, *slot.get(y)?, *e)))
            .collect();
        let local_pull: Vec<f64> = members.iter().map(|v| l.pull[*v]).collect();
        let mut part: Vec<Cell> = members.iter().map(|v| cells[*v]).collect();
        compact(
            &mut part,
            &Rules {
                edges: &local,
                pull: &local_pull,
                pair_extra: &local_extra,
                layer_gap: l.boundary_gap,
                node_gap: l.node_gap,
                sec_gap: l.sec_gap,
            },
        );
        *height = part.iter().map(|c| c.sec + c.sec_ext).fold(0.0, f64::max);
        for (v, c) in members.iter().zip(part) {
            cells[*v] = c;
        }
    }
    let mut offset = 0.0;
    for (b, height) in band_height.iter().enumerate() {
        for c in cells.iter_mut().filter(|c| c.band == b) {
            c.sec += offset;
        }
        offset += height + l.band_gap;
    }
    let width = cells
        .iter()
        .map(|c| c.prim + c.prim_ext)
        .fold(0.0_f64, f64::max);
    for c in cells.iter_mut().filter(|c| c.band % 2 == 1) {
        c.prim = width - c.prim - c.prim_ext;
    }
    let height = cells
        .iter()
        .map(|c| c.sec + c.sec_ext)
        .fold(0.0_f64, f64::max);
    (cells, (width, height))
}
