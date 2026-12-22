//! `core/ai/seminar/SeminarTimeline.kt`: a seminar as text: what was said and what was done, merged in time order, one
//! line each, read a part at a time.
//!
//! Parity lane: `seminars`.

use super::seminar::{
    CARD_OPENED, CARD_SELECTED, DECK_EDIT, DECK_OPENED, DUEL_MOVE, DUEL_NEW, DUEL_NOTE, GROUPS, MARK, OPENING_HAND,
    PAGE, PAUSE, REPLAY, RESUME, Seminar, SeminarEvent,
};
use crate::ai::take;
use crate::kotlin;

/// `SeminarTimeline.Line`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// When.
    pub at: i64,
    /// The words.
    pub text: String,
}

/// `SeminarTimeline.Chunk`: a part of the timeline for one read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Its first line's moment.
    pub from: i64,
    /// The next part's.
    pub to: i64,
    /// Its text.
    pub text: String,
}

/// `SeminarTimeline.lines(s, from, to)`: every line from `from` to before `to`, speech before an action at the same
/// moment. Every line is one line: a note or a name holding a newline can never start a line of its own.
#[must_use]
pub fn lines(s: &Seminar, from: i64, to: i64) -> Vec<Line> {
    let within = |at: i64| from <= at && at < to;
    let said = s.speech.iter().filter(|x| !kotlin::is_blank(&x.text) && within(x.from));
    let done = s.events.iter().filter(|e| within(e.at));
    let mut out: Vec<Line> = said
        .map(|x| Line { at: x.from, text: format!("{} You: \"{}\"", span(x.from, x.to), flat(&x.text)) })
        .chain(done.map(|e| Line { at: e.at, text: format!("{} {} · {}", clock(e.at), area(e), flat(&e.words)) }))
        .collect();
    out.sort_by_key(|l| l.at);
    out
}

/// `SeminarTimeline.render(s, from, to)`.
#[must_use]
pub fn render(s: &Seminar, from: i64, to: i64) -> String {
    lines(s, from, to).iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// `SeminarTimeline.CHUNK`: how long a part Ai reads at once.
pub const CHUNK: usize = 12_000;

/// `SeminarTimeline.chunks(s, most)`: the whole in parts of at most `most` units, each whole lines; a longer line is a
/// part of its own, cut there and said so.
#[must_use]
pub fn chunks(s: &Seminar, most: usize) -> Vec<Chunk> {
    let all = lines(s, 0, i64::MAX);
    let mut out = Vec::new();
    let mut start = 0;
    while start < all.len() {
        let mut end = start;
        let mut size = 0;
        while end < all.len() && (end == start || size + kotlin::length(&all[end].text) < most) {
            size += kotlin::length(&all[end].text) + 1;
            end += 1;
        }
        let part = &all[start..end];
        let whole = part.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let text = if kotlin::length(&whole) > most {
            format!("{} … (cut)", take(&whole, most.saturating_sub(12)))
        } else {
            whole
        };
        let to = all.get(end).map_or(part[part.len() - 1].at.wrapping_add(1), |l| l.at);
        out.push(Chunk { from: part[0].at, to, text });
        start = end;
    }
    out
}

/// `SeminarTimeline.clock(ms)`: `[mm:ss]`, or `[h:mm:ss]` past an hour.
#[must_use]
pub fn clock(ms: i64) -> String {
    format!("[{}]", moment(ms))
}

/// `SeminarTimeline.flat(text)`: on one line: every run of line breaks and tabs a space, trimmed.
#[must_use]
pub fn flat(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in text.chars() {
        if matches!(c, '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}') {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    kotlin::trim(&out).to_string()
}

/// `SeminarTimeline.span(from, to)`: a line of speech from its start to its end.
#[must_use]
pub fn span(from: i64, to: i64) -> String {
    let (a, b) = (moment(from), moment(from.max(to)));
    if a == b { format!("[{a}]") } else { format!("[{a}–{b}]") }
}

/// `SeminarTimeline.moment(ms)`: `mm:ss`, or `h:mm:ss`.
#[must_use]
pub fn moment(ms: i64) -> String {
    let total = ms.max(0) / 1000;
    let (h, m, sec) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m:02}:{sec:02}") }
}

/// `SeminarTimeline.area(e)`: where an event happened, in a word; one of a kind this build does not know is a note.
#[must_use]
pub fn area(e: &SeminarEvent) -> &'static str {
    match e.kind.as_str() {
        DECK_EDIT | DECK_OPENED | GROUPS | CARD_OPENED | CARD_SELECTED => "Builder",
        DUEL_NEW | OPENING_HAND | DUEL_MOVE | DUEL_NOTE | REPLAY => "Duel",
        MARK => "Mark",
        PAGE => "Page",
        PAUSE | RESUME => "Recording",
        _ => "Note",
    }
}
