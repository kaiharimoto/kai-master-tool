//! `core/duel/text/PositionGlyphs.kt`: the words beside the position glyphs and the keys that choose them; the drawings
//! themselves come with the vocabulary's lane.
//!
//! Parity lane: `duel-shortcut-window`.

use crate::board::board_card::CardPosition;

/// `word(pos)`: the word that stands beside its glyph.
#[must_use]
pub fn word(pos: CardPosition) -> &'static str {
    match pos {
        CardPosition::FaceUpAtk => "Attack",
        CardPosition::FaceUpDef => "Defense",
        CardPosition::FaceDownDef => "Set",
        CardPosition::FaceDownAtk => "Face-down",
    }
}

/// `key(pos)`: the key that chooses it in the Shortcut window.
#[must_use]
pub fn key(pos: CardPosition) -> &'static str {
    match pos {
        CardPosition::FaceUpAtk => "A",
        CardPosition::FaceUpDef => "D",
        CardPosition::FaceDownDef | CardPosition::FaceDownAtk => "E",
    }
}
