//! `core/duel/text`: a duel's language (R7.3a): what a person types or says at the table, and what the table says back.
//!
//! The words: the verb letters ([`letters`]), the piles' words ([`pile_words`]), table notation ([`notation`]) and the
//! position glyphs ([`position_glyphs`]). The line: a command read ([`command`], [`reader`], [`lookup`]), its dry run
//! ([`preview`]), a question answered ([`answer`]), what completes it ([`complete`]), how a name sounds ([`phonetic`]),
//! the box it is typed in ([`spotlight`]), the list of what may be typed ([`command_help`]) and every mouse gesture's
//! typed form ([`coverage`]). The log in words ([`words`]). A Shortcut's line and its answers ([`shortcut_line`]) and its
//! window ([`shortcut_window`]).
//!
//! **Nothing hidden is ever named**: every name passes [`super::view::DuelSight`] first.

pub mod answer;
pub mod command;
pub mod command_help;
pub mod complete;
pub mod coverage;
pub mod hand_words;
pub mod letters;
pub mod lookup;
pub mod name_score;
pub mod notation;
pub mod phonetic;
pub mod pile_words;
pub mod position_glyphs;
pub mod preview;
pub mod reader;
pub mod shortcut_line;
pub mod shortcut_window;
pub mod spotlight;
pub mod words;

use crate::duel::verbs::DuelCatalog;
use crate::kotlin;

/// Whose eyes a line is read and answered through: the seat, what it knows of a card, and the duel's secret, which
/// orders the other hand as it is drawn.
#[derive(Clone, Copy)]
#[allow(missing_docs)]
pub struct Eyes<'a> {
    pub seat: i32,
    pub catalog: &'a dyn DuelCatalog,
    pub secret: i64,
}

/// `substringBefore(delimiter)`: the whole text where it is not found.
pub(crate) fn before<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.split_once(delimiter).map_or(text, |(head, _)| head)
}

/// `substringAfter(delimiter)`: the whole text where it is not found.
pub(crate) fn after<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.split_once(delimiter).map_or(text, |(_, tail)| tail)
}

/// `removePrefix(prefix)`.
pub(crate) fn without<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.strip_prefix(prefix).unwrap_or(text)
}

/// `removeSuffix(suffix)`.
pub(crate) fn unended<'a>(text: &'a str, suffix: &str) -> &'a str {
    text.strip_suffix(suffix).unwrap_or(text)
}

/// `replaceFirstChar { it.uppercase() }`: a first character of two UTF-16 units stays as it is.
pub(crate) fn capital(text: &str) -> String {
    first(text, kotlin::uppercase)
}

/// `replaceFirstChar { it.lowercase() }`.
pub(crate) fn uncapital(text: &str) -> String {
    first(text, kotlin::lowercase)
}

fn first(text: &str, change: fn(&str) -> String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if c.len_utf16() == 1 => change(c.encode_utf8(&mut [0; 4])) + chars.as_str(),
        _ => text.to_string(),
    }
}

/// Whether Kotlin's `Char.isLetterOrDigit` holds for `c`; neither half of a pair is one. A name is nearly all ASCII, whose
/// letters and digits need no table.
pub(crate) fn letter_or_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    u16::try_from(u32::from(c)).is_ok_and(kotlin::is_letter_or_digit)
}

/// The words between single spaces, the empty ones left out: `split(' ').filter { it.isNotEmpty() }`.
pub(crate) fn spaced(text: &str) -> Vec<String> {
    text.split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// `distinct()`: the first of each, in order.
pub(crate) fn distinct<T: PartialEq>(list: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in list {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// `joinToString(separator) { … }`.
pub(crate) fn joined<T>(list: &[T], separator: &str, say: impl Fn(&T) -> String) -> String {
    list.iter().map(say).collect::<Vec<_>>().join(separator)
}

/// The text as Kotlin counts it: UTF-16 units.
pub(crate) fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `substring(from, to)`: a pair cut in half reads as the replacement character, where Kotlin keeps the half.
pub(crate) fn unit_slice(text: &[u16], from: usize, to: usize) -> String {
    String::from_utf16_lossy(&text[from..to])
}
