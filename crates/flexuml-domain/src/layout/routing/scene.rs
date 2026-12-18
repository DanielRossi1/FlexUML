//! Obstacles and container structure seen by the router.
//!
//! Every box element that is not a container is an obstacle, nested ones
//! included (the checker exempts children, the router does not). A container
//! is never an obstacle for the edges that cross its border, but its title
//! band is. Obstacles are inflated by the node-edge margin; the grid lines the
//! search walks along sit one unit further out.

use std::collections::HashMap;

use super::index::BoxIndex;
use super::*;
use crate::layout::bundle::Mates;
use crate::layout::structural::header_of;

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

pub(super) struct Scene {
    pub node_edge: f64,
    pub edge_edge: f64,
    /// Relationships that may share a trunk.
    pub mates: Mates,
    pub slot_of: HashMap<String, usize>,
    pub rects: Vec<Rect>,
    pub parent: Vec<Option<usize>>,
    pub is_container: Vec<bool>,
    /// Plain rectangles keep several ports per side.
    pub plain: Vec<bool>,
    /// Inflated outline of every obstacle element.
    bodies: Vec<Option<Rect>>,
    /// Inflated title band of every container.
    bands: Vec<Option<Rect>>,
    index: BoxIndex,
    /// Sorted grid coordinates contributed by the obstacles.
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    /// Large diagrams give a route only the grid lines of the other routes'
    /// segments, not a lane to each side of them (see `SPARSE_LANES_WORK`).
    pub sparse_lanes: bool,
    /// Past `HUGE_WORK` routes are cheaper to find and less polished.
    pub huge: bool,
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
        let body_margin = options.node_edge + 0.25;
        let mut bodies = vec![None; n];
        let mut bands = vec![None; n];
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
                // A top-level container is an obstacle for every route that
                // does not belong to it (the checker treats it as a node).
                if !is_exempt_element(element) {
                    shapes.push((slot, rect, body_margin));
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
                if id >= n {
                    bands[slot] = Some(outline);
                } else {
                    bodies[slot] = Some(outline);
                }
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        ys.sort_by(|a, b| a.total_cmp(b));
        Self {
            node_edge: options.node_edge,
            edge_edge: options.edge_edge,
            mates: Mates::new(diagram),
            slot_of,
            rects,
            parent,
            is_container,
            plain,
            bodies,
            bands,
            index,
            xs,
            ys,
            sparse_lanes: n * diagram.relationships.len() > SPARSE_LANES_WORK,
            huge: n * diagram.relationships.len() > HUGE_WORK,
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

    fn outline(&self, id: usize) -> Option<Rect> {
        if id >= self.len() {
            self.bands[id - self.len()]
        } else {
            self.bodies[id]
        }
    }

    /// True when the segment touches an obstacle that is not excluded.
    pub fn blocked(&self, excluded: &Excluded, a: Point, b: Point) -> bool {
        self.index
            .query(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
            .into_iter()
            .any(|id| {
                !excluded.0.contains(&id)
                    && self
                        .outline(id)
                        .is_some_and(|rect| segment_intersects_rect(a, b, rect))
            })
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
}
