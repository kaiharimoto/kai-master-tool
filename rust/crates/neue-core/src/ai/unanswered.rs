//! `core/ai/Unanswered.kt`: what is said under a conversation the app ended in the middle of (LATER 36): the question stands there, or
//! some steps toward its answer, and nothing is on its way any more. It is worked out from the turns alone; nothing is stored, and
//! nothing asks again.

use super::chat::{
    ChatTurn, MODE_CHAT, MODE_EFFECTS, MODE_PRESENT, MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_RESTYLE,
    MODE_RUBRIC, MODE_SEMINAR, MODE_STUDY, MODE_TUNE, MODE_WORLD, MODE_WRITE, Role,
};

/// `NONE`.
pub const NONE: &str = "No answer came to this, and none will. Send it again to ask.";
/// `BROKE_OFF`.
pub const BROKE_OFF: &str = "The answer broke off here. Say \u{201c}go on\u{201d} to have the rest.";

/// `TALKS`: the conversations somebody has with Ai: never a study's step, a seat, the duel's own, an agent's or Heavy Swarm's.
const TALKS: [&str; 13] = [
    MODE_CHAT,
    MODE_TUNE,
    MODE_STUDY,
    MODE_PRINCIPLES,
    MODE_PROFILE,
    MODE_REFACTOR,
    MODE_WRITE,
    MODE_PRESENT,
    MODE_RESTYLE,
    MODE_WORLD,
    MODE_RUBRIC,
    MODE_EFFECTS,
    MODE_SEMINAR,
];

/// `words(turns, mode, opened)`: what is said under `turns` of a conversation in `mode`, or none. `opened` is when this app was opened:
/// where any turn from the question on was written since, this run has it: its answer is on its way, was stopped by the person, or
/// failed and said so. So nothing is ever said between two steps of an answer.
#[must_use]
pub fn words(turns: &[ChatTurn], mode: &str, opened: i64) -> Option<&'static str> {
    if !TALKS.contains(&mode) {
        return None;
    }
    // Whose words it was to answer: the person's alone. Claude's, a schedule's, the app's own are answered to somebody else, and
    // context by itself (a correction the fact-check asks for) comes after an answer.
    let at = turns.iter().rposition(|t| t.role == Role::User && !t.is_tool_results())?;
    let (asked, last) = (&turns[at], turns.last()?);
    if !asked.by.is_empty() || (asked.person_words().is_empty() && asked.images().is_empty()) {
        return None;
    }
    if turns[at..].iter().any(|t| t.at >= opened) {
        return None;
    }
    let steps = last.is_tool_results() || (last.role == Role::Assistant && !last.tool_uses().is_empty());
    if last.role == Role::Assistant && !steps {
        return None;
    }
    // In a run the app began with a brief of its own, that brief is nobody's to send again.
    Some(if steps || mode != MODE_CHAT { BROKE_OFF } else { NONE })
}
