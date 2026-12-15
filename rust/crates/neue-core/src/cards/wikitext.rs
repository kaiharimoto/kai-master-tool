//! The patterns `LimitationParser` reads a page with, as `java.util.regex` matches them.
//!
//! Each is short and is written out by hand rather than handed to a regex engine, because the JDK's rules are the
//! answer and they are not any engine's defaults: `.` stops at five line terminators, not one; `$` without
//! `MULTILINE` also matches before a last terminator; `\b` is ASCII since JDK 19 yet looks through a non-spacing
//! mark; `\s` is ASCII; and a case-insensitive literal folds with Unicode's simple case (`ſ` is an `s`).

use crate::kotlin;

/// A line terminator, which `.` does not match.
fn ends_line(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `\s`: ASCII white space.
pub(super) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `$` without `MULTILINE` at byte `at` of `s`: the end, or before one line terminator that ends it.
fn dollar(s: &str, at: usize) -> bool {
    match &s[at..] {
        "" | "\r\n" | "\r" | "\u{85}" | "\u{2028}" | "\u{2029}" => true,
        "\n" => !s[..at].ends_with('\r'),
        _ => false,
    }
}

/// Whether `c` matches the lower-case ASCII letter `letter` under `CASE_INSENSITIVE | UNICODE_CASE`: its upper case
/// lowered is `letter`.
fn folds_to(c: char, letter: char) -> bool {
    let Ok(unit) = u16::try_from(u32::from(c)) else { return false };
    c == letter || u32::from(kotlin::lowercase_char(kotlin::uppercase_char(unit))) == u32::from(letter)
}

/// `literal` matched case-insensitively at byte `at` of `s`; the end of the match.
fn folded(s: &str, at: usize, literal: &str) -> Option<usize> {
    let mut end = at;
    let mut chars = s[at..].chars();
    for want in literal.chars() {
        let c = chars.next()?;
        if !(c == want || (want.is_ascii_lowercase() && folds_to(c, want))) {
            return None;
        }
        end += c.len_utf8();
    }
    Some(end)
}

/// `\b` at byte `at`, just after an ASCII letter: what follows is not an ASCII word character, and not a non-spacing
/// mark, which the JDK reads as part of the letter before it.
fn word_ends(s: &str, at: usize) -> bool {
    s[at..]
        .chars()
        .next()
        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || kotlin::is_non_spacing_mark(u32::from(c))))
}

/// `.*?` then `(close|$)` from byte `from`, `close` matched with `fold` or exactly; the end of the match.
fn lazily_until(s: &str, from: usize, close: &str, fold: bool) -> Option<usize> {
    let mut at = from;
    loop {
        let closed = if fold { folded(s, at, close) } else { s[at..].starts_with(close).then_some(at + close.len()) };
        if let Some(end) = closed {
            return Some(end);
        }
        if dollar(s, at) {
            return Some(at);
        }
        let c = s[at..].chars().next()?;
        if ends_line(c) {
            return None;
        }
        at += c.len_utf8();
    }
}

/// `\{\{\s*Limitation[ _]list\b`, case-insensitive: the end of its first match in `s`.
pub(super) fn template(s: &str) -> Option<usize> {
    s.char_indices().filter(|(_, c)| *c == '{').find_map(|(at, _)| {
        let rest = s[at..].strip_prefix("{{")?;
        let name = at + 2 + (rest.len() - rest.trim_start_matches(is_space).len());
        let after = folded(s, name, "limitation")?;
        let between = s[after..].chars().next().filter(|c| matches!(c, ' ' | '_'))?;
        let end = folded(s, after + between.len_utf8(), "list")?;
        word_ends(s, end).then_some(end)
    })
}

/// `<!--.*?(-->|$)` at byte `at`.
fn comment(s: &str, at: usize) -> Option<usize> {
    s[at..].starts_with("<!--").then(|| lazily_until(s, at + 4, "-->", false))?
}

/// `<ref\b[^>]*/>|<ref\b[^>]*>.*?(</ref>|$)`, case-insensitive, at byte `at`.
fn reference(s: &str, at: usize) -> Option<usize> {
    let open = folded(s, at, "<ref")?;
    if !word_ends(s, open) {
        return None;
    }
    let close = open + s[open..].find('>')?;
    if close > open && s[..close].ends_with('/') {
        return Some(close + 1);
    }
    lazily_until(s, close + 1, "</ref>", true)
}

/// `<[^>]*>` at byte `at`.
fn tag(s: &str, at: usize) -> Option<usize> {
    s[at..].starts_with('<').then(|| s[at..].find('>').map(|close| at + close + 1))?
}

/// `\{\{[^\{\}]*\}\}` at byte `at`.
fn template_call(s: &str, at: usize) -> Option<usize> {
    let inside = at + 2;
    if !s[at..].starts_with("{{") {
        return None;
    }
    let stop = inside + s[inside..].find(['{', '}'])?;
    s[stop..].starts_with("}}").then_some(stop + 2)
}

/// `\[\[([^\]|]*)(?:\|[^\]]*)?]]` at byte `at`: the end, and the end of its first group.
fn link(s: &str, at: usize) -> Option<(usize, usize)> {
    let inside = at + 2;
    if !s[at..].starts_with("[[") {
        return None;
    }
    let stop = inside + s[inside..].find([']', '|'])?;
    let close = if s[stop..].starts_with('|') { stop + 1 + s[stop + 1..].find(']')? } else { stop };
    s[close..].starts_with("]]").then_some((close + 2, stop))
}

/// Every match of `pattern` in `s`, left to right as `Matcher.find` finds them, replaced by `with` of it.
fn replace(s: &str, pattern: impl Fn(&str, usize) -> Option<usize>, with: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    let mut at = 0;
    while at < s.len() {
        if let Some(end) = pattern(s, at) {
            out.push_str(&s[copied..at]);
            out.push_str(&with(&s[at..end]));
            copied = end;
            at = end;
        } else {
            at += s[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(&s[copied..]);
    out
}

/// What the parser strips first from a value or a name: comments, references and template calls.
pub(super) fn without_notes(s: &str) -> String {
    let s = replace(s, comment, |_| String::new());
    let s = replace(&s, reference, |_| String::new());
    replace(&s, template_call, |_| String::new())
}

/// Each `[[target|shown]]` as its target.
pub(super) fn unlinked(s: &str) -> String {
    replace(
        s,
        |s, at| link(s, at).map(|(end, _)| end),
        |matched| {
            let (_, stop) = link(matched, 0).unwrap_or((0, 2));
            matched[2..stop].to_string()
        },
    )
}

/// Every tag dropped.
pub(super) fn untagged(s: &str) -> String {
    replace(s, tag, |_| String::new())
}
