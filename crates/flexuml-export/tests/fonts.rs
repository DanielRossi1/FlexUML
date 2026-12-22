//! The width tables used to size and wrap text (Rust and JavaScript) must be
//! the advance widths of the fonts that draw it.

use flexuml_domain::text::advance;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

const MEDIUM: &[u8] = include_bytes!("../../flexuml-desktop/ui/fonts/Inter-Medium.ttf");
const BOLD: &[u8] = include_bytes!("../../flexuml-desktop/ui/fonts/Inter-Bold.ttf");
const METRICS_JS: &str = include_str!("../../flexuml-desktop/ui/js/metrics.js");

/// Advance widths in font units (0 when the font lacks the character) over the
/// ranges the tables cover.
fn font_widths(data: &[u8], ranges: &[(u32, u32)]) -> Vec<(char, u32)> {
    let font = FontRef::new(data).expect("bundled font");
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    ranges
        .iter()
        .flat_map(|&(low, high)| low..=high)
        .filter_map(char::from_u32)
        .map(|ch| {
            let width = charmap
                .map(ch)
                .and_then(|glyph| metrics.advance_width(glyph))
                .unwrap_or(0.0);
            (ch, width as u32)
        })
        .collect()
}

/// The numbers inside `export const <name> = [ ... ];`.
fn js_numbers(name: &str) -> Vec<u32> {
    let start = METRICS_JS
        .find(&format!("const {name} = ["))
        .unwrap_or_else(|| panic!("metrics.js has no {name} table"));
    let body = &METRICS_JS[start..];
    let body = &body[body.find('[').expect("table start") + 1..body.find(';').expect("table end")];
    body.split(|c: char| c == ',' || c == '[' || c == ']' || c.is_whitespace())
        .filter(|item| !item.is_empty())
        .map(|item| match item.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).expect("hex number"),
            None => item.parse().expect("number"),
        })
        .collect()
}

#[test]
fn width_tables_match_the_bundled_fonts() {
    let ranges: Vec<(u32, u32)> = js_numbers("RANGES")
        .chunks(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    for (table, bold, data) in [("REGULAR", false, MEDIUM), ("BOLD", true, BOLD)] {
        let expected = font_widths(data, &ranges);
        let js = js_numbers(table);
        assert_eq!(js.len(), expected.len(), "{table} length in metrics.js");
        for ((ch, units), js_units) in expected.into_iter().zip(js) {
            assert_eq!(js_units, units, "metrics.js {table} {ch:?}");
            if units > 0 {
                let rust = advance(ch, bold) * 2048.0;
                assert!(
                    (rust - f64::from(units)).abs() < 1e-6,
                    "widths.rs {table} {ch:?}: {rust} != {units}"
                );
            }
        }
    }
}
