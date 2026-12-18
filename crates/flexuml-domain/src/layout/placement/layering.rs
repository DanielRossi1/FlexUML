//! Layer assignment by network simplex (Gansner, Koutsofios, North, Vo 1993).
//!
//! Finds integer layers for a directed acyclic graph that minimise the sum of
//! `weight * edge length` with every edge at least one layer long. Strongly
//! connected packages therefore end up in neighbouring layers. Disconnected
//! components are ranked independently, each starting at layer 0.

/// Layers for `n` nodes and DAG edges `(from, to, weight)`.
pub(super) fn network_simplex(n: usize, edges: &[(usize, usize, f64)]) -> Vec<usize> {
    let mut rank = longest_path(n, edges);
    let mut comp = vec![usize::MAX; n];
    let mut count = 0;
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, e) in edges.iter().enumerate() {
        adj[e.0].push(i);
        adj[e.1].push(i);
    }
    for start in 0..n {
        if comp[start] != usize::MAX {
            continue;
        }
        let mut stack = vec![start];
        comp[start] = count;
        while let Some(v) = stack.pop() {
            for &ei in &adj[v] {
                let u = if edges[ei].0 == v {
                    edges[ei].1
                } else {
                    edges[ei].0
                };
                if comp[u] == usize::MAX {
                    comp[u] = count;
                    stack.push(u);
                }
            }
        }
        count += 1;
    }
    for c in 0..count {
        let nodes: Vec<usize> = (0..n).filter(|v| comp[*v] == c).collect();
        let es: Vec<usize> = (0..edges.len())
            .filter(|e| comp[edges[*e].0] == c)
            .collect();
        if nodes.len() > 1 {
            simplex_component(&nodes, &es, edges, &mut rank, n);
        }
        let min = nodes.iter().map(|v| rank[*v]).min().unwrap_or(0);
        for v in &nodes {
            rank[*v] -= min;
        }
    }
    rank.into_iter().map(|r| r.max(0) as usize).collect()
}

/// Feasible start: every node as early as its predecessors allow.
fn longest_path(n: usize, edges: &[(usize, usize, f64)]) -> Vec<i64> {
    let mut indeg = vec![0usize; n];
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges {
        out[e.0].push(e.1);
        indeg[e.1] += 1;
    }
    let mut rank = vec![0i64; n];
    let mut ready: Vec<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
    ready.reverse();
    while let Some(v) = ready.pop() {
        for &u in &out[v] {
            rank[u] = rank[u].max(rank[v] + 1);
            indeg[u] -= 1;
            if indeg[u] == 0 {
                ready.push(u);
            }
        }
    }
    rank
}

fn simplex_component(
    nodes: &[usize],
    es: &[usize],
    edges: &[(usize, usize, f64)],
    rank: &mut [i64],
    n: usize,
) {
    let slack = |ei: usize, rank: &[i64]| rank[edges[ei].1] - rank[edges[ei].0] - 1;
    // Feasible spanning tree of tight edges.
    let mut in_tree = vec![false; n];
    let mut tree: Vec<usize> = Vec::new();
    in_tree[nodes[0]] = true;
    let mut size = 1;
    while size < nodes.len() {
        let mut grew = true;
        while grew {
            grew = false;
            for &ei in es {
                let (a, b) = (edges[ei].0, edges[ei].1);
                if in_tree[a] != in_tree[b] && slack(ei, rank) == 0 {
                    in_tree[a] = true;
                    in_tree[b] = true;
                    tree.push(ei);
                    size += 1;
                    grew = true;
                }
            }
        }
        if size == nodes.len() {
            break;
        }
        let mut best: Option<(i64, usize)> = None;
        for &ei in es {
            let (a, b) = (edges[ei].0, edges[ei].1);
            if in_tree[a] != in_tree[b] {
                let s = slack(ei, rank);
                if best.is_none_or(|(bs, _)| s < bs) {
                    best = Some((s, ei));
                }
            }
        }
        let Some((s, ei)) = best else { return };
        let delta = if in_tree[edges[ei].0] { s } else { -s };
        for v in nodes.iter().filter(|v| in_tree[**v]) {
            rank[*v] += delta;
        }
    }

    for _ in 0..(4 * nodes.len() + 50) {
        let Some((leave_pos, side)) = find_negative_cut(&tree, es, edges, n) else {
            break;
        };
        // `side[v]` is true for the tail component of the leaving edge.
        let mut enter: Option<(i64, usize)> = None;
        for &ei in es {
            if tree.contains(&ei) {
                continue;
            }
            let (a, b) = (edges[ei].0, edges[ei].1);
            if !side[a] && side[b] {
                let s = slack(ei, rank);
                if enter.is_none_or(|(bs, _)| s < bs) {
                    enter = Some((s, ei));
                }
            }
        }
        let Some((s, ei)) = enter else { break };
        for v in nodes.iter().filter(|v| !side[**v]) {
            rank[*v] += s;
        }
        tree[leave_pos] = ei;
    }
}

/// First tree edge (by position) with a negative cut value, and the node set
/// of its tail component.
fn find_negative_cut(
    tree: &[usize],
    es: &[usize],
    edges: &[(usize, usize, f64)],
    n: usize,
) -> Option<(usize, Vec<bool>)> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (pos, &ei) in tree.iter().enumerate() {
        adj[edges[ei].0].push((edges[ei].1, pos));
        adj[edges[ei].1].push((edges[ei].0, pos));
    }
    for (pos, &ti) in tree.iter().enumerate() {
        let mut side = vec![false; n];
        let mut stack = vec![edges[ti].0];
        side[edges[ti].0] = true;
        while let Some(v) = stack.pop() {
            for &(u, p) in &adj[v] {
                if p != pos && !side[u] {
                    side[u] = true;
                    stack.push(u);
                }
            }
        }
        let mut cut = 0.0;
        for &ei in es {
            let (a, b, w) = edges[ei];
            if side[a] && !side[b] {
                cut += w;
            } else if !side[a] && side[b] {
                cut -= w;
            }
        }
        if cut < -1e-9 {
            return Some((pos, side));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(edges: &[(usize, usize, f64)], rank: &[usize]) -> f64 {
        edges
            .iter()
            .map(|e| e.2 * (rank[e.1] as f64 - rank[e.0] as f64))
            .sum()
    }

    fn feasible(edges: &[(usize, usize, f64)], rank: &[usize]) -> bool {
        edges.iter().all(|e| rank[e.1] > rank[e.0])
    }

    /// Exhaustive optimum for tiny graphs (ranks 0..n).
    fn brute(n: usize, edges: &[(usize, usize, f64)]) -> f64 {
        let mut best = f64::INFINITY;
        let total = n.pow(n as u32);
        for code in 0..total {
            let mut c = code;
            let rank: Vec<usize> = (0..n)
                .map(|_| {
                    let r = c % n;
                    c /= n;
                    r
                })
                .collect();
            if feasible(edges, &rank) {
                best = best.min(cost(edges, &rank));
            }
        }
        best
    }

    #[test]
    fn long_edge_is_shortened_by_moving_the_free_node() {
        // 0->1->2->3 and 0->4->3 (4 can sit anywhere between): optimum is 6.
        let edges = [
            (0, 1, 1.0),
            (1, 2, 1.0),
            (2, 3, 1.0),
            (0, 4, 1.0),
            (4, 3, 1.0),
        ];
        let rank = network_simplex(5, &edges);
        assert!(feasible(&edges, &rank));
        assert!((cost(&edges, &rank) - brute(5, &edges)).abs() < 1e-9);
    }

    #[test]
    fn heavy_edge_gets_length_one() {
        // 0->1->2 and 0->2 with a heavy shortcut: node 1 must not stretch 0->2.
        let edges = [(0, 1, 1.0), (1, 2, 1.0), (0, 2, 10.0)];
        let rank = network_simplex(3, &edges);
        assert!(feasible(&edges, &rank));
        assert!((cost(&edges, &rank) - brute(3, &edges)).abs() < 1e-9);
    }

    #[test]
    fn matches_brute_force_on_small_graphs() {
        let graphs: Vec<Vec<(usize, usize, f64)>> = vec![
            vec![
                (0, 1, 2.0),
                (0, 2, 1.0),
                (1, 3, 1.0),
                (2, 3, 3.0),
                (0, 3, 1.0),
            ],
            vec![
                (0, 2, 1.0),
                (1, 2, 1.0),
                (2, 3, 1.0),
                (1, 3, 4.0),
                (3, 4, 1.0),
                (0, 4, 1.0),
            ],
            vec![(0, 1, 1.0), (2, 3, 1.0)],
        ];
        for edges in graphs {
            let n = edges.iter().flat_map(|e| [e.0, e.1]).max().unwrap() + 1;
            let rank = network_simplex(n, &edges);
            assert!(feasible(&edges, &rank));
            assert!(
                (cost(&edges, &rank) - brute(n, &edges)).abs() < 1e-9,
                "{edges:?} -> {rank:?}"
            );
        }
    }
}
