//! `core/ai/check/FactCheck.kt`'s stored shapes: `FactCheck.Check`, `Claim` and `Verdict`, as a conversation keeps
//! them (`AiSession.checks`). What the pass asks and how it reads an answer are R6.1b's.
//!
//! Parity lane: `ai-session`.

use crate::kotlinx_class;
use crate::kotlinx_enum;

kotlinx_enum! {
    /// `FactCheck.Verdict`.
    pub enum Verdict {
        /// `OK`.
        Ok = "OK",
        /// `WRONG`.
        Wrong = "WRONG",
        /// `UNSURE`.
        Unsure = "UNSURE",
    }
}

/// `FactCheck.FACT`.
pub const FACT: &str = "fact";

/// `FactCheck.OPINION`: advice nothing checked (F.2).
pub const OPINION: &str = "opinion";

kotlinx_class! {
    /// `FactCheck.Claim`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Claim {
        /// What was claimed.
        "claim" => pub claim: String,
        /// What the check found.
        "verdict" => pub verdict: Verdict,
        /// What it should have said.
        "correction" => pub correction: String = String::new(),
        /// What it was checked against.
        "source" => pub source: String = String::new(),
        /// [`FACT`] or [`OPINION`] (F.2).
        "kind" => pub kind: String = FACT.to_string(),
        /// False when the check ran out of steps before it reached this claim (H14).
        "checked" => pub checked: bool = true,
    }
}

kotlinx_class! {
    /// `FactCheck.Check`: the check of one answer, `turn` its place among the conversation's turns.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Check {
        /// The answer's place among the turns.
        "turn" => pub turn: i32,
        /// Each claim it made.
        "claims" => pub claims: Vec<Claim>,
        /// False when the pass ran out of steps (H14).
        "complete" => pub complete: bool = true,
    }
}
