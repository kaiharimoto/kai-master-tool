//! A night that may only read (`docs/IMPROVEMENTS.md` 123): it writes nothing that could be counted, so what counts is what it read. It
//! goes on while that is new, whatever its plan says, within the bounds of [`super::crew_carry_on`]. Kotlin ends one at its fourth answer.

use std::collections::{HashMap, HashSet};

use super::crew_carry_on::{self, CUES_MAX, Ended, Memo, Next};
use crate::ai::chat::ChatTurn;
use crate::ai::{ai_tools, tool_tiers};
use crate::json;

/// How much was read in `conversations`, the root's and its agents', each thing once: neither the same question asked again nor the same
/// answer to another one is anything new. What agents say to each other is not read, and an error is nothing.
#[must_use]
pub fn read(conversations: &[&[ChatTurn]]) -> i64 {
    let talk = tool_tiers::conversation();
    let (mut asked, mut answered) = (HashSet::new(), HashSet::new());
    for turns in conversations {
        let calls: HashMap<&str, _> =
            turns.iter().flat_map(ChatTurn::tool_uses).map(|call| (call.id.as_str(), call)).collect();
        for result in turns.iter().flat_map(ChatTurn::tool_results).filter(|r| !r.is_error) {
            let Some(call) = calls.get(result.id.as_str()) else { continue };
            let Some(spec) = ai_tools::named(&call.name).filter(|spec| !talk.contains(&spec.name)) else { continue };
            asked.insert(format!("{} {}", spec.name, json::to_text(&json::Element::Object(call.input.clone()))));
            answered.insert(result.content.as_str());
        }
    }
    i64::try_from(asked.len().min(answered.len())).unwrap_or(i64::MAX)
}

/// What follows an answer of its root's, `read` of all it read so far: as [`crew_carry_on::next`], but that a plan all ticked is no end of a
/// night whose last piece of work read something new.
#[must_use]
pub fn next(parts: &[String], plan: &[String], ended: Ended, read: i64, memo: Memo) -> Next {
    let decided = crew_carry_on::next(parts, plan, ended, read, memo, (false, true));
    let done = matches!(&decided, Next::End { reason, .. } if reason == crew_carry_on::DONE);
    if !done || read <= memo.changes.max(0) || memo.cues >= CUES_MAX {
        return decided;
    }
    let words = "Your plan is marked done, your time is not up, and what you read last was new. Set out with todo_write what it leaves open and what is still worth reading, and carry on. Where nothing is, answer with what you found.";
    let memo = Memo { cues: memo.cues.saturating_add(1), unchanged: 0, changes: read };
    Next::Cue { words: crew_carry_on::lead(words), memo }
}
