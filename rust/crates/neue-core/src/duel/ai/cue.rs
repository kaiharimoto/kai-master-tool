//! `core/duel/ai/AiCue.kt`: what the foot of the duel's log offers Ai, which a typed line may say ([`AiCue`]). Which one
//! stands for a table (`primary`) is the page's, a later slice.
//!
//! Parity lane: `duel-command`.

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
