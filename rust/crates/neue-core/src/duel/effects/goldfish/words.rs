//! `core/duel/effects/goldfish/GoldfishWords.kt`: only the numbers the Mapper's words borrow, a share with one decimal,
//! a count with its thousands, and a Wilson interval. The goldfish's own sentences are a later slice.
//!
//! Parity lanes: `mapper-view`, `mapper-stress`.

use crate::duel::mapper::train::train_gate;
use crate::kotlin;

/// `pct(p)`: one decimal and a space before the sign, "63.1 %".
#[must_use]
pub fn pct(p: f64) -> String {
    format!("{} %", one_decimal(p * 100.0))
}

fn one_decimal(x: f64) -> String {
    let r = kotlin::round_to_long(x * 10.0);
    let sign = if r < 0 { "-" } else { "" };
    let a = r.unsigned_abs();
    format!("{sign}{}.{}", a / 10, a % 10)
}

/// `count(n)`: "2,000".
#[must_use]
pub fn count(n: i32) -> String {
    let digits: Vec<char> = n.to_string().chars().rev().collect();
    let groups: Vec<String> = digits.chunks(3).map(|c| c.iter().collect()).collect();
    groups.join(",").chars().rev().collect()
}

/// `interval(reached, hands)`: the 95 % interval, "61.0–65.2 %" (`WorldStats.wilson`).
#[must_use]
pub fn interval(reached: i32, hands: i32) -> String {
    let (lo, hi) =
        if hands <= 0 { (0.0, 1.0) } else { train_gate::wilson(f64::from(reached) / f64::from(hands), hands, 1.96) };
    format!("{}\u{2013}{} %", one_decimal(lo * 100.0), one_decimal(hi * 100.0))
}
