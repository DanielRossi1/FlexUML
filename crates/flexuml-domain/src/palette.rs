//! Colour palettes, colour inheritance and palette assignment.
//!
//! Inheritance is a render-time rule, never written to the file: an element
//! without a colour takes the colour of its nearest coloured ancestor
//! (`parent` chain); a relationship without a colour takes the effective
//! colour of its source element. The desktop UI mirrors these two functions
//! in `shapes.js`.

use std::collections::BTreeSet;

use crate::model::{Diagram, Element, Relationship};

/// Named, ordered list of accent colours. Every colour keeps a contrast ratio
/// of at least 3:1 against both the light (`#ffffff`) and the dark (`#131b2e`)
/// canvas surface, so names and borders stay readable in both themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub id: &'static str,
    pub label: &'static str,
    pub colors: &'static [&'static str],
}

pub static PALETTES: &[Palette] = &[
    Palette {
        id: "default",
        label: "Default",
        colors: &[
            "#584fe6", "#0891b2", "#059669", "#d97706", "#db2777", "#7c3aed", "#dc2626", "#576981",
        ],
    },
    Palette {
        id: "pastel",
        label: "Pastel",
        colors: &[
            "#7b8fda", "#469fb3", "#4fa570", "#c18736", "#cf79a3", "#9d86d0", "#d57c74", "#8596ae",
        ],
    },
    Palette {
        id: "vivid",
        label: "Vivid",
        colors: &[
            "#2563eb", "#0d9488", "#16a34a", "#ea580c", "#e11d48", "#9333ea", "#c58704", "#0284c7",
        ],
    },
    Palette {
        id: "colorblind",
        label: "Colour-blind safe (Okabe-Ito)",
        colors: &[
            "#0072b2", "#c28600", "#009e73", "#d55e00", "#cc79a7", "#209ce2", "#a1960d", "#949494",
        ],
    },
];

pub fn find_palette(id: &str) -> Option<&'static Palette> {
    let id = id.trim();
    PALETTES.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

/// Surfaces the generated colours must stay readable on (light and dark theme).
const SURFACES: [&str; 2] = ["#ffffff", "#131b2e"];
/// Hue step, in degrees, applied for each further round of generated colours.
const HUE_STEP: f64 = 17.0;
/// Lightness offsets tried in order until a colour meets the contrast bound.
const LIGHTNESS_STEPS: [f64; 9] = [0.0, -0.05, 0.05, -0.10, 0.10, -0.15, 0.15, -0.20, 0.20];

/// Colour at `index` of the palette, extended beyond its base list. The first
/// `colors.len()` entries are the base colours unchanged; further entries keep
/// each base hue, shift it by [`HUE_STEP`] per round and step its lightness
/// until the colour still has at least 3:1 contrast on both surfaces.
/// Deterministic; mirrored by `paletteColorAt` in shapes.js.
pub fn palette_color_at(palette: &Palette, index: usize) -> String {
    let base = palette.colors;
    let n = base.len().max(1);
    if index < base.len() {
        return base[index].to_owned();
    }
    let round = (index / n) as f64;
    let (h, s, l) = rgb_to_hsl(hex_to_rgb(base[index % n]));
    let hue = (h + HUE_STEP * round) % 360.0;
    for step in LIGHTNESS_STEPS {
        let rgb = hsl_to_rgb(hue, s, (l + step).clamp(0.0, 1.0));
        let hex = rgb_to_hex(rgb);
        if SURFACES
            .iter()
            .all(|surface| contrast(&hex, surface) >= 3.0)
        {
            return hex;
        }
    }
    base[index % n].to_owned()
}

fn hex_to_rgb(hex: &str) -> [f64; 3] {
    let channel = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
    [channel(1), channel(3), channel(5)]
}

fn rgb_to_hex(rgb: [f64; 3]) -> String {
    let byte = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(rgb[0]),
        byte(rgb[1]),
        byte(rgb[2])
    )
}

/// Hue in degrees [0, 360), saturation and lightness in [0, 1].
fn rgb_to_hsl([r, g, b]: [f64; 3]) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    if s == 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |t: f64| {
        let t = if t < 0.0 {
            t + 1.0
        } else if t > 1.0 {
            t - 1.0
        } else {
            t
        };
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let t = h / 360.0;
    [hue(t + 1.0 / 3.0), hue(t), hue(t - 1.0 / 3.0)]
}

fn luminance(hex: &str) -> f64 {
    let v = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = hex_to_rgb(hex);
    0.2126 * v(r) + 0.7152 * v(g) + 0.0722 * v(b)
}

/// WCAG contrast ratio between two hex colours.
fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Returns the trimmed colour when it is a hex colour (`#rgb`, `#rgba`,
/// `#rrggbb`, `#rrggbbaa`), `None` otherwise. Same rule as the SVG exporter.
pub fn normalize_color(raw: &str) -> Option<String> {
    let text = raw.trim();
    let is_hex = text.starts_with('#')
        && matches!(text.len(), 4 | 5 | 7 | 9)
        && text[1..].chars().all(|c| c.is_ascii_hexdigit());
    is_hex.then(|| text.to_owned())
}

fn own_color(element: &Element) -> Option<String> {
    element.color.as_deref().and_then(normalize_color)
}

/// Own colour, else the colour of the nearest coloured ancestor.
pub fn effective_element_color(diagram: &Diagram, element: &Element) -> Option<String> {
    if let Some(color) = own_color(element) {
        return Some(color);
    }
    let mut current = element;
    for _ in 0..diagram.elements.len() {
        let parent = current
            .parent
            .as_deref()
            .and_then(|id| diagram.element(id))?;
        if let Some(color) = own_color(parent) {
            return Some(color);
        }
        current = parent;
    }
    None
}

/// Own colour, else the effective colour of the source element.
pub fn effective_relationship_color(diagram: &Diagram, rel: &Relationship) -> Option<String> {
    rel.color.as_deref().and_then(normalize_color).or_else(|| {
        diagram
            .element(&rel.from)
            .and_then(|source| effective_element_color(diagram, source))
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteAssignment {
    pub element_id: String,
    pub color: String,
}

/// Elements that receive a palette colour: top-level containers (no parent,
/// at least one child); when there are none, the top-level elements. Notes
/// are never coloured. Document order.
fn palette_targets(diagram: &Diagram) -> Vec<&Element> {
    let top: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|el| el.parent.is_none() && el.kind.as_str() != "note")
        .collect();
    let containers: Vec<&Element> = top
        .iter()
        .copied()
        .filter(|el| {
            diagram
                .elements
                .iter()
                .any(|child| child.parent.as_deref() == Some(el.id.as_str()))
        })
        .collect();
    if containers.is_empty() {
        top
    } else {
        containers
    }
}

/// Lightness steps tried for a lighter nested shade, strongest first.
const LIGHTER_STEPS: [f64; 4] = [0.12, 0.09, 0.06, 0.04];
/// Lightness steps tried for a darker nested shade, strongest first.
const DARKER_STEPS: [f64; 4] = [0.16, 0.12, 0.08, 0.05];

/// Shade of `parent` for a package nested `depth` levels deep (1 = directly
/// inside a top-level container). Odd depths prefer a lighter shade and even
/// depths a darker one; the hue and saturation of the parent are kept. The
/// first step that keeps at least 3:1 contrast on both surfaces and differs
/// from the parent wins; the other direction is tried next, and the parent
/// colour is returned when no shade fits. Mirrored by `nestedShade` in shapes.js.
pub fn nested_shade(parent: &str, depth: usize) -> String {
    if parent.len() != 7 || !parent.is_ascii() || !parent.starts_with('#') {
        return parent.to_owned();
    }
    let (h, s, l) = rgb_to_hsl(hex_to_rgb(parent));
    let lighter = depth % 2 == 1;
    let directions: [(f64, &[f64; 4]); 2] = if lighter {
        [(1.0, &LIGHTER_STEPS), (-1.0, &DARKER_STEPS)]
    } else {
        [(-1.0, &DARKER_STEPS), (1.0, &LIGHTER_STEPS)]
    };
    for (sign, steps) in directions {
        for step in steps {
            let hex = rgb_to_hex(hsl_to_rgb(h, s, (l + sign * step).clamp(0.0, 1.0)));
            let readable = SURFACES
                .iter()
                .all(|surface| contrast(&hex, surface) >= 3.0);
            if readable && !hex.eq_ignore_ascii_case(parent) {
                return hex;
            }
        }
    }
    parent.to_owned()
}

/// Number of `parent` hops from `element` to its top-level ancestor.
fn nesting_depth(diagram: &Diagram, element: &Element) -> usize {
    let mut depth = 0;
    let mut current = element;
    for _ in 0..diagram.elements.len() {
        match current.parent.as_deref().and_then(|id| diagram.element(id)) {
            Some(parent) => {
                depth += 1;
                current = parent;
            }
            None => break,
        }
    }
    depth
}

/// Packages (and profiles) inside another element, shallowest first, in
/// document order within a depth: each one is coloured after its parent.
fn nested_packages(diagram: &Diagram) -> Vec<(usize, &Element)> {
    let mut nested: Vec<(usize, &Element)> = diagram
        .elements
        .iter()
        .filter(|el| el.parent.is_some() && matches!(el.kind.as_str(), "package" | "profile"))
        .map(|el| (nesting_depth(diagram, el), el))
        .collect();
    nested.sort_by_key(|(depth, _)| *depth);
    nested
}

/// Upper bound on colours generated for one palette plan.
const MAX_GENERATED: usize = 4096;

/// Computes the assignments without changing the diagram. Colours are taken
/// in palette order; explicit colours are skipped unless `overwrite`, and the
/// palette colours they already use are avoided while others remain.
pub fn plan_palette(
    diagram: &Diagram,
    palette: &str,
    overwrite: bool,
) -> Result<Vec<PaletteAssignment>, String> {
    let palette = find_palette(palette).ok_or_else(|| {
        let known: Vec<&str> = PALETTES.iter().map(|p| p.id).collect();
        format!(
            "unknown palette `{palette}` (available: {})",
            known.join(", ")
        )
    })?;
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut pending: Vec<&Element> = Vec::new();
    for element in palette_targets(diagram) {
        match own_color(element) {
            Some(color) if !overwrite => {
                used.insert(color.to_ascii_lowercase());
            }
            _ => pending.push(element),
        }
    }
    // Base colours first (skipping used ones), then generated colours until
    // there is one per pending element. Generated colours are never repeated.
    let mut pool: Vec<String> = Vec::new();
    let mut index = 0;
    while pool.len() < pending.len() && index < MAX_GENERATED {
        let color = palette_color_at(palette, index);
        if !used.contains(&color) && !pool.contains(&color) {
            pool.push(color);
        }
        index += 1;
    }
    let mut plan: Vec<PaletteAssignment> = pending
        .into_iter()
        .enumerate()
        .map(|(index, element)| PaletteAssignment {
            element_id: element.id.clone(),
            color: pool[index % pool.len().max(1)].clone(),
        })
        .collect();
    plan.extend(plan_nested(diagram, &plan, overwrite));
    Ok(plan)
}

/// Colours of the packages nested in other elements: a shade of the colour the
/// parent ends up with (own, assigned by `plan`, or inherited), so every level
/// of a package tree is told apart. Explicit colours are kept unless
/// `overwrite`. Parents without any colour leave their nested packages alone.
fn plan_nested(
    diagram: &Diagram,
    plan: &[PaletteAssignment],
    overwrite: bool,
) -> Vec<PaletteAssignment> {
    let mut work = diagram.clone();
    for assignment in plan {
        if let Some(element) = work.element_mut(&assignment.element_id) {
            element.color = Some(assignment.color.clone());
        }
    }
    let mut nested = Vec::new();
    for (depth, element) in nested_packages(diagram) {
        if own_color(element).is_some() && !overwrite {
            continue;
        }
        let parent_color = element
            .parent
            .as_deref()
            .and_then(|id| work.element(id))
            .and_then(|parent| effective_element_color(&work, parent));
        let Some(parent_color) = parent_color else {
            continue;
        };
        let color = nested_shade(&parent_color, depth);
        if color.eq_ignore_ascii_case(&parent_color) {
            continue;
        }
        if let Some(target) = work.element_mut(&element.id) {
            target.color = Some(color.clone());
        }
        nested.push(PaletteAssignment {
            element_id: element.id.clone(),
            color,
        });
    }
    nested
}

/// Applies [`plan_palette`] to the diagram and returns the assignments.
pub fn apply_palette(
    diagram: &mut Diagram,
    palette: &str,
    overwrite: bool,
) -> Result<Vec<PaletteAssignment>, String> {
    let plan = plan_palette(diagram, palette, overwrite)?;
    for assignment in &plan {
        if let Some(element) = diagram.element_mut(&assignment.element_id) {
            element.color = Some(assignment.color.clone());
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;

    fn luminance(hex: &str) -> f64 {
        let v = |i: usize| {
            let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * v(1) + 0.7152 * v(3) + 0.0722 * v(5)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn sample() -> Diagram {
        Diagram::new(DiagramKind::Component, "t").with_elements([
            Element::new("a", "package", "A", 0.0, 0.0, 300.0, 200.0),
            Element::new("a1", "component", "A1", 10.0, 10.0, 80.0, 40.0).with_parent("a"),
            Element::new("a2", "component", "A2", 10.0, 60.0, 80.0, 40.0).with_parent("a1"),
            Element::new("b", "package", "B", 400.0, 0.0, 300.0, 200.0).with_color("#111111"),
            Element::new("b1", "component", "B1", 410.0, 10.0, 80.0, 40.0).with_parent("b"),
            Element::new("c", "package", "C", 800.0, 0.0, 300.0, 200.0),
            Element::new("c1", "component", "C1", 810.0, 10.0, 80.0, 40.0).with_parent("c"),
            Element::new("n", "note", "N", 0.0, 300.0, 80.0, 40.0),
        ])
    }

    #[test]
    fn palettes_are_readable_on_light_and_dark_surfaces() {
        for palette in PALETTES {
            assert!(palette.colors.len() >= 8, "{}", palette.id);
            for color in palette.colors {
                assert!(contrast(color, "#ffffff") >= 3.0, "{} {color}", palette.id);
                assert!(contrast(color, "#131b2e") >= 3.0, "{} {color}", palette.id);
            }
            let unique: BTreeSet<_> = palette.colors.iter().collect();
            assert_eq!(unique.len(), palette.colors.len());
        }
    }

    #[test]
    fn element_colour_inherits_from_nearest_ancestor() {
        let mut d = sample();
        d.element_mut("a").unwrap().color = Some("#ff0000".into());
        let a2 = d.element("a2").unwrap();
        assert_eq!(effective_element_color(&d, a2).as_deref(), Some("#ff0000"));
        d.element_mut("a1").unwrap().color = Some("#00ff00".into());
        let a2 = d.element("a2").unwrap();
        assert_eq!(effective_element_color(&d, a2).as_deref(), Some("#00ff00"));
        assert_eq!(effective_element_color(&d, d.element("c1").unwrap()), None);
    }

    #[test]
    fn parent_cycle_does_not_loop() {
        let mut d = sample();
        d.element_mut("a").unwrap().parent = Some("a2".into());
        assert_eq!(effective_element_color(&d, d.element("a2").unwrap()), None);
    }

    #[test]
    fn relationship_uses_own_colour_else_source_effective_colour() {
        let d = sample();
        let plain = Relationship::new("r1", "dependency", "b1", "c1");
        assert_eq!(
            effective_relationship_color(&d, &plain).as_deref(),
            Some("#111111")
        );
        let own = Relationship::new("r2", "dependency", "b1", "c1").with_color("#abcdef");
        assert_eq!(
            effective_relationship_color(&d, &own).as_deref(),
            Some("#abcdef")
        );
        let none = Relationship::new("r3", "dependency", "c1", "b1");
        assert_eq!(effective_relationship_color(&d, &none), None);
        let invalid = Relationship::new("r4", "dependency", "b1", "c1").with_color("red");
        assert_eq!(
            effective_relationship_color(&d, &invalid).as_deref(),
            Some("#111111")
        );
    }

    #[test]
    fn apply_palette_is_deterministic_and_skips_explicit_colours() {
        let mut first = sample();
        let mut second = sample();
        let a = apply_palette(&mut first, "default", false).unwrap();
        let b = apply_palette(&mut second, "default", false).unwrap();
        assert_eq!(a, b);
        let ids: Vec<&str> = a.iter().map(|x| x.element_id.as_str()).collect();
        assert_eq!(ids, ["a", "c"]);
        assert_eq!(a[0].color, PALETTES[0].colors[0]);
        assert_eq!(a[1].color, PALETTES[0].colors[1]);
        assert_eq!(
            first.element("b").unwrap().color.as_deref(),
            Some("#111111")
        );
        assert!(first.element("a1").unwrap().color.is_none());
    }

    #[test]
    fn overwrite_replaces_explicit_colours_and_unknown_palette_errors() {
        let mut d = sample();
        let plan = apply_palette(&mut d, "vivid", true).unwrap();
        assert_eq!(plan.len(), 3);
        assert_eq!(
            d.element("b").unwrap().color.as_deref(),
            Some(PALETTES[2].colors[1])
        );
        assert!(apply_palette(&mut d, "nope", false).is_err());
    }

    #[test]
    fn without_containers_top_level_elements_are_coloured() {
        let mut d = Diagram::new(DiagramKind::Class, "t").with_elements([
            Element::new("x", "class", "X", 0.0, 0.0, 10.0, 10.0),
            Element::new("y", "class", "Y", 0.0, 0.0, 10.0, 10.0),
        ]);
        let plan = apply_palette(&mut d, "pastel", false).unwrap();
        assert_eq!(plan.len(), 2);
        assert_ne!(plan[0].color, plan[1].color);
    }

    #[test]
    fn twenty_containers_get_distinct_readable_colours() {
        let mut d = Diagram::new(DiagramKind::Component, "t");
        for i in 0..20 {
            let id = format!("p{i}");
            d.elements.push(Element::new(
                id.clone(),
                "package",
                id.clone(),
                0.0,
                0.0,
                300.0,
                200.0,
            ));
            d.elements.push(
                Element::new(format!("c{i}"), "component", "C", 10.0, 10.0, 80.0, 40.0)
                    .with_parent(id),
            );
        }
        let first = apply_palette(&mut d.clone(), "default", false).unwrap();
        let plan = apply_palette(&mut d, "default", false).unwrap();
        assert_eq!(first, plan);
        assert_eq!(plan.len(), 20);
        let unique: BTreeSet<&str> = plan.iter().map(|a| a.color.as_str()).collect();
        assert_eq!(unique.len(), 20);
        for (index, base) in PALETTES[0].colors.iter().enumerate() {
            assert_eq!(plan[index].color, *base);
        }
        for assignment in &plan {
            for surface in SURFACES {
                assert!(
                    contrast(&assignment.color, surface) >= 3.0,
                    "{}",
                    assignment.color
                );
            }
        }
    }

    #[test]
    fn generated_colours_extend_the_base_list_deterministically() {
        assert_eq!(palette_color_at(&PALETTES[0], 0), PALETTES[0].colors[0]);
        assert_eq!(palette_color_at(&PALETTES[0], 7), PALETTES[0].colors[7]);
        let generated: Vec<String> = (0..24).map(|i| palette_color_at(&PALETTES[0], i)).collect();
        assert_eq!(generated[8..].len(), 16);
        assert_eq!(generated[8], "#834fe6");
        for palette in PALETTES {
            for index in 0..24 {
                let color = palette_color_at(palette, index);
                assert!(color.starts_with('#') && color.len() == 7, "{color}");
                assert_eq!(color, palette_color_at(palette, index));
            }
        }
    }

    fn nested_sample() -> Diagram {
        Diagram::new(DiagramKind::Package, "t").with_elements([
            Element::new("top", "package", "Top", 0.0, 0.0, 600.0, 400.0),
            Element::new("mid", "package", "Mid", 10.0, 40.0, 400.0, 300.0).with_parent("top"),
            Element::new("low", "package", "Low", 20.0, 80.0, 300.0, 200.0).with_parent("mid"),
            Element::new("leaf", "class", "Leaf", 30.0, 120.0, 80.0, 40.0).with_parent("low"),
            Element::new("fixed", "package", "Fixed", 30.0, 300.0, 100.0, 50.0)
                .with_parent("top")
                .with_color("#123456"),
        ])
    }

    #[test]
    fn nested_packages_get_shades_of_their_parent() {
        for palette in PALETTES {
            let mut d = nested_sample();
            let plan = apply_palette(&mut d, palette.id, false).unwrap();
            let ids: Vec<&str> = plan.iter().map(|a| a.element_id.as_str()).collect();
            assert_eq!(ids, ["top", "mid", "low"], "{}", palette.id);
            let top = d.element("top").unwrap().color.clone().unwrap();
            let mid = d.element("mid").unwrap().color.clone().unwrap();
            let low = d.element("low").unwrap().color.clone().unwrap();
            assert_eq!(top, palette.colors[0]);
            assert_ne!(mid, top, "{}", palette.id);
            assert_ne!(low, mid, "{}", palette.id);
            for color in [&mid, &low] {
                for surface in SURFACES {
                    assert!(contrast(color, surface) >= 3.0, "{} {color}", palette.id);
                }
            }
            // The explicit colour stays; leaves still inherit from the nearest container.
            assert_eq!(
                d.element("fixed").unwrap().color.as_deref(),
                Some("#123456")
            );
            let leaf = d.element("leaf").unwrap();
            assert_eq!(effective_element_color(&d, leaf), Some(low));
        }
    }

    #[test]
    fn overwrite_recolours_explicit_nested_packages() {
        let mut d = nested_sample();
        let plan = apply_palette(&mut d, "default", true).unwrap();
        assert!(plan.iter().any(|a| a.element_id == "fixed"));
        assert_ne!(
            d.element("fixed").unwrap().color.as_deref(),
            Some("#123456")
        );
    }

    #[test]
    fn nested_shades_are_pinned() {
        assert_eq!(nested_shade("#584fe6", 1), "#8b85ee");
        assert_eq!(nested_shade("#584fe6", 2), "#8b85ee");
        assert_eq!(nested_shade("#d97706", 1), "#9d5604");
        assert_eq!(nested_shade("#d97706", 2), "#9d5604");
        assert_eq!(nested_shade("#0891b2", 3), "#09a1c6");
        assert_eq!(nested_shade("#abc", 1), "#abc");
    }

    #[test]
    fn nested_shade_ignores_non_ascii_colours() {
        // Seven bytes, but byte-slicing would split the multi-byte characters.
        assert_eq!(nested_shade("#ééé", 1), "#ééé");
        assert_eq!(nested_shade("#é1234", 2), "#é1234");
    }
}
