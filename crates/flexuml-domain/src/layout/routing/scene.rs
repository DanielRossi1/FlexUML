//! Obstacles and container structure seen by the router.
//!
//! Every box element that is not a container is an obstacle, nested ones
//! included (the checker exempts children, the router does not). A container
//! is never an obstacle for the edges that cross its border, but its title
//! band is. Obstacles are inflated by the node-edge margin; the grid lines the
//! search walks along sit one unit further out.

use super::super::outline;
use crate::model::Side;
use std::collections::HashMap;

use super::index::BoxIndex;
use super::*;
use crate::layout::structural::{header_of, outline_borders, title_text_boxes};

/// Distance of the grid lines from the blocked outline of an obstacle.
const GRID_EXTRA: f64 = 0.75;
/// Work estimate (elements times relationships) above which the search grid
/// has one line per route segment instead of three. The lane lines multiply
/// the grid several times over in a dense drawing, and the search with them
/// takes minutes; the corridor spacing afterwards (`nudge`) still separates
/// parallel routes.
pub(super) const SPARSE_LANES_WORK: usize = 8000;
/// Work estimate above which the first routing pass prices crossings low (a
/// search that must avoid every crossing floods the whole drawing) and the
/// polishing passes are limited.
pub(in crate::layout) const HUGE_WORK: usize = 60_000;
/// Margin around a title band that routes keep out of.
const BAND_MARGIN: f64 = 4.0;
/// Overlap along a container border above which a route counts as running
/// beside it.
const BORDER_OVERLAP: f64 = 2.0;
/// How far inside the node-edge margin the zone of an end element starts
/// (a run at exactly the margin is legal).
pub(super) const ZONE_SLACK: f64 = 0.5;

/// A straight stretch of a container outline (or the lower edge of its title
/// band) that routes keep `edge_edge` away from when running parallel to it.
#[derive(Clone, Copy)]
struct Border {
    horiz: bool,
    /// Coordinate across the border (y of a horizontal one).
    c: f64,
    lo: f64,
    hi: f64,
}

pub(super) struct Scene {
    pub node_edge: f64,
    pub edge_edge: f64,
    pub slot_of: HashMap<String, usize>,
    pub rects: Vec<Rect>,
    pub parent: Vec<Option<usize>>,
    pub is_container: Vec<bool>,
    /// Plain rectangles keep several ports per side.
    pub plain: Vec<bool>,
    /// Connectable figure box of an actor (the name below is not part of it):
    /// its left and right sides take several ports like a rectangle's.
    pub figures: Vec<Option<Rect>>,
    /// Figure box of the elements whose drawing is small (see `fan_out`).
    pub small: Vec<Option<Rect>>,
    /// Per element and side (in `Side` order): the part that takes ports, when
    /// it is narrower than the side.
    spans: Vec<[Option<(f64, f64)>; 4]>,
    /// Inflated outline of every obstacle element.
    bodies: Vec<Option<Rect>>,
    /// Inflated title band of every container.
    bands: Vec<Option<Rect>>,
    /// Inflated title text boxes of containers, with their container: hard
    /// obstacles even where the band itself may be crossed.
    titles: Vec<(usize, Rect)>,
    /// The title boxes by id `2 * len + k`, for the blocked test.
    title_index: BoxIndex,
    index: BoxIndex,
    borders: Vec<Border>,
    border_index: BoxIndex,
    /// Sorted grid coordinates contributed by the obstacles.
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    /// Large diagrams give a route only the grid lines of the other routes'
    /// segments, not a lane to each side of them (see `SPARSE_LANES_WORK`).
    pub sparse_lanes: bool,
    /// Past `HUGE_WORK` routes are cheaper to find and less polished.
    pub huge: bool,
    /// Per relationship slot: spacing that keeps the texts of two routes side
    /// by side apart (zero without a label or multiplicity).
    pub text_gap: Vec<f64>,
    /// Per relationship slot: room the source and target multiplicity take
    /// beside a vertical end segment (zero without one).
    pub text_beside: Vec<[f64; 2]>,
    /// Number of relationships between the same two elements, per relationship.
    pub bundle: Vec<usize>,
    /// Widest multiplicity room among those relationships, per relationship
    /// (zero for one alone).
    pub bundle_room: Vec<f64>,
}

/// Obstacle ids a query is allowed to cross.
#[derive(Default, Clone)]
pub(super) struct Excluded(pub Vec<usize>);

impl Scene {
    pub fn new(diagram: &Diagram, options: &LayoutOptions) -> Self {
        let n = diagram.elements.len();
        let mut slot_of = HashMap::new();
        let mut rects = Vec::with_capacity(n);
        let mut usable = vec![false; n];
        for (slot, element) in diagram.elements.iter().enumerate() {
            slot_of.entry(element.id.clone()).or_insert(slot);
            rects.push(Rect::of(element));
            usable[slot] = element.kind.as_str() != "port"
                && finite(element.x)
                && finite(element.y)
                && finite(element.width)
                && finite(element.height);
        }
        let parent: Vec<Option<usize>> = diagram
            .elements
            .iter()
            .map(|element| {
                element
                    .parent
                    .as_deref()
                    .and_then(|id| slot_of.get(id).copied())
            })
            .collect();
        let mut is_container = vec![false; n];
        for (slot, p) in parent.iter().enumerate() {
            if let Some(p) = p {
                if usable[slot] {
                    is_container[*p] = true;
                }
            }
        }
        let plain: Vec<bool> = diagram.elements.iter().map(is_plain_rect).collect();
        let figures: Vec<Option<Rect>> = diagram.elements.iter().map(actor_figure).collect();
        let spans = diagram
            .elements
            .iter()
            .map(|element| {
                let mut out = [None; 4];
                for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
                    out[side as usize] = outline::port_span(element, side);
                }
                out
            })
            .collect();
        let small = diagram
            .elements
            .iter()
            .map(|element| outline::small_figure(element).map(|(x, y, w, h)| Rect { x, y, w, h }))
            .collect();
        let body_margin = options.node_edge + 0.25;
        let mut bodies = vec![None; n];
        let mut bands = vec![None; n];
        let mut titles: Vec<(usize, Rect)> = Vec::new();
        let mut index = BoxIndex::default();
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for (slot, element) in diagram.elements.iter().enumerate() {
            if !usable[slot] {
                continue;
            }
            let rect = rects[slot];
            let mut shapes: Vec<(usize, Rect, f64)> = Vec::new();
            if is_container[slot] {
                let band = Rect {
                    h: header_of(element).min(rect.h),
                    ..rect
                };
                shapes.push((n + slot, band, BAND_MARGIN));
                // A container is an obstacle for every route that has no end
                // inside it (the checker treats it as a node), nested ones
                // included. Back-layer kinds are only backdrops.
                if !is_back_kind(element.kind.as_str()) {
                    shapes.push((slot, rect, body_margin));
                }
                for text in title_text_boxes(element, rect) {
                    titles.push((slot, text.inflate(body_margin)));
                }
            } else if !is_back_kind(element.kind.as_str()) {
                shapes.push((slot, rect, body_margin));
            }
            for (id, blocked, margin) in shapes {
                let outline = blocked.inflate(margin);
                let grid = blocked.inflate(margin + GRID_EXTRA);
                xs.extend([grid.x, grid.right()]);
                ys.extend([grid.y, grid.bottom()]);
                index.insert(id, outline.x, outline.y, outline.right(), outline.bottom());
                if id < n {
                    bodies[slot] = Some(outline);
                } else if id < 2 * n {
                    bands[slot] = Some(outline);
                }
            }
        }
        let mut title_index = BoxIndex::default();
        for (k, (_, rect)) in titles.iter().enumerate() {
            title_index.insert(2 * n + k, rect.x, rect.y, rect.right(), rect.bottom());
        }
        let mut borders: Vec<Border> = Vec::new();
        let lane = options.edge_edge + 1.0;
        for (slot, element) in diagram.elements.iter().enumerate() {
            if !(usable[slot] && is_container[slot]) || rects[slot].w <= 0.0 {
                continue;
            }
            for ob in outline_borders(element, rects[slot]) {
                let (horiz, c) = (ob.horiz, ob.c);
                borders.push(Border {
                    horiz,
                    c,
                    lo: ob.lo,
                    hi: ob.hi,
                });
                // A lane on each side of the border for routes to run in.
                let lines = if horiz { &mut ys } else { &mut xs };
                if ob.band {
                    // Only below the title band is there room for a lane.
                    lines.push(c + lane);
                } else {
                    lines.extend([c - lane, c + lane]);
                }
            }
        }
        let mut border_index = BoxIndex::default();
        for (id, b) in borders.iter().enumerate() {
            let reach = options.edge_edge;
            if b.horiz {
                border_index.insert(id, b.lo, b.c - reach, b.hi, b.c + reach);
            } else {
                border_index.insert(id, b.c - reach, b.lo, b.c + reach, b.hi);
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        ys.sort_by(|a, b| a.total_cmp(b));
        Self {
            node_edge: options.node_edge,
            edge_edge: options.edge_edge,
            slot_of,
            rects,
            parent,
            is_container,
            plain,
            figures,
            small,
            spans,
            bodies,
            bands,
            titles,
            title_index,
            index,
            borders,
            border_index,
            xs,
            ys,
            sparse_lanes: n * diagram.relationships.len() > SPARSE_LANES_WORK,
            huge: n * diagram.relationships.len() > HUGE_WORK,
            text_gap: diagram
                .relationships
                .iter()
                .map(crate::layout::text_lane_gap)
                .collect(),
            text_beside: diagram
                .relationships
                .iter()
                .map(crate::layout::multiplicity_room)
                .collect(),
            bundle: {
                let pair = |r: &Relationship| {
                    if r.from < r.to {
                        (r.from.clone(), r.to.clone())
                    } else {
                        (r.to.clone(), r.from.clone())
                    }
                };
                let mut counts: std::collections::HashMap<(String, String), usize> =
                    std::collections::HashMap::new();
                for r in &diagram.relationships {
                    *counts.entry(pair(r)).or_default() += 1;
                }
                diagram
                    .relationships
                    .iter()
                    .map(|r| counts[&pair(r)])
                    .collect()
            },
            bundle_room: {
                let mut widest: std::collections::HashMap<(&str, &str), f64> =
                    std::collections::HashMap::new();
                let mut counts: std::collections::HashMap<(&str, &str), usize> =
                    std::collections::HashMap::new();
                for r in &diagram.relationships {
                    let [a, b] = crate::layout::multiplicity_room(r);
                    let slot = widest.entry(unordered(r)).or_default();
                    *slot = slot.max(a).max(b);
                    *counts.entry(unordered(r)).or_default() += 1;
                }
                diagram
                    .relationships
                    .iter()
                    .map(|r| {
                        let key = unordered(r);
                        if counts[&key] > 1 {
                            widest[&key]
                        } else {
                            0.0
                        }
                    })
                    .collect()
            },
        }
    }

    pub fn has_bands(&self) -> bool {
        self.bands.iter().any(Option::is_some)
    }

    pub fn len(&self) -> usize {
        self.rects.len()
    }

    /// The element and its ancestors, innermost first.
    pub fn lineage(&self, slot: usize) -> Vec<usize> {
        let mut out = vec![slot];
        let mut cursor = slot;
        while let Some(p) = self.parent[cursor] {
            if out.contains(&p) {
                break;
            }
            out.push(p);
            cursor = p;
        }
        out
    }

    /// Obstacles a route between two elements may touch: the ends and their
    /// ancestors, and the title band of an end that is a container.
    pub fn excluded_for(&self, ends: &[usize], with_bands: bool) -> Excluded {
        let mut ids = Vec::new();
        for end in ends {
            ids.push(self.len() + *end);
            ids.extend(self.lineage(*end));
        }
        let n = self.len();
        for (k, (owner, _)) in self.titles.iter().enumerate() {
            if ends.contains(owner) {
                ids.push(2 * n + k);
            }
        }
        if !with_bands {
            for slot in 0..self.len() {
                if self.bands[slot].is_some() {
                    ids.push(self.len() + slot);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Excluded(ids)
    }

    /// Keep-out zones of the end elements of a route: the outline inflated by
    /// (just under) the node-edge margin, so that a run at the stub length
    /// beside the element is legal. Empty for a loop or for ends that are
    /// nested in each other (the route then lives inside one of them).
    pub fn end_zones(&self, from: usize, to: usize) -> Vec<Rect> {
        if from == to || self.lineage(from).contains(&to) || self.lineage(to).contains(&from) {
            return Vec::new();
        }
        [from, to]
            .iter()
            .filter(|slot| self.rects[**slot].w > 0.0)
            .map(|slot| self.rects[*slot].inflate(self.node_edge - ZONE_SLACK))
            .collect()
    }

    /// True when the segment enters one of the zones of `end_zones`.
    pub fn in_zones(zones: &[Rect], a: Point, b: Point) -> bool {
        zones
            .iter()
            .any(|zone| segment_intersects_rect(a, b, *zone))
    }

    pub fn span(&self, element: usize, side: Side) -> Option<(f64, f64)> {
        self.spans[element][side as usize]
    }

    fn outline(&self, id: usize) -> Option<Rect> {
        if id >= self.len() {
            self.bands[id - self.len()]
        } else {
            self.bodies[id]
        }
    }

    /// True when the segment touches an obstacle that is not excluded.
    pub fn blocked(&self, excluded: &Excluded, a: Point, b: Point) -> bool {
        let n = self.len();
        let (x0, y0, x1, y1) = (a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        let on_title = self.title_index.any(x0, y0, x1, y1, |id| {
            !excluded.0.contains(&id) && segment_intersects_rect(a, b, self.titles[id - 2 * n].1)
        });
        if on_title {
            return true;
        }
        self.index.any(
            a.x.min(b.x),
            a.y.min(b.y),
            a.x.max(b.x),
            a.y.max(b.y),
            |id| {
                !excluded.0.contains(&id)
                    && self
                        .outline(id)
                        .is_some_and(|rect| segment_intersects_rect(a, b, rect))
            },
        )
    }

    /// Obstacle outlines overlapping the box, for channel limits.
    pub fn outlines_in(&self, excluded: &Excluded, area: Rect) -> Vec<Rect> {
        self.index
            .query(area.x, area.y, area.right(), area.bottom())
            .into_iter()
            .filter(|id| !excluded.0.contains(id))
            .filter_map(|id| self.outline(id))
            .collect()
    }

    /// Containers with their outlines (not obstacles; used to discourage
    /// routes that run through containers unrelated to their ends).
    pub fn containers(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        (0..self.len())
            .filter(|slot| self.is_container[*slot] && self.rects[*slot].w > 0.0)
            .map(|slot| (slot, self.rects[slot]))
    }

    /// Free interval across a segment (at `c`, spanning `lo..hi` along its
    /// direction): the nearest obstacle outlines beside it along its span.
    pub fn channel(&self, horiz: bool, c: f64, lo: f64, hi: f64) -> (f64, f64) {
        let area = if horiz {
            Rect {
                x: lo,
                y: c - 600.0,
                w: hi - lo,
                h: 1200.0,
            }
        } else {
            Rect {
                x: c - 600.0,
                y: lo,
                w: 1200.0,
                h: hi - lo,
            }
        };
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for r in self.outlines_in(&Excluded::default(), area) {
            let (a0, a1, c0, c1) = if horiz {
                (r.x, r.right(), r.y, r.bottom())
            } else {
                (r.y, r.bottom(), r.x, r.right())
            };
            if a1 <= lo + 0.5 || a0 >= hi - 0.5 {
                continue;
            }
            if c1 <= c + 1e-6 {
                low = low.max(c1);
            } else if c0 >= c - 1e-6 {
                high = high.min(c0);
            }
        }
        (low, high)
    }

    /// True when the move `a`-`b` runs parallel to a container border closer
    /// than `edge_edge`, along more than a couple of units. Crossing a border
    /// at a right angle is fine.
    pub fn runs_along_border(&self, a: Point, b: Point) -> bool {
        let horiz = (a.y - b.y).abs() < 0.05;
        if !horiz && (a.x - b.x).abs() >= 0.05 {
            return false;
        }
        let (c, lo, hi) = if horiz {
            (a.y, a.x.min(b.x), a.x.max(b.x))
        } else {
            (a.x, a.y.min(b.y), a.y.max(b.y))
        };
        let reach = self.edge_edge;
        let query = if horiz {
            (lo, c - reach, hi, c + reach)
        } else {
            (c - reach, lo, c + reach, hi)
        };
        let mut along = false;
        self.border_index
            .visit(query.0, query.1, query.2, query.3, |id| {
                let b = self.borders[id];
                along = along
                    || (b.horiz == horiz
                        && (b.c - c).abs() < reach
                        && b.hi.min(hi) - b.lo.max(lo) > BORDER_OVERLAP);
            });
        along
    }

    /// Free interval across a segment (at `c`, spanning `lo..hi`) left by the
    /// container borders running parallel to it: `edge_edge` (and a hair
    /// more) away from the nearest one on each side.
    pub fn border_channel(&self, horiz: bool, c: f64, lo: f64, hi: f64) -> (f64, f64) {
        let keep = self.edge_edge + 0.5;
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for b in self.borders.iter().filter(|b| b.horiz == horiz) {
            if b.hi.min(hi) - b.lo.max(lo) <= BORDER_OVERLAP {
                continue;
            }
            if b.c <= c + 1e-6 {
                low = low.max(b.c + keep);
            } else {
                high = high.min(b.c - keep);
            }
        }
        (low, high)
    }
}

/// The two ends of `r`, whichever way it points.
fn unordered(r: &Relationship) -> (&str, &str) {
    if r.from < r.to {
        (&r.from, &r.to)
    } else {
        (&r.to, &r.from)
    }
}
