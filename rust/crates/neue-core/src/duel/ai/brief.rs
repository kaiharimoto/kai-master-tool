//! `core/duel/ai/DuelBrief.kt`: the four words of Ai's knowledge at the table, and the seat each reads through.

/// `FULL`: everything.
pub const FULL: &str = "full";
/// `SELF`: its own seat's.
pub const SELF: &str = "self";
/// `OPPONENT`: the other seat's.
pub const OPPONENT: &str = "opponent";
/// `AUTO`: its own, peeking when it asks.
pub const AUTO: &str = "auto";

/// `DuelBrief.PERSPECTIVES`: whose eyes a brief may take, which `duel_state`'s schema offers.
pub(crate) const PERSPECTIVES: &[&str] = &[FULL, SELF, OPPONENT, AUTO];

/// `viewer(perspective, seat)`: the seat a perspective reads through, for Ai acting as `seat`; none is everything.
#[must_use]
pub fn viewer(perspective: &str, seat: i32) -> Option<i32> {
    match perspective {
        FULL => None,
        OPPONENT => Some(1_i32.wrapping_sub(seat)),
        _ => Some(seat),
    }
}
