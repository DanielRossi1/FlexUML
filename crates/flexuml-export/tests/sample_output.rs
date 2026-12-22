//! Checks the Mermaid and PlantUML text of every bundled sample: each
//! element is written, and each alias used by a relationship is declared.

use std::collections::BTreeSet;

use flexuml_domain::text::rich::{self, Script};
use flexuml_domain::{Diagram, DiagramKind, Element};
use flexuml_export::CompositeExporter;

/// Mermaid escapes quotes and semicolons inside labels.
fn mermaid_label(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ")
        .replace(';', "#59;")
        .replace('"', "#quot;")
        .trim()
        .to_owned()
}

/// PlantUML labels use single quotes instead of double quotes.
fn plantuml_label(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ")
        .replace('"', "'")
        .trim()
        .to_owned()
}

/// The text a note shows, when it has one. Notes display their body, so the
/// name is only an identifier and is not written.
fn shown_text(element: &Element) -> Option<&str> {
    let text = element.text.trim();
    (element.kind.as_str() == "note" && !text.is_empty()).then_some(text)
}

/// Elements whose name must appear in the output.
fn named_elements(diagram: &Diagram) -> Vec<&Element> {
    diagram
        .elements
        .iter()
        .filter(|element| !element.name.trim().is_empty())
        .filter(|element| shown_text(element).is_none())
        // A fragment is written as its guard, without the brackets, so the
        // guard check in `written_texts` covers it instead.
        .filter(|element| element.kind.as_str() != "fragment")
        .collect()
}

/// Aliases used by Mermaid C4 `Rel`-style lines that no declaration defines.
fn undeclared_c4_aliases(out: &str) -> Vec<String> {
    let mut declared = BTreeSet::new();
    let mut used = Vec::new();
    for line in out.lines().map(str::trim) {
        let Some(open) = line.find('(') else {
            continue;
        };
        let keyword = &line[..open];
        let args: Vec<&str> = line[open + 1..]
            .split(',')
            .map(|arg| arg.trim().trim_end_matches(')'))
            .collect();
        if keyword.starts_with("Rel") || keyword == "BiRel" {
            used.push(args[0].to_owned());
            used.push(args[1].to_owned());
        } else if keyword.chars().all(|ch| ch.is_ascii_alphabetic())
            && keyword != "UpdateLayoutConfig"
        {
            declared.insert(args[0].to_owned());
        }
    }
    used.into_iter()
        .filter(|alias| !declared.contains(alias))
        .collect()
}

/// Aliases used on PlantUML relation lines that no `as ALIAS` declares.
fn undeclared_plantuml_aliases(out: &str) -> Vec<String> {
    const ARROWS: [&str; 15] = [
        "-->",
        "--",
        "..>",
        "--|>",
        "..|>",
        "o--",
        "*--",
        "-[dotted]->",
        "->",
        "->>",
        "-->>",
        "<--",
        "<-",
        "<|--",
        "...",
    ];
    let mut declared = BTreeSet::new();
    let mut used = Vec::new();
    for line in out.lines().map(str::trim) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if let Some(position) = tokens.iter().position(|token| *token == "as") {
            if let Some(alias) = tokens.get(position + 1) {
                declared.insert(alias.trim_end_matches('{').to_owned());
            }
        }
        if line.starts_with("note") || line.starts_with('\'') {
            continue;
        }
        let head = line.split(" : ").next().unwrap_or("");
        let head_tokens: Vec<&str> = head.split_whitespace().collect();
        if head_tokens.len() < 3 || !head_tokens.iter().any(|token| ARROWS.contains(token)) {
            continue;
        }
        // The first and last token are the two ends. The `[*]` pseudostate
        // needs no declaration, it is the start or end marker of a state.
        for end in [head_tokens[0], head_tokens[head_tokens.len() - 1]] {
            if end != "[*]" {
                used.push(end.trim_matches('"').to_owned());
            }
        }
    }
    used.into_iter()
        .filter(|alias| !declared.contains(alias))
        .collect()
}

/// Leading identifier of a string.
fn identifier(text: &str) -> &str {
    let end = text
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// Flowchart aliases used on edge lines that no node or subgraph declares.
fn undeclared_flowchart_aliases(out: &str) -> Vec<String> {
    const ARROWS: [&str; 6] = ["<-->", "-.->", "-.-", "-->", "--o", "---"];
    let mut declared = BTreeSet::new();
    let mut used = Vec::new();
    for line in out.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("subgraph ") {
            declared.insert(identifier(rest).to_owned());
            continue;
        }
        if let Some(arrow) = ARROWS.iter().find(|arrow| line.contains(*arrow)) {
            let (left, right) = line.split_once(arrow).expect("arrow is present");
            used.push(identifier(left.trim()).to_owned());
            let right = right.trim_start();
            let right = match right.strip_prefix('|') {
                Some(after) => after.split_once('|').map(|(_, rest)| rest).unwrap_or(""),
                None => right,
            };
            used.push(identifier(right.trim()).to_owned());
            continue;
        }
        let id = identifier(line);
        let after = &line[id.len()..];
        if !id.is_empty() && after.starts_with(['[', '(', '{', '>']) {
            declared.insert(id.to_owned());
        }
    }
    used.into_iter()
        .filter(|alias| !alias.is_empty() && !declared.contains(alias))
        .collect()
}

/// Mermaid form of a label, first line only, as the exporter escapes it.
fn mermaid_escaped(raw: &str) -> String {
    raw.lines()
        .next()
        .unwrap_or("")
        .trim()
        .replace(';', "#59;")
        .replace('<', "#lt;")
        .replace('>', "#gt;")
        .replace('"', "'")
}

/// PlantUML form of a label, first line only, as the exporter escapes it.
fn plantuml_escaped(raw: &str) -> String {
    raw.lines()
        .next()
        .unwrap_or("")
        .trim()
        .replace('&', "&#38;")
        .replace('~', "&#126;")
        .replace('#', "&#35;")
        .replace('[', "&#91;")
        .replace('<', "&#60;")
        .replace('>', "&#62;")
        .replace('"', "'")
}

/// PlantUML form of a text with math markup: scripts become tags.
fn plantuml_math(raw: &str, escape: fn(&str) -> String) -> String {
    rich::runs(raw)
        .iter()
        .map(|run| {
            let text = escape(&run.text);
            match run.script {
                Script::Normal => text,
                Script::Sub => format!("<sub>{text}</sub>"),
                Script::Super => format!("<sup>{text}</sup>"),
            }
        })
        .collect()
}

/// PlantUML form of a member line. The visibility sign and the modifiers in
/// front of it stay raw, so PlantUML reads them. The rest is escaped.
fn plantuml_member(raw: &str) -> String {
    let text = raw.trim();
    let mut pos = 0;
    let mut sign_seen = false;
    loop {
        while pos < text.len() && text.as_bytes()[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if text[pos..].starts_with('{') {
            if let Some(close) = text[pos..].find('}') {
                pos += close + 1;
                continue;
            }
        }
        match text[pos..].chars().next() {
            Some(sign) if !sign_seen && "+-#~".contains(sign) => {
                sign_seen = true;
                pos += sign.len_utf8();
            }
            _ => break,
        }
    }
    let prefix = text[..pos].trim_end();
    let body = plantuml_escaped(text[pos..].trim_start());
    if body.is_empty() {
        String::new()
    } else {
        format!("{prefix} {body}").trim_start().to_owned()
    }
}

/// Text that must be written in full: each message label, each guard in
/// brackets, and each fragment guard without its brackets.
fn written_texts(diagram: &Diagram) -> Vec<String> {
    let mut texts = Vec::new();
    for relationship in &diagram.relationships {
        if let Some(label) = relationship.label.as_deref().map(str::trim) {
            if !label.is_empty() {
                texts.push(label.to_owned());
            }
        }
        if let Some(guard) = relationship.props.get("guard").map(|g| g.trim()) {
            if !guard.is_empty() {
                texts.push(if guard.starts_with('[') {
                    guard.to_owned()
                } else {
                    format!("[{guard}]")
                });
            }
        }
    }
    for element in &diagram.elements {
        if element.kind.as_str() == "fragment" {
            let name = element.name.trim();
            let name = name
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap_or(name);
            if !name.is_empty() {
                texts.push(name.to_owned());
            }
        }
    }
    texts
}

#[test]
fn every_sample_writes_its_elements_and_declares_its_aliases() {
    let exporter = CompositeExporter::new();
    for diagram in flexuml_samples::all_samples() {
        let kind = diagram.kind.id();
        let mermaid = exporter.export_mermaid(&diagram);
        let plantuml = exporter.export_plantuml(&diagram);

        for element in named_elements(&diagram) {
            let name = element.name.trim();
            // Mermaid writes math markup in its plain form.
            assert!(
                mermaid.contains(&mermaid_label(&rich::plain(name))),
                "{kind}: `{name}` is missing from the Mermaid output\n{mermaid}"
            );
            assert!(
                plantuml.contains(&plantuml_math(name, plantuml_label)),
                "{kind}: `{name}` is missing from the PlantUML output\n{plantuml}"
            );
        }
        for text in diagram.elements.iter().filter_map(shown_text) {
            let first_line = text.lines().next().unwrap_or("").trim();
            assert!(
                mermaid.contains(&mermaid_label(first_line)),
                "{kind}: note `{first_line}` is missing from the Mermaid output\n{mermaid}"
            );
            assert!(
                plantuml.contains(&plantuml_label(first_line)),
                "{kind}: note `{first_line}` is missing from the PlantUML output\n{plantuml}"
            );
        }

        if diagram.kind.id().starts_with("c4_") {
            let undeclared = undeclared_c4_aliases(&mermaid);
            assert!(undeclared.is_empty(), "{kind}: {undeclared:?}\n{mermaid}");
        }
        // Only class and object diagrams draw attributes and methods as members.
        // Elsewhere `attributes` hold other text, such as guards or technology.
        let members_shown = matches!(diagram.kind, DiagramKind::Class | DiagramKind::Object);
        for element in diagram.elements.iter().filter(|_| members_shown) {
            for member in element.attributes.iter().chain(element.methods.iter()) {
                let member = plantuml_member(member);
                if member.is_empty() {
                    continue;
                }
                assert!(
                    plantuml.contains(&member),
                    "{kind}: member `{member}` is not in the PlantUML output\n{plantuml}"
                );
            }
        }
        for text in written_texts(&diagram) {
            let in_mermaid = mermaid.contains(&mermaid_escaped(&rich::plain(&text)));
            let in_plantuml = plantuml.contains(&plantuml_math(&text, plantuml_escaped));
            assert!(
                in_mermaid,
                "{kind}: `{text}` is not in full in the Mermaid output\n{mermaid}"
            );
            assert!(
                in_plantuml,
                "{kind}: `{text}` is not in full in the PlantUML output\n{plantuml}"
            );
        }
        let undeclared = undeclared_plantuml_aliases(&plantuml);
        assert!(undeclared.is_empty(), "{kind}: {undeclared:?}\n{plantuml}");
        if mermaid.starts_with("flowchart") {
            let undeclared = undeclared_flowchart_aliases(&mermaid);
            assert!(undeclared.is_empty(), "{kind}: {undeclared:?}\n{mermaid}");
        }
    }
}
