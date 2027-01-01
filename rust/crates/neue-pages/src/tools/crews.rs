//! What the policy asks of the crews (`ai/crew/Crews.kt`, `CrewReviews.kt`): under which profile one runs, what its agents
//! claimed, and what is written down of what they read and wrote. The crews run in R6.7d; until one is given, a conversation
//! has none.

use std::fmt::Debug;
use std::sync::Arc;
use std::task::Poll;

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::evidence::evidence::Source;
use neue_core::ai::playbook::playbook::{Check, Play, Playbook};
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::stored::generated::AiConnection;

use crate::shell::App;

/// An agent of a crew, whose call a tool answers (`CrewRun`).
#[derive(Debug, Clone)]
pub struct Agent {
    /// The conversation that started its crew.
    pub crew: String,
    /// Its task: "t2".
    pub task: String,
    /// What it is.
    pub role: AgentRole,
    /// The mode of the conversation that started its crew.
    pub mode: String,
    /// The connection its calls are judged on; none for a run that is no agent's.
    pub connection: Option<AiConnection>,
    /// Its own conversation so far, which proves its numbers.
    pub turns: Vec<ChatTurn>,
    /// The Heavy Swarm unit it is at work for; none for every other agent, and for a unit's that has ended.
    pub unit: Option<Arc<dyn Unit>>,
}

impl Agent {
    /// `label`: how the person is told who asks.
    pub fn label(&self) -> String {
        format!("{}, a {}", self.task, self.role.name)
    }
}

/// A Heavy Swarm unit at work (`SwarmUnit`), as the learning tools answer it: what it writes and checks goes into its draft, and it
/// reads what is kept with its own draft on top. Of a campaign, only this is within a tool's reach.
pub trait Unit: Send + Sync + Debug {
    /// `deck`: the one it studies.
    fn deck(&self) -> &str;
    /// `overlay(stored)`.
    fn overlay(&self, stored: &Playbook) -> Playbook;
    /// `saw(ids, stored)`: the entries it was shown.
    fn saw(&self, ids: &[String], stored: &Playbook);
    /// `drafted(stored, after, changed, evidence)`: its write, `after` its overlay with the write in it.
    ///
    /// # Errors
    ///
    /// It has ended, or its draft could not be written: it stands as it was.
    fn drafted(
        &self,
        stored: &Playbook,
        after: &Playbook,
        changed: &[String],
        evidence: &[Source],
    ) -> Result<(), String>;
    /// `ran(p, ok, verdict, words, check, at)`: a check that ran on its entry, `verdict` one word of what came of it.
    ///
    /// # Errors
    ///
    /// As [`Self::drafted`]'s.
    fn ran(&self, play: &Play, verdict: &str, words: &str, check: Option<Check>, at: i64) -> Result<(), String>;
    /// The chapter of the guide it writes, by its id, and the entries of the playbook it teaches, by theirs; none for a unit of the
    /// playbook's.
    fn chapter(&self) -> Option<(String, Vec<String>)>;
    /// The kept book with its own chapter on top.
    fn guide(&self, stored: &GuideBook) -> GuideBook;
    /// Its chapter written, `after` its book with the write in it.
    ///
    /// # Errors
    ///
    /// It writes anything else of the guide; and as [`Self::drafted`]'s.
    fn chaptered(&self, stored: &GuideBook, after: &GuideBook, evidence: &[Source]) -> Result<(), String>;
    /// A decision or a ruling measured, which has no check to put on it: whether it held, and what was found.
    ///
    /// # Errors
    ///
    /// As [`Self::drafted`]'s.
    fn measured(&self, play: &Play, held: bool, verdict: &str, words: &str, at: i64) -> Result<(), String>;
}

/// What a write may change, as text just before it ran: a file's name and what it said, none where there was none.
pub type Before = Vec<(String, Option<String>)>;

/// An answer that may take the person's time: asked again each time the window is woken, until it is ready.
pub type Waits<T> = Box<dyn FnMut(&mut App) -> Poll<T>>;

/// The crews, as the policy reads and writes them.
pub trait Crews {
    /// `profileOf`: what `conversation`'s crew may do, when the person started one.
    fn profile_of(&self, conversation: &str) -> Option<RunProfile>;
    /// The deck `conversation`'s swarm is about, as it was begun, and whether it is so for its root in the panel too: a night on that deck's
    /// goals. Its agents, and its root beside the panel, keep to it whatever is opened meanwhile.
    fn deck_of(&self, _conversation: &str) -> Option<(String, bool)> {
        None
    }
    /// What of the crews' is at work now, in the words a lab run is refused with (`Labs.busyNow`).
    fn at_work(&self) -> Option<&'static str> {
        None
    }
    /// `budgeted(conversation)?.beforeRootTool()`: why the crew's root may use no more tools, once its budget is known.
    fn before_root_tool(&mut self, conversation: &str) -> Waits<Option<String>>;
    /// What says that a question of `conversation`'s stood as long as it may, begun now: none where it stands as long as it takes,
    /// as in all but a run that uses its whole budget unattended.
    fn stands(&mut self, _conversation: &str) -> Option<Waits<()>> {
        None
    }
    /// What a tool's answer to `conversation`'s root is to say of a note of Claude's that waits for it, or nothing.
    fn claudes_note(&self, _conversation: &str) -> String {
        String::new()
    }
    /// `claimsOf`: what an agent and the one that started it claimed.
    fn claims_of(&self, agent: &Agent) -> Vec<Claim>;
    /// `ask`: an agent's question, with all of its detail where that was cut and else nothing, answered as its crew's profile says: none for yes, else what the agent is told.
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, detail: (&str, &str)) -> Waits<Option<String>>;
    /// `reviews.snapshot`: the files a write may change, as they are.
    ///
    /// # Errors
    ///
    /// One could not be read, in words: the tool is not run, since its write could not be undone.
    fn snapshot(&self, app: &App, tool: &str, needs: &[String]) -> Result<Before, String>;
    /// `by`'s `tool` is about to write over `before`: what stood is put down first, so that a write the app is ended in the middle of is in
    /// the review when it opens again.
    ///
    /// # Errors
    ///
    /// It could not be, in words: the tool is not run.
    fn begins_write(&mut self, _by: Wrote<'_>, _tool: &str, _before: &Before) -> Result<(), String> {
        Ok(())
    }
    /// The same call writes only now, after a wait, and `before` is what stands by now: whatever changed since it began is no write of its.
    ///
    /// # Errors
    ///
    /// As [`Self::begins_write`]'s.
    fn writes_now(&mut self, _by: Wrote<'_>, _tool: &str, _before: &Before) -> Result<(), String> {
        Ok(())
    }
    /// It was let go of before it ended: what it had written is put in the review now.
    fn cut_off(&mut self, _by: Wrote<'_>) {}
    /// It answered with an error: what it had written all the same is put in the review.
    fn failed(&mut self, _by: Wrote<'_>) {}
    /// `reviews.outsideOf`: what a task read from outside the app, and what it was handed by those that did.
    fn outside_of(&self, app: &App, crew: &str, task: &str) -> Vec<String>;
    /// `heldToKeep(conversation)`: whether what it writes waits for the person's Keep, now or by what is kept of it. Its record
    /// says more where it is kept: see the crews' own.
    fn held_to_keep(&self, app: &App, conversation: &str) -> bool {
        self.profile_of(conversation).is_some() || !self.outside_of(app, conversation, crew_log::ROOT).is_empty()
    }
    /// Whether this device's own record says what `conversation` read, its helpers' reading too: it was begun here, and has not
    /// come from another device.
    fn records(&self, _conversation: &str) -> bool {
        false
    }
    /// `reviews.taint`, `inherit` and `launder`, as a tool that answered calls for ([`Read`]): what its answer is to say of a
    /// write it read that waits for the person, or nothing.
    ///
    /// # Errors
    ///
    /// It could not be kept, in words: the answer is not given, since what is written after it would pass for untainted.
    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<String, String>;
    /// Somebody goes on in the conversation of a scheduled run, whose report they read (B477): its root has read what the run's agents did,
    /// and the report, and the run's own profile binds it no more once the run is over.
    ///
    /// # Errors
    ///
    /// It could not be written down: the report is not to be given to it.
    fn goes_on(&mut self, _conversation: &str) -> Result<(), String> {
        Ok(())
    }
    /// `reviews.wrote` and `wroteRoot`: a write with its undo, for the review; by an agent, or by the crew's root.
    ///
    /// # Errors
    ///
    /// It could not be kept, in words: whoever wrote is told that the person will not find it there.
    fn wrote(
        &mut self,
        app: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String>;
    /// The same, of a write whose own reading could not be kept ([`Crews::read`] failed): it waits for the person's Keep whatever
    /// its task is known to have read.
    ///
    /// # Errors
    ///
    /// It could not be kept, in words, as of any write.
    fn wrote_unsure(
        &mut self,
        app: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String>;
}

/// What one call of `reader_guide` wrote (`BookWrite`), for the review: the book as it read it and as it left it, and the deck the
/// call was judged on, so that a deck opened meanwhile never becomes the one written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookWrite {
    /// The deck.
    pub deck: String,
    /// The book as it was read; none where there was none.
    pub before: Option<String>,
    /// The book as it was left; none while nothing is written.
    pub after: Option<String>,
}

/// Who wrote.
#[derive(Debug, Clone, Copy)]
pub enum Wrote<'a> {
    /// An agent of a crew.
    Agent(&'a Agent),
    /// The conversation itself, a crew's root.
    Root(&'a str),
}

/// What a tool brought in that taints what is written after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// Something from outside the app.
    Outside(String),
    /// The reports of the agents it started.
    Reports,
    /// What Ai knows, which a tainted write may be waiting in.
    Knowledge(KnowledgeReach),
}

/// No crews: nothing runs under a profile, and no agent is here to ask.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCrews;

impl Crews for NoCrews {
    fn profile_of(&self, _: &str) -> Option<RunProfile> {
        None
    }

    fn before_root_tool(&mut self, _: &str) -> Waits<Option<String>> {
        Box::new(|_| Poll::Ready(None))
    }

    fn claims_of(&self, _: &Agent) -> Vec<Claim> {
        Vec::new()
    }

    /// `profileOf(crew)?.asks ?: ASSUME`: nobody is there to say yes.
    fn ask(&mut self, _: &Agent, tool: &str, title: &str, _: (&str, &str)) -> Waits<Option<String>> {
        let no = neue_core::ai::crew::assumptions::assumed_no(tool, title);
        Box::new(move |_| Poll::Ready(Some(no.clone())))
    }

    fn snapshot(&self, _: &App, _: &str, _: &[String]) -> Result<Before, String> {
        Ok(Vec::new())
    }

    fn outside_of(&self, _: &App, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn read(&mut self, _: &str, _: &str, _: &Read) -> Result<String, String> {
        Ok(String::new())
    }

    fn wrote(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }

    fn wrote_unsure(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }
}
