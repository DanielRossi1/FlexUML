//! Export decorations: UML 2.5 frame with name tag, centred title and title
//! block (cartouche). Pure geometry and SVG fragments; `svg` places them.

use std::fmt::Write as _;

use flexuml_application::{ExportOptions, ProfileDefaults};
use flexuml_domain::text::{text_width, text_width_bold, truncate_chars};
use flexuml_domain::{Diagram, DiagramKind};

use crate::theme::{self, BORDER, INK, MUTED, SURFACE};

/// Space between the canvas edge and the frame.
const OUTER: f64 = 12.0;
const TAG_H: f64 = 22.0;
const ROW_H: f64 = 17.0;
const BLOCK_GAP: f64 = 10.0;
const MAX_VALUE_CHARS: usize = 42;

/// Short heading label of the UML 2.5 frame (Annex A) for a diagram kind.
pub fn frame_abbreviation(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Class | DiagramKind::CompositeStructure => "class",
        DiagramKind::Object => "obj",
        DiagramKind::Component => "cmp",
        DiagramKind::Package => "pkg",
        DiagramKind::Deployment => "dep",
        DiagramKind::Profile => "profile",
        DiagramKind::UseCase => "uc",
        DiagramKind::Activity => "act",
        DiagramKind::StateMachine => "stm",
        DiagramKind::Sequence => "sd",
        DiagramKind::Communication => "com",
        DiagramKind::InteractionOverview => "io",
        DiagramKind::Timing => "timing",
        DiagramKind::C4Context
        | DiagramKind::C4Container
        | DiagramKind::C4Component
        | DiagramKind::C4Code => "c4",
        DiagramKind::Dag => "dag",
        DiagramKind::Dfd => "dfd",
        DiagramKind::Graph => "graph",
        DiagramKind::AiArchitecture => "ai",
        DiagramKind::NeuralArchitecture => "nn",
    }
}

/// Resolved decoration plan for one export.
pub struct Decor {
    tag: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    rows: Vec<(&'static str, String)>,
    footer: Option<String>,
    tag_w: f64,
    block_w: f64,
    label_w: f64,
}

/// Canvas geometry computed for a given content size.
pub struct Placement {
    pub width: f64,
    pub height: f64,
    pub content_x: f64,
    pub content_y: f64,
}

fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|&ch| crate::svg::is_xml_char(ch))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn pick(own: &str, fallback: &str) -> String {
    let own = clean(own);
    if own.is_empty() {
        clean(fallback)
    } else {
        own
    }
}

impl Decor {
    /// Resolves what is drawn from the front matter, the options and the
    /// profile defaults. Returns `None` when every decoration is off.
    pub fn plan(diagram: &Diagram, options: &ExportOptions) -> Option<Self> {
        let meta = &diagram.meta;
        let frame = options.frame.unwrap_or(meta.frame);
        let show_title = options.title.unwrap_or(meta.show_title);
        let show_block = options.title_block.unwrap_or(meta.title_block);
        if !(frame || show_title || show_block) {
            return None;
        }
        let title = clean(&diagram.title);
        let tag = frame.then(|| {
            let name = truncate_chars(&title, 36);
            format!("{} {}", frame_abbreviation(diagram.kind), name)
        });
        let subtitle = clean(&meta.subtitle);
        let defaults = &options.defaults;
        let candidates: [(&'static str, String); 8] = [
            ("Title", title.clone()),
            ("Project", pick(&meta.project, &defaults.project)),
            ("Author", pick(&meta.author, &defaults.author)),
            (
                "Organization",
                pick(&meta.organization, &defaults.organization),
            ),
            ("Version", clean(&meta.version)),
            ("Status", clean(&meta.status)),
            (
                "Date",
                pick(&meta.date, options.date.as_deref().unwrap_or("")),
            ),
            ("Source", clean(options.source.as_deref().unwrap_or(""))),
        ];
        let rows: Vec<(&'static str, String)> = if show_block {
            candidates
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .map(|(label, value)| (label, truncate_chars(&value, MAX_VALUE_CHARS)))
                .collect()
        } else {
            Vec::new()
        };
        let footer = show_block.then(|| format!("FlexUML {}", env!("CARGO_PKG_VERSION")));
        let label_w = rows
            .iter()
            .map(|(label, _)| text_width(label, 9.5))
            .fold(0.0, f64::max);
        let value_w = rows
            .iter()
            .map(|(_, value)| text_width(value, 11.0))
            .fold(0.0, f64::max);
        let footer_w = footer.as_deref().map_or(0.0, |text| text_width(text, 9.0));
        let block_w = if show_block {
            (label_w + value_w + 28.0).max(footer_w + 16.0).max(150.0)
        } else {
            0.0
        };
        Some(Self {
            tag_w: tag
                .as_deref()
                .map_or(0.0, |text| text_width_bold(text, 12.0) + 30.0),
            tag,
            title: show_title.then_some(title),
            subtitle: (show_title && !subtitle.is_empty()).then_some(subtitle),
            rows,
            footer,
            block_w,
            label_w,
        })
    }

    fn outer(&self) -> f64 {
        if self.tag.is_some() {
            OUTER
        } else {
            0.0
        }
    }

    fn head_height(&self) -> f64 {
        let mut height = 0.0;
        if self.tag.is_some() {
            height += TAG_H + 8.0;
        }
        if self.title.is_some() {
            height += 34.0;
        }
        if self.subtitle.is_some() {
            height += 20.0;
        }
        if height > 0.0 {
            height += 6.0;
        }
        height
    }

    fn block_height(&self) -> f64 {
        if self.block_w == 0.0 {
            0.0
        } else {
            self.rows.len() as f64 * ROW_H + 18.0
        }
    }

    fn foot_height(&self) -> f64 {
        if self.block_w == 0.0 {
            0.0
        } else {
            self.block_height() + BLOCK_GAP * 2.0
        }
    }

    /// Canvas size and content origin for a diagram body of the given size.
    pub fn place(&self, content_w: f64, content_h: f64) -> Placement {
        let title_w = self
            .title
            .as_deref()
            .map_or(0.0, |text| text_width_bold(text, 20.0) + 48.0);
        let sub_w = self
            .subtitle
            .as_deref()
            .map_or(0.0, |text| text_width(text, 13.0) + 48.0);
        let inner_w = content_w
            .max(title_w)
            .max(sub_w)
            .max(self.block_w + BLOCK_GAP * 2.0)
            .max(self.tag_w + 24.0);
        let outer = self.outer();
        Placement {
            width: inner_w + 2.0 * outer,
            height: content_h + self.head_height() + self.foot_height() + 2.0 * outer,
            content_x: outer + (inner_w - content_w) / 2.0,
            content_y: outer + self.head_height(),
        }
    }

    /// SVG drawn behind the diagram: the frame rectangle.
    pub fn render_frame(&self, out: &mut String, size: &Placement) {
        if self.tag.is_none() {
            return;
        }
        let _ = writeln!(
            out,
            "<rect x=\"{o}\" y=\"{o}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"none\" stroke=\"{BORDER}\" stroke-width=\"1.2\"/>",
            super::svg_num(size.width - 2.0 * OUTER),
            super::svg_num(size.height - 2.0 * OUTER),
            o = OUTER
        );
    }

    /// SVG drawn over the canvas: name tag, title and title block.
    pub fn render_overlay(&self, out: &mut String, size: &Placement) {
        let num = super::svg_num;
        let rich = crate::svg::rich_content;
        let outer = self.outer();
        let mut y = outer;
        if let Some(tag) = &self.tag {
            let (x0, y0, w) = (outer, outer, self.tag_w);
            let tag_fill = theme::FAMILIES[5].3;
            // The tag follows the rounded corner of the frame.
            let _ = writeln!(
                out,
                "<path d=\"M {} {} Q {} {} {} {} H {} V {} L {} {} H {} Z\" fill=\"{tag_fill}\" stroke=\"{BORDER}\" stroke-width=\"1.2\"/>\n<text x=\"{}\" y=\"{}\" font-size=\"12\" font-weight=\"600\" fill=\"{INK}\">{}</text>",
                num(x0), num(y0 + 8.0), num(x0), num(y0), num(x0 + 8.0), num(y0),
                num(x0 + w), num(y0 + TAG_H - 7.0),
                num(x0 + w - 8.0), num(y0 + TAG_H), num(x0),
                num(x0 + 10.0), num(y0 + 15.0), rich(tag, 12.0, false)
            );
            y += TAG_H + 8.0;
        }
        let centre = size.width / 2.0;
        if let Some(title) = &self.title {
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"20\" font-weight=\"700\" fill=\"{INK}\">{}</text>",
                num(centre), num(y + 22.0), rich(title, 20.0, false)
            );
            y += 34.0;
        }
        if let Some(subtitle) = &self.subtitle {
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"13\" fill=\"{MUTED}\">{}</text>",
                num(centre), num(y + 12.0), rich(subtitle, 13.0, false)
            );
        }
        if self.block_w > 0.0 {
            self.render_block(out, size);
        }
    }

    fn render_block(&self, out: &mut String, size: &Placement) {
        let num = super::svg_num;
        let esc = super::svg_esc;
        let rich = crate::svg::rich_content;
        let h = self.block_height();
        let x = size.width - self.outer() - BLOCK_GAP - self.block_w;
        let y = size.height - self.outer() - BLOCK_GAP - h;
        let _ = writeln!(
            out,
            "<g class=\"title-block\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{SURFACE}\" stroke=\"{BORDER}\" stroke-width=\"1.2\"/>",
            num(x), num(y), num(self.block_w), num(h)
        );
        let split = x + self.label_w + 16.0;
        let rows_h = self.rows.len() as f64 * ROW_H;
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{BORDER}\" stroke-width=\"1\"/>",
            num(split), num(y), num(split), num(y + rows_h)
        );
        for (index, (label, value)) in self.rows.iter().enumerate() {
            let top = y + index as f64 * ROW_H;
            if index > 0 {
                let _ = writeln!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{BORDER}\" stroke-width=\"1\"/>",
                    num(x), num(top), num(x + self.block_w), num(top)
                );
            }
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" font-size=\"9.5\" fill=\"{MUTED}\">{}</text><text x=\"{}\" y=\"{}\" font-size=\"11\" fill=\"{INK}\">{}</text>",
                num(x + 7.0), num(top + 12.0), esc(label),
                num(split + 7.0), num(top + 12.5), rich(value, 11.0, false)
            );
        }
        if let Some(footer) = &self.footer {
            let _ = writeln!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{BORDER}\" stroke-width=\"1\"/>\n<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-size=\"9\" fill=\"{MUTED}\">{}</text>",
                num(x), num(y + rows_h), num(x + self.block_w), num(y + rows_h),
                num(x + self.block_w - 7.0), num(y + rows_h + 12.0), esc(footer)
            );
        }
        out.push_str("</g>\n");
    }
}

/// Switches that turn decorations off for one export (`None`: follow the diagram).
#[derive(Debug, Clone, Copy, Default)]
pub struct DecorSwitches {
    pub frame: Option<bool>,
    pub title: Option<bool>,
    pub title_block: Option<bool>,
}

/// Builds the export options shared by the CLI, the app and MCP: the source
/// file name for the title block, the file's modification date (or today when
/// there is no file) as default date, and the profile defaults.
pub fn export_options(
    source_path: Option<&str>,
    defaults: ProfileDefaults,
    switches: DecorSwitches,
) -> ExportOptions {
    let path = source_path.map(str::trim).filter(|path| !path.is_empty());
    let source = path.and_then(|path| {
        std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });
    let modified = path
        .and_then(|path| std::fs::metadata(path).ok())
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| iso_from_unix(elapsed.as_secs() as i64));
    ExportOptions {
        frame: switches.frame,
        title: switches.title,
        title_block: switches.title_block,
        source,
        date: Some(modified.unwrap_or_else(today_iso)),
        defaults,
        scale: None,
    }
}

/// Today's date as `YYYY-MM-DD` (UTC), without a date-time dependency.
pub fn today_iso() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    iso_from_unix(seconds as i64)
}

/// `YYYY-MM-DD` for a Unix timestamp (civil-from-days algorithm).
pub fn iso_from_unix(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg;
    use flexuml_application::ProfileDefaults;
    use flexuml_domain::{DiagramMeta, Element};

    fn diagram(kind: DiagramKind) -> Diagram {
        Diagram::new(kind, "Billing").with_elements([Element::with_catalog_size(
            "a",
            "component",
            "Gateway",
            0.0,
            0.0,
        )])
    }

    fn with_meta(mut d: Diagram) -> Diagram {
        d.meta = DiagramMeta {
            subtitle: "Second iteration".into(),
            project: "Shop".into(),
            author: "A. Writer".into(),
            organization: "Example Org".into(),
            version: "2.1".into(),
            status: "draft".into(),
            date: "2026-02-03".into(),
            ..DiagramMeta::default()
        };
        d
    }

    #[test]
    fn frame_tag_uses_the_uml_abbreviation_and_title() {
        let svg = svg::export(&diagram(DiagramKind::Component));
        assert!(svg.contains(">cmp Billing</text>"));
        assert!(svg.contains("font-size=\"20\""));
        assert!(svg.contains("class=\"title-block\""));
        assert!(svg::export(&diagram(DiagramKind::Class)).contains(">class Billing<"));
        assert!(svg::export(&diagram(DiagramKind::Sequence)).contains(">sd Billing<"));
    }

    #[test]
    fn title_block_rows_appear_only_when_set() {
        let plain = svg::export(&diagram(DiagramKind::Component));
        for label in [
            ">Author<",
            ">Project<",
            ">Version<",
            ">Status<",
            ">Date<",
            ">Source<",
        ] {
            assert!(!plain.contains(label), "{label} without a value");
        }
        assert!(plain.contains(">Title<"));
        assert!(plain.contains(&format!("FlexUML {}", env!("CARGO_PKG_VERSION"))));
        let full = svg::export(&with_meta(diagram(DiagramKind::Component)));
        for text in [
            ">Author<",
            ">A. Writer<",
            ">Organization<",
            ">2.1<",
            ">draft<",
            ">2026-02-03<",
            "Second iteration",
        ] {
            assert!(full.contains(text), "missing {text}");
        }
    }

    #[test]
    fn profile_defaults_and_options_fill_missing_rows() {
        let options = ExportOptions {
            source: Some("billing.md".into()),
            date: Some("2030-01-02".into()),
            defaults: ProfileDefaults {
                author: "Default Author".into(),
                ..ProfileDefaults::default()
            },
            ..ExportOptions::default()
        };
        let svg = svg::export_with(&diagram(DiagramKind::Component), &options);
        assert!(svg.contains(">Default Author<"));
        assert!(svg.contains(">billing.md<"));
        assert!(svg.contains(">2030-01-02<"));
        // The diagram's own value wins over the profile default.
        let own = svg::export_with(&with_meta(diagram(DiagramKind::Component)), &options);
        assert!(own.contains(">A. Writer<") && !own.contains("Default Author"));
    }

    #[test]
    fn switches_turn_each_decoration_off() {
        let mut d = with_meta(diagram(DiagramKind::Component));
        d.meta.frame = false;
        let no_frame = svg::export(&d);
        assert!(!no_frame.contains(">cmp Billing<"));
        assert!(no_frame.contains("title-block"));
        d.meta.show_title = false;
        d.meta.title_block = false;
        let bare = svg::export(&d);
        assert!(!bare.contains("title-block") && !bare.contains("font-size=\"20\""));
        let off = ExportOptions {
            frame: Some(false),
            title: Some(false),
            title_block: Some(false),
            ..ExportOptions::default()
        };
        let plain = svg::export_with(&with_meta(diagram(DiagramKind::Component)), &off);
        assert_eq!(plain, bare);
    }

    #[test]
    fn decorations_grow_the_canvas_without_overlapping() {
        let plain = ExportOptions {
            frame: Some(false),
            title: Some(false),
            title_block: Some(false),
            ..ExportOptions::default()
        };
        let d = diagram(DiagramKind::Component);
        let bare = Decor::plan(&d, &plain);
        assert!(bare.is_none());
        let decor = Decor::plan(&d, &ExportOptions::default()).unwrap();
        let place = decor.place(300.0, 200.0);
        assert!(place.width >= 300.0 && place.height > 200.0);
        assert!(place.content_y >= TAG_H);
        assert!(place.height >= place.content_y + 200.0 + decor.block_height());
    }

    #[test]
    fn png_renders_with_decorations() {
        let png = crate::CompositeExporter
            .export_png(&with_meta(diagram(DiagramKind::Component)), 1.0)
            .unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn unix_time_converts_to_iso_dates() {
        assert_eq!(iso_from_unix(0), "1970-01-01");
        assert_eq!(iso_from_unix(1_709_164_800), "2024-02-29");
        assert_eq!(iso_from_unix(1_798_761_600), "2027-01-01");
    }

    #[test]
    fn clean_drops_forbidden_xml_characters() {
        assert_eq!(clean("Pro\u{1}duct\u{2}  name\u{FFFF}"), "Product name");
    }
}
