//! `core/ai/OperatorWords.kt`: words Claude sends into one of Ai's conversations from outside the app. They are
//! Claude's, never the person's: never [`super::chat::ChatTurn::person_words`], never what "the person said" proves.
//!
//! Two marks, for two kinds of reader: `ChatTurn.by` for this build and every later one, and [`LEAD`] at the front of
//! the words for the model and for an older build.
//!
//! Parity lane: `ai-session`.

/// `OperatorWords.BY`: `ChatTurn.by` for Claude at the desk.
pub const BY: &str = "operator:claude";

/// `OperatorWords.LEAD`: at the front of Claude's words in the turn.
pub const LEAD: &str = "Claude (working for the person from outside the app): ";

/// `OperatorWords.led(words)`: led by [`LEAD`], once.
#[must_use]
pub fn led(words: &str) -> String {
    if is_led(words) { words.to_string() } else { format!("{LEAD}{words}") }
}

/// `OperatorWords.isLed(text)`: whether `text` is Claude's words, by its lead.
#[must_use]
pub fn is_led(text: &str) -> bool {
    text.starts_with(LEAD)
}
