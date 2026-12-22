//! Pictures embedded in a document as base64 data URIs. Nothing here reads a
//! path or a URL: a document only ever carries the bytes of its pictures.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{Diagram, Element};

/// Picture id to data URI. Shared, so copies of a diagram cost nothing.
pub type Images = Arc<BTreeMap<String, String>>;

/// Element prop that holds the id of a picture.
pub const IMAGE: &str = "image";
pub const FIT: &str = "fit";
pub const OPACITY: &str = "opacity";
pub const ALT: &str = "alt";

/// Largest picture, decoded.
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
/// Largest sum of the pictures of a document, decoded.
pub const MAX_DOCUMENT_BYTES: usize = 24 * 1024 * 1024;

/// Accepted media types.
pub const MEDIA_TYPES: [&str; 5] = [
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/svg+xml",
];

/// What a data URI holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    pub media_type: &'static str,
    /// Decoded size.
    pub bytes: usize,
}

/// Checks a data URI: an accepted type, strict base64, the magic number of the
/// type and the size limit.
pub fn inspect(uri: &str) -> Result<ImageInfo, String> {
    let rest = uri
        .strip_prefix("data:")
        .ok_or("a picture must be a `data:` URI")?;
    let (media, data) = rest
        .split_once(";base64,")
        .ok_or("a picture must be a base64 data URI")?;
    let media_type = MEDIA_TYPES
        .into_iter()
        .find(|known| *known == media)
        .ok_or("unknown picture type (use PNG, JPEG, WebP, GIF or SVG)")?;
    let too_large = || "picture larger than 4 MB".to_owned();
    // Refuse before looking at a very long text.
    if data.len() > MAX_IMAGE_BYTES / 3 * 4 + 4 {
        return Err(too_large());
    }
    let bytes = decoded_len(data.as_bytes()).ok_or("broken base64 data")?;
    if bytes > MAX_IMAGE_BYTES {
        return Err(too_large());
    }
    // The head is enough for the magic number. An SVG may open with a long
    // prolog.
    let head = data.len().min(if media_type == "image/svg+xml" {
        65536
    } else {
        32
    });
    let head = decode_base64(&data.as_bytes()[..head / 4 * 4]);
    let matches = match media_type {
        "image/png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => head.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/gif" => head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a"),
        "image/webp" => head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"),
        _ => is_svg(&head),
    };
    if !matches {
        return Err(format!("the data is not a {media_type} picture"));
    }
    Ok(ImageInfo { media_type, bytes })
}

/// Media type and bytes of a valid data URI.
pub fn decode(uri: &str) -> Option<(&'static str, Vec<u8>)> {
    let info = inspect(uri).ok()?;
    let (_, data) = uri.split_once(";base64,")?;
    Some((info.media_type, decode_base64(data.as_bytes())))
}

/// The first element of the text is `<svg`, after a prolog of declarations
/// and comments.
fn is_svg(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head);
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let skip = if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<!") {
            ">"
        } else {
            return rest.starts_with("<svg");
        };
        match rest.find(skip) {
            Some(end) => rest = rest[end + skip.len()..].trim_start(),
            None => return false,
        }
    }
}

fn sextet(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}

/// Decoded length of strict, padded base64. `None` when broken or empty.
fn decoded_len(data: &[u8]) -> Option<usize> {
    if data.is_empty() || !data.len().is_multiple_of(4) {
        return None;
    }
    let padding = data.iter().rev().take(2).filter(|b| **b == b'=').count();
    data[..data.len() - padding]
        .iter()
        .all(|byte| sextet(*byte).is_some())
        .then(|| data.len() / 4 * 3 - padding)
}

/// Decodes base64 up to its padding.
fn decode_base64(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for value in data.iter().map_while(|byte| sextet(*byte)) {
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    out
}

/// How a picture fills its area (`fit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureFit {
    /// Whole picture, proportions kept.
    Contain,
    /// Area filled, proportions kept, the rest cut.
    Cover,
    Stretch,
}

pub fn fit_of(el: &Element) -> PictureFit {
    match el.props.get(FIT).map(|value| value.trim()) {
        Some("cover") => PictureFit::Cover,
        Some("stretch") => PictureFit::Stretch,
        _ => PictureFit::Contain,
    }
}

/// `opacity` from 0 to 1, 1 when unset or invalid.
pub fn opacity_of(el: &Element) -> f64 {
    el.props
        .get(OPACITY)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| (0.0..=1.0).contains(value))
        .unwrap_or(1.0)
}

/// Kinds that can show a picture.
pub fn shows_picture(kind: &str) -> bool {
    matches!(kind, "image" | "nn_tensor")
}

/// What is wrong with the picture props of an element.
pub(crate) fn element_problems(diagram: &Diagram, el: &Element) -> Vec<String> {
    if !shows_picture(el.kind.as_str()) {
        return Vec::new();
    }
    let mut problems = Vec::new();
    if let Some(id) = el.props.get(IMAGE) {
        // An empty store means the caller left the pictures out.
        if !diagram.images.is_empty() && !diagram.images.contains_key(id) {
            problems.push(format!("picture `{id}` is missing"));
        }
    }
    if let Some(value) = el.props.get(FIT) {
        if !matches!(value.trim(), "contain" | "cover" | "stretch") {
            problems.push(format!("`fit` has an invalid value `{value}`"));
        }
    }
    if let Some(value) = el.props.get(OPACITY) {
        let valid = value
            .trim()
            .parse::<f64>()
            .is_ok_and(|v| (0.0..=1.0).contains(&v));
        if !valid {
            problems.push(format!("`opacity` has an invalid value `{value}`"));
        }
    }
    problems
}

/// The pictures of `diagram` that some element shows.
pub fn used(diagram: &Diagram) -> BTreeMap<&str, &str> {
    let ids: BTreeSet<&str> = diagram
        .elements
        .iter()
        .filter(|el| shows_picture(el.kind.as_str()))
        .filter_map(|el| el.props.get(IMAGE).map(String::as_str))
        .collect();
    diagram
        .images
        .iter()
        .filter(|(id, _)| ids.contains(id.as_str()))
        .map(|(id, uri)| (id.as_str(), uri.as_str()))
        .collect()
}

/// Validation errors of the picture store, as `(id, message)`.
pub(crate) fn store_errors(images: &Images) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    let mut total = 0;
    for (id, uri) in images.iter() {
        match inspect(uri) {
            Ok(info) => total += info.bytes,
            Err(message) => errors.push((id.clone(), message)),
        }
    }
    if total > MAX_DOCUMENT_BYTES {
        errors.push((
            "*".to_owned(),
            "the pictures of the document are larger than 24 MB".to_owned(),
        ));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::DiagramKind;

    /// A 1x1 PNG.
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ\
        AAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    fn picture(uri: &str) -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Class, "d");
        let mut el = Element::with_catalog_size("a", "image", "", 0.0, 0.0);
        el.props.insert(IMAGE.to_owned(), "p".to_owned());
        diagram.elements.push(el);
        diagram.images = Arc::new([("p".to_owned(), uri.to_owned())].into());
        diagram
    }

    #[test]
    fn good_pictures_pass() {
        assert_eq!(inspect(PNG).unwrap().media_type, "image/png");
        assert!(picture(PNG).validate().is_ok());
        assert!(picture(PNG).warnings().is_empty());
        // `<svg xmlns="x"><script>alert(1)</script></svg>` stays data.
        let svg = "data:image/svg+xml;base64,\
                   PHN2ZyB4bWxucz0ieCI+PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pjwvc3ZnPg==";
        assert!(picture(svg).validate().is_ok());
        assert_eq!(decode(svg).unwrap().1.last(), Some(&b'>'));
    }

    #[test]
    fn hostile_pictures_are_refused() {
        let huge = format!("data:image/png;base64,iVBORw0KGgo{}", "A".repeat(6_000_001));
        for uri in [
            "/etc/passwd",
            "file:///etc/passwd",
            "https://example.org/a.png",
            "data:text/html;base64,PGh0bWw+",
            "data:image/png,plain",
            "data:image/png;base64,@@@@",
            "data:image/png;base64,abc",
            "data:image/png;base64,",
            // A JPEG that says it is a PNG.
            "data:image/png;base64,/9j/4AAQSkZJRg==",
            // HTML that says it is an SVG.
            "data:image/svg+xml;base64,PGh0bWw+PC9odG1sPg==",
            huge.as_str(),
        ] {
            let shown = &uri[..uri.len().min(40)];
            assert!(inspect(uri).is_err(), "{shown}");
            assert!(picture(uri).validate().is_err(), "{shown}");
        }
    }

    #[test]
    fn the_document_has_a_total_limit() {
        let body = "A".repeat(4 * 1024 * 1024 / 3 * 4 - 12);
        let one = format!("data:image/png;base64,iVBORw0KGgoA{body}");
        assert!(inspect(&one).is_ok(), "{:?}", inspect(&one));
        let many: BTreeMap<String, String> = (0..7).map(|i| (i.to_string(), one.clone())).collect();
        assert_eq!(store_errors(&Arc::new(many)).len(), 1);
    }

    #[test]
    fn a_missing_picture_is_a_warning() {
        let mut diagram = picture(PNG);
        diagram.elements[0]
            .props
            .insert(IMAGE.to_owned(), "gone".to_owned());
        assert!(diagram.validate().is_ok());
        assert_eq!(diagram.warnings().len(), 1);
        assert!(used(&diagram).is_empty());
    }

    #[test]
    fn every_kind_takes_pictures_and_layout_does_not_need_them() {
        use crate::layout::{auto_layout, check_layout, LayoutDirection, LayoutOptions};
        for spec in crate::catalog::DIAGRAM_SPECS {
            let mut with = picture(PNG);
            with.kind = spec.kind;
            assert!(with.validate().is_ok(), "{}", spec.kind.id());
            let mut without = with.clone();
            without.images = Images::default();
            assert!(without.warnings().is_empty());
            let options = LayoutOptions::default();
            let a = auto_layout(&with, &options, LayoutDirection::LeftToRight);
            let b = auto_layout(&without, &options, LayoutDirection::LeftToRight);
            assert_eq!(a.elements, b.elements);
            assert_eq!(check_layout(&a, &options), check_layout(&b, &options));
        }
    }
}
