//! A conversation read back once it is over, for what will still matter (`AiState.reflect`): when it is worth one, and what the
//! model is asked. Quiet, with the memory tools alone; no skill is written, for a skill changes how a whole kind of work is
//! done and is written where the person sees it.

use crate::ai::chat::{AiSession, ChatTurn, MODE_CHAT, Part, Role};
use crate::ai::check::fact_check;
use crate::ai::crew::{schedules, taint};
use crate::ai::{take, take_last};

/// `REFLECT_AFTER`: how many messages of the person's a conversation needs before it is read back.
pub const AFTER: usize = 4;
/// `maxSteps`: its rounds.
pub const STEPS: usize = 6;
/// The tools it is given.
pub const TOOLS: [&str; 2] = ["memory", "memory_read"];

/// The most of a message that is read back, and of the conversation.
const MESSAGE: usize = 1_208;
const CONVERSATION: usize = 16_000;

/// Whether the person said something in `turn`, or put a picture in it: never where another spoke, nor where the app alone did.
fn persons(turn: &ChatTurn) -> bool {
    let pictured = !turn.is_tool_results() && turn.parts.iter().any(|p| matches!(p, Part::Image(_)));
    turn.role == Role::User && turn.by.is_empty() && (pictured || !turn.person_words().is_empty())
}

/// `unreflected`: the person's own messages since it was last read back. What Claude at the desk, a schedule or the app itself wrote
/// there is none of theirs.
#[must_use]
pub fn unread(session: &AiSession) -> usize {
    fresh(session).filter(|t| persons(t)).count()
}

/// Whether `session` is a conversation long enough to teach something.
#[must_use]
pub fn due(session: &AiSession) -> bool {
    session.mode == MODE_CHAT && unread(session) >= AFTER
}

/// The tools an agent's report comes back through.
pub(super) const REPORTS: [&str; 4] = ["agent_wait", "agent_inbox", "consult", "delegate"];

/// `readOutside`: whether `session` holds something read from outside the app: by one of its tools, or by the provider on its own
/// side; and, where no record of this device's says what its helpers read (`recorded` false), by any of them. Such a one is not
/// read back by itself.
#[must_use]
pub fn read_outside(session: &AiSession, recorded: bool) -> bool {
    // A scheduled run's report is all that its conversation holds of what its agent read, on whichever device it is gone on with.
    schedules::is_run(session)
        || session.turns.iter().flat_map(|turn| &turn.parts).any(|part| match part {
            Part::ToolUse(call) => {
                taint::reads_outside(&call.name) || (!recorded && REPORTS.contains(&call.name.as_str()))
            }
            Part::Context(said) => !recorded && said.text.starts_with(fact_check::CORRECTS),
            Part::Activity(seen) => taint::provider_reads(&seen.name),
            _ => false,
        })
}

fn fresh(session: &AiSession) -> impl Iterator<Item = &ChatTurn> {
    session.turns.iter().skip(usize::try_from(session.reflected).unwrap_or(0))
}

/// What the model is asked: what was said since it was last read back, and what to keep of it. The person's words wherever they
/// are, queued ones too, and never another's to Ai as theirs.
#[must_use]
pub fn ask(session: &AiSession, name: &str) -> String {
    let said: Vec<String> = fresh(session)
        .filter(|t| t.by.is_empty() && (t.role != Role::User || persons(t)))
        .map(|t| {
            let line = if t.role == Role::User {
                format!("Person: {}", t.person_text())
            } else {
                format!("{name}: {}", t.text())
            };
            take(&line, MESSAGE)
        })
        .collect();
    let transcript = take_last(&said.join("\n"), CONVERSATION);
    format!(
        "Our conversation just ended. Here it is:\n\n{transcript}\n\nSave to memory what will still matter next week about the \
         person or about doing this job for them (memory tool; replace what changed rather than adding duplicates). If you worked \
         out a repeatable procedure, note it in your own notes (memory scope agent) in a line or two; skills are not written here. \
         If nothing is worth keeping, do nothing. Then answer in one word: done."
    )
}

/// What a tool it was not given answers.
#[must_use]
pub fn refusal(tool: &str) -> String {
    format!("{tool} is not used after a conversation: only memory.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::chat::{Context, Image};

    fn talk(messages: usize) -> AiSession {
        let mut session = AiSession::new("a");
        session.mode = MODE_CHAT.to_string();
        for i in 0..messages {
            session.turns.push(ChatTurn::user(&format!("Message {i}."), Some("A page in view."), 0, Vec::new()));
        }
        session
    }

    #[test]
    fn a_short_one_another_mode_and_one_read_back_already_are_let_be() {
        assert!(!due(&talk(3)) && due(&talk(4)));
        assert!(!due(&AiSession { mode: "duel".into(), ..talk(9) }));
        assert!(!due(&AiSession { reflected: 6, ..talk(9) }));
        assert!(due(&AiSession { reflected: 5, ..talk(9) }));
    }

    #[test]
    fn only_the_persons_own_messages_are_counted() {
        let mut session = talk(4);
        session.turns[1].by = "claude".into();
        assert_eq!((unread(&session), due(&session)), (3, false), "one of Claude's");
        let context = |text: &str| Part::Context(Context { text: text.into() });
        session.turns[1] =
            ChatTurn { parts: vec![context("What was wrong in the answer.")], ..talk(1).turns.remove(0) };
        assert_eq!(unread(&session), 3, "one of the app's");
        assert!(!ask(&session, "Ai").contains("Person: \n"));
        let image = Image { file: "one.png".into(), mime: "image/png".into(), width: 1, height: 1, data: None };
        session.turns[1].parts = vec![Part::Image(image)];
        assert_eq!(unread(&session), 4, "a picture of theirs");
        session.turns[1].by = "claude".into();
        assert_eq!(unread(&session), 3, "one of Claude's");
        session.turns.push(ChatTurn::user("Message 4.", None, 0, Vec::new()));
        assert!(due(&session));
    }

    #[test]
    fn it_reads_the_persons_words_and_never_anothers_as_theirs() {
        let mut session = talk(5);
        session.reflected = 1;
        session.turns[2].by = "claude".into();
        let ask = ask(&session, "Ai");
        assert!(ask.contains("Person: Message 1.\nPerson: Message 3.\nPerson: Message 4.\n\nSave to memory"), "{ask}");
        assert!(
            !ask.contains("Message 0.") && !ask.contains("Message 2.") && !ask.contains("A page in view."),
            "{ask}"
        );
    }
}
