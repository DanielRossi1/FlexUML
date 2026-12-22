//! Measure-and-pick for auto-layout: a small fixed list of placement
//! variants is laid out, each result is scored with the layout metrics, and
//! the best one is kept.
//!
//! Score: blocking issues first, then planar drawings (of a sane shape) first,
//! then one combined number
//! `crossings + ALPHA * length / diagonal + BETA * density + GAMMA * ln(aspect / 3)`
//! (BETA and GAMMA grow with the number of relationships, the aspect term only
//! counts above 3:1, and a drawing above 6:1 is not "planar first" whatever its
//! crossings: a long strip is not an answer to fewer crossings), where density is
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

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use super::metrics::layout_metrics;
use super::placement::{Bands, Variant, GRID_MAX_NODES, GRID_MIN_NODES};
use super::structural::{
    draft_variant, finish_variant, is_inheritance, place_variant, run_variant, shows_hierarchy,
    Draft,
};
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

/// Aspect ratio up to which a drawing is not penalized (a wide screen is 16:9,
/// diagrams read comfortably a little beyond that).
const ASPECT_OK: f64 = 3.0;
/// Crossings charged per relationship and per e-fold of aspect ratio beyond
/// `ASPECT_OK`: in a 30-relationship diagram a 17:1 strip (ln(17/3) = 1.7)
/// pays 13 crossings, so it beats a compact arrangement only when that one
/// has about that many more.
const GAMMA_PER_RELATIONSHIP: f64 = 0.25;
/// Aspect ratio beyond which a drawing without crossings no longer wins on
/// planarity alone: a strip that long is not an answer to "fewer crossings".
const MAX_PLANAR_ASPECT: f64 = 6.0;

/// Aspect ratio up to which a large structural diagram is not penalized: it
/// is read zoomed, so both of its sides matter.
const LARGE_ASPECT_OK: f64 = 2.0;
/// Crossings charged per inheritance drawn upside down or side by side (a
/// wrapped band runs backwards, a folded layer can put siblings level).
const UPSIDE_DOWN: f64 = 3.0;

const fn variant(bands: Bands, widen_bands: bool, spread: f64) -> Variant {
    Variant {
        bands,
        widen_bands,
        spread,
        bend: 0.0,
        grid: 0,
        shelves: false,
        joint: 0,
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

/// Most elements for which the layered drawing is tried next to the grids.
const LAYERED_MAX: usize = 120;

/// Relationships per element above which only one grid is tried: every trial
/// of such a tangle costs many seconds and none of them reads well.
const TANGLED: usize = 10;

/// Width over height, in tenths, of the grid placements tried on large
/// diagrams.
const GRID_SHAPES: [u8; 3] = [10, 14, 17];

/// True when the diagram is large enough for grid placements and of a kind
/// whose layout shows structure, not flow: a grid would lose the reading
/// direction of activities, state machines or data flows.
fn grid_applies(diagram: &Diagram) -> bool {
    use crate::catalog::DiagramKind;
    let boxes = diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() != "port")
        .count();
    shows_hierarchy(diagram)
        && diagram.kind != DiagramKind::UseCase
        && (GRID_MIN_NODES..=GRID_MAX_NODES).contains(&boxes)
}

/// Independent joint searches on a diagram with packages, and how many of
/// them are routed.
const JOINT_SEARCHES: usize = 16;
const JOINT_ROUTED: usize = 4;

/// True when the diagram has at least two containers holding several boxes
/// and nothing that has to stay where it is.
fn joint_applies(diagram: &Diagram) -> bool {
    let mut held: std::collections::BTreeMap<&str, usize> = Default::default();
    for el in &diagram.elements {
        if el.locked || el.kind.as_str() == "port" {
            return false;
        }
        if let Some(parent) = el.parent.as_deref() {
            *held.entry(parent).or_default() += 1;
        }
    }
    held.values().filter(|n| **n > 1).count() >= 2
}

/// Generalizations and realizations whose general element does not come
/// before the specific one along the flow.
fn upside_down(diagram: &Diagram, direction: LayoutDirection) -> usize {
    let at = |id: &str| {
        diagram.element(id).map(|el| {
            if direction == LayoutDirection::LeftToRight {
                el.x + el.width / 2.0
            } else {
                el.y + el.height / 2.0
            }
        })
    };
    diagram
        .relationships
        .iter()
        .filter(|rel| is_inheritance(rel))
        .filter(|rel| matches!((at(&rel.from), at(&rel.to)), (Some(a), Some(b)) if a <= b))
        .count()
}

/// Lower is better: `(blocking, has crossings, combined)`: a drawing without
/// crossings beats any drawing with some, whatever its size.
type Score = (usize, bool, f64);

fn score(
    diagram: &Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
    count_blocking: bool,
) -> Score {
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
    let rels = diagram.relationships.len() as f64;
    let aspect = aspect_ratio(diagram);
    // Aspect penalty: crossings per relationship and per e-fold of the
    // drawing's aspect ratio beyond ASPECT_OK.
    let large = grid_applies(diagram);
    let wanted = if large { LARGE_ASPECT_OK } else { ASPECT_OK };
    let stretch = (aspect / wanted).ln().max(0.0);
    let upside_down = if shows_hierarchy(diagram) {
        upside_down(diagram, direction)
    } else {
        0
    };
    (
        blocking,
        m.crossings > 0 || aspect > MAX_PLANAR_ASPECT,
        m.crossings as f64
            + ALPHA * length
            + BETA_PER_RELATIONSHIP * rels * m.density
            + GAMMA_PER_RELATIONSHIP * rels * stretch
            + UPSIDE_DOWN * upside_down as f64,
    )
}

/// Long side over short side of the bounding box of all elements (1 when the
/// drawing is empty or flat).
fn aspect_ratio(diagram: &Diagram) -> f64 {
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for el in diagram
        .elements
        .iter()
        .filter(|el| el.kind.as_str() != "port")
    {
        x0 = x0.min(el.x);
        y0 = y0.min(el.y);
        x1 = x1.max(el.x + el.width);
        y1 = y1.max(el.y + el.height);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        w.max(h) / w.min(h)
    } else {
        1.0
    }
}

fn better(a: &Score, b: &Score) -> bool {
    a.0.cmp(&b.0)
        .then(a.1.cmp(&b.1))
        .then(a.2.total_cmp(&b.2))
        .is_lt()
}

/// Upper bound on worker threads when `FLEXUML_THREADS` is not set.
const MAX_DEFAULT_THREADS: usize = 8;

thread_local! {
    /// Per-thread override of the worker count (tests, embedders).
    static THREAD_OVERRIDE: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Worker count: the thread-local override, else `FLEXUML_THREADS` (read
/// once), else the available parallelism capped at `MAX_DEFAULT_THREADS`.
pub fn worker_count() -> usize {
    static CONFIGURED: OnceLock<usize> = OnceLock::new();
    if let Some(n) = THREAD_OVERRIDE.with(Cell::get) {
        return n.max(1);
    }
    *CONFIGURED.get_or_init(|| {
        std::env::var("FLEXUML_THREADS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|n| *n >= 1)
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map_or(1, usize::from)
                    .min(MAX_DEFAULT_THREADS)
            })
    })
}

/// Runs `f` with the layout worker count forced to `threads` on this thread.
/// The result of a layout never depends on it. This is for tests.
#[doc(hidden)]
pub fn with_thread_count<R>(threads: usize, f: impl FnOnce() -> R) -> R {
    let previous = THREAD_OVERRIDE.with(|c| c.replace(Some(threads)));
    let out = f();
    THREAD_OVERRIDE.with(|c| c.set(previous));
    out
}

/// `(0..n).map(job)` evaluated on up to `worker_count()` scoped threads. The
/// results come back in index order, so reducing them sequentially is
/// identical to the sequential loop.
fn par_map<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let workers = worker_count().min(n);
    if workers <= 1 {
        return (0..n).map(job).collect();
    }
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let value = job(i);
                slots.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(value);
            });
        }
    });
    slots
        .into_inner()
        .unwrap_or_else(|e| e.into_inner())
        .into_iter()
        .map(|v| v.expect("every job ran"))
        .collect()
}

/// Lays out `diagram` with the best of the candidate placements: the layered
/// ones and, on large structural diagrams, the grid ones.
pub(super) fn layout_structural(
    diagram: &mut Diagram,
    options: &LayoutOptions,
    direction: LayoutDirection,
) {
    if !grid_applies(diagram) {
        return layout_layered(diagram, options, direction);
    }
    let base = diagram.clone();
    if joint_applies(&base) {
        layout_jointly(diagram, options, direction);
        if score(diagram, options, direction, true).0 == 0 {
            return;
        }
        // Something blocks: the other placements may do without it.
        let joint = std::mem::replace(diagram, base.clone());
        layout_grid(diagram, options, direction);
        if better(
            &score(&joint, options, direction, true),
            &score(diagram, options, direction, true),
        ) {
            *diagram = joint;
        }
        return;
    }
    layout_grid(diagram, options, direction);
}

/// Packages searched together with their content: several searches, the
/// most promising of them routed.
fn layout_jointly(diagram: &mut Diagram, options: &LayoutOptions, direction: LayoutDirection) {
    let base: &Diagram = diagram;
    let placed = par_map(JOINT_SEARCHES, |i| {
        let variant = Variant {
            joint: i as u8 + 1,
            ..CANDIDATES[0]
        };
        place_variant(base, options, direction, variant)
    });
    let mut order: Vec<usize> = (0..placed.len()).collect();
    order.sort_by(|a, b| placed[*a].price.total_cmp(&placed[*b].price).then(a.cmp(b)));
    order.truncate(JOINT_ROUTED);
    let trials = par_map(order.len(), |i| {
        let trial = placed[order[i]].route(options);
        (score(&trial, options, direction, true), trial)
    });
    let mut best: Option<(Score, Diagram)> = None;
    for (s, trial) in trials {
        if best.as_ref().is_none_or(|(b, _)| better(&s, b)) {
            best = Some((s, trial));
        }
    }
    if let Some((_, winner)) = best {
        *diagram = winner;
    }
}

/// The layered placements against the grid ones.
fn layout_grid(diagram: &mut Diagram, options: &LayoutOptions, direction: LayoutDirection) {
    let base = diagram.clone();
    let boxes = base.elements.len();
    // The layered drawing of a huge dense diagram is slow and never the
    // better one. Of a sparse one (chains, trees) it is quick and often
    // cannot be bettered.
    let sparse = base.relationships.len() * 10 < boxes * 11;
    let tangled = base.relationships.len() > TANGLED * boxes;
    let layered_first = (boxes <= LAYERED_MAX || sparse) && !tangled;
    if layered_first {
        layout_layered(diagram, options, direction);
        // A planar drawing of a huge diagram is good enough to stop at.
        if boxes > LAYERED_MAX {
            let m = layout_metrics(diagram, options);
            if m.crossings == 0 && m.blocking_by_kind.is_empty() {
                return;
            }
        }
    }
    // Containers can also be packed in columns.
    let nested = base.elements.iter().any(|el| el.parent.is_some());
    let mut shapes: Vec<(u8, bool)> = [false, true]
        .into_iter()
        .filter(|shelves| nested || !shelves)
        .flat_map(|shelves| GRID_SHAPES.map(|grid| (grid, shelves)))
        .collect();
    if tangled {
        shapes = vec![(GRID_SHAPES[1], false)];
    }
    // Scoring a dense drawing is slow too, so it runs on the workers.
    let trials = par_map(shapes.len(), |i| {
        let (grid, shelves) = shapes[i];
        let variant = Variant {
            grid,
            shelves,
            ..CANDIDATES[0]
        };
        let trial = run_variant(&base, options, direction, variant);
        (score(&trial, options, direction, true), trial)
    });
    let mut best = layered_first.then(|| score(diagram, options, direction, true));
    for (s, trial) in trials {
        if best.as_ref().is_none_or(|b| better(&s, b)) {
            best = Some(s);
            *diagram = trial;
        }
    }
}

fn layout_layered(diagram: &mut Diagram, options: &LayoutOptions, direction: LayoutDirection) {
    let flat = diagram.elements.iter().all(|el| el.parent.is_none());
    let edges = diagram.relationships.len();
    let work = diagram.elements.len() * edges;
    let small = edges <= FULL_SEARCH_EDGES || (flat && edges <= FULL_SEARCH_FLAT_EDGES);
    if small && work <= FULL_SEARCH_WORK {
        let bends: &[f64] = if diagram.relationships.len() <= FULL_SEARCH_EDGES {
            &[0.0, BENDY]
        } else {
            &[0.0]
        };
        let variants: Vec<Variant> = CANDIDATES
            .iter()
            .flat_map(|v| bends.iter().map(move |bend| Variant { bend: *bend, ..*v }))
            .collect();
        let base: &Diagram = diagram;
        let trials = par_map(variants.len(), |i| {
            let trial = finish_variant(
                draft_variant(base, options, direction, variants[i]),
                options,
            );
            (score(&trial, options, direction, true), trial)
        });
        let mut best: Option<(Score, Diagram)> = None;
        for (s, trial) in trials {
            if best.as_ref().is_none_or(|(b, _)| better(&s, b)) {
                best = Some((s, trial));
            }
        }
        if let Some((_, winner)) = best {
            *diagram = winner;
        }
        return;
    }
    let base: &Diagram = diagram;
    let drafts = par_map(LARGE_CANDIDATES.min(CANDIDATES.len()), |i| {
        let draft = draft_variant(base, options, direction, CANDIDATES[i]);
        (score(&draft.diagram, options, direction, false), draft)
    });
    let mut best: Option<(Score, Draft)> = None;
    for (s, draft) in drafts {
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
    let bends = [0.0, BENDY];
    let trials = par_map(bends.len(), |i| {
        let trial = finish_variant(winner.with_bend(bends[i]), options);
        (score(&trial, options, direction, true), trial)
    });
    let mut kept: Option<(Score, Diagram)> = None;
    for (s, trial) in trials {
        if kept.as_ref().is_none_or(|(k, _)| better(&s, k)) {
            kept = Some((s, trial));
        }
    }
    if let Some((_, result)) = kept {
        *diagram = result;
    }
}
