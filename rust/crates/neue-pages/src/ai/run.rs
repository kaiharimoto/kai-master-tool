//! Where a run of Ai's meets the panel. The run asks the model, runs its tools and keeps the conversation as it goes, on a
//! thread of its own; the panel begins it, draws what it is told, and answers what it is asked. It is told nothing of the
//! page and the page nothing of the provider, so either is tested against a made-up other.

use std::sync::Arc;

use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::AiSession;
use neue_core::ai::queued::Queued;
use neue_core::model::card::CardId;
use neue_core::stored::generated::{AiConnection, AiPrefs};

use crate::shell::Waker;

/// What a run is begun with.
pub struct Begin {
    /// The conversation, the person's message its last turn.
    pub session: AiSession,
    /// The connection it is asked on, to its end: another chosen meanwhile is for the next.
    pub connection: AiConnection,
    /// The settings as they stand now: how hard it thinks, what it may do, whether it may read the web.
    pub prefs: AiPrefs,
    /// The messages waiting for its next step.
    pub inbox: Arc<dyn Inbox>,
    /// Called, from any thread, when [`Run::next`] has something.
    pub waker: Waker,
}

/// The messages the person sent while the run works (`AgentLoop`'s inbox).
pub trait Inbox: Send + Sync {
    /// Those that may be read at this step, taken off the queue: from the front, up to the first with pictures. Called from
    /// the run's own thread, between its steps, and never after [`Run::stop`] has returned.
    fn take(&self) -> Vec<Queued>;
}

/// Something the run waits on the person for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// Whether to do it (`Confirm`).
    Confirm {
        /// What, in a line.
        title: String,
        /// What it would do.
        detail: String,
        /// The word for doing it.
        action: String,
    },
    /// A question of Ai's (`ask_user`).
    Question {
        /// The question.
        question: String,
        /// Its answers to choose from.
        options: Vec<String>,
        /// Whether more than one may be chosen.
        multiple: bool,
        /// The cards it is about.
        cards: Vec<CardId>,
        /// What Ai understood so far.
        heard: Vec<String>,
    },
}

/// The person's answer to an [`Asked`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// To a [`Asked::Confirm`].
    Confirmed(bool),
    /// To a [`Asked::Question`], in words.
    Said(String),
}

/// Why a run ended short.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// In words, for the person.
    pub message: String,
    /// Whether the login or the key is what is wrong.
    pub auth: bool,
}

/// What a run tells the panel, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// Something happened. The words, the thinking and the steps shown live are gone from the screen at
    /// [`AgentEvent::Appended`]: the turn that has them is in the next [`Told::Session`].
    Event(AgentEvent),
    /// The conversation, whole and kept, each time it changed. The panel's turns come from here alone.
    Session(Box<AiSession>),
    /// It waits on the person: one at a time, the next once this is answered.
    Asks {
        /// Which, for [`Run::answer`].
        id: u64,
        /// What.
        what: Asked,
    },
    /// The last of a run that was not stopped, after its last [`Told::Session`].
    Over {
        /// What went wrong, when it did.
        problem: Option<Problem>,
        /// Whether it stopped at its cap of rounds.
        out_of_steps: bool,
    },
}

/// Ai at work: one run at a time. Dropped, it stops.
pub trait Run {
    /// Begins one.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words; the person's message is still the panel's to keep.
    fn begin(&mut self, begin: Begin) -> Result<(), String>;

    /// What it has told since, the oldest first; none when there is nothing. It never waits.
    fn next(&mut self) -> Option<Told>;

    /// The person's answer to the ask called `id`; to one that is gone, nothing.
    fn answer(&mut self, id: u64, answer: Answer);

    /// Stops it, at once: the conversation as it was left, the words so far and a result for every tool asked for; none when
    /// nothing ran. [`Run::next`] gives nothing more of it, and what it asked is withdrawn.
    fn stop(&mut self) -> Option<AiSession>;

    /// Forget everything (`forgetSaves`): once this returns, no conversation still waiting to be kept is written any more.
    fn forget(&mut self);

    /// The tool results of the turns before `turn` are sent cut short from now on (`clearToolResults`), and the conversation
    /// kept so: while it runs it alone may change it. Whether it runs.
    fn clear_results(&mut self, turn: i32) -> bool;

    /// Whether the connection it runs on reads the queue at its next step; one that does not is sent it at the end.
    fn reads_queue(&self) -> bool;
}
