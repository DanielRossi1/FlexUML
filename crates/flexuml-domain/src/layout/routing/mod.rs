//! Orthogonal connector routing.
//!
//! Stages, each in its own file: `scene` (obstacles), `search` (shortest path
//! on the orthogonal visibility graph with bend and crossing costs), `route`
//! (one relationship), `ports` (port slots per side), `nudge` (ordering and
//! spacing of shared corridors) and `congestion` and `refine` (negotiated-congestion rip-up and reroute).
//! `route_batch` runs them in order; its result depends only on the geometry
//! of the elements and on the routes outside the batch.

mod book;
mod budget;
mod congestion;
mod index;
mod nudge;
mod ports;
mod refine;
mod route;
mod scene;
mod search;
mod selfloop;
#[cfg(test)]
mod tests;

use super::*;
use book::Book;
pub(super) use budget::{exhausted, scoped};
use ports::Polys;
pub(in crate::layout) use route::BEND_COST;
use route::{Effort, Router};
use scene::Scene;

/// Penalty per crossed segment of an already routed edge.
const CROSSING_COST: f64 = 100.0;
/// Factor on the crossing penalty and on the expansion budget of the retry of
/// a route that was not found.
const RELAX: f64 = 0.25;
const RETRY_BUDGET: usize = 4;
/// Crossing penalty of the first pass over a huge diagram.
const HUGE_CROSSING_COST: f64 = 20.0;

/// True when the diagram is huge (see `scene::HUGE_WORK`).
pub(super) fn is_huge(diagram: &Diagram) -> bool {
    diagram.elements.len() * diagram.relationships.len() > scene::HUGE_WORK
}

/// True when the diagram is large enough for the sparse search grid (and the
/// capped repair).
pub(super) fn is_large(diagram: &Diagram) -> bool {
    diagram.elements.len() * diagram.relationships.len() > scene::SPARSE_LANES_WORK
}

/// Interior vertices of a full polyline (the two anchors are implied by the
/// elements). A straight route keeps one midpoint so it is stored explicitly.
pub(super) fn interior_waypoints(points: &[Point]) -> Vec<Point> {
    if points.len() < 2 {
        return Vec::new();
    }
    let (first, last) = (points[0], points[points.len() - 1]);
    let mut interior = points[1..points.len() - 1].to_vec();
    if interior.is_empty() {
        interior.push(Point::new(
            (first.x + last.x) / 2.0,
            (first.y + last.y) / 2.0,
        ));
    }
    interior
}

/// Routes the relationships `batch` (slots, any order) against the stored
/// routes of all the others and returns their stored waypoints. A relationship
/// that cannot be routed is left out of the result. `hint` forces a bend
/// through the point for one relationship when that costs at most 1.5 times
/// the best route.
pub(super) fn route_batch(
    diagram: &Diagram,
    batch: &[usize],
    hint: Option<(usize, Point)>,
    options: &LayoutOptions,
) -> Vec<(usize, Vec<Point>)> {
    route_batch_with(diagram, batch, hint, options, true, route::BEND_COST)
}

/// `route_batch` with the negotiation passes optional: without them only the
/// first pass runs (a quick draft of the routes, used while sizing containers).
pub(super) fn route_batch_with(
    diagram: &Diagram,
    batch: &[usize],
    hint: Option<(usize, Point)>,
    options: &LayoutOptions,
    negotiate: bool,
    bend: f64,
) -> Vec<(usize, Vec<Point>)> {
    route_batch_attempts(
        diagram,
        batch,
        hint,
        options,
        negotiate,
        bend,
        1.0,
        route::EXPANSION_LIMIT,
        Some(route::EXPANSION_LIMIT * RETRY_BUDGET),
        route::ALL_ATTEMPTS,
    )
}

/// `route_batch` for repair: reroutes offenders against every other stored
/// route with a bounded strict search and no relaxed retry. Repair runs on
/// the dense final drawing, where a full-budget search per offender costs
/// seconds, and a relaxed route would usually still break a blocking rule.
pub(super) fn route_batch_repair(
    diagram: &Diagram,
    batch: &[usize],
    options: &LayoutOptions,
    sharing: f64,
) -> Vec<(usize, Vec<Point>)> {
    route_batch_attempts(
        diagram,
        batch,
        None,
        options,
        false,
        route::BEND_COST,
        sharing,
        route::REPAIR_LIMIT,
        None,
        route::STRICT_ATTEMPTS,
    )
}

#[allow(clippy::too_many_arguments)]
fn route_batch_attempts(
    diagram: &Diagram,
    batch: &[usize],
    hint: Option<(usize, Point)>,
    options: &LayoutOptions,
    negotiate: bool,
    bend: f64,
    sharing: f64,
    limit: usize,
    retry: Option<usize>,
    attempts: &'static [(bool, bool)],
) -> Vec<(usize, Vec<Point>)> {
    // A neural architecture draws its skips and straight flow itself, the
    // others are then routed around them.
    let hinted = hint.map(|(slot, _)| slot);
    let own: Vec<usize> = batch
        .iter()
        .copied()
        .filter(|slot| Some(*slot) != hinted)
        .collect();
    let fixed = super::neural::routes(diagram, &own, options);
    let mut drawn;
    let mut rest = batch.to_vec();
    let diagram = if fixed.is_empty() {
        diagram
    } else {
        drawn = diagram.clone();
        for (slot, points) in &fixed {
            drawn.relationships[*slot].waypoints = points.clone();
        }
        rest.retain(|slot| !fixed.iter().any(|(done, _)| done == slot));
        &drawn
    };
    let mut routes = budget::scoped(|| {
        route_batch_budgeted(
            diagram, &rest, hint, options, negotiate, bend, sharing, limit, retry, attempts,
        )
    });
    routes.extend(fixed);
    routes
}

#[allow(clippy::too_many_arguments)]
fn route_batch_budgeted(
    diagram: &Diagram,
    batch: &[usize],
    hint: Option<(usize, Point)>,
    options: &LayoutOptions,
    negotiate: bool,
    bend: f64,
    sharing: f64,
    limit: usize,
    retry: Option<usize>,
    attempts: &'static [(bool, bool)],
) -> Vec<(usize, Vec<Point>)> {
    // A locked route is never re-routed: it stays an obstacle like a route
    // outside the batch.
    let batch: Vec<usize> = batch
        .iter()
        .copied()
        .filter(|slot| !diagram.relationships[*slot].locked)
        .collect();
    let batch = batch.as_slice();
    let scene = Scene::new(diagram, options);
    let mut book = Book::new(diagram, &scene);
    let total = diagram.relationships.len();
    let mut movable = vec![false; total];
    for slot in batch {
        movable[*slot] = true;
    }
    for (slot, rel) in diagram.relationships.iter().enumerate() {
        if !movable[slot] {
            let points = box_points(diagram, rel);
            if points.len() >= 2 {
                book.set(slot, points);
            }
        }
    }
    let router = Router {
        diagram,
        scene: &scene,
        workspace: std::cell::RefCell::new(Default::default()),
    };
    let center = |slot: usize| -> Point {
        let rel = &diagram.relationships[slot];
        let at = |id: &str| {
            scene
                .slot_of
                .get(id)
                .map_or(Point::new(0.0, 0.0), |e| scene.rects[*e].center())
        };
        let (a, b) = (at(&rel.from), at(&rel.to));
        Point::new((a.x - b.x).abs(), (a.y - b.y).abs())
    };
    let mut order: Vec<usize> = batch
        .iter()
        .copied()
        .filter(|slot| {
            let rel = &diagram.relationships[*slot];
            rel.from != rel.to && book.ends[*slot].is_some() && inner::pair(diagram, rel).is_none()
        })
        .collect();
    order.sort_by(|a, b| {
        let (da, db) = (center(*a), center(*b));
        (da.x + da.y)
            .total_cmp(&(db.x + db.y))
            .then_with(|| natural_cmp(&diagram.relationships[*a].id, &diagram.relationships[*b].id))
    });
    order.dedup();
    let mut routed = vec![false; total];
    for slot in &order {
        let point = hint.filter(|(s, _)| s == slot).map(|(_, p)| p);
        let effort = Effort {
            bend,
            crossing: if scene.huge {
                HUGE_CROSSING_COST
            } else {
                CROSSING_COST
            },
            sharing,
            limit,
            weight: 1.3,
            history: None,
            attempts,
            spent: None,
        };
        // A route the search cannot find is retried with a larger budget and
        // cheaper crossings, never left to the default straight line.
        let found = router.route(&book, *slot, point, &effort).or_else(|| {
            let retry = retry?;
            // The first try already ran strict and relaxed. On a huge diagram
            // a bigger budget is not worth its time.
            if scene.huge || budget::exhausted() {
                return None;
            }
            let relaxed = Effort {
                attempts: route::RELAXED_ATTEMPTS,
                crossing: CROSSING_COST * RELAX,
                limit: retry,
                weight: 1.0,
                ..effort
            };
            router.route(&book, *slot, point, &relaxed)
        });
        if let Some(points) = found {
            book.set(*slot, points);
            routed[*slot] = true;
        }
    }
    let ends = book.ends.clone();
    let mut polys: Polys = book.routes.clone();
    for (slot, flag) in routed.iter().enumerate() {
        if !flag {
            movable[slot] = false;
        }
    }
    let settle = |polys: &mut Polys| {
        ports::distribute(&scene, &ends, polys, &movable, options);
        nudge::nudge(&scene, &ends, polys, &movable, options);
    };
    settle(&mut polys);
    if hint.is_none() && negotiate {
        refine::negotiate(&router, &ends, &mut polys, &movable, options, bend, &settle);
        refine::straighten(&router, &mut polys, &movable, &settle);
    }
    ports::fan_out(&scene, &ends, &mut polys, &movable, options);
    let loops = selfloop::route_loops(diagram, &scene, &ends, &mut polys, batch, options);
    // Lines inside a container go last, around every other route.
    let mut drawn: Vec<Vec<Point>> = polys.iter().flatten().cloned().collect();
    let mut held: Vec<(usize, Vec<Point>)> = Vec::new();
    for slot in batch {
        let rel = &diagram.relationships[*slot];
        let Some(ends) = inner::pair(diagram, rel) else {
            continue;
        };
        if let Some(line) = inner::route(diagram, rel, ends, &drawn, options) {
            drawn.push(line.to_vec());
            held.push((*slot, interior_waypoints(&line)));
        }
    }
    order
        .into_iter()
        .filter(|slot| routed[*slot])
        .filter_map(|slot| {
            polys[slot]
                .as_ref()
                .map(|points| (slot, interior_waypoints(points)))
        })
        .chain(loops)
        .chain(held)
        .collect()
}
