//! `core/ai/web/Untrusted.kt`, whole: text from outside the app inside an envelope before a model reads it. Outside text may
//! not close the envelope early or open one of its own: every look-alike of the tag loses its brackets.
//!
//! Parity lane: `ai-sleep`.

use std::sync::LazyLock;

use crate::ai::take;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `Untrusted.TAG`.
pub const TAG: &str = "untrusted";

/// Characters that show as nothing, which outside text could slip inside the tag's name.
const INVISIBLE: &str = "\u{ad}\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}";
const MAX_SOURCE: usize = 200;

/// An opening or closing look-alike: every spelling of the bracket a model could read as one, the name with invisibles
/// allowed between its letters, its attributes, and its closing bracket if it has one.
static LOOK_ALIKE: LazyLock<Regex> = LazyLock::new(|| {
    let gap = format!("[\\s{INVISIBLE}]*");
    let open = "(?:<|\u{ff1c}|\u{fe64}|&lt;|&#0*60;|&#x0*3c;|\\\\u003c|\\\\x3c)";
    let name = TAG.chars().map(String::from).collect::<Vec<_>>().join(&format!("[{INVISIBLE}]*"));
    Regex::new(&format!("{open}({gap}(?:/|\\\\/)?{gap}{name})([^<>\\n\u{ff1c}\u{ff1e}]{{0,200}})([>\u{ff1e}])?"), true)
});

/// `Untrusted.wrap(source, text)`: the text inside the envelope, from `source`.
#[must_use]
pub fn wrap(from: &str, text: &str) -> String {
    format!("<{TAG} source=\"{}\">\n{}\n</{TAG}>", source(from), neutralise(text).trim_end_matches(['\n', '\r']))
}

/// `Untrusted.neutralise(text)`: every look-alike of the envelope's tag disarmed.
#[must_use]
pub fn neutralise(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for m in LOOK_ALIKE.find_all(text) {
        let whole = m.value();
        // The matches come in order and never overlap, so the next stands at or after the last one's end.
        let Some(start) = text[at..].find(whole).map(|i| i + at) else { continue };
        out.push_str(&text[at..start]);
        let group = |i: usize| m.group(i);
        out.push('[');
        out.push_str(group(1));
        out.push_str(group(2));
        if !group(3).is_empty() {
            out.push(']');
        }
        at = start + whole.len();
    }
    out.push_str(&text[at..]);
    out
}

/// `Untrusted.source(raw)`: fit for the attribute: one line, no quotes, no brackets, at most 200 characters.
#[must_use]
pub fn source(raw: &str) -> String {
    let mut clean = String::new();
    for c in raw.chars() {
        match c {
            '"' | '\'' | '`' | '<' | '>' | '&' | '\\' | '\u{ff1c}' | '\u{ff1e}' | '\u{fe64}' | '\u{fe65}' => {}
            c if kotlin::is_whitespace_char(c) || c.is_control() => {
                if !clean.ends_with(' ') {
                    clean.push(' ');
                }
            }
            c if INVISIBLE.contains(c) => {}
            c => clean.push(c),
        }
    }
    let clean = take(kotlin::trim(&clean), MAX_SOURCE);
    let clean = kotlin::trim(&clean);
    if clean.is_empty() { "outside".to_string() } else { clean.to_string() }
}
