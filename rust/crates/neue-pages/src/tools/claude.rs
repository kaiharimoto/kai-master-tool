//! Ai's word to Claude at the desk (`AiClaudeTools.kt`). Ai gives a kind and its words, and nothing else: who spoke, what it had
//! read from outside the app, its thread, the deck and the model are the app's code's ([`crate::ai::claude`]) and the
//! operator's.
//!
//! Only the panel's own run of a conversation Claude opened speaks, and only while its calls carry that conversation
//! ([`super::Caller::claude_line`]): never an agent, a study's step, a helper, a seat at a table or Claude itself, and never
//! on what the screen shows.

use neue_core::ai::claude_tools::{KINDS, TELL, WORDS};
use neue_core::ai::{ai_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, away};
use crate::ai::claude;
use crate::operator;

/// Ai's word to Claude.
pub(super) struct Claude;

impl Group for Claude {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, input: &Object) -> Option<Reply> {
        (name == TELL).then(|| tell(desk, input).unwrap_or_else(|why| Answer::fail(why).into()))
    }
}

fn tell(desk: &mut Desk<'_>, input: &Object) -> Result<Reply, String> {
    let caller = desk.caller;
    if caller.agent.is_some() || caller.study.is_some() {
        return Err("Only the conversation Claude opened messages Claude: say it in your report.".to_string());
    }
    let line = caller.claude_line.as_ref();
    let line = line.ok_or("Only a conversation Claude opened, in its own run, messages Claude.")?;
    let session = desk.talk.session.as_ref().filter(|s| s.id == *line);
    let session = session.ok_or("This run's conversation is not open any more: nothing was sent.")?;
    if let Some(why) = ai_tools::barred_why(&session.mode, TELL) {
        return Err(why);
    }
    let kind = tool_spec::string(input, "kind").map(|kind| kotlin::lowercase(kotlin::trim(kind)));
    let kind = kind.filter(|kind| KINDS.contains(&kind.as_str()));
    let kind = kind.ok_or_else(|| format!("kind is one of {}.", KINDS.join(", ")))?;
    let words = tool_spec::string(input, "words").map(kotlin::trim).filter(|words| !words.is_empty());
    let words = words.ok_or("Say something: words is empty.")?;
    if i32::try_from(kotlin::length(words)).is_ok_and(|long| long > WORDS) {
        return Err(format!("At most {WORDS} characters: Claude reads the run itself for the rest."));
    }
    let claude = operator::desk(desk.app).ok_or("Claude at your desk is not here, so nobody would read it.")?;
    let word = claude::word(desk.app, session, &format!("ai_{kind}"), words, 0);
    // The rest of its envelope is read from files, and what is kept of it written to one.
    Ok(away(desk.app, "ai-tells-claude", move || {
        let said = claude.ai_says(word);
        Answer { content: said.text, summary: said.summary, is_error: !said.sent, ..Answer::default() }
    }))
}
