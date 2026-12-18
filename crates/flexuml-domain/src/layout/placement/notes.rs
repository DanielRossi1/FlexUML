//! Notes attached to an element travel with it: each note is merged with its
//! anchor into one composite box (the note stacked after the anchor along
//! the secondary axis), so it always ends up right next to the element and
//! never overlaps a neighbour.

/// Result of merging notes into their anchors.
pub(in crate::layout) struct Grouping {
    /// Group of every original box.
    pub group_of: Vec<usize>,
    /// Extent `(primary, secondary)` of every group.
    pub extents: Vec<(f64, f64)>,
    /// Offset of every original box inside its group.
    pub offset: Vec<(f64, f64)>,
}

/// `anchor[i]` is the box note `i` is attached to (`None` for other boxes).
/// Chains of notes are not followed: an anchor must not be a note itself.
pub(in crate::layout) fn group_notes(
    extents: &[(f64, f64)],
    anchor: &[Option<usize>],
    gap: f64,
) -> Grouping {
    let n = extents.len();
    let mut group_of = vec![usize::MAX; n];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..n {
        if anchor[i].is_none() {
            group_of[i] = groups.len();
            groups.push(vec![i]);
        }
    }
    for i in 0..n {
        if let Some(a) = anchor[i] {
            group_of[i] = group_of[a];
            groups[group_of[a]].push(i);
        }
    }
    let mut offset = vec![(0.0, 0.0); n];
    let mut sized = Vec::with_capacity(groups.len());
    for members in &groups {
        let (mut prim, mut sec) = (0.0_f64, 0.0_f64);
        for (k, &i) in members.iter().enumerate() {
            if k > 0 {
                sec += gap;
            }
            offset[i] = (0.0, sec);
            sec += extents[i].1;
            prim = prim.max(extents[i].0);
        }
        sized.push((prim, sec));
    }
    Grouping {
        group_of,
        extents: sized,
        offset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_is_stacked_right_after_its_anchor() {
        let ext = vec![(100.0, 60.0), (80.0, 40.0), (50.0, 50.0)];
        let g = group_notes(&ext, &[None, Some(0), None], 12.0);
        assert_eq!(g.group_of, vec![0, 0, 1]);
        assert_eq!(g.extents[0], (100.0, 112.0));
        assert_eq!(g.offset[1], (0.0, 72.0));
        assert_eq!(g.extents[1], (50.0, 50.0));
    }
}
