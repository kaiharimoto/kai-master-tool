//! `core/duel/text/DuelWords.kt`: [`seat_name`] and [`until_words`], the two pieces of the duel's words the physics and
//! the tally speak in.

use crate::kotlin;

use super::super::state::{DuelState, UNTIL_CHAIN, UNTIL_DUEL};

/// `seatName(s, seat)`: the seat's name, or "Player 1" and "Player 2" for a blank one and the old "You" and
/// "Opponent".
#[must_use]
pub fn seat_name(s: &DuelState, seat: i32) -> String {
    let name = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)).map_or("", |seat| kotlin::trim(&seat.name));
    if kotlin::is_blank(name) || kotlin::equals_ignore_case(name, "You") || kotlin::equals_ignore_case(name, "Opponent")
    {
        if seat == 0 { "Player 1" } else { "Player 2" }.to_string()
    } else {
        name.to_string()
    }
}

/// `untilWords(until)`: how long a lock lasts, in words.
#[must_use]
pub fn until_words(until: &str) -> &'static str {
    match until {
        UNTIL_CHAIN => "for this chain",
        UNTIL_DUEL => "for the duel",
        _ => "until the end of the turn",
    }
}
