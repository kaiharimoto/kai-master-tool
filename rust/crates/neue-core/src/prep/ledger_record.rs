//! The smallest piece of `core/duel/record`'s `DuelResult` the match-up ledger reads; the record itself, and how it is
//! stored, is `duel::record`'s.
//!
//! Parity lanes: `prep-odds`, and `ledger-records` for a record read off its document.

use crate::duel::record::duel_results::{DuelResult, ROLL, ResultSeat};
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
    /// The print of the deck brought to its match, where the record says it.
    pub brought: Option<String>,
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
    /// When it was dealt.
    pub created: i64,
    /// The dice chose who went first.
    pub rolled: bool,
    /// Which game of its match it was; nought where the record does not say.
    pub game: i32,
}

impl From<&DuelResult> for Record {
    fn from(r: &DuelResult) -> Self {
        let seat = |s: &ResultSeat| RecordSeat {
            name: s.name.clone(),
            deck_id: s.deck_id.clone(),
            deck_name: s.deck_name.clone(),
            player: s.player.clone(),
            connection: s.connection.clone(),
            model: s.model.clone(),
            deck_print: s.deck_print.clone(),
            brought: s.brought.clone(),
        };
        Record {
            id: r.id.clone(),
            ended: r.ended,
            seats: r.seats.iter().map(seat).collect(),
            first: r.first,
            winner: r.winner,
            what_if: r.what_if,
            kind: r.kind.clone(),
            created: r.created,
            rolled: r.first_by == ROLL,
            game: r.game,
        }
    }
}
