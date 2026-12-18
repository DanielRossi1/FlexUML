//! Wrapping of long layered drawings into bands.
//!
//! A layered drawing with many layers and few lanes is far wider than tall
//! (for left-to-right flow). Cutting the layer sequence into consecutive
//! bands stacked along the secondary axis brings the block closer to the
//! wanted aspect ratio. This module proposes the cuts (where the fewest
//! weighted edges cross) and scores a candidate from its real, compacted
//! size; the caller measures the candidates.

/// A block is only wrapped when it is this many times more elongated than wanted.
pub(super) const UNWRAPPED_LIMIT: f64 = 4.0;
/// Most bands tried.
const MAX_BANDS: usize = 8;

/// Candidate assignments `layer -> band`, from one band upwards.
pub(super) fn candidates(start: &[f64], thick: &[f64], cut_weight: &[f64]) -> Vec<Vec<usize>> {
    let layers = start.len();
    let mut out = vec![vec![0usize; layers]];
    if layers < 3 {
        return out;
    }
    let total_p = start[layers - 1] + thick[layers - 1];
    for bands in 2..=layers.min(MAX_BANDS) {
        if let Some(c) = cuts(start, cut_weight, bands, total_p) {
            if out.last() != Some(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// Lower is better: distance of the aspect from the wanted one, a small
/// price per band and the share of edge weight that crosses a cut.
pub(super) fn score(
    assignment: &[usize],
    size: (f64, f64),
    cut_weight: &[f64],
    target_aspect: f64,
) -> f64 {
    let (p, s) = size;
    if p <= 0.0 || s <= 0.0 {
        return f64::INFINITY;
    }
    let total: f64 = cut_weight.iter().sum::<f64>().max(1.0);
    let cut: f64 = (1..assignment.len())
        .filter(|i| assignment[*i] != assignment[*i - 1])
        .map(|i| cut_weight[i - 1])
        .sum();
    let used = assignment.iter().copied().max().unwrap_or(0);
    (p / s / target_aspect).ln().abs() + 0.15 * used as f64 + 0.3 * cut / total
}

/// Cut positions for `bands` bands: near equal thickness, at light boundaries.
fn cuts(start: &[f64], cut_weight: &[f64], bands: usize, total_p: f64) -> Option<Vec<usize>> {
    let layers = start.len();
    let mut out = vec![0usize; layers];
    let mut previous = 0usize;
    let mut band = 0usize;
    for j in 1..bands {
        let ideal = total_p * j as f64 / bands as f64;
        let window = 0.25 * total_p / bands as f64;
        let mut best: Option<(f64, f64, usize)> = None;
        for i in (previous + 1)..layers {
            let off = (start[i] - ideal).abs();
            if off > window && best.is_some() {
                continue;
            }
            let key = (
                if off > window {
                    f64::INFINITY
                } else {
                    cut_weight[i - 1]
                },
                off,
                i,
            );
            if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                best = Some(key);
            }
        }
        let (_, _, i) = best?;
        for slot in out.iter_mut().take(i).skip(previous) {
            *slot = band;
        }
        band += 1;
        previous = i;
    }
    for slot in out.iter_mut().skip(previous) {
        *slot = band;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(n: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        (
            (0..n).map(|i| i as f64 * 200.0).collect(),
            vec![100.0; n],
            vec![1.0; n],
        )
    }

    #[test]
    fn candidates_cut_layers_into_consecutive_bands() {
        let (start, thick, cut) = chain(12);
        let all = candidates(&start, &thick, &cut);
        assert_eq!(all[0], vec![0; 12]);
        assert!(all.len() > 3);
        for c in &all {
            assert!(c.windows(2).all(|p| p[0] <= p[1]));
        }
        assert!(candidates(&start[..2], &thick[..2], &cut[..2]).len() == 1);
    }

    #[test]
    fn heavy_boundaries_are_not_cut() {
        let (start, thick, mut cut) = chain(8);
        cut[3] = 100.0;
        let two = &candidates(&start, &thick, &cut)[1];
        assert_eq!(two[3], two[4], "the heavy boundary stays inside a band");
    }

    #[test]
    fn closer_aspect_scores_lower() {
        let a = vec![0, 0, 1, 1];
        let cut = vec![1.0; 4];
        assert!(score(&a, (400.0, 220.0), &cut, 1.8) < score(&a, (900.0, 100.0), &cut, 1.8));
    }
}
