//! Makes room in a corridor that is too narrow for the routes in it.
//!
//! When two routes run side by side closer than the edge-edge margin and the
//! free channel between the obstacles beside them cannot hold the lanes they
//! need, everything on the far side of the channel is moved away by the
//! missing width (elements and route waypoints alike). Only a clean cut is
//! made: when an element straddles the cut line or a locked element would
//! move, the corridor is left alone.

use super::*;

/// The cut that would widen one corridor.
struct Cut {
    horizontal: bool,
    at: f64,
    by: f64,
}

/// Parallel segments of two routes closer than `reach`: `(horizontal, c, lo, hi)`.
fn parallel_runs(a: &[Point], b: &[Point], reach: f64) -> Option<(bool, f64, f64, f64)> {
    for horizontal in [true, false] {
        for (p, q) in segments_of(a) {
            for (r, s) in segments_of(b) {
                let (pc, qc, rc) = if horizontal {
                    (p.y, q.y, r.y)
                } else {
                    (p.x, q.x, r.x)
                };
                let flat = |u: Point, v: Point| {
                    if horizontal {
                        (u.y - v.y).abs() < 0.05
                    } else {
                        (u.x - v.x).abs() < 0.05
                    }
                };
                if !flat(p, q) || !flat(r, s) || (pc - rc).abs() >= reach || (pc - qc).abs() > 0.05
                {
                    continue;
                }
                let span = |u: Point, v: Point| {
                    if horizontal {
                        (u.x.min(v.x), u.x.max(v.x))
                    } else {
                        (u.y.min(v.y), u.y.max(v.y))
                    }
                };
                let ((a0, a1), (b0, b1)) = (span(p, q), span(r, s));
                let (lo, hi) = (a0.max(b0), a1.min(b1));
                if hi - lo > 2.0 {
                    return Some((horizontal, (pc + rc) / 2.0, lo, hi));
                }
            }
        }
    }
    None
}

/// Axis view of a rectangle: `(across_from, across_to, along_from, along_to)`.
fn view(rect: Rect, horizontal: bool) -> (f64, f64, f64, f64) {
    if horizontal {
        (rect.y, rect.bottom(), rect.x, rect.right())
    } else {
        (rect.x, rect.right(), rect.y, rect.bottom())
    }
}

fn cut_for(diagram: &Diagram, options: &LayoutOptions, rels: &[String]) -> Option<Cut> {
    let points = |id: &String| -> Option<Vec<Point>> {
        let rel = diagram.relationships.iter().find(|r| r.id == *id)?;
        Some(relationship_points(diagram, rel))
    };
    let (a, b) = (points(rels.first()?)?, points(rels.get(1)?)?);
    let (horizontal, c, lo, hi) = parallel_runs(&a, &b, options.edge_edge)?;
    let gap = options.edge_edge + 0.5;
    // Routes of the same corridor, one lane each.
    let members: Vec<&Relationship> = diagram
        .relationships
        .iter()
        .filter(|rel| {
            let p = relationship_points(diagram, rel);
            segments_of(&p).iter().any(|(u, v)| {
                let (uc, vc) = if horizontal { (u.y, v.y) } else { (u.x, v.x) };
                let (s0, s1) = if horizontal {
                    (u.x.min(v.x), u.x.max(v.x))
                } else {
                    (u.y.min(v.y), u.y.max(v.y))
                };
                (uc - vc).abs() < 0.05
                    && (uc - c).abs() < 2.0 * options.edge_edge
                    && s1.min(hi) - s0.max(lo) > 2.0
            })
        })
        .collect();
    // Bundle mates share a lane.
    let mut groups: Vec<Vec<&Relationship>> = Vec::new();
    for rel in members {
        match groups
            .iter_mut()
            .find(|group| group.iter().any(|other| bundle::are_mates(other, rel)))
        {
            Some(group) => group.push(rel),
            None => groups.push(vec![rel]),
        }
    }
    let lanes = groups.len();
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for element in diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() != "port")
    {
        let (a0, a1, s0, s1) = view(Rect::of(element), horizontal);
        if s1 <= lo + 0.5 || s0 >= hi - 0.5 || is_back_kind(element.kind.as_str()) {
            continue;
        }
        if a1 <= c + 1e-6 {
            low = low.max(a1);
        } else if a0 >= c - 1e-6 {
            high = high.min(a0);
        }
    }
    if !low.is_finite() || !high.is_finite() {
        return None;
    }
    let free = (high - low) - 2.0 * options.node_edge;
    let need = (lanes.max(2) as f64 - 1.0) * gap + 1.0;
    if free >= need {
        return None;
    }
    let at = (low + high) / 2.0;
    let cut = Cut {
        horizontal,
        at,
        by: (need - free).ceil() + 1.0,
    };
    let locked_moves = diagram
        .elements
        .iter()
        .any(|element| element.locked && !matches!(cut.moves(diagram, element), Move::Stay));
    (!locked_moves).then_some(cut)
}

/// What a cut does to one element.
enum Move {
    Stay,
    /// Moves as a whole.
    Shift,
    /// Straddles the cut and holds other elements: grows by the cut.
    Grow,
}

impl Cut {
    fn moves(&self, diagram: &Diagram, element: &Element) -> Move {
        let (from, to) = if self.horizontal {
            (element.y, element.y + element.height)
        } else {
            (element.x, element.x + element.width)
        };
        if from >= self.at {
            return Move::Shift;
        }
        if to <= self.at {
            return Move::Stay;
        }
        let holds = is_back_kind(element.kind.as_str())
            || diagram
                .elements
                .iter()
                .any(|child| child.parent.as_deref() == Some(element.id.as_str()));
        if holds {
            Move::Grow
        } else if (from + to) / 2.0 >= self.at {
            // A box across the cut keeps its shape and goes to the side
            // where most of it is.
            Move::Shift
        } else {
            Move::Stay
        }
    }
}

fn apply(diagram: &mut Diagram, cut: &Cut) {
    let plan: Vec<Move> = diagram
        .elements
        .iter()
        .map(|element| cut.moves(diagram, element))
        .collect();
    for (element, action) in diagram.elements.iter_mut().zip(plan) {
        match (action, cut.horizontal) {
            (Move::Stay, _) => {}
            (Move::Shift, true) => element.y += cut.by,
            (Move::Shift, false) => element.x += cut.by,
            (Move::Grow, true) => element.height += cut.by,
            (Move::Grow, false) => element.width += cut.by,
        }
    }
    for rel in &mut diagram.relationships {
        for p in &mut rel.waypoints {
            let value = if cut.horizontal { &mut p.y } else { &mut p.x };
            if *value >= cut.at {
                *value += cut.by;
            }
        }
    }
}

/// Widens the `skip`-th corridor (counting the pairs of relationships that run
/// in a corridor too narrow for its lanes). Returns true when something moved.
pub(super) fn widen_nth(
    diagram: &mut Diagram,
    options: &LayoutOptions,
    pairs: &[Vec<String>],
    skip: usize,
) -> bool {
    let cuts = pairs
        .iter()
        .filter_map(|rels| cut_for(diagram, options, rels))
        .nth(skip);
    match cuts {
        Some(cut) => {
            apply(diagram, &cut);
            true
        }
        None => false,
    }
}
