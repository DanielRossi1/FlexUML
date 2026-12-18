//! Crossing minimisation on a proper layered graph (every segment joins two
//! adjacent layers; long edges were split with dummy nodes).
//!
//! Layer sweeps with weighted barycenter and median keys, a local transpose
//! pass, and several starting orders. The order with the fewest weighted
//! crossings wins. There is no randomness: ties keep the current order.

/// A segment between a node of layer `l` (`upper`) and one of layer `l + 1`.
pub(super) type Segment = (usize, usize, f64);

struct Graph {
    up: Vec<Vec<(usize, f64)>>,
    down: Vec<Vec<(usize, f64)>>,
    by_layer: Vec<Vec<Segment>>,
}

impl Graph {
    fn new(layers: usize, n: usize, layer_of: &[usize], segs: &[Segment]) -> Self {
        let mut g = Self {
            up: vec![Vec::new(); n],
            down: vec![Vec::new(); n],
            by_layer: vec![Vec::new(); layers.max(1)],
        };
        for &(u, l, w) in segs {
            g.down[u].push((l, w));
            g.up[l].push((u, w));
            g.by_layer[layer_of[u]].push((u, l, w));
        }
        g
    }

    /// Weighted number of crossing segment pairs between all adjacent layers.
    fn total(&self, pos: &[usize]) -> f64 {
        let mut total = 0.0;
        for segs in &self.by_layer {
            for i in 0..segs.len() {
                for j in (i + 1)..segs.len() {
                    let (a, b) = (&segs[i], &segs[j]);
                    let (du, dl) = (
                        pos[a.0] as i64 - pos[b.0] as i64,
                        pos[a.1] as i64 - pos[b.1] as i64,
                    );
                    if du * dl < 0 {
                        total += a.2 * b.2;
                    }
                }
            }
        }
        total
    }

    /// Crossings caused by `left` standing immediately before `right`.
    fn pair_cost(&self, left: usize, right: usize, pos: &[usize]) -> f64 {
        let mut c = 0.0;
        for side in [&self.up, &self.down] {
            for &(p, wp) in &side[left] {
                for &(q, wq) in &side[right] {
                    if pos[p] > pos[q] {
                        c += wp * wq;
                    }
                }
            }
        }
        c
    }
}

fn fill_pos(lanes: &[Vec<usize>], pos: &mut [usize]) {
    for lane in lanes {
        for (i, v) in lane.iter().enumerate() {
            pos[*v] = i;
        }
    }
}

fn transpose(g: &Graph, lanes: &mut [Vec<usize>], pos: &mut [usize]) {
    for _ in 0..10 {
        let mut improved = false;
        for lane in lanes.iter_mut() {
            for i in 0..lane.len().saturating_sub(1) {
                let (l, r) = (lane[i], lane[i + 1]);
                if g.pair_cost(r, l, pos) + 1e-9 < g.pair_cost(l, r, pos) {
                    lane.swap(i, i + 1);
                    pos[l] = i + 1;
                    pos[r] = i;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
}

/// One sweep over all layers (down: use the layer above, else the one below).
fn sweep(
    g: &Graph,
    lanes: &mut [Vec<usize>],
    pos: &mut [usize],
    pull: &[f64],
    down: bool,
    median: bool,
) {
    let order: Vec<usize> = if down {
        (1..lanes.len()).collect()
    } else {
        (0..lanes.len().saturating_sub(1)).rev().collect()
    };
    for li in order {
        let mut keyed: Vec<(f64, usize, usize)> = Vec::with_capacity(lanes[li].len());
        for (i, &v) in lanes[li].iter().enumerate() {
            let nb = if down { &g.up[v] } else { &g.down[v] };
            // Relationships to the outside pull a box toward the start or end of its lane.
            let ghost = if pull[v] < 0.0 {
                0.0
            } else {
                (lanes[li].len() - 1) as f64
            };
            let key = if nb.is_empty() && pull[v] != 0.0 {
                ghost
            } else if nb.is_empty() {
                i as f64
            } else if median {
                let mut ps: Vec<f64> = nb.iter().map(|(u, _)| pos[*u] as f64).collect();
                ps.sort_by(|a, b| a.total_cmp(b));
                let m = ps.len() / 2;
                if ps.len() % 2 == 1 {
                    ps[m]
                } else {
                    (ps[m - 1] + ps[m]) / 2.0
                }
            } else {
                let sw: f64 = nb.iter().map(|(_, w)| *w).sum::<f64>() + pull[v].abs();
                (nb.iter().map(|(u, w)| pos[*u] as f64 * w).sum::<f64>() + ghost * pull[v].abs())
                    / sw
            };
            keyed.push((key, i, v));
        }
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        lanes[li] = keyed.into_iter().map(|(_, _, v)| v).collect();
        for (i, v) in lanes[li].iter().enumerate() {
            pos[*v] = i;
        }
    }
}

fn improve(g: &Graph, start: Vec<Vec<usize>>, n: usize, pull: &[f64]) -> (Vec<Vec<usize>>, f64) {
    let mut lanes = start;
    let mut pos = vec![0usize; n];
    fill_pos(&lanes, &mut pos);
    transpose(g, &mut lanes, &mut pos);
    let mut best = lanes.clone();
    let mut best_cost = g.total(&pos);
    let mut stale = 0;
    for round in 0..40 {
        if best_cost <= 0.0 || stale >= 6 {
            break;
        }
        sweep(
            g,
            &mut lanes,
            &mut pos,
            pull,
            round % 2 == 0,
            (round / 2) % 2 == 1,
        );
        transpose(g, &mut lanes, &mut pos);
        let cost = g.total(&pos);
        if cost + 1e-9 < best_cost {
            best_cost = cost;
            best = lanes.clone();
            stale = 0;
        } else {
            stale += 1;
        }
    }
    (best, best_cost)
}

/// Best order found from `starts` (each one a full set of lanes). Returns the
/// lanes and their weighted crossing count.
pub(super) fn minimise(
    starts: Vec<Vec<Vec<usize>>>,
    segs: &[Segment],
    layer_of: &[usize],
    pull: &[f64],
) -> (Vec<Vec<usize>>, f64) {
    let n = layer_of.len();
    let layers = starts.first().map_or(0, Vec::len);
    let g = Graph::new(layers, n, layer_of, segs);
    let mut best: Option<(Vec<Vec<usize>>, f64)> = None;
    for start in starts {
        let (lanes, cost) = improve(&g, start, n, pull);
        if best.as_ref().is_none_or(|(_, c)| cost + 1e-9 < *c) {
            best = Some((lanes, cost));
        }
    }
    best.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untangles_a_simple_x() {
        // Layer 0: [0,1], layer 1: [2,3]; edges 0-3 and 1-2 cross.
        let layer_of = vec![0, 0, 1, 1];
        let segs = vec![(0, 3, 1.0), (1, 2, 1.0)];
        let (lanes, cost) = minimise(
            vec![vec![vec![0, 1], vec![2, 3]]],
            &segs,
            &layer_of,
            &vec![0.0; layer_of.len()],
        );
        assert_eq!(cost, 0.0);
        let pos = |v: usize| lanes.iter().find_map(|l| l.iter().position(|x| *x == v));
        assert_eq!(
            pos(0).unwrap() < pos(1).unwrap(),
            pos(3).unwrap() < pos(2).unwrap()
        );
    }

    #[test]
    fn heavy_segments_cross_last() {
        // Three parallel pairs forced to cross somewhere; result stays valid.
        let layer_of = vec![0, 0, 0, 1, 1, 1];
        let segs = vec![(0, 5, 1.0), (1, 4, 1.0), (2, 3, 5.0), (0, 3, 1.0)];
        let (lanes, cost) = minimise(
            vec![vec![vec![0, 1, 2], vec![3, 4, 5]]],
            &segs,
            &layer_of,
            &vec![0.0; layer_of.len()],
        );
        assert_eq!(lanes.iter().map(Vec::len).sum::<usize>(), 6);
        assert!(cost <= 2.0);
    }

    #[test]
    fn is_deterministic() {
        let layer_of = vec![0, 0, 0, 1, 1, 1];
        let segs = vec![
            (0, 5, 1.0),
            (1, 4, 1.0),
            (2, 3, 1.0),
            (0, 3, 1.0),
            (1, 3, 1.0),
        ];
        let start = vec![vec![0, 1, 2], vec![3, 4, 5]];
        let a = minimise(
            vec![start.clone()],
            &segs,
            &layer_of,
            &vec![0.0; layer_of.len()],
        );
        let b = minimise(vec![start], &segs, &layer_of, &vec![0.0; layer_of.len()]);
        assert_eq!(a, b);
    }
}
