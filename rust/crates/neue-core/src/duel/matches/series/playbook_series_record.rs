//! `core/duel/match/series/PlaybookSeriesRecord.kt`: what the last paired series of a deck's playbook said, and whether
//! the person uses its lines at the table: offered only beside a pass on the deck as it is.
//!
//! Parity lane: `match-series`.

use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;

use super::super::match_table;

kotlinx_class! {
    /// `PlaybookSeriesRecord`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PlaybookSeriesRecord {
        /// `deck`.
        "deck" => pub deck: String,
        /// `print`: the version it was played on; blank where only a prior's run was.
        "print" => pub print: String,
        /// `pass`.
        "pass" => pub pass: bool,
        /// `words`.
        "words" => pub words: String,
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `use`: the person's switch.
        "use" => pub in_use: bool = false,
        /// `attempts`: runs by version, every candidate's.
        "attempts" => pub attempts: Map<String, i32> = Map::default(),
        /// Not Kotlin's: how the games of the run were played (`match_table::PAIRING`); absent, before the mends of B1069's day.
        "pairing" => pub pairing: i32 = 2,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `path(deck)`.
#[must_use]
pub fn path(deck: &str) -> String {
    format!("brain/{deck}/playbook-series.json")
}

/// `read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<PlaybookSeriesRecord> {
    kotlinx::decode(text?, &JSON).ok()
}

/// `write(r)`.
///
/// # Panics
///
/// Never: a record holds no number JSON cannot write.
#[must_use]
pub fn write(r: &PlaybookSeriesRecord) -> String {
    kotlinx::encode(r, &JSON).expect("a record writes")
}

fn tries(was: Option<&PlaybookSeriesRecord>, print: &str) -> i32 {
    was.and_then(|r| r.attempts.0.iter().find(|(k, _)| k == print)).map_or(0, |(_, n)| *n)
}

fn counted(was: Option<&PlaybookSeriesRecord>, print: &str) -> Map<String, i32> {
    let n = tries(was, print).wrapping_add(1);
    let mut out = was.map(|r| r.attempts.clone()).unwrap_or_default();
    match out.0.iter_mut().find(|(k, _)| k == print) {
        Some((_, tries)) => *tries = n,
        None => out.0.push((print.to_string(), n)),
    }
    out
}

/// `after(was, deck, print, pass, words, at)`: a run ended; its switch kept only by another pass on the same version.
#[must_use]
pub fn after(
    was: Option<&PlaybookSeriesRecord>,
    deck: &str,
    print: &str,
    pass: bool,
    words: &str,
    at: i64,
) -> PlaybookSeriesRecord {
    PlaybookSeriesRecord {
        deck: deck.to_string(),
        print: print.to_string(),
        pass,
        words: words.to_string(),
        at,
        in_use: pass && was.is_some_and(|r| r.in_use && r.print == print),
        attempts: counted(was, print),
        pairing: match_table::PAIRING,
    }
}

/// `tried(was, deck, print)`: another candidate's run on this version, which leaves the lines' verdict as it was.
#[must_use]
pub fn tried(was: Option<&PlaybookSeriesRecord>, deck: &str, print: &str) -> PlaybookSeriesRecord {
    let none = PlaybookSeriesRecord {
        deck: deck.to_string(),
        print: String::new(),
        pass: false,
        words: String::new(),
        at: 0,
        in_use: false,
        attempts: Map::default(),
        pairing: match_table::PAIRING,
    };
    PlaybookSeriesRecord { attempts: counted(was, print), ..was.cloned().unwrap_or(none) }
}

/// `next(was, print)`: which attempt on this version the next run is.
#[must_use]
pub fn next(was: Option<&PlaybookSeriesRecord>, print: Option<&str>) -> i32 {
    print.map_or(0, |p| tries(was, p)).wrapping_add(1)
}

impl PlaybookSeriesRecord {
    /// `hasVerdict`.
    #[must_use]
    pub fn has_verdict(&self) -> bool {
        !crate::kotlin::is_blank(&self.print)
    }

    /// The switch off where it is on by a pass of earlier rules alone, which is asked again; none where it is not.
    #[must_use]
    pub fn off_by_the_rules(&self) -> Option<Self> {
        let by_them = self.in_use && self.pass && !match_table::played_as_now(self.pairing);
        by_them.then(|| Self { in_use: false, ..self.clone() })
    }

    /// `offer(printNow)`: whether "Use it at the table" may be offered, and why.
    #[must_use]
    pub fn offer(&self, print_now: Option<&str>) -> (bool, &'static str) {
        if !self.pass {
            (false, "The last run did not pass: nothing to use.")
        } else if print_now != Some(&self.print) {
            (false, "The deck changed since the run passed: run it again to offer it.")
        } else if !match_table::played_as_now(self.pairing) {
            (false, "It passed under earlier rules: run it again to offer it.")
        } else {
            (true, "It passed on this version of the deck.")
        }
    }

    /// `inUse(printNow)`.
    #[must_use]
    pub fn used(&self, print_now: Option<&str>) -> bool {
        self.in_use && self.offer(print_now).0
    }

    /// `withdrawn(printNow)`: the switch off, in words, where it may no longer be on.
    #[must_use]
    pub fn withdrawn(&self, print_now: Option<&str>) -> Option<(Self, String)> {
        let (ok, why) = self.offer(print_now);
        (self.in_use && !ok).then(|| {
            let off = Self { in_use: false, ..self.clone() };
            (off, format!("\u{201c}Use it at the table\u{201d} is off: {why}"))
        })
    }
}
