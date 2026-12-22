//! `core/ai/brain/sleep/SleepSuggest.kt`: when a sleep is suggested: a line the person reads beside the deck's brain, never
//! a sleep started alone.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::playbook::playbook::Playbook;

use super::sleep::SleepRecord;
use super::sleep_find::DAY;

/// `SleepSuggest.NEW`.
pub const NEW: usize = 30;
/// `SleepSuggest.WEEK`.
pub const WEEK: i64 = 7 * DAY;

/// `SleepSuggest.why(last, book, deckPrint, now)`: none when nothing suggests one.
#[must_use]
pub fn why(last: Option<&SleepRecord>, book: &Playbook, deck_print: &str, now: i64) -> Option<String> {
    let Some(last) = last else {
        let n = book.entries.len();
        return (n >= NEW).then(|| format!("{n} entries and no sleep yet"));
    };
    let since = book.entries.iter().filter(|p| p.updated_at > last.at).count();
    if !deck_print.is_empty() && !last.deck_print.is_empty() && deck_print != last.deck_print {
        Some(format!("the deck changed since sleep {}", last.n))
    } else if since >= NEW {
        Some(format!("{since} entries new or changed since sleep {}", last.n))
    } else if now.wrapping_sub(last.at) >= WEEK && since > 0 {
        Some(format!("a week since sleep {}, with {since} entries learned since", last.n))
    } else {
        None
    }
}
