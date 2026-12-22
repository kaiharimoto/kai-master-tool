//! `core/shootout/bench/ShootoutWords.kt`: the one scale and its words, a stratum's names, and numbers as a person reads
//! them.

use super::shootout_results::{Call, Roll};
use crate::ai::double_to_long;
use crate::layout::double_to_int;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::{Answer, Stratum};
use crate::shootout::select::real_world::Check;
use crate::shootout::select::stop_rule::Settled;
use crate::shootout::whole;

/// `SCALE`: the answers in the order they stand, keys 1 to 5, best to worst.
pub const SCALE: [Answer; 5] =
    [Answer::ClearWin, Answer::LeanWin, Answer::CoinFlip, Answer::LeanLoss, Answer::ClearLoss];
/// `SWIPE_LEAN`: a swipe this share of the width across is a lean.
pub const SWIPE_LEAN: f32 = 0.12;
/// `SWIPE_CLEAR`: this far, a clear answer.
pub const SWIPE_CLEAR: f32 = 0.32;

/// `byKey(key)`.
#[must_use]
pub fn by_key(key: i32) -> Option<Answer> {
    usize::try_from(key).ok()?.checked_sub(1).and_then(|at| SCALE.get(at).copied())
}

/// `keyOf(answer)`.
#[must_use]
pub fn key_of(answer: Answer) -> usize {
    SCALE.len() - answer.ordinal()
}

/// `label(answer, alone)`: a game's outcome in a matchup, for the deck alone what the hand does.
#[must_use]
pub fn label(answer: Answer, alone: bool) -> &'static str {
    match (answer, alone) {
        (Answer::ClearWin, true) => "Plays through",
        (Answer::LeanWin, true) => "Likely does",
        (Answer::CoinFlip, _) => "Coin flip",
        (Answer::LeanLoss, true) => "Likely not",
        (Answer::ClearLoss, true) => "Bricks",
        (Answer::ClearWin, false) => "Clear win",
        (Answer::LeanWin, false) => "Lean win",
        (Answer::LeanLoss, false) => "Lean loss",
        (Answer::ClearLoss, false) => "Clear loss",
    }
}

/// `band(answer)`: as a count in ten.
#[must_use]
pub fn band(answer: Answer) -> &'static str {
    match answer {
        Answer::ClearWin => "8+ in 10",
        Answer::LeanWin => "6–8 in 10",
        Answer::CoinFlip => "4–6 in 10",
        Answer::LeanLoss => "2–4 in 10",
        Answer::ClearLoss => "0–2 in 10",
    }
}

/// `question(alone)`.
#[must_use]
pub fn question(alone: bool) -> &'static str {
    if alone { "How often does a hand like this do what the deck wants?" } else { "How does this game go for you?" }
}

/// `stratum(s)`: a column head.
#[must_use]
pub fn stratum(s: Stratum) -> &'static str {
    match s {
        Stratum::AloneFirst => "Going first",
        Stratum::AloneSecond => "Going second",
        Stratum::G1First => "G1 first",
        Stratum::G1Second => "G1 second",
        Stratum::SidedFirst => "Sided first",
        Stratum::SidedSecond => "Sided second",
    }
}

/// `situation(s, opponent)`: in full, over a trial.
#[must_use]
pub fn situation(s: Stratum) -> &'static str {
    match s {
        Stratum::AloneFirst => "Going first",
        Stratum::AloneSecond => "Going second",
        Stratum::G1First => "Game 1 · going first",
        Stratum::G1Second => "Game 1 · going second",
        Stratum::SidedFirst => "Sided · going first",
        Stratum::SidedSecond => "Sided · going second",
    }
}

/// `where(s)`: inside a sentence.
#[must_use]
pub fn place(s: Stratum) -> &'static str {
    match s {
        Stratum::AloneFirst => "going first",
        Stratum::AloneSecond => "going second",
        Stratum::G1First => "in game 1, going first",
        Stratum::G1Second => "in game 1, going second",
        Stratum::SidedFirst => "after siding, going first",
        Stratum::SidedSecond => "after siding, going second",
    }
}

/// `hands(n)`: "1 hand", "60 hands".
#[must_use]
pub fn hands(n: usize) -> String {
    format!("{n} hand{}", if n == 1 { "" } else { "s" })
}

/// `certainty(sure)`.
#[must_use]
pub fn certainty(sure: f64) -> &'static str {
    if sure >= 0.8 {
        "sure"
    } else if sure >= 0.6 {
        "fairly sure"
    } else {
        "unsure"
    }
}

/// `inTen(x)`: 0.68 is "7 in 10".
#[must_use]
pub fn in_ten(x: f64) -> String {
    format!("{} in 10", whole(x.clamp(0.0, 1.0) * 10.0))
}

/// `steadiness(same)`.
#[must_use]
pub fn steadiness(same: f64) -> String {
    format!("You answer the same hand the same way about {} times", in_ten(same))
}

/// `call(name, call, best)`: one line of the results' "So far", in whole points.
#[must_use]
pub fn call(name: &str, call: &Call, best: bool) -> String {
    let about = whole(call.estimate.value).abs();
    let place = place(call.stratum);
    if call.gains() {
        let best = if best { ", the best card called so far" } else { "" };
        format!("{name}: worth about +{about} points {place}{best}")
    } else {
        format!("{name}: about −{about} points {place}; below zero with every card counted, so a copy could go")
    }
}

/// `roll(r)`.
#[must_use]
pub fn roll(r: &Roll) -> String {
    let by = whole(r.difference).abs();
    let half = whole(r.half95());
    match r.choice() {
        Some(false) => format!("Win the roll: go second (+{by} points, ±{half})"),
        Some(true) => format!("Win the roll: go first (+{by} points, ±{half})"),
        None => {
            let difference = points(r.difference);
            format!("Win the roll: too close to call so far (going second {difference} points, ±{half})")
        }
    }
}

/// A range's two ends, "−0.3 to +4.5".
pub(crate) fn ends(e: &Estimate) -> String {
    let (low, high) = e.range95();
    format!("{} to {}", points(low), points(high))
}

/// `range(e)`: "+2.1 points (95 %: −0.3 to +4.5)".
#[must_use]
pub fn range(e: &Estimate) -> String {
    format!("{} points (95 %: {})", points(e.value), ends(e))
}

/// `nextCopy(e, trials)`: "unrated" for a card no hand has shown, never a number.
#[must_use]
pub fn next_copy(e: Option<&Estimate>, trials: usize) -> String {
    if trials == 0 {
        return "unrated".to_string();
    }
    e.map_or_else(String::new, |e| {
        let half = points(e.half_width95());
        format!("one more copy {} (±{})", points(e.value), half.strip_prefix('+').unwrap_or(&half))
    })
}

/// `tooEarly(settled, more)`.
#[must_use]
pub fn too_early(settled: &Settled, more: Option<i32>) -> String {
    let more = more.filter(|n| *n > 0).map_or_else(String::new, |n| format!(" About {} more hands.", round_hands(n)));
    format!(
        "Too early to call: {} of {} cards known within ±{} points.{more}",
        settled.known,
        settled.of,
        double_to_int(settled.half_width)
    )
}

/// `roundHands(n)`: to the nearest 10 past 20, the nearest 50 past 200.
#[must_use]
pub fn round_hands(n: i32) -> i32 {
    match n {
        ..=20 => n,
        21..=200 => (n + 5) / 10 * 10,
        _ => n.wrapping_add(25) / 50 * 50,
    }
}

/// `randomCheck(k)`: how far the plain hands' answers run from the model's, never a rate of its own.
#[must_use]
pub fn random_check(k: &Check) -> String {
    let r = (k.residual * 10.0).round_ties_even() / 10.0;
    let within = !k.residual_sd.is_nan() && k.residual.abs() <= 2.0 * k.residual_sd;
    let size = || points(r).chars().skip(1).collect::<String>();
    let off = if within || r == 0.0 {
        "in line with the model".to_string()
    } else if r > 0.0 {
        format!("{} points above the model", size())
    } else {
        format!("{} points below the model", size())
    };
    format!("Random hands only: answers {off} ({})", hands(k.plain_trials))
}

/// `points(x)`: signed and to a tenth, `+4.2`, `−1.0`, `0.0`.
#[must_use]
pub fn points(x: f64) -> String {
    let r = (x * 10.0).round_ties_even() / 10.0;
    let a = r.abs();
    let whole_part = double_to_long(a);
    let tenths = whole((a - crate::ai::long_to_double(whole_part)) * 10.0);
    let sign = if r > 0.0 {
        "+"
    } else if r < 0.0 {
        "−"
    } else {
        ""
    };
    format!("{sign}{whole_part}.{tenths}")
}

/// `percent(x)`: a share as whole percent.
#[must_use]
pub fn percent(x: f64) -> String {
    crate::prep::pct(x)
}

/// `chance(x)`: "3%", or "under 1%" rather than a 0 that reads as never.
#[must_use]
pub fn chance(x: f64) -> String {
    if x < 0.005 { "under 1%".to_string() } else { percent(x) }
}

/// `swipe(dx, dy)`: a phone's swipe on a rating, as shares of the trial's width and height.
#[must_use]
pub fn swipe(dx: f32, dy: f32) -> Option<Answer> {
    let (ax, ay) = (dx.abs(), dy.abs());
    if ay > ax {
        return (dy < -SWIPE_LEAN && ay > 1.5 * ax).then_some(Answer::CoinFlip);
    }
    if ax < SWIPE_LEAN {
        return None;
    }
    Some(match (dx > 0.0, ax >= SWIPE_CLEAR) {
        (true, true) => Answer::ClearWin,
        (true, false) => Answer::LeanWin,
        (false, true) => Answer::ClearLoss,
        (false, false) => Answer::LeanLoss,
    })
}
