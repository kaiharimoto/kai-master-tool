//! The host's own Deck laid open at a table of two devices.
//!
//! The host's screen shows its order while the other player is sent only its backs, so the log says that it was looked through,
//! and it is shuffled once it is shut. Both are read off the log itself: what is owed is owed however the Deck was shut, and
//! nothing behind a look, or behind the shuffle that followed it, is ever taken back, or the order seen would come back too.

use neue_core::duel::action::DuelAction;
use neue_core::duel::log::{DuelEntry, DuelGame};
use neue_core::duel::net::duel_host::LOOKS;
use neue_core::duel::state::PileKind;

/// The host's seat.
pub(super) const HOST: i32 = 0;

/// Why nothing behind a look is taken back.
pub(super) const BEHIND: &str = "The host has looked through their Deck since, so nothing before that is taken back";

fn looks(e: &DuelEntry) -> bool {
    matches!(&e.action, DuelAction::Note(note) if note.seat == Some(HOST) && note.text == LOOKS)
}

fn shuffles(e: &DuelEntry) -> bool {
    matches!(&e.action, DuelAction::Shuffle(s) if s.seat == HOST && s.pile == PileKind::Deck)
}

/// Whether the Deck was looked through and not shuffled since.
pub(super) fn owes(game: &DuelGame) -> bool {
    let since = |e: &&DuelEntry| looks(e) || shuffles(e);
    game.played().iter().rev().find(since).is_some_and(looks)
}

/// Whether the last move lies behind the last look, or is the shuffle that followed it.
pub(super) fn behind(game: &DuelGame) -> bool {
    let played = game.played();
    let Some(look) = played.iter().rposition(looks) else { return false };
    let end = played[look..].iter().find(|e| shuffles(e)).unwrap_or(&played[look]);
    // A move is taken back with all of its group.
    game.last_move().is_some_and(|last| last.group <= end.group)
}

/// Whether a move takes the host's top card, whose place they have just seen.
pub(super) fn takes_the_top(action: &DuelAction) -> bool {
    matches!(action, DuelAction::Draw(draw) if draw.seat == HOST)
}
