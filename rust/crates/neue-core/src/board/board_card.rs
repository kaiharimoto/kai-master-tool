//! `core/board/BoardCard.kt`: [`CardPosition`] and [`DuelPhase`], the two enums the duel's table is written with.
//!
//! Parity lanes: `duel-rules`, `duel-codec`.

use crate::kotlinx_enum;

kotlinx_enum! {
    /// `CardPosition`: face and battle position. A card in a pile is only face-up or face-down.
    pub enum CardPosition {
        /// Face-up Attack Position.
        FaceUpAtk = "FACE_UP_ATK",
        /// Face-up Defense Position.
        FaceUpDef = "FACE_UP_DEF",
        /// Face-down Defense Position: a Set monster, and a card in a deck.
        FaceDownDef = "FACE_DOWN_DEF",
        /// Face-down Attack Position: rare, but real cards produce it, and a Set Spell or Trap.
        FaceDownAtk = "FACE_DOWN_ATK",
    }
}

impl CardPosition {
    /// `faceUp`.
    #[must_use]
    pub fn face_up(self) -> bool {
        matches!(self, Self::FaceUpAtk | Self::FaceUpDef)
    }
}

kotlinx_enum! {
    /// `DuelPhase`: a turn's phases, in order.
    pub enum DuelPhase {
        /// The Draw Phase.
        Draw = "DRAW",
        /// The Standby Phase.
        Standby = "STANDBY",
        /// Main Phase 1.
        Main1 = "MAIN1",
        /// The Battle Phase.
        Battle = "BATTLE",
        /// Main Phase 2.
        Main2 = "MAIN2",
        /// The End Phase.
        End = "END",
    }
}
