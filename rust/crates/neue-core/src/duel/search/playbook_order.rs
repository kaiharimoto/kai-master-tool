//! `core/duel/search/PlaybookOrder.kt`, borrowed: only [`LineHint`], a playbook's line as the search reads it. The move
//! order made of them is the table's slice.
//!
//! Parity lane: `ai-playbook`.

/// `LineHint`: the cards a hand must hold to start a line and the cards its steps play, in order, by canonical
/// passcode; sure when a run proved it, never because a model said so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineHint {
    /// The cards the hand must hold.
    pub needs: Vec<i32>,
    /// The cards its steps play, in order.
    pub cards: Vec<i32>,
    /// Whether a run proved it.
    pub sure: bool,
}
