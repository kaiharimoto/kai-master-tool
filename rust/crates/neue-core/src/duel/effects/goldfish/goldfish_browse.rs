//! `core/duel/effects/goldfish/GoldfishBrowse.kt`: the hands behind each of a run's numbers, what the page says over
//! them, whether a kept run still describes the deck, and what is typed for a seed or a number of hands.
//!
//! Parity lane: `goldfish-store`.

use std::cmp::Reverse;

use crate::kotlin;

use super::deck::GoldfishDeck;
use super::goldfish::{GoldfishSetup, MOST_HANDS, Progress};
use super::goldfish_result::{GoldfishResult, HandEnd, HandOutcome};
use super::{goldfish_search, words};

/// `HandPick`: which of a run's hands to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandPick {
    /// `End`.
    End(HandEnd),
    /// `Line`: the ones one line got there.
    Line(i32),
    /// `HeldUnknown`.
    HeldUnknown,
    /// `TouchedUnknown`.
    TouchedUnknown,
}

/// `hands(r, pick)`.
#[must_use]
pub fn hands(r: &GoldfishResult, pick: HandPick) -> Vec<&HandOutcome> {
    let of = |o: &&HandOutcome| match pick {
        HandPick::End(end) => o.end == end,
        HandPick::Line(i) => o.end == HandEnd::Reached && o.line == Some(i),
        HandPick::HeldUnknown => o.held_unknown,
        HandPick::TouchedUnknown => o.touched_unknown,
    };
    r.outcomes.iter().filter(of).collect()
}

fn line(r: &GoldfishResult, i: i32) -> Option<&super::goldfish_result::LineCount> {
    usize::try_from(i).ok().and_then(|i| r.lines.get(i))
}

/// `count(r, pick)`: the run's own number.
#[must_use]
pub fn count(r: &GoldfishResult, pick: HandPick) -> i32 {
    match pick {
        HandPick::End(HandEnd::Reached) => r.reached,
        HandPick::End(HandEnd::NoLine) => r.no_line,
        HandPick::End(HandEnd::Undecided) => r.undecided,
        HandPick::Line(i) => line(r, i).map_or(0, |l| l.count),
        HandPick::HeldUnknown => r.held_unknown,
        HandPick::TouchedUnknown => r.touched_unknown,
    }
}

/// `endWords(end)`.
#[must_use]
pub fn end_words(end: HandEnd) -> &'static str {
    match end {
        HandEnd::Reached => "Reached",
        HandEnd::NoLine => "No line",
        HandEnd::Undecided => "Undecided",
    }
}

/// `title(r, pick)`.
#[must_use]
pub fn title(r: &GoldfishResult, pick: HandPick) -> String {
    let n = count(r, pick);
    let share = words::pct(f64::from(n) / f64::from(r.hands.max(1)));
    let what = match pick {
        HandPick::End(end) => end_words(end),
        HandPick::Line(i) => line(r, i).map_or("A line", |l| &l.skeleton),
        HandPick::HeldUnknown => "Held a card with no trusted effect",
        HandPick::TouchedUnknown => "Reached through a line that moves an unknown card",
    };
    format!("{what} — {} of {} hands ({share})", words::count(n), words::count(r.hands))
}

/// `explain(pick)`.
#[must_use]
pub fn explain(pick: HandPick) -> &'static str {
    match pick {
        HandPick::End(HandEnd::Reached) => "The trusted effects found a line to the end board from each of these.",
        HandPick::End(HandEnd::NoLine) => {
            "The search covered every line within its bounds: the trusted effects cannot get there from these."
        }
        HandPick::End(HandEnd::Undecided) => {
            "The search ran out of budget: a larger budget may settle these. They count as not reached."
        }
        HandPick::Line(_) => "Each of these hands reached the end board by this line.",
        HandPick::HeldUnknown => {
            "Each of these held a card with no trusted effect, played as inert: the true number may be higher."
        }
        HandPick::TouchedUnknown => {
            "Each of these reached the board through a line that moves a card with no trusted effect."
        }
    }
}

/// `handName(o)`.
#[must_use]
pub fn hand_name(o: &HandOutcome) -> String {
    format!("Hand {}", o.index.wrapping_add(1))
}

fn going(first: bool) -> &'static str {
    if first { "first" } else { "second" }
}

/// `replayName(r, index)`.
#[must_use]
pub fn replay_name(r: &GoldfishResult, index: i32) -> String {
    format!(
        "Goldfish: {} — hand {} of {}, seed {}, going {}",
        r.target.name,
        index.wrapping_add(1),
        words::count(r.hands),
        r.seed,
        going(r.first)
    )
}

/// `shares(r)`: reached, no line and undecided, of the hands.
#[must_use]
pub fn shares(r: &GoldfishResult) -> (f64, f64, f64) {
    let n = f64::from(r.hands.max(1));
    (f64::from(r.reached) / n, f64::from(r.no_line) / n, f64::from(r.undecided) / n)
}

/// `stale(r, deck, library, also)`: why a kept run no longer describes the deck, `also` its earlier prints.
#[must_use]
pub fn stale(r: &GoldfishResult, deck: &str, library: &str, also: &[String]) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !r.deck.is_empty() && r.deck != deck && !also.contains(&r.deck) {
        out.push("the deck changed since");
    }
    if !r.library.is_empty() && r.library != library {
        out.push("a written effect it trusted changed since");
    }
    out
}

/// `setup(r, deck)`: the run's own setup, to open a hand of it again.
///
/// # Errors
///
/// Why its hands cannot be opened.
pub fn setup(r: &GoldfishResult, deck: &GoldfishDeck) -> Result<GoldfishSetup, &'static str> {
    if !r.deck.is_empty() && r.deck != deck.fingerprint && !deck.also.contains(&r.deck) {
        return Err("The deck changed since this run: its hands are not the deck's now. Run it again.");
    }
    if r.combo.is_some() {
        return Err("This run played a recorded line: open its hands from a new run.");
    }
    Ok(GoldfishSetup {
        first: r.first,
        hands: r.hands,
        seed: r.seed,
        budget: r.budget,
        depth: if r.depth > 0 { r.depth } else { goldfish_search::DEFAULT_DEPTH },
        deal: r.deal,
        ..GoldfishSetup::new(deck.clone(), r.target.clone())
    })
}

/// `newestFirst(results)`: the latest kept first among runs of one moment.
#[must_use]
pub fn newest_first(results: &[GoldfishResult]) -> Vec<&GoldfishResult> {
    let mut out: Vec<&GoldfishResult> = results.iter().rev().collect();
    out.sort_by_key(|r| Reverse(r.at));
    out
}

/// `keptWords(r)`.
#[must_use]
pub fn kept_words(r: &GoldfishResult) -> String {
    format!(
        "{} · going {} · {} hands · seed {} · {}",
        r.target.name,
        going(r.first),
        words::count(r.hands),
        r.seed,
        words::pct(r.rate())
    )
}

/// `progressWords(p)`.
#[must_use]
pub fn progress_words(p: &Progress) -> String {
    let rate = p.hands_per_second();
    let said = if rate >= 10.0 {
        crate::ai::double_to_int(rate).to_string()
    } else {
        kotlin::double_to_string(f64::from(crate::ai::double_to_int(rate * 10.0)) / 10.0)
    };
    format!(
        "{} of {} hands · {} reached · {said} hands a second",
        words::count(p.done),
        words::count(p.total),
        words::count(p.reached)
    )
}

/// `seedOf(text)`.
#[must_use]
pub fn seed_of(text: &str) -> Option<i64> {
    kotlin::to_long_or_null(kotlin::trim(text))
}

/// `handsOf(text)`: a number of hands a run may deal.
#[must_use]
pub fn hands_of(text: &str) -> Option<i32> {
    let n = kotlin::to_int_or_null(&kotlin::trim(text).replace(',', ""))?;
    (1..=MOST_HANDS).contains(&n).then_some(n)
}
