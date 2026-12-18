//! Relationships that may share a trunk.
//!
//! Two relationships of the same kind that leave the same element or arrive
//! at the same element are bundle mates: the router lets them run along one
//! another (they fan out near the ends, each at its own port) and the
//! checker does not report such a shared run as an overlap or as too close.
//! They still count as crossing when they cross. Relationships of different
//! kinds (a dashed realization next to a solid dependency) never merge, so
//! the line style stays readable.

use crate::model::{Diagram, Relationship};

/// True when the two relationships may share a trunk.
pub(super) fn are_mates(a: &Relationship, b: &Relationship) -> bool {
    a.id != b.id && a.kind == b.kind && (a.from == b.from || a.to == b.to)
}

/// Bundle mates of a diagram, by relationship slot.
#[derive(Debug, Default, Clone)]
pub(super) struct Mates {
    count: usize,
    bits: Vec<bool>,
}

impl Mates {
    pub fn new(diagram: &Diagram) -> Self {
        let count = diagram.relationships.len();
        let mut bits = vec![false; count * count];
        for (a, ra) in diagram.relationships.iter().enumerate() {
            for (b, rb) in diagram.relationships.iter().enumerate().skip(a + 1) {
                if are_mates(ra, rb) {
                    bits[a * count + b] = true;
                    bits[b * count + a] = true;
                }
            }
        }
        Self { count, bits }
    }

    pub fn is(&self, a: usize, b: usize) -> bool {
        a < self.count && b < self.count && self.bits[a * self.count + b]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(id: &str, kind: &str, from: &str, to: &str) -> Relationship {
        Relationship::new(id, kind, from, to)
    }

    #[test]
    fn same_kind_and_same_end_are_mates() {
        let a = rel("a", "dependency", "x", "hub");
        assert!(are_mates(&a, &rel("b", "dependency", "y", "hub")));
        assert!(are_mates(&a, &rel("c", "dependency", "x", "z")));
    }

    #[test]
    fn other_kind_or_unrelated_ends_are_not() {
        let a = rel("a", "dependency", "x", "hub");
        assert!(!are_mates(&a, &rel("b", "realization", "y", "hub")));
        assert!(!are_mates(&a, &rel("c", "dependency", "y", "z")));
        assert!(!are_mates(&a, &a));
    }
}
