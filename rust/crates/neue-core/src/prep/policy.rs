//! `core/prep/Policy.kt`: what the KDE-US Tournament Policy v2.5 says about an event, the section beside each number.

use super::unit;
use crate::shootout::double;

/// `ROUND_MINUTES`, §III.C.
pub const ROUND_MINUTES: i32 = 50;
/// `SIDING_MINUTES`, §VII.C.
pub const SIDING_MINUTES: i32 = 3;
/// `REPORT_MINUTES`, §V.A.
pub const REPORT_MINUTES: i32 = 5;

/// What the Duel Companion says of itself, which keeps Life Points on a phone: §II.H and §IV.H. NEURON may keep them too, beside the paper.
pub const ON_PAPER: &str =
    "At a tournament keep life points on paper: the only app allowed during a match is Konami's own, NEURON.";
/// What stands beside a siding plan on the day itself: §IV.J.
pub const NO_NOTES: &str = "Before or after a match: no notes may be read during it (\u{a7}IV.J).";

/// `decklistRequired`, §IV.D: Tier 2 to 4.
#[must_use]
pub fn decklist_required(tier: i32) -> bool {
    tier >= 2
}

/// `sleevesRequired`, §IV.G: Tier 2 and higher.
#[must_use]
pub fn sleeves_required(tier: i32) -> bool {
    tier >= 2
}

/// `Swiss`: an event's rounds, split over two days when it is that big, and its cut (0 for none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swiss {
    /// All its Swiss rounds.
    pub rounds: i32,
    /// The first day's.
    pub day1: i32,
    /// The second day's.
    pub day2: i32,
    /// The playoff's players.
    pub top_cut: i32,
}

impl Swiss {
    const fn new(rounds: i32, day1: i32, day2: i32, top_cut: i32) -> Self {
        Self { rounds, day1, day2, top_cut }
    }

    /// `twoDays`.
    #[must_use]
    pub fn two_days(self) -> bool {
        self.day2 > 0
    }
}

/// §III.H, Tier 1 and 2.
const TIER_1_2: [(i32, Swiss); 10] = [
    (8, Swiss::new(3, 3, 0, 0)),
    (16, Swiss::new(4, 4, 0, 4)),
    (32, Swiss::new(5, 5, 0, 4)),
    (64, Swiss::new(6, 6, 0, 8)),
    (128, Swiss::new(7, 7, 0, 8)),
    (256, Swiss::new(8, 8, 0, 8)),
    (512, Swiss::new(9, 9, 0, 8)),
    (1024, Swiss::new(10, 10, 0, 8)),
    (2048, Swiss::new(11, 11, 0, 8)),
    (i32::MAX, Swiss::new(12, 12, 0, 8)),
];

/// §III.I, Tier 3 and 4.
const TIER_3_4: [(i32, Swiss); 5] = [
    (256, Swiss::new(11, 7, 4, 8)),
    (512, Swiss::new(12, 8, 4, 8)),
    (1024, Swiss::new(13, 8, 5, 8)),
    (2048, Swiss::new(14, 9, 5, 8)),
    (i32::MAX, Swiss::new(15, 9, 6, 8)),
];

/// `swiss(tier, players)`: a Tier 3 or 4 event under 129 players takes the Tier 1 and 2 row for its size.
#[must_use]
pub fn swiss(tier: i32, players: i32) -> Swiss {
    let table: &[(i32, Swiss)] = if tier >= 3 && players > 128 { &TIER_3_4 } else { &TIER_1_2 };
    table.iter().find(|(most, _)| players <= *most).map_or(TIER_1_2[0].1, |(_, row)| *row)
}

/// `playersForRounds(roundOne, byes)`, §III.I: each player holding byes counts, and a modifier by the bye's length.
#[must_use]
pub fn players_for_rounds(round_one: i32, byes: &[(i32, i32)]) -> i32 {
    byes.iter().fold(round_one, |sum, (rounds, holders)| {
        let modifier = match rounds {
            1 => 1,
            2 => 3,
            3 => 7,
            other => (1 << (*other).clamp(0, 10)) - 1,
        };
        sum.wrapping_add(holders.wrapping_mul(1 + modifier))
    })
}

/// `cutRecord(swiss, players)`: which record makes the cut, a guess worth planning around.
#[must_use]
pub fn cut_record(swiss: Swiss, players: i32) -> String {
    let (r, cut) = (swiss.rounds, swiss.top_cut);
    if cut == 0 {
        return format!("No top cut: the best record after {r} rounds wins");
    }
    if players <= cut {
        return format!("Everyone makes Top {cut}");
    }
    let (safe, cumulative) = cut_line(swiss, players);
    // Nothing is better than no loss at all.
    let line = if safe == 0 { format!("{r}-0") } else { format!("{}-{safe} or better", r - safe) };
    if safe < 0 {
        format!("Only some {r}-0s make Top {cut}, on tie-breakers")
    } else if safe >= r {
        format!("Everyone makes Top {cut}")
    } else if double(cut) - cumulative < 0.5 {
        format!("{line} makes Top {cut}")
    } else {
        format!("{line} makes Top {cut}; some {}-{}s make it on tie-breakers", r - safe - 1, safe + 1)
    }
}

/// `cutLine`: the most losses whose every player fits in the cut (-1: not even the undefeated), and how many that is.
pub(super) fn cut_line(swiss: Swiss, players: i32) -> (i32, f64) {
    let (r, cut) = (swiss.rounds, swiss.top_cut);
    let mut cumulative = 0.0;
    let mut safe = -1;
    let mut choose = 1.0;
    let scale = double(players) / pow(2.0, r);
    for k in 0..=r {
        if k > 0 {
            choose = choose * double(r - k + 1) / double(k);
        }
        let next = cumulative + scale * choose;
        if next > double(cut) + 0.5 {
            break;
        }
        cumulative = next;
        safe = k;
    }
    (safe, cumulative)
}

/// `cutChance(p, swiss, players)`: the chance of the record [`cut_record`] names or better at a match win of `p`; none
/// with no cut, 1 when everyone makes it.
#[must_use]
pub fn cut_chance(p: f64, swiss: Swiss, players: i32) -> Option<f64> {
    if swiss.top_cut == 0 {
        return None;
    }
    if players <= swiss.top_cut {
        return Some(1.0);
    }
    let r = swiss.rounds;
    let losses = cut_line(swiss, players).0.max(0);
    let q = unit(p);
    let mut sum = 0.0;
    let mut choose = 1.0;
    for k in 0..=losses {
        if k > 0 {
            choose = choose * double(r - k + 1) / double(k);
        }
        sum += choose * pow(q, r - k) * pow(1.0 - q, k);
    }
    Some(unit(sum))
}

/// The policy's own power, multiplied out: `powi` may round otherwise.
fn pow(x: f64, n: i32) -> f64 {
    (0..n).fold(1.0, |v, _| v * x)
}

/// `rules`: what a player most often gets wrong on the day.
pub const RULES: [&str; 11] = [
    "Matches are best of three: the first to win two duels wins the match.",
    "The loser of a duel decides who goes first in the next one.",
    "At 50 minutes the match is over: if no one has won two duels, both players take a loss.",
    "Siding is card for card between duels, never before Game 1, counted in view of your opponent, in under 3 minutes.",
    "No notes may be read during a match, between games included — not even a siding plan.",
    "After each round, take the side cards out and restore your deck to its registered list.",
    "The winner reports the result, within 5 minutes of the end of the round.",
    "From Tier 2, sleeves are required, identical across Main and Side Deck.",
    "From Tier 2, a decklist is required; once it is handed in it cannot be changed.",
    "During a match a phone may be used for NEURON, Konami's own app, and for nothing else (\u{a7}II.H).",
    "Life Points are kept on paper, with a pencil or a pen (\u{a7}IV.H).",
];
