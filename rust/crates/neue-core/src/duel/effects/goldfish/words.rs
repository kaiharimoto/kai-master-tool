//! `core/duel/effects/goldfish/GoldfishWords.kt`: a run's numbers in words, always the same way: a share with one decimal,
//! a count with its thousands, a Wilson interval, the headline, the lines found, what was trusted and what could not be
//! worked out; and a line's skeleton, its cards in order.
//!
//! Parity lanes: `goldfish-store`, `goldfish-run` (the skeleton), `mapper-view`, `mapper-stress` (the numbers).

use std::fmt::Write as _;

use crate::duel::effects::fx_engine::FxMove;

use crate::duel::mapper::train::train_gate;
use crate::kotlin;

use super::goldfish_result::GoldfishResult;
use super::goldfish_search::Found;
use super::kit::GoldfishKit;
use super::target_draft::Name;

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

fn share(of: i32, n: f64) -> String {
    pct(f64::from(of) / n)
}

fn names(cards: &[i32], name: Name<'_>) -> String {
    cards.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")
}

/// `headline(r, name, copies)`: how many hands get there, within what range, from which seed, and what the number does
/// not know.
#[must_use]
pub fn headline(r: &GoldfishResult, name: Name<'_>, copies: &dyn Fn(i32) -> i32) -> String {
    let n = f64::from(r.hands.max(1));
    let at_least = !r.unknown.is_empty() && r.held_unknown > 0;
    let mut b = if r.combo.is_some() { "This line gets there in " } else { "Gets there in " }.to_string();
    if at_least {
        b.push_str("at least ");
    }
    let _ = write!(
        b,
        "{} of {} hands (95 %: {}), seed {}, going {}; no line in {}; undecided in {}",
        share(r.reached, n),
        count(r.hands),
        interval(r.reached, r.hands),
        r.seed,
        if r.first { "first" } else { "second" },
        share(r.no_line, n),
        share(r.undecided, n),
    );
    if r.undecided > 0 {
        let most = share(r.reached.wrapping_add(r.undecided), n);
        let _ = write!(b, ", so the share that gets there is between {} and {most}", share(r.reached, n));
    }
    b.push('.');
    if at_least {
        let unknown: Vec<String> = r
            .unknown
            .iter()
            .map(|c| {
                let held = copies(*c);
                name(*c) + &if held > 0 { format!(" ×{held}") } else { String::new() }
            })
            .collect();
        let _ = write!(
            b,
            " {} of hands held a card with no trusted effect ({}), played as inert: the true number may be higher.",
            share(r.held_unknown, n),
            unknown.join(", "),
        );
        if r.touched_unknown > 0 {
            let _ = write!(
                b,
                " {} of hands reached the board through a line that moves an unknown card.",
                share(r.touched_unknown, n)
            );
        }
    }
    b
}

/// `lines(r)`: how many lines were found, and the commonest.
#[must_use]
pub fn lines(r: &GoldfishResult) -> String {
    let Some(top) = r.lines.first() else {
        let none = if r.combo.is_some() { "The line never got there." } else { "The search found no line." };
        return none.to_string();
    };
    if r.combo.is_some() {
        return format!("This line got there in {} hands.", count(top.count));
    }
    let of = share(top.count, f64::from(r.hands.max(1)));
    let s = if r.lines.len() == 1 { "" } else { "s" };
    format!("The search found {} line{s}; the commonest in {of} of hands: {}.", r.lines.len(), top.skeleton)
}

/// `trust(r, name)`: whose written effects it used, and which of them have warnings open.
#[must_use]
pub fn trust(r: &GoldfishResult, name: Name<'_>) -> String {
    if r.used.is_empty() {
        return "No written effect was used.".to_string();
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let mut b =
        format!("Uses the written effects of {} card{}: {}.", r.used.len(), s(r.used.len()), names(&r.used, name));
    if !r.warned.is_empty() {
        let n = r.warned.len();
        let _ = write!(b, " Uses {n} effect{} with open warnings: {}.", s(n), names(&r.warned, name));
    }
    let _ = write!(b, " {} of them played by you.", r.played_by_you);
    b
}

/// `notComputable(r)`.
#[must_use]
pub fn not_computable(r: &GoldfishResult) -> Vec<String> {
    r.not_computable.iter().map(|n| n.why.clone()).collect()
}

/// `all(r, name, copies)`: everything a run says.
#[must_use]
pub fn all(r: &GoldfishResult, name: Name<'_>, copies: &dyn Fn(i32) -> i32) -> Vec<String> {
    let mut out = vec![headline(r, name, copies), lines(r), trust(r, name)];
    out.extend(not_computable(r));
    out
}

/// `skeleton(found, kit)`: a line's cards in order, "as dealt" of none.
#[must_use]
pub fn skeleton(found: &Found, kit: &GoldfishKit) -> String {
    said(&parts(found, kit), kit)
}

/// A line's skeleton, of the [`parts`] it is made of.
pub(crate) fn said(parts: &[(i32, bool)], kit: &GoldfishKit) -> String {
    let words: Vec<String> =
        parts.iter().map(|(c, set)| (if *set { "Set " } else { "" }).to_string() + &kit.name(*c)).collect();
    let text = words.join(" → ");
    if text.is_empty() { "as dealt".to_string() } else { text }
}

/// The cards a line uses in order, and whether each was Set.
pub(crate) fn parts(found: &Found, kit: &GoldfishKit) -> Vec<(i32, bool)> {
    let mut out: Vec<(i32, bool)> = Vec::new();
    for step in &found.line {
        let Some(c) = step.card else { continue };
        match step.mv {
            FxMove::Activate { .. } | FxMove::Procedure { .. } => out.push((c, false)),
            FxMove::NormalSummon { set, .. } => out.push((c, set)),
            _ => {}
        }
    }
    let Some(board) = &found.board else { return out };
    out.extend(found.sets.iter().filter_map(|u| board.state.card(*u)).map(|c| (kit.canonical(c.code), true)));
    out
}
