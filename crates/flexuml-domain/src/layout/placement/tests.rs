//! Tests of the whole placement engine: `arrange` on plain graphs and
//! `auto_layout` on small compound diagrams.

use super::*;
use crate::catalog::DiagramKind;
use crate::layout::{auto_layout, LayoutDirection, LayoutOptions, Rect};
use crate::model::{Diagram, Element, Relationship};

fn spacing() -> Spacing {
    Spacing {
        margin: 24.0,
        layer_gap: 40.0,
        secondary_label: 14.0,
        node_gap: 40.0,
        track: 12.0,
        pack_gap: 48.0,
        fill_holes: true,
        target_aspect: 1.8,
        variant: Variant::default(),
    }
}

fn run(extents: &[(f64, f64)], edges: &[(usize, usize)]) -> Vec<(f64, f64)> {
    let list: Vec<Edge> = edges
        .iter()
        .map(|(a, b)| Edge {
            from: *a,
            to: *b,
            weight: 1.0,
            label: 0.0,
            hierarchy: false,
        })
        .collect();
    let n = extents.len();
    let seed = vec![0.0; n];
    let rank: Vec<usize> = (0..n).collect();
    let pull = vec![0.0; n];
    arrange(
        &LevelGraph {
            extents,
            edges: &list,
            seed: &seed,
            rank: &rank,
            pull: &pull,
        },
        &spacing(),
    )
}

fn overlaps(extents: &[(f64, f64)], pos: &[(f64, f64)], gap: f64) -> bool {
    for i in 0..pos.len() {
        for j in (i + 1)..pos.len() {
            let p = pos[i].0 + extents[i].0 + gap <= pos[j].0 + 1e-6
                || pos[j].0 + extents[j].0 + gap <= pos[i].0 + 1e-6;
            let s = pos[i].1 + extents[i].1 + gap <= pos[j].1 + 1e-6
                || pos[j].1 + extents[j].1 + gap <= pos[i].1 + 1e-6;
            if !(p || s) {
                return true;
            }
        }
    }
    false
}

#[test]
fn flow_follows_the_edges_and_nothing_overlaps() {
    let ext = vec![
        (200.0, 100.0),
        (150.0, 60.0),
        (220.0, 140.0),
        (180.0, 80.0),
        (100.0, 100.0),
    ];
    let pos = run(&ext, &[(0, 1), (0, 2), (1, 3), (2, 3)]);
    assert!(pos[0].0 < pos[1].0 && pos[0].0 < pos[2].0);
    assert!(pos[1].0 < pos[3].0 && pos[2].0 < pos[3].0);
    assert!(!overlaps(&ext, &pos, 24.0));
    // The unconnected box does not take a slot of the layered drawing.
    assert!(pos[4].1 >= pos[1].1 + 60.0 || pos[4].0 >= pos[3].0 + 180.0);
}

#[test]
fn heavy_neighbours_end_up_in_adjacent_layers() {
    let ext = vec![(100.0, 60.0); 4];
    let mut edges = vec![
        Edge {
            from: 0,
            to: 1,
            weight: 1.0,
            label: 0.0,
            hierarchy: false,
        },
        Edge {
            from: 1,
            to: 2,
            weight: 1.0,
            label: 0.0,
            hierarchy: false,
        },
        Edge {
            from: 0,
            to: 2,
            weight: 8.0,
            label: 0.0,
            hierarchy: false,
        },
        Edge {
            from: 2,
            to: 3,
            weight: 1.0,
            label: 0.0,
            hierarchy: false,
        },
    ];
    edges.sort_by_key(|e| e.from);
    let (seed, rank, pull) = (vec![0.0; 4], vec![0, 1, 2, 3], vec![0.0; 4]);
    let pos = arrange(
        &LevelGraph {
            extents: &ext,
            edges: &edges,
            seed: &seed,
            rank: &rank,
            pull: &pull,
        },
        &spacing(),
    );
    // 0 -> 2 is heavy, so node 2 sits right after node 0 (node 1 moves aside).
    assert!(pos[2].0 - pos[0].0 <= 100.0 + 2.0 * 60.0);
}

#[test]
fn cycles_do_not_break_the_arrangement() {
    let ext = vec![(100.0, 60.0); 3];
    let pos = run(&ext, &[(0, 1), (1, 2), (2, 0)]);
    assert!(!overlaps(&ext, &pos, 24.0));
}

#[test]
fn arrangement_is_deterministic() {
    let ext: Vec<(f64, f64)> = (0..9).map(|i| (100.0 + i as f64 * 7.0, 60.0)).collect();
    let edges = [
        (0, 3),
        (1, 3),
        (2, 4),
        (3, 5),
        (4, 5),
        (5, 6),
        (6, 7),
        (2, 8),
        (8, 7),
    ];
    assert_eq!(run(&ext, &edges), run(&ext, &edges));
}

fn compound() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Component, "compound");
    for (id, name) in [("pa", "Alpha"), ("pb", "Beta"), ("pc", "Gamma")] {
        d.push_element(Element::with_catalog_size(id, "package", name, 0.0, 0.0));
        for i in 0..4 {
            let mut e = Element::with_catalog_size(
                format!("{id}{i}"),
                "component",
                format!("Part {i}"),
                0.0,
                0.0,
            );
            e.parent = Some(id.to_owned());
            d.push_element(e);
        }
    }
    let mut note = Element::with_catalog_size("note", "note", "Remember", 0.0, 0.0);
    note.parent = None;
    d.push_element(note);
    for (i, (a, b)) in [
        ("pa0", "pa1"),
        ("pa1", "pb0"),
        ("pb0", "pb1"),
        ("pb1", "pc0"),
        ("pa2", "pc1"),
    ]
    .iter()
    .enumerate()
    {
        d.push_relationship(Relationship::new(format!("r{i}"), "dependency", *a, *b));
    }
    d.push_relationship(Relationship::new("rn", "dependency", "note", "pb0"));
    d
}

fn rect_of(d: &Diagram, id: &str) -> Rect {
    Rect::of(d.element(id).unwrap())
}

#[test]
fn packages_stay_contiguous_and_hold_their_children() {
    let laid = auto_layout(
        &compound(),
        &LayoutOptions::default(),
        LayoutDirection::LeftToRight,
    );
    let packages = ["pa", "pb", "pc"];
    for p in packages {
        let outer = rect_of(&laid, p);
        for i in 0..4 {
            let kid = rect_of(&laid, &format!("{p}{i}"));
            assert!(kid.x >= outer.x && kid.right() <= outer.right(), "{p}{i} x");
            assert!(
                kid.y >= outer.y && kid.bottom() <= outer.bottom(),
                "{p}{i} y"
            );
        }
    }
    for (i, a) in packages.iter().enumerate() {
        for b in &packages[i + 1..] {
            let (ra, rb) = (rect_of(&laid, a), rect_of(&laid, b));
            let apart = ra.right() <= rb.x
                || rb.right() <= ra.x
                || ra.bottom() <= rb.y
                || rb.bottom() <= ra.y;
            assert!(apart, "{a} overlaps {b}");
        }
    }
}

#[test]
fn a_linked_note_sits_next_to_its_element() {
    let laid = auto_layout(
        &compound(),
        &LayoutOptions::default(),
        LayoutDirection::LeftToRight,
    );
    let note = rect_of(&laid, "note");
    let beta = rect_of(&laid, "pb");
    // The note is attached to a child of `pb`, so it is a top-level box next
    // to the whole package, not on the far side of the diagram.
    let dx = (note.x - beta.right()).max(beta.x - note.right()).max(0.0);
    let dy = (note.y - beta.bottom())
        .max(beta.y - note.bottom())
        .max(0.0);
    assert!(dx.hypot(dy) < 400.0, "note is {dx:.0},{dy:.0} away");
}

#[test]
fn locked_elements_never_move() {
    let mut d = compound();
    {
        let kid = d.element_mut("pb1").unwrap();
        kid.x = 700.0;
        kid.y = 40.0;
        kid.locked = true;
    }
    let before = rect_of(&d, "pb1");
    let laid = auto_layout(&d, &LayoutOptions::default(), LayoutDirection::TopToBottom);
    let after = rect_of(&laid, "pb1");
    assert_eq!((before.x, before.y), (after.x, after.y));
}

#[test]
fn both_directions_and_repeated_runs_agree() {
    for dir in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        let a = auto_layout(&compound(), &LayoutOptions::default(), dir);
        let b = auto_layout(&compound(), &LayoutOptions::default(), dir);
        assert_eq!(a, b);
    }
}
