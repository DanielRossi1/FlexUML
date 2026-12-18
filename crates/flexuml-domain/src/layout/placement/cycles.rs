//! Cycle breaking: greedy feedback arc set (Eades, Lin and Smyth).
//!
//! Nodes are put in a sequence by repeatedly moving sinks to the right end,
//! sources to the left end and, when neither exists, the node with the
//! largest (outgoing - incoming) weight to the left end. Edges that point
//! backwards in the sequence are the ones to reverse. Ties go to the lowest
//! index, so the result is deterministic.

/// Returns, for each edge `(from, to, weight)`, whether it must be reversed
/// to make the graph acyclic. Self-loops are never reversed.
pub(super) fn reversed_edges(n: usize, edges: &[(usize, usize, f64)]) -> Vec<bool> {
    let mut out_w = vec![0.0_f64; n];
    let mut in_w = vec![0.0_f64; n];
    let mut out_n = vec![0usize; n];
    let mut in_n = vec![0usize; n];
    let mut adj: Vec<Vec<(usize, f64, bool)>> = vec![Vec::new(); n];
    for &(a, b, w) in edges {
        if a == b {
            continue;
        }
        out_w[a] += w;
        in_w[b] += w;
        out_n[a] += 1;
        in_n[b] += 1;
        adj[a].push((b, w, true));
        adj[b].push((a, w, false));
    }
    let mut removed = vec![false; n];
    let (mut left, mut right) = (Vec::with_capacity(n), Vec::new());
    let mut remaining = n;
    let remove = |v: usize,
                  removed: &mut Vec<bool>,
                  out_w: &mut Vec<f64>,
                  in_w: &mut Vec<f64>,
                  out_n: &mut Vec<usize>,
                  in_n: &mut Vec<usize>| {
        removed[v] = true;
        for &(u, w, outgoing) in &adj[v] {
            if removed[u] {
                continue;
            }
            if outgoing {
                in_w[u] -= w;
                in_n[u] -= 1;
            } else {
                out_w[u] -= w;
                out_n[u] -= 1;
            }
        }
    };
    while remaining > 0 {
        if let Some(v) = (0..n).find(|&v| !removed[v] && out_n[v] == 0) {
            right.push(v);
            remove(
                v,
                &mut removed,
                &mut out_w,
                &mut in_w,
                &mut out_n,
                &mut in_n,
            );
        } else if let Some(v) = (0..n).find(|&v| !removed[v] && in_n[v] == 0) {
            left.push(v);
            remove(
                v,
                &mut removed,
                &mut out_w,
                &mut in_w,
                &mut out_n,
                &mut in_n,
            );
        } else {
            let mut best = usize::MAX;
            for v in (0..n).filter(|&v| !removed[v]) {
                if best == usize::MAX || out_w[v] - in_w[v] > out_w[best] - in_w[best] + 1e-9 {
                    best = v;
                }
            }
            left.push(best);
            remove(
                best,
                &mut removed,
                &mut out_w,
                &mut in_w,
                &mut out_n,
                &mut in_n,
            );
        }
        remaining -= 1;
    }
    left.extend(right.into_iter().rev());
    let mut position = vec![0usize; n];
    for (i, v) in left.iter().enumerate() {
        position[*v] = i;
    }
    edges
        .iter()
        .map(|&(a, b, _)| a != b && position[a] > position[b])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acyclic_after(n: usize, edges: &[(usize, usize, f64)]) -> bool {
        let flags = reversed_edges(n, edges);
        let mut indeg = vec![0; n];
        let mut adj = vec![Vec::new(); n];
        for (e, flip) in edges.iter().zip(&flags) {
            let (a, b) = if *flip { (e.1, e.0) } else { (e.0, e.1) };
            adj[a].push(b);
            indeg[b] += 1;
        }
        let mut stack: Vec<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
        let mut seen = 0;
        while let Some(v) = stack.pop() {
            seen += 1;
            for &u in &adj[v] {
                indeg[u] -= 1;
                if indeg[u] == 0 {
                    stack.push(u);
                }
            }
        }
        seen == n
    }

    #[test]
    fn dag_keeps_every_edge() {
        let edges = [(0, 1, 1.0), (1, 2, 1.0), (0, 2, 1.0)];
        assert!(reversed_edges(3, &edges).iter().all(|r| !r));
    }

    #[test]
    fn cycle_is_broken_by_reversing_the_light_edge() {
        let edges = [(0, 1, 5.0), (1, 2, 5.0), (2, 0, 1.0)];
        let flags = reversed_edges(3, &edges);
        assert_eq!(flags, vec![false, false, true]);
        assert!(acyclic_after(3, &edges));
    }

    #[test]
    fn dense_cycles_become_acyclic_and_deterministic() {
        let edges: Vec<(usize, usize, f64)> = (0..6)
            .flat_map(|a| (0..6).filter(move |b| *b != a).map(move |b| (a, b, 1.0)))
            .collect();
        assert!(acyclic_after(6, &edges));
        assert_eq!(reversed_edges(6, &edges), reversed_edges(6, &edges));
    }
}
