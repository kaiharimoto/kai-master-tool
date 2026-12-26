//! `core/duel/coach/Review.kt`'s `WinChance` and `Mark.of`: a table's value as a chance of the turn player's winning, and
//! the mark a loss of so many points of it earns.
//!
//! Parity lane: `misplay-review`.

use crate::duel::search::turn_value::{LOSS, WIN};
use crate::everywhere::exp;

use super::review::Mark;

/// `WinChance.A`.
pub const A: f64 = -0.605;
/// `WinChance.B`.
pub const B: f64 = 0.141;
/// `WinChance.FIT`.
pub const FIT: &str = "fitted to 48 games of search v0 against itself on the bench decks (Brier 0.228, a coin's 0.250)";

/// `WinChance.of(value)`.
#[must_use]
pub fn of(value: f64) -> f64 {
    if value >= WIN / 2.0 {
        1.0
    } else if value <= LOSS / 2.0 {
        0.0
    } else {
        1.0 / (1.0 + exp(-(A + B * value)))
    }
}

/// `Mark.of(points)`: none under an inaccuracy.
#[must_use]
pub fn mark(points: f64) -> Option<Mark> {
    [(Mark::Blunder, 15.0), (Mark::Mistake, 10.0), (Mark::Inaccuracy, Mark::NEAR)]
        .into_iter()
        .find(|(_, least)| points >= least - 1e-9)
        .map(|(mark, _)| mark)
}

/// `Mark.name`.
#[must_use]
pub fn name(mark: Mark) -> &'static str {
    match mark {
        Mark::Inaccuracy => "INACCURACY",
        Mark::Mistake => "MISTAKE",
        Mark::Blunder => "BLUNDER",
    }
}

/// Whether a mark kept in a review is a misplay: a mistake or a blunder, never an inaccuracy.
#[must_use]
pub fn is_misplay(mark: Option<&str>) -> bool {
    matches!(mark, Some("MISTAKE" | "BLUNDER"))
}
