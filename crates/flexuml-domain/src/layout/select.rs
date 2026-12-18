//! Measure-and-pick for auto-layout: a small fixed list of placement
//! variants is laid out, each result is scored with the layout metrics, and
//! the best one is kept.
//!
//! Score: blocking issues first, then planar drawings first, then one combined number
//! `crossings + ALPHA * length / diagonal + BETA * density` (BETA grows with the
//! number of relationships), where density is
//! the area of the drawing over the area of its leaf elements. Weighing area
//! and length next to crossings keeps very wide, sparse drawings from winning
//! on a handful of fewer crossings: ALPHA = 1 charges one crossing per
//! diagonal of total route length, BETA = 0.08 per relationship
//! charges 8 crossings per unit of density in a 100-relationship diagram (a
//! drawing 3 units sparser wins unless it costs 24 more crossings).
//!
//! Small diagrams route every candidate for real. Larger ones are compared on
//! a draft: placement with the internal routes of containers and straight
//! default lines for the rest. Only the winner is routed for real, and it
//! always is: an unrouted drawing is never the result (the router stays fast
//! on large diagrams through its sparse search grid, see `routing`). Everything is deterministic:
//! the candidate list is fixed, and ties go to the earliest candidate.

use super::metrics::layout_metrics;
use super::placement::{Bands, Variant};
use super::structural::{draft_variant, finish_variant, Draft};
use super::*;

/// Diagrams with at most this many relationships route every candidate.
const FULL_SEARCH_EDGES: usize = 40;
/// A diagram without containers routes quickly: the same, up to this many.
const FULL_SEARCH_FLAT_EDGES: usize = 80;
/// Work estimate (elements times relationships) up to which every candidate is
/// routed. Routing cost grows faster than this estimate, so a diagram past
/// this budget is compared on drafts only.
const FULL_SEARCH_WORK: usize = 1600;
/// Crossings charged per diagonal of total route length.
const ALPHA: f64 = 1.0;
/// Crossings charged per unit of density and per relationship (drawing area /
/// leaf area): a diagram with 100 relationships pays 8 crossings for one unit
/// of density, one with 30 pays 2.4.
const BETA_PER_RELATIONSHIP: f64 = 0.08;

const fn variant(bands: Bands, widen_bands: bool, spread: f64) -> Variant {
    Variant {
        bands,
        widen_bands,
        spread,
        bend: 0.0,
    }
}

/// Router bend penalty of the second pass over a small diagram: bendier routes
/// can avoid crossings that straight ones cannot.
const BENDY: f64 = 24.0;

/// Candidates in priority order; the first is the plain engine.
const CANDIDATES: [Variant; 9] = [
    variant(Bands::Shift(1), false, 0.0),
    variant(Bands::Shift(1), false, 1.25),
    variant(Bands::Shift(1), false, 1.5),
    variant(Bands::Shift(1), false, 2.0),
    variant(Bands::Auto, false, 0.0),
    variant(Bands::Single, false, 0.0),
    variant(Bands::Auto, false, 1.5),
    variant(Bands::Auto, false, 2.0),
    variant(Bands::Shift(1), true, 1.5),
];
/// Large diagrams (a draft each, and routing is slow) try the first ones only.
const LARGE_CANDIDATES: usize = 2;

/// Lower is better: `(blocking, has crossings, combined)`: a drawing without
/// crossings beats any drawing with some, whatever its size.
type Score = (usize, bool, f64);

fn score(diagram: &Diagram, options: &LayoutOptions, count_blocking: bool) -> Score {
    let m = layout_metrics(diagram, options);
    let blocking = if count_blocking {
        m.blocking_by_kind.values().sum()
    } else {
        0
    };
    let length = if m.diagonal > 0.0 {
        m.total_edge_length / m.diagonal
    } else {
        0.0
    };
    (
        blocking,
        m.crossings > 0,
        m.crossings as f64
            + ALPHA * length
            + BETA_PER_RELATIONSHIP * diagram.relationships.len() as f64 * m.density,
    )
}

fn better(a: &Score, b: &Score) -> bool {
    a.0.cmp(&b.0)
        .then(a.1.cmp(&b.1))
        .then(a.2.total_cmp(&b.2))
        .is_lt()
}

/// Lays out `diagram` with the best of the candidate placements.
pub(super) fn layout_structural(
    diagram: &mut Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
) {
    let flat = diagram.elements.iter().all(|el| el.parent.is_none());
    let edges = diagram.relationships.len();
    let work = diagram.elements.len() * edges;
    let small = edges <= FULL_SEARCH_EDGES || (flat && edges <= FULL_SEARCH_FLAT_EDGES);
    if small && work <= FULL_SEARCH_WORK {
        let mut best: Option<(Score, Diagram)> = None;
        let bends: &[f64] = if diagram.relationships.len() <= FULL_SEARCH_EDGES {
            &[0.0, BENDY]
        } else {
            &[0.0]
        };
        for variant in CANDIDATES
            .iter()
            .flat_map(|v| bends.iter().map(move |bend| Variant { bend: *bend, ..*v }))
        {
            let trial =
                finish_variant(draft_variant(diagram, options, direction, variant), options);
            let s = score(&trial, options, true);
            if best.as_ref().is_none_or(|(b, _)| better(&s, b)) {
                best = Some((s, trial));
            }
        }
        if let Some((_, winner)) = best {
            *diagram = winner;
        }
        return;
    }
    let mut best: Option<(Score, Draft)> = None;
    for variant in CANDIDATES.iter().take(LARGE_CANDIDATES) {
        let draft = draft_variant(diagram, options, direction, *variant);
        let s = score(&draft.diagram, options, false);
        if best.as_ref().is_none_or(|(b, _)| better(&s, b)) {
            best = Some((s, draft));
        }
    }
    let Some((_, winner)) = best else {
        return;
    };
    if work > FULL_SEARCH_WORK {
        *diagram = finish_variant(winner, options);
        return;
    }
    // Medium diagrams are routed with both bend penalties and the cleaner
    // result is kept.
    let mut kept: Option<(Score, Diagram)> = None;
    for bend in [0.0, BENDY] {
        let trial = finish_variant(winner.with_bend(bend), options);
        let s = score(&trial, options, true);
        if kept.as_ref().is_none_or(|(k, _)| better(&s, k)) {
            kept = Some((s, trial));
        }
    }
    if let Some((_, result)) = kept {
        *diagram = result;
    }
}
