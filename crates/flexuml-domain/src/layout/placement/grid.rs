//! Compact placement of a large level: boxes sit in the cells of a grid and a
//! seeded simulated annealing moves and swaps them to shorten the edges and
//! avoid crossings.
//!
//! A layered drawing of a dense class diagram strings related boxes across
//! many layers. In a grid every box can sit next to its partners in both
//! directions. The general element of a hierarchy is kept in an earlier row
//! (primary axis) than its specializations, and specializations of the same
//! element are pulled together. The search is sequential and uses a fixed
//! seed, so the result does not depend on the machine's thread count.

use super::{Edge, LevelGraph, Spacing};

/// Smallest number of elements for which grid placements are tried at all.
pub(in crate::layout) const MIN_NODES: usize = 20;
/// Largest number of elements for which they are.
pub(in crate::layout) const MAX_NODES: usize = 400;
/// Smallest number of connected boxes of one level placed in a grid.
pub(super) const MIN_LEVEL: usize = 6;
/// Price of a crossing, in average cell pitches of edge length.
const CROSSING: f64 = 2.5;
/// Price of a hierarchy edge that does not go to a later row, in pitches.
const UPSIDE_DOWN: f64 = 30.0;
/// Price of a straight edge per box it would have to go around, in pitches.
const THROUGH: f64 = 2.0;
/// Attraction between specializations of one element (weight of a virtual
/// edge, shared among the pairs).
const SIBLING: f64 = 0.35;
/// Cells offered per box.
const SLACK: f64 = 1.25;
/// Annealing moves per box, and the segment pair tests one search may spend:
/// a move tests the links of one or two boxes against all the others, so the
/// moves a level can afford fall off smoothly as it grows.
const MOVES_PER_NODE: usize = 4000;
const PAIR_BUDGET: usize = 400_000_000;

/// xorshift64*: a tiny deterministic generator (no external crates).
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub(super) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// An edge of the search, between local box numbers.
struct Link {
    a: usize,
    b: usize,
    weight: f64,
    /// `b` specializes `a`.
    hierarchy: bool,
    /// Drawn (virtual sibling attractions only shorten).
    drawn: bool,
}

struct State {
    /// Cell `(layer, slot)` of every box.
    at: Vec<(usize, usize)>,
    /// Box in every cell, `usize::MAX` when free.
    cell: Vec<usize>,
    slots: usize,
    pitch: (f64, f64),
    /// Cells of the two ends of every link, kept current by `swap`.
    seg: Vec<[i32; 4]>,
    /// The drawn links are the first `drawn` ones.
    drawn: usize,
    ends: Vec<(usize, usize)>,
    incident: Vec<Vec<usize>>,
}

impl State {
    fn point(&self, v: usize) -> (f64, f64) {
        (
            self.at[v].0 as f64 * self.pitch.0,
            self.at[v].1 as f64 * self.pitch.1,
        )
    }

    fn set(&mut self, v: usize, to: (usize, usize)) {
        self.at[v] = to;
        self.cell[to.0 * self.slots + to.1] = v;
    }

    /// Exchanges the content of the cell of `v` and cell `to`.
    fn swap(&mut self, v: usize, to: (usize, usize)) {
        let from = self.at[v];
        let other = self.cell[to.0 * self.slots + to.1];
        self.cell[from.0 * self.slots + from.1] = usize::MAX;
        self.set(v, to);
        self.refresh(v);
        if other != usize::MAX {
            self.set(other, from);
            self.refresh(other);
        }
    }

    fn refresh(&mut self, v: usize) {
        for &i in &self.incident[v] {
            let (a, b) = self.ends[i];
            let (p, q) = (self.at[a], self.at[b]);
            self.seg[i] = [p.0 as i32, p.1 as i32, q.0 as i32, q.1 as i32];
        }
    }

    fn length(&self, link: &Link) -> f64 {
        let (p, q) = (self.point(link.a), self.point(link.b));
        link.weight * ((p.0 - q.0).abs() + (p.1 - q.1).abs())
    }

    /// Price of one link without its crossings.
    fn own(&self, link: &Link) -> f64 {
        let unit = (self.pitch.0 + self.pitch.1) / 2.0;
        let mut cost = self.length(link);
        if !link.drawn {
            return cost;
        }
        let (a, b) = (self.at[link.a], self.at[link.b]);
        if link.hierarchy && b.0 <= a.0 {
            cost += UPSIDE_DOWN * unit;
        }
        let between = if a.0 == b.0 {
            (a.1.min(b.1) + 1..a.1.max(b.1))
                .filter(|s| self.cell[a.0 * self.slots + s] != usize::MAX)
                .count()
        } else if a.1 == b.1 {
            (a.0.min(b.0) + 1..a.0.max(b.0))
                .filter(|l| self.cell[l * self.slots + a.1] != usize::MAX)
                .count()
        } else {
            0
        };
        cost + THROUGH * unit * between as f64
    }

    /// True when the segments of two links without a shared box cross.
    fn cross(&self, i: usize, j: usize) -> bool {
        let [ax, ay, bx, by] = self.seg[i];
        let [cx, cy, dx, dy] = self.seg[j];
        // Segments whose boxes only touch cannot cross properly.
        if ax.max(bx) <= cx.min(dx)
            || cx.max(dx) <= ax.min(bx)
            || ay.max(by) <= cy.min(dy)
            || cy.max(dy) <= ay.min(by)
        {
            return false;
        }
        let side = |px: i32, py: i32, qx: i32, qy: i32, rx: i32, ry: i32| {
            ((qx - px) * (ry - py) - (qy - py) * (rx - px)).signum()
        };
        side(ax, ay, bx, by, cx, cy) * side(ax, ay, bx, by, dx, dy) < 0
            && side(cx, cy, dx, dy, ax, ay) * side(cx, cy, dx, dy, bx, by) < 0
    }

    /// Price of the links in `touched` (flagged in `mark`), crossings between
    /// two of them counted once.
    fn partial(&self, links: &[Link], touched: &[usize], mark: &[bool]) -> f64 {
        let unit = (self.pitch.0 + self.pitch.1) / 2.0;
        let mut cost = 0.0;
        for &i in touched {
            let x = &links[i];
            cost += self.own(x);
            if !x.drawn {
                continue;
            }
            // Segments meeting in a shared box only touch there, so
            // `cross` rejects them by itself.
            let crossings = (0..self.drawn)
                .filter(|&j| (!mark[j] || j > i) && self.cross(i, j))
                .count();
            cost += CROSSING * unit * crossings as f64;
        }
        cost
    }

    fn total(&self, links: &[Link]) -> f64 {
        let all: Vec<usize> = (0..links.len()).collect();
        self.partial(links, &all, &vec![true; links.len()])
    }
}

fn links(edges: &[Edge], local: &[usize]) -> Vec<Link> {
    let mut out: Vec<Link> = edges
        .iter()
        .map(|e| Link {
            a: local[e.from],
            b: local[e.to],
            weight: e.weight,
            hierarchy: e.hierarchy,
            drawn: true,
        })
        .collect();
    let mut children: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for l in out.iter().filter(|l| l.hierarchy) {
        children.entry(l.a).or_default().push(l.b);
    }
    for list in children.values() {
        let n = list.len();
        for i in 0..n {
            for j in (i + 1)..n {
                out.push(Link {
                    a: list[i],
                    b: list[j],
                    weight: SIBLING * 2.0 / n as f64,
                    hierarchy: false,
                    drawn: false,
                });
            }
        }
    }
    out
}

/// Breadth-first order from the best connected boxes, so partners start close.
fn start_order(n: usize, links: &[Link], rank: &[usize]) -> Vec<usize> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for l in links.iter().filter(|l| l.drawn) {
        adj[l.a].push(l.b);
        adj[l.b].push(l.a);
    }
    let mut roots: Vec<usize> = (0..n).collect();
    roots.sort_by_key(|v| (std::cmp::Reverse(adj[*v].len()), rank[*v]));
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for root in roots {
        if seen[root] {
            continue;
        }
        seen[root] = true;
        let mut head = order.len();
        order.push(root);
        while head < order.len() {
            let v = order[head];
            head += 1;
            for &u in &adj[v] {
                if !seen[u] {
                    seen[u] = true;
                    order.push(u);
                }
            }
        }
    }
    order
}

/// Grid of `(layers, slots)` whose drawing has `aspect` (primary over
/// secondary) with room for `n` boxes.
fn shape(n: usize, pitch: (f64, f64), aspect: f64) -> (usize, usize) {
    let cells = (n as f64 * SLACK).ceil();
    let layers = (cells * aspect * pitch.1 / pitch.0).sqrt().round().max(2.0) as usize;
    let slots = (cells / layers as f64).ceil().max(2.0) as usize;
    (layers, slots)
}

/// Top-left `(primary, secondary)` of the boxes `real` of level `g` in a grid
/// with a primary / secondary ratio near `aspect`, and the size of the block.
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
    let links = links(edges, &local);
    let prim: Vec<f64> = real.iter().map(|v| g.extents[*v].0).collect();
    let sec: Vec<f64> = real.iter().map(|v| g.extents[*v].1).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let channel = sp.pack_gap + 4.0 * sp.track;
    let pitch = (mean(&prim) + channel, mean(&sec) + channel);
    let (layers, slots) = shape(n, pitch, aspect);

    let mut state = State {
        at: vec![(0, 0); n],
        cell: vec![usize::MAX; layers * slots],
        slots,
        pitch,
        seg: vec![[0; 4]; links.len()],
        drawn: edges.len(),
        ends: links.iter().map(|l| (l.a, l.b)).collect(),
        incident: vec![Vec::new(); n],
    };
    for (i, l) in links.iter().enumerate() {
        state.incident[l.a].push(i);
        state.incident[l.b].push(i);
    }
    let rank: Vec<usize> = real.iter().map(|v| g.rank[*v]).collect();
    for (i, v) in start_order(n, &links, &rank).into_iter().enumerate() {
        let layer = i / slots;
        let slot = if layer % 2 == 0 {
            i % slots
        } else {
            slots - 1 - i % slots
        };
        state.set(v, (layer, slot));
    }
    let incident = state.incident.clone();
    for v in 0..n {
        state.refresh(v);
    }

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let unit = (pitch.0 + pitch.1) / 2.0;
    let per_move = 4 * edges.len() * links.len() / n.max(1);
    let moves = (MOVES_PER_NODE * n).min(PAIR_BUDGET / per_move.max(1));
    let (hot, cold) = (6.0 * unit, 0.05 * unit);
    let cooling = (cold / hot).powf(1.0 / moves as f64);
    let mut temperature = hot;
    let mut mark = vec![false; links.len()];
    let mut touched = Vec::new();
    let mut current = state.total(&links);
    let (mut best, mut best_at) = (current, state.at.clone());
    for _ in 0..moves {
        temperature *= cooling;
        let v = rng.below(n);
        // Mostly jump next to a partner, sometimes anywhere.
        let to = if rng.below(3) > 0 && !incident[v].is_empty() {
            let l = &links[incident[v][rng.below(incident[v].len())]];
            let near = state.at[if l.a == v { l.b } else { l.a }];
            (
                (near.0 + rng.below(3)).saturating_sub(1).min(layers - 1),
                (near.1 + rng.below(5)).saturating_sub(2).min(slots - 1),
            )
        } else {
            (rng.below(layers), rng.below(slots))
        };
        if to == state.at[v] {
            continue;
        }
        let other = state.cell[to.0 * slots + to.1];
        touched.clear();
        let second = if other == usize::MAX {
            &[][..]
        } else {
            &incident[other][..]
        };
        for &i in incident[v].iter().chain(second) {
            if !mark[i] {
                mark[i] = true;
                touched.push(i);
            }
        }
        let from = state.at[v];
        let before = state.partial(&links, &touched, &mark);
        state.swap(v, to);
        let delta = state.partial(&links, &touched, &mark) - before;
        if delta <= 0.0 || rng.unit() < (-delta / temperature).exp() {
            current += delta;
            if current < best - 1e-6 {
                best = current;
                best_at.clone_from(&state.at);
            }
        } else {
            state.swap(v, from);
        }
        for &i in &touched {
            mark[i] = false;
        }
    }
    coordinates(sp, &best_at, (layers, slots), &prim, &sec, &links, edges)
}

/// Real positions of the cells: every row and column is as thick as its
/// largest box, the channels grow with the routes and labels they carry.
fn coordinates(
    sp: &Spacing,
    at: &[(usize, usize)],
    (layers, slots): (usize, usize),
    prim: &[f64],
    sec: &[f64],
    links: &[Link],
    edges: &[Edge],
) -> (Vec<(f64, f64)>, (f64, f64)) {
    let axis = |count: usize, index: &dyn Fn(usize) -> usize, extent: &[f64], primary: bool| {
        let mut thick = vec![0.0_f64; count];
        for (v, e) in extent.iter().enumerate() {
            thick[index(v)] = thick[index(v)].max(*e);
        }
        let label = edges.iter().map(|e| e.label).fold(0.0_f64, f64::max);
        let mut start = vec![0.0_f64; count];
        let mut offset = 0.0;
        for i in 0..count {
            start[i] = offset;
            if thick[i] == 0.0 {
                continue;
            }
            // Routes turning in the channel after `i`: those of the boxes on
            // either side of it that leave their line.
            let lanes = links
                .iter()
                .filter(|l| l.drawn)
                .filter(|l| {
                    let (a, b) = (index(l.a), index(l.b));
                    a.min(b) <= i && a.max(b) > i
                })
                .count();
            let other = (layers * slots / count).max(1) as f64;
            let tracks = (lanes as f64 / other.sqrt()).ceil().min(8.0);
            let mut gap = sp.pack_gap + tracks * sp.track;
            if primary {
                gap = gap.max(label + sp.margin);
            } else {
                gap = gap.max(sp.secondary_label + sp.margin);
            }
            offset += thick[i] + gap;
        }
        (start, thick)
    };
    let (ps, pt) = axis(layers, &|v| at[v].0, prim, true);
    let (ss, st) = axis(slots, &|v| at[v].1, sec, false);
    let mut size = (0.0_f64, 0.0_f64);
    let positions = (0..at.len())
        .map(|v| {
            let (l, s) = at[v];
            let p = ps[l] + (pt[l] - prim[v]) / 2.0;
            let q = ss[s] + (st[s] - sec[v]) / 2.0;
            size = (size.0.max(p + prim[v]), size.1.max(q + sec[v]));
            (p, q)
        })
        .collect();
    (positions, size)
}
