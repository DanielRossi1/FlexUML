//! Compaction of a layered drawing: removes the empty space the layering
//! leaves while keeping every margin.
//!
//! Three passes over the boxes, all in the abstract (primary, secondary)
//! frame. First the primary axis: every box slides toward the origin until a
//! box whose lane range overlaps it (or the label room of an edge to an
//! earlier layer) stops it. Then the same along the secondary axis. Finally a
//! few relaxation rounds move boxes toward the mean position of their
//! neighbours inside the room they have, which straightens edges without
//! growing the block. Boxes never pass each other.

/// A box of the drawing, relative to the block origin.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cell {
    pub prim: f64,
    pub sec: f64,
    pub prim_ext: f64,
    pub sec_ext: f64,
    pub layer: usize,
    pub band: usize,
}

pub(super) struct Rules<'a> {
    /// Oriented edges between cells `(from, to, weight)`.
    pub edges: &'a [(usize, usize, f64)],
    /// Per cell: pull toward the start (negative) or end (positive) of the
    /// secondary axis, standing for relationships to boxes outside the block.
    pub pull: &'a [f64],
    /// Extra secondary room for pairs of lane neighbours `(a, b, extra)`.
    pub pair_extra: &'a [(usize, usize, f64)],
    /// Distance needed between adjacent layers `l` and `l + 1`.
    pub layer_gap: &'a [f64],
    /// Distance between boxes that are not in adjacent layers.
    pub node_gap: f64,
    /// Distance between boxes along the secondary axis.
    pub sec_gap: f64,
}

fn overlap(a_lo: f64, a_hi: f64, b_lo: f64, b_hi: f64, inflate: f64) -> bool {
    a_lo < b_hi + inflate && b_lo < a_hi + inflate
}

pub(super) fn compact(cells: &mut [Cell], rules: &Rules) {
    primary(cells, rules);
    secondary(cells, rules);
    straighten(cells, rules);
}

fn gap_between(a: &Cell, b: &Cell, rules: &Rules) -> f64 {
    let (lo, hi) = if a.layer < b.layer { (a, b) } else { (b, a) };
    if hi.layer == lo.layer + 1 {
        rules
            .layer_gap
            .get(lo.layer)
            .copied()
            .unwrap_or(rules.node_gap)
            .max(rules.node_gap)
    } else {
        rules.node_gap
    }
}

fn primary(cells: &mut [Cell], rules: &Rules) {
    let n = cells.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| {
        (cells[*a].band, cells[*a].layer)
            .cmp(&(cells[*b].band, cells[*b].layer))
            .then(cells[*a].prim.total_cmp(&cells[*b].prim))
            .then(a.cmp(b))
    });
    let mut done = vec![false; n];
    let mut new = vec![0.0_f64; n];
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b, _) in rules.edges {
        if cells[a].band == cells[b].band && cells[a].layer < cells[b].layer {
            preds[b].push(a);
        } else if cells[a].band == cells[b].band && cells[b].layer < cells[a].layer {
            preds[a].push(b);
        }
    }
    for &i in &order {
        let ci = cells[i];
        let mut lo = 0.0_f64;
        for &j in order.iter().filter(|j| done[**j]) {
            let cj = cells[j];
            if cj.band != ci.band || cj.layer > ci.layer {
                continue;
            }
            let linked = preds[i].contains(&j);
            if linked
                || (cj.layer < ci.layer
                    && overlap(
                        cj.sec,
                        cj.sec + cj.sec_ext,
                        ci.sec,
                        ci.sec + ci.sec_ext,
                        rules.sec_gap,
                    ))
            {
                lo = lo.max(new[j] + cj.prim_ext + gap_between(&cj, &ci, rules));
            }
        }
        new[i] = lo;
        done[i] = true;
    }
    for i in 0..n {
        cells[i].prim = new[i];
    }
}

fn extra_between(rules: &Rules, a: usize, b: usize) -> f64 {
    rules
        .pair_extra
        .iter()
        .filter(|(x, y, _)| (*x, *y) == (a, b) || (*x, *y) == (b, a))
        .map(|e| e.2)
        .fold(0.0, f64::max)
}

fn secondary(cells: &mut [Cell], rules: &Rules) {
    let n = cells.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| {
        cells[*a]
            .sec
            .total_cmp(&cells[*b].sec)
            .then(cells[*a].prim.total_cmp(&cells[*b].prim))
            .then(a.cmp(b))
    });
    let mut new = vec![0.0_f64; n];
    for (k, &i) in order.iter().enumerate() {
        let ci = cells[i];
        let mut lo = 0.0_f64;
        for &j in &order[..k] {
            let cj = cells[j];
            if overlap(
                cj.prim,
                cj.prim + cj.prim_ext,
                ci.prim,
                ci.prim + ci.prim_ext,
                rules.node_gap,
            ) {
                lo = lo.max(new[j] + cj.sec_ext + rules.sec_gap + extra_between(rules, j, i));
            }
        }
        new[i] = lo;
    }
    for i in 0..n {
        cells[i].sec = new[i];
    }
}

fn straighten(cells: &mut [Cell], rules: &Rules) {
    let n = cells.len();
    let limit = cells
        .iter()
        .map(|c| c.sec + c.sec_ext)
        .fold(0.0_f64, f64::max);
    let mut nb: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for &(a, b, w) in rules.edges {
        if cells[a].band == cells[b].band {
            nb[a].push((b, w));
            nb[b].push((a, w));
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| cells[*a].sec.total_cmp(&cells[*b].sec).then(a.cmp(b)));
    for round in 0..6 {
        let seq: Vec<usize> = if round % 2 == 0 {
            order.clone()
        } else {
            order.iter().rev().copied().collect()
        };
        for i in seq {
            let ci = cells[i];
            let pull = rules.pull.get(i).copied().unwrap_or(0.0);
            if nb[i].is_empty() && pull == 0.0 {
                continue;
            }
            let ghost_at = if pull < 0.0 {
                ci.sec_ext / 2.0
            } else {
                limit - ci.sec_ext / 2.0
            };
            let wsum: f64 = nb[i].iter().map(|(_, w)| w).sum::<f64>() + pull.abs();
            let target = (nb[i]
                .iter()
                .map(|(j, w)| (cells[*j].sec + cells[*j].sec_ext / 2.0) * w)
                .sum::<f64>()
                + ghost_at * pull.abs())
                / wsum
                - ci.sec_ext / 2.0;
            let (mut lo, mut hi) = (0.0_f64, limit - ci.sec_ext);
            for (j, cj) in cells.iter().enumerate() {
                if j == i
                    || !overlap(
                        cj.prim,
                        cj.prim + cj.prim_ext,
                        ci.prim,
                        ci.prim + ci.prim_ext,
                        rules.node_gap,
                    )
                {
                    continue;
                }
                if cj.sec + cj.sec_ext / 2.0 <= ci.sec + ci.sec_ext / 2.0 {
                    lo = lo.max(cj.sec + cj.sec_ext + rules.sec_gap + extra_between(rules, j, i));
                } else {
                    hi = hi.min(cj.sec - rules.sec_gap - extra_between(rules, j, i) - ci.sec_ext);
                }
            }
            if lo <= hi {
                cells[i].sec = target.clamp(lo, hi);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(prim: f64, sec: f64, layer: usize) -> Cell {
        Cell {
            prim,
            sec,
            prim_ext: 100.0,
            sec_ext: 50.0,
            layer,
            band: 0,
        }
    }

    fn rules<'a>(edges: &'a [(usize, usize, f64)], gaps: &'a [f64]) -> Rules<'a> {
        Rules {
            edges,
            pull: &[],
            pair_extra: &[],
            layer_gap: gaps,
            node_gap: 24.0,
            sec_gap: 24.0,
        }
    }

    fn separated(cells: &[Cell], gap: f64) -> bool {
        for i in 0..cells.len() {
            for j in (i + 1)..cells.len() {
                let (a, b) = (cells[i], cells[j]);
                let p = a.prim + a.prim_ext + gap <= b.prim + 1e-6
                    || b.prim + b.prim_ext + gap <= a.prim + 1e-6;
                let s = a.sec + a.sec_ext + gap <= b.sec + 1e-6
                    || b.sec + b.sec_ext + gap <= a.sec + 1e-6;
                if !(p || s) {
                    return false;
                }
            }
        }
        true
    }

    #[test]
    fn empty_space_is_removed_and_margins_stay() {
        let mut cells = vec![
            cell(0.0, 0.0, 0),
            cell(500.0, 300.0, 1),
            cell(500.0, 700.0, 1),
        ];
        let edges = [(0, 1, 1.0), (0, 2, 1.0)];
        compact(&mut cells, &rules(&edges, &[60.0]));
        assert!(separated(&cells, 24.0));
        assert!(cells[1].prim < 500.0 && cells[2].sec < 700.0);
        assert!(cells[1].prim >= cells[0].prim + 100.0 + 60.0 - 1e-6);
    }

    #[test]
    fn boxes_never_swap_order_along_a_lane() {
        let mut cells = vec![cell(0.0, 0.0, 0), cell(0.0, 200.0, 0), cell(0.0, 400.0, 0)];
        compact(&mut cells, &rules(&[], &[60.0]));
        assert!(cells[0].sec < cells[1].sec && cells[1].sec < cells[2].sec);
        assert!(separated(&cells, 24.0));
    }
}
