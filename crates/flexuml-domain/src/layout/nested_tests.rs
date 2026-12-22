//! Tests of the recursive (nested) structural layout and container fit.

use super::*;
use crate::catalog::DiagramKind;

fn node(id: &str, kind: &str, parent: Option<&str>) -> Element {
    let mut el = Element::with_catalog_size(id, kind, id, 0.0, 0.0);
    el.parent = parent.map(str::to_owned);
    el
}

fn contains(outer: &Element, inner: &Element, pad: f64) -> bool {
    inner.x >= outer.x + pad - 0.01
        && inner.y >= outer.y + pad - 0.01
        && inner.x + inner.width <= outer.x + outer.width - pad + 0.01
        && inner.y + inner.height <= outer.y + outer.height - pad + 0.01
}

fn overlap(a: &Element, b: &Element) -> bool {
    matches!(
        rect_relation(Rect::of(a), Rect::of(b)),
        RectRelation::Overlap
    )
}

fn laid(diagram: &Diagram, direction: LayoutDirection) -> Diagram {
    auto_layout(diagram, &LayoutOptions::default(), direction)
}

fn blocking(diagram: &Diagram) -> Vec<LayoutIssue> {
    let options = LayoutOptions::default();
    check_layout(diagram, &options)
        .into_iter()
        .filter(|i| i.kind != LayoutIssueKind::IsolatedElement && i.kind.is_blocking(&options))
        .collect()
}

fn two_level() -> Diagram {
    Diagram::new(DiagramKind::Component, "Nested")
        .with_elements([
            node("app", "package", None),
            node("api", "component", Some("app")),
            node("svc", "component", Some("app")),
            node("db", "component", Some("app")),
            node("ext", "component", None),
        ])
        .with_relationships([
            Relationship::new("r1", "dependency", "api", "svc"),
            Relationship::new("r2", "dependency", "svc", "db"),
            Relationship::new("r3", "dependency", "svc", "ext"),
        ])
}

#[test]
fn children_are_laid_out_inside_a_sized_container() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        let out = laid(&two_level(), direction);
        let app = out.element("app").unwrap();
        let spec = find_element("package").unwrap();
        assert!(app.width >= spec.width && app.height >= spec.height);
        let kids: Vec<&Element> = ["api", "svc", "db"]
            .iter()
            .map(|id| out.element(id).unwrap())
            .collect();
        for (i, a) in kids.iter().enumerate() {
            assert!(contains(app, a, 24.0), "{} not inside {app:?}", a.id);
            // The title band is kept free.
            assert!(a.y >= app.y + 56.0 - 0.01);
            for b in &kids[i + 1..] {
                assert!(!overlap(a, b), "{} overlaps {}", a.id, b.id);
            }
        }
        assert!(!overlap(app, out.element("ext").unwrap()));
        assert!(blocking(&out).is_empty(), "{:?}", blocking(&out));
        assert_ne!(out, two_level());
    }
}

#[test]
fn nested_depth_two_is_tight_and_clean() {
    let diagram = Diagram::new(DiagramKind::Component, "Deep")
        .with_elements([
            node("outer", "package", None),
            node("mid", "package", Some("outer")),
            node("leaf_a", "component", Some("mid")),
            node("leaf_b", "component", Some("mid")),
            node("side", "component", Some("outer")),
            node("far", "component", None),
        ])
        .with_relationships([
            Relationship::new("r1", "dependency", "leaf_a", "leaf_b"),
            Relationship::new("r2", "dependency", "side", "leaf_a"),
            Relationship::new("r3", "dependency", "far", "side"),
        ]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    let (outer, mid) = (out.element("outer").unwrap(), out.element("mid").unwrap());
    assert!(contains(outer, mid, 24.0));
    for id in ["leaf_a", "leaf_b"] {
        assert!(contains(mid, out.element(id).unwrap(), 24.0));
    }
    assert!(!overlap(mid, out.element("side").unwrap()));
    let issues = check_layout(&out, &LayoutOptions::default());
    assert!(
        !issues.iter().any(|i| matches!(
            i.kind,
            LayoutIssueKind::ContainerTooSmall | LayoutIssueKind::ContainerTooLoose
        )),
        "{issues:?}"
    );
    assert!(blocking(&out).is_empty(), "{:?}", blocking(&out));
}

#[test]
fn locked_child_keeps_its_position() {
    let mut pinned = node("pinned", "component", Some("app"));
    pinned.x = 700.0;
    pinned.y = 500.0;
    pinned.locked = true;
    let diagram = Diagram::new(DiagramKind::Component, "Locked")
        .with_elements([
            node("app", "package", None),
            pinned,
            node("free", "component", Some("app")),
            node("other", "component", None),
        ])
        .with_relationships([Relationship::new("r1", "dependency", "free", "pinned")]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    let pinned = out.element("pinned").unwrap();
    assert_eq!((pinned.x, pinned.y), (700.0, 500.0));
    let app = out.element("app").unwrap();
    assert!(contains(app, pinned, 24.0), "{app:?} {pinned:?}");
    assert!(contains(app, out.element("free").unwrap(), 24.0));
    assert!(!overlap(out.element("free").unwrap(), pinned));
}

#[test]
fn locked_container_keeps_content_untouched() {
    let mut boxed = node("boxed", "package", None);
    boxed.x = 300.0;
    boxed.y = 300.0;
    boxed.width = 400.0;
    boxed.height = 300.0;
    boxed.locked = true;
    let mut inner = node("inner", "component", Some("boxed"));
    inner.x = 330.0;
    inner.y = 380.0;
    let diagram = Diagram::new(DiagramKind::Component, "LockedBox").with_elements([
        boxed,
        inner,
        node("loose", "component", None),
    ]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    assert_eq!(out.element("boxed").unwrap().x, 300.0);
    assert_eq!(out.element("inner").unwrap().x, 330.0);
    assert_eq!(out.element("inner").unwrap().y, 380.0);
}

#[test]
fn long_container_title_widens_the_container() {
    let mut title = node("pkg", "package", None);
    title.name = "a_very_long_package_name_that_needs_much_more_room_than_the_default/".to_owned();
    let diagram = Diagram::new(DiagramKind::Component, "Title")
        .with_elements([title, node("c", "component", Some("pkg"))]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    let pkg = out.element("pkg").unwrap();
    assert!(pkg.width > find_element("package").unwrap().width);
    let issues = check_layout(&out, &LayoutOptions::default());
    assert!(
        !issues
            .iter()
            .any(|i| i.kind == LayoutIssueKind::TextTruncated),
        "{issues:?}"
    );
}

#[test]
fn container_holds_the_label_of_an_internal_edge() {
    let mut rel = Relationship::new("r1", "dependency", "a", "b");
    rel.label = Some("a deliberately long relationship label for the edge".to_owned());
    let diagram = Diagram::new(DiagramKind::Component, "Label")
        .with_elements([
            node("box", "package", None),
            node("a", "component", Some("box")),
            node("b", "component", Some("box")),
        ])
        .with_relationships([rel]);
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
        let out = laid(&diagram, direction);
        let issues = check_layout(&out, &LayoutOptions::default());
        assert!(
            !issues.iter().any(|i| matches!(
                i.kind,
                LayoutIssueKind::ContainerTooSmall | LayoutIssueKind::ContainerTooLoose
            )),
            "{issues:?}"
        );
    }
}

#[test]
fn detects_small_and_loose_containers() {
    let mut out = laid(&two_level(), LayoutDirection::LeftToRight);
    let options = LayoutOptions::default();
    let kinds = |d: &Diagram| -> Vec<LayoutIssueKind> {
        check_layout(d, &options)
            .into_iter()
            .map(|i| i.kind)
            .collect()
    };
    out.element_mut("app").unwrap().width += 600.0;
    let loose = kinds(&out);
    assert!(loose.contains(&LayoutIssueKind::ContainerTooLoose));
    assert!(!LayoutIssueKind::ContainerTooLoose.is_blocking(&options));
    out.element_mut("app").unwrap().width = 60.0;
    let small = kinds(&out);
    assert!(small.contains(&LayoutIssueKind::ContainerTooSmall));
    assert!(LayoutIssueKind::ContainerTooSmall.is_blocking(&options));
}

#[test]
fn notes_sit_next_to_their_element_or_in_a_free_row() {
    let diagram = Diagram::new(DiagramKind::Component, "Notes")
        .with_elements([
            node("a", "component", None),
            node("b", "component", None),
            node("linked", "note", None),
            node("free", "note", None),
        ])
        .with_relationships([
            Relationship::new("r1", "dependency", "a", "b"),
            Relationship::new("c1", "connector", "linked", "b"),
        ]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    let (b, linked, free) = (
        out.element("b").unwrap(),
        out.element("linked").unwrap(),
        out.element("free").unwrap(),
    );
    let gap = linked.y - (b.y + b.height);
    assert!(
        (linked.x - b.x).abs() < 1.0 && (24.0..=48.0).contains(&gap),
        "linked note sits right below its element (gap {gap})"
    );
    assert!(free.y > b.y + b.height, "free note goes below the content");
    assert!(blocking(&out).is_empty(), "{:?}", blocking(&out));
}

#[test]
fn nested_layout_is_deterministic() {
    let a = laid(&two_level(), LayoutDirection::LeftToRight);
    let b = laid(&two_level(), LayoutDirection::LeftToRight);
    assert_eq!(a, b);
}

#[test]
fn auto_size_grows_height_to_show_attributes_and_interface_labels() {
    let mut comp = Element::with_catalog_size("c", "component", "Service", 0.0, 0.0);
    comp.height = 40.0;
    comp.attributes = vec!["a".into(), "b".into(), "c".into(), "d".into()];
    let mut lollipop = Element::with_catalog_size(
        "i",
        "provided_interface",
        "A rather long interface name that wraps over lines",
        0.0,
        0.0,
    );
    lollipop.height = 30.0;
    let mut diagram =
        Diagram::new(DiagramKind::Component, "Heights").with_elements([comp, lollipop]);
    let changed = auto_size(
        &mut diagram,
        &["c".to_owned(), "i".to_owned()],
        &AutoSizeOptions::default(),
    );
    assert_eq!(changed.len(), 2);
    for id in ["c", "i"] {
        let el = diagram.element(id).unwrap();
        assert!(el.height >= text::content_height(el, el.width));
    }
    assert!(diagram.element("c").unwrap().height > 40.0);
}

#[test]
fn package_attributes_push_the_content_below_the_title_band() {
    let mut app = node("app", "package", None);
    app.attributes = vec!["owner: payments".to_owned(), "layer: domain".to_owned()];
    let diagram = Diagram::new(DiagramKind::Component, "Attrs").with_elements([
        app,
        node("api", "component", Some("app")),
        node("svc", "component", Some("app")),
    ]);
    let out = laid(&diagram, LayoutDirection::LeftToRight);
    let app = out.element("app").unwrap();
    let band = 56.0 + text::package_attr_height(app);
    assert!(band > 56.0 + 2.0 * 14.0);
    for id in ["api", "svc"] {
        let kid = out.element(id).unwrap();
        assert!(kid.y >= app.y + band - 0.01, "{id} starts inside the band");
    }
    assert!(blocking(&out).is_empty(), "{:?}", blocking(&out));
}

#[test]
fn leaf_package_grows_to_show_its_attributes() {
    let mut pkg = node("p", "package", None);
    pkg.height = 60.0;
    pkg.attributes = (0..5).map(|i| format!("attr {i}")).collect();
    let mut diagram = Diagram::new(DiagramKind::Package, "Leaf").with_elements([pkg]);
    auto_size(&mut diagram, &["p".to_owned()], &AutoSizeOptions::default());
    let el = diagram.element("p").unwrap();
    assert!(el.height >= text::content_height(el, el.width));
    assert!(el.height > 100.0);
}

/// Id, kind, parent, position and size of an element.
type Placed<'a> = (&'a str, &'a str, Option<&'a str>, (f64, f64), (f64, f64));

/// The spacing issues of elements placed as given.
fn spacing(elements: &[Placed]) -> Vec<(LayoutIssueKind, Vec<String>)> {
    let mut diagram = Diagram::new(DiagramKind::Component, "Spacing");
    diagram.elements = elements
        .iter()
        .map(|(id, kind, parent, at, size)| {
            let mut el = Element::new(*id, *kind, *id, at.0, at.1, size.0, size.1);
            el.parent = parent.map(str::to_owned);
            el
        })
        .collect();
    check_layout(&diagram, &LayoutOptions::default())
        .into_iter()
        .filter(|i| {
            matches!(
                i.kind,
                LayoutIssueKind::NodeOverlap | LayoutIssueKind::NodeTooClose
            )
        })
        .map(|i| (i.kind, i.elements))
        .collect()
}

#[test]
fn siblings_in_a_container_keep_the_node_margin() {
    let outer = ("p", "package", None, (0.0, 0.0), (700.0, 400.0));
    let first = ("a", "component", Some("p"), (40.0, 60.0), (200.0, 100.0));
    let second = |x: f64| ("b", "component", Some("p"), (x, 60.0), (200.0, 100.0));
    let ids = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(
        spacing(&[outer, first, second(100.0)]),
        [(LayoutIssueKind::NodeOverlap, ids.clone())]
    );
    assert_eq!(
        spacing(&[outer, first, second(250.0)]),
        [(LayoutIssueKind::NodeTooClose, ids)]
    );
    // Far enough apart, and each child lies over its own parent.
    assert!(spacing(&[outer, first, second(300.0)]).is_empty());
}

#[test]
fn nested_packages_and_ports_on_siblings() {
    let outer = ("p", "package", None, (0.0, 0.0), (900.0, 600.0));
    let left = ("q", "package", Some("p"), (40.0, 60.0), (400.0, 400.0));
    let right = ("s", "package", Some("p"), (420.0, 60.0), (400.0, 400.0));
    // Cousins are covered by their containers.
    let in_left = ("a", "component", Some("q"), (230.0, 120.0), (200.0, 100.0));
    let in_right = ("b", "component", Some("s"), (430.0, 120.0), (200.0, 100.0));
    let port = ("o", "port", Some("p"), (30.0, 100.0), (54.0, 54.0));
    assert_eq!(
        spacing(&[outer, left, right, in_left, in_right, port]),
        [(
            LayoutIssueKind::NodeOverlap,
            vec!["q".to_owned(), "s".to_owned()]
        )]
    );
}
