//! Placing unconnected boxes into free space of the layered drawing.
//!
//! A box without relationship is put into the first hole (top to bottom, then
//! left to right) of the layered block's bounding box where it keeps a
//! clearance to every other box, so it sits next to the drawing instead of
//! claiming a band below it. Boxes that fit nowhere are left to the caller.

type Rect = (f64, f64, f64, f64);

fn clear_of(r: Rect, placed: &[Rect], clear: f64) -> bool {
    placed.iter().all(|p| {
        r.0 + r.2 + clear <= p.0
            || p.0 + p.2 + clear <= r.0
            || r.1 + r.3 + clear <= p.1
            || p.1 + p.3 + clear <= r.1
    })
}

/// Top-left corner of every extent that fits a hole of `bounds`
/// (`(width, height)` from the origin) next to the boxes `placed`
/// (`(x, y, w, h)`); `None` for those that fit nowhere. Placed boxes are
/// taken into account for the following ones.
pub(super) fn fill_holes(
    extents: &[(f64, f64)],
    placed: &[Rect],
    bounds: (f64, f64),
    clear: f64,
) -> Vec<Option<(f64, f64)>> {
    let mut rects: Vec<Rect> = placed.to_vec();
    let mut out = Vec::with_capacity(extents.len());
    for &(w, h) in extents {
        let mut xs = vec![0.0];
        let mut ys = vec![0.0];
        for p in &rects {
            xs.push(p.0 + p.2 + clear);
            ys.push(p.1 + p.3 + clear);
            xs.push(p.0);
            ys.push(p.1);
        }
        let mut best: Option<(f64, f64)> = None;
        for &y in &ys {
            for &x in &xs {
                if x + w > bounds.0 || y + h > bounds.1 || !clear_of((x, y, w, h), &rects, clear) {
                    continue;
                }
                if best.is_none_or(|b| (y, x).partial_cmp(&(b.1, b.0)).is_some_and(|o| o.is_lt())) {
                    best = Some((x, y));
                }
            }
        }
        if let Some((x, y)) = best {
            rects.push((x, y, w, h));
        }
        out.push(best);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_box_goes_into_the_hole_and_big_one_stays_out() {
        let placed = [(0.0, 0.0, 100.0, 100.0), (200.0, 0.0, 100.0, 300.0)];
        let r = fill_holes(
            &[(50.0, 50.0), (500.0, 500.0)],
            &placed,
            (300.0, 300.0),
            20.0,
        );
        assert_eq!(r[0], Some((120.0, 0.0)));
        assert_eq!(r[1], None);
    }
}
