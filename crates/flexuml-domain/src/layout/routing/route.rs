//! Routing of one relationship: terminals, obstacle fallbacks and hints.

use super::book::Book;
use super::congestion::History;
use super::scene::Scene;
use super::search::{find_path, simplify, Job, Params, Path, Terminal};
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
    /// Collects the states expanded (for a shared budget).
    pub spent: Option<&'a std::cell::Cell<usize>>,
}

pub(super) struct Router<'a> {
    pub diagram: &'a Diagram,
    pub scene: &'a Scene,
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
        let relationship = &self.diagram.relationships[rel];
        let (from, to) = book.ends[rel]?;
        let (source_el, target_el) = (
            self.diagram.element(&relationship.from)?,
            self.diagram.element(&relationship.to)?,
        );
        let source = Terminal::of_element(source_el, from, book, rel, self.scene.rects[to]);
        let target = Terminal::of_element(target_el, to, book, rel, self.scene.rects[from]);
        let mut related = self.scene.lineage(from);
        related.extend(self.scene.lineage(to));
        // The title bands of containers go first; routes that cannot be found
        // with them are retried without.
        let any_band = self.scene.has_bands();
        for with_bands in [true, false] {
            // Without title bands in the scene the second try is the first again.
            if !with_bands && !any_band {
                break;
            }
            let excluded = self.scene.excluded_for(&[from, to], with_bands);
            let params = Params {
                bend: effort.bend,
                crossing: effort.crossing,
                container: CONTAINER_COST,
                limit: effort.limit,
                sharing: effort.sharing,
                weight: effort.weight,
                spent: effort.spent,
            };
            let job = Job {
                scene: self.scene,
                book,
                rel,
                excluded: &excluded,
                related: &related,
                params: &params,
                history: effort.history,
            };
            let Some(mut best) = find_path(&job, &source, &target) else {
                continue;
            };
            if let Some(point) = hint {
                let via = Terminal::of_point(point);
                let first = find_path(&job, &source, &via);
                let second = find_path(&job, &via, &target);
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
            return Some(best.points);
        }
        None
    }
}
