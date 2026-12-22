//! The smallest piece of `core/duel/record`'s `DuelResult` the match-up ledger reads; the record itself, and how it is
//! stored, is R7.3b's.
//!
//! Parity lane: `prep-odds`.

use crate::kotlin;

/// `DuelResult.AI_VS_AI`: two Ai sessions, one a seat.
pub const AI_VS_AI: &str = "ai-vs-ai";
/// `DuelResult.LOUNGE`: a duel at a room of the Lounge.
pub const LOUNGE: &str = "lounge";

/// `ResultSeat`, as far as the ledger reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordSeat {
    /// Who sat there.
    pub name: String,
    /// Its deck's id.
    pub deck_id: Option<String>,
    /// Its deck's name.
    pub deck_name: String,
    /// Who played it (`Provenance.PERSON`, `AI`, `GUEST`).
    pub player: String,
    /// An Ai vs Ai seat's connection.
    pub connection: Option<String>,
    /// Its model.
    pub model: Option<String>,
    /// The deck's print as dealt.
    pub deck_print: Option<String>,
}

impl RecordSeat {
    /// `engine`: its model, else its connection, else Ai.
    #[must_use]
    pub fn engine(&self) -> &str {
        let said = |s: &'_ Option<String>| s.as_deref().is_some_and(|t| !kotlin::is_blank(t));
        [&self.model, &self.connection].into_iter().find(|s| said(s)).and_then(|s| s.as_deref()).unwrap_or("Ai")
    }
}

/// `DuelResult`, as far as the ledger reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// Its id.
    pub id: String,
    /// When it ended.
    pub ended: i64,
    /// The seats.
    pub seats: Vec<RecordSeat>,
    /// The seat that had turn 1.
    pub first: i32,
    /// The seat that won, none for a draw.
    pub winner: Option<i32>,
    /// Played on from a replay.
    pub what_if: bool,
    /// What kind of game.
    pub kind: Option<String>,
}
