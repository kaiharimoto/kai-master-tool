//! What each of Ai's tools does in the app, and whether it may (`ai/AiHost.kt` and the groups its `handlers` lists).
//!
//! - **On the thread that owns the app.** A run asks from a thread of its own, through [`Calls`]; the window answers when it is
//!   ticked, so a tool changes the same state the person's clicks do and two never change one thing at once. What takes long
//!   is worked off that thread and asked after ([`Reply::Waits`]).
//! - **One policy** ([`policy`]) in front of every group, and one list of groups tried in turn ([`Host::new`]): a group
//!   answers its own tools and passes on the rest. A tool nobody answers says so.
//! - **A stop is heard at once.** Letting go of the wait for an answer withdraws the call: what it asked the person goes, and
//!   whatever it began is let go of.
//! - **A tool that fails never ends the run**: what it threw is its answer, in words.

mod banlist;
pub(crate) mod brain;
pub(crate) mod brains;
mod claude;
pub mod code;
pub mod crews;
mod decks;
mod duel;
mod duel_words;
pub(crate) mod edits;
mod effects;
pub(crate) mod files;
mod goals;
mod guide;
pub mod held;
pub mod helpers;
mod ladder;
pub(crate) mod learn;
mod mapper;
mod matches;
pub(crate) mod measure;
mod memory;
pub(crate) mod meta;
pub(crate) mod numbers;
pub(crate) mod odds;
mod opened;
mod outside;
mod past;
mod policy;
mod predict;
mod prep;
mod present;
mod questions;
pub(crate) mod read_from;
mod roles;
mod ruled;
mod rulings;
mod seminars;
mod settings;
mod shootout;
pub(crate) mod told;
mod training;
mod usage;
mod webs;
mod world;
mod world_app;
pub(crate) mod wrote;

pub(crate) use decks::{follow, is_gone, print, stored};
pub(crate) use edits::Cut;
pub use edits::{apply_proposal, steps_refused};
pub use files::soul_of;
pub(crate) use files::{carry_files, delete, forget_deck};
pub(crate) use files::{known as known_file, read as read_file, soul, unknown, unread, write as write_file};
pub(crate) use guide::stats;
pub(crate) use memory::{all_skills, window_of};
pub use outside::read_by;
pub(crate) use policy::{SWARM, scope};
pub use settings::steps_nothing;
pub use settings::{PLACES, under_law};
pub(crate) use webs::{WebTools, fold_into_web, plan_stands};
pub(crate) use {guide::Guide, learn::Learn, memory::Memory};

use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::ai_tools;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{Activity, AiSession, ChatTurn, Image, ToolResult, ToolUse};
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::{assumptions, crew_log};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::ai::memory::quoted::Passage;
use neue_core::duel::log::SeatSetup;
use neue_core::json::{Element, Object, to_text};
use neue_core::stored::generated::{AiConnection, AiPrefs};

use crate::ai::apart::{self, Seat};
use crate::edits::Hand;
use crate::shell::{App, Held, Waker};
use crate::work::{Came, Work};
use crews::{Agent, BookWrite, Crews, NoCrews, Waits};

/// `AiState.PHASE`: the release phase of the tools offered.
const PHASE: i32 = 3;

/// A tool's answer (`MetaAnswer`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answer {
    /// What the model reads.
    pub content: String,
    /// What the chat shows for it, a line in words.
    pub summary: String,
    /// Whether it failed.
    pub is_error: bool,
    /// Pictures for a model that sees.
    pub pictures: Vec<Image>,
    /// Whether it may hold words from outside the app though its tool reads none as a rule: what a program printed.
    pub outside: bool,
    /// What it found in the conversations that are kept, of which the policy makes its words ([`Found`]).
    pub found: Option<Box<Found>>,
}

/// What a search of the conversations found, the best first. What of it was read outside the app is the crews' to know, and not a tool's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// The conversations it is of.
    pub sessions: Vec<AiSession>,
    /// Each passage: the conversation by its id, where it stands there, and its line in the answer.
    pub passages: Vec<(String, Passage, String)>,
    /// The conversation that asks, by its id: what it read itself it knows.
    pub own: Option<String>,
    /// How many are given.
    pub limit: usize,
    /// Those from outside the app are asked for too.
    pub outside: bool,
}

impl Answer {
    /// `ok(content, summary)`.
    pub fn ok(content: impl Into<String>, summary: impl Into<String>) -> Self {
        Answer { content: content.into(), summary: summary.into(), ..Answer::default() }
    }

    /// `ok(content: JsonElement, summary)`.
    pub fn json(content: Object, summary: impl Into<String>) -> Self {
        Answer::ok(to_text(&Element::Object(content)), summary)
    }

    /// `fail(message)`.
    pub fn fail(message: impl Into<String>) -> Self {
        let message = message.into();
        Answer { content: message.clone(), summary: message, is_error: true, ..Answer::default() }
    }
}

/// What goes on once the person has said.
pub type Then = Box<dyn FnOnce(&mut Desk<'_>, Said) -> Reply>;

/// What a group says to a call.
pub enum Reply {
    /// Its answer.
    Done(Answer),
    /// It broke down, and why: said as "… failed: …", as Kotlin says what a tool threw.
    Threw(String),
    /// The person is asked first.
    Asks(Asked, Then),
    /// It is not done yet: asked again each time the window is woken.
    Waits(Waits<Reply>),
    /// What took its time is over, and this writes what it found. The review takes its picture of what stands now, not as the call began:
    /// what the person or a sync wrote meanwhile is not the call's.
    Writes(Box<dyn FnOnce(&mut App) -> Reply>),
    /// Effects offered by an agent of a crew, whose profile says what comes of it.
    Offers(Box<effects::Offering>),
}

impl From<Answer> for Reply {
    fn from(answer: Answer) -> Self {
        Reply::Done(answer)
    }
}

impl From<Result<Answer, String>> for Reply {
    fn from(answer: Result<Answer, String>) -> Self {
        answer.map_or_else(Reply::Threw, Reply::Done)
    }
}

/// Tools that belong together (`AiDeckTools`, `AiWebs`, …). It reaches a page through the page's holder alone.
pub trait Group {
    /// The answer to the tool called `name`; none when it is not one of these.
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, input: &Object) -> Option<Reply>;
}

/// What only Claude at the person's desk is held to (`OperatorDeckLaw`, `DecisionLaw`): why a change that takes back what the
/// person decided is theirs to make, or none.
pub trait Law {
    /// `change`: a deck's cards going from one list to another.
    fn change(
        &self,
        app: &App,
        deck: Option<&str>,
        cards: (&neue_core::model::deck::Deck, &neue_core::model::deck::Deck),
    ) -> Option<String>;
    /// `deleting`: a deck deleted.
    fn deleting(&self, app: &App, deck: &str) -> Option<String>;
    /// `operatorSetting`: settings changed, each by its path, as it was and as it would be, as JSON.
    fn settings(&self, app: &App, changes: &[(String, Option<String>, String)]) -> Option<String>;
    /// `kept`: they were, written down before anybody is told; or it is as though they had not been.
    ///
    /// # Errors
    ///
    /// Why they are not.
    fn kept(&self, app: &App, changes: &[(String, Option<String>, String)]) -> Result<(), String>;
}

/// A step of a course study (`StudyRun`), as the policy and the groups read it.
#[derive(Debug, Clone, Default)]
pub struct Study {
    /// The course.
    pub course: String,
    /// The deck it teaches.
    pub deck: String,
    /// The deck's name.
    pub deck_name: String,
    /// The one chapter or replay the step notes, when it notes one.
    pub unit: Option<String>,
    /// What its numbers are proved against.
    pub turns: Vec<ChatTurn>,
    /// `guideRoom`: how long the guide was when the study began, what the study may add to it, and what that is called; none
    /// when the step writes no guide.
    pub room: Option<Room>,
    /// `filled`: what the person is told when the study used all its room, for whoever runs it.
    pub filled: Arc<Mutex<Option<String>>>,
}

/// A run's room in the guide: how long it was, what may be added, and the name of the run's intensity.
pub type Room = (i32, i32, String);

impl Study {
    fn fill(&self, words: String) {
        *self.filled.lock().unwrap_or_else(PoisonError::into_inner) = Some(words);
    }
}

/// Claude at the person's desk (`OperatorRun`).
#[derive(Clone)]
pub struct Operator {
    /// Whether this is the one call it was made for; one a tool makes inside it takes the ordinary path.
    pub own: bool,
    /// What its numbers are proved against.
    pub turns: Vec<ChatTurn>,
    /// What it is held to.
    pub law: Rc<dyn Law>,
}

/// In whose name a tool is called: Kotlin's coroutine context. None of them is the conversation on the panel.
#[derive(Clone, Default)]
pub struct Caller {
    /// An agent of a crew, or the crew a study runs for.
    pub agent: Option<Agent>,
    /// A step of a course study.
    pub study: Option<Study>,
    /// A conversation being read back once it is over.
    pub read_back: Option<ReadBack>,
    /// Claude at the desk.
    pub operator: Option<Operator>,
    /// `ClaudeLine`: the conversation Claude opened whose own run this is, and which alone may send Claude a word. Given by the
    /// code that starts that run and by nothing else.
    pub claude_line: Option<String>,
    /// What whoever asks read outside the app, for a call that keeps it: the policy's to say.
    pub outside: Vec<String>,
    /// The conversation whose own run asks, in the panel or beside it ([`crate::ai::apart`]): its tools read that one, whichever is on
    /// screen. None for whoever is no conversation's own run.
    pub of: Option<String>,
    /// The person is there: this is the panel's own answer to a turn of theirs, and no crew's, study's, schedule's or Claude's. The policy's to
    /// say, whatever it was made with.
    pub for_the_person: bool,
    /// A run of the harness lab, whose study says which deck it is about: a handful of reads, and nothing else.
    pub lab: bool,
    /// The deck its swarm is about, by its id and its name, where that is not simply the one open: the policy's to say, whatever it was made
    /// with ([`Host::judge`]).
    pub about: Option<(String, String)>,
    /// How the policy let the call through: its alone to say, whatever it was made with.
    pub within: Within,
}

impl Caller {
    /// What the call is held to, where it is Claude at the desk who makes it.
    fn law(&self) -> Option<Rc<dyn Law>> {
        self.operator.as_ref().map(|o| o.law.clone())
    }
}

/// `Stood`: what a conversation was about at its last message, as that message told Ai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stood {
    /// Whose notes.
    pub scope: Option<MemoryScope>,
    /// The deck whose guide it is, when it is kept.
    pub deck: Option<String>,
    /// That deck's name.
    pub deck_name: String,
}

/// `ReadBack`: a conversation being read back, whose notes go to the deck and web it was about, whatever is open by then
/// (B1156), and which is judged by that conversation and never by the one on the panel by then.
#[derive(Debug, Clone)]
pub struct ReadBack {
    /// What it was about. None known: the person's notes and Ai's own alone.
    pub about: Option<Stood>,
    /// The conversation, as it was left.
    pub session: Arc<AiSession>,
}

impl Caller {
    /// The conversation a call is made in, where it is no agent's, study's or Claude's: the one read back, else the panel's.
    pub(crate) fn speaks_in<'a>(&'a self, talk: &'a Talk) -> Option<&'a AiSession> {
        self.read_back.as_ref().map(|back| &*back.session).or(talk.session.as_ref())
    }
}

/// What a call that was let through is held to as it runs (`KeptLists`, `ReadOutside`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Within {
    /// The banlists are read as they are kept, and never asked for again: the call may not reach outside the app.
    pub kept_lists: bool,
    /// Whoever asks read from outside the app, so the world it changes is marked as holding such words.
    pub read_outside: bool,
    /// And it is one of a crew's, or its root under a profile.
    pub in_crew: bool,
}

/// A tool shown at its work on the panel.
#[derive(Debug, Clone, PartialEq)]
pub enum Worked {
    /// It began.
    Began {
        /// Its name.
        tool: String,
        /// Its input.
        input: Object,
        /// What it does, in words.
        line: String,
    },
    /// It ended.
    Ended {
        /// What came of it, in words.
        summary: String,
        /// Whether it failed.
        failed: bool,
    },
}

/// The conversation on the panel, as the tools read it and what they tell it (`AiState`).
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // Each is its own fact, as in Kotlin's `AiState`.
pub struct Talk {
    /// It, as it stands.
    pub session: Option<AiSession>,
    /// The connection its run began on.
    pub run_connection: Option<AiConnection>,
    /// Whether its model runs its own loop, so that what a tool did is told to the chat here.
    pub own_loop: bool,
    /// Whether agents run here: on a desk, never on a phone or a tablet.
    pub desk: bool,
    /// What the tool that runs is doing, in words.
    pub working: Option<String>,
    /// The tool that runs.
    pub tool: Option<String>,
    /// Whether something was found just now, which lights up the face.
    pub found: bool,
    /// The tools shown as they began and ended since its face last looked: Chessy's copies stand beside their work.
    pub worked: Vec<Worked>,
    /// What the tools did, for a model that runs its own loop.
    pub activity: Vec<Activity>,
    /// `compactNow`: that the start is to be summed up once the answer is done, and what the summary must keep.
    pub compact: Option<Option<String>>,
    /// `renamedTo`: a new name the conversation has not been told of yet.
    pub renamed: Option<String>,
    /// `guideStart`: a Fine Tuning run's room in the guide.
    pub guide_start: Option<Room>,
    /// `guideFilled`: what the person is told at the run's end when it used all of it.
    pub guide_filled: Option<String>,
    /// `lastReport`: the report the session filed, for its PDF.
    pub report: Option<neue_core::ai::report::session_report::SessionReport>,
    /// `todos`: the plan the person watches.
    pub todos: Vec<String>,
    /// `express`: a face Ai chose to show, by its name, and for how many seconds.
    pub face: Option<(String, i32)>,
    /// `spent`: the tokens the conversation has used so far, by which an effects session tells what each card cost.
    pub spent: neue_core::ai::chat::Usage,
    /// `served`: the connection that answered last, by its id, and the model its provider said it was.
    pub served: Option<(String, String)>,
    /// What Ai knows of what is open ([`opened`]).
    pub(crate) opened: Option<opened::Known>,
    /// `consultsInRun`: how many advisors this answer asked for: none again as a run begins.
    pub consults: i32,
    /// `videoKeyAsked`: a video needed a key, and its box is to stand under the answer.
    pub video_key_asked: Arc<AtomicBool>,
    /// `review`: what a run or a course study changed of what Ai knows, waiting for the person's Keep or Undo.
    pub review: crate::study::Reviews,
}

impl Talk {
    /// `guideRoom()`: a Fine Tuning run's room in the guide; none in any other conversation.
    fn room(&self) -> Option<Room> {
        let tunes = |s: &AiSession| neue_core::ai::chat::DECK_MODES.contains(&s.mode.as_str());
        self.guide_start.clone().filter(|_| self.session.as_ref().is_some_and(tunes))
    }
}

/// A group's call: the app, the conversation and who asks.
pub struct Desk<'a> {
    /// The app.
    pub app: &'a mut App,
    /// The conversation.
    pub talk: &'a mut Talk,
    /// Who asks.
    pub caller: &'a Caller,
    /// Where `reader_guide` leaves what it wrote, for the review; none for a call that is not reviewed.
    pub book: Option<&'a mut BookWrite>,
}

impl Desk<'_> {
    /// `ai.prefs`.
    pub fn prefs(&self) -> &AiPrefs {
        &self.app.settings().ai
    }

    /// `ai.name`: what the assistant is called now.
    pub fn name(&self) -> String {
        name(self.app)
    }

    /// The mode of the conversation, when there is one: of one read back, its own.
    pub fn mode(&self) -> Option<&str> {
        self.caller.speaks_in(self.talk).map(|s| s.mode.as_str())
    }

    /// The turns that prove a number in what is written now: a study's step's, else an agent's, else those Claude at the desk
    /// ran, else the conversation's (`ownProofTurns`).
    pub fn proof(&self) -> &[ChatTurn] {
        let caller = self.caller;
        if let Some(study) = &caller.study {
            return &study.turns;
        }
        self.ran()
    }

    /// [`Desk::proof`], whatever a study is about: the turns of whoever writes the guide book.
    pub fn ran(&self) -> &[ChatTurn] {
        let caller = self.caller;
        if let Some(agent) = &caller.agent {
            return &agent.turns;
        }
        if let Some(operator) = &caller.operator {
            return &operator.turns;
        }
        self.caller.speaks_in(self.talk).map_or(&[], |s| &s.turns)
    }

    /// `OperatorDeckLaw.operating()`: what Claude at the desk is held to, when it is Claude who asks.
    pub fn law(&self) -> Option<Rc<dyn Law>> {
        self.caller.law()
    }
}

pub(crate) fn name(app: &App) -> String {
    app.assistant().to_string()
}

/// `does` done away from the window on a thread called `name`, and its answer when it is there.
pub(crate) fn away(app: &App, name: &str, does: impl FnOnce() -> Answer + Send + 'static) -> Reply {
    let work = match Work::begin(name, app.waker.clone(), move |_, tell| tell.say(does())) {
        Ok(work) => work,
        Err(why) => return Reply::Threw(why),
    };
    Reply::Waits(Box::new(move |_| match work.next() {
        None => Poll::Pending,
        Some(Came::Found(answer)) => Poll::Ready(answer.into()),
        Some(Came::Died(why)) => Poll::Ready(Reply::Threw(why)),
        Some(Came::Over) => Poll::Ready(Reply::Threw("it ended without a word".into())),
    }))
}

/// A call on its way to the window.
struct Sent {
    call: ToolUse,
    caller: Box<dyn FnOnce() -> Caller + Send>,
    to: To,
    gone: Gone,
}

/// Whether nobody waits for a call any more: whoever asked let go of it, or the run it was asked by was stopped.
#[derive(Clone)]
struct Gone {
    asker: Arc<AtomicBool>,
    run: Arc<AtomicBool>,
}

impl Gone {
    fn is(&self) -> bool {
        self.asker.load(Ordering::Acquire) || self.run.load(Ordering::Acquire)
    }
}

/// Where a call's answer goes. Let go of unanswered, whoever waits is told that nothing will come.
struct To(Sender<Option<ToolResult>>);

impl Drop for To {
    fn drop(&mut self) {
        let _ = self.0.send(None);
    }
}

/// Something a run's thread has the window do.
type Does = Box<dyn FnOnce(&mut Host, &mut App) + Send>;

/// The way from a run's thread to the window: cloned into it, and asked with a call.
#[derive(Clone, Default)]
pub struct Calls {
    sent: Arc<Mutex<VecDeque<Sent>>>,
    does: Arc<Mutex<VecDeque<Does>>>,
    waker: Waker,
    /// The run these are for is over.
    over: Arc<AtomicBool>,
}

impl std::fmt::Debug for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calls").finish_non_exhaustive()
    }
}

/// The wait for a call's answer. Let go of, it withdraws the call.
pub struct Waiting {
    from: Receiver<Option<ToolResult>>,
    ends: Sender<Option<ToolResult>>,
    gone: Arc<AtomicBool>,
    waker: Waker,
}

/// What ends a wait, from any thread.
pub type Ends = Box<dyn FnOnce() + Send>;

impl Waiting {
    /// The answer, however long it takes; none when the wait was ended, or nobody will answer.
    pub fn wait(&self) -> Option<ToolResult> {
        self.from.recv().ok().flatten()
    }

    /// The answer, if it is here.
    pub fn now(&self) -> Option<ToolResult> {
        self.from.try_recv().ok().flatten()
    }

    /// What ends the wait: for whatever stops the run.
    pub fn ends(&self) -> Ends {
        let ends = self.ends.clone();
        Box::new(move || {
            let _ = ends.send(None);
        })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::Release);
        self.waker.wake();
    }
}

/// Where what the window makes of an ask goes. Let go of unanswered, whoever waits is told that there is nothing.
struct Standing(Sender<String>);

impl Standing {
    fn is(&self, said: String) {
        let _ = self.0.send(said);
    }
}

impl Drop for Standing {
    fn drop(&mut self) {
        let _ = self.0.send(String::new());
    }
}

impl Calls {
    /// `call` handed to the window, in the name of whom `caller` makes there.
    pub fn ask(&self, call: ToolUse, caller: impl FnOnce() -> Caller + Send + 'static) -> Waiting {
        let (to, from) = channel();
        let gone = Arc::new(AtomicBool::new(false));
        let sent = Sent {
            call,
            caller: Box::new(caller),
            to: To(to.clone()),
            gone: Gone { asker: gone.clone(), run: self.over.clone() },
        };
        self.sent.lock().unwrap_or_else(PoisonError::into_inner).push_back(sent);
        self.waker.wake();
        Waiting { from, ends: to, gone, waker: self.waker.clone() }
    }

    /// The same way to the window for one run, which [`Calls::ends`] alone.
    #[must_use]
    pub fn of_a_run(&self) -> Self {
        Calls { over: Arc::default(), ..self.clone() }
    }

    /// The run is stopped: from now on the window begins none of its calls and carries none on, whenever the run's own thread
    /// comes to hear of it.
    pub fn ends(&self) {
        self.over.store(true, Ordering::Release);
    }

    /// What outlives the turns that a summary of `session` stands for, read afresh by the window; nothing where the wait is
    /// ended by what `until` keeps ([`Runner::until`]).
    pub fn standing(
        &self,
        session: &AiSession,
        connection: &AiConnection,
        until: impl FnOnce(Ends) -> Box<dyn std::any::Any>,
    ) -> String {
        let (session, connection) = (session.clone(), connection.clone());
        let does = move |host: &mut Host, app: &mut App| {
            let mut given = Vec::new();
            let about = host.deck_kept_to(app, &session.id, false);
            let said = told::standing(app, &session, (Some(&connection), about.as_ref()), &mut given);
            let noted: String = given.iter().map(|reach| read_from::words(app, reach, Some(&said))).collect();
            let said = if noted.is_empty() { said } else { format!("\n\n{}{said}", noted.trim_ascii_end()) };
            // What cannot be weighed is not given: what is written after it would pass for untainted.
            host.weigh(&session.id, given).map_or_else(|_| String::new(), |()| said)
        };
        self.window(does, until)
    }

    /// What the window makes of `does`, asked from another thread and waited for; nothing where it lets go of the ask unanswered,
    /// or the wait is ended by what `until` keeps.
    fn window(
        &self,
        does: impl FnOnce(&mut Host, &mut App) -> String + Send + 'static,
        until: impl FnOnce(Ends) -> Box<dyn std::any::Any>,
    ) -> String {
        let (to, from) = channel();
        let ends = to.clone();
        let answer = Standing(to);
        let does: Does = Box::new(move |host, app| answer.is(does(host, app)));
        self.does.lock().unwrap_or_else(PoisonError::into_inner).push_back(does);
        self.waker.wake();
        let kept = until(Box::new(move || drop(ends.send(String::new()))));
        let said = from.recv().unwrap_or_default();
        drop(kept);
        said
    }

    /// `AiLearn.run(tool, input, deck)` for a seat of a match: what it studied of its own deck, whatever deck it names. `until`
    /// ends the wait.
    pub(crate) fn studied(
        &self,
        dealt: &SeatSetup,
        tool: &str,
        input: &Object,
        until: impl FnOnce(Ends) -> Box<dyn std::any::Any>,
    ) -> Option<String> {
        let (dealt, tool, input) = (dealt.clone(), tool.to_string(), input.clone());
        let said = self.window(move |_, app| learn::of_a_seat(app, &dealt, &tool, &input).unwrap_or_default(), until);
        (!said.is_empty()).then_some(said)
    }

    fn does(&self) -> Option<Does> {
        self.does.lock().unwrap_or_else(PoisonError::into_inner).pop_front()
    }

    fn take(&self) -> Option<Sent> {
        self.sent.lock().unwrap_or_else(PoisonError::into_inner).pop_front()
    }
}

/// How a call goes on once the person has said.
type OnceSaid = Box<dyn FnOnce(&mut Host, &mut App, &mut policy::Judged, Said) -> Step>;

/// The tools as a run calls them (`ToolRunner`), on the run's own thread: each call waits for the window, and no longer than
/// the run.
pub struct Runner {
    /// The way to the window.
    pub calls: Calls,
    /// In whose name.
    pub caller: Arc<dyn Fn() -> Caller + Send + Sync>,
    /// Has a wait ended when the run is stopped, for as long as what it gives back is kept (`Stop::also`).
    pub until: Until,
}

/// What ends a wait with the run, for as long as what it gives back is kept.
pub type Until = Box<dyn Fn(Ends) -> Box<dyn std::any::Any> + Send>;

impl ToolRunner for Runner {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let caller = self.caller.clone();
        let waiting = self.calls.ask(call.clone(), move || caller());
        let kept = (self.until)(waiting.ends());
        let answer = waiting.wait();
        drop(kept);
        answer.ok_or_else(|| Thrown { message: Some("it was stopped".into()), kind: "CancellationException".into() })
    }
}

/// Where a call has come to.
enum Stage {
    /// It waits for something.
    Waits(Waits<Step>),
    /// It waits on the person.
    Asks(u64, OnceSaid),
}

/// What is next for a call.
enum Step {
    /// The policy goes on, from here.
    Judge(policy::At),
    /// A group's reply.
    Replied(Reply),
    /// It is answered.
    Over(Answer),
}

/// A call that is not answered yet.
struct Running {
    judged: policy::Judged,
    stage: Stage,
    to: To,
    gone: Gone,
}

/// `AiHost`: every tool answered, held by the app.
pub struct Host {
    /// The conversation on the panel.
    pub talk: Talk,
    /// The crews.
    pub crews: Box<dyn Crews>,
    /// Which of the conversation's changes [`Host::talk`] has it as.
    pub(crate) seen_at: u64,
    /// Whether the panel's run was at work when it was last looked at.
    pub(crate) ran: bool,
    /// For the moment [`Host::talk`] is of a conversation that goes on outside the panel.
    aside: bool,
    groups: Vec<Box<dyn Group>>,
    calls: Calls,
    running: Vec<Running>,
    /// What the person is asked, the oldest first; one at a time.
    asked: VecDeque<(u64, Asked)>,
    /// Those of them a tool asks, each with what says that it stood as long as it may; none where it stands as long as it takes.
    stands: Vec<(u64, Option<Waits<()>>)>,
    asks: u64,
    /// Those of them that no tool asks (`AiState.ask`, called by a crew): who is told, and whether they still wait.
    owed: Vec<(u64, Sender<bool>, Arc<AtomicBool>)>,
}

impl Held for Host {
    fn make(app: &App) -> Self {
        let mut host = Host::new(vec![
            Box::new(decks::Decks),
            Box::new(edits::Edits),
            Box::new(settings::Settings),
            Box::new(webs::WebTools),
            Box::new(memory::Memory),
            Box::new(guide::Guide),
            Box::new(numbers::Numbers),
            Box::<rulings::Outside>::default(),
            Box::new(banlist::Banlist),
            Box::<meta::Meta>::default(),
            Box::new(prep::PrepTools),
            Box::new(predict::Predict),
            Box::new(goals::Goals),
            Box::new(shootout::ShootoutTools),
            Box::new(duel::DuelTools),
            Box::new(learn::Learn),
            Box::new(brains::Brains),
            Box::new(world::WorldTools),
            Box::new(mapper::MapperTools),
            Box::new(matches::MatchTools),
            Box::new(present::PresentTools),
            Box::new(training::TrainingTools),
            Box::new(effects::EffectsTools),
            Box::new(seminars::Seminars),
            Box::new(usage::Usage),
            Box::new(roles::Roles),
            Box::new(code::Code),
            Box::new(claude::Claude),
            Box::new(questions::Questions),
            Box::new(ruled::Ruled),
        ]);
        host.calls.waker = app.waker.clone();
        host.talk.desk = !app.android;
        host
    }
}

impl Host {
    /// A host of these groups, tried in turn.
    pub fn new(groups: Vec<Box<dyn Group>>) -> Self {
        Host {
            talk: Talk::default(),
            crews: Box::new(NoCrews),
            seen_at: 0,
            ran: false,
            aside: false,
            groups,
            calls: Calls::default(),
            running: Vec::new(),
            asked: VecDeque::new(),
            stands: Vec::new(),
            asks: 0,
            owed: Vec::new(),
        }
    }

    /// `AiState.ask(Confirm(title, detail, action))` for one that is no tool: `to` is told what the person says. The card goes
    /// unanswered once `gone` is set.
    pub(crate) fn confirms(&mut self, app: &mut App, asked: Asked, to: Sender<bool>, gone: Arc<AtomicBool>) {
        let id = self.ask(app, asked);
        self.owed.push((id, to, gone));
    }

    /// One more group, tried before the others, so that it may stand in for one of theirs: what runs a model is given by
    /// whoever has it.
    pub fn join(&mut self, group: Box<dyn Group>) {
        self.groups.insert(0, group);
    }

    /// Whether a group answers the tool called `name`: asked with nothing in it, on an app nobody uses.
    pub fn knows(&mut self, app: &mut App, name: &str) -> bool {
        let mut desk = Desk { app, talk: &mut self.talk, caller: &Caller::default(), book: None };
        self.groups.iter_mut().any(|group| group.answer(&mut desk, name, &Object::default()).is_some())
    }

    /// What it holds of the panel's conversation changed for what `seat` holds of another. What waits for the person's Keep stays where it
    /// is.
    pub(crate) fn trades(&mut self, seat: &mut Seat) {
        use std::mem::swap;
        swap(&mut self.talk, &mut seat.talk);
        swap(&mut self.talk.review, &mut seat.talk.review);
        swap(&mut self.seen_at, &mut seat.seen_at);
        swap(&mut self.ran, &mut seat.ran);
        swap(&mut self.aside, &mut seat.aside);
    }

    /// Whether it holds, for now, a conversation that goes on outside the panel.
    pub(crate) fn is_aside(&self) -> bool {
        self.aside
    }

    /// `does` done with the conversation `of` in the panel's place, where that one goes on outside the panel; else as things stand.
    fn stands_in<R>(&mut self, app: &mut App, of: Option<&str>, does: impl FnOnce(&mut Self, &mut App) -> R) -> R {
        let Some((at, mut own)) = of.and_then(|of| apart::takes(app, of)) else { return does(self, app) };
        own.trades_panel(app);
        self.trades(own.seat());
        let done = does(self, app);
        self.trades(own.seat());
        own.trades_panel(app);
        apart::puts(app, (at, own));
        done
    }

    /// Whose run asks what is asked by `id`; none where it is no conversation's own.
    fn whose(&self, id: u64) -> Option<&str> {
        let run = self.running.iter().find(|r| matches!(&r.stage, Stage::Asks(ask, _) if *ask == id))?;
        run.judged.caller.of.as_deref()
    }

    /// What a run's thread asks with.
    pub fn calls(&self) -> Calls {
        self.calls.clone()
    }

    /// What `conversation` was told of Ai's knowledge without asking: what of it rests on a write that waits taints its root
    /// (`weighGiven`).
    ///
    /// # Errors
    ///
    /// It could not be written down: what it was told is not to be given to it.
    pub(crate) fn weigh(&mut self, conversation: &str, given: Vec<KnowledgeReach>) -> Result<(), String> {
        given.into_iter().try_for_each(|reach| {
            self.crews.read(conversation, crew_log::ROOT, &crews::Read::Knowledge(reach)).map(drop)
        })
    }

    /// The tools there are here ([`offered`]).
    pub fn tools(&self, app: &App) -> Vec<&'static neue_core::ai::tool_spec::ToolSpec> {
        offered(app, &self.talk)
    }

    /// What the person is asked now, and by what it is answered: what another conversation's run asks stands there, and not in front of
    /// this one's.
    pub fn asking(&self) -> Option<(u64, &Asked)> {
        let on = self.talk.session.as_ref().map(|s| s.id.as_str());
        // One that is no conversation's own is the panel's.
        let here = |id: u64| self.whose(id).map_or(!self.aside, |of| Some(of) == on);
        self.asked.iter().find(|(id, _)| here(*id)).map(|(id, asked)| (*id, asked))
    }

    /// The person's answer to the ask called `id`; to one that is gone, nothing.
    pub fn say(&mut self, app: &mut App, id: u64, said: Said) {
        // Whoever asked for it may have gone: a yes that comes after a stop begins nothing, and the panel says so.
        self.withdraw();
        if let Some(at) = self.owed.iter().position(|(ask, ..)| *ask == id) {
            self.asked.retain(|(ask, _)| *ask != id);
            let _ = self.owed.remove(at).1.send(said == Said::Confirmed(true));
            return;
        }
        let Some(at) = self.running.iter().position(|r| matches!(&r.stage, Stage::Asks(ask, _) if *ask == id)) else {
            return;
        };
        self.asked.retain(|(ask, _)| *ask != id);
        let mut run = self.running.remove(at);
        let Stage::Asks(_, then) = run.stage else { return };
        let of = run.judged.caller.of.clone();
        let (hand, law) = (hand(&run.judged.caller), run.judged.caller.law());
        self.stands_in(app, of.as_deref(), |host, app| {
            let step = handed(app, hand, |app| guarded(app, law, |app| then(host, app, &mut run.judged, said)));
            host.on(app, run.judged, step, run.to, run.gone);
        });
    }

    /// What was asked for since, begun, and what waits asked after. Whether anything came of it.
    fn hear(&mut self, app: &mut App) -> bool {
        let mut any = self.withdraw();
        any |= self.lapses(app);
        while let Some(does) = self.calls.does() {
            if held::held(|| does(self, app)).is_err() {
                app.mend();
            }
            any = true;
        }
        let mut at = 0;
        while at < self.running.len() {
            let (of, law) = {
                let caller = &self.running[at].judged.caller;
                (caller.of.clone(), caller.law())
            };
            let went_on = self.stands_in(app, of.as_deref(), |host, app| {
                let run = &mut host.running[at];
                let Stage::Waits(waits) = &mut run.stage else { return false };
                let Some(ready) = handed(app, hand(&run.judged.caller), |app| polled(app, law, waits)) else {
                    return false;
                };
                let run = host.running.remove(at);
                host.on(app, run.judged, ready, run.to, run.gone);
                true
            });
            if went_on {
                any = true;
            } else {
                at += 1;
            }
        }
        // One at a time while the window owes a page or an action: the next call reads what this one did.
        while !app.owes() {
            let Some(sent) = self.calls.take() else { break };
            if sent.gone.is() {
                continue;
            }
            let caller = (sent.caller)();
            let of = caller.of.clone();
            self.stands_in(app, of.as_deref(), |host, app| host.begin(app, sent.call, caller, sent.to, sent.gone));
            any = true;
        }
        any
    }

    /// `stands`, `RootCall`, `lapsed`: whether any question of the conversation's own run stood as long as it may, and was
    /// taken for unanswered: a card for no, and of a question that nobody was there. Its time begins as it is asked, also
    /// behind another's that stands as long as it takes.
    fn lapses(&mut self, app: &mut App) -> bool {
        self.stands.retain(|(id, _)| self.asked.iter().any(|(ask, _)| ask == id));
        // An agent's asks its crew, a study's and Claude's stand, and one that no tool asks is its own caller's.
        for run in &self.running {
            let (Stage::Asks(id, _), of) = (&run.stage, &run.judged.caller) else { continue };
            if self.stands.iter().any(|(ask, _)| ask == id) {
                continue;
            }
            let own = of.agent.is_none() && of.study.is_none() && of.operator.is_none() && of.read_back.is_none();
            let on = of.of.clone().or_else(|| self.talk.session.as_ref().map(|s| s.id.clone())).filter(|_| own);
            self.stands.push((*id, on.and_then(|on| self.crews.stands(&on))));
        }
        let over = |(id, waits): &mut (u64, Option<Waits<()>>)| {
            waits.as_mut().is_some_and(|waits| waits(app).is_ready()).then_some(*id)
        };
        let over: Vec<u64> = self.stands.iter_mut().filter_map(over).collect();
        self.stands.retain(|(id, _)| !over.contains(id));
        for id in &over {
            self.unanswered(app, *id);
        }
        !over.is_empty()
    }

    /// The ask called `id` taken for unanswered.
    fn unanswered(&mut self, app: &mut App, id: u64) {
        let of = |r: &Running| matches!(&r.stage, Stage::Asks(ask, _) if *ask == id);
        let (Some(at), Some(front)) =
            (self.running.iter().position(of), self.asked.iter().position(|(ask, _)| *ask == id))
        else {
            return;
        };
        let Some((_, asked)) = self.asked.remove(front) else { return };
        let run = self.running.remove(at);
        let of = run.judged.caller.of.clone();
        self.stands_in(app, of.as_deref(), |host, app| host.lapsed(app, run, asked));
    }

    /// What asked `asked` goes on as one that nobody answered.
    fn lapsed(&mut self, app: &mut App, mut run: Running, asked: Asked) {
        let Stage::Asks(_, then) = run.stage else { return };
        let step = match asked {
            Asked::Question { question, .. } => {
                let summary = assumptions::unanswered(&units(&question, 90));
                Step::Over(Answer::ok(assumptions::UNANSWERED, summary))
            }
            // What goes on without a yes does; the rest is no "no" of the person's, and is said as an agent is told it.
            Asked::Confirm { title, .. } => {
                match guarded(app, run.judged.caller.law(), |app| {
                    then(self, app, &mut run.judged, Said::Confirmed(false))
                }) {
                    Step::Judge(at) => Step::Judge(at),
                    _ => Step::Over(Answer {
                        summary: assumptions::unanswered(&title),
                        ..Answer::fail(assumptions::assumed_no(&run.judged.call.name, &title))
                    }),
                }
            }
        };
        self.on(app, run.judged, step, run.to, run.gone);
    }

    /// The calls nobody waits for any more, let go of with what they asked (`noToCards`): a run that ends says no to its own
    /// alone.
    fn withdraw(&mut self) -> bool {
        let gone = |r: &Running| r.gone.is();
        let (away, here): (Vec<_>, Vec<_>) = std::mem::take(&mut self.running).into_iter().partition(gone);
        self.running = here;
        for run in &away {
            if let Stage::Asks(id, _) = &run.stage {
                self.asked.retain(|(ask, _)| ask != id);
            }
            // Stopped in the middle, what it wrote by then is in the review all the same.
            if let Some(by) = run.judged.writes() {
                self.crews.cut_off(by);
            }
            // Beside the panel what is said to be at work goes with its run.
            let of = run.judged.caller.of.as_ref();
            let here = of.is_none_or(|of| self.talk.session.as_ref().is_some_and(|s| s.id == *of));
            self.no_more(run.judged.shown && here);
        }
        let given_up = |(_, _, gone): &(u64, Sender<bool>, Arc<AtomicBool>)| gone.load(Ordering::Acquire);
        let (left, waits): (Vec<_>, Vec<_>) = std::mem::take(&mut self.owed).into_iter().partition(given_up);
        self.owed = waits;
        self.asked.retain(|(ask, _)| !left.iter().any(|(id, ..)| id == ask));
        !away.is_empty() || !left.is_empty()
    }

    /// A call nobody waits for is no longer said to be at work, where it was `shown`.
    fn no_more(&mut self, shown: bool) {
        if shown {
            (self.talk.working, self.talk.tool) = (None, None);
            self.talk.worked.push(Worked::Ended { summary: "Stopped".into(), failed: true });
        }
    }

    fn begin(&mut self, app: &mut App, call: ToolUse, caller: Caller, to: To, gone: Gone) {
        let judged = policy::Judged::new(call, caller);
        self.on(app, judged, Step::Judge(policy::At::Start), to, gone);
    }

    /// A call carried on until it waits or is answered, its edits of the deck its caller's.
    fn on(&mut self, app: &mut App, judged: policy::Judged, step: Step, to: To, gone: Gone) {
        handed(app, hand(&judged.caller), |app| self.goes_on(app, judged, step, to, gone));
    }

    fn goes_on(&mut self, app: &mut App, mut judged: policy::Judged, mut step: Step, to: To, gone: Gone) {
        loop {
            step = match step {
                Step::Judge(at) => match self.judge(app, &mut judged, at) {
                    policy::Next::Step(step) => step,
                    policy::Next::Wait(waits) => match wait(app, judged.caller.law(), waits) {
                        Ok(step) => step,
                        Err(waits) => {
                            self.running.push(Running { judged, stage: Stage::Waits(waits), to, gone });
                            return;
                        }
                    },
                    policy::Next::Ask(asked, yes, no) => {
                        let id = self.ask(app, asked);
                        let then = Box::new(move |_: &mut Host, _: &mut App, _: &mut policy::Judged, said| {
                            if said == Said::Confirmed(true) {
                                Step::Judge(yes)
                            } else {
                                no.map_or_else(
                                    || Step::Over(Answer::fail(neue_core::ai::tool_tiers::DENIED)),
                                    Step::Judge,
                                )
                            }
                        });
                        self.running.push(Running { judged, stage: Stage::Asks(id, then), to, gone });
                        return;
                    }
                },
                Step::Replied(Reply::Done(answer)) => Step::Over(answer),
                Step::Replied(Reply::Threw(why)) if judged.caller.lab => {
                    let words = format!("The app failed running {}: {why}", judged.call.name);
                    Step::Over(Answer { summary: "Failed".into(), ..Answer::fail(words) })
                }
                Step::Replied(Reply::Offers(offering)) => {
                    guarded(app, judged.caller.law(), |app| Step::Replied(effects::under_profile(self, app, *offering)))
                }
                Step::Replied(Reply::Threw(why)) => {
                    Step::Over(Answer::fail(format!("{} failed: {why}", judged.call.name)))
                }
                Step::Replied(Reply::Asks(asked, then)) => {
                    let id = self.ask(app, asked);
                    let then = Box::new(|host: &mut Host, app: &mut App, judged: &mut policy::Judged, said| {
                        let mut desk = Desk { app, talk: &mut host.talk, caller: &judged.caller, book: None };
                        Step::Replied(then(&mut desk, said))
                    });
                    self.running.push(Running { judged, stage: Stage::Asks(id, then), to, gone });
                    return;
                }
                Step::Replied(Reply::Waits(mut waits)) => {
                    match wait(app, judged.caller.law(), Box::new(move |app: &mut App| waits(app).map(Step::Replied))) {
                        Ok(step) => step,
                        Err(waits) => {
                            self.running.push(Running { judged, stage: Stage::Waits(waits), to, gone });
                            return;
                        }
                    }
                }
                Step::Replied(Reply::Writes(writes)) => match self.pictured(app, &mut judged) {
                    Ok(()) => guarded(app, judged.caller.law(), |app| Step::Replied(writes(app))),
                    Err(why) => Step::Replied(Reply::Threw(why)),
                },
                Step::Over(answer) => {
                    let Answer { content, summary, is_error, pictures, .. } = self.finish(app, &judged, answer);
                    let mut result = ToolResult::new(&judged.call.id, &judged.call.name, &content);
                    (result.summary, result.is_error, result.pictures) = (summary, is_error, pictures);
                    self.answers_now(&judged);
                    let _ = to.0.send(Some(result));
                    return;
                }
            };
        }
    }

    /// The person asked, after whatever they are asked now (`AiState.ask`); the panel comes out for it.
    fn ask(&mut self, app: &mut App, asked: Asked) -> u64 {
        // At the duel table a question stands in the log's foot, not beside the page.
        let at_table = matches!(asked, Asked::Question { .. })
            && self.talk.session.as_ref().is_some_and(|s| s.mode == neue_core::ai::chat::MODE_DUEL)
            && app.page() == crate::shell::PageId::Duel;
        if self.aside {
            // The person looks at something else: they are told where it asks, and nothing comes before them.
            let which = self.talk.session.as_ref().map(apart::named).unwrap_or_default();
            app.note(format!("The swarm in {which} asks you something: open that conversation to answer."));
        } else if !at_table && !app.settings().ai.panel_open {
            app.update_settings(|s| s.ai.panel_open = true);
        }
        self.asks += 1;
        self.asked.push_back((self.asks, asked));
        self.asks
    }

    /// Every group in turn; none of them answering, that nothing here answers it.
    fn dispatched(&mut self, app: &mut App, judged: &mut policy::Judged) -> Step {
        let (groups, talk) = (&mut self.groups, &mut self.talk);
        let (name, input) = (judged.call.name.as_str(), &judged.input);
        guarded(app, judged.caller.law(), |app| {
            let mut desk = Desk { app, talk, caller: &judged.caller, book: judged.book.as_mut() };
            let reply = groups.iter_mut().find_map(|group| group.answer(&mut desk, name, input));
            Step::Replied(reply.unwrap_or_else(|| Reply::Done(Answer::fail(format!("Nothing here answers {name}.")))))
        })
    }
}

/// `AiState.tools`: the tools there are here: a phone or tablet has no crews, and a word to Claude is offered only while Claude at
/// the desk is on.
fn offered(app: &App, talk: &Talk) -> Vec<&'static neue_core::ai::tool_spec::ToolSpec> {
    let crew = neue_core::ai::crew_tools::names();
    let schedule = neue_core::ai::schedule_tools::names();
    let claude = neue_core::ai::claude_tools::names();
    let listens = talk.desk && app.settings().operator.on;
    ai_tools::offered(PHASE)
        .into_iter()
        .filter(|t| talk.desk || !(crew.contains(&t.name) || schedule.contains(&t.name)))
        .filter(|t| listens || !claude.contains(&t.name))
        .collect()
}

/// What is waited for, asked after once: what is ready already is not waited for.
fn wait(app: &mut App, law: Option<Rc<dyn Law>>, mut waits: Waits<Step>) -> Result<Step, Waits<Step>> {
    polled(app, law, &mut waits).ok_or(waits)
}

/// What is waited for, if it is ready.
fn polled(app: &mut App, law: Option<Rc<dyn Law>>, waits: &mut Waits<Step>) -> Option<Step> {
    let mut ready = true;
    let step = guarded(app, law, |app| match waits(app) {
        Poll::Ready(step) => step,
        Poll::Pending => {
            ready = false;
            Step::Over(Answer::default())
        }
    });
    // What the law puts back while it still waited ends the wait: gone on with, it would say that it was done.
    let refused = matches!(&step, Step::Over(answer) if answer.is_error);
    (ready || refused).then_some(step)
}

/// Whose hand a call of `caller`'s is at the deck.
fn hand(caller: &Caller) -> Hand {
    if caller.operator.is_some() { Hand::Claude } else { Hand::Ai }
}

/// `does`, with the edits it makes of the deck `hand`'s.
fn handed<R>(app: &mut App, hand: Hand, does: impl FnOnce(&mut App) -> R) -> R {
    let was = std::mem::replace(&mut app.builder.hand, hand);
    let did = does(app);
    app.builder.hand = was;
    did
}

/// `does`, and what it said if it broke down instead: a tool that fails is an answer, never the end of the app. Everything a call does in
/// the window goes through here, in as many pieces as it takes: where Claude at the desk made it, each is held to `law` by what it moves.
fn guarded(app: &mut App, law: Option<Rc<dyn Law>>, does: impl FnOnce(&mut App) -> Step) -> Step {
    let does = |app: &mut App| {
        held::held(|| does(app)).unwrap_or_else(|words| {
            app.mend();
            Step::Replied(Reply::Threw(words))
        })
    };
    let Some(law) = law else { return does(app) };
    under_law(app, |app| app, &*law, does).unwrap_or_else(|(why, done)| {
        Step::Over(Answer::fail(match done {
            Step::Over(answer) | Step::Replied(Reply::Done(answer)) if !answer.content.is_empty() => {
                format!("{why} The rest of it stands: {}", answer.content)
            }
            Step::Replied(Reply::Threw(words)) => format!("{why} It broke down too: {words}"),
            // It had more to do, to wait for or to ask.
            _ => format!("{why} It went no further; what it had done besides stands."),
        }))
    })
}

/// Whether a tool was called that is not answered yet: what it does to the deck is the window's to keep.
pub(crate) fn asked(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let waits = |host: &Host| {
        !host.running.is_empty() || !host.calls.sent.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
    };
    app.held::<Host>().is_some_and(waits)
}

/// The window's tick: what the runs asked for since, answered. Whether anything came of it.
pub(crate) fn hear(app: &mut App) -> bool {
    if app.held::<Host>().is_none() {
        return false;
    }
    app.with(|host: &mut Host, app| host.hear(app))
}

/// `ToolArgs.string(i, key)!!`: a field the call cannot do without. That it is there was asked before; one of another shape is
/// what Kotlin breaks down on, in its words.
pub(crate) fn must<'a>(i: &'a Object, key: &str) -> Result<&'a str, String> {
    neue_core::ai::tool_spec::string(i, key).ok_or_else(|| "NullPointerException".to_string())
}

/// `String.take(n)`: the first `n` UTF-16 units.
pub(crate) fn units(text: &str, n: usize) -> String {
    if text.len() <= n {
        return text.to_string();
    }
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    /// A call of Ai's that broke down where nothing of its own caught it left the person's next edits Ai's, which Ai's undo takes back
    /// unasked (LATER 62).
    #[test]
    fn what_the_person_does_after_a_call_broke_down_is_theirs() {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let broke = held::held(|| handed(&mut app, Hand::Ai, |_| panic!("a made-up fault")));
        assert!(broke.is_err() && app.builder.hand == Hand::Ai);
        app.mend();
        assert_eq!(app.builder.hand, Hand::Person);
    }
}
