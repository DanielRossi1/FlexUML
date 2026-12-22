//! Embedded pictures on the MCP side. Replies never carry picture data: every
//! data URI is shortened. A document that comes back with a shortened value
//! keeps the stored picture of that id.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::dto::DiagramDto;

const START: &str = "data:image/";
const MARK: &str = ";base64,";
/// Payloads up to this length are shown as they are.
const SHOWN: usize = 64;

fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
}

/// `data:image/png;base64,... (123 KB)` in place of every picture in `text`.
pub fn shorten(text: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find(START) {
        let start = from + found;
        let kind = text[start + START.len()..]
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            .count();
        let after = start + START.len() + kind;
        from = after;
        if !text[after..].starts_with(MARK) {
            continue;
        }
        let payload = after + MARK.len();
        let length = text[payload..]
            .bytes()
            .take_while(|b| is_base64(*b))
            .count();
        from = payload + length;
        if length <= SHOWN {
            continue;
        }
        out.push_str(&text[done..payload]);
        let kilobytes = (length / 4 * 3).div_ceil(1024);
        out.push_str(&format!("... ({kilobytes} KB)"));
        done = from;
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// Shortens every string of a reply.
pub fn shorten_value(value: &mut Value) {
    match value {
        Value::String(text) => {
            if let Cow::Owned(short) = shorten(text) {
                *text = short;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(shorten_value),
        Value::Object(map) => map.values_mut().for_each(shorten_value),
        _ => {}
    }
}

fn is_shortened(uri: &str) -> bool {
    uri.starts_with(START) && uri.contains(";base64,... (")
}

/// Ids of pictures the elements show.
fn referenced(diagram: &DiagramDto) -> BTreeSet<String> {
    diagram
        .elements
        .iter()
        .filter(|el| flexuml_domain::images::shows_picture(&el.kind))
        .filter_map(|el| el.props.get(flexuml_domain::images::IMAGE))
        .cloned()
        .collect()
}

/// Puts the stored pictures back into a Markdown document written from a
/// shortened reply, before it is read.
pub fn restore_markdown(markdown: &str, stored: &BTreeMap<String, String>) -> String {
    let mut text = markdown.to_owned();
    for (id, uri) in stored {
        let short = shorten(uri);
        if short == uri.as_str() {
            continue;
        }
        for quote in ["", "'", "\""] {
            text = text.replace(
                &format!("  {id}: {quote}{short}{quote}"),
                &format!("  {id}: {uri}"),
            );
        }
    }
    text
}

/// Gives a document that came from the client its stored pictures back:
/// shortened values, and pictures it uses but left out.
pub fn restore(diagram: &mut DiagramDto, stored: &BTreeMap<String, String>) {
    for (id, uri) in &mut diagram.images {
        if is_shortened(uri) {
            if let Some(full) = stored.get(id) {
                uri.clone_from(full);
            }
        }
    }
    for id in referenced(diagram) {
        if let Some(full) = stored.get(&id) {
            diagram.images.entry(id).or_insert_with(|| full.clone());
        }
    }
}

/// Moves a data URI written into the `image` prop by a tool into the picture
/// store, then drops the pictures no element uses.
pub fn adopt(diagram: &mut DiagramDto) {
    let images = &mut diagram.images;
    let mut next = 1;
    for el in &mut diagram.elements {
        if !flexuml_domain::images::shows_picture(&el.kind) {
            continue;
        }
        let Some(value) = el.props.get_mut(flexuml_domain::images::IMAGE) else {
            continue;
        };
        if !value.starts_with("data:") {
            continue;
        }
        let known = images
            .iter()
            .find(|(_, uri)| *uri == value)
            .map(|(id, _)| id.clone());
        let id = known.unwrap_or_else(|| {
            while images.contains_key(&format!("img{next}")) {
                next += 1;
            }
            let id = format!("img{next}");
            images.insert(id.clone(), value.clone());
            id
        });
        *value = id;
    }
    let used = referenced(diagram);
    diagram.images.retain(|id, _| used.contains(id));
}
