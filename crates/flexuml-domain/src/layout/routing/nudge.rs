//! Ordering and nudging of segments that share a corridor.
//!
//! Segments of different routes that run parallel closer than the edge-edge
//! margin form a cluster. The members of a cluster are put in an order that
//! avoids crossings (a route that turns toward lower coordinates at both ends
//! goes first; the corner positions break ties so that nested bends do not
//! cross) and then spaced evenly around their common line, inside the free
//! channel between the obstacles. Segments that cannot move (outside the
//! batch, or touching a port) stay put and the others are pushed away.

use super::ports::Polys;
use super::scene::Scene;
use super::search::simplify;
use super::*;

/// Distance kept from an obstacle outline.
const CHANNEL_EDGE: f64 = 0.3;
/// Shortest leg left next to a moved segment (terminal stubs keep more).
const MIN_LEG: f64 = 4.0;
const MIN_STUB: f64 = 10.0;
/// Passes over the whole diagram.
const PASSES: usize = 4;

struct Seg {
    rel: usize,
    /// Index of the first point of the segment in its polyline.
    i: usize,
    horiz: bool,
    /// Coordinate across the segment (y of a horizontal one).
    c: f64,
    lo: f64,
    hi: f64,
    movable: bool,
    key: (f64, f64),
}

fn sign(value: f64) -> f64 {
    if value < -0.01 {
        -1.0
    } else if value > 0.01 {
        1.0
    } else {
        0.0
    }
}

fn collect(polys: &Polys, movable: &[bool]) -> Vec<Seg> {
    let mut out = Vec::new();
    for (rel, poly) in polys.iter().enumerate() {
        let Some(p) = poly else { continue };
        let n = p.len();
        for i in 0..n.saturating_sub(1) {
            let (a, b) = (p[i], p[i + 1]);
            let horiz = (a.y - b.y).abs() < 0.01 && (a.x - b.x).abs() >= 0.5;
            let vert = (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() >= 0.5;
            if !horiz && !vert {
                continue;
            }
            let inner = i >= 1 && i + 2 < n;
            let mut key = (0.0, 0.0);
            if inner {
                // Direction of the legs before and after, across the segment.
                let across = |q: Point, r: Point| if horiz { q.y - r.y } else { q.x - r.x };
                let (s_start, s_end) = (sign(across(p[i - 1], a)), sign(across(p[i + 2], b)));
                let along = |q: Point| if horiz { q.x } else { q.y };
                let (low_s, low_at, high_s, high_at) = if along(a) < along(b) {
                    (s_start, along(a), s_end, along(b))
                } else {
                    (s_end, along(b), s_start, along(a))
                };
                key = (low_s + high_s, low_s * low_at - high_s * high_at);
            }
            let (c, lo, hi) = if horiz {
                (a.y, a.x.min(b.x), a.x.max(b.x))
            } else {
                (a.x, a.y.min(b.y), a.y.max(b.y))
            };
            out.push(Seg {
                rel,
                i,
                horiz,
                c,
                lo,
                hi,
                movable: movable[rel] && inner,
                key,
            });
        }
    }
    out
}

/// Longest piece of `[lo, hi]` left after removing the `cuts`.
fn longest_left(lo: f64, hi: f64, cuts: &[(f64, f64)]) -> f64 {
    let mut pieces = vec![(lo, hi)];
    for (c0, c1) in cuts {
        pieces = pieces
            .into_iter()
            .flat_map(|(a, b)| {
                if *c1 <= a || *c0 >= b {
                    return vec![(a, b)];
                }
                let mut out = Vec::new();
                if *c0 > a {
                    out.push((a, *c0));
                }
                if *c1 < b {
                    out.push((*c1, b));
                }
                out
            })
            .collect();
    }
    pieces.iter().map(|(a, b)| b - a).fold(0.0, f64::max)
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

pub(super) fn nudge(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    movable: &[bool],
    options: &LayoutOptions,
) {
    for _ in 0..PASSES {
        if !pass(scene, ends, polys, movable, options) {
            break;
        }
    }
}

fn pass(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    movable: &[bool],
    options: &LayoutOptions,
) -> bool {
    let segs = collect(polys, movable);
    let threshold = options.edge_edge + 0.3;
    let n = segs.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let mut involved = vec![false; n];
    for a in 0..n {
        for b in (a + 1)..n {
            let (x, y) = (&segs[a], &segs[b]);
            if x.horiz != y.horiz
                || x.rel == y.rel
                || !(x.movable || y.movable)
                || (x.c - y.c).abs() >= threshold
                || scene.mates.is(x.rel, y.rel)
                || x.hi.min(y.hi) - x.lo.max(y.lo) <= 2.0
            {
                continue;
            }
            let mut cuts = Vec::new();
            if let (Some(p), Some(q)) = (ends[x.rel], ends[y.rel]) {
                for e in [p.0, p.1] {
                    if (e == q.0 || e == q.1) && cuts.len() < 2 {
                        let zone = scene.rects[e].inflate(scene.node_edge);
                        let (across, along) = if x.horiz {
                            ((zone.y, zone.bottom()), (zone.x, zone.right()))
                        } else {
                            ((zone.x, zone.right()), (zone.y, zone.bottom()))
                        };
                        if x.c > across.0 && x.c < across.1 {
                            cuts.push(along);
                        }
                    }
                }
            }
            if longest_left(x.lo.max(y.lo), x.hi.min(y.hi), &cuts) <= 2.0 {
                continue;
            }
            involved[a] = true;
            involved[b] = true;
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent[rb.max(ra)] = ra.min(rb);
            }
        }
    }
    let mut clusters: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (index, _) in involved.iter().enumerate().filter(|(_, flag)| **flag) {
        {
            let root = find(&mut parent, index);
            clusters.entry(root).or_default().push(index);
        }
    }
    let mut changed = false;
    for members in clusters.values() {
        let list: Vec<&Seg> = members.iter().map(|m| &segs[*m]).collect();
        if solve(scene, ends, polys, &list, options) {
            changed = true;
        }
    }
    changed
}

/// Legs shorter than this between two parallel segments are jogs: the
/// segments are joined into one.
const JOG: f64 = 2.0;

/// Joins the parallel segments on both sides of a tiny leg that a move left
/// behind, keeping the first and last points (the ports) in place.
fn collapse_jogs(points: &mut [Point]) {
    let n = points.len();
    for j in 1..n.saturating_sub(3) {
        let (a, b) = (points[j], points[j + 1]);
        let vertical = (a.x - b.x).abs() < 0.01;
        let horizontal = (a.y - b.y).abs() < 0.01;
        let length = segment_length(a, b);
        if length < 0.01 || length >= JOG || !(vertical || horizontal) {
            continue;
        }
        if j + 3 < n {
            let (c, d) = (points[j + 1], points[j + 2]);
            if vertical && (c.y - d.y).abs() < 0.01 {
                points[j + 1].y = a.y;
                points[j + 2].y = a.y;
            } else if horizontal && (c.x - d.x).abs() < 0.01 {
                points[j + 1].x = a.x;
                points[j + 2].x = a.x;
            }
        }
    }
}

/// Free interval across one segment: the nearest obstacle outlines beside
/// it along its span.
fn channel(scene: &Scene, seg: &Seg) -> (f64, f64) {
    let (low, high) = scene.channel(seg.horiz, seg.c, seg.lo, seg.hi);
    (low + CHANNEL_EDGE, high - CHANNEL_EDGE)
}

/// New coordinate of every member, or `None` when the cluster cannot be
/// separated. Members keep the order given by their keys (or, next to a
/// segment that cannot move, their current order) and are at least `gap`
/// apart; each stays inside its own channel.
fn positions(scene: &Scene, list: &[&Seg], options: &LayoutOptions) -> Option<Vec<(usize, f64)>> {
    let gap = options.edge_edge + 0.5;
    let limits: Vec<(f64, f64)> = list.iter().map(|s| channel(scene, s)).collect();
    let fixed = list.iter().any(|s| !s.movable);
    let mut order: Vec<usize> = (0..list.len()).collect();
    if fixed {
        order.sort_by(|a, b| {
            let (x, y) = (list[*a], list[*b]);
            x.c.total_cmp(&y.c)
                .then(x.rel.cmp(&y.rel))
                .then(x.i.cmp(&y.i))
        });
    } else {
        order.sort_by(|a, b| {
            let (x, y) = (list[*a], list[*b]);
            x.key
                .0
                .total_cmp(&y.key.0)
                .then(x.key.1.total_cmp(&y.key.1))
                .then(x.rel.cmp(&y.rel))
                .then(x.i.cmp(&y.i))
        });
    }
    // Bundle mates share one lane: the members are grouped, in order of first
    // appearance, and a lane is placed as a whole.
    let mut lanes: Vec<Vec<usize>> = Vec::new();
    for &m in &order {
        let home = lanes.iter().position(|lane| {
            lane.iter()
                .any(|&o| scene.mates.is(list[o].rel, list[m].rel))
        });
        match home {
            Some(h) => lanes[h].push(m),
            None => lanes.push(vec![m]),
        }
    }
    let pin_at = |lane: &Vec<usize>| lane.iter().find(|&&m| !list[m].movable).map(|&m| list[m].c);
    let mean_at =
        |lane: &Vec<usize>| lane.iter().map(|&m| list[m].c).sum::<f64>() / lane.len() as f64;
    if fixed {
        // Next to a segment that cannot move the lanes keep their current order.
        lanes.sort_by(|a, b| {
            let key = |l: &Vec<usize>| pin_at(l).unwrap_or_else(|| mean_at(l));
            key(a).total_cmp(&key(b))
        });
    }
    let count = lanes.len();
    let pin_of = |k: usize| {
        lanes[k]
            .iter()
            .find(|&&m| !list[m].movable)
            .map(|&m| list[m].c)
    };
    let mean_of =
        |k: usize| lanes[k].iter().map(|&m| list[m].c).sum::<f64>() / lanes[k].len() as f64;
    let mean = (0..count).map(mean_of).sum::<f64>() / count as f64;
    // Ideal positions: evenly spaced around the mean (fixed lanes keep theirs).
    let mut pos: Vec<f64> = (0..count)
        .map(|k| {
            if fixed {
                pin_of(k).unwrap_or_else(|| mean_of(k))
            } else {
                mean + (k as f64 - (count as f64 - 1.0) / 2.0) * gap
            }
        })
        .collect();
    let lo_of = |k: usize| {
        lanes[k]
            .iter()
            .map(|&m| limits[m].0)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let hi_of = |k: usize| {
        lanes[k]
            .iter()
            .map(|&m| limits[m].1)
            .fold(f64::INFINITY, f64::min)
    };
    for _ in 0..2 {
        for k in 0..count {
            if let Some(c) = pin_of(k) {
                pos[k] = c;
                continue;
            }
            let floor = if k > 0 {
                pos[k - 1] + gap
            } else {
                f64::NEG_INFINITY
            };
            pos[k] = pos[k].max(floor).max(lo_of(k));
        }
        for k in (0..count).rev() {
            if pin_of(k).is_some() {
                continue;
            }
            let ceil = if k + 1 < count {
                pos[k + 1] - gap
            } else {
                f64::INFINITY
            };
            pos[k] = pos[k].min(ceil).min(hi_of(k));
        }
    }
    for k in 0..count {
        let ok = pos[k] >= lo_of(k) - 1e-6
            && pos[k] <= hi_of(k) + 1e-6
            && (k == 0 || pos[k] - pos[k - 1] >= gap - 1e-6);
        if !ok {
            return None;
        }
    }
    Some(
        lanes
            .into_iter()
            .zip(pos)
            .flat_map(|(lane, c)| lane.into_iter().map(move |m| (m, c)))
            .collect(),
    )
}

fn solve(
    scene: &Scene,
    ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    list: &[&Seg],
    options: &LayoutOptions,
) -> bool {
    let Some(targets) = positions(scene, list, options) else {
        return false;
    };
    let moves: Vec<(&Seg, f64)> = targets
        .iter()
        .filter(|(i, c)| list[*i].movable && (list[*i].c - c).abs() > 0.01)
        .map(|(i, c)| (list[*i], *c))
        .collect();
    if moves.is_empty() {
        return false;
    }
    let mut trial: std::collections::BTreeMap<usize, Vec<Point>> = Default::default();
    for (seg, c) in &moves {
        let Some(points) = trial
            .entry(seg.rel)
            .or_insert_with(|| polys[seg.rel].clone().unwrap_or_default())
            .get_mut(seg.i..seg.i + 2)
        else {
            return false;
        };
        for p in points {
            if seg.horiz {
                p.y = *c;
            } else {
                p.x = *c;
            }
        }
    }
    for points in trial.values_mut() {
        collapse_jogs(points);
    }
    for (rel, points) in &trial {
        let Some(old) = &polys[*rel] else {
            return false;
        };
        let n = points.len();
        let Some((from, to)) = ends[*rel] else {
            return false;
        };
        let excluded = scene.excluded_for(&[from, to], true);
        for j in 0..n - 1 {
            let (a, b) = (points[j], points[j + 1]);
            let (oa, ob) = (old[j], old[j + 1]);
            let moved = a != oa || b != ob;
            if !moved {
                continue;
            }
            let length = segment_length(a, b);
            if length < 0.01 {
                continue;
            }
            let terminal = j == 0 || j + 2 == n;
            let least = if terminal { MIN_STUB } else { MIN_LEG };
            let same_way = (b.x - a.x) * (ob.x - oa.x) + (b.y - a.y) * (ob.y - oa.y) > 0.0;
            if length < least || !same_way || scene.blocked(&excluded, a, b) {
                return false;
            }
        }
    }
    for (rel, points) in trial {
        polys[rel] = Some(simplify(points));
    }
    true
}
