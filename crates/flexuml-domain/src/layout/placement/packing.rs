//! Grid packing of nodes that have no relationship at their level.
//!
//! Unconnected nodes are packed row by row (shelf packing, document order)
//! into a block of roughly the requested width, so they do not each claim a
//! slot of the layered drawing.

/// Top-left corner of every extent `(width, height)`, rows wrapped at
/// `row_width`. Returns the corners and the size of the packed block.
pub(super) fn pack_grid(
    extents: &[(f64, f64)],
    row_width: f64,
    gap: f64,
) -> (Vec<(f64, f64)>, (f64, f64)) {
    let mut out = Vec::with_capacity(extents.len());
    let (mut x, mut y, mut row_h, mut max_w) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for &(w, h) in extents {
        if x > 0.0 && x + w > row_width {
            y += row_h + gap;
            x = 0.0;
            row_h = 0.0;
        }
        out.push((x, y));
        x += w + gap;
        row_h = row_h.max(h);
        max_w = max_w.max(x - gap);
    }
    (
        out,
        (max_w, if extents.is_empty() { 0.0 } else { y + row_h }),
    )
}

/// Row width that makes the packed block roughly 1.6 times wider than tall.
pub(super) fn target_row_width(extents: &[(f64, f64)], gap: f64) -> f64 {
    let area: f64 = extents.iter().map(|(w, h)| (w + gap) * (h + gap)).sum();
    let widest = extents.iter().map(|e| e.0).fold(0.0_f64, f64::max);
    (area * 1.6).sqrt().max(widest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_wrap_and_never_overlap() {
        let ext = vec![(100.0, 50.0); 7];
        let (pos, (w, h)) = pack_grid(&ext, 350.0, 20.0);
        assert_eq!(pos[0], (0.0, 0.0));
        assert_eq!(pos[3], (0.0, 70.0));
        assert!(w <= 350.0 && h > 0.0);
        for i in 0..pos.len() {
            for j in (i + 1)..pos.len() {
                let apart = pos[i].0 + 100.0 + 20.0 <= pos[j].0
                    || pos[j].0 + 100.0 + 20.0 <= pos[i].0
                    || pos[i].1 + 50.0 + 20.0 <= pos[j].1
                    || pos[j].1 + 50.0 + 20.0 <= pos[i].1;
                assert!(apart, "{i} overlaps {j}");
            }
        }
    }

    #[test]
    fn empty_input_has_no_size() {
        assert_eq!(pack_grid(&[], 100.0, 10.0).1, (0.0, 0.0));
    }
}
