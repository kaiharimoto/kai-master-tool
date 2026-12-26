//! `core/ai/usage/Dollars.kt`: a sum of money as a person types it (B1195). One reader for every field that takes one: a field
//! that let go of the comma of `2,50` made it 250 dollars. What can be read two ways is refused in words, never guessed, and a
//! field keeps what it is given ([`kept`]), so that what is read is what is seen.
//!
//! Parity lane: `typed-dollars`.

use crate::kotlin;

/// `Dollars.Read`: what typing comes to, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    /// `Sum`, in cents.
    Sum(i64),
    /// `Nothing` is typed.
    Nothing,
    /// No plain sum: [`UNCLEAR`] says so.
    Unclear,
}

/// `Dollars.ROOM`: the characters a field for a sum holds.
pub const ROOM: usize = 16;
/// `Dollars.MOST`: the most a sum kept in cents may be.
pub const MOST: i64 = 999_999_999;
/// `Dollars.TOO_MUCH`: why a sum past it is not kept.
pub const TOO_MUCH: &str = "At most $9,999,999.99.";
/// `Dollars.UNCLEAR`.
pub const UNCLEAR: &str = "That is not a plain sum. Write it like 2.50 or 1,250.";

/// `Dollars.kept(typed)`: what a field keeps of what is typed in it: all of it, as far as it has room.
#[must_use]
pub fn kept(typed: &str) -> &str {
    let mut room = ROOM;
    let end = typed.char_indices().find(|(_, c)| {
        let full = c.len_utf16() > room;
        room = room.saturating_sub(c.len_utf16());
        full
    });
    end.map_or(typed, |(at, _)| &typed[..at])
}

/// `Dollars.read(typed)`: a point, or a comma, with one or two figures after it at the end is the decimal mark. A comma, a space
/// or an apostrophe parts thousands, three figures each, and so do points where there are two of them or a comma ends the sum
/// (`1.250,50`).
#[must_use]
pub fn read(typed: &str) -> Read {
    let text = kotlin::trim(typed);
    if text.is_empty() {
        return Read::Nothing;
    }
    let text = kotlin::trim(text.strip_prefix('$').unwrap_or(text));
    let mut runs = vec![String::new()];
    let mut marks = Vec::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            runs.last_mut().expect("one at least").push(c);
        } else if let Some(mark) = mark(c) {
            marks.push(mark);
            runs.push(String::new());
        } else {
            return Read::Unclear;
        }
    }
    let last = runs.last().cloned().unwrap_or_default();
    let end = marks.last().copied().filter(|mark| matches!(mark, '.' | ','));
    let decimal = end.is_some_and(|mark| last.len() <= 2 && !marks[..marks.len() - 1].contains(&mark));
    // One point and three figures: a thousand to some, and to others a sum no money has.
    if end == Some('.') && !decimal && marks.len() == 1 {
        return Read::Unclear;
    }
    if decimal {
        runs.pop();
        marks.pop();
    }
    if marks.windows(2).any(|two| two[0] != two[1]) {
        return Read::Unclear;
    }
    let first = &runs[0];
    let thousands = (1..=3).contains(&first.len()) && !first.starts_with('0') && runs[1..].iter().all(|r| r.len() == 3);
    if !marks.is_empty() && !thousands || runs.len() == 1 && first.is_empty() && last.is_empty() {
        return Read::Unclear;
    }
    let cents = if decimal { format!("{last:0<2}") } else { "00".to_string() };
    let whole = runs.concat();
    let whole = whole.trim_start_matches('0');
    // Twelve figures are past every limit, and are as many as are told apart.
    Read::Sum(if whole.len() > 12 { i64::MAX } else { format!("{whole}{cents}").parse().expect("figures") })
}

fn mark(c: char) -> Option<char> {
    match c {
        '.' | ',' => Some(c),
        ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}' => Some(' '),
        '\'' | '\u{2019}' => Some('\''),
        _ => None,
    }
}

/// `Dollars.typed(cents)`: as a field says them, in a way [`read`] takes back: `2.50`.
#[must_use]
pub fn typed(cents: i64) -> String {
    format!("{}.{:0>2}", cents / 100, (cents % 100).to_string())
}

/// `Dollars.typed(dollars)`: a sum worked out elsewhere, as a field says it; nothing where it is no number.
#[must_use]
#[allow(clippy::as_conversions)] // Held to `MOST` first, which a double holds to the cent.
pub fn typed_sum(dollars: f64) -> String {
    if dollars.is_nan() {
        return String::new();
    }
    typed((dollars * 100.0).round_ties_even().clamp(0.0, MOST as f64) as i64)
}

/// Cents as dollars, as Kotlin divides them.
#[must_use]
#[allow(clippy::as_conversions)] // Kotlin's own `/ 100.0`.
pub(crate) fn dollars(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// `Dollars.understood(typed)`: what was understood, to be seen before anything is spent: `$1,250.50`; none where nothing was.
#[must_use]
pub fn understood(typed: &str) -> Option<String> {
    let Read::Sum(cents) = read(typed) else { return None };
    if cents > MOST {
        return None;
    }
    let whole = (cents / 100).to_string();
    let mut out = String::from("$");
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    Some(format!("{out}.{:0>2}", (cents % 100).to_string()))
}

/// `Dollars.refusal(typed)`: why it is no sum to keep; none where it is one, or nothing is typed.
#[must_use]
pub fn refusal(typed: &str) -> Option<&'static str> {
    match read(typed) {
        Read::Unclear => Some(UNCLEAR),
        Read::Sum(cents) if cents > MOST => Some(TOO_MUCH),
        Read::Sum(_) | Read::Nothing => None,
    }
}
