//! Negotiated-congestion routing (PathFinder, McMurchie and Ebeling).
//!
//! After the first pass every route that shares a resource (crosses or runs
//! too close to another route) is ripped up and routed again, for a fixed
//! small number of passes. Cost of a move = (base + history) x present
//! congestion: the history of a contested cell grows with every pass it stays
//! contested, and the factor on crossings and shared runs grows with the pass
//! number. The passes are bounded by iteration counts only and the best state
//! seen is kept, so the result is deterministic and never worse than the
//! first pass.

use std::collections::BTreeSet;

use super::book::Book;
use super::congestion::{self, History};
use super::route::{Effort, Router};
use super::*;
use ports::Polys;

/// Negotiation passes.
const PASSES: usize = 5;
/// History added per conflict and pass.
const HISTORY_STEP: f64 = 30.0;
/// Present-congestion factor: `1 + PRESENT_GROWTH * pass`.
const PRESENT_GROWTH: f64 = 0.6;
/// Crossing penalty of the first pass (the base of the negotiation).
const BASE_CROSSING: f64 = 100.0;
/// States one search may expand (iteration budget, not a timer).
const LIMIT: usize = 6_000;
/// States all the searches of one negotiation pass may expand together.
const BUDGET: usize = 60_000;
/// A new route may have this many bends more than the old one, and be this
/// much longer (factor, plus slack).
const EXTRA_BENDS: usize = 2;
/// A negotiated route never gets more bends than this (a route that already
/// has more keeps its count).
const MAX_BENDS: usize = 8;
const GROWTH: f64 = 2.0;
const GROWTH_SLACK: f64 = 100.0;
/// Heuristic weight of the searches (faster, slightly longer routes).
const WEIGHT: f64 = 1.3;
/// Length counts a little so equal conflicts prefer the shorter drawing.
const LENGTH_PRICE: f64 = 0.002;

pub(super) fn length(points: &[Point]) -> f64 {
    points.windows(2).map(|w| segment_length(w[0], w[1])).sum()
}

fn bends(points: &[Point]) -> usize {
    points.len().saturating_sub(2)
}

fn score(polys: &Polys, conflicts: &[congestion::Conflict]) -> f64 {
    let total: f64 = polys.iter().flatten().map(|p| length(p)).sum();
    congestion::penalty(conflicts) + LENGTH_PRICE * total
}

/// Runs the passes on `polys`; `settle` re-spaces ports and corridors after
/// each pass. Only movable routes are rerouted.
pub(super) fn negotiate(
    router: &Router,
    ends: &[Option<(usize, usize)>],
    polys: &mut Polys,
    movable: &[bool],
    options: &LayoutOptions,
    bend: f64,
    settle: &dyn Fn(&mut Polys),
) {
    let scene = router.scene;
    let diagram = router.diagram;
    let mut history = History::default();
    let spent = std::cell::Cell::new(0usize);
    let mut found = congestion::find(scene, ends, polys, movable, options);
    let mut best = polys.clone();
    let mut best_score = score(polys, &found);
    for pass in 1..=PASSES {
        if found.is_empty() || super::budget::exhausted() {
            break;
        }
        history.add(&found, HISTORY_STEP);
        spent.set(0);
        let present = 1.0 + PRESENT_GROWTH * pass as f64;
        let effort = Effort {
            bend,
            crossing: BASE_CROSSING * present,
            sharing: present,
            limit: LIMIT,
            weight: WEIGHT,
            history: Some(&history),
            attempts: route::STRICT_ATTEMPTS,
            spent: Some(&spent),
        };
        let mut involved: BTreeSet<usize> = BTreeSet::new();
        for c in &found {
            for rel in [c.a, c.b] {
                if movable[rel] {
                    involved.insert(rel);
                }
            }
        }
        let mut order: Vec<usize> = involved.into_iter().collect();
        order.sort_by(|a, b| {
            natural_cmp(&diagram.relationships[*a].id, &diagram.relationships[*b].id)
        });
        let mut book = Book::new(diagram, scene);
        for (rel, poly) in polys.iter().enumerate() {
            if let Some(points) = poly {
                book.set(rel, points.clone());
            }
        }
        for rel in order {
            if spent.get() >= BUDGET || super::budget::exhausted() {
                break;
            }
            let Some(old) = polys[rel].clone() else {
                continue;
            };
            book.clear(rel);
            let kept = router.route(&book, rel, None, &effort).filter(|new| {
                bends(new) <= (bends(&old) + EXTRA_BENDS).min(bends(&old).max(MAX_BENDS))
                    && length(new) <= length(&old) * GROWTH + GROWTH_SLACK
            });
            let points = kept.unwrap_or(old);
            book.set(rel, points.clone());
            polys[rel] = Some(points);
        }
        settle(polys);
        found = congestion::find(scene, ends, polys, movable, options);
        let current = score(polys, &found);
        let stalled = (current - best_score).abs() < 1e-9;
        if current + 1e-9 < best_score {
            best_score = current;
            best = polys.clone();
        } else if stalled {
            break;
        }
    }
    *polys = best;
}

/// Bend penalty of the last-resort search for routes with too many bends.
const STRAIGHT_BEND: f64 = 400.0;

/// Re-routes every movable route with more than `MAX_BENDS` bends with a much
/// higher bend penalty, keeping the new route when it has fewer bends and
/// stays within a few times the old length.
pub(super) fn straighten(
    router: &Router,
    polys: &mut Polys,
    movable: &[bool],
    settle: &dyn Fn(&mut Polys),
) {
    let (scene, diagram) = (router.scene, router.diagram);
    // The bend-heavy routes of a huge diagram are left as they are: each
    // search over the dense drawing costs a large share of the whole routing.
    if scene.huge || super::budget::exhausted() {
        return;
    }
    let crooked: Vec<usize> = (0..polys.len())
        .filter(|rel| movable[*rel])
        .filter(|rel| polys[*rel].as_ref().is_some_and(|p| bends(p) > MAX_BENDS))
        .collect();
    if crooked.is_empty() {
        return;
    }
    let mut book = Book::new(diagram, scene);
    for (rel, poly) in polys.iter().enumerate() {
        if let Some(points) = poly {
            book.set(rel, points.clone());
        }
    }
    let effort = Effort {
        bend: STRAIGHT_BEND,
        crossing: BASE_CROSSING,
        sharing: 1.0,
        limit: route::EXPANSION_LIMIT,
        weight: 1.0,
        history: None,
        attempts: route::ALL_ATTEMPTS,
        spent: None,
    };
    let mut changed = false;
    for rel in crooked {
        if super::budget::exhausted() {
            break;
        }
        let Some(mut old) = polys[rel].clone() else {
            continue;
        };
        book.clear(rel);
        old = shortcut(router, &book, rel, old);
        if bends(&old) <= MAX_BENDS {
            book.set(rel, old.clone());
            polys[rel] = Some(old);
            changed = true;
            continue;
        }
        let better = router
            .route(&book, rel, None, &effort)
            .filter(|new| bends(new) < bends(&old) && length(new) <= length(&old) * 3.0);
        let points = better.unwrap_or(old);
        book.set(rel, points.clone());
        polys[rel] = Some(points);
        changed = true;
    }
    if changed {
        settle(polys);
    }
}

/// Replaces stretches of a staircase by one corner where the corner's two
/// segments are free: clear of obstacles and the ends' own boxes, with no
/// more crossings than the stretch they replace and no run beside another
/// route. Repeats until nothing changes.
fn shortcut(router: &Router, book: &Book, rel: usize, mut points: Vec<Point>) -> Vec<Point> {
    let scene = router.scene;
    let Some((from, to)) = book.ends[rel] else {
        return points;
    };
    let excluded = scene.excluded_for(&[from, to], true);
    let shrink = |r: Rect| Rect {
        x: r.x + 2.0,
        y: r.y + 2.0,
        w: (r.w - 4.0).max(0.0),
        h: (r.h - 4.0).max(0.0),
    };
    let bodies = [shrink(scene.rects[from]), shrink(scene.rects[to])];
    let zones = scene.end_zones(from, to);
    let lane = scene.edge_edge + 0.3;
    let free = |a: Point, b: Point| -> bool {
        !scene.blocked(&excluded, a, b)
            && !bodies.iter().any(|r| segment_intersects_rect(a, b, *r))
            && !Scene::in_zones(&zones, a, b)
            && book.parallel_within(rel, a, b, lane) == 0
    };
    let cost = |pts: &[Point]| -> usize {
        pts.windows(2)
            .map(|w| book.crossings(scene, rel, w[0], w[1]))
            .sum()
    };
    'again: loop {
        let n = points.len();
        if n < 5 {
            return points;
        }
        for i in 1..n - 3 {
            for j in (i + 3..n - 1).rev() {
                let (a, b) = (points[i], points[j]);
                for corner in [Point::new(a.x, b.y), Point::new(b.x, a.y)] {
                    if !free(a, corner) || !free(corner, b) {
                        continue;
                    }
                    if cost(&[a, corner, b]) > cost(&points[i..=j]) {
                        continue;
                    }
                    let mut next: Vec<Point> = points[..i].to_vec();
                    next.extend([a, corner, b]);
                    next.extend_from_slice(&points[j + 1..]);
                    points = super::search::simplify(next);
                    continue 'again;
                }
            }
        }
        return points;
    }
}
