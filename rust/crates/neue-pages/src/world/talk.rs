//! The World's side of Ai: the conversation held here, as Thoughts shows it, and the one door its questions go out by. Who
//! answers, and with what, is the assistant's own business (R7.8): it fills [`Talk`] as it works and answers [`WorldAi`].

use neue_core::ai::chat::{AiSession, WORLD_MODES};
use neue_core::kotlin;
use neue_core::world::desk::avatar_status::AiNow;

use super::Worlds;

/// Ai's conversation as it stands.
#[derive(Default)]
pub struct Talk {
    /// The conversation Ai has open, whatever it is about.
    pub session: Option<AiSession>,
    /// It is at work on an answer.
    pub running: bool,
    /// What it has done since its last turn was kept: in words, and whether it failed.
    pub activity: Vec<(String, bool)>,
    /// What it is thinking, as it comes.
    pub reasoning: String,
    /// And what it is saying.
    pub streaming: String,
    /// What its avatar says of it, wherever it is at work.
    pub now: AiNow,
}

impl Talk {
    /// The conversation, when it is one of the World's.
    pub fn here(&self) -> Option<&AiSession> {
        self.session.as_ref().filter(|s| WORLD_MODES.contains(&s.mode.as_str()))
    }

    /// Whether it is at work here.
    pub fn live(&self) -> bool {
        self.running && self.here().is_some()
    }
}

/// Who answers what is asked in the World.
pub trait WorldAi {
    /// Asks `words`; `fresh` in a conversation of its own.
    fn ask(&mut self, words: &str, fresh: bool);
    /// Puts the conversation away for another.
    fn new_topic(&mut self);
}

impl Worlds {
    /// `askAi`, `askInWorld`: a question for Ai about the world open. Whether there was anybody to ask.
    pub fn ask_ai(&mut self, question: &str, fresh: bool) -> bool {
        let q = kotlin::trim(question);
        let Some(ai) = self.ai.as_mut().filter(|_| !q.is_empty()) else { return false };
        let words = match &self.open {
            Some(w) => format!("In Ai World, in the world \u{201c}{}\u{201d}: {q}", w.title),
            None => format!("{q} (in Ai World)"),
        };
        let on = self.talk.session.as_ref().is_some_and(|s| s.mode == neue_core::ai::chat::MODE_WORLD);
        ai.ask(&words, fresh || !on || self.talk.running);
        true
    }
}
