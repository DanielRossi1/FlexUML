//! Unit tests of the routing stages.

use super::index::BoxIndex;

#[test]
fn index_ignores_non_finite_boxes_and_answers_wide_queries() {
    let mut index = BoxIndex::default();
    index.insert(7, 0.0, 0.0, 1e12, 1e12);
    index.insert(8, f64::NAN, 0.0, 1.0, 1.0);
    assert_eq!(index.query(0.0, 0.0, 10.0, 10.0), vec![7]);
    assert_eq!(
        index.query(f64::NEG_INFINITY, 0.0, f64::INFINITY, 1.0),
        vec![7]
    );
}
