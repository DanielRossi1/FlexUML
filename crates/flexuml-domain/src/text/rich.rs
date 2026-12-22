//! Math markup of drawn texts: `_{...}` subscripts, `^{...}` superscripts and
//! Greek letters and symbols by their LaTeX name.
//!
//! [`encode`] turns every character of a script into a private code point, so
//! wrapping, truncation and measuring keep working one character at a time.
//! Those code points are never written to a file: the exporters split the text
//! with [`runs`] or flatten it with [`plain`]. `ui/js/metrics.js` mirrors this
//! module.

use std::borrow::Cow;

/// Size of a script, as a part of the font size.
pub const SCRIPT_SCALE: f64 = 0.7;
/// Baseline shift of a subscript in em of the font size.
pub const SUB_SHIFT: f64 = 0.22;
/// Baseline shift of a superscript in em of the font size (upwards).
pub const SUPER_SHIFT: f64 = -0.36;

/// A subscript character `c` is stored as `SUB_BASE + c`.
pub const SUB_BASE: u32 = 0xF0000;
/// A superscript character `c` is stored as `SUPER_BASE + c`.
pub const SUPER_BASE: u32 = 0x100000;
/// Characters from here on stay as they are inside a script.
const LIMIT: u32 = 0xFFFE;

/// Where a run of text sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Normal,
    Sub,
    Super,
}

/// Characters drawn at the same height.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub script: Script,
}

/// Commands that stand for one symbol.
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "ϑ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("omicron", "ο"),
    ("pi", "π"),
    ("varpi", "ϖ"),
    ("rho", "ρ"),
    ("varrho", "ϱ"),
    ("sigma", "σ"),
    ("varsigma", "ς"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Upsilon", "Υ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("times", "×"),
    ("cdot", "·"),
    ("pm", "±"),
    ("leq", "≤"),
    ("geq", "≥"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("in", "∈"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("infty", "∞"),
    ("nabla", "∇"),
    ("partial", "∂"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("odot", "⊙"),
    ("oplus", "⊕"),
    ("otimes", "⊗"),
    ("ell", "ℓ"),
    ("sqrt", "√"),
];

/// True when the text may hold markup.
fn has_markup(text: &str) -> bool {
    let mut previous = 0;
    text.bytes().any(|byte| {
        let found = byte == b'\\' || (byte == b'{' && matches!(previous, b'_' | b'^'));
        previous = byte;
        found
    })
}

/// A command counts only at the start or after one of these.
fn opens_command(previous: Option<char>) -> bool {
    previous.is_none_or(|c| c.is_whitespace() || c.is_ascii_digit() || "([{,=+-*/|^_".contains(c))
}

/// The symbol of the command at the start of `rest` (just after the
/// backslash) and the bytes it takes.
fn command(rest: &str) -> Option<(&'static str, usize)> {
    for (source, symbol) in [("mathbb{R}", "ℝ"), ("mathcal{L}", "ℒ")] {
        if rest.starts_with(source) {
            return Some((symbol, source.len()));
        }
    }
    let end = rest
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(rest.len());
    SYMBOLS
        .iter()
        .find(|(name, _)| *name == &rest[..end])
        .map(|(_, symbol)| (*symbol, end))
}

fn replace_commands(text: &str) -> Cow<'_, str> {
    if !text.contains('\\') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut previous = None;
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        if ch == '\\' && opens_command(previous) {
            if let Some((symbol, taken)) = command(rest) {
                previous = rest[..taken].chars().last();
                out.push_str(symbol);
                rest = &rest[taken..];
                continue;
            }
        }
        out.push(ch);
        previous = Some(ch);
    }
    Cow::Owned(out)
}

fn lift(ch: char, base: u32) -> char {
    let code = u32::from(ch);
    if code >= LIMIT {
        return ch;
    }
    char::from_u32(base + code).unwrap_or(ch)
}

/// The text of a script whose opening brace was just read, and what follows
/// its closing brace. A script inside it is written at the same height.
/// `None` when the script is empty or not closed on this line.
fn script_body(text: &str) -> Option<(String, &str)> {
    let mut body = String::new();
    // For every open brace, whether it belongs to a script.
    let mut open = vec![true];
    for (index, ch) in text.char_indices() {
        match ch {
            '\n' => return None,
            '{' => {
                let script = body.ends_with(['_', '^']);
                if script {
                    body.pop();
                } else {
                    body.push(ch);
                }
                open.push(script);
            }
            '}' => {
                if open.pop() == Some(false) {
                    body.push(ch);
                }
                if open.is_empty() {
                    return (!body.is_empty()).then(|| (body, &text[index + 1..]));
                }
            }
            _ => body.push(ch),
        }
    }
    None
}

/// Replaces the markup of `text`: commands become symbols and the characters of
/// scripts become private code points. A script inside a script keeps the
/// height of the outer one, and an unclosed brace stays as written. Encoding twice changes nothing, and a text without
/// markup is returned as it is.
pub fn encode(text: &str) -> Cow<'_, str> {
    if !has_markup(text) {
        return Cow::Borrowed(text);
    }
    let symbols = replace_commands(text);
    let mut out = String::with_capacity(symbols.len());
    let mut rest: &str = &symbols;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        let base = match ch {
            '_' => SUB_BASE,
            '^' => SUPER_BASE,
            _ => {
                out.push(ch);
                continue;
            }
        };
        match rest.strip_prefix('{').and_then(script_body) {
            Some((script, after)) => {
                out.extend(script.chars().map(|c| lift(c, base)));
                rest = after;
            }
            None => out.push(ch),
        }
    }
    Cow::Owned(out)
}

/// The character and height a code point stands for.
pub fn decode_char(ch: char) -> (char, Script) {
    let code = u32::from(ch);
    let (base, script) = if (SUPER_BASE..SUPER_BASE + LIMIT).contains(&code) {
        (SUPER_BASE, Script::Super)
    } else if (SUB_BASE..SUB_BASE + LIMIT).contains(&code) {
        (SUB_BASE, Script::Sub)
    } else {
        return (ch, Script::Normal);
    };
    (char::from_u32(code - base).unwrap_or(ch), script)
}

/// Splits a text, raw or encoded, into runs of one height each.
pub fn runs(text: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for ch in encode(text).chars() {
        let (ch, script) = decode_char(ch);
        match runs.last_mut() {
            Some(run) if run.script == script => run.text.push(ch),
            _ => runs.push(Run {
                text: ch.to_string(),
                script,
            }),
        }
    }
    runs
}

/// The text for formats without math: symbols as Unicode and scripts written
/// as `_model` and `^(t)`, without braces.
pub fn plain(text: &str) -> String {
    runs(text)
        .into_iter()
        .map(|run| match run.script {
            Script::Normal => run.text,
            Script::Sub => format!("_{}", run.text),
            Script::Super => format!("^{}", run.text),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{text_width, wrap_lines};

    fn parts(text: &str) -> Vec<(String, Script)> {
        runs(text)
            .into_iter()
            .map(|run| (run.text, run.script))
            .collect()
    }

    #[test]
    fn scripts_and_symbols_are_split_into_runs() {
        assert_eq!(
            parts("d_{model} x^{(l)}"),
            vec![
                ("d".to_owned(), Script::Normal),
                ("model".to_owned(), Script::Sub),
                (" x".to_owned(), Script::Normal),
                ("(l)".to_owned(), Script::Super),
            ]
        );
        assert_eq!(plain("\\mathbb{R}^{H \\times W}"), "ℝ^H × W");
        assert_eq!(plain("\\mathcal{L}_{\\theta}"), "ℒ_θ");
        assert_eq!(plain("2\\pi (\\alpha)"), "2π (α)");
        assert_eq!(plain("d_{model}"), "d_model");
        assert_eq!(plain("\\mathbb{R}^{n \\times d_{k}} x"), "ℝ^n × dk x");
        assert_eq!(plain("x_{a_{b}}"), "x_ab");
        assert_eq!(plain("x_{\\{a\\}}y"), "x_\\{a\\}y");
    }

    #[test]
    fn plain_words_and_paths_are_untouched() {
        for text in [
            "user_id",
            "a^b",
            "C:\\beta",
            "src\\theta_x",
            "\\alphabet",
            "_{open",
            "x_{}",
            "\\\\server",
        ] {
            assert_eq!(encode(text), text);
        }
        assert!(matches!(encode("user_id {x}"), Cow::Borrowed(_)));
    }

    #[test]
    fn encoding_twice_changes_nothing() {
        for text in [
            "d_{model}",
            "x_{a_{b}}",
            "\\alpha\\beta",
            "x_{a}\\beta",
            "y^{\\sum}",
            "_{ spaced out }",
        ] {
            let once = encode(text).into_owned();
            assert_eq!(encode(&once), once, "{text}");
        }
    }

    #[test]
    fn scripts_are_narrower_and_never_wrap() {
        let plain_width = text_width("d", 10.0) + 0.7 * text_width("model", 10.0);
        assert!((text_width("d_{model}", 10.0) - plain_width).abs() < 1e-9);
        let lines = wrap_lines("the value x_{a very long subscript}", 130.0, 12.0, 9);
        assert!(lines
            .iter()
            .any(|line| plain(line).contains("x_a very long subscript")));
    }
}
