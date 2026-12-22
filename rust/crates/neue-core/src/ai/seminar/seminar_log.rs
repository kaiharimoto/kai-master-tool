//! `core/ai/seminar/SeminarLog.kt`: a seminar's events as they happen: a burst of the same thing one entry, and bounded,
//! what is past the bound counted.
//!
//! Parity lane: `seminars`.

use super::seminar::{AFTER, BEFORE, CARD, CARD_OPENED, CARD_SELECTED, DECK_EDIT, PAGE, SECTION, SeminarEvent};
use crate::kotlin;

/// `SeminarLog.MOST`: the most events a seminar keeps.
pub const MOST: usize = 20_000;
/// `SeminarLog.BURST_MS`: a run of edits to one card within this is one entry.
pub const BURST_MS: i64 = 5_000;
/// `SeminarLog.REPEAT_MS`: the same card opened or page shown again within this is not news.
pub const REPEAT_MS: i64 = 2_000;
/// `SeminarLog.PEAK`: the most copies a burst reached.
pub const PEAK: &str = "peak";

/// `SeminarLog`.
#[derive(Debug, Clone, Default)]
pub struct SeminarLog {
    out: Vec<SeminarEvent>,
    dropped: i32,
}

impl SeminarLog {
    /// `SeminarLog(initial)`.
    #[must_use]
    pub fn new(initial: Vec<SeminarEvent>) -> Self {
        Self { out: initial, dropped: 0 }
    }

    /// `dropped`: events left out once the log was full.
    #[must_use]
    pub fn dropped(&self) -> i32 {
        self.dropped
    }

    /// `events`.
    #[must_use]
    pub fn events(&self) -> &[SeminarEvent] {
        &self.out
    }

    /// `add(e)`: false when the log is full and it was left out.
    pub fn add(&mut self, e: SeminarEvent) -> bool {
        // The same card opened or selected again at once, or the same page again: nothing new happened.
        if self
            .out
            .last()
            .is_some_and(|last| last.kind == e.kind && e.at.wrapping_sub(last.at) <= REPEAT_MS && repeats(last, &e))
        {
            return true;
        }
        if self.out.len() >= MOST {
            self.dropped += 1;
            return false;
        }
        self.out.push(e);
        true
    }

    /// `deckEdit(at, card, name, section, before, after)`: one card's copies in a section, a burst of the same said whole,
    /// from its first count to its last; one tried and taken straight back kept as a trace.
    pub fn deck_edit(&mut self, at: i64, card: i32, name: &str, section: &str, before: i32, after: i32) -> bool {
        let id = card.to_string();
        let same = |last: &SeminarEvent| {
            last.kind == DECK_EDIT
                && at.wrapping_sub(last.at) <= BURST_MS
                && last.reference(CARD) == Some(&id)
                && last.reference(SECTION) == Some(section)
                && last.reference(BEFORE) != last.reference(AFTER)
        };
        if let Some(last) = self.out.last_mut().filter(|last| same(last)) {
            let count = |key: &str| last.reference(key).and_then(kotlin::to_int_or_null);
            let first = count(BEFORE).unwrap_or(before);
            let peak = count(PEAK).unwrap_or(first.max(before)).max(before).max(after);
            last.words = if first == after {
                tried_words(name, section, first, peak.max(first), after)
            } else {
                edit_words(name, section, first, after)
            };
            for (key, value) in [(AFTER, after), (PEAK, peak)] {
                match last.refs.0.iter_mut().find(|(k, _)| k == key) {
                    Some((_, v)) => *v = value.to_string(),
                    None => last.refs.0.push((key.to_string(), value.to_string())),
                }
            }
            return true;
        }
        self.add(SeminarEvent::new(
            at,
            DECK_EDIT,
            &edit_words(name, section, before, after),
            &[(CARD, &id), (SECTION, section), (BEFORE, &before.to_string()), (AFTER, &after.to_string())],
        ))
    }
}

fn repeats(a: &SeminarEvent, b: &SeminarEvent) -> bool {
    match a.kind.as_str() {
        CARD_OPENED | CARD_SELECTED => a.reference(CARD) == b.reference(CARD),
        PAGE => a.words == b.words,
        _ => false,
    }
}

/// `SeminarLog.triedWords(name, section, first, peak, after)`.
#[must_use]
pub fn tried_words(name: &str, section: &str, first: i32, peak: i32, after: i32) -> String {
    let tried = peak.wrapping_sub(first).max(1);
    let what = if tried > 1 { format!("{tried} {name}") } else { name.to_string() };
    format!("{what} tried in {section}, taken back (now {after})")
}

/// `SeminarLog.editWords(name, section, before, after)`.
#[must_use]
pub fn edit_words(name: &str, section: &str, before: i32, after: i32) -> String {
    let d = after.wrapping_sub(before);
    let (sign, way) = if d >= 0 { ("+", "to") } else { ("−", "from") };
    format!("{sign}{} {name} {way} {section} (now {after})", d.wrapping_abs())
}
