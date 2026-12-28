//! `core/duel/ai/AiCue.kt`: what the foot of the duel's log offers Ai, which a typed line may say ([`AiCue`]), and which
//! one stands for a table ([`primary`]).
//!
//! Parity lanes: `duel-command`, `duel-brief`.

/// `AiCue.BY`: `ChatTurn.by` of a cue the duel hands Ai (B62): the app's words, a button's or a watch's, never the person's. What
/// the person typed or said at the table is theirs, and carries none.
pub const BY: &str = "app:duel";

/// `AiCue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCue {
    /// Go on without Ai's answer.
    DontWait,
    /// Ai is answering something else: Stop is the only button.
    Busy,
    /// The person has responded on the table.
    Done,
    /// The person lets Ai's link resolve.
    NoResponse,
    /// Priority passes to Ai.
    Pass,
    /// Ai's move.
    YourMove,
}

/// What [`primary`] is asked of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Standing {
    /// `waiting`: a move of the person's waits on Ai's answer.
    pub waiting: bool,
    /// `running`: Ai is working.
    pub running: bool,
    /// `responding`: the person is responding on the table.
    pub responding: bool,
    /// `topSeat`: whose the chain's newest link is.
    pub top_seat: Option<i32>,
    /// `aiSeat`.
    pub ai_seat: i32,
    /// `solo`.
    pub solo: bool,
}

/// `AiCue.primary(…)`: the one cue the foot of the log leads with.
#[must_use]
pub fn primary(at: Standing) -> AiCue {
    if at.waiting {
        AiCue::DontWait
    } else if at.running {
        AiCue::Busy
    } else if at.responding {
        AiCue::Done
    } else {
        match at.top_seat {
            Some(top) if !at.solo && top == at.ai_seat => AiCue::NoResponse,
            Some(_) if !at.solo => AiCue::Pass,
            _ => AiCue::YourMove,
        }
    }
}
