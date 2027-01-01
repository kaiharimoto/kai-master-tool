//! Where a run of Ai's meets the panel. The run asks the model, runs its tools and keeps the conversation as it goes, on a
//! thread of its own; the panel begins it, draws what it is told, and answers what it is asked. It is told nothing of the
//! page and the page nothing of the provider, so either is tested against a made-up other.

use std::sync::Arc;

use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::AiSession;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};

pub use neue_core::ai::asked::Asked;

use crate::shell::Waker;
use crate::tools::Calls;

/// What a run is begun with.
pub struct Begin {
    /// The conversation, the person's message its last turn.
    pub session: AiSession,
    /// The connection it is asked on, to its end: another chosen meanwhile is for the next.
    pub connection: AiConnection,
    /// The settings as they stand now: how hard it thinks, what it may do, whether it may read the web.
    pub prefs: AiPrefs,
    /// What the app runs on, as its instructions say it: `desktop`, `tablet` or `phone`.
    pub device: &'static str,
    /// How strong it plays at the duel's table (`DuelPrefs.aiStrength`).
    pub strength: String,
    /// What is in view, by name: of its own notes, those about it are the first its instructions hold.
    pub names: Vec<String>,
    /// What it is to do.
    pub work: Work,
    /// Every tool there is here; which are offered is the run's to work out.
    pub tools: Vec<ToolSpec>,
    /// The way to them, which are answered on the window's thread.
    pub calls: Calls,
    /// The messages waiting for its next step.
    pub inbox: Arc<dyn Inbox>,
    /// Called, from any thread, when [`Run::next`] has something.
    pub waker: Waker,
}

/// What a check of the last answer is begun with ([`Run::check`]).
pub struct Checking {
    /// The conversation as the answer left it.
    pub session: AiSession,
    /// The connection now in use.
    pub connection: AiConnection,
    /// The settings as they stand.
    pub prefs: AiPrefs,
    /// Every tool there is here; the checker is offered those that look.
    pub tools: Vec<ToolSpec>,
    /// The way to them.
    pub calls: Calls,
    /// The cards, for the text of those it names.
    pub cards: Arc<CardIndex>,
    /// At the duel's table, whether it answers the person's own words: a cue's answer is Ai's play.
    pub asked: bool,
    /// Called when [`Run::checked`] has something.
    pub waker: Waker,
}

/// What came of a check ([`Run::checked`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Checked {
    /// Nothing is begun.
    Nothing,
    /// It is at it.
    Waits,
    /// It is over, with nothing to show.
    Over,
    /// The conversation with the check under its answer, kept; and, where a claim was wrong, with the turn that asks for a
    /// correction, for a run of [`Work::Correction`].
    Done(Box<AiSession>, Option<Box<AiSession>>),
}

/// What a run is to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Work {
    /// The conversation's last message answered.
    #[default]
    Answer,
    /// What a check found wrong put right, briefly, in a reply of its own.
    Correction,
    /// `compactNow(focus)`: its start summed up, all but the last few exchanges, keeping what the person named.
    Summary(Option<String>),
    /// `startFresh()`: all of it summed up for a new conversation, told as [`Told::Summed`].
    Fresh,
}

impl Work {
    /// Whether what comes of it is a reply in the conversation.
    #[must_use]
    pub fn speaks(&self) -> bool {
        matches!(self, Work::Answer | Work::Correction)
    }
}

/// The messages the person sent while the run works (`AgentLoop`'s inbox).
pub trait Inbox: Send + Sync {
    /// Those that may be read at this step, taken off the queue: from the front, up to the first with pictures. Called from
    /// the run's own thread, between its steps, and never after [`Run::stop`] has returned.
    fn take(&self) -> Vec<Queued>;

    /// Whether anything is on it that is not in the conversation yet.
    fn waits(&self) -> bool {
        false
    }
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
    /// What a conversation asked for [`Work::Fresh`] comes to; none when it could not be summed up.
    Summed(Option<String>),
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
    /// Another of its kind, that may work beside this one; none where there is but one.
    fn another(&self) -> Option<Box<dyn Run>> {
        None
    }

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

    /// The app closes: the answer under way let go of as it stands, and whatever is still on its way to the disk waited for, a
    /// moment at most. The conversation as it was left, as by [`Run::stop`].
    fn closes(&mut self) -> Option<AiSession> {
        self.stop()
    }

    /// Forget everything (`forgetSaves`): once this returns, no conversation still waiting to be kept is written any more.
    fn forget(&mut self);

    /// The tool results of the turns before `turn` are sent cut short from now on (`clearToolResults`), and the conversation
    /// kept so: while it runs it alone may change it. Whether it runs.
    fn clear_results(&mut self, turn: i32) -> bool;

    /// A scheduled run's report put in the conversation under way, which it alone may change. Whether it runs.
    fn reported(&mut self, _words: &str, _now: i64) -> bool {
        false
    }

    /// Whether the connection it runs on reads the queue at its next step; one that does not is sent it at the end.
    fn reads_queue(&self) -> bool;

    /// `checkLastAnswer()`: a helper with a fresh mind begun on the conversation's last answer, where it is worth one: its claims
    /// against the card text, the rulings and the numbers, and at the duel's table (`asked`: it answers the person's own words)
    /// against the table and the search too. Whether one was begun.
    fn check(&mut self, _of: Checking) -> bool {
        false
    }

    /// What a check begun came to, once it has: put into `on` as it is now, the conversation on screen, or into the run under way
    /// on it, which tells of it itself. Never a word of the answer is written again.
    fn checked(&mut self, _on: Option<&AiSession>, _now: i64) -> Checked {
        Checked::Nothing
    }

    /// Whether the check begun only waits yet: a swarm's last answer is looked at once its run is over, its agents' work included.
    fn check_waits(&self) -> bool {
        false
    }

    /// The check under way let go of: nothing of it is heard any more.
    fn uncheck(&mut self) {}

    /// A conversation as it was last kept, one on its way to the disk before the file; none where whoever runs keeps none.
    fn stored(&self, _id: &str) -> Option<AiSession> {
        None
    }

    /// Whether something said in a conversation is still on its way to the disk.
    fn saving(&self, _id: &str) -> bool {
        false
    }

    /// The title of a conversation that could not be saved, and why, said once; none while they are.
    fn unkept(&mut self) -> Option<(String, String)> {
        None
    }

    /// A conversation not under way kept as it is now, after any save of it already on its way. Whether whoever runs keeps them.
    fn keeps(&self, _: &AiSession) -> bool {
        false
    }

    /// Whether a connection's model runs its own loop (a plan's command-line app), so that what the tools did is told by them and not by
    /// the run.
    fn own_loop(&self, _: &AiConnection) -> bool {
        false
    }

    /// `from`'s summary begins `to`: what the one read from outside the app is the other's too (`CrewReviews.carry`). Called
    /// before `to` is answered.
    fn carries(&mut self, _from: &str, _to: &str) {}
}
