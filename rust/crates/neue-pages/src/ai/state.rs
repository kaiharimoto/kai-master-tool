//! What Ai's panel knows (`AiState.kt`, `AiRun.kt`): the conversation on screen, the message being written, what the run is
//! doing, what it waits on the person for, and what is open. It is the app's, whatever page is on show.

use crate::effects::Effects;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::ai_modes;
use neue_core::ai::avatar::ai_mood::is_thanks;
use neue_core::ai::chat::{
    Activity, AiSession, ChatTurn, DECK_MODES, Image, MODE_CHAT, MODE_DUEL, MODE_EFFECTS, MODE_MATCH, MODE_PRESENT,
    MODE_PROFILE, MODE_REFACTOR, MODE_RESTYLE, MODE_RUBRIC, MODE_WORLD, MODE_WRITE, Role, ToolUse,
};
use neue_core::ai::check::fact_check::{self, Check};
use neue_core::ai::chessy::chessy::SlashCommand;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::schedules;
use neue_core::ai::operator_words;
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::proposals::proposals::Proposal;
use neue_core::ai::providers::providers;
use neue_core::ai::text::chat_follow::ChatFollow;
use neue_core::ai::text::chat_markdown::Block;
use neue_core::ai::text::markdown_memo::MarkdownMemo;
use neue_core::ai::unanswered;
use neue_core::ai::web::one_line;
use neue_core::duel::ai::cue;
use neue_core::duel::effects::fx_asks::FxAsked;
use neue_core::json::Element;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_store::secrets::Secrets;

use super::cards::Names;
use super::claude::Turn;
use super::context;
use super::demo::Demo;
use super::directory::{self, Directory, Listed};
use super::face;
use super::in_world::InWorld;
use super::joined;
use super::notice::Ended;
use super::pictures::Pictures;
use super::proposed::No;
use super::queue::{Attached, Message, Queue};
use super::recheck;
use super::reflect::{self, Reflections};
use super::review::{Lesson, Under};
use super::rows::{self, Entry};
use super::run::{Answer, Asked, Begin, Checked, Checking, Problem, Run, Told, Work};
use super::setup::{self, Line, Ways, Wizard};
use super::talk::thought_key;
use super::unsent::Unsent;
use super::video_key::Card;
use crate::library::now;
use crate::shell::{App, Field, Held, UNREACHED, Waker};
use crate::tools::{Calls, Host, Stood, helpers, told};

/// Said where the person speaks in a scheduled run's conversation before its report is there.
const NO_REPORT_YET: &str = "The scheduled run has not reported yet, so this is a conversation of its own.";
/// The cards whose effects the person has asked for (`Effects.asked`).
const ASKED: &str = "effects/asked.json";

/// Where the conversation is scrolled to: the row at the top of its box and how far into it, or its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The row, and how many pixels of it are above the box; less than none for the paper over the first.
    Row(usize, i32),
    /// The end, which it stays at as words arrive.
    End,
    /// Its beginning, as it is come back to, until something is added to it.
    Top,
}

/// A cue at the duel's table, as it is sent ([`AiState::at_the_table`]).
pub(crate) struct Cued<'a> {
    /// What the person said, or its button did.
    pub words: &'a str,
    /// What the table tells with it, a line each.
    pub context: Vec<String>,
    /// The duel's own conversation, by its id.
    pub session: Option<&'a str>,
    /// A new one is begun, whatever is open.
    pub fresh: bool,
    /// The person's own words, whose answer is coaching and is checked.
    pub asked: bool,
    /// It hands Ai the move, so that its answer is that and no more.
    pub handed: bool,
    /// How its decks play, told once a conversation.
    pub guide: Option<Guide>,
}

/// What Ai knows of the decks at the table, made only where the conversation has not been given it.
pub(crate) struct Guide {
    /// The decks it is of.
    pub key: String,
    /// It, in words.
    #[allow(clippy::type_complexity)]
    pub block: Box<dyn FnOnce(&mut App) -> String>,
}

/// Something the run waits on the person for, with what they have said to it so far.
pub(super) struct Ask {
    pub id: u64,
    pub what: Asked,
    /// Whether a tool asks it, and not the run itself.
    pub of_tool: bool,
    /// The options chosen, where more than one may be.
    pub picked: Vec<String>,
    /// What is typed in answer.
    pub own: Field,
    /// Until when, on the window's clock, it is only read, where it took another's place with nobody's press ([`SETTLES`]).
    pub settles: Option<i64>,
    /// Whether all that it was given is on show, and not what fits a card.
    pub whole: bool,
}

/// How long what comes in another's place by itself takes no answer: a hand may be on its way to the one that stood there (B1387).
pub(super) const SETTLES: i64 = 1_500;

/// What the run has said and not yet put in the conversation.
#[derive(Default)]
pub(super) struct Live {
    pub written: String,
    pub reasoning: String,
    pub activity: Vec<Activity>,
    /// What it is doing, in words.
    pub working: Option<String>,
    /// The tool that runs, by its name, for its face.
    pub tool: Option<String>,
    pub status: Option<String>,
    /// It said something the person is still to read once it is over.
    noticed: bool,
    memo: RefCell<MarkdownMemo>,
    read: RefCell<(usize, Rc<Vec<Block>>)>,
}

impl Live {
    /// The words so far as blocks: only their end is read again as more arrive.
    pub fn blocks(&self) -> Rc<Vec<Block>> {
        let mut read = self.read.borrow_mut();
        if read.0 != self.written.len() {
            *read = (self.written.len(), Rc::new(self.memo.borrow_mut().parse(&self.written, true)));
        }
        Rc::clone(&read.1)
    }
}

/// What stands under a conversation, as a picture of it is asked for ([`AiState::stand`]).
#[derive(Default)]
pub struct Standing {
    /// What is written in the box.
    pub draft: String,
    /// The plan.
    pub todos: Vec<String>,
    /// What it is doing; none when it is at rest.
    pub working: Option<String>,
    /// The words so far.
    pub streaming: String,
    /// The thinking so far.
    pub reasoning: String,
    /// What it did on its own side.
    pub activity: Vec<Activity>,
    /// The messages waiting, each with its pictures.
    pub queued: Vec<(String, Vec<Attached>)>,
    /// The pictures beside what is written in the box.
    pub attached: Vec<Attached>,
    /// The connection, its setting and the model that answered.
    pub served: Option<(String, String, String)>,
    /// What it waits on the person for.
    pub asked: Option<Asked>,
    /// What went wrong.
    pub problem: Option<Problem>,
    /// What it says at the end.
    pub notice: Option<String>,
}

/// A summary asked for while an answer was on its way.
struct Compact {
    /// The conversation it was asked in: it sums up no other.
    of: String,
    /// What it must keep, in the words of whoever asked.
    focus: Option<String>,
}

/// Which of the panel's fields has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Writing {
    /// The message box.
    Box,
    /// The answer to a question.
    Own,
    /// The assistant's name, in the head.
    Name,
    /// The search behind More.
    Find,
    /// The key videos are watched with, in its box under the answer.
    Video,
    /// One of the setup's.
    Setup(Line),
}

/// Something of a run's that its face wears for a moment, and that Chessy counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Passed {
    /// The person sent something, and whether it was thanks.
    Asked { thanks: bool },
    /// An answer landed whole, and whether it was a chat's.
    Answered { chat: bool },
    /// The person stopped it.
    Stopped,
}

/// The rows' heights at a width, by what each says: so a row that has been measured is not measured again.
pub(super) type Heights = RefCell<(i32, HashMap<u64, i32>)>;

/// A conversation, when it changed, whether a sync was under way and when the last one ended.
pub(super) type LastWritten = (String, i64, bool, Option<i64>);

/// The answers nothing checked, and what they were read from: the turns' own count and whether a run is on.
type Unchecked = ((u64, bool), Rc<Vec<Check>>);

/// A minute, in milliseconds.
const MINUTE: i64 = 60_000;

/// How long nothing has been heard of the model while it is what is waited for, on the window's clock (LATER 41).
#[derive(Default)]
struct Silence {
    /// Since when; none while nothing of its is waited for.
    since: Option<i64>,
    /// How many whole minutes of it are said.
    minutes: i64,
}

impl Silence {
    /// `waits` for its provider's words at `time`, some of them just `heard`. Whether what is said of it is another.
    fn passes(&mut self, waits: bool, heard: bool, time: i64) -> bool {
        if heard || !waits {
            self.since = None;
        }
        let was = self.minutes;
        self.minutes = if waits { (time - *self.since.get_or_insert(time)) / MINUTE } else { 0 };
        self.minutes != was
    }
}

/// Ai's panel.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // What is open and what is under way, each read alone.
pub struct AiState {
    /// When it was first asked for in this run of the app, before anything ran.
    pub(super) opened_at: i64,
    /// How many runs are over, for talk mode to follow ([`super::hearing`]).
    pub(super) ends: Ends,
    silence: Silence,
    session: Option<AiSession>,
    /// Whether another device wrote the conversation last, and what that was asked for ([`super::talk`]).
    pub(super) elsewhere: RefCell<Option<(LastWritten, bool)>>,
    /// Counted on each time another conversation, or more of it, is on screen.
    pub(super) told_at: u64,
    rows: Rc<Vec<Entry>>,
    /// Whether it holds proposals whose books were not looked in since it was put on screen.
    pub(super) unsettled: bool,
    /// The message being written.
    pub(super) draft: Field,
    /// What was half written as the app was last left, until its conversation is opened again.
    pub(super) unsent: Unsent,
    pub(super) writing: Option<Writing>,
    /// The name being written, in the head.
    pub(super) naming: Field,
    /// The pictures that go with the message.
    pub(super) attached: Vec<Attached>,
    /// The pictures being made ready, and the conversation's own as they are drawn.
    pub(super) pictures: Pictures,
    /// The files of those drawn since they were last looked for.
    pub(super) wanted: RefCell<Vec<String>>,
    /// Whether pictures were put back in the box since that was last looked at.
    pub(super) crowded: Cell<bool>,
    pub(super) queue: Queue,
    pub(super) live: Live,
    pub(super) asks: Option<Ask>,
    pub(super) problem: Option<Problem>,
    pub(super) notice: Option<String>,
    /// The answer that ended last, until the window has told of it ([`super::notice`]).
    pub(super) ended: Option<Ended>,
    /// Ai's plan for the job in hand.
    pub(super) todos: Vec<String>,
    /// The connection, its setting and the model the provider said answered.
    pub(super) served: Option<(String, String, String)>,
    /// The thoughts opened and folded by hand, by how each begins.
    pub(super) thoughts: HashMap<String, bool>,
    /// The checks and summaries opened, by their row.
    pub(super) opened: HashSet<usize>,
    pub(super) history_open: bool,
    /// "What can you do?", while it plays in the conversation's place.
    pub(super) demo: Option<Demo>,
    pub(super) directory: Directory,
    /// The conversations' lines as they were last read.
    pub(super) listed: Listed,
    /// Whether the builder's groups stand in the conversation's place (`builderAiGroups`).
    pub(super) groups_shown: bool,
    /// The cards whose effects the person has asked for, as they were kept when the panel was first shown.
    pub(super) asked: FxAsked,
    /// The offers to write effects the person has put off (`Effects.declined`).
    pub(super) not_now: HashSet<String>,
    /// What came of each Apply pressed while the app is open, by its proposal.
    pub(super) applied: HashMap<String, String>,
    /// The proposals made on the builder while the app is open, whether or not their book took it.
    pub(crate) made: HashSet<String>,
    /// What the games since say of the proposals applied, by the proposal.
    pub(super) since: HashMap<String, String>,
    /// What the person said no to about the cards of each proposal on screen, and how that stands to it.
    pub(super) beside: HashMap<String, (Vec<String>, No)>,
    /// The tokens the conversation is, counted once for as many turns as it has.
    counted: Cell<Option<(usize, i64)>>,
    /// The answers nothing checked ([`AiState::not_checked`]), and what they were read from.
    unchecked: RefCell<Option<Unchecked>>,
    run: Option<Box<dyn Run>>,
    /// Ai's own computer, which asks here and shows what is said.
    pub(super) in_world: InWorld,
    /// The conversations left that are read back for what to remember.
    pub(super) reflections: Reflections,
    /// The conversation last written in, and what it was about then: of this run of the app, as a conversation keeps none of it.
    stood: Option<(String, Stood)>,
    /// The lesson under way, when the conversation on screen is one.
    pub(super) lesson: Option<Lesson>,
    /// The lessons the app was closed in, until the person has answered for each.
    pub(super) late: Vec<Lesson>,
    /// Whether the disk has the lessons otherwise, for an app that is ended now.
    pub(super) lessons_unkept: bool,
    /// The reviews a later one came before the person over, the newest last (`reviewsUnder`).
    pub(super) under: Vec<Under>,
    /// The lesson that Finish asked for its report, until that answer is done (`wrapping`): its conversation.
    pub(super) wrapping: Option<String>,
    /// The box for the key a video needed, under the answer (`videoKeyAsked`).
    pub(super) video: Option<Card>,
    /// The setup, and whether the panel shows it in the conversation's place.
    pub(super) wizard: Wizard,
    pub(super) wizard_open: bool,
    /// What the setup reaches the machine and the network by.
    pub(super) ways: Option<Arc<dyn Ways>>,
    /// Where keys are kept; none where nothing is kept.
    pub(crate) secrets: Option<Secrets>,
    /// The name it was given since the conversation on screen began (`renamedTo`): what it was begun with is never written
    /// again, so the next message says so, once.
    pub(super) renamed: Option<String>,
    /// What of Ai's knowledge was put in front of a conversation and is not yet weighed for writes that wait there.
    given: Vec<(String, KnowledgeReach)>,
    /// The conversation being answered, while one is.
    answering: Option<String>,
    /// The conversation whose answer was stopped, until the library of effects has heard of it.
    pub(crate) stopped: Option<String>,
    /// What the run under way is to do, and how many messages were summed up as it began.
    does: (Work, i32),
    /// A summary asked for while it answered (`pendingCompact`), and what it must keep: made once the answer is done, and gone
    /// with one that is stopped or fails.
    compacts: Option<Compact>,
    /// The connection it is answered on and its setting, as they were when it began.
    answers_on: Option<(String, String)>,
    /// Conversations whose run was stopped where Claude had spoken, for Claude to be told of; without its words once
    /// everything is forgotten.
    cut: Vec<(String, Option<AiSession>)>,
    waker: Option<Waker>,
    /// A check of the last answer is under way.
    checking: bool,
    /// As it was last drawn, that check only waited yet.
    check_waited: bool,
    /// The last thing sent at the duel's table was the person's own words, and not a cue (`duelAsked`).
    duel_asked: bool,
    /// How many answers have begun, so that one can be told from the next.
    runs: u64,
    /// The answer under way was handed the move at the duel's table, by a cue or by its seat's turn; not asked in words.
    handed: bool,
    /// The way from the run under way to the tools.
    calls: Option<Calls>,
    /// How many turns that hold queued words the conversation had when it was last told.
    queued_turns: usize,
    follow: Follow,
    /// How many rows it had when it was last come back to; none until it is drawn.
    come: Cell<Option<usize>>,
    pub(super) place: Cell<Option<Place>>,
    /// Whether the conversation's end is on show, as it was last drawn.
    pub(super) at_end: Cell<bool>,
    pub(super) names: Names,
    pub(super) heights: Heights,
    /// What passed since its face last looked ([`super::face::follow`]).
    pub(super) passed: Vec<Passed>,
    /// What of the panel's the pointer is on, by its name.
    pub(super) over: Option<String>,
    /// This is no panel, but one of [`super::apart`]: it is answered on the connection it began on, whatever the panel's is by now.
    aside: bool,
}

/// How many runs came to their answer, and how many ended short: stopped, gone wrong, or never begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Ends {
    pub landed: u64,
    pub short: u64,
}

impl Held for AiState {
    fn make(app: &App) -> Self {
        let kept = app.folder.as_ref().and_then(|root| String::from_utf8(root.read(ASKED).ok()?).ok());
        let mut unsent = Unsent::read(app.folder.as_ref());
        // It opens on no conversation, and what was written to none is back at once.
        let draft = Field::new(unsent.take(None, &[]).unwrap_or_default());
        let opened_at = crate::library::now();
        // The lessons an app before this one was closed in, and nobody has answered for.
        let late = app.folder.as_ref().map(super::left::read).unwrap_or_default();
        AiState { opened_at, draft, unsent, asked: FxAsked::decode(kept.as_deref()), late, ..AiState::default() }
    }
}

/// Whether the conversation keeps up with Ai; at first it does.
struct Follow(ChatFollow);

impl Default for Follow {
    fn default() -> Self {
        Follow(ChatFollow::new(true))
    }
}

impl AiState {
    /// The conversation on screen.
    pub fn session(&self) -> Option<&AiSession> {
        self.session.as_ref()
    }

    /// The tokens it is, by the provider's count when it gave one, else an estimate of the app's own.
    pub(super) fn used(&self, app: &App, session: &AiSession) -> i64 {
        let turns = session.turns.len();
        match self.counted.get() {
            Some((of, used)) if of == turns => used,
            _ => {
                let used = super::panel::total(app, session);
                self.counted.set(Some((turns, used)));
                used
            }
        }
    }

    /// Every tool result so far sent cut short from now on (`clearToolResults`); the conversation keeps them whole.
    pub(super) fn clear_results(&mut self, app: &mut App) {
        let Some(session) = &mut self.session else { return };
        session.cleared_before = i32::try_from(session.turns.len()).unwrap_or(i32::MAX);
        session.context = 0;
        self.counted.set(None);
        let before = session.cleared_before;
        let runs = self.answering.is_some() && self.run.as_mut().is_some_and(|run| run.clear_results(before));
        if !runs
            && let Some(root) = &app.folder
            && let Err(why) = super::directory::keep(root, session)
        {
            app.note(format!("The conversation could not be kept: {why}"));
        }
        self.notice =
            Some("Old tool results are sent cut short from now on; the conversation keeps them whole.".to_string());
    }

    /// A scheduled run's report kept in the conversation on screen, where `conversation` is that one: kept beside it, the next save
    /// of this copy would write over it. Whether it was.
    pub fn takes_report(&mut self, app: &mut App, conversation: &str, words: &str, now: i64) -> bool {
        let Some(open) = self.session.as_ref().filter(|s| s.id == conversation) else { return false };
        let next = schedules::reported(open, words, now);
        if self.answering.is_some() && self.run.as_mut().is_some_and(|run| run.reported(words, now)) {
            return true;
        }
        if let Err(why) = self.keeps(app, &next) {
            app.note(format!("The conversation could not be kept: {why}"));
        }
        self.show(Some(next));
        true
    }

    /// The model the provider last said answered.
    pub fn answered_by(&self) -> Option<&str> {
        self.served.as_ref().map(|(_, _, served)| served.as_str())
    }

    /// `checksShown(session)`, less the checks that were made: the word that no check was, under each answer of a plan's command-line
    /// app that would have had one (B1397). The switch says on, so an answer nothing checked is never left to look like one that
    /// was.
    pub(crate) fn not_checked(&self, prefs: &AiPrefs) -> Rc<Vec<Check>> {
        let Some(session) = self.session.as_ref().filter(|_| prefs.fact_check) else { return Rc::default() };
        let table = session.mode == MODE_DUEL;
        let on = prefs.connections.iter().find(|c| Some(&c.id) == session.connection.as_ref());
        if session.mode != MODE_CHAT && !table || !on.is_some_and(super::context::runs_as_cli) {
            return Rc::default();
        }
        let of = (self.told_at, self.running());
        let mut kept = self.unchecked.borrow_mut();
        if let Some((_, all)) = kept.as_ref().filter(|(was, _)| *was == of) {
            return all.clone();
        }
        let all = Rc::new(fact_check::not_run(&session.turns, &session.checks, self.running(), table));
        *kept = Some((of, all.clone()));
        all
    }

    /// The proposals at these rows as they stand now.
    pub(super) fn became_of(&mut self, now: Vec<(usize, Proposal)>) {
        if now.is_empty() {
            return;
        }
        let mut rows = self.rows.to_vec();
        for (row, p) in now {
            if let Some(Entry::Proposed(was)) = rows.get_mut(row) {
                **was = p;
            }
        }
        self.rows = Rc::new(rows);
    }

    pub(super) fn rows(&self) -> &[Entry] {
        &self.rows
    }

    /// What stands under the conversation put there as it is, for a picture: nothing runs.
    pub fn stand(&mut self, standing: Standing) {
        let Standing {
            draft,
            todos,
            working,
            streaming,
            reasoning,
            activity,
            queued,
            attached,
            served,
            asked,
            problem,
            notice,
        } = standing;
        self.attached = attached;
        self.draft = Field::new(draft);
        self.todos = todos;
        self.answering = working.as_ref().map(|_| String::new());
        self.live = Live { written: streaming, reasoning, activity, working, ..Live::default() };
        for (words, pictures) in queued {
            self.queue.push(&words, pictures, now());
        }
        self.served = served;
        self.asks = asked.map(|what| Ask {
            id: 0,
            what,
            of_tool: false,
            picked: Vec::new(),
            own: Field::default(),
            settles: None,
            whole: false,
        });
        self.problem = problem;
        self.notice = notice;
    }

    /// The conversation on screen is left for `next`, another or a new one, and read back for what to remember of it. A lesson
    /// begun leaves it too, and never comes here: what a chat taught is no part of what the lesson learned.
    pub(super) fn leaves_for(&mut self, next: Option<&str>) {
        if let Some(left) = self.session.as_ref().filter(|s| Some(s.id.as_str()) != next) {
            let about = self.stood.as_ref().filter(|(id, _)| *id == left.id).map(|(_, stood)| stood.clone());
            self.reflections.left(left, about);
        }
    }

    /// The conversation put on screen as it is.
    pub fn show(&mut self, session: Option<AiSession>) {
        if self.session.as_ref().map(|s| &s.id) != session.as_ref().map(|s| &s.id) {
            self.thoughts = HashMap::new();
            self.opened = HashSet::new();
            self.follow = Follow::default();
            self.place.set(None);
            self.gives_back(session.as_ref());
        }
        self.told_at += 1;
        self.counted.set(None);
        self.queued_turns = session.as_ref().map_or(0, queued_turns);
        self.rows = Rc::new(session.as_ref().map_or_else(Vec::new, rows::rows));
        self.unsettled = self.rows.iter().any(|row| matches!(row, Entry::Proposed(_)));
        if let Some(session) = &session {
            self.directory.follows(session);
        }
        self.session = session;
    }

    /// `stored(id)`: the newest there is of a conversation: the one on screen, one still on its way to the disk, or its file.
    pub(super) fn newest(&self, app: &App, id: &str) -> Option<AiSession> {
        let on = self.session().filter(|on| on.id == id).cloned();
        on.or_else(|| self.run.as_ref()?.stored(id)).or_else(|| directory::load(app.folder.as_ref()?, id))
    }

    /// The conversation kept as `file` was gone on with on another device, and has come as `text`: put on screen where it is the one
    /// there, so that the next message is said after it and not over it. False where it may not take the file's place yet: Ai
    /// works in it, it holds what its file does not, or something said in it is still on its way to the disk, which would be written
    /// over what came.
    pub(crate) fn came_elsewhere(&mut self, app: &App, file: &str, text: &str) -> bool {
        let safe = neue_core::ai::memory::ai_memory::safe_id;
        if self.answering.as_ref().is_some_and(|id| safe(id) == file) {
            return false;
        }
        let came = directory::read(text);
        let on = self.session().filter(|on| safe(&on.id) == file);
        let id = on.or(came.as_ref()).map_or(file, |of| &of.id);
        if self.run.as_ref().is_some_and(|run| run.saving(id)) {
            return false;
        }
        let Some(on) = on else { return true };
        if self.running() {
            return false;
        }
        let kept = app.folder.as_ref().is_some_and(|root| directory::is_as_kept(root, on));
        let Some(came) = came.filter(|_| kept) else { return false };
        self.show(Some(came));
        true
    }

    /// What was half written to `session` when the app was last left, back in the box. Where that holds other words
    /// now, it goes on waiting.
    fn gives_back(&mut self, session: Option<&AiSession>) {
        if kotlin::is_blank(self.draft.text())
            && let Some(words) = self.unsent.take(session.map(|s| s.id.as_str()), session.map_or(&[], |s| &s.turns))
        {
            self.draft = Field::new(words);
        }
    }

    /// Forget everything: what runs is stopped, nothing that waits to be kept is written after this, and no conversation is
    /// shown.
    pub(super) fn forgets(&mut self) {
        self.stop();
        self.unsent.forget_all();
        // Claude hears that a turn of its has ended, and not a word of what is forgotten.
        self.cut.iter_mut().for_each(|(_, left)| *left = None);
        // What it learned is deleted, not offered.
        self.lesson = None;
        if let Some(run) = &mut self.run {
            run.forget();
            run.uncheck();
        }
        self.checking = false;
        self.show(None);
        self.reflections.end();
    }

    /// Whether an answer or a check is under way in the conversation called `id`, which holds it as it was when it began.
    pub(super) fn works_in(&self, id: &str) -> bool {
        self.answering.as_deref() == Some(id) || self.checking && self.session().is_some_and(|on| on.id == id)
    }

    /// Whether a connection's model runs its own loop.
    pub(super) fn own_loop(&self, connection: &AiConnection) -> bool {
        self.run.as_ref().is_some_and(|run| run.own_loop(connection))
    }

    /// A conversation left kept as it is now.
    pub(super) fn keeps(&self, app: &App, session: &AiSession) -> Result<(), String> {
        if self.run.as_ref().is_some_and(|run| run.keeps(session)) {
            return Ok(());
        }
        super::directory::keep(app.folder.as_ref().ok_or("there is no folder")?, session)
    }

    /// The proposals on screen held to their books and to the person's noes once more.
    pub(crate) fn looks_again(&mut self) {
        self.unsettled = self.rows.iter().any(|row| matches!(row, Entry::Proposed(_)));
    }

    /// What it waits on the person for.
    pub fn asked(&self) -> Option<&Asked> {
        self.asks.as_ref().map(|ask| &ask.what)
    }

    /// Ai's plan for the job in hand, a line an item.
    pub fn plan(&self) -> &[String] {
        &self.todos
    }

    /// What went wrong, in the panel's words.
    pub fn wrong(&self) -> Option<&str> {
        self.problem.as_ref().map(|problem| problem.message.as_str())
    }

    /// The answer under way, wherever it was asked: which it is, and whether it was handed the move at the duel's table.
    pub(crate) fn under_way(&self) -> Option<(u64, bool)> {
        self.running().then_some((self.runs, self.handed))
    }

    /// Whether what went wrong is the connection's key or login.
    pub fn wrong_key(&self) -> bool {
        self.problem.as_ref().is_some_and(|problem| problem.auth)
    }

    /// What it says at the end of an answer.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// What stands in the message box.
    pub fn in_the_box(&self) -> &str {
        self.draft.text()
    }

    /// Whether an answer is on its way.
    pub fn running(&self) -> bool {
        self.answering.is_some()
    }

    /// For how many whole minutes nothing has come of the model that is waited for; none under one.
    pub(super) fn silent_for(&self) -> Option<i64> {
        Some(self.silence.minutes).filter(|minutes| *minutes > 0)
    }

    /// When the next whole minute of it is over.
    pub(super) fn silent_until(&self) -> Option<i64> {
        self.silence.since.map(|since| since + (self.silence.minutes + 1) * MINUTE)
    }

    /// What it is doing while it answers, where it says.
    pub(super) fn doing(&self) -> Option<&str> {
        self.live.working.as_deref().or(self.live.status.as_deref())
    }

    /// What answers from now on; what was running before it stops.
    pub fn runs_on(&mut self, run: Box<dyn Run>) {
        self.stop();
        self.run = Some(run);
    }

    /// The person let go of the conversation with its end on show, or not (`ChatFollow.readerScrolled`).
    pub(super) fn scrolled_by_hand(&mut self, at_end: bool) {
        self.follow.0.reader_scrolled(at_end);
    }

    /// Where the conversation stands: at its end while the reader does.
    ///
    /// Kotlin's list follows what is added to it, and is made anew each time the panel shows a conversation: so one that is
    /// come back to stands at its beginning, however far it was read, until something is added.
    pub(super) fn stands(&self, rows: usize) -> Place {
        if self.come.get().is_none() {
            self.come.set(Some(rows));
        }
        if !self.follow.0.following() {
            return self.place.get().unwrap_or(Place::End);
        }
        if self.come.get() == Some(rows) && self.live.written.is_empty() { Place::Top } else { Place::End }
    }

    /// The conversation is shown again, after something stood in its place or the panel was put away.
    pub(super) fn come_back(&mut self) {
        self.come.set(None);
        self.follow = Follow::default();
        self.place.set(None);
        self.demo_again();
    }

    /// The connection's own model is asked before the queue is read (`queueMidRun`).
    pub(super) fn reads_queue(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.reads_queue())
    }

    /// The words the box holds and the pictures with them sent (`submit`): at once when Ai is idle, else queued, never dropped
    /// and never an interruption.
    pub(super) fn submit(app: &mut App) {
        // A whole message that is a command is the app's, never the model's, and is never queued.
        let command = app.held::<AiState>().filter(|ai| ai.attached.is_empty() && !ai.pictures.preparing());
        if let Some(command) = command.and_then(|ai| SlashCommand::parse(ai.draft.text())) {
            app.with(|ai: &mut AiState, _| ai.draft = Field::default());
            face::command(app, command);
            return;
        }
        if app.settings().ai.connection().is_none() {
            setup::open(app, false);
            return;
        }
        app.with(|ai: &mut AiState, app| {
            // Kotlin sends the words without it, and leaves it in the box.
            if ai.pictures.preparing() {
                app.note(super::pictures::READING);
                return;
            }
            if !ai.running() {
                ai.send(app);
                return;
            }
            let words = kotlin::trim(ai.draft.text()).to_string();
            if words.is_empty() && ai.attached.is_empty() {
                return;
            }
            let pictures = std::mem::take(&mut ai.attached);
            ai.queue.push(&words, pictures, now());
            ai.draft = Field::default();
            ai.writing = Some(Writing::Box);
        });
        // Sent, they are not to come back as half written should the app be ended before it is next out of sight; and queued, they
        // are on the disk at once, for it may be ended before Ai reads them (B1273).
        super::hands::keep_unsent(app);
    }

    /// What the box holds, sent (`send`). Whether it was.
    pub(super) fn send(&mut self, app: &mut App) -> bool {
        let words = kotlin::trim(self.draft.text()).to_string();
        self.says(app, &words, "")
    }

    /// `words` put in the conversation and answered (`sendTurn`). Said by somebody else (`by`: the crew's supervisor, a crew's
    /// start by Claude), they are marked as that one's and never take the person's box: what they were writing and the pictures
    /// beside it stay. Whether they were sent.
    pub(super) fn says(&mut self, app: &mut App, words: &str, by: &str) -> bool {
        let Some((session, connection)) = self.writes_turn(app, words, by) else { return false };
        self.begin(app, session, connection, Work::Answer);
        true
    }

    /// Whether another conversation may come in the place of this one with nobody's answer cut off: nothing answers, or what does goes on
    /// without the panel.
    pub(super) fn may_leave(&self, app: &App) -> bool {
        let own = |s: &AiSession| self.lesson.is_none() && super::crews::outlives(app, &s.id);
        !self.running() || (self.session.as_ref().is_some_and(own) && self.another().is_some())
    }

    /// The connection that would answer: the one in use; outside the panel the conversation's own, as it is now.
    pub(super) fn connection(&self, app: &App) -> Option<AiConnection> {
        let prefs = &app.settings().ai;
        if !self.aside {
            return prefs.connection().cloned();
        }
        let on = self.session.as_ref()?.connection.as_ref()?;
        prefs.connections.iter().find(|c| c.id == *on).cloned()
    }

    /// One that stands beside the panel, answered by `run`.
    pub(super) fn aside(run: Box<dyn Run>) -> Self {
        AiState { run: Some(run), aside: true, ..AiState::default() }
    }

    /// Another run like the panel's own; none where there can be but one.
    pub(super) fn another(&self) -> Option<Box<dyn Run>> {
        self.run.as_ref()?.another()
    }

    /// The conversation kept as `id`, standing beside the panel with the plan it last set out.
    pub(super) fn beside(&self, app: &App, id: &str) -> Option<Self> {
        let session = self.newest(app, id)?;
        let mut ai = Self::aside(self.another()?);
        ai.todos = super::apart::last_plan(&session);
        ai.show(Some(session));
        Some(ai)
    }

    /// The conversation and all of its run changed with `other`'s. What is the panel's stays: its box, what is behind More, the setup.
    pub(super) fn trades(&mut self, other: &mut Self) {
        use std::mem::swap;
        swap(&mut self.session, &mut other.session);
        swap(&mut self.rows, &mut other.rows);
        swap(&mut self.unsettled, &mut other.unsettled);
        swap(&mut self.queue, &mut other.queue);
        swap(&mut self.live, &mut other.live);
        swap(&mut self.asks, &mut other.asks);
        swap(&mut self.problem, &mut other.problem);
        swap(&mut self.notice, &mut other.notice);
        swap(&mut self.todos, &mut other.todos);
        swap(&mut self.served, &mut other.served);
        swap(&mut self.thoughts, &mut other.thoughts);
        swap(&mut self.opened, &mut other.opened);
        swap(&mut self.video, &mut other.video);
        swap(&mut self.run, &mut other.run);
        swap(&mut self.renamed, &mut other.renamed);
        swap(&mut self.given, &mut other.given);
        swap(&mut self.stood, &mut other.stood);
        swap(&mut self.answering, &mut other.answering);
        swap(&mut self.does, &mut other.does);
        swap(&mut self.compacts, &mut other.compacts);
        swap(&mut self.answers_on, &mut other.answers_on);
        swap(&mut self.checking, &mut other.checking);
        swap(&mut self.duel_asked, &mut other.duel_asked);
        swap(&mut self.handed, &mut other.handed);
        swap(&mut self.calls, &mut other.calls);
        swap(&mut self.queued_turns, &mut other.queued_turns);
        // Each is another than either was: nothing read off the one stands for the other.
        let next = self.told_at.max(other.told_at) + 1;
        (self.told_at, other.told_at) = (next, next + 1);
        let runs = self.runs.max(other.runs) + 1;
        (self.runs, other.runs) = (runs, runs);
        for one in [&mut *self, other] {
            one.counted.set(None);
            *one.unchecked.borrow_mut() = None;
            one.follow = Follow::default();
            one.come.set(None);
            one.place.set(None);
        }
    }

    /// What a run that stood beside the panel put in a box of its own, in the person's.
    pub(super) fn has_back(&mut self, from: &Self) {
        self.back_in_box(&[from.draft.text().to_string()], "\n\n");
        self.attach_all(from.attached.clone());
        self.ends.landed += from.ends.landed;
        self.ends.short += from.ends.short;
    }

    /// `sendTurn(text, by, start = false)`: the turn written and on show, and nothing begun: the conversation it is in, and the
    /// connection that would answer.
    fn writes_turn(&mut self, app: &mut App, words: &str, by: &str) -> Option<(AiSession, AiConnection)> {
        let words = kotlin::trim(words).to_string();
        let own_words = by.is_empty();
        if (words.is_empty() && (!own_words || self.attached.is_empty())) || self.running() {
            return None;
        }
        let connection = self.connection(app)?;
        let at = now();
        // A match of two of them is read, never carried on, and another connection's conversation is left as it was.
        // A scheduled run's was held on none: whoever answers what is said to its report has it from here on (B477).
        let run = |s: &AiSession| s.connection.is_none() && schedules::is_run(s);
        let own = |s: &AiSession| {
            (s.connection.as_deref() == Some(&connection.id) || run(s) && !schedules::owed(s)) && s.mode != MODE_MATCH
        };
        let early = self.session.as_ref().is_some_and(|s| run(s) && schedules::owed(s));
        let mut session = self.session.clone().filter(own).unwrap_or_else(|| begun(&connection.id, at));
        self.problem = None;
        self.live.status = None;
        self.notice = early.then(|| NO_REPORT_YET.to_string());
        let kept = |of: &Attached| {
            let root = app.folder.as_ref().ok_or("The picture could not be kept: this window has no folder.")?;
            super::pictures::keep(root, &session.id, of)
        };
        let pictures: &[Attached] = if own_words { &self.attached } else { &[] };
        let images = match pictures.iter().map(kept).collect::<Result<Vec<Image>, String>>() {
            Ok(images) => images,
            // It stays in the box: a message without its picture says something else.
            Err(why) => {
                app.note(why);
                return None;
            }
        };
        if own_words {
            self.draft = Field::default();
            self.attached = Vec::new();
            // The person speaking where Claude has been talking closes Claude's thread there.
            super::claude::person_spoke(app, &session);
        }
        self.passed.push(Passed::Asked { thanks: own_words && is_thanks(&words) });
        let renamed = self.renamed.take();
        let mut given = Vec::new();
        let on = app.with(|host: &mut Host, app| host.deck_kept_to(app, &session.id, false));
        self.stood = Some((session.id.clone(), told::stood(app, &session, on.as_ref())));
        let of = (renamed.as_deref(), on.as_ref());
        let context = told::message(app, &mut session, &connection, &words, of, &mut given);
        app.with(|host: &mut Host, app| host.told_what_is_open(app, &session.id));
        session.connection = Some(connection.id.clone());
        self.given.extend(given.into_iter().map(|reach| (session.id.clone(), reach)));
        // Claude's are led by Claude's lead, so that the model sees who spoke; any other's come led by whoever says them.
        let words = if by == operator_words::BY { operator_words::led(&words) } else { words };
        let mut turn = ChatTurn::user(&words, Some(&context), at, images);
        turn.by = by.to_string();
        session.turns.push(turn);
        session.updated_at = at;
        let session = session.titled();
        self.show(Some(session.clone()));
        Some((session, connection))
    }

    /// `claudeSays(words, fresh)`.
    pub(super) fn claude_says(&mut self, app: &mut App, words: &str, fresh: bool) -> Option<Turn> {
        if self.running() || app.settings().ai.connection().is_none() {
            return None;
        }
        if fresh {
            // Where the person was writing they go on writing.
            let writing = self.writing;
            self.new_chat(app);
            self.writing = writing;
        }
        let before = self.session.as_ref().map(|s| s.id.clone());
        let (session, _) = self.writes_turn(app, words, operator_words::BY)?;
        let at = session.turns.last()?.at;
        Some(Turn { begun: before.as_ref() != Some(&session.id), conversation: session.id, at })
    }

    /// `answerClaude(conversation)`.
    pub(super) fn answers_claude(&mut self, app: &mut App, conversation: &str) -> Result<(), String> {
        let session = self.session.clone().filter(|s| s.id == conversation && !self.running());
        let session = session.filter(|s| s.turns.last().is_some_and(|turn| turn.by == operator_words::BY));
        let session = session.ok_or("the person spoke in the panel before Ai began.")?;
        let connection = app.settings().ai.connection().cloned().ok_or("Ai has no connection in the panel.")?;
        self.begin(app, session, connection, Work::Answer);
        if self.running() {
            return Ok(());
        }
        Err(self.problem.as_ref().map_or_else(|| "it could not begin.".to_string(), |p| p.message.clone()))
    }

    /// `sendDuel`: a cue sent in the duel's own conversation, begun where there is none, with what Ai is told of the table in
    /// front of it. The conversation's id; none when nothing went: no connection, or an answer is on its way already. What the
    /// person was writing in the panel stays theirs.
    pub(crate) fn at_the_table(app: &mut App, cued: Cued<'_>) -> Option<String> {
        if app.settings().ai.connection().is_none() {
            super::hands::set_up(app, false);
            return None;
        }
        app.with(|ai: &mut AiState, app| ai.cued(app, cued))
    }

    fn cued(&mut self, app: &mut App, cued: Cued<'_>) -> Option<String> {
        let words = kotlin::trim(cued.words).to_string();
        if self.running() && self.may_leave(app) {
            // A night's work makes room for the table, and goes on.
            self.new_chat(app);
        }
        let connection = app.settings().ai.connection().cloned().filter(|_| !words.is_empty() && !self.running())?;
        self.duel_asked = cued.asked;
        let at = now();
        (self.problem, self.live.status, self.notice) = (None, None, None);
        let own = |s: &AiSession| s.connection.as_deref() == Some(&connection.id) && s.mode == MODE_DUEL;
        let wanted = cued.session.filter(|_| !cued.fresh);
        let here = self.session.clone().filter(|s| !cued.fresh && own(s) && wanted.is_none_or(|id| s.id == id));
        let kept = || {
            let kept = wanted
                .and_then(|id| self.run.as_ref()?.stored(id).or_else(|| directory::load(app.folder.as_ref()?, id)));
            kept.filter(|s| own(s))
        };
        let mut session = here
            .or_else(kept)
            .unwrap_or_else(|| AiSession { mode: MODE_DUEL.to_string(), ..begun(&connection.id, at) });
        let guide = cued.guide.filter(|guide| session.guide_shown.as_ref() != Some(&guide.key));
        let mut lines = Vec::new();
        if let Some(guide) = guide {
            session.guide_shown = Some(guide.key);
            lines.extend(Some((guide.block)(app)).filter(|block| !kotlin::is_blank(block)));
        }
        lines.extend(cued.context);
        lines.extend(told::situation(app, &session, true));
        if session.system.is_empty() {
            session.voice_shown = Some(told::voice(app).to_string());
        }
        let context = prompt_builder::context(&lines, None, None, false);
        // The person's own words, or the app's cue (B62).
        let by = if cued.asked { String::new() } else { cue::BY.to_string() };
        session.turns.push(ChatTurn { by, ..ChatTurn::user(&words, Some(&context), at, Vec::new()) });
        session.updated_at = at;
        let session = session.titled();
        let id = session.id.clone();
        self.show(Some(session.clone()));
        self.begin(app, session, connection, Work::Answer);
        self.handed = cued.handed;
        self.running().then_some(id)
    }

    /// Whether the question it waits on has an answer there.
    pub(crate) fn offers(&self, at: usize) -> bool {
        matches!(&self.asks, Some(Ask { what: Asked::Question { options, .. }, .. }) if at < options.len())
    }

    /// Whether some of several answers are picked.
    pub(crate) fn picked_some(&self) -> bool {
        self.asks.as_ref().is_some_and(|ask| !ask.picked.is_empty())
    }

    /// Whether it waits on an answer to a question.
    pub(crate) fn questioned(&self) -> bool {
        self.asks.as_ref().is_some_and(|ask| matches!(ask.what, Asked::Question { .. }))
    }

    /// Which of its changes the conversation is as.
    pub(crate) fn version(&self) -> u64 {
        self.told_at
    }

    /// A conversation of `mode` begun on the connection in use, and `words` its first message (`begin`, `send`), by the person's
    /// press: what was on screen stops first, and what is written in the box stays there. Its id; none where none was begun.
    pub(super) fn opens_with(
        &mut self,
        app: &mut App,
        mode: &str,
        deck: Option<(String, String)>,
        words: &str,
    ) -> Option<String> {
        self.opens_against(app, mode, deck, None, words)
    }

    /// The same about a deck and the matchup `against` another, each by its id and its name.
    pub(super) fn opens_against(
        &mut self,
        app: &mut App,
        mode: &str,
        deck: Option<(String, String)>,
        against: Option<(String, String)>,
        words: &str,
    ) -> Option<String> {
        let id = self.opens(app, mode, deck, against)?;
        self.goes_on_with(app, words).then_some(id)
    }

    /// A conversation of `mode` begun and on screen, nothing said in it yet. Its id; none with no connection.
    pub(crate) fn opens(
        &mut self,
        app: &mut App,
        mode: &str,
        deck: Option<(String, String)>,
        against: Option<(String, String)>,
    ) -> Option<String> {
        let connection = app.settings().ai.connection()?.id.clone();
        self.parts(app);
        self.stop();
        // These are begun as any new conversation is (`newChat(mode)`).
        if [MODE_WORLD, MODE_PRESENT, MODE_RESTYLE, MODE_EFFECTS].contains(&mode) {
            self.leaves_for(None);
        }
        self.demo = None;
        (self.history_open, self.wizard_open, self.groups_shown) = (false, false, false);
        self.todos = Vec::new();
        // Kept with the conversation to be told to Ai: on one line, as every name is.
        let on_a_line = |(id, name): (String, String)| (id, one_line::joined(&name));
        let (deck_id, deck_name) = deck.map(on_a_line).unzip();
        let (against_id, against_name) = against.map(on_a_line).unzip();
        let of = AiSession { deck_id, deck_name, against_id, against_name, ..begun(&connection, now()) };
        let session = AiSession { mode: mode.to_string(), ..of };
        let id = session.id.clone();
        // It is begun with the name it has now.
        self.renamed = None;
        self.show(Some(session));
        Some(id)
    }

    /// The same, with the pictures that wait in the box: they were chosen for it.
    pub(super) fn opens_showing(&mut self, app: &mut App, mode: &str, words: &str) -> Option<String> {
        let id = self.opens(app, mode, None, None)?;
        let written = std::mem::take(&mut self.draft);
        let said = self.says(app, words, "");
        self.draft = written;
        said.then_some(id)
    }

    /// `words` of the person's said elsewhere than in the box, which keeps what is written there. Whether they were sent.
    pub(crate) fn goes_on_with(&mut self, app: &mut App, words: &str) -> bool {
        let box_of = (std::mem::take(&mut self.draft), std::mem::take(&mut self.attached));
        let said = self.says(app, words, "");
        (self.draft, self.attached) = box_of;
        said
    }

    /// Whether the conversation on screen was held on the connection the panel uses.
    pub(super) fn is_on_its_own(&self, app: &App) -> bool {
        let on = app.settings().ai.connection().map(|c| &c.id);
        on.is_some() && self.session.as_ref().and_then(|s| s.connection.as_ref()) == on
    }

    /// What the last words were left without, where the app ended on them or a problem stands under them.
    fn left_unanswered(&self) -> Option<&'static str> {
        let since = if self.problem.is_some() { i64::MAX } else { self.opened_at };
        self.session.as_ref().and_then(|s| unanswered::words(&s.turns, &s.mode, since))
    }

    /// What is pressed under a problem to go on, once its cause is past: none where a key has to be mended first.
    pub(super) fn after_a_problem(&self, app: &App) -> Option<&'static str> {
        self.problem.as_ref().filter(|p| !p.auth && !self.running() && self.is_on_its_own(app))?;
        self.left_unanswered().map(|words| if words == unanswered::NONE { "Ask again" } else { "Go on" })
    }

    /// The person's press under a question the app ended on (LATER 36), or under a problem: it is asked as it stands, so that it is not written twice. Where an
    /// answer broke off, they say that it is to go on, as they would have typed it.
    pub(super) fn asks_again(&mut self, app: &mut App) {
        if self.running() || !self.is_on_its_own(app) {
            return;
        }
        let words = self.left_unanswered();
        if words == Some(unanswered::BROKE_OFF) {
            self.goes_on_with(app, "Go on");
            return;
        }
        let connection = app.settings().ai.connection().cloned();
        if let Some((session, connection)) = self.session.clone().zip(connection).filter(|_| words.is_some()) {
            (self.problem, self.notice) = (None, None);
            super::claude::person_spoke(app, &session);
            self.begin(app, session, connection, Work::Answer);
        }
    }

    /// Whether there is anything that answers.
    pub fn answers(&self) -> bool {
        self.run.is_some()
    }

    /// A fresh conversation of `mode` with nothing said in it yet (`newChat(mode)`).
    pub(super) fn new_topic(&mut self, app: &mut App, mode: &str) {
        self.new_chat(app);
        if let Some(connection) = app.settings().ai.connection() {
            self.show(Some(AiSession { mode: mode.to_string(), ..begun(&connection.id, now()) }));
        }
    }

    fn begin(&mut self, app: &mut App, session: AiSession, connection: AiConnection, work: Work) {
        self.live = Live::default();
        self.follow.0.sent();
        // A package of the open deck's may have left use by a sync: the guide is not given with its numbers as checked.
        if let Some(deck) = app.builder.deck_id.clone() {
            // A ledger that cannot be read now is looked at again with the next message.
            let _ = helpers::restale(app, &deck);
            // Nor with a number of another deck's as this one's: it is worked out again out of sight.
            recheck::marked(app, &deck);
        }
        let id = session.id.clone();
        self.answers_on = Some((connection.id.clone(), connection.model.clone()));
        let inbox = std::sync::Arc::new(self.queue.clone());
        // The tools read the conversation as it begins, and judge every call on its connection to its end.
        let own_loop = self.run.as_ref().is_some_and(|run| run.own_loop(&connection));
        let (tools, calls) = app.with(|host: &mut Host, app| {
            host.talk.session = Some(session.clone());
            host.talk.run_connection = Some(connection.clone());
            host.talk.own_loop = own_loop;
            host.talk.consults = 0;
            (host.tools(app).into_iter().cloned().collect(), host.calls().of_a_run())
        });
        self.does = (work.clone(), session.summarized);
        let (prefs, waker) = (app.settings().ai.clone(), app.waker.clone());
        let device = app.builder.form.word();
        let (strength, names) = (app.settings().duel.ai_strength.clone(), told::names(app));
        // What it was told of Ai's knowledge, weighed before it can write: a write of another conversation's may wait there.
        let of = self.given.iter().filter(|(of, _)| *of == id).map(|(_, reach)| reach.clone());
        let given = of.chain(session.system.is_empty().then(KnowledgeReach::beginning)).collect();
        // A report carried in from the one before weighs as much, wherever that was gone on with.
        let carried = || Some((app.folder.as_ref()?, session.carried_from.as_deref()?));
        let scheduled = schedules::is_run(&session)
            || carried().is_some_and(|(root, from)| directory::carries_a_report(root, from));
        let weighed = app.with(|host: &mut Host, _| {
            host.weigh(&id, given)?;
            if scheduled { host.crews.goes_on(&id) } else { Ok(()) }
        });
        if weighed.is_ok() {
            self.given.retain(|(of, _)| *of != id);
        }
        let its_calls = calls.clone();
        let with = Begin { session, connection, prefs, device, strength, names, work, tools, calls, inbox, waker };
        self.waker = Some(app.waker.clone());
        let begun = match (&mut self.run, weighed) {
            (Some(_), Err(why)) => Err(format!("What Ai was told could not be written down: {why}")),
            (Some(run), Ok(())) => run.begin(with),
            (None, _) => Err(UNREACHED.to_string()),
        };
        match begun {
            Ok(()) => {
                self.queue.reads(true);
                (self.answering, self.silence.since) = (Some(id), Some(app.time));
                (self.runs, self.handed) = (self.runs + 1, false);
                self.calls = Some(its_calls);
            }
            Err(message) => {
                self.ended(true);
                self.problem = Some(Problem { message, auth: self.run.is_some() });
            }
        }
    }

    /// An answer is over, `short` of its end or not, for talk mode to follow. A summary is no answer.
    fn ended(&mut self, short: bool) {
        if self.does.0 == Work::Answer {
            *if short { &mut self.ends.short } else { &mut self.ends.landed } += 1;
        }
    }

    /// Whether an answer is under way in `conversation`.
    pub(super) fn answers_in(&self, conversation: &str) -> bool {
        self.running() && self.session().is_some_and(|s| s.id == conversation)
    }

    /// Stops the answer: what was written is kept, and the queue goes back to the box.
    pub(super) fn stop(&mut self) {
        if self.running() {
            let left = self.run.as_mut().and_then(|run| run.stop());
            self.left(left);
        }
    }

    /// The app closes, whether it answers or not: its last words may still be on their way to the disk.
    pub(super) fn closes(&mut self) {
        let left = self.run.as_mut().and_then(|run| run.closes());
        self.left(left);
    }

    fn left(&mut self, left: Option<AiSession>) {
        let Some(id) = self.answering.take() else { return };
        self.compacts = None;
        self.ended(true);
        self.passed.push(Passed::Stopped);
        if let Some(left) = left.filter(|s| s.id == id) {
            self.told(left);
        }
        // Claude is told of it by the window, which is not at hand here.
        let session = self.session.as_ref().filter(|s| s.id == id && self.does.0.speaks());
        if let Some(session) = session.filter(|s| s.turns.iter().any(|turn| turn.by == operator_words::BY)) {
            self.cut.push((id.clone(), Some(session.clone())));
            if let Some(waker) = &self.waker {
                waker.wake();
            }
        }
        self.over();
        self.queue_to_box();
        self.stopped = Some(id);
    }

    /// Everything of a run that is only the run's, gone.
    fn over(&mut self) {
        if let Some(calls) = self.calls.take() {
            calls.ends();
        }
        self.live = Live::default();
        self.close_question();
    }

    /// What it waits on the person for, gone unanswered: what was chosen and typed for a question goes to the message box
    /// (`keepUnsent`).
    pub(super) fn close_question(&mut self) {
        if let Some(Ask { what: Asked::Question { .. }, picked, own, .. }) = self.asks.take() {
            let own = kotlin::trim(own.text()).to_string();
            let unsent = picked.into_iter().chain((!own.is_empty()).then_some(own)).collect::<Vec<_>>().join("; ");
            if !kotlin::is_blank(&unsent) {
                self.back_in_box(&[unsent], "\n");
                self.notice = Some(
                    "Your answer was not sent before the question closed: it is in the box below, to send.".to_string(),
                );
                self.writing = Some(Writing::Box);
            }
        }
    }

    /// The keys are the box's.
    pub(super) fn writes_in_box(&mut self) {
        self.writing = Some(Writing::Box);
    }

    /// `words` into the box, after what is typed there already.
    fn back_in_box(&mut self, words: &[String], between: &str) {
        let typed = kotlin::trim(self.draft.text()).to_string();
        let all: Vec<String> = std::iter::once(typed)
            .chain(words.iter().map(|w| kotlin::trim(w).to_string()))
            .filter(|w| !w.is_empty())
            .collect();
        self.draft = Field::new(all.join(between));
    }

    /// Every message waiting, back in the box in order (`queueToBox`).
    pub(super) fn queue_to_box(&mut self) {
        let back = self.queue.all_back();
        if back.is_empty() {
            return;
        }
        let (words, pictures) = apart(back);
        self.back_in_box(&words, "\n\n");
        self.attach_all(pictures);
        self.writing = Some(Writing::Box);
    }

    /// `pictures` beside the box's own, every one kept; past what one message takes, how many to take out is said.
    fn attach_all(&mut self, pictures: Vec<Attached>) {
        self.crowded.set(self.crowded.get() || !pictures.is_empty());
        self.attached.extend(pictures);
    }

    /// A message waiting put back in the box to be changed (`editQueued`).
    pub(super) fn edit_queued(&mut self, id: u64) {
        let Some(message) = self.queue.off(id) else { return };
        self.back_in_box(&[message.text], "\n");
        self.attach_all(message.pictures);
        self.writing = Some(Writing::Box);
    }

    /// The conversation as the run has kept it.
    fn told(&mut self, session: AiSession) {
        let now = queued_turns(&session);
        self.queue.delivered(now.saturating_sub(self.queued_turns));
        self.show(Some(session));
    }

    /// Reads what the run has said since the last tick. Whether any of it is drawn.
    pub fn hear(app: &mut App) -> bool {
        app.with(|ai: &mut AiState, app| {
            for (id, left) in std::mem::take(&mut ai.cut) {
                super::claude::ended(app, &id, left.as_ref(), true, None);
            }
            let mut heard = false;
            while let Some(told) = ai.run.as_mut().filter(|_| ai.answering.is_some()).and_then(|run| run.next()) {
                heard = true;
                ai.take(app, told);
            }
            let waits = ai.running() && ai.live.working.is_none() && ai.asks.is_none();
            let silent = ai.silence.passes(waits, heard, app.time);
            if let Some((title, why)) = ai.run.as_mut().and_then(|run| run.unkept()) {
                heard = true;
                let which = if kotlin::is_blank(&title) {
                    "A conversation".to_string()
                } else {
                    format!("The conversation \u{201c}{title}\u{201d}")
                };
                app.note(format!("{which} could not be saved: {why}"));
            }
            if ai.history_open && ai.directory.is_behind(app) {
                super::hands::look(ai, app);
            }
            heard
                | silent
                | ai.hears_the_check(app)
                | ai.directory.hear()
                | setup::hear(ai, app)
                | reflect::hear(ai, app)
        })
    }

    /// `replyToClaude`: the run in `conversation` has ended, whichever the panel shows now.
    fn told_claude(&self, app: &App, conversation: &str, problem: Option<&Problem>) {
        let why = problem.map(|problem| problem.message.as_str());
        let shown = self.session.as_ref().filter(|s| s.id == conversation);
        if shown.is_some() || !crate::operator::is_here(app) {
            return super::claude::ended(app, conversation, shown, false, why);
        }
        let stored = self.run.as_ref().and_then(|run| run.stored(conversation));
        super::claude::ended(app, conversation, stored.as_ref(), false, why);
    }

    fn take(&mut self, app: &mut App, told: Told) {
        match told {
            Told::Session(session) => {
                if self.answering.as_ref() == Some(&session.id) {
                    self.told(*session);
                }
            }
            Told::Asks { id, what } => {
                self.asks = Some(Ask {
                    id,
                    what,
                    of_tool: false,
                    picked: Vec::new(),
                    own: Field::default(),
                    settles: None,
                    whole: false,
                });
            }
            Told::Over { problem, .. } => {
                let ran = self.answering.take();
                if let Some(id) = ran.as_ref().filter(|_| app.held::<Effects>().is_some()) {
                    app.with(|e: &mut Effects, app| e.ended(app, id));
                }
                let failed = problem.is_some();
                self.ended(failed);
                if let Some(ran) = ran.filter(|_| self.does.0.speaks()) {
                    self.told_claude(app, &ran, problem.as_ref());
                }
                self.problem = problem;
                self.ended = (self.does.0 == Work::Answer)
                    .then(|| Ended::of(app, self.session.as_ref(), self.problem.as_ref().map(|p| p.message.as_str())));
                if !failed && matches!(self.does.0, Work::Answer) {
                    let chat = self.session.as_ref().is_some_and(|s| s.mode == MODE_CHAT);
                    self.passed.push(Passed::Answered { chat });
                }
                let noticed = self.live.noticed;
                self.over();
                // What the run said of it itself stands: it knows whether there was too little, or it was not made whole.
                if let (Work::Summary(_), before) = &self.does
                    && !failed
                    && !noticed
                {
                    let now = self.session.as_ref().map_or(0, |s| s.summarized);
                    self.notice = Some(if now > *before {
                        format!("The start of the conversation was summarised: {now} messages in a few paragraphs.")
                    } else {
                        "There was not enough to summarise yet.".to_string()
                    });
                }
                let on = self.session.as_ref().map(|s| s.id.clone());
                if let Some(asked) = self.compacts.take().filter(|asked| !failed && Some(&asked.of) == on.as_ref()) {
                    self.compacts_now(app, asked.focus);
                }
                if failed {
                    self.queue_to_box();
                } else if !self.running() {
                    self.checks_the_last(app);
                    self.send_next(app);
                }
            }
            Told::Summed(summary) => self.fresh(app, summary),
            Told::Event(event) => {
                // Every round's tokens, all told: what a written effect cost is read off this.
                if let AgentEvent::Round { usage, .. } = &event {
                    app.with(|host: &mut Host, _| host.talk.spent = host.talk.spent.plus(usage));
                }
                self.happened(app, event);
            }
        }
    }

    /// `checkLastAnswer()`: the answer that landed looked at by a helper with a fresh mind, where the person has that on. A
    /// correction is not itself corrected.
    fn checks_the_last(&mut self, app: &mut App) {
        if !matches!(self.does.0, Work::Answer) || !app.settings().ai.fact_check {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        let Some(connection) = self.connection(app) else { return };
        let (tools, calls) =
            app.with(|host: &mut Host, app| (host.tools(app).into_iter().cloned().collect(), host.calls()));
        let (prefs, waker, cards) = (app.settings().ai.clone(), app.waker.clone(), app.builder.cards.clone());
        let of = Checking { session, connection, prefs, tools, calls, cards, asked: self.duel_asked, waker };
        self.checking = self.run.as_mut().is_some_and(|run| run.check(of));
    }

    /// What the check found, under the answer; and what was wrong put right by the model itself, unless it is answering already.
    /// Whether any of it is drawn.
    fn hears_the_check(&mut self, app: &mut App) -> bool {
        if !self.checking {
            return false;
        }
        let Some(run) = &mut self.run else { return false };
        let checked = run.checked(self.session.as_ref(), now());
        if checked == Checked::Waits {
            // Drawn anew as it stops waiting and begins to look.
            let waits = run.check_waits();
            return std::mem::replace(&mut self.check_waited, waits) != waits;
        }
        self.checking = false;
        let Checked::Done(session, corrected) = checked else { return true };
        let found = self.session.as_ref().is_none_or(|before| session.checks.len() > before.checks.len());
        // Of a talk about the deck, a wrong claim of a card becomes a rule that waits for the person's yes.
        if session.mode == MODE_CHAT
            && found
            && let Some((deck, check)) = crate::tools::learn::deck_in_view(app, false).zip(session.checks.last())
        {
            for said in crate::lint::drafted::answer_checked(app, &deck, check) {
                app.note(said);
            }
        }
        self.show(Some(*session));
        let connection = self.connection(app);
        if let Some((corrected, connection)) = corrected.zip(connection).filter(|_| !self.running()) {
            self.show(Some((*corrected).clone()));
            self.begin(app, *corrected, connection, Work::Correction);
        } else if let Some(run) = &mut self.run {
            // Nobody puts it right: it is looked at no longer.
            run.uncheck();
        }
        true
    }

    /// Whether an answer is being checked (`checking`).
    pub fn is_checked_now(&self) -> bool {
        self.checking
    }

    /// Whether that check only waits yet, for the end of its swarm's run.
    pub fn check_waits(&self) -> bool {
        self.checking && self.run.as_ref().is_some_and(|run| run.check_waits())
    }

    fn happened(&mut self, app: &App, event: AgentEvent) {
        let live = &mut self.live;
        match event {
            AgentEvent::Text(words) => live.written.push_str(&words),
            AgentEvent::Reasoning(words) => {
                live.reasoning.push_str(&words);
                // One watched as it arrives stays open once it is filed.
                if app.settings().ai.show_reasoning != "hidden" {
                    self.thoughts.entry(thought_key(&live.reasoning)).or_insert(true);
                }
            }
            // One of nothing says that the last is over.
            AgentEvent::Status(words) => live.status = Some(words).filter(|words| !kotlin::is_blank(words)),
            AgentEvent::Notice(words) => {
                live.noticed = true;
                self.notice = Some(words);
            }
            AgentEvent::Retrying => live.reasoning = String::new(),
            AgentEvent::Appended(turn) => {
                if turn.role == Role::Assistant {
                    live.written = String::new();
                    live.reasoning = String::new();
                }
                if turn.role == Role::Assistant || turn.is_tool_results() {
                    live.activity = Vec::new();
                }
            }
            AgentEvent::ToolRunning(call) => {
                live.working = Some(call.name.replace('_', " "));
                live.tool = Some(call.name.clone());
                if let Some(plan) = plan(&call) {
                    self.todos = plan;
                }
            }
            AgentEvent::ToolDone(_) => (live.working, live.tool) = (None, None),
            AgentEvent::ToolSeen { name, summary } => {
                live.activity.push(Activity { name, summary, is_error: false });
            }
            AgentEvent::Round { served, .. } | AgentEvent::Done { served, .. } => {
                if let Some((id, model)) = self.answers_on.clone().filter(|_| !kotlin::is_blank(&served)) {
                    self.served = Some((id, model, served));
                }
            }
            // The session is told whole, and what went wrong with the run's end.
            AgentEvent::Session(_) | AgentEvent::Taken(_) | AgentEvent::Failed { .. } => {}
        }
    }

    /// The answer has landed: what is still waiting goes as the next message (`sendQueuedNext`). What is being typed stays.
    fn send_next(&mut self, app: &mut App) {
        let going = self.queue.next();
        if going.is_empty() {
            return;
        }
        let kept = (std::mem::take(&mut self.draft), std::mem::take(&mut self.attached));
        let (words, pictures) = apart(going);
        self.draft = Field::new(words.join("\n\n"));
        self.attached = pictures;
        let sent = self.send(app);
        let unsent = (std::mem::replace(&mut self.draft, kept.0), std::mem::replace(&mut self.attached, kept.1));
        if !sent {
            self.back_in_box(&[unsent.0.text().to_string()], "\n\n");
            self.attach_all(unsent.1);
        }
        if !self.running() {
            self.queue_to_box();
        }
    }

    /// The person's answer to what stands there: given to the run, or, where a tool asks it, the ask it is of.
    pub(super) fn answered(&mut self, answer: &Answer) -> Option<u64> {
        // A yes is no answer to a question, nor words to a card: the one pressed may have gone as another came.
        let fits = |ask: &Ask| joined::is_question(&ask.what) == matches!(answer, Answer::Said(_));
        let ask = self.asks.take_if(|ask| fits(ask) && ask.settles.is_none())?;
        if self.writing == Some(Writing::Own) {
            self.writing = None;
        }
        if ask.of_tool {
            return Some(ask.id);
        }
        if let Some(run) = &mut self.run {
            run.answer(ask.id, answer.clone());
        }
        None
    }

    /// The start of the conversation that is answered is to be summed up once its answer is done. Where none is, whoever asked was stopped,
    /// and it is nobody's.
    pub(super) fn compacts_after(&mut self, focus: Option<String>) {
        if let Some(of) = self.answering.clone() {
            self.compacts = Some(Compact { of, focus });
        }
    }

    /// `compactNow(focus)`: the start of the conversation summed up, once an answer under way is done.
    pub(super) fn compacts_now(&mut self, app: &mut App, focus: Option<String>) {
        if self.running() {
            self.compacts_after(focus);
            return;
        }
        let connection = app.settings().ai.connection().cloned();
        let Some((session, connection)) = self.session.clone().zip(connection) else { return };
        if context::owns(app) {
            let name = providers::by_id(Some(&connection.provider)).map_or("The command-line app", |p| p.label);
            self.notice = Some(format!("{name} keeps its own history and compacts it itself."));
            return;
        }
        self.begin(app, session, connection, Work::Summary(focus));
    }

    /// `startFresh()`: a new conversation that carries this one's summary.
    pub(super) fn starts_fresh(&mut self, app: &mut App) {
        let connection = app.settings().ai.connection().cloned();
        let Some((session, connection)) = self.session.clone().zip(connection) else { return };
        if session.turns.is_empty() || self.running() {
            return;
        }
        if context::owns(app) {
            self.new_chat(app);
            return;
        }
        self.begin(app, session, connection, Work::Fresh);
    }

    /// The conversation summed up for a new one, which begins now.
    fn fresh(&mut self, app: &mut App, summary: Option<String>) {
        let Some(from) = self.session.as_ref().map(|s| s.id.clone()) else { return };
        let connection = app.settings().ai.connection().map(|c| c.id.clone()).unwrap_or_default();
        self.leaves_for(None);
        self.show(None);
        self.todos = Vec::new();
        let said = if let Some(summary) = summary {
            let mut next = begun(&connection, now());
            next.summary = summary;
            next.carried_from = Some(from.clone());
            if let Some(run) = &mut self.run {
                run.carries(&from, &next.id);
            }
            self.show(Some(next));
            "A fresh conversation, carrying a summary of the last one."
        } else {
            "A fresh conversation; the summary could not be written."
        };
        self.notice = Some(said.to_string());
    }

    /// A new conversation in the panel for a crew the person starts (`startCrew`): its id, once whatever was there has made
    /// room. None while Ai answers.
    pub(super) fn begins_crew(&mut self, app: &mut App) -> Option<String> {
        let connection = app.settings().ai.connection().map(|c| c.id.clone()).filter(|_| self.may_leave(app))?;
        self.new_chat(app);
        let session = begun(&connection, now());
        let id = session.id.clone();
        self.show(Some(session));
        Some(id)
    }

    /// A fresh conversation (`newChat`): the one on screen stops and stays where it is kept.
    ///
    /// Where its swarm goes on without the panel, so does it ([`super::apart`]).
    pub(super) fn new_chat(&mut self, app: &mut App) {
        self.parts(app);
        self.stop();
        self.leaves_for(None);
        self.todos = Vec::new();
        self.problem = None;
        self.show(None);
        self.history_open = false;
        self.writes();
    }

    /// Whether the conversation teaches Ai something: a deck, the person, a guide or how to judge a hand (`tuning`).
    pub(super) fn tuning(&self) -> bool {
        self.session.as_ref().is_some_and(|session| {
            let mode = session.mode.as_str();
            DECK_MODES.contains(&mode) || [MODE_PROFILE, MODE_REFACTOR, MODE_WRITE, MODE_RUBRIC].contains(&mode)
        })
    }

    /// What the conversation is, by its mode's heading, when it has one (`AiModes`).
    pub(super) fn heading(&self) -> Option<&'static str> {
        ai_modes::of(&self.session.as_ref()?.mode).heading
    }
}

/// A conversation begun on `connection`.
fn begun(connection: &str, at: i64) -> AiSession {
    let mut session = AiSession::new(&crate::library::new_id());
    session.created_at = at;
    session.updated_at = at;
    session.connection = Some(connection.to_string());
    session.mode = MODE_CHAT.to_string();
    session
}

fn apart(messages: Vec<Message>) -> (Vec<String>, Vec<Attached>) {
    let (words, pictures): (Vec<String>, Vec<Vec<Attached>>) =
        messages.into_iter().map(|m| (m.text, m.pictures)).unzip();
    (words, pictures.into_iter().flatten().collect())
}

fn queued_turns(session: &AiSession) -> usize {
    session.turns.iter().filter(|turn| turn.has_queued()).count()
}

/// The plan a `todo_write` sets out.
pub(super) fn plan(call: &ToolUse) -> Option<Vec<String>> {
    if call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name) != "todo_write" {
        return None;
    }
    let Some(Element::Array(items)) = call.input.get("items") else { return None };
    Some(items.iter().filter_map(|item| item.content().map(str::to_string)).collect())
}
