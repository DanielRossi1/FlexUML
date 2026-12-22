//! Joint placement of packages and their content.
//!
//! Arranging every package on its own and then the packages as opaque boxes
//! sends the relationships between packages the long way round: a class with
//! outside partners ends up deep inside its package, or on the far side of it.
//! Here one seeded annealing owns both levels and judges them by the ends the
//! relationships really have: a box moves between the cells of its package's
//! grid, a package is mirrored or turned as a whole, and the packages move
//! between columns of stacked packages.
//!
//! The search is sequential, seeded and bounded by counted work, never by
//! time, so the result does not depend on the machine.

use super::grid::Rng;

/// Segment pair tests one search may spend.
const WORK: u64 = 180_000_000;
const MAX_MOVES: usize = 400_000;
/// Temperatures the search starts and ends with.
const HOT: f64 = 16.0;
const COLD: f64 = 0.05;
/// Moves between two exact prices of the running state.
const RESYNC: usize = 256;
/// Price of a crossing, in mean cell pitches of edge length.
const CROSSING: f64 = 4.0;
/// Price of a hierarchy edge that does not go to a later position, inside a
/// package and between two.
const UPSIDE_DOWN_INNER: f64 = 30.0;
const UPSIDE_DOWN_OUTER: f64 = 3.0;
/// Price per box a straight edge would have to go around, and per foreign
/// package it runs across.
const THROUGH: f64 = 2.0;
const ACROSS: f64 = 1.0;
/// Attraction between specializations of one element.
const SIBLING: f64 = 0.35;
/// Price of empty area and of a wrong shape, per edge of a package.
const AREA: f64 = 1.5;
const SHAPE: f64 = 6.0;
/// Cells offered per box of a package.
const SLACK: f64 = 1.7;

/// One package (or a box of the top level standing alone).
pub(in crate::layout) struct Group {
    /// `(primary, secondary)` extent of every box inside.
    pub boxes: Vec<(f64, f64)>,
    /// Room between the package border and its content: before and after, on
    /// each axis.
    pub before: (f64, f64),
    pub after: (f64, f64),
    pub min: (f64, f64),
}

/// A relationship between the boxes `a` and `b`, numbered through all groups.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Link {
    pub a: usize,
    pub b: usize,
    /// `b` specializes `a`.
    pub hierarchy: bool,
}

pub(in crate::layout) struct Placed {
    /// Top-left and size of every group.
    pub groups: Vec<((f64, f64), (f64, f64))>,
    /// Top-left of every box.
    pub boxes: Vec<(f64, f64)>,
    /// How bad the search finds this placement (lower is better).
    pub price: f64,
}

#[derive(Clone)]
struct Grid {
    layers: usize,
    slots: usize,
}

#[derive(Clone)]
struct State {
    grids: Vec<Grid>,
    /// Cell `(layer, slot)` of every box inside its group.
    at: Vec<(usize, usize)>,
    columns: Vec<Vec<usize>>,
}

struct Problem {
    group_of: Vec<usize>,
    first: Vec<usize>,
    count: Vec<usize>,
    size: Vec<(f64, f64)>,
    pitch: Vec<(f64, f64)>,
    before: Vec<(f64, f64)>,
    after: Vec<(f64, f64)>,
    min: Vec<(f64, f64)>,
    /// The drawn ones come first.
    links: Vec<Spring>,
    drawn: usize,
    incident: Vec<Vec<usize>>,
    gap: (f64, f64),
    unit: f64,
    aspect: f64,
}

/// Positions of one state, kept current.
struct Layout {
    /// Top-left and size of every group.
    group: Vec<((f64, f64), (f64, f64))>,
    centre: Vec<(f64, f64)>,
    /// Both ends of every link, `[x0, y0, x1, y1]`.
    seg: Vec<[f64; 4]>,
    /// Bounds of every segment as `[left, top, -right, -bottom]`: the pairs
    /// whose bounds miss each other are passed over without a branch each.
    bounds: Vec<[f32; 4]>,
    /// Area and shape price.
    frame: f64,
}

impl Problem {
    fn extent(&self, s: &State, g: usize) -> (f64, f64) {
        let grid = &s.grids[g];
        let side = |cells: usize, pitch: f64, before: f64, after: f64, min: f64| {
            (cells as f64 * pitch + before + after).max(min)
        };
        (
            side(
                grid.layers,
                self.pitch[g].0,
                self.before[g].0,
                self.after[g].0,
                self.min[g].0,
            ),
            side(
                grid.slots,
                self.pitch[g].1,
                self.before[g].1,
                self.after[g].1,
                self.min[g].1,
            ),
        )
    }

    fn centre(&self, s: &State, layout: &Layout, v: usize) -> (f64, f64) {
        let g = self.group_of[v];
        let origin = layout.group[g].0;
        (
            origin.0 + self.before[g].0 + (s.at[v].0 as f64 + 0.5) * self.pitch[g].0,
            origin.1 + self.before[g].1 + (s.at[v].1 as f64 + 0.5) * self.pitch[g].1,
        )
    }

    /// Positions of the groups for the columns of `s`, sizes taken from
    /// `extent`, and the size of the block.
    fn shelve(
        &self,
        columns: &[Vec<usize>],
        extent: &[(f64, f64)],
    ) -> (Vec<(f64, f64)>, (f64, f64)) {
        let height = |c: &[usize]| -> f64 {
            c.iter().map(|g| extent[*g].1).sum::<f64>()
                + self.gap.1 * c.len().saturating_sub(1) as f64
        };
        let tallest = columns.iter().map(|c| height(c)).fold(0.0, f64::max);
        let mut out = vec![(0.0, 0.0); extent.len()];
        let mut p = 0.0;
        for column in columns.iter().filter(|c| !c.is_empty()) {
            let width = column.iter().map(|g| extent[*g].0).fold(0.0, f64::max);
            let mut s = (tallest - height(column)) / 2.0;
            for &g in column {
                out[g] = (p + (width - extent[g].0) / 2.0, s);
                s += extent[g].1 + self.gap.1;
            }
            p += width + self.gap.0;
        }
        (out, ((p - self.gap.0).max(1.0), tallest.max(1.0)))
    }

    fn layout(&self, s: &State) -> Layout {
        let extent: Vec<(f64, f64)> = (0..s.grids.len()).map(|g| self.extent(s, g)).collect();
        let (at, size) = self.shelve(&s.columns, &extent);
        let area: f64 = extent.iter().map(|e| e.0 * e.1).sum();
        let shape = (size.0 / size.1 / self.aspect).ln().abs();
        let empty = (size.0 * size.1 / area.max(1.0) - 1.0).max(0.0);
        let per_group = self.drawn as f64 / extent.len().max(1) as f64;
        let mut layout = Layout {
            group: at.into_iter().zip(extent).collect(),
            centre: Vec::new(),
            seg: Vec::new(),
            bounds: Vec::new(),
            frame: per_group * (AREA * empty + SHAPE * shape),
        };
        layout.centre = (0..self.size.len())
            .map(|v| self.centre(s, &layout, v))
            .collect();
        layout.seg = (0..self.links.len())
            .map(|i| self.segment(&layout.centre, i))
            .collect();
        layout.bounds = layout.seg.iter().map(bounds).collect();
        layout
    }

    fn segment(&self, centre: &[(f64, f64)], i: usize) -> [f64; 4] {
        let (p, q) = (centre[self.links[i].0], centre[self.links[i].1]);
        [p.0, p.1, q.0, q.1]
    }

    /// Price of one link without its crossings.
    fn own(&self, s: &State, layout: &Layout, occupied: &[Vec<bool>], i: usize) -> f64 {
        let (a, b, w, hierarchy, drawn) = self.links[i];
        let (p, q) = (layout.centre[a], layout.centre[b]);
        let mut cost = w * ((p.0 - q.0).abs() + (p.1 - q.1).abs()) / self.unit;
        if !drawn {
            return cost;
        }
        let (ga, gb) = (self.group_of[a], self.group_of[b]);
        if ga == gb {
            let (x, y) = (s.at[a], s.at[b]);
            if hierarchy && y.0 <= x.0 {
                cost += UPSIDE_DOWN_INNER;
            }
            let slots = s.grids[ga].slots;
            let used = &occupied[ga];
            let between = if x.0 == y.0 {
                (x.1.min(y.1) + 1..x.1.max(y.1))
                    .filter(|c| used[x.0 * slots + c])
                    .count()
            } else if x.1 == y.1 {
                (x.0.min(y.0) + 1..x.0.max(y.0))
                    .filter(|l| used[l * slots + x.1])
                    .count()
            } else {
                0
            };
            return cost + THROUGH * between as f64;
        }
        if hierarchy && q.0 <= p.0 {
            cost += UPSIDE_DOWN_OUTER;
        }
        let across = layout
            .group
            .iter()
            .enumerate()
            .filter(|(g, (at, size))| {
                *g != ga
                    && *g != gb
                    && self.count[*g] > 1
                    && meets(p, q, *at, (at.0 + size.0, at.1 + size.1))
            })
            .count();
        cost + ACROSS * across as f64
    }

    /// Price of the links in `touched` (flagged in `mark`), crossings between
    /// two of them counted once.
    fn partial(
        &self,
        s: &State,
        layout: &Layout,
        occupied: &[Vec<bool>],
        touched: &[usize],
        mark: &[bool],
    ) -> f64 {
        let mut cost = 0.0;
        for &i in touched {
            cost += self.own(s, layout, occupied, i);
            if i >= self.drawn {
                continue;
            }
            let x = layout.seg[i];
            let [left, top, right, bottom] = layout.bounds[i];
            let reach = [-right, -bottom, -left, -top];
            let mut crossings = 0;
            for (j, other) in layout.bounds[..self.drawn].iter().enumerate() {
                let near = (other[0] < reach[0])
                    & (other[1] < reach[1])
                    & (other[2] < reach[2])
                    & (other[3] < reach[3]);
                if near && (!mark[j] || j > i) && cross(&x, &layout.seg[j]) {
                    crossings += 1;
                }
            }
            cost += CROSSING * crossings as f64;
        }
        cost
    }

    fn occupied(&self, s: &State) -> Vec<Vec<bool>> {
        s.grids
            .iter()
            .enumerate()
            .map(|(g, grid)| {
                let mut used = vec![false; grid.layers * grid.slots];
                for v in self.first[g]..self.first[g] + self.count[g] {
                    used[s.at[v].0 * grid.slots + s.at[v].1] = true;
                }
                used
            })
            .collect()
    }

    /// Price of a whole state.
    fn total(&self, s: &State) -> (f64, Layout, Vec<Vec<bool>>) {
        let layout = self.layout(s);
        let occupied = self.occupied(s);
        let all: Vec<usize> = (0..self.links.len()).collect();
        let cost =
            layout.frame + self.partial(s, &layout, &occupied, &all, &vec![true; self.links.len()]);
        (cost, layout, occupied)
    }
}

fn bounds(seg: &[f64; 4]) -> [f32; 4] {
    let [ax, ay, bx, by] = *seg;
    [
        ax.min(bx) as f32,
        ay.min(by) as f32,
        -ax.max(bx) as f32,
        -ay.max(by) as f32,
    ]
}

/// True when two segments cross properly (ones that only touch, as those
/// sharing a box do, are rejected).
fn cross(x: &[f64; 4], y: &[f64; 4]) -> bool {
    let [ax, ay, bx, by] = *x;
    let [cx, cy, dx, dy] = *y;
    let side = |px: f64, py: f64, qx: f64, qy: f64, rx: f64, ry: f64| {
        (qx - px) * (ry - py) - (qy - py) * (rx - px)
    };
    side(ax, ay, bx, by, cx, cy) * side(ax, ay, bx, by, dx, dy) < 0.0
        && side(cx, cy, dx, dy, ax, ay) * side(cx, cy, dx, dy, bx, by) < 0.0
}

/// True when segment `p`-`q` passes through the box from `lo` to `hi`.
fn meets(p: (f64, f64), q: (f64, f64), lo: (f64, f64), hi: (f64, f64)) -> bool {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (from, delta, low, high) in [(p.0, q.0 - p.0, lo.0, hi.0), (p.1, q.1 - p.1, lo.1, hi.1)] {
        if delta.abs() < 1e-9 {
            if from <= low || from >= high {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - from) / delta, (high - from) / delta);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    t0 < t1
}

/// Grid of a group of `n` boxes with a primary / secondary ratio near `aspect`.
fn shape(n: usize, pitch: (f64, f64), aspect: f64) -> Grid {
    if n <= 1 {
        return Grid {
            layers: 1,
            slots: 1,
        };
    }
    let cells = (n as f64 * SLACK).ceil();
    let layers = ((cells * aspect * pitch.1 / pitch.0).sqrt().round() as usize).clamp(1, n);
    let slots = (cells as usize).div_ceil(layers).max(1);
    Grid { layers, slots }
}

/// `(a, b, weight, hierarchy, drawn)`.
type Spring = (usize, usize, f64, bool, bool);

fn links(boxes: usize, input: &[Link]) -> (Vec<Spring>, usize) {
    let mut out: Vec<Spring> = input
        .iter()
        .filter(|l| l.a != l.b)
        .map(|l| (l.a, l.b, 1.0, l.hierarchy, true))
        .collect();
    let drawn = out.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); boxes];
    for l in input.iter().filter(|l| l.hierarchy && l.a != l.b) {
        children[l.a].push(l.b);
    }
    for list in &children {
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                let weight = SIBLING * 2.0 / list.len() as f64;
                out.push((*a, *b, weight, false, false));
            }
        }
    }
    (out, drawn)
}

/// A move of the search.
enum Move {
    /// Box `v` to a cell of its group (swapping with the box there).
    Cell(usize, (usize, usize)),
    /// Mirror the content of a group along the primary or secondary axis.
    Mirror(usize, bool),
    Turn(usize),
    /// Group to a place in a column.
    Shelve(usize, usize, usize),
    Swap(usize, usize),
}

fn apply(p: &Problem, s: &mut State, m: &Move) {
    let members = |g: usize| p.first[g]..p.first[g] + p.count[g];
    match *m {
        Move::Cell(v, to) => {
            let from = s.at[v];
            if let Some(u) = members(p.group_of[v]).find(|u| s.at[*u] == to) {
                s.at[u] = from;
            }
            s.at[v] = to;
        }
        Move::Mirror(g, primary) => {
            for v in members(g) {
                if primary {
                    s.at[v].0 = s.grids[g].layers - 1 - s.at[v].0;
                } else {
                    s.at[v].1 = s.grids[g].slots - 1 - s.at[v].1;
                }
            }
        }
        Move::Turn(g) => {
            let grid = &mut s.grids[g];
            std::mem::swap(&mut grid.layers, &mut grid.slots);
            for v in members(g) {
                s.at[v] = (s.at[v].1, s.at[v].0);
            }
        }
        Move::Shelve(g, column, place) => {
            for list in &mut s.columns {
                list.retain(|u| *u != g);
            }
            let list = &mut s.columns[column];
            list.insert(place.min(list.len()), g);
        }
        Move::Swap(a, b) => {
            for slot in s.columns.iter_mut().flatten() {
                if *slot == a {
                    *slot = b;
                } else if *slot == b {
                    *slot = a;
                }
            }
        }
    }
}

/// Places the `groups` and their boxes so that the `input` relationships are
/// short and cross little, with a primary / secondary ratio near `aspect`.
/// `gap` separates packages, `channel` boxes. `seed` picks the search.
pub(in crate::layout) fn arrange(
    groups: &[Group],
    input: &[Link],
    gap: (f64, f64),
    channel: (f64, f64),
    aspect: f64,
    seed: u64,
) -> Placed {
    let mut group_of = Vec::new();
    let mut first = Vec::new();
    let mut size = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        first.push(size.len());
        for b in &group.boxes {
            group_of.push(g);
            size.push(*b);
        }
    }
    let count: Vec<usize> = groups.iter().map(|g| g.boxes.len()).collect();
    let pitch: Vec<(f64, f64)> = groups
        .iter()
        .map(|g| {
            let n = g.boxes.len().max(1) as f64;
            (
                g.boxes.iter().map(|b| b.0).sum::<f64>() / n + channel.0,
                g.boxes.iter().map(|b| b.1).sum::<f64>() / n + channel.1,
            )
        })
        .collect();
    let (links, drawn) = links(size.len(), input);
    let mut incident = vec![Vec::new(); size.len()];
    for (i, l) in links.iter().enumerate() {
        incident[l.0].push(i);
        incident[l.1].push(i);
    }
    let boxes = size.len().max(1) as f64;
    let unit =
        size.iter().map(|s| s.0 + s.1).sum::<f64>() / (2.0 * boxes) + (channel.0 + channel.1) / 2.0;
    let problem = Problem {
        group_of,
        first,
        count,
        size,
        pitch,
        before: groups.iter().map(|g| g.before).collect(),
        after: groups.iter().map(|g| g.after).collect(),
        min: groups.iter().map(|g| g.min).collect(),
        links,
        drawn,
        incident,
        gap,
        unit,
        aspect,
    };
    let mut state = search(&problem, seed);
    let price = polish(&problem, &mut state, channel);
    Placed {
        price,
        ..place(&problem, &state, channel)
    }
}

fn search(p: &Problem, seed: u64) -> State {
    let n = p.count.len();
    let grids: Vec<Grid> = (0..n)
        .map(|g| shape(p.count[g], p.pitch[g], p.aspect))
        .collect();
    let mut at = vec![(0, 0); p.size.len()];
    for (g, grid) in grids.iter().enumerate() {
        for i in 0..p.count[g] {
            at[p.first[g] + i] = (i / grid.slots, i % grid.slots);
        }
    }
    let columns_count = (n as f64).sqrt().ceil() as usize + 1;
    let mut columns = vec![Vec::new(); columns_count];
    for g in 0..n {
        columns[g % columns_count].push(g);
    }
    let mut state = State { grids, at, columns };

    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15 ^ seed.wrapping_mul(0x5851_F42D_4C95_7F2D));
    let (mut current, mut layout, mut occupied) = p.total(&state);
    let (mut best, mut best_state) = (current, state.clone());
    let (hot, cold) = (HOT, COLD);
    let full = (p.drawn * p.drawn / 2 + p.links.len() * n) as u64 + 1;
    let mut work = 0u64;
    let mut mark = vec![false; p.links.len()];
    let mut touched = Vec::new();
    let mut temperature = hot;
    for step in 0..MAX_MOVES {
        if work >= WORK {
            break;
        }
        if step % 64 == 0 {
            let done = (work as f64 / WORK as f64).max(step as f64 / MAX_MOVES as f64);
            temperature = hot * (cold / hot).powf(done);
        }
        let choice = rng.below(100);
        let movement = if choice < 88 {
            let v = rng.below(p.size.len());
            let g = p.group_of[v];
            let grid = &state.grids[g];
            let to = if rng.below(3) > 0 && !p.incident[v].is_empty() {
                // Next to a partner: the cell of this group closest to it.
                let l = p.links[p.incident[v][rng.below(p.incident[v].len())]];
                let near = layout.centre[if l.0 == v { l.1 } else { l.0 }];
                let origin = layout.group[g].0;
                let cell = |x: f64, start: f64, pitch: f64, cells: usize, jitter: usize| {
                    let c = ((x - start) / pitch - 0.5).round().max(0.0) as usize;
                    (c.min(cells - 1) + jitter).saturating_sub(1).min(cells - 1)
                };
                (
                    cell(
                        near.0,
                        origin.0 + p.before[g].0,
                        p.pitch[g].0,
                        grid.layers,
                        rng.below(3),
                    ),
                    cell(
                        near.1,
                        origin.1 + p.before[g].1,
                        p.pitch[g].1,
                        grid.slots,
                        rng.below(3),
                    ),
                )
            } else {
                (rng.below(grid.layers), rng.below(grid.slots))
            };
            if to == state.at[v] {
                work += 16;
                continue;
            }
            Move::Cell(v, to)
        } else if choice < 91 {
            Move::Mirror(rng.below(n), rng.below(2) == 0)
        } else if choice < 93 {
            Move::Turn(rng.below(n))
        } else if choice < 97 {
            let column = rng.below(columns_count);
            Move::Shelve(
                rng.below(n),
                column,
                rng.below(state.columns[column].len() + 1),
            )
        } else {
            Move::Swap(rng.below(n), rng.below(n))
        };
        let accept =
            |delta: f64, rng: &mut Rng| delta <= 0.0 || rng.unit() < (-delta / temperature).exp();
        if let Move::Cell(v, to) = movement {
            let g = p.group_of[v];
            let other = (p.first[g]..p.first[g] + p.count[g]).find(|u| state.at[*u] == to);
            touched.clear();
            let second = other.map_or(&[][..], |u| &p.incident[u][..]);
            for &i in p.incident[v].iter().chain(second) {
                if !mark[i] {
                    mark[i] = true;
                    touched.push(i);
                }
            }
            work += 2 * (touched.len() * p.drawn) as u64 + 16;
            let from = state.at[v];
            let slots = state.grids[g].slots;
            let before = p.partial(&state, &layout, &occupied, &touched, &mark);
            apply(p, &mut state, &movement);
            let shift = |state: &State, layout: &mut Layout, occupied: &mut Vec<Vec<bool>>| {
                for u in std::iter::once(v).chain(other) {
                    layout.centre[u] = p.centre(state, layout, u);
                }
                for u in std::iter::once(v).chain(other) {
                    for &i in &p.incident[u] {
                        layout.seg[i] = p.segment(&layout.centre, i);
                        layout.bounds[i] = bounds(&layout.seg[i]);
                    }
                }
                for cell in [from, to] {
                    occupied[g][cell.0 * slots + cell.1] = false;
                }
                for u in std::iter::once(v).chain(other) {
                    occupied[g][state.at[u].0 * slots + state.at[u].1] = true;
                }
            };
            shift(&state, &mut layout, &mut occupied);
            let delta = p.partial(&state, &layout, &occupied, &touched, &mark) - before;
            if accept(delta, &mut rng) {
                current += delta;
            } else {
                apply(p, &mut state, &Move::Cell(v, from));
                shift(&state, &mut layout, &mut occupied);
            }
            for &i in &touched {
                mark[i] = false;
            }
        } else {
            let mut next = state.clone();
            apply(p, &mut next, &movement);
            work += full;
            let (cost, next_layout, next_occupied) = p.total(&next);
            if accept(cost - current, &mut rng) {
                state = next;
                layout = next_layout;
                occupied = next_occupied;
                current = cost;
            }
        }
        // The penalty for boxes in the way also changes for links a move
        // does not touch: the running price is corrected now and then, and
        // only corrected prices compete.
        if step % RESYNC == RESYNC - 1 {
            current = p.total(&state).0;
            work += full;
            if current < best - 1e-6 {
                best = current;
                best_state = state.clone();
            }
        }
    }
    best_state
}

/// Price of a state as it will really be drawn: straight links between the
/// boxes where `place` puts them, their crossings and the boxes they run
/// through.
fn drawn_price(p: &Problem, s: &State, channel: (f64, f64)) -> f64 {
    let placed = place(p, s, channel);
    let centre: Vec<(f64, f64)> = placed
        .boxes
        .iter()
        .zip(&p.size)
        .map(|(at, size)| (at.0 + size.0 / 2.0, at.1 + size.1 / 2.0))
        .collect();
    let seg: Vec<[f64; 4]> = (0..p.drawn).map(|i| p.segment(&centre, i)).collect();
    let mut cost = 0.0;
    for (i, &(a, b, w, hierarchy, drawn)) in p.links.iter().enumerate() {
        let (u, v) = (centre[a], centre[b]);
        cost += w * ((u.0 - v.0).abs() + (u.1 - v.1).abs()) / p.unit;
        if !drawn {
            continue;
        }
        if hierarchy && v.0 <= u.0 + 1.0 {
            cost += if p.group_of[a] == p.group_of[b] {
                UPSIDE_DOWN_INNER
            } else {
                UPSIDE_DOWN_OUTER
            };
        }
        let through = placed
            .boxes
            .iter()
            .zip(&p.size)
            .enumerate()
            .filter(|(n, (at, size))| {
                *n != a && *n != b && meets(u, v, **at, (at.0 + size.0, at.1 + size.1))
            })
            .count();
        cost += THROUGH * through as f64;
        let crossings = seg[i + 1..].iter().filter(|y| cross(&seg[i], y)).count();
        cost += CROSSING * crossings as f64;
    }
    let area: f64 = placed.groups.iter().map(|g| g.1 .0 * g.1 .1).sum();
    let (width, height) = placed.groups.iter().fold((1.0_f64, 1.0_f64), |b, g| {
        (b.0.max(g.0 .0 + g.1 .0), b.1.max(g.0 .1 + g.1 .1))
    });
    let shape = (width / height / p.aspect).ln().abs();
    let empty = (width * height / area.max(1.0) - 1.0).max(0.0);
    let per_group = p.drawn as f64 / p.count.len().max(1) as f64;
    cost + per_group * (AREA * empty + SHAPE * shape)
}

/// Passes of the final descent.
const POLISH_PASSES: usize = 4;

/// Steepest first improvements on the real geometry: the search prices boxes
/// on an even grid, the drawing closes its gaps.
/// Returns the price reached.
fn polish(p: &Problem, s: &mut State, channel: (f64, f64)) -> f64 {
    let groups = p.count.len();
    let mut best = drawn_price(p, s, channel);
    for _ in 0..POLISH_PASSES {
        let mut improved = false;
        let mut tries = Vec::new();
        for g in 0..groups {
            tries.push(Move::Mirror(g, true));
            tries.push(Move::Mirror(g, false));
            tries.push(Move::Turn(g));
            for h in g + 1..groups {
                tries.push(Move::Swap(g, h));
            }
            for (column, list) in s.columns.iter().enumerate() {
                for place in 0..=list.len() {
                    tries.push(Move::Shelve(g, column, place));
                }
            }
        }
        for v in 0..p.size.len() {
            let grid = &s.grids[p.group_of[v]];
            for layer in 0..grid.layers {
                for slot in 0..grid.slots {
                    tries.push(Move::Cell(v, (layer, slot)));
                }
            }
        }
        for m in &tries {
            // A turned group has other cells than when the move was listed.
            if let Move::Cell(v, to) = *m {
                let grid = &s.grids[p.group_of[v]];
                if s.at[v] == to || to.0 >= grid.layers || to.1 >= grid.slots {
                    continue;
                }
            }
            let mut next = s.clone();
            apply(p, &mut next, m);
            let price = drawn_price(p, &next, channel);
            if price < best - 1e-6 {
                best = price;
                *s = next;
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    best
}

/// Real positions: every row and column of a package is as thick as its
/// largest box, empty ones vanish, and the channels grow with the routes
/// that pass them.
fn place(p: &Problem, s: &State, channel: (f64, f64)) -> Placed {
    let mut boxes = vec![(0.0, 0.0); p.size.len()];
    let mut extent = Vec::with_capacity(p.count.len());
    for g in 0..p.count.len() {
        let members = p.first[g]..p.first[g] + p.count[g];
        let axis = |primary: bool| {
            let cells = if primary {
                s.grids[g].layers
            } else {
                s.grids[g].slots
            };
            let index = |v: usize| if primary { s.at[v].0 } else { s.at[v].1 };
            let mut thick = vec![0.0_f64; cells];
            for v in members.clone() {
                let e = if primary { p.size[v].0 } else { p.size[v].1 };
                thick[index(v)] = thick[index(v)].max(e);
            }
            let gap = if primary { channel.0 } else { channel.1 };
            let mut start = vec![0.0_f64; cells];
            let mut offset = 0.0;
            for i in 0..cells {
                start[i] = offset;
                if thick[i] > 0.0 {
                    offset += thick[i] + gap;
                }
            }
            (start, thick, (offset - gap).max(0.0))
        };
        let (ps, pt, width) = axis(true);
        let (ss, st, height) = axis(false);
        let size = (
            (width + p.before[g].0 + p.after[g].0).max(p.min[g].0),
            (height + p.before[g].1 + p.after[g].1).max(p.min[g].1),
        );
        for v in members {
            let (l, c) = s.at[v];
            boxes[v] = (
                p.before[g].0 + ps[l] + (pt[l] - p.size[v].0) / 2.0,
                p.before[g].1 + ss[c] + (st[c] - p.size[v].1) / 2.0,
            );
        }
        extent.push(size);
    }
    let (at, _) = p.shelve(&s.columns, &extent);
    for (v, b) in boxes.iter_mut().enumerate() {
        let origin = at[p.group_of[v]];
        *b = (origin.0 + b.0, origin.1 + b.1);
    }
    Placed {
        groups: at.into_iter().zip(extent).collect(),
        boxes,
        price: 0.0,
    }
}
