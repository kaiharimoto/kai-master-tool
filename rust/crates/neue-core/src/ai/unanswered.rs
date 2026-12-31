//! `core/ai/Unanswered.kt`: what is said under a conversation the app ended in the middle of (LATER 36): the question stands there, or
//! some steps toward its answer, and nothing is on its way any more. It is worked out from the turns alone; nothing is stored, and
//! nothing asks again but the person's press.

use super::agent_loop::{ended_by_hand, ended_there};
use super::chat::{
    ChatTurn, MODE_CHAT, MODE_EFFECTS, MODE_PRESENT, MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_RESTYLE,
    MODE_RUBRIC, MODE_SEMINAR, MODE_STUDY, MODE_TUNE, MODE_WORLD, MODE_WRITE, Role,
};
use crate::sync::sync::SyncState;

/// `NONE`.
pub const NONE: &str = "No answer came to this, and none will.";
/// `BROKE_OFF`.
pub const BROKE_OFF: &str = "The answer broke off here.";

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
    // Ended in the middle of a call by the model, a refusal's for one, or by the person's Stop: there is no rest of it.
    // Where one call of the step had its result and the next was never begun, the app went between the two, and there is a rest.
    let results = last.tool_results();
    if results.iter().any(|r| ended_by_hand(r)) || !results.is_empty() && results.iter().all(|r| ended_there(r)) {
        return None;
    }
    let steps = last.is_tool_results() || (last.role == Role::Assistant && !last.tool_uses().is_empty());
    if last.role == Role::Assistant && !steps {
        return None;
    }
    // In a run the app began with a brief of its own, that brief is nobody's to send again.
    Some(if steps || mode != MODE_CHAT { BROKE_OFF } else { NONE })
}

/// Some drives keep a file's time in steps of two seconds, and a version's time is its file's.
const STEP_MS: i64 = 2_000;

/// `elsewhere(agreed, path, changed)`: whether another device wrote what is kept at `path`, as sync `agreed` it: that one may still be
/// at work on the answer, and says it itself where it is true. Changed here since (`changed`, by the conversation's own word), it is
/// this device's again.
#[must_use]
pub fn elsewhere(agreed: &SyncState, path: &str, changed: i64) -> bool {
    agreed.items.0.iter().find(|(known, _)| known == path).is_some_and(|(_, wrote)| {
        !wrote.deleted
            && !wrote.device.is_empty()
            && wrote.device != agreed.device
            && changed <= wrote.at.saturating_add(STEP_MS)
    })
}
