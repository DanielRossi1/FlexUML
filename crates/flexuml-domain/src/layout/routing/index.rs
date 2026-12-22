//! Spatial index of bounding boxes with a deterministic query order.

/// Edge length of the buckets.
const INDEX_CELL: f64 = 128.0;

/// Small multiplicative hasher for the router's integer-keyed maps (never
/// iterated, so the hash order cannot leak into results).
#[derive(Default, Clone, Copy)]
pub(super) struct FastHasher(u64);

impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(*byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    fn write_usize(&mut self, value: usize) {
        self.0 = (self.0.rotate_left(5) ^ value as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_i64(&mut self, value: i64) {
        self.0 = (self.0.rotate_left(5) ^ value as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

pub(super) type FastMap<K, V> =
    std::collections::HashMap<K, V, std::hash::BuildHasherDefault<FastHasher>>;

/// Largest number of buckets one insert or query walks; wider boxes are kept
/// in `oversize` (inserts) or answered by scanning the buckets (queries), so
/// a far-out coordinate never costs time or memory proportional to its size.
const INDEX_MAX_CELLS: f64 = 4096.0;

/// Bucket index over bounding boxes: queries return candidate ids in sorted
/// order, so every consumer is deterministic. Boxes with a non-finite bound
/// are never stored; a query with a non-finite bound sees everything.
#[derive(Default)]
pub(super) struct BoxIndex {
    buckets: FastMap<(i64, i64), Vec<Entry>>,
    oversize: Vec<usize>,
}

/// One stored box: its id and the corner that decides in which bucket a query
/// reports it (see `visit`).
#[derive(Clone, Copy)]
struct Entry {
    id: usize,
    min_x: f64,
    min_y: f64,
}

impl BoxIndex {
    fn cells(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> (i64, i64, i64, i64) {
        (
            (min_x / INDEX_CELL).floor() as i64,
            (min_y / INDEX_CELL).floor() as i64,
            (max_x / INDEX_CELL).floor() as i64,
            (max_y / INDEX_CELL).floor() as i64,
        )
    }

    fn cell_count(x0: i64, y0: i64, x1: i64, y1: i64) -> f64 {
        ((x1 as f64) - (x0 as f64) + 1.0) * ((y1 as f64) - (y0 as f64) + 1.0)
    }

    pub fn insert(&mut self, id: usize, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        if !(min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite()) {
            return;
        }
        let (x0, y0, x1, y1) = Self::cells(min_x, min_y, max_x, max_y);
        if Self::cell_count(x0, y0, x1, y1) > INDEX_MAX_CELLS {
            self.oversize.push(id);
            return;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                self.buckets
                    .entry((cx, cy))
                    .or_default()
                    .push(Entry { id, min_x, min_y });
            }
        }
    }

    pub fn query(&self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Vec<usize> {
        let mut out = self.oversize.clone();
        let finite_box =
            min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite();
        let (x0, y0, x1, y1) = Self::cells(min_x, min_y, max_x, max_y);
        if !finite_box || Self::cell_count(x0, y0, x1, y1) > INDEX_MAX_CELLS {
            for ids in self.buckets.values() {
                out.extend(ids.iter().map(|e| e.id));
            }
        } else {
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    if let Some(ids) = self.buckets.get(&(cx, cy)) {
                        out.extend(ids.iter().map(|e| e.id));
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Calls `visit` with the id of every box that may overlap the query box
    /// (each at most once, in no particular order) without building a list.
    /// A box is reported by the bucket that holds the lower corner of its
    /// overlap with the query, so boxes spanning several buckets are not
    /// repeated. Callers test the exact geometry themselves.
    pub fn visit(
        &self,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        mut visit: impl FnMut(usize),
    ) {
        self.any(min_x, min_y, max_x, max_y, |id| {
            visit(id);
            false
        });
    }

    /// `visit` that stops at the first id for which `test` is true and
    /// reports whether there was one.
    pub fn any(
        &self,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        mut test: impl FnMut(usize) -> bool,
    ) -> bool {
        let finite_box =
            min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite();
        let (x0, y0, x1, y1) = Self::cells(min_x, min_y, max_x, max_y);
        if !finite_box || Self::cell_count(x0, y0, x1, y1) > INDEX_MAX_CELLS {
            return self.query(min_x, min_y, max_x, max_y).into_iter().any(test);
        }
        if self.oversize.iter().any(|id| test(*id)) {
            return true;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                let Some(entries) = self.buckets.get(&(cx, cy)) else {
                    continue;
                };
                for entry in entries {
                    let ref_x = (entry.min_x.max(min_x) / INDEX_CELL).floor() as i64;
                    let ref_y = (entry.min_y.max(min_y) / INDEX_CELL).floor() as i64;
                    if ref_x == cx && ref_y == cy && test(entry.id) {
                        return true;
                    }
                }
            }
        }
        false
    }
}
