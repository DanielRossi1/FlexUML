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
    let ids: BTreeSet<String> = issues
        .iter()
        .flat_map(|issue| issue.relationships.clone())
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
    let routes = routing::route_batch_shared(
        &trial,
        &slots,
        None,
        options,
        false,
        routing::BEND_COST,
        sharing,
    );
    for (slot, points) in routes {
        trial.relationships[slot].waypoints = points;
    }
    trial
}

/// Reroutes the offenders of `diagram`, pricing shared lanes higher after
/// each failed try, while that lowers the number of issues.
fn improve(diagram: &mut Diagram, now: &mut Offence, options: &LayoutOptions, budget: &mut usize) {
    let (mut level, mut tries) = (0, 0);
    while level < LEVELS && tries < ROUNDS && now.count > 0 {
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

pub(super) fn repair_routes(diagram: &mut Diagram, options: &LayoutOptions) {
    let mut budget = if routing::is_huge(diagram) {
        HUGE_REPAIR_BUDGET
    } else if routing::is_large(diagram) {
        LARGE_REPAIR_BUDGET
    } else {
        usize::MAX
    };
    let mut now = offences(diagram, options);
    improve(diagram, &mut now, options, &mut budget);
    let mut skip = 0;
    for _ in 0..WIDENINGS {
        if now.count == 0 {
            return;
        }
        let mut widened = diagram.clone();
        if !widen::widen_nth(&mut widened, options, &now.pairs, skip) {
            return;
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
}
