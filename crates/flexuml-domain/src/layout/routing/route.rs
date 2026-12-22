//! Routing of one relationship: terminals, obstacle fallbacks and hints.

use super::book::Book;
use super::congestion::History;
use super::scene::Scene;
use super::search::{find_path, simplify, Job, Params, Path, Spacing, Terminal, Workspace};
use super::*;

/// Penalty of a bend in a normal search, in length units.
pub(in crate::layout) const BEND_COST: f64 = 48.0;
/// Surcharge per unrelated container a move runs through.
const CONTAINER_COST: f64 = 0.25;
/// States one search may expand.
pub(super) const EXPANSION_LIMIT: usize = 400_000;
/// A route through the hint point wins while it costs at most this factor of
/// the unconstrained best route.
const HINT_FACTOR: f64 = 1.5;

/// Every fallback: strict with stubs, relaxed with stubs, relaxed bare.
pub(super) const ALL_ATTEMPTS: &[(bool, bool)] = &[(true, true), (false, true), (false, false)];
/// The retry of a route that was not found: strictness already failed.
pub(super) const RELAXED_ATTEMPTS: &[(bool, bool)] = &[(false, true), (false, false)];
/// One strict attempt with stubs: a negotiation reroute or repair pass keeps
/// its old route when no strict route is found.
pub(super) const STRICT_ATTEMPTS: &[(bool, bool)] = &[(true, true)];
/// States one repair search may expand: repair runs on the dense final
/// drawing, where a full-budget search per offender costs seconds.
pub(super) const REPAIR_LIMIT: usize = 150_000;

/// Heuristic weight of a draft search, far from optimal and quick.
const DRAFT_WEIGHT: f64 = 3.0;

/// How hard one search works and what it charges.
pub(super) struct Effort<'a> {
    /// Penalty of a bend, in length units.
    pub bend: f64,
    /// Penalty per crossed segment of an already routed edge.
    pub crossing: f64,
    /// Factor on the surcharge of running along another route.
    pub sharing: f64,
    /// States one search may expand (a deterministic time budget).
    pub limit: usize,
    /// Weight of the heuristic (1.0 is optimal).
    pub weight: f64,
    pub history: Option<&'a History>,
    /// Attempts in order: `(strict, stub rule)`.
    pub attempts: &'static [(bool, bool)],
    /// Collects the states expanded (for a shared budget).
    pub spent: Option<&'a std::cell::Cell<usize>>,
}

pub(super) struct Router<'a> {
    pub diagram: &'a Diagram,
    pub scene: &'a Scene,
    pub workspace: std::cell::RefCell<Workspace>,
}

impl Router<'_> {
    /// Cheapest route of relationship `rel` against the routes in `book`, as a
    /// full polyline.
    pub fn route(
        &self,
        book: &Book,
        rel: usize,
        hint: Option<Point>,
        effort: &Effort,
    ) -> Option<Vec<Point>> {
        let used = std::cell::Cell::new(0usize);
        // Out of budget: a greedy search with soft rules still finds a way
        // around the elements for most routes.
        let draft;
        let effort = if super::budget::exhausted() {
            draft = Effort {
                limit: effort.limit.min(super::budget::DRAFT_LIMIT),
                weight: DRAFT_WEIGHT,
                attempts: RELAXED_ATTEMPTS,
                ..*effort
            };
            &draft
        } else {
            effort
        };
        let found = self.route_within(book, rel, hint, effort, &used);
        super::budget::spend(used.get());
        if let Some(spent) = effort.spent {
            spent.set(spent.get() + used.get());
        }
        found
    }

    fn route_within(
        &self,
        book: &Book,
        rel: usize,
        hint: Option<Point>,
        effort: &Effort,
        used: &std::cell::Cell<usize>,
    ) -> Option<Vec<Point>> {
        let relationship = &self.diagram.relationships[rel];
        let (from, to) = book.ends[rel]?;
        let (source_el, target_el) = (
            self.diagram.element(&relationship.from)?,
            self.diagram.element(&relationship.to)?,
        );
        let mut related = self.scene.lineage(from);
        related.extend(self.scene.lineage(to));
        let any_band = self.scene.has_bands();
        // All the attempts for one route share a budget: a route that is
        // walled in or needs a huge detour must not burn the full limit in
        // every fallback.
        let cap = effort.limit + effort.limit / 2;
        // The title bands of containers go first: every level of strictness
        // is tried with them before a route may cross one. Strict first
        // (clearance is a hard rule, stubs at both ends), then relaxed
        // (clearance is a price), finally without the stub rule.
        // A pinned side is honoured first. When no route exists with it the
        // route falls back to automatic ports (the stored preference stays and
        // the checker reports the mismatch).
        let pinned = relationship.source_side.is_some() || relationship.target_side.is_some();
        for restricted in [true, false] {
            if !restricted && !pinned {
                break;
            }
            let (source_side, target_side) = if restricted {
                (relationship.source_side, relationship.target_side)
            } else {
                (None, None)
            };
            let round_start = used.get();
            for with_bands in [true, false] {
                // Without title bands in the scene the second round is the first again.
                if !with_bands && !any_band {
                    break;
                }
                for (strict, with_stub) in effort.attempts.iter().copied() {
                    // A pinned side needs a proper stub at its port: the bare
                    // attempt could graze the border of the element.
                    if restricted && pinned && !with_stub {
                        continue;
                    }
                    let spacing = Spacing {
                        port_step: (self.scene.edge_edge + 1.0)
                            .max(self.scene.text_gap[rel])
                            .max(self.scene.bundle_room[rel]),
                        stub: if with_stub { self.scene.node_edge } else { 0.0 },
                        half_lanes: self.scene.bundle[rel] >= 4
                            && self.scene.bundle[rel].is_multiple_of(2),
                        lane_bundle: self.scene.bundle[rel] >= 3,
                    };
                    let source = Terminal::of_element(
                        source_el,
                        from,
                        book,
                        rel,
                        self.scene.rects[to],
                        spacing,
                        source_side,
                    );
                    let target = Terminal::of_element(
                        target_el,
                        to,
                        book,
                        rel,
                        self.scene.rects[from],
                        spacing,
                        target_side,
                    );
                    let left = cap.saturating_sub(used.get() - round_start);
                    if left == 0 {
                        break;
                    }
                    let found = self.attempt(
                        book, rel, hint, effort, strict, with_bands, &related, &source, &target,
                        used, left,
                    );
                    if let Some(points) = found {
                        return Some(points);
                    }
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn attempt(
        &self,
        book: &Book,
        rel: usize,
        hint: Option<Point>,
        effort: &Effort,
        strict: bool,
        with_bands: bool,
        related: &[usize],
        source: &Terminal,
        target: &Terminal,
        used: &std::cell::Cell<usize>,
        left: usize,
    ) -> Option<Vec<Point>> {
        let (from, to) = book.ends[rel]?;
        let excluded = self.scene.excluded_for(&[from, to], with_bands);
        let params = Params {
            bend: effort.bend,
            crossing: effort.crossing,
            container: CONTAINER_COST,
            limit: effort.limit.min(left),
            strict,
            sharing: effort.sharing,
            weight: effort.weight,
            spent: Some(used),
        };
        let own_zones = self.scene.end_zones(from, to);
        let job = Job {
            own_zones: &own_zones,
            scene: self.scene,
            book,
            rel,
            excluded: &excluded,
            related,
            params: &params,
            history: effort.history,
        };
        let mut workspace = self.workspace.borrow_mut();
        let mut best = find_path(&job, source, target, &mut workspace)?;
        if let Some(point) = hint {
            let via = Terminal::of_point(point);
            let first = find_path(&job, source, &via, &mut workspace);
            let second = find_path(&job, &via, target, &mut workspace);
            if let (Some(first), Some(second)) = (first, second) {
                let cost = first.cost + second.cost;
                if cost <= best.cost * HINT_FACTOR + 1e-9 {
                    let mut points = first.points;
                    points.extend(second.points.into_iter().skip(1));
                    best = Path {
                        cost,
                        points: simplify(points),
                    };
                }
            }
        }
        Some(best.points)
    }
}
