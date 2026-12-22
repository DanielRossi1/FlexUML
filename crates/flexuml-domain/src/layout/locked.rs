//! Locked routes.
//!
//! A relationship with `locked: true` keeps the waypoints the user gave it:
//! routing, settling, re-routing and auto-layout leave them alone (the router
//! only treats them as obstacles for the other routes). What can still change
//! is the attachment: when an end element moves, `reattach_locked_routes`
//! keeps the route attached and orthogonal where that is possible.

use super::*;

/// Positions of the elements differ by less than this: they did not move.
const MOVED: f64 = 0.01;
/// A leg is orthogonal when it is this close to an axis.
const AXIS_TOL: f64 = 0.5;

fn is_orthogonal(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < AXIS_TOL || (a.y - b.y).abs() < AXIS_TOL
}

fn delta_of(before: &Diagram, after: &Diagram, id: &str) -> Option<(f64, f64)> {
    let (b, a) = (before.element(id)?, after.element(id)?);
    Some((a.x - b.x, a.y - b.y))
}

fn finite_waypoints(rel: &Relationship) -> bool {
    !rel.waypoints.is_empty()
        && rel
            .waypoints
            .iter()
            .all(|p| p.x.is_finite() && p.y.is_finite())
}

/// True when the first (or last) leg of the drawn route is orthogonal.
fn end_is_orthogonal(diagram: &Diagram, rel: &Relationship, first: bool) -> bool {
    let points = relationship_points(diagram, rel);
    let n = points.len();
    if n < 2 {
        return true;
    }
    if first {
        is_orthogonal(points[0], points[1])
    } else {
        is_orthogonal(points[n - 1], points[n - 2])
    }
}

/// Moves the waypoint next to the end by `delta` along the axis the old leg
/// ran across, so the leg stays orthogonal. Kept only when it works.
fn adjust_end(before: &Diagram, after: &mut Diagram, slot: usize, first: bool, delta: (f64, f64)) {
    if end_is_orthogonal(after, &after.relationships[slot], first) {
        return;
    }
    let Some(old) = before
        .relationships
        .iter()
        .find(|rel| rel.id == after.relationships[slot].id)
    else {
        return;
    };
    let old_points = relationship_points(before, old);
    let n = old_points.len();
    if n < 2 {
        return;
    }
    let (a, b) = if first {
        (old_points[0], old_points[1])
    } else {
        (old_points[n - 1], old_points[n - 2])
    };
    let horizontal = (a.y - b.y).abs() < AXIS_TOL;
    let vertical = (a.x - b.x).abs() < AXIS_TOL;
    if !horizontal && !vertical {
        return;
    }
    let waypoints = &after.relationships[slot].waypoints;
    let index = if first { 0 } else { waypoints.len() - 1 };
    let saved = waypoints[index];
    let moved = if horizontal {
        Point::new(saved.x, saved.y + delta.1)
    } else {
        Point::new(saved.x + delta.0, saved.y)
    };
    after.relationships[slot].waypoints[index] = moved;
    if !end_is_orthogonal(after, &after.relationships[slot], first) {
        after.relationships[slot].waypoints[index] = saved;
    }
}

/// Keeps the locked routes of `after` attached to their elements after the
/// elements moved from their positions in `before`.
///
/// When both ends moved by the same delta (a group or container move, or a
/// self-loop) the waypoints travel with them. When only one end moved, or the
/// ends moved differently, the waypoint next to each moved end is shifted so
/// the leg stays orthogonal. When that is impossible the route is kept as it
/// is and the checker reports what is wrong.
pub fn reattach_locked_routes(before: &Diagram, after: &mut Diagram) {
    for slot in 0..after.relationships.len() {
        let rel = &after.relationships[slot];
        if !rel.locked || !finite_waypoints(rel) {
            continue;
        }
        let (Some(from), Some(to)) = (
            delta_of(before, after, &rel.from),
            delta_of(before, after, &rel.to),
        ) else {
            continue;
        };
        let moved = |d: (f64, f64)| d.0.abs() > MOVED || d.1.abs() > MOVED;
        if !moved(from) && !moved(to) {
            continue;
        }
        let same = (from.0 - to.0).abs() <= MOVED && (from.1 - to.1).abs() <= MOVED;
        if same {
            for point in &mut after.relationships[slot].waypoints {
                point.x += from.0;
                point.y += from.1;
            }
            continue;
        }
        if moved(from) {
            adjust_end(before, after, slot, true, from);
        }
        if moved(to) {
            adjust_end(before, after, slot, false, to);
        }
    }
}

/// Issues for the pinned sides: a route whose end is not on the requested side
/// of its element (the route had to fall back to automatic ports, or the
/// element moved).
pub(super) fn side_issues(
    diagram: &Diagram,
    routed: &[(&Relationship, Vec<Point>)],
) -> Vec<LayoutIssue> {
    let mut issues = Vec::new();
    for (rel, points) in routed {
        if points.len() < 2 {
            continue;
        }
        let n = points.len();
        let ends = [
            (rel.source_side, &rel.from, points[0], "leaves", "source"),
            (
                rel.target_side,
                &rel.to,
                points[n - 1],
                "arrives at",
                "target",
            ),
        ];
        for (side, id, point, verb, role) in ends {
            let (Some(side), Some(element)) = (side, diagram.element(id)) else {
                continue;
            };
            // Routes meet an actor at its figure, not at its box.
            let rect = actor_figure(element).unwrap_or_else(|| Rect::of(element));
            let on = match side {
                crate::model::Side::Left => (point.x - rect.x).abs() < 1.0,
                crate::model::Side::Right => (point.x - rect.right()).abs() < 1.0,
                crate::model::Side::Top => (point.y - rect.y).abs() < 1.0,
                crate::model::Side::Bottom => (point.y - rect.bottom()).abs() < 1.0,
            };
            if !on {
                issues.push(LayoutIssue::new(
                    LayoutIssueKind::EdgeSideIgnored,
                    format!(
                        "relationship `{}` {} its {} `{}` away from the requested {} side",
                        rel.id,
                        verb,
                        role,
                        id,
                        side.as_str()
                    ),
                    vec![id.clone()],
                    vec![rel.id.clone()],
                ));
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;
    use crate::model::Side;

    fn pair() -> Diagram {
        Diagram::new(DiagramKind::Class, "Locked")
            .with_elements([
                Element::new("a", "class", "A", 0.0, 0.0, 160.0, 100.0),
                Element::new("b", "class", "B", 400.0, 0.0, 160.0, 100.0),
                Element::new("c", "class", "C", 200.0, 300.0, 160.0, 100.0),
            ])
            .with_relationships([
                Relationship::new("r1", "association", "a", "b"),
                Relationship::new("r2", "association", "a", "c"),
            ])
    }

    fn kept_route() -> Vec<Point> {
        vec![Point::new(80.0, -60.0), Point::new(480.0, -60.0)]
    }

    #[test]
    fn route_batch_and_reroute_keep_a_locked_route() {
        let options = LayoutOptions::default();
        let mut diagram = pair();
        diagram.relationships[0].locked = true;
        diagram.relationships[0].waypoints = kept_route();
        reroute_relationships(&mut diagram, &["r1".into(), "r2".into()], &options);
        assert_eq!(diagram.relationships[0].waypoints, kept_route());
        assert!(!diagram.relationships[1].waypoints.is_empty());
        assert!(route_relationship(&diagram, "r1", None, &options).is_none());
        reroute_attached(&mut diagram, &["a".into()], &options);
        assert_eq!(diagram.relationships[0].waypoints, kept_route());
    }

    #[test]
    fn auto_layout_keeps_a_locked_route_and_the_checker_still_sees_it() {
        let options = LayoutOptions::default();
        let mut diagram = pair();
        diagram.relationships[0].locked = true;
        diagram.relationships[0].waypoints = kept_route();
        // Elements stay in place when all are locked, so the route is unchanged.
        for element in &mut diagram.elements {
            element.locked = true;
        }
        let laid = auto_layout(&diagram, &options, LayoutDirection::LeftToRight);
        assert_eq!(laid.relationships[0].waypoints, kept_route());
        assert!(!laid.relationships[1].locked);
        // A locked route through a node is reported, never repaired.
        let mut through = pair();
        through.relationships[0].locked = true;
        through.elements[2].y = -40.0;
        through.elements[2].x = 200.0;
        through.relationships[0].waypoints = vec![Point::new(80.0, 50.0), Point::new(480.0, 50.0)];
        let laid = auto_layout(&through, &options, LayoutDirection::LeftToRight);
        assert!(!laid.relationships[0].waypoints.is_empty());
    }

    #[test]
    fn a_group_move_translates_a_locked_route() {
        let before = {
            let mut d = pair();
            d.relationships[0].locked = true;
            d.relationships[0].waypoints = kept_route();
            d
        };
        let mut after = before.clone();
        for id in ["a", "b"] {
            let el = after.element_mut(id).unwrap();
            el.x += 100.0;
            el.y += 40.0;
        }
        reattach_locked_routes(&before, &mut after);
        assert_eq!(
            after.relationships[0].waypoints,
            vec![Point::new(180.0, -20.0), Point::new(580.0, -20.0)]
        );
        assert!(end_is_orthogonal(&after, &after.relationships[0], true));
        assert!(end_is_orthogonal(&after, &after.relationships[0], false));
    }

    #[test]
    fn moving_one_end_shifts_only_the_end_waypoint() {
        // a (0,0)-(160,100) leaves to the right at y=50, goes down to y=200,
        // then to the right and up into b from below.
        let mut before = pair();
        before.relationships[0].locked = true;
        before.relationships[0].waypoints = vec![
            Point::new(260.0, 50.0),
            Point::new(260.0, 200.0),
            Point::new(480.0, 200.0),
        ];
        let mut after = before.clone();
        after.element_mut("a").unwrap().y += 80.0;
        reattach_locked_routes(&before, &mut after);
        let w = &after.relationships[0].waypoints;
        assert_eq!(w.len(), 3);
        assert_eq!(w[0], Point::new(260.0, 130.0));
        assert_eq!(w[1], before.relationships[0].waypoints[1]);
        assert!(end_is_orthogonal(&after, &after.relationships[0], true));
    }

    #[test]
    fn an_impossible_reattach_keeps_the_route() {
        let mut before = pair();
        before.relationships[0].locked = true;
        before.relationships[0].waypoints = vec![Point::new(260.0, 50.0), Point::new(260.0, 200.0)];
        let mut after = before.clone();
        // Moved far enough that the end can no longer face the waypoint.
        after.element_mut("a").unwrap().x += 600.0;
        reattach_locked_routes(&before, &mut after);
        assert_eq!(after.relationships[0].waypoints.len(), 2);
    }

    #[test]
    fn a_pinned_side_is_honoured() {
        let options = LayoutOptions::default();
        let mut diagram = pair();
        // b is to the right of a: automatic routing leaves from the right side.
        diagram.relationships[0].source_side = Some(Side::Bottom);
        diagram.relationships[0].target_side = Some(Side::Bottom);
        let points = route_relationship(&diagram, "r1", None, &options).expect("route");
        diagram.relationships[0].waypoints = points;
        let polyline = relationship_points(&diagram, &diagram.relationships[0]);
        let (a, b) = (&diagram.elements[0], &diagram.elements[1]);
        let n = polyline.len();
        assert!(
            (polyline[0].y - (a.y + a.height)).abs() < 1.0,
            "{polyline:?}"
        );
        assert!(
            (polyline[n - 1].y - (b.y + b.height)).abs() < 1.0,
            "{polyline:?}"
        );
        let issues = check_layout(&diagram, &options);
        assert!(!issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeSideIgnored));
    }

    #[test]
    fn a_side_that_cannot_be_served_falls_back_and_is_reported() {
        let options = LayoutOptions::default();
        // The target is boxed in from the left by a wall of elements, so the
        // pinned left side is unreachable. The route falls back to auto.
        let mut diagram = Diagram::new(DiagramKind::Class, "Boxed").with_elements([
            Element::new("a", "class", "A", 0.0, 0.0, 160.0, 100.0),
            Element::new("b", "class", "B", 400.0, 0.0, 160.0, 100.0),
            Element::new("w", "class", "Wall", 340.0, -300.0, 20.0, 700.0),
        ]);
        diagram
            .relationships
            .push(Relationship::new("r1", "association", "a", "b"));
        diagram.relationships[0].target_side = Some(Side::Left);
        let points = route_relationship(&diagram, "r1", None, &options).expect("fallback route");
        diagram.relationships[0].waypoints = points;
        assert_eq!(diagram.relationships[0].target_side, Some(Side::Left));
        let polyline = relationship_points(&diagram, &diagram.relationships[0]);
        let last = polyline[polyline.len() - 1];
        assert!((last.x - 400.0).abs() > 1.0, "{polyline:?}");
        let issues = check_layout(&diagram, &options);
        assert!(issues
            .iter()
            .any(|issue| issue.kind == LayoutIssueKind::EdgeSideIgnored));
    }

    #[test]
    fn auto_layout_holds_the_ends_of_a_locked_route() {
        let options = LayoutOptions::default();
        let mut diagram = pair();
        diagram.relationships[1].locked = true;
        diagram.relationships[1].waypoints = vec![Point::new(80.0, 350.0)];
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
            let laid = auto_layout(&diagram, &options, direction);
            for id in ["a", "c"] {
                let (was, now) = (diagram.element(id).unwrap(), laid.element(id).unwrap());
                assert_eq!((was.x, was.y), (now.x, now.y), "{id}");
                assert!(!now.locked);
            }
            assert_eq!(
                laid.relationships[1].waypoints,
                diagram.relationships[1].waypoints
            );
        }
    }

    #[test]
    fn a_route_that_turns_back_or_crosses_its_end_is_reported() {
        let options = LayoutOptions::default();
        let mut diagram = pair();
        let issues = |diagram: &Diagram, text: &str| {
            check_layout(diagram, &options)
                .iter()
                .any(|i| i.relationships == ["r1"] && i.message.contains(text))
        };
        // Runs out past the waypoint and straight back.
        diagram.relationships[0].waypoints = vec![
            Point::new(300.0, 50.0),
            Point::new(250.0, 50.0),
            Point::new(250.0, -60.0),
            Point::new(480.0, -60.0),
        ];
        assert!(issues(&diagram, "doubles back"));
        // Ends on the far side of b, so the last leg crosses it.
        diagram.relationships[0].waypoints = vec![
            Point::new(300.0, 50.0),
            Point::new(300.0, 150.0),
            Point::new(480.0, 150.0),
            Point::new(480.0, 50.0),
        ];
        assert!(issues(&diagram, "its own end `b`"));
        diagram.relationships[0].waypoints = kept_route();
        assert!(!issues(&diagram, "doubles back"));
        assert!(!issues(&diagram, "its own end"));
    }

    #[test]
    fn a_self_loop_takes_the_pinned_sides() {
        let options = LayoutOptions::default();
        let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
        for from in sides {
            for to in sides {
                let mut diagram = pair();
                diagram.relationships = vec![Relationship::new("r", "association", "a", "a")];
                diagram.relationships[0].source_side = Some(from);
                diagram.relationships[0].target_side = Some(to);
                reroute_relationships(&mut diagram, &["r".into()], &options);
                let issues = check_layout(&diagram, &options);
                assert!(
                    !issues
                        .iter()
                        .any(|i| i.relationships.contains(&"r".to_owned())),
                    "{from:?} {to:?}: {issues:?}"
                );
            }
        }
    }
}
