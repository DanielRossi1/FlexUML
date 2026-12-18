//! Coordinate assignment along the lanes: Brandes and Koepf (2001) with
//! variable node sizes.
//!
//! Four vertical alignments (up/down x left/right) are compacted
//! independently, aligned to the narrowest one and combined with the average
//! of their two median values. Long edges (chains of dummy nodes) are kept
//! straight in preference to short ones. Nodes keep their separation, which
//! is derived from their real extents.

use std::collections::HashSet;

/// Input: the ordered `lanes`, the segments joining adjacent lanes and the
/// extent of every node along the lane axis.
pub(super) struct Layout<'a> {
    pub lanes: &'a [Vec<usize>],
    pub segs: &'a [(usize, usize, f64)],
    pub extent: &'a [f64],
    pub dummy: &'a [bool],
    /// Gap between two real nodes / when a dummy is involved.
    pub gap_real: f64,
    pub gap_dummy: f64,
}

impl Layout<'_> {
    fn sep(&self, a: usize, b: usize) -> f64 {
        let gap = if self.dummy[a] || self.dummy[b] {
            self.gap_dummy
        } else {
            self.gap_real
        };
        (self.extent[a] + self.extent[b]) / 2.0 + gap
    }
}

fn type1_conflicts(l: &Layout, pos: &[usize], ups: &[Vec<usize>]) -> HashSet<(usize, usize)> {
    let mut conflicts = HashSet::new();
    for li in 1..l.lanes.len() {
        let (prev, next) = (&l.lanes[li - 1], &l.lanes[li]);
        let (mut k0, mut start) = (0usize, 0usize);
        for (l1, &v) in next.iter().enumerate() {
            let inner = if l.dummy[v] {
                ups[v].iter().copied().find(|u| l.dummy[*u])
            } else {
                None
            };
            if l1 + 1 == next.len() || inner.is_some() {
                let k1 = inner.map_or(prev.len().saturating_sub(1), |u| pos[u]);
                for &u in &next[start..=l1] {
                    for &w in &ups[u] {
                        if (pos[w] < k0 || pos[w] > k1) && !(l.dummy[u] && l.dummy[w]) {
                            conflicts.insert((w.min(u), w.max(u)));
                        }
                    }
                }
                start = l1 + 1;
                k0 = k1;
            }
        }
    }
    conflicts
}

/// One of the four layouts. `lanes` are already mirrored as needed and
/// `preds[v]` are the neighbours of `v` in the previous lane.
fn one(
    l: &Layout,
    lanes: &[Vec<usize>],
    preds: &[Vec<usize>],
    conflicts: &HashSet<(usize, usize)>,
) -> Vec<f64> {
    let n = l.extent.len();
    let mut pos = vec![0usize; n];
    for lane in lanes {
        for (i, v) in lane.iter().enumerate() {
            pos[*v] = i;
        }
    }
    let mut root: Vec<usize> = (0..n).collect();
    let mut align: Vec<usize> = (0..n).collect();
    for lane in lanes {
        let mut r: i64 = -1;
        for &v in lane {
            let mut ws = preds[v].clone();
            if ws.is_empty() {
                continue;
            }
            ws.sort_by_key(|w| pos[*w]);
            let d = ws.len();
            let mids: Vec<usize> = if d % 2 == 1 {
                vec![d / 2]
            } else {
                vec![d / 2 - 1, d / 2]
            };
            for m in mids {
                let w = ws[m];
                if align[v] == v && r < pos[w] as i64 && !conflicts.contains(&(w.min(v), w.max(v)))
                {
                    align[w] = v;
                    root[v] = root[w];
                    align[v] = root[v];
                    r = pos[w] as i64;
                }
            }
        }
    }

    let mut x = vec![f64::NAN; n];
    let mut sink: Vec<usize> = (0..n).collect();
    let mut shift = vec![f64::INFINITY; n];
    let lane_of: Vec<usize> = {
        let mut lo = vec![0usize; n];
        for (li, lane) in lanes.iter().enumerate() {
            for v in lane {
                lo[*v] = li;
            }
        }
        lo
    };
    for &v in lanes.iter().flatten() {
        if root[v] == v && x[v].is_nan() {
            place_block(
                l, lanes, &lane_of, &pos, &root, &align, &mut x, &mut sink, &mut shift, v,
            );
        }
    }
    let mut out = vec![0.0; n];
    for v in 0..n {
        out[v] = x[root[v]];
        let s = shift[sink[root[v]]];
        if s < f64::INFINITY {
            out[v] += s;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn place_block(
    l: &Layout,
    lanes: &[Vec<usize>],
    lane_of: &[usize],
    pos: &[usize],
    root: &[usize],
    align: &[usize],
    x: &mut Vec<f64>,
    sink: &mut Vec<usize>,
    shift: &mut Vec<f64>,
    v: usize,
) {
    if !x[v].is_nan() {
        return;
    }
    x[v] = 0.0;
    let mut w = v;
    loop {
        if pos[w] > 0 {
            let pred = lanes[lane_of[w]][pos[w] - 1];
            let u = root[pred];
            place_block(l, lanes, lane_of, pos, root, align, x, sink, shift, u);
            if sink[v] == v {
                sink[v] = sink[u];
            }
            let sep = l.sep(pred, w);
            if sink[v] != sink[u] {
                let s = x[v] - x[u] - sep;
                shift[sink[u]] = shift[sink[u]].min(s);
            } else {
                x[v] = x[v].max(x[u] + sep);
            }
        }
        w = align[w];
        if w == v {
            break;
        }
    }
}

/// Position of every node's centre along the lane axis (smallest is 0).
pub(super) fn assign(l: &Layout) -> Vec<f64> {
    let n = l.extent.len();
    let mut pos = vec![0usize; n];
    for lane in l.lanes {
        for (i, v) in lane.iter().enumerate() {
            pos[*v] = i;
        }
    }
    let mut ups: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut downs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v, _) in l.segs {
        downs[u].push(v);
        ups[v].push(u);
    }
    let conflicts = type1_conflicts(l, &pos, &ups);
    let mut layouts: Vec<Vec<f64>> = Vec::with_capacity(4);
    for vertical_up in [false, true] {
        for right in [false, true] {
            let mut lanes: Vec<Vec<usize>> = l.lanes.to_vec();
            if vertical_up {
                lanes.reverse();
            }
            if right {
                for lane in &mut lanes {
                    lane.reverse();
                }
            }
            let preds = if vertical_up { &downs } else { &ups };
            let mut xs = one(l, &lanes, preds, &conflicts);
            if right {
                for x in &mut xs {
                    *x = -*x;
                }
            }
            layouts.push(xs);
        }
    }
    let span = |xs: &Vec<f64>| -> (f64, f64) {
        let lo = (0..n)
            .map(|v| xs[v] - l.extent[v] / 2.0)
            .fold(f64::INFINITY, f64::min);
        let hi = (0..n)
            .map(|v| xs[v] + l.extent[v] / 2.0)
            .fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    };
    let narrowest = (0..4)
        .min_by(|a, b| {
            let (sa, sb) = (span(&layouts[*a]), span(&layouts[*b]));
            (sa.1 - sa.0).total_cmp(&(sb.1 - sb.0)).then(a.cmp(b))
        })
        .unwrap_or(0);
    let target = span(&layouts[narrowest]);
    for (i, xs) in layouts.iter_mut().enumerate() {
        let s = span(xs);
        let delta = if i % 2 == 0 {
            target.0 - s.0
        } else {
            target.1 - s.1
        };
        for x in xs.iter_mut() {
            *x += delta;
        }
    }
    let mut out = vec![0.0; n];
    for v in 0..n {
        let mut vals: Vec<f64> = layouts.iter().map(|xs| xs[v]).collect();
        vals.sort_by(|a, b| a.total_cmp(b));
        out[v] = (vals[1] + vals[2]) / 2.0;
    }
    let lo = (0..n)
        .map(|v| out[v] - l.extent[v] / 2.0)
        .fold(f64::INFINITY, f64::min);
    if lo.is_finite() {
        for x in &mut out {
            *x -= lo;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout_of(
        lanes: Vec<Vec<usize>>,
        segs: Vec<(usize, usize, f64)>,
        extent: Vec<f64>,
    ) -> Vec<f64> {
        let dummy = vec![false; extent.len()];
        assign(&Layout {
            lanes: &lanes,
            segs: &segs,
            extent: &extent,
            dummy: &dummy,
            gap_real: 24.0,
            gap_dummy: 16.0,
        })
    }

    fn no_overlap(lanes: &[Vec<usize>], xs: &[f64], extent: &[f64], gap: f64) -> bool {
        lanes.iter().all(|lane| {
            lane.windows(2).all(|w| {
                xs[w[1]] - extent[w[1]] / 2.0 >= xs[w[0]] + extent[w[0]] / 2.0 + gap - 1e-6
            })
        })
    }

    #[test]
    fn nodes_with_different_sizes_do_not_overlap() {
        let lanes = vec![vec![0, 1, 2], vec![3, 4], vec![5, 6, 7]];
        let segs = vec![
            (0, 3, 1.0),
            (1, 3, 1.0),
            (2, 4, 1.0),
            (3, 5, 1.0),
            (3, 6, 1.0),
            (4, 7, 1.0),
        ];
        let extent = vec![100.0, 40.0, 220.0, 60.0, 300.0, 80.0, 30.0, 120.0];
        let xs = layout_of(lanes.clone(), segs, extent.clone());
        assert!(no_overlap(&lanes, &xs, &extent, 24.0));
        assert!(xs.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn a_straight_chain_is_aligned() {
        let lanes = vec![vec![0], vec![1], vec![2]];
        let xs = layout_of(
            lanes,
            vec![(0, 1, 1.0), (1, 2, 1.0)],
            vec![100.0, 60.0, 100.0],
        );
        assert!((xs[0] - xs[1]).abs() < 1e-6 && (xs[1] - xs[2]).abs() < 1e-6);
    }

    #[test]
    fn a_parent_sits_between_its_two_children() {
        let lanes = vec![vec![0], vec![1, 2]];
        let xs = layout_of(
            lanes,
            vec![(0, 1, 1.0), (0, 2, 1.0)],
            vec![50.0, 50.0, 50.0],
        );
        assert!((xs[0] - (xs[1] + xs[2]) / 2.0).abs() < 1e-6);
    }
}
