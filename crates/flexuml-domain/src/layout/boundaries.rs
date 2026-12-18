//! Background boundaries (system or architecture boundaries, partitions...)
//! group elements by position, not through `parent`. For the layout they are
//! treated as containers: the elements whose centre lies inside the boundary
//! become its members for the duration of the layout, so the boundary is
//! sized around them and nothing else is placed inside it. The temporary
//! `parent` links are removed again afterwards.

use super::*;

/// Gives every childless background element the top-level elements that
/// lie inside it as temporary children. Returns the ids that were adopted.
pub(super) fn adopt_members(diagram: &mut Diagram) -> Vec<String> {
    let has_children: BTreeSet<String> = diagram
        .elements
        .iter()
        .filter_map(|el| el.parent.clone())
        .collect();
    let mut boundaries: Vec<(f64, String)> = diagram
        .elements
        .iter()
        .filter(|el| {
            is_back_kind(el.kind.as_str())
                && !has_children.contains(&el.id)
                && el.parent.is_none()
                && !el.locked
                && finite(el.x)
                && finite(el.y)
                && el.width > 0.0
                && el.height > 0.0
        })
        .map(|el| (el.width * el.height, el.id.clone()))
        .collect();
    boundaries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut adopted = Vec::new();
    for (area, id) in boundaries {
        let Some(rect) = diagram.element(&id).map(Rect::of) else {
            continue;
        };
        let members: Vec<String> = diagram
            .elements
            .iter()
            .filter(|el| {
                el.id != id
                    && el.parent.is_none()
                    && el.kind.as_str() != "port"
                    && finite(el.x)
                    && finite(el.y)
                    && (!is_back_kind(el.kind.as_str()) || el.width * el.height < area)
            })
            .filter(|el| {
                let c = Rect::of(el).center();
                c.x >= rect.x && c.x <= rect.right() && c.y >= rect.y && c.y <= rect.bottom()
            })
            .map(|el| el.id.clone())
            .collect();
        for member in members {
            if let Some(el) = diagram.element_mut(&member) {
                el.parent = Some(id.clone());
                adopted.push(member);
            }
        }
    }
    adopted
}

/// Undoes `adopt_members`.
pub(super) fn release_members(diagram: &mut Diagram, adopted: &[String]) {
    for id in adopted {
        if let Some(el) = diagram.element_mut(id) {
            el.parent = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;

    fn diagram() -> Diagram {
        let mut d = Diagram::new(DiagramKind::Component, "b");
        d.push_element(Element::new(
            "zone",
            "architecture_boundary",
            "Zone",
            0.0,
            0.0,
            400.0,
            300.0,
        ));
        d.push_element(Element::new("a", "component", "A", 20.0, 20.0, 100.0, 60.0));
        d.push_element(Element::new(
            "b",
            "component",
            "B",
            900.0,
            20.0,
            100.0,
            60.0,
        ));
        d
    }

    #[test]
    fn elements_inside_are_adopted_and_released() {
        let mut d = diagram();
        let adopted = adopt_members(&mut d);
        assert_eq!(adopted, vec!["a".to_owned()]);
        assert_eq!(d.element("a").unwrap().parent.as_deref(), Some("zone"));
        assert!(d.element("b").unwrap().parent.is_none());
        release_members(&mut d, &adopted);
        assert!(d.element("a").unwrap().parent.is_none());
    }

    #[test]
    fn layout_wraps_the_boundary_around_its_members_only() {
        let mut d = diagram();
        d.push_element(Element::new(
            "c",
            "component",
            "C",
            40.0,
            200.0,
            100.0,
            60.0,
        ));
        d.push_relationship(crate::model::Relationship::new("r", "dependency", "a", "c"));
        d.push_relationship(crate::model::Relationship::new(
            "r2",
            "dependency",
            "c",
            "b",
        ));
        let laid = auto_layout(&d, &LayoutOptions::default(), LayoutDirection::LeftToRight);
        let zone = Rect::of(laid.element("zone").unwrap());
        for id in ["a", "c"] {
            let r = Rect::of(laid.element(id).unwrap());
            assert!(
                r.x >= zone.x && r.right() <= zone.right(),
                "{id} outside boundary"
            );
            assert!(
                r.y >= zone.y && r.bottom() <= zone.bottom(),
                "{id} outside boundary"
            );
        }
        let b = Rect::of(laid.element("b").unwrap());
        assert!(
            b.x >= zone.right()
                || b.right() <= zone.x
                || b.y >= zone.bottom()
                || b.bottom() <= zone.y
        );
        assert!(laid.element("a").unwrap().parent.is_none());
    }
}
