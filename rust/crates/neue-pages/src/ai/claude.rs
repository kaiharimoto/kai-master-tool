//! Turns between Claude and Ai (`AiClaudeTurns.kt`), and what the window knows of a word of Ai's to Claude
//! (`claudeEnvelope`).
//!
//! Claude's words go into the conversation marked as Claude's, never the person's and never evidence, and Ai answers under the
//! person's own settings, never in the person's name. One speaks at a time: nothing is queued, and the person speaking there
//! closes Claude's thread. The turn is written first and answered second ([`says`], [`answers`]): between the two the
//! operator writes down that the turn waits to be read, before Ai's answer can be read anywhere.

use neue_core::ai::chat::{AiSession, ChatTurn, Role};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::operator_words;
use neue_core::kotlin;
use neue_core::operator::claude_channel;
use neue_core::operator::operator_inbox::{AI_FROM, AI_REPLY, InboxMessage};

use super::AiState;
use crate::operator::{self, Ended, Word};
use crate::shell::App;
use crate::tools::Host;

/// `REPLY_HEAD`: how much of an answer the reply carries; the rest is read from the conversation's file.
const REPLY_HEAD: usize = 480;

/// A turn of Claude's, written and not answered yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// The conversation it is in.
    pub conversation: String,
    /// When it was said, by which its answer names it.
    pub at: i64,
    /// Whether the conversation was begun for it.
    pub begun: bool,
}

/// What Claude would speak in now.
#[derive(Debug, Clone, PartialEq)]
pub struct Open {
    /// Whether Ai answers in the panel.
    pub running: bool,
    /// The conversation there, by its id, and what an answer of Ai's in it would be sent as.
    pub conversation: Option<(String, Word)>,
}

/// The conversation in the panel, as Claude finds it.
#[must_use]
pub fn open(app: &App) -> Open {
    let Some(ai) = app.held::<AiState>() else { return Open { running: false, conversation: None } };
    let conversation = ai.session().map(|s| (s.id.clone(), word(app, s, AI_REPLY, "", 0)));
    Open { running: ai.running(), conversation }
}

/// `claudeSays(words, fresh)`: Claude's words written in the panel's conversation, or in a new one; none when they were not: Ai
/// answers, or has no connection. No answer begins yet.
pub fn says(app: &mut App, words: &str, fresh: bool) -> Option<Turn> {
    app.with(|ai: &mut AiState, app| ai.claude_says(app, words, fresh))
}

/// `answerClaude(conversation)`: Ai's answer to the turn just written there begun.
///
/// # Errors
///
/// It was not, and why: the person spoke first, a run began, or its connection could not be opened.
pub fn answers(app: &mut App, conversation: &str) -> Result<(), String> {
    app.with(|ai: &mut AiState, app| ai.answers_claude(app, conversation))
}

/// `claudeEnvelope(session, kind, words, replyTo)`, as much of it as the window knows. What the conversation read from outside,
/// what of its was kept and what Ai's runs used are in files, and the operator's to add.
pub(crate) fn word(app: &App, session: &AiSession, kind: &str, words: &str, reply_to: i64) -> Word {
    let own = app.builder.deck_id.as_ref();
    let deck = session.deck_id.as_ref().or(own);
    let print = deck.filter(|deck| Some(*deck) == own).map_or_else(String::new, |_| {
        let find = |id| app.builder.cards.by_id(id);
        ledger::fingerprint(&app.builder.deck, Some(&find))
    });
    let (thread, claude_turns) = claude_channel::thread(&session.id, &session.turns);
    let talk = app.held::<Host>().map(|host| &host.talk);
    let chosen = app.settings().ai.connection();
    let connection = talk.and_then(|talk| talk.run_connection.as_ref()).or(chosen);
    let some = |s: &str| Some(s.to_string()).filter(|s| !kotlin::is_blank(s));
    let model = connection.map_or_else(String::new, |on| {
        let served = talk.and_then(|talk| talk.served.as_ref()).filter(|(id, _)| *id == on.id);
        let model = served.and_then(|(_, model)| some(model)).or_else(|| some(&on.model));
        let name = some(&on.label).unwrap_or_else(|| on.provider.clone());
        std::iter::once(name).chain(model).collect::<Vec<_>>().join(" \u{b7} ")
    });
    let message = InboxMessage {
        about: vec![format!("crew:{}", session.id)],
        from: format!("{AI_FROM}{}/{ROOT}", session.id),
        thread,
        deck: deck.cloned().unwrap_or_default(),
        print,
        model,
        reply_to,
        // Whether Claude opened this thread.
        opened: claude_channel::claude_opened(&session.turns),
        ..InboxMessage::new(0, 0, kind, words)
    };
    Word { message, claude_turns: i32::try_from(claude_turns).unwrap_or(i32::MAX) }
}

/// `replyToClaude(runSession, stopped, why)`: a run in `conversation` has ended. If it answered a turn of Claude's, the answer
/// goes back: its first words and where the whole of it is, or why there was none. `session` is the conversation as the run left
/// it; none when it cannot be read.
pub(super) fn ended(app: &App, conversation: &str, session: Option<&AiSession>, stopped: bool, why: Option<&str>) {
    let Some(claude) = operator::desk(app) else { return };
    let how = session.map_or(Ended::Unread, |s| {
        reply(app, s, stopped, why).map_or(Ended::Spoken, |word| Ended::Answered(Box::new(word)))
    });
    claude.ran(conversation, how);
}

/// None when the last words there are not Claude's.
fn reply(app: &App, s: &AiSession, stopped: bool, why: Option<&str>) -> Option<Word> {
    let spoken = |t: &ChatTurn| t.role == Role::User && !t.is_tool_results() && !kotlin::is_blank(&t.text());
    let asked = s.turns.iter().rposition(spoken)?;
    let turn = Some(&s.turns[asked]).filter(|turn| turn.by == operator_words::BY)?;
    let mut answers = s.turns[asked + 1..].iter().filter(|t| t.role == Role::Assistant).map(ChatTurn::text);
    let answer = answers.rfind(|text| !kotlin::is_blank(text)).unwrap_or_default();
    let answer = kotlin::trim(&answer);
    let long = kotlin::length(answer);
    let words = if answer.is_empty() {
        if stopped {
            "(Stopped before it answered.)".to_string()
        } else {
            format!("(No answer{}.)", why.map(|why| format!(": {why}")).unwrap_or_default())
        }
    } else if long <= REPLY_HEAD {
        answer.to_string()
    } else {
        let head = operator::short(answer, REPLY_HEAD);
        let file = format!("ai/sessions/{}.json", ai_memory::safe_id(&s.id));
        format!("{} \u{2026} ({long} characters in all: desk_read {file})", kotlin::trim_end(&head))
    };
    Some(word(app, s, AI_REPLY, &words, turn.at))
}

/// `personSpoke(current)`: the person speaks in `current`; where Claude had spoken since their last words, its thread there is
/// closed, and Claude is told so.
pub(super) fn person_spoke(app: &App, current: &AiSession) {
    if claude_channel::thread(&current.id, &current.turns).1 > 0
        && let Some(claude) = operator::desk(app)
    {
        claude.person_spoke(&current.id);
    }
}
