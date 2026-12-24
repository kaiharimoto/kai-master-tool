//! `core/duel/match/series/PlayerSeries.kt`: two of the app's own players on the person's deck against its field, on the
//! same deals. The deals and the bar are fixed and said before the first; the verdict is read once, when every deal is
//! played, and a stopped run has none.
//!
//! Parity lane: `match-series`.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::mapper::train::train_gate;
use crate::duel::search::ladder::ladder_ratings::sign_test;
use crate::duel::search::playbook_order::LineHint;
use crate::duel::search::seat_door::DoorPlayer;
use crate::kotlin;
use crate::model::deck::Deck;

use super::match_series::{self, Lines, Rig, SEED, SeriesDeck};

/// `SEEDS`.
pub const SEEDS: i32 = 24;

/// `Opponent`: a deck of the field and its share.
#[derive(Debug, Clone)]
pub struct Opponent {
    /// `deck`.
    pub deck: SeriesDeck,
    /// `share`.
    pub share: f64,
}

/// `Deal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deal {
    /// `opponent`: its place in the field.
    pub opponent: usize,
    /// `seed`.
    pub seed: i64,
    /// `opener`.
    pub opener: i32,
}

/// `Plan`: every deal, the bar, and both in words.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// `deals`.
    pub deals: Vec<Deal>,
    /// `bar`: the p a pass is below.
    pub bar: f64,
    /// `words`.
    pub words: String,
}

/// `Paired`: a deal's two matches, each its winner's seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paired {
    /// `deal`.
    pub deal: Deal,
    /// `base`.
    pub base: Option<i32>,
    /// `candidate`.
    pub candidate: Option<i32>,
}

/// `Verdict`.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// `ahead`: deals the candidate did better on.
    pub ahead: i32,
    /// `behind`.
    pub behind: i32,
    /// `even`.
    pub even: i32,
    /// `p`.
    pub p: f64,
    /// `bar`.
    pub bar: f64,
    /// `pass`.
    pub pass: bool,
    /// `words`.
    pub words: String,
}

fn seeds_for(share: f64, seeds: i32) -> i32 {
    crate::ai::double_to_int((f64::from(seeds) * share).round_ties_even()).max(1)
}

/// `plan(opponents, seeds, attempts, candidate)`: the seeds shared out by the field's shares, each opponent at least
/// one.
///
/// # Errors
///
/// No opponent.
pub fn plan(opponents: &[Opponent], seeds: i32, attempts: i32, candidate: &str) -> Result<Plan, &'static str> {
    if opponents.is_empty() {
        return Err("a series needs the field's decks");
    }
    let share = |o: &Opponent| o.share.max(0.0);
    let total: f64 = opponents.iter().map(share).sum();
    let even = 1.0 / f64::from(i32::try_from(opponents.len()).unwrap_or(i32::MAX));
    let counts: Vec<i32> =
        opponents.iter().map(|o| seeds_for(if total > 0.0 { share(o) / total } else { even }, seeds)).collect();
    let mut deals = Vec::new();
    for (opponent, (n, base)) in counts.iter().zip((1_i64..).map(|i| SEED + 7_919 * i)).enumerate() {
        let of = match_series::seeds(*n, base);
        deals.extend(of.into_iter().map(|(seed, opener)| Deal { opponent, seed, opener }));
    }
    let bar = train_gate::spend(attempts);
    let field: Vec<String> = opponents.iter().zip(&counts).map(|(o, n)| format!("{} \u{d7}{n}", o.deck.name)).collect();
    let words = format!(
        concat!(
            "{} seeds from both openers ({} deals, each a best of three), against {}",
            "; the search in use and {} each play your deck on every deal. Judged once, when every deal is played: ",
            "it passes only below p {} \u{2014} attempt {} on this version of the deck, its share of a 5 % spread over every attempt ",
            "there will ever be (\u{bd}, \u{2159}, \u{b9}\u{2044}\u{2081}\u{2082} \u{2026} of it), so trying again never buys a pass."
        ),
        deals.len() / 2,
        deals.len(),
        field.join(", "),
        candidate,
        train_gate::percent(bar),
        attempts
    );
    Ok(Plan { deals, bar, words })
}

/// A match won, drawn or lost by the seat that plays the person's deck.
fn points(winner: Option<i32>) -> i32 {
    match winner {
        Some(0) => 2,
        None => 1,
        _ => 0,
    }
}

/// `judge(plan, paired)`: the verdict; none unless every deal of the plan was played, once, and no other.
#[must_use]
pub fn judge(plan: &Plan, paired: &[Paired]) -> Option<Verdict> {
    let holds = |d: &Deal| paired.iter().any(|p| p.deal == *d);
    if paired.len() != plan.deals.len()
        || !plan.deals.iter().all(holds)
        || !paired.iter().all(|p| plan.deals.contains(&p.deal))
    {
        return None;
    }
    let count = |order: std::cmp::Ordering| {
        let of = paired.iter().filter(|p| points(p.candidate).cmp(&points(p.base)) == order).count();
        i32::try_from(of).expect("as many deals as a run plays")
    };
    let ahead = count(std::cmp::Ordering::Greater);
    let behind = count(std::cmp::Ordering::Less);
    let even = count(std::cmp::Ordering::Equal);
    let p = sign_test(ahead, behind);
    let words = format!(
        "ahead on {ahead} deals, behind on {behind}, even on {even} (p {}; it needs below {})",
        kotlin::double_to_string(p),
        kotlin::double_to_string(plan.bar)
    );
    Some(Verdict { ahead, behind, even, p, bar: plan.bar, pass: p < plan.bar, words })
}

/// Makes a player, told the deck it plays against.
pub type Makes<'a> = dyn Fn(&Deck) -> Box<dyn DoorPlayer> + 'a;

/// `run`'s three players: the one in use, the candidate, and the field's.
pub struct Seats<'a> {
    /// `base`.
    pub base: &'a Makes<'a>,
    /// `candidate`.
    pub candidate: &'a Makes<'a>,
    /// `field`.
    pub field: &'a Makes<'a>,
}

/// `run(plan, mine, opponents, kit, base, candidate, field, isExtra, lines, onDeal, cancelled)`: every deal played by both
/// players, the candidate alone handed the deck's own lines; and the verdict, none for a run stopped part way.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn run(
    plan: &Plan,
    mine: &SeriesDeck,
    opponents: &[Opponent],
    rig: &Rig<'_>,
    seats: &Seats<'_>,
    lines: &[LineHint],
    watch: &mut dyn FnMut(Option<&Paired>) -> bool,
) -> Result<(Vec<Paired>, Option<Verdict>), Thrown> {
    let mut out: Vec<Paired> = Vec::new();
    let own: Rc<[LineHint]> = lines.into();
    let handed: Lines = Rc::new(move |seat| if seat == 0 { own.to_vec() } else { Vec::new() });
    for deal in &plan.deals {
        // Asked before each deal and as it ends, told of each after.
        if watch(None) {
            return Ok((out, None));
        }
        let them = &opponents[deal.opponent].deck;
        let one = |player: &Makes<'_>, lines: Option<&Lines>| {
            let mut seated =
                |seat: i32, against: &Deck| if seat == 0 { player(against) } else { (seats.field)(against) };
            match_series::play([mine, them], (deal.seed, deal.opener), rig, &mut seated, lines).map(|m| m.winner)
        };
        let base = one(seats.base, None)?;
        let candidate = one(seats.candidate, Some(&handed))?;
        // Stopped while it played, its searches were cut short: that deal is no deal, the last one's least of all.
        if watch(None) {
            return Ok((out, None));
        }
        let paired = Paired { deal: *deal, base, candidate };
        out.push(paired);
        watch(Some(&paired));
    }
    let verdict = judge(plan, &out);
    Ok((out, verdict))
}
