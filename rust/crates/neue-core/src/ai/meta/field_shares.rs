//! `core/ai/meta/FieldShares.kt`: each list's weight in the field ([`budget`]) and the range of a difference of two rates
//! ([`newcombe`]). How often a strategy tops, and its trend, are Ai's tools' (R6).
//!
//! Parity lanes: `ai-proposals` and `field-strategies`.

use crate::kotlin;
use crate::prep::test_stats::Rate;
use crate::remote::tournament_decks::{TournamentDeck, placement_weight, size_weight};

/// `FieldShares.HALF_LIFE_DAYS`: a list's weight halves every this many days.
pub const HALF_LIFE_DAYS: i32 = 30;

/// `FieldShares.eventOf`: one event, its name and day, or its age when the day is unknown.
fn event_of(d: &TournamentDeck) -> String {
    let day = d.day.clone().unwrap_or_else(|| format!("~{}", d.days_ago));
    format!("{}|{day}", kotlin::lowercase(kotlin::trim(&d.event)))
}

/// `FieldShares.weigher(decks, BUDGET)`: each event one budget by its size, shared among the lists it published by placement,
/// and a list's weight halved every [`HALF_LIFE_DAYS`]. A list not weighed keeps its result's weight.
pub fn budget(decks: &[TournamentDeck]) -> impl Fn(&TournamentDeck) -> f64 + use<> {
    let mut events: Vec<(String, Vec<&TournamentDeck>)> = Vec::new();
    for d in decks {
        let event = event_of(d);
        match events.iter_mut().find(|(e, _)| *e == event) {
            Some((_, lists)) => lists.push(d),
            None => events.push((event, vec![d])),
        }
    }
    // The last of two lists with one number stands, as a map's put does.
    let mut weights: Vec<(i32, f64)> = Vec::new();
    for (_, lists) in events {
        let size = size_weight(lists.iter().find_map(|d| d.players));
        let sum = lists.iter().map(|d| placement_weight(&d.placement)).sum::<f64>();
        let sum = if sum > 0.0 { sum } else { 1.0 };
        for d in lists {
            let decay = 0.5_f64.powf(f64::from(d.days_ago.max(0)) / f64::from(HALF_LIFE_DAYS));
            let weight = size * placement_weight(&d.placement) / sum * decay;
            weights.retain(|(number, _)| *number != d.number);
            weights.push((d.number, weight));
        }
    }
    move |d| weights.iter().find(|(number, _)| *number == d.number).map_or_else(|| d.weight(), |(_, w)| *w)
}

/// `FieldShares.newcombe(x1, n1, x2, n2, z)`: Newcombe's method 10, the difference p2 − p1 of two independent
/// proportions, each by its Wilson limits.
#[must_use]
pub fn newcombe(x1: i32, n1: i32, x2: i32, n2: i32, z: f64) -> (f64, f64) {
    if n1 == 0 || n2 == 0 {
        return (-1.0, 1.0);
    }
    let (one, two) = (Rate { wins: x1, games: n1 }, Rate { wins: x2, games: n2 });
    let (p1, p2) = (one.pct(), two.pct());
    let ((l1, u1), (l2, u2)) = (one.wilson(z), two.wilson(z));
    let d = p2 - p1;
    let low = d - ((p2 - l2) * (p2 - l2) + (u1 - p1) * (u1 - p1)).sqrt();
    let high = d + ((u2 - p2) * (u2 - p2) + (p1 - l1) * (p1 - l1)).sqrt();
    (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0))
}
