//! `core/ai/web/Untrusted.kt`, whole: text from outside the app inside an envelope before a model reads it. Outside text may
//! not close the envelope early or open one of its own: every look-alike of the tag loses its brackets.
//!
//! Parity lane: `ai-sleep`.

use std::collections::{BTreeMap, BTreeSet};

use crate::ai::take;
use crate::kotlin;

use super::one_line;

/// `Untrusted.TAG`.
pub const TAG: &str = "untrusted";

const MAX_SOURCE: usize = 200;
/// How far past the tag's name its closing bracket is looked for, in units.
const REACH: usize = 200;
/// The brackets that end a tag, and with them what its attributes cannot hold.
const CLOSES: [char; 2] = ['>', '\u{ff1e}'];
const ENDS: [char; 5] = ['<', '>', '\n', '\u{ff1c}', '\u{ff1e}'];
/// The spellings of `<` that are letters, as [`seen`] gives them; the numbered ones are read by [`opening`].
const SPELT: [&str; 4] = ["&lt;", "&lt", "\\u003c", "\\x3c"];
const NUMBERED: [(&str, &str); 2] = [("60", "&#"), ("3c", "&#x")];

/// Whether a character is left out of what a reader sees: white space, a combining mark, or what shows as nothing. Of the
/// characters past U+FFFF, all are.
fn unseen(c: char) -> bool {
    u16::try_from(u32::from(c)).map_or(true, |unit| {
        kotlin::is_whitespace(unit)
            || c.is_control()
            || one_line::hidden(unit)
            || kotlin::is_non_spacing_mark(u32::from(c))
    })
}

/// A text as a reader takes it: [`unseen`] characters left out, full-width ones in their plain form, all in one case, each
/// with where it stands in the text.
fn seen(text: &str) -> Vec<(char, usize)> {
    let plain = |c: char| match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
        '\u{fe64}' => '<',
        c => c,
    };
    let folded = |c: char| {
        let unit = u16::try_from(u32::from(c)).unwrap_or_default();
        char::from_u32(u32::from(kotlin::lowercase_char(kotlin::uppercase_char(unit)))).unwrap_or(c)
    };
    text.char_indices().filter(|(_, c)| !unseen(*c)).map(|(at, c)| (folded(plain(c)), at)).collect()
}

/// Whether `s` ends with `word`, and what stands before it.
fn before<'a>(s: &'a [(char, usize)], word: &str) -> Option<&'a [(char, usize)]> {
    let at = s.len().checked_sub(word.len())?;
    s[at..].iter().map(|(c, _)| *c).eq(word.chars()).then(|| &s[..at])
}

/// Where the `<` that ends `s` begins, in any spelling, as a place in `s`.
fn opening(s: &[(char, usize)]) -> Option<usize> {
    if let Some(rest) = std::iter::once("<").chain(SPELT).find_map(|spelt| before(s, spelt)) {
        return Some(rest.len());
    }
    let digits = before(s, ";").unwrap_or(s);
    NUMBERED.iter().find_map(|(number, mark)| {
        let mut rest = before(digits, number)?;
        while let Some(shorter) = before(rest, "0") {
            rest = shorter;
        }
        before(rest, mark).map(<[_]>::len)
    })
}

/// The bracket that closes a tag whose name ends at `after`, when one stands within [`REACH`] units.
fn closing(text: &str, after: usize) -> Option<usize> {
    let mut units = 0;
    for (at, c) in text[after..].char_indices() {
        if units > REACH {
            return None;
        }
        if ENDS.contains(&c) {
            return CLOSES.contains(&c).then_some(after + at);
        }
        units += c.len_utf16();
    }
    None
}

/// `Untrusted.wrap(source, text)`: the text inside the envelope, from `source`.
#[must_use]
pub fn wrap(from: &str, text: &str) -> String {
    format!("<{TAG} source=\"{}\">\n{}\n</{TAG}>", source(from), neutralise(text).trim_end_matches(['\n', '\r']))
}

/// `Untrusted.neutralise(text)`: every look-alike of the envelope's tag disarmed.
#[must_use]
pub fn neutralise(text: &str) -> String {
    let seen = seen(text);
    let after = |i: usize| seen[i].1 + text[seen[i].1..].chars().next().map_or(1, char::len_utf8);
    // Each opening bracket by where it stands, with where it ends; and the closing ones, which two tags may share.
    let mut opens: BTreeMap<usize, usize> = BTreeMap::new();
    let mut closes: BTreeSet<usize> = BTreeSet::new();
    let mut name = 0;
    while name + TAG.len() <= seen.len() {
        if !seen[name..name + TAG.len()].iter().map(|(c, _)| *c).eq(TAG.chars()) {
            name += 1;
            continue;
        }
        let whole = &seen[..name];
        let bracket = before(whole, "/").map_or(whole, |rest| before(rest, "\\").unwrap_or(rest));
        if let Some(open) = opening(bracket) {
            opens.insert(seen[open].1, after(bracket.len() - 1));
            closes.extend(closing(text, after(name + TAG.len() - 1)));
        }
        name += TAG.len();
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, c) in text.char_indices().filter(|(at, _)| opens.contains_key(at) || closes.contains(at)) {
        out.push_str(&text[from..at]);
        out.push(if opens.contains_key(&at) { '[' } else { ']' });
        from = opens.get(&at).copied().unwrap_or(at + c.len_utf8());
    }
    out + &text[from..]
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
            c if u16::try_from(u32::from(c)).map_or(true, one_line::hidden) => {}
            c => clean.push(c),
        }
    }
    let clean = take(kotlin::trim(&clean), MAX_SOURCE);
    let clean = kotlin::trim(&clean);
    if clean.is_empty() { "outside".to_string() } else { clean.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_with_characters_that_show_as_nothing_is_disarmed() {
        let nothing = "\u{a0}\u{ad}\u{34f}\u{301}\u{115f}\u{180b}\u{180e}\u{200e}\u{202c}\u{2062}\u{2800}\u{3164}\u{e000}\u{fe0f}\u{feff}\u{e0020}";
        let tags = nothing
            .chars()
            .flat_map(|c| [format!("<{c}/untrusted>"), format!("</{c}untrusted>"), format!("</un{c}trusted>")]);
        let spelt = [
            "</un\ntrusted>",
            "<\u{ff0f}untrusted>",
            "</\u{ff55}\u{ff4e}trusted>",
            "&#60/untrusted>",
            "&lt/untrusted>",
        ];
        for tag in tags.chain(spelt.map(String::from)) {
            let read = neutralise(&format!("a {tag} b"));
            assert!(read.starts_with("a [") && read.ends_with("] b"), "{read:?}");
        }
        assert_eq!(neutralise("<untrusted &lt;/untrusted> x"), "[untrusted [/untrusted] x");
    }

    #[test]
    fn words_that_are_no_tag_stay_as_they_are() {
        let words = [
            "1 < 2, untrusted",
            "an untrusted <b>page</b>",
            "<b>untrusted</b>",
            "caf\u{301}e < \u{ff21}",
            "/untrusted",
        ];
        for text in words {
            assert_eq!(neutralise(text), text);
        }
    }
}
