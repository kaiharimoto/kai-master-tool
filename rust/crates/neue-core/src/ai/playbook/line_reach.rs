//! `core/ai/playbook/LineReach.kt`: how often a playbook line follows on real hands, and what a run says of it: its rate
//! with a range, whether it bears a claimed rate out, and the seed of its hands, which is the app's and never Ai's.
//!
//! The run itself (`LineReach.run`) follows the line with `LineFollow`, which ends a turn by the goldfish's own search:
//! that search is not ported, so the run is left to the harness's slice (R6.6).
//!
//! Parity lane: `ai-line-check`.

use std::fmt::Write as _;
use std::sync::LazyLock;

use crate::ai::evidence::numbers;
use crate::ai::{double_to_int, fnv};
use crate::kotlin::{self, regex::Regex};

use super::playbook::Play;

/// `LineReach.HANDS`: the hands a line is run on.
pub const HANDS: i32 = 40;
/// `LineReach.CLAIMED`: and one whose words claim a rate.
pub const CLAIMED: i32 = 200;

/// `Reading`: what running a line found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// `Uncheckable`: it cannot be run as written, why, and the cards it waits for.
    Uncheckable {
        /// `why`.
        why: String,
        /// `cards`.
        cards: Vec<i32>,
    },
    /// `Ran`.
    Ran(Ran),
}

/// `Reading.Ran`: run on hands: followed to its board, failed with every way searched, or cut short, which counts for
/// neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// `hands`.
    pub hands: i32,
    /// `followed`.
    pub followed: i32,
    /// `failed`.
    pub failed: i32,
    /// `undecided`.
    pub undecided: i32,
    /// `failing`: the seeds of hands it did not follow on.
    pub failing: Vec<i64>,
    /// `first`.
    pub first: bool,
}

impl Ran {
    /// `decided`: hands that followed or failed.
    #[must_use]
    pub fn decided(&self) -> i32 {
        self.followed.wrapping_add(self.failed)
    }

    /// `range`: the 95 % Wilson range of the rate it follows at.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        wilson(self.followed, self.decided())
    }
}

/// `Verdict`: what a run says of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// `ALL`: every hand followed.
    All,
    /// `MEASURED`.
    Measured,
    /// `CONTRADICTED`.
    Contradicted,
    /// `TOO_FEW`: fewer than half its hands decided.
    TooFew,
}

/// `LineReach.verdict(r, conditional)`.
#[must_use]
pub fn verdict(r: &Ran, conditional: bool) -> Verdict {
    if r.decided().wrapping_mul(2) < r.hands {
        Verdict::TooFew
    } else if r.failed == 0 {
        Verdict::All
    } else if r.followed.wrapping_mul(2) >= r.decided() || conditional {
        Verdict::Measured
    } else {
        Verdict::Contradicted
    }
}

/// `LineReach.claim(p)`: the rate the line's words claim it follows at, as a share: the first they name.
#[must_use]
pub fn claim(p: &Play) -> Option<f64> {
    let first = numbers::claimed(&format!("{} {}", p.title, p.body)).into_iter().next()?;
    Some(first.value).filter(|v| (0.0..=1.0).contains(v))
}

/// `LineReach.handsFor(p)`.
#[must_use]
pub fn hands_for(p: &Play) -> i32 {
    if claim(p).is_some() { CLAIMED } else { HANDS }
}

/// `LineReach.judgeClaim(r, claimed)`: a claimed rate inside the run's range is borne out, outside it contradicted; none
/// while too few hands decided.
#[must_use]
pub fn judge_claim(r: &Ran, claimed: f64) -> Option<Verdict> {
    if r.decided().wrapping_mul(2) < r.hands {
        return None;
    }
    let (low, high) = r.range();
    Some(if low <= claimed && claimed <= high { Verdict::Measured } else { Verdict::Contradicted })
}

/// `LineReach.conditional(p)`: whether the line says it holds only sometimes.
#[must_use]
pub fn conditional(p: &Play) -> bool {
    static CONDITIONS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        let words = ["if", "when", "unless", "only with", "needs", "provided", "assuming", "depending"];
        words.iter().map(|w| Regex::new(&format!(r"\b{w}\b"), false)).collect()
    });
    let steps: Vec<String> = p.steps.iter().map(|s| format!("{} {}", s.action, s.result)).collect();
    let words = kotlin::lowercase(&format!("{} {} {} {}", p.title, p.body, p.end_board, steps.join(" ")));
    CONDITIONS.iter().any(|c| c.contains_match_in(&words))
}

/// `LineReach.seed(deckPrint, item)`: the seed of an item's hands on a deck: the app's, never Ai's.
#[must_use]
pub fn seed(deck_print: &str, item: &str) -> i64 {
    fnv(&format!("{deck_print}|{item}"))
}

/// `LineReach.words(r, conditional)`.
#[must_use]
pub fn words(r: &Ran, conditional: bool) -> String {
    let (low, high) = r.range();
    let pct = |x: f64| format!("{} %", double_to_int(x * 100.0));
    let mut out = format!("followed in {} of {} hands holding its needs", r.followed, r.decided());
    if r.decided() > 0 {
        let _ = write!(out, " ({}–{})", pct(low), pct(high));
    }
    if r.undecided > 0 {
        let _ = write!(out, ", {} cut short", r.undecided);
    }
    out.push_str(match verdict(r, conditional) {
        Verdict::Contradicted => ": under half, and it names no condition",
        Verdict::TooFew => ": too few hands decided to say",
        Verdict::All | Verdict::Measured => "",
    });
    out
}

/// `LineReach.wilson(k, n)`: the 95 % Wilson range of `k` in `n`.
#[must_use]
pub fn wilson(k: i32, n: i32) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let z = 1.96;
    let share = f64::from(k) / f64::from(n);
    let m = f64::from(n);
    let under = 1.0 + z * z / m;
    let middle = (share + z * z / f64::from(n.wrapping_mul(2))) / under;
    let half = z * (share * (1.0 - share) / m + z * z / (4.0 * m * m)).sqrt() / under;
    ((middle - half).max(0.0), (middle + half).min(1.0))
}
