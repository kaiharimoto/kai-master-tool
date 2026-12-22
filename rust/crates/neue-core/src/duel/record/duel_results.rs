//! `core/duel/record/DuelResults.kt`: the stored half: a finished duel ([`DuelResult`]), its seats, Ai's play, and the
//! file it lives in. `DuelResults`, which makes one and counts them, is a later slice.
//!
//! Parity lane: `ai-predict`.

use crate::duel::ai::brief;
use crate::kotlin;
use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;

/// `DuelResult.VERSION`.
pub const VERSION: i32 = 1;
/// `DuelResult.SET`: turn 1 was the table's first seat's.
pub const SET: &str = "set";
/// `DuelResult.LP`: it ended by life points.
pub const LP: &str = "lp";
/// `DuelResult.UNKNOWN`.
pub const UNKNOWN: &str = "unknown";
/// `DuelResult.AI_VS_AI`: two Ai sessions, one a seat.
pub const AI_VS_AI: &str = "ai-vs-ai";
/// `DuelResultCodec.FOLDER`.
pub const FOLDER: &str = "records";

/// `DuelResultCodec.json`.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

kotlinx_class! {
    /// `DuelResult`: a finished duel.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DuelResult {
        /// `id`.
        "id" => pub id: String = String::new(),
        /// `duel`: the duel's header id.
        "duel" => pub duel: String = String::new(),
        /// `ended`.
        "ended" => pub ended: i64 = 0,
        /// `created`.
        "created" => pub created: i64 = 0,
        /// `seats`.
        "seats" => pub seats: Vec<ResultSeat> = Vec::new(),
        /// `first`.
        "first" => pub first: i32 = 0,
        /// `firstBy`.
        "firstBy" => pub first_by: String = SET.to_string(),
        /// `rolls`.
        "rolls" => pub rolls: Vec<Vec<i32>> = Vec::new(),
        /// `rollWinner`.
        "rollWinner" => pub roll_winner: Option<i32> = None,
        /// `choseFirst`.
        "choseFirst" => pub chose_first: Option<bool> = None,
        /// `chosenBy`.
        "chosenBy" => pub chosen_by: Option<String> = None,
        /// `winner`: none when neither seat won.
        "winner" => pub winner: Option<i32> = None,
        /// `how`.
        "how" => pub how: String = LP.to_string(),
        /// `turns`.
        "turns" => pub turns: i32 = 0,
        /// `ai`.
        "ai" => pub ai: Option<AiPlay> = None,
        /// `net`.
        "net" => pub net: bool = false,
        /// `eyes`.
        "eyes" => pub eyes: Option<String> = None,
        /// `whatIf`: played on from a replay, no game of its own.
        "whatIf" => pub what_if: bool = false,
        /// `version`.
        "version" => pub version: i32 = VERSION,
        /// `kind`: none for a duel at the table.
        "kind" => pub kind: Option<String> = None,
        /// `seed`.
        "seed" => pub seed: Option<i64> = None,
        /// `forkOf`.
        "forkOf" => pub fork_of: Option<String> = None,
        /// `said`.
        "said" => pub said: Option<String> = None,
        /// `series`: the paired series it was planned in.
        "series" => pub series: Option<String> = None,
    }
}

kotlinx_class! {
    /// `ResultSeat`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ResultSeat {
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `deckName`.
        "deckName" => pub deck_name: String = String::new(),
        /// `player`.
        "player" => pub player: String = UNKNOWN.to_string(),
        /// `moves`.
        "moves" => pub moves: Map<String, i32> = Map(Vec::new()),
        /// `connection`.
        "connection" => pub connection: Option<String> = None,
        /// `model`.
        "model" => pub model: Option<String> = None,
        /// `deckPrint`.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// `noBrain`: it played without its brain.
        "noBrain" => pub no_brain: bool = false,
    }
}

kotlinx_class! {
    /// `AiPlay`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AiPlay {
        /// `seat`.
        "seat" => pub seat: i32 = 1,
        /// `knows`.
        "knows" => pub knows: String = brief::SELF.to_string(),
        /// `peeks`.
        "peeks" => pub peeks: i32 = 0,
        /// `moves`.
        "moves" => pub moves: i32 = 0,
        /// `forOther`.
        "forOther" => pub for_other: i32 = 0,
        /// `helped`.
        "helped" => pub helped: i32 = 0,
        /// `engine`.
        "engine" => pub engine: Option<String> = None,
    }
}

/// `DuelResultCodec.encode(r)`.
#[must_use]
pub fn encode(r: &DuelResult) -> String {
    kotlinx::encode(r, &JSON).unwrap_or_default()
}

/// `DuelResultCodec.decode(text)`: none when the text is not a record.
#[must_use]
pub fn decode(text: &str) -> Option<DuelResult> {
    kotlinx::decode::<DuelResult>(text, &JSON).ok().filter(|r| !kotlin::is_blank(&r.id))
}

/// `DuelResultCodec.path(id)`.
#[must_use]
pub fn path(id: &str) -> String {
    let kept: String = id
        .chars()
        .filter(|c| {
            let mut unit = [0; 2];
            matches!(c.encode_utf16(&mut unit), [one] if kotlin::is_letter_or_digit(*one)) || *c == '-' || *c == '_'
        })
        .collect();
    format!("{FOLDER}/{}.json", if kotlin::is_blank(&kept) { "duel" } else { &kept })
}
