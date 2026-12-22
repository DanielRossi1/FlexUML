//! Final repair of a routed drawing: relationships that still break a blocking
//! route rule (through a node, overlap, too close, near a node) are rerouted
//! together against the routes that are fine, and a corridor that is too
//! narrow for its routes is widened (see `widen`). A round is kept only when
//! it lowers the number of such issues.

use super::*;

fn is_blocking_route_issue(kind: LayoutIssueKind) -> bool {
    matches!(
        kind,
        LayoutIssueKind::EdgeThroughNode
            | LayoutIssueKind::EdgeNearNode
            | LayoutIssueKind::EdgeAlongBorder
            | LayoutIssueKind::EdgeOverlap
            | LayoutIssueKind::EdgeTooClose
    )
}

/// Reroute rounds without progress allowed before a corridor is widened.
const ROUNDS: usize = 2;
/// Corridors widened at most.
const WIDENINGS: usize = 6;
/// Price levels tried (each doubles the sharing factor).
const LEVELS: usize = 1;
/// Price factor of running along another route while repairing.
const REPAIR_SHARING: f64 = 4.0;
/// Relationships a large diagram may reroute in all its repair passes (each
/// reroute searches the dense drawing; the rest keep their routes).
const LARGE_REPAIR_BUDGET: usize = 120;
/// The same for a huge diagram.
const HUGE_REPAIR_BUDGET: usize = 40;

struct Offence {
    count: usize,
    ids: Vec<String>,
    /// Pairs of relationships that run too close or overlap.
    pairs: Vec<Vec<String>>,
}

fn offences(diagram: &Diagram, options: &LayoutOptions) -> Offence {
    let issues: Vec<LayoutIssue> = check_layout(diagram, options)
        .into_iter()
        .filter(|issue| is_blocking_route_issue(issue.kind))
        .collect();
    // A locked route is never repaired by rerouting.
    let locked = |id: &String| {
        diagram
            .relationships
            .iter()
            .any(|r| r.locked && r.id == *id)
    };
    let ids: BTreeSet<String> = issues
        .iter()
        .flat_map(|issue| issue.relationships.clone())
        .filter(|id| !locked(id))
        .collect();
    let pairs = issues
        .iter()
        .filter(|issue| {
            matches!(
                issue.kind,
                LayoutIssueKind::EdgeOverlap | LayoutIssueKind::EdgeTooClose
            ) && issue.relationships.len() == 2
        })
        .map(|issue| issue.relationships.clone())
        .collect();
    Offence {
        count: issues.len(),
        ids: ids.into_iter().collect(),
        pairs,
    }
}

/// Reroutes `ids` (a quick pass: no negotiation) on a copy.
fn rerouted(diagram: &Diagram, ids: &[String], options: &LayoutOptions, sharing: f64) -> Diagram {
    let mut trial = diagram.clone();
    let slots: Vec<usize> = ids
        .iter()
        .filter_map(|id| trial.relationships.iter().position(|rel| rel.id == *id))
        .collect();
    let routes = routing::route_batch_repair(&trial, &slots, options, sharing);
    for (slot, points) in routes {
        trial.relationships[slot].waypoints = points;
    }
    trial
}

/// Reroutes the offenders of `diagram`, pricing shared lanes higher after
/// each failed try, while that lowers the number of issues.
fn improve(diagram: &mut Diagram, now: &mut Offence, options: &LayoutOptions, budget: &mut usize) {
    let (mut level, mut tries) = (0, 0);
    while level < LEVELS && tries < ROUNDS && now.count > 0 && !routing::exhausted() {
        let take = now.ids.len().min(*budget);
        if take == 0 {
            return;
        }
        *budget -= take;
        tries += 1;
        let sharing = REPAIR_SHARING * f64::from(1u32 << level);
        let trial = rerouted(diagram, &now.ids[..take], options, sharing);
        let next = offences(&trial, options);
        if next.count >= now.count {
            level += 1;
            continue;
        }
        *diagram = trial;
        *now = next;
    }
}

/// Reroutes one offender at a time against all the other routes: a batch
/// moves every offender at once and can trade one conflict for another.
fn improve_singly(
    diagram: &mut Diagram,
    now: &mut Offence,
    options: &LayoutOptions,
    budget: &mut usize,
) {
    for id in now.ids.clone() {
        if now.count == 0 || *budget == 0 || routing::exhausted() {
            return;
        }
        if !now.ids.contains(&id) {
            continue;
        }
        *budget -= 1;
        let trial = rerouted(diagram, std::slice::from_ref(&id), options, REPAIR_SHARING);
        let next = offences(&trial, options);
        if next.count < now.count {
            *diagram = trial;
            *now = next;
        }
    }
}

pub(super) fn repair_routes(diagram: &mut Diagram, options: &LayoutOptions) {
    repair_blocking(diagram, options);
    untangle_ports(diagram, options);
}

fn repair_blocking(diagram: &mut Diagram, options: &LayoutOptions) {
    let mut budget = if routing::is_huge(diagram) {
        HUGE_REPAIR_BUDGET
    } else if routing::is_large(diagram) {
        LARGE_REPAIR_BUDGET
    } else {
        usize::MAX
    };
    // Nothing is gained by repairing a drawing that ran out of budget.
    if routing::exhausted() {
        return;
    }
    let mut now = offences(diagram, options);
    improve(diagram, &mut now, options, &mut budget);
    let mut skip = 0;
    for _ in 0..WIDENINGS {
        if now.count == 0 || routing::exhausted() {
            break;
        }
        let mut widened = diagram.clone();
        if !widen::widen_nth(&mut widened, options, &now.pairs, skip) {
            break;
        }
        let before = now.count;
        let mut next = offences(&widened, options);
        improve(&mut widened, &mut next, options, &mut budget);
        if next.count >= before {
            skip += 1;
            continue;
        }
        *diagram = widened;
        now = next;
        skip = 0;
    }
    improve_singly(diagram, &mut now, options, &mut budget);
}

/// Lines over texts that are looked at, and how far a leg is slid to try.
const SWAPS: usize = 8;
const SLIDES: [f64; 4] = [16.0, -16.0, 24.0, -24.0];

/// The full polyline of a route with the lateral place of the port at one end
/// moved to `to`, together with the leg that leaves it.
fn with_port_at(points: &[Point], at_start: bool, horizontal: bool, to: f64) -> Vec<Point> {
    let mut points = points.to_vec();
    if !at_start {
        points.reverse();
    }
    let across = |p: &Point| if horizontal { p.y } else { p.x };
    let from = across(&points[0]);
    for point in points
        .iter_mut()
        .take_while(|p| (across(p) - from).abs() < 0.05)
    {
        if horizontal {
            point.y = to;
        } else {
            point.x = to;
        }
    }
    if !at_start {
        points.reverse();
    }
    points
}

/// Where a route leaves one of its elements: the leg direction, the side
/// coordinate and the place along the side.
fn port_of(points: &[Point], at_start: bool) -> (bool, f64, f64) {
    let n = points.len();
    let (end, next) = if at_start {
        (points[0], points[1])
    } else {
        (points[n - 1], points[n - 2])
    };
    if (end.y - next.y).abs() < 0.05 {
        (true, end.x, end.y)
    } else {
        (false, end.y, end.x)
    }
}

/// The diagram with the ports of `a` and `b` on their shared element traded,
/// when both sit on one side of it.
fn swapped(diagram: &Diagram, a: &str, b: &str) -> Option<Diagram> {
    let find = |id: &str| diagram.relationships.iter().position(|r| r.id == id);
    let (i, j) = (find(a)?, find(b)?);
    let (first, second) = (&diagram.relationships[i], &diagram.relationships[j]);
    if first.locked || second.locked || first.from == first.to || second.from == second.to {
        return None;
    }
    let (p, q) = (box_points(diagram, first), box_points(diagram, second));
    if p.len() < 2 || q.len() < 2 {
        return None;
    }
    for (first_start, element) in [(true, &first.from), (false, &first.to)] {
        for (second_start, other) in [(true, &second.from), (false, &second.to)] {
            if element != other {
                continue;
            }
            let (flat, side, lat) = port_of(&p, first_start);
            let (other_flat, other_side, other_lat) = port_of(&q, second_start);
            if flat != other_flat || (side - other_side).abs() > 0.05 {
                continue;
            }
            let mut trial = diagram.clone();
            let moved = with_port_at(&p, first_start, flat, other_lat);
            trial.relationships[i].waypoints = routing::interior_waypoints(&moved);
            let moved = with_port_at(&q, second_start, flat, lat);
            trial.relationships[j].waypoints = routing::interior_waypoints(&moved);
            return Some(trial);
        }
    }
    None
}

/// The diagram with one inner leg of `rel` moved sideways by `by`.
fn slid(
    diagram: &Diagram,
    rel: &str,
    leg: usize,
    by: f64,
    options: &LayoutOptions,
) -> Option<Diagram> {
    let slot = diagram.relationships.iter().position(|r| r.id == rel)?;
    let found = &diagram.relationships[slot];
    if found.locked || found.from == found.to {
        return None;
    }
    let mut points = box_points(diagram, found);
    // Only a leg with a leg on each side can move without touching a port.
    if leg == 0 || leg + 2 >= points.len() {
        return None;
    }
    if (points[leg].x - points[leg + 1].x).abs() < 0.05 {
        points[leg].x += by;
        points[leg + 1].x += by;
    } else {
        points[leg].y += by;
        points[leg + 1].y += by;
    }
    // Both ends keep a full stub that leaves in the same direction: a leg
    // slid onto the border of its own element would hide behind it.
    let before = box_points(diagram, found);
    let n = points.len();
    let keeps = |end: usize, next: usize| {
        let (old_x, old_y) = (
            before[next].x - before[end].x,
            before[next].y - before[end].y,
        );
        let (x, y) = (
            points[next].x - points[end].x,
            points[next].y - points[end].y,
        );
        x * old_x + y * old_y > 0.0 && x.hypot(y) >= options.node_edge - 0.5
    };
    if !keeps(0, 1) || !keeps(n - 1, n - 2) {
        return None;
    }
    let mut trial = diagram.clone();
    trial.relationships[slot].waypoints = routing::interior_waypoints(&points);
    Some(trial)
}

/// True when every leg of the relationships `ids` is horizontal or vertical,
/// ends included. A moved port can leave the side of the element at the other
/// end, and the line to it then slants.
fn square(diagram: &Diagram, ids: &[String]) -> bool {
    diagram
        .relationships
        .iter()
        .filter(|rel| ids.contains(&rel.id))
        .all(|rel| {
            segments_of(&relationship_points(diagram, rel))
                .iter()
                .all(|(a, b)| (a.x - b.x).abs() < 0.05 || (a.y - b.y).abs() < 0.05)
        })
}

/// A line over the text of a neighbour often means that their ports are the
/// wrong way round, or that a leg runs where the text has to be. A trade of
/// ports or a slide of the leg is kept when it leaves fewer problems of any
/// sort and no new blocking one.
fn untangle_ports(diagram: &mut Diagram, options: &LayoutOptions) {
    if routing::is_large(diagram) || routing::exhausted() {
        return;
    }
    // The crossing report skips what is close to a shared element, so
    // crossings are counted on the lines themselves.
    let crossings = |diagram: &Diagram| -> usize {
        let lines: Vec<_> = diagram
            .relationships
            .iter()
            .map(|rel| segments_of(&box_points(diagram, rel)))
            .collect();
        (0..lines.len())
            .flat_map(|i| (i + 1..lines.len()).map(move |j| (i, j)))
            .map(|(i, j)| count_crossings(&lines[i], &lines[j]))
            .sum()
    };
    let count = |issues: &[LayoutIssue]| {
        let blocking = issues
            .iter()
            .filter(|i| i.kind.is_blocking(options))
            .count();
        let real = issues
            .iter()
            .filter(|i| {
                i.kind != LayoutIssueKind::IsolatedElement
                    && i.kind != LayoutIssueKind::EdgeCrossing
            })
            .count();
        (blocking, real)
    };
    let mut issues = check_layout(diagram, options);
    let pairs: Vec<Vec<String>> = issues
        .iter()
        .filter(|i| i.kind == LayoutIssueKind::EdgeOverText && i.relationships.len() == 2)
        .map(|i| i.relationships.clone())
        .take(SWAPS)
        .collect();
    for pair in pairs {
        let legs = diagram
            .relationships
            .iter()
            .find(|r| r.id == pair[0])
            .map_or(0, |r| box_points(diagram, r).len().saturating_sub(1));
        let trade = std::iter::once_with(|| swapped(diagram, &pair[0], &pair[1]));
        let slides = (1..legs.saturating_sub(1))
            .flat_map(|leg| SLIDES.map(|by| (leg, by)))
            .map(|(leg, by)| slid(diagram, &pair[0], leg, by, options));
        let before = count(&issues);
        let mut trials = trade
            .chain(slides)
            .flatten()
            .filter(|trial| square(trial, &pair));
        let better = trials.find_map(|trial| {
            let next = check_layout(&trial, options);
            let after = count(&next);
            (after.0 <= before.0 && after.1 < before.1 && crossings(&trial) <= crossings(diagram))
                .then_some((trial, next))
        });
        if let Some((trial, next)) = better {
            *diagram = trial;
            issues = next;
        }
    }
}
