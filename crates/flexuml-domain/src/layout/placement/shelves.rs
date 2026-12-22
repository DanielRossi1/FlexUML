//! Placement of a few boxes of very different sizes (the packages of a level):
//! columns of stacked boxes, each column as wide as its widest box, so no box
//! reserves the room of a larger one in another column. A seeded annealing
//! searches the column of every box and its place in it for short edges, few
//! crossings, hierarchies reading forward and a compact block of the wanted
//! shape.

use super::grid::Rng;
use super::{Edge, LevelGraph, Spacing};

const MOVES: usize = 40_000;

/// Price of a crossing, of an edge against the hierarchy, of empty area and of
/// a wrong shape, in mean box sides of edge length.
const CROSSING: f64 = 1.5;
const BACKWARD: f64 = 0.5;
const AREA: f64 = 6.0;
const SHAPE: f64 = 6.0;

struct Problem {
    /// `(primary, secondary)` extent of every box.
    size: Vec<(f64, f64)>,
    /// `(from, to, weight, hierarchy)`.
    edges: Vec<(usize, usize, f64, bool)>,
    gap: (f64, f64),
    aspect: f64,
}

impl Problem {
    /// Top-left of every box for `columns` (along the primary axis), and the
    /// size of the block. Columns are centred on the secondary axis.
    fn positions(&self, columns: &[Vec<usize>]) -> (Vec<(f64, f64)>, (f64, f64)) {
        let height = |c: &[usize]| -> f64 {
            c.iter().map(|v| self.size[*v].1).sum::<f64>()
                + self.gap.1 * c.len().saturating_sub(1) as f64
        };
        let tallest = columns.iter().map(|c| height(c)).fold(0.0, f64::max);
        let mut out = vec![(0.0, 0.0); self.size.len()];
        let mut p = 0.0;
        for column in columns.iter().filter(|c| !c.is_empty()) {
            let width = column.iter().map(|v| self.size[*v].0).fold(0.0, f64::max);
            let mut s = (tallest - height(column)) / 2.0;
            for &v in column {
                out[v] = (p + (width - self.size[v].0) / 2.0, s);
                s += self.size[v].1 + self.gap.1;
            }
            p += width + self.gap.0;
        }
        (out, ((p - self.gap.0).max(1.0), tallest.max(1.0)))
    }

    fn cost(&self, columns: &[Vec<usize>]) -> f64 {
        let (at, size) = self.positions(columns);
        let n = self.size.len() as f64;
        let area: f64 = self.size.iter().map(|s| s.0 * s.1).sum();
        let unit = (area / n).sqrt().max(1.0);
        let centre = |v: usize| {
            (
                at[v].0 + self.size[v].0 / 2.0,
                at[v].1 + self.size[v].1 / 2.0,
            )
        };
        let total: f64 = self.edges.iter().map(|e| e.2).sum::<f64>().max(1.0);
        let mut cost = 0.0;
        for (i, &(a, b, w, hierarchy)) in self.edges.iter().enumerate() {
            let (p, q) = (centre(a), centre(b));
            cost += w * ((p.0 - q.0).abs() + (p.1 - q.1).abs()) / unit;
            if hierarchy && q.0 < p.0 {
                cost += BACKWARD * w;
            }
            for &(c, d, v, _) in &self.edges[i + 1..] {
                if a == c || a == d || b == c || b == d {
                    continue;
                }
                let side = |x: (f64, f64), y: (f64, f64), z: (f64, f64)| {
                    (y.0 - x.0) * (z.1 - x.1) - (y.1 - x.1) * (z.0 - x.0)
                };
                let (r, s) = (centre(c), centre(d));
                if side(p, q, r) * side(p, q, s) < 0.0 && side(r, s, p) * side(r, s, q) < 0.0 {
                    cost += CROSSING * (w * v).sqrt();
                }
            }
        }
        let shape = (size.0 / size.1 / self.aspect).ln().abs();
        let empty = (size.0 * size.1 / area.max(1.0) - 1.0).max(0.0);
        cost + total / n * (AREA * empty + SHAPE * shape)
    }
}

/// Top-left `(primary, secondary)` of the boxes `real` of level `g` and the
/// size of the block, with a wanted primary / secondary ratio of `aspect`.
pub(super) fn arrange(
    g: &LevelGraph,
    sp: &Spacing,
    real: &[usize],
    edges: &[Edge],
    aspect: f64,
) -> (Vec<(f64, f64)>, (f64, f64)) {
    let n = real.len();
    let mut local = vec![usize::MAX; g.extents.len()];
    for (i, v) in real.iter().enumerate() {
        local[*v] = i;
    }
    let lanes = sp.pack_gap + 8.0 * sp.track;
    let label = edges.iter().map(|e| e.label).fold(0.0_f64, f64::max);
    let problem = Problem {
        size: real.iter().map(|v| g.extents[*v]).collect(),
        edges: edges
            .iter()
            .map(|e| (local[e.from], local[e.to], e.weight, e.hierarchy))
            .collect(),
        gap: (lanes.max(label + sp.margin), lanes),
        aspect,
    };
    let count = (n as f64).sqrt().ceil() as usize + 1;
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|v| g.rank[real[*v]]);
    for (i, v) in order.into_iter().enumerate() {
        columns[i % count].push(v);
    }
    let mut rng = Rng::new(0x5851_F42D_4C95_7F2D);
    let mut current = problem.cost(&columns);
    let (mut best, mut best_columns) = (current, columns.clone());
    let (hot, cold) = (current.max(1.0) / 10.0, current.max(1.0) / 10_000.0);
    let cooling = (cold / hot).powf(1.0 / MOVES as f64);
    let mut temperature = hot;
    for _ in 0..MOVES {
        temperature *= cooling;
        let mut next = columns.clone();
        let v = rng.below(n);
        let Some((c, i)) = next
            .iter()
            .enumerate()
            .find_map(|(c, list)| list.iter().position(|u| *u == v).map(|i| (c, i)))
        else {
            continue;
        };
        if rng.below(2) == 0 {
            next[c].remove(i);
            let to = rng.below(count);
            let at = rng.below(next[to].len() + 1);
            next[to].insert(at, v);
        } else {
            let u = rng.below(n);
            for list in &mut next {
                for slot in list.iter_mut() {
                    if *slot == v {
                        *slot = u;
                    } else if *slot == u {
                        *slot = v;
                    }
                }
            }
        }
        let cost = problem.cost(&next);
        if cost <= current || rng.unit() < ((current - cost) / temperature).exp() {
            columns = next;
            current = cost;
            if cost < best - 1e-9 {
                best = cost;
                best_columns.clone_from(&columns);
            }
        }
    }
    problem.positions(&best_columns)
}
