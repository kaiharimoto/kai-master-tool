//! Ai's crews, Sleep and schedules as the window has them (`ai/crew/*.kt`): what is shown of whoever runs them ([`Engine`]), and
//! what they ask of the window in turn ([`Wishes`]). The page knows no engine and the engine no page: either is tested against
//! a made-up other.
//!
//! - **Nothing here reads a file on the window's thread.** What an engine keeps in memory is asked as it is drawn; the rest is
//!   read by work of its own ([`crate::work`]) and drawn once it has come.
//! - **What decides is the person's own press** (Start, Keep, Undo, a question's Yes, a schedule's Pause): it calls the engine
//!   here, and nothing else may (`tests/crews_law.rs`).

pub mod block;
mod hears;
pub mod learns;
mod wishes;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use neue_core::ai::brain::sleep::sleep::SleepRecord;
use neue_core::ai::crew::crew_clearing::EndedCrew;
use neue_core::ai::crew::crew_ends;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::routes::Resolved;
use neue_core::ai::crew::schedules::Schedule;
use neue_core::ai::report::night::taking::Read as NightsRead;
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::duel::matches::ai_match::MatchPlayer;
use neue_core::stored::generated::AiConnection;

use crate::shell::{App, Held, Waker};
use crate::tools::Until;
use crate::work::Work;

pub(super) use hears::settles;
pub use hears::{hear, runs};
use learns::Learns;
pub use wishes::{Panel, Seen, Wish, Wishes};

/// A question that waits for the person's yes, its own row (`Crews.TrayRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Which.
    pub id: String,
    /// The conversation whose crew asks.
    pub conversation: String,
    /// Who asks.
    pub who: String,
    /// What.
    pub title: String,
    /// What it would do.
    pub detail: String,
    /// All of that, where it was cut; else empty.
    pub whole: String,
}

/// One schedule, and what it is to this desk.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    /// It.
    pub schedule: Schedule,
    /// Made on this desk.
    pub here: bool,
    /// It runs here as it stands: what it is now is what this desk said yes to.
    pub runs: bool,
}

/// What each kind of agent runs on as its route resolves now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Routed {
    /// Each role, and what its route comes to or why it comes to nothing.
    pub roles: Vec<(&'static str, Resolved)>,
    /// Every model has a price the app knows.
    pub priced: bool,
    /// One of them is a plan's command-line app.
    pub plan: bool,
}

/// Whoever runs the crews. What is said "at once" is answered from memory, on the window's thread; the rest reads or writes
/// files, or waits, and is asked from a thread of its own.
pub trait Engine: Send + Sync {
    /// At once: Ai is on, at launch or from now: what the app closed under is taken up again, and the schedules' clock begins,
    /// with the campaigns that ran where `heavy`, Heavy Swarm's switch, is on. Or it was turned off, and Heavy Swarm ends.
    fn with_ai(&self, on: bool, heavy: bool);
    /// At once: `shown[conversation]`: its crew, as the panel shows it.
    fn shown(&self, conversation: &str) -> Option<CrewSnapshot>;
    /// At once: until when its root waits for its provider (`waits[conversation]`); none where it does not.
    fn waits(&self, _conversation: &str) -> Option<i64> {
        None
    }
    /// At once: `budgeted(conversation)?.shownUsed()`: how much of its budget is used; none where that cannot be measured.
    fn used(&self, conversation: &str) -> Option<f64>;
    /// At once: what is said of the calls to a model that were cut off in its crew; none where none was.
    fn cut_off(&self, _conversation: &str) -> Option<String> {
        None
    }
    /// At once: `profileOf(conversation) != null`: the person started it, and it works on when the panel turns elsewhere.
    fn profiled(&self, conversation: &str) -> bool;
    /// At once: the person started its swarm, that has a budget and is not over: its orchestrator goes on when the panel turns elsewhere.
    fn outlives(&self, conversation: &str) -> bool {
        let _ = conversation;
        false
    }
    /// At once: the conversations whose crews have a task at work now, and how many.
    fn working(&self) -> Vec<(String, usize)>;
    /// At once: the questions that wait.
    fn tray(&self) -> Vec<Row>;
    /// At once: the person's answer to one.
    fn reply(&self, question: &str, yes: bool);
    /// At once: every agent of its crew stopped.
    fn stop(&self, conversation: &str);
    /// At once: `studying(deck)`: the conversations whose crews the person started on that deck and no other, still going.
    fn studying(&self, deck: &str) -> Vec<String> {
        let _ = deck;
        Vec::new()
    }
    /// `schedules.losesDeck(deck)`: this desk's schedules on that deck alone are paused. Whether any was.
    ///
    /// # Errors
    ///
    /// It was not kept.
    fn unscheduled(&self, deck: &str) -> Result<bool, String> {
        let _ = deck;
        Ok(false)
    }
    /// At once: every crew stopped, as Ai is turned off.
    fn stop_all(&self);
    /// At once: one agent, and those it started.
    fn cancel(&self, conversation: &str, task: &str);
    /// At once: a number that is another whenever the reviews are (`reviews.revision`).
    fn reviewed(&self) -> u64;
    /// Its crew as the app left it, read again.
    fn restore(&self, conversation: &str);
    /// A task taken up again; why not, when it is not.
    fn resume(&self, conversation: &str, task: &str) -> Option<String>;
    /// `reviews.of(conversation)`: what its agents wrote.
    fn writes(&self, conversation: &str) -> Vec<CrewWrite>;
    /// `leftBehind()`: the deleted conversations of which a write still waits for the person, and what waits of each.
    fn left_behind(&self) -> Vec<(String, Vec<CrewWrite>)> {
        Vec::new()
    }
    /// Every conversation's writes that wait for the person because they read outside the app.
    fn outside_waits(&self) -> Vec<(String, Vec<CrewWrite>)> {
        Vec::new()
    }
    /// Every conversation's writes that the app kept by itself, for it proved them.
    fn proved(&self) -> Vec<(String, Vec<CrewWrite>)> {
        Vec::new()
    }
    /// Whether this desk knows all that `conversation` read: where it does not, nothing of it goes in by itself.
    fn knows(&self, _conversation: &str) -> bool {
        false
    }
    /// What the app proved of `was` kept with nobody's Keep, and why, as long as it waits as it was judged and its place `stands`.
    ///
    /// # Errors
    ///
    /// It waits for the person as before.
    fn proves(
        &self,
        _conversation: &str,
        _was: &CrewWrite,
        _proven: (&[String], &str),
        _stands: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        Err("Nothing is kept by itself here.".to_string())
    }
    /// The entries of `resource` that were written after reading outside the app and taken back by the person; none where a review does not read.
    fn taken_back(&self, _resource: &str) -> Option<Vec<String>> {
        None
    }
    /// Whether the write `n` can be taken back only once a later one to the same place was decided.
    fn waits_for_later(&self, _conversation: &str, _n: i32) -> bool {
        false
    }
    /// What its agents wrote; none where the record is there and does not read.
    fn review(&self, _conversation: &str) -> Option<Vec<CrewWrite>> {
        None
    }
    /// This desk's own id, which no other device has; none before anything needed one.
    fn desk(&self) -> Option<String> {
        None
    }
    /// The same, made where there is none.
    fn names_desk(&self) -> Option<String> {
        None
    }
    /// The person deleted `conversation`: its crew stops, and its files go with it, but for the writes that wait.
    ///
    /// # Errors
    ///
    /// What waits could not be written down, in words.
    fn gone(&self, conversation: &str) -> Result<(), String> {
        let _ = conversation;
        Ok(())
    }
    /// `reviews.arrived(conversations)`: their files are about to come from another device, by a sync or a backup: what was read there is not known here.
    /// Where no agent runs nothing is kept of it.
    ///
    /// # Errors
    ///
    /// It could not be written down: their files are not to be put in place.
    fn arrived(&self, conversations: &[String]) -> Result<(), String> {
        let _ = conversations;
        Ok(())
    }
    /// The person keeps the write `n`.
    ///
    /// # Errors
    ///
    /// Why it still waits, in words.
    fn keep(&self, conversation: &str, n: i32) -> Result<(), String>;
    /// The person takes the write `n` back.
    ///
    /// # Errors
    ///
    /// Why it stands, in words.
    fn undo(&self, conversation: &str, n: i32) -> Result<(), String>;
    /// The write `n`, which the person kept by a yes they take back now, taken out again.
    ///
    /// # Errors
    ///
    /// Why it stands, in words.
    fn takes_out(&self, _conversation: &str, _n: i32) -> Result<(), String> {
        Err("The swarm's review is not here.".to_string())
    }
    /// Its finished crews from the person's other devices.
    fn elsewhere(&self, conversation: &str) -> Vec<CrewHistory>;
    /// Its crews that were cleared thirty days after they ended, by the line kept of each.
    fn cleared(&self, conversation: &str) -> Vec<EndedCrew>;
    /// What each kind of agent runs on now; none with no connection set up. A provider's list of models may be asked for.
    fn routed(&self) -> Option<Routed>;
    /// `liveModels(c)`: the models `connection` offers as its provider lists them now; empty when it cannot say.
    fn models(&self, connection: &AiConnection) -> Vec<String>;
    /// Start, as the person pressed it.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words: the dialog stays, with its brief.
    fn start(&self, form: &Fields) -> Result<(), String>;
    /// At once: whether this computer is kept awake while a swarm of the person's works, as they chose it here.
    fn keeps_awake(&self) -> bool {
        false
    }
    /// Another choice of theirs, kept on this computer alone. It writes a file, so it is never asked on the window's thread.
    ///
    /// # Errors
    ///
    /// It could not be kept, in words for the person.
    fn keep_awake(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }
    /// The schedules, as this desk has them.
    fn schedules(&self) -> Vec<Standing>;
    /// One paused, or on again.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String>;
    /// One deleted.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn delete(&self, schedule: &str) -> Result<(), String>;
    /// One that arrived from another device shown to the person whole, and run here once they say yes: whether they did.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn confirm(&self, schedule: &str) -> Result<bool, String>;
    /// The reports of the nights and what stands now of what they say; none where that cannot be read now. It reads many files.
    fn nights(&self) -> Option<NightsRead> {
        None
    }

    /// One of another computer's shown to the person whole, and once they say yes run here instead, on `device`: whether they did.
    ///
    /// # Errors
    ///
    /// It changed meanwhile, or could not be written down.
    fn take_over(&self, schedule: &str, device: &str) -> Result<bool, String>;

    /// `CrewSeat(p, crews, crew, seat)`: `player`, at `seat` of the match called `of`, each cue of it a task of its match's own
    /// crew. `ends` cuts short the cue it is in, as that crew's Stop does.
    fn seat(
        &self,
        player: Box<dyn MatchPlayer>,
        of: &str,
        seat: usize,
        ends: Arc<dyn Fn() + Send + Sync>,
    ) -> Box<dyn MatchPlayer>;
    /// Every crew stopped and let go of, and what they wrote of themselves gone (`forget()`).
    fn forget(&self);
}

/// Sleep, as a deck's brain asks it. All of it but [`Sleeps::connected`] reads or writes files, or asks a model, and is asked
/// away from the window.
pub trait Sleeps: Send + Sync {
    /// At once: `sleepConnection(…) != null`: whether there is a connection for a sleep with Ai.
    fn connected(&self) -> bool;
    /// `sleeps(deck)`: its sleeps, the newest first.
    fn sleeps(&self, deck: &str) -> Vec<SleepRecord>;
    /// `sleepResume(deck)`: a Deep sleep that waited for its batch, finished once that has ended, `until` the person closes what
    /// they look at it from: what the batch left out is asked anew, and paid for.
    ///
    /// # Errors
    ///
    /// Why it could not be.
    fn resume(&self, deck: &str, until: &Until) -> Result<Option<SleepRecord>, String>;
    /// `sleepSuggestion(deck)`: why a sleep is suggested now.
    fn suggestion(&self, deck: &str) -> Option<String>;
    /// `sleepLight(deck)`: by code alone.
    ///
    /// # Errors
    ///
    /// Why it did not, in words.
    fn light(&self, deck: &str) -> Result<SleepRecord, String>;
    /// `sleepWithAi(deck, minutes)`, `until` the person closes what they began it from: made as they press, so that one closed
    /// before this has begun ends it too (B1218).
    ///
    /// # Errors
    ///
    /// As [`Sleeps::light`].
    fn with_ai(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String>;
    /// `deepEstimate(deck)`: what a Deep one would cost, in words.
    fn estimate(&self, deck: &str) -> String;
    /// `sleepDeep(deck, minutes)`, for as long.
    ///
    /// # Errors
    ///
    /// As [`Sleeps::light`].
    fn deep(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String>;
    /// `sleepDecide(deck, n, op, keep)`: one of its changes kept or undone, by the person alone.
    ///
    /// # Errors
    ///
    /// Why it stands as it was.
    fn decide(&self, deck: &str, n: i32, op: i32, keep: bool) -> Result<SleepRecord, String>;
}

/// Heavy Swarm, as its settings, its start card and the advisor's journal ask it.
pub trait Campaigns: Send + Sync {
    /// At once: `lastUnit`: what the last unit started by hand came to.
    fn last_unit(&self) -> String;
    /// At once: how many units of it are at work.
    fn at_work(&self) -> usize;
    /// At once: `awakeWhy`: why this computer could not be held awake.
    fn awake_why(&self) -> Option<String>;
    /// `studyLine(deck, "")`: one unit on the deck, started by the person.
    fn study_line(&self, deck: &str);
    /// `start(deck, "", name, decides, writes)`: a campaign, started by the person's press on the start card, which stops for the day at `stop`
    /// where they set one.
    ///
    /// # Errors
    ///
    /// Why nothing began.
    fn start(
        &self,
        of: (&str, &str),
        decides: Vec<RouteStep>,
        writes: Vec<RouteStep>,
        stop: Option<DayStop>,
    ) -> Result<(), String>;
    /// The amount a day at which it stops, set by the person or taken off.
    ///
    /// # Errors
    ///
    /// It is as it was.
    fn stops_at(&self, campaign: &str, stop: Option<DayStop>) -> Result<(), String>;
    /// `pause(id)`.
    ///
    /// # Errors
    ///
    /// It goes on: it could not be written down.
    fn pause(&self, campaign: &str) -> Result<(), String>;
    /// `resume(id)`.
    ///
    /// # Errors
    ///
    /// It is as it was.
    fn go_on(&self, campaign: &str) -> Result<(), String>;
    /// `stop(id)`: for good.
    ///
    /// # Errors
    ///
    /// All of it ended, and that could not be written down.
    fn stop(&self, campaign: &str) -> Result<(), String>;
    /// `deckGone(deck)`: the deck was deleted: what studies it ends, and is waited for a moment. With nothing ever begun, nothing.
    fn deck_gone(&self, deck: &str);
    /// `reverse(campaign, n, to, DESK, "")`: a Keep undone, or what was undone or held kept, by the person: the gates run
    /// again first. What came of it, in words.
    fn reverse(&self, campaign: &str, n: i32, keep: bool) -> String;
    /// The person's yes or no to the draft that entry `n` of `campaign`'s journal held over for them, with their reason where they gave one: the same
    /// gates as [`Self::reverse`]. What came of it, in words.
    ///
    /// # Errors
    ///
    /// It could not be carried out, or was decided meanwhile.
    fn answer(&self, campaign: &str, n: i32, keep: bool, why: &str) -> Result<String, String>;
    /// `agree(campaign, n)`: the person opened a decision and agreed with it: a line of its own in the journal.
    ///
    /// # Errors
    ///
    /// It was not written down.
    fn agree(&self, campaign: &str, n: i32) -> Result<(), String>;
    /// The switch was turned on (`campaigns.restore()`) or off (`switchedOff()`): off, everything of it ends and keeps its state.
    fn switched(&self, on: bool);
    /// `keepAwakeChanged(on)`.
    fn keep_awake(&self, on: bool);
    /// `setLoginStart(on, said)`: the app started when the person logs in, or no more, and the setting kept as it then is; why it
    /// is as it was.
    fn login_start(&self, on: bool) -> Option<String>;
}

/// Everything that runs behind the page.
pub struct Made {
    /// The crews.
    pub engine: Arc<dyn Engine>,
    /// Sleep.
    pub sleep: Option<Arc<dyn Sleeps>>,
    /// Heavy Swarm.
    pub swarm: Option<Arc<dyn Campaigns>>,
    /// Who holds what is learned of a deck.
    pub learns: Option<Arc<dyn Learns>>,
}

/// Told by an engine that something it shows is another, from any thread.
#[derive(Debug, Clone, Default)]
pub struct Beat(Arc<AtomicU64>, Waker);

impl Beat {
    /// It is another now.
    pub fn changed(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
        self.1.wake();
    }

    fn now(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

/// What was read of a conversation's crews: the review, and those of other devices.
#[derive(Default)]
pub(super) struct Read {
    /// Whose, and as of which of the reviews.
    of: Option<(String, u64)>,
    pub writes: Vec<CrewWrite>,
    pub elsewhere: Vec<CrewHistory>,
    pub cleared: Vec<EndedCrew>,
}

/// What came of something the person pressed: what is said of it, when anything is.
type Said = Option<String>;

/// Something the person pressed, to be done away from the window.
type Job = Box<dyn FnOnce(&dyn Engine) -> Said + Send>;

/// The crews, held by the window.
pub struct Crews {
    /// None where nothing runs them: a phone, a tablet, a window with no folder.
    pub(super) engine: Option<Arc<dyn Engine>>,
    sleep: Option<Arc<dyn Sleeps>>,
    swarm: Option<Arc<dyn Campaigns>>,
    learns: Option<Arc<dyn Learns>>,
    /// What an engine asks of the window with.
    pub wishes: Wishes,
    /// What an engine says that it changed with.
    pub beat: Beat,
    told: u64,
    /// The panel's conversation's crew, as it last was.
    pub(super) shown: Option<CrewSnapshot>,
    pub(super) used: Option<f64>,
    pub(super) cut_off: Option<String>,
    pub(super) waits: Option<i64>,
    pub(super) tray: Vec<Row>,
    /// The conversation that was in the panel when it was last looked at.
    was: Option<String>,
    /// Whether Ai was on when it was last looked at, once what runs goes on and off with it ([`goes_with_ai`]).
    with_ai: Option<bool>,
    pub(super) read: Read,
    reading: Option<(String, u64, Work<Read>)>,
    /// What the person pressed and is being done, by its lane, and what waits its turn there.
    doing: Vec<(String, Work<Said>)>,
    next: VecDeque<(String, Job)>,
}

/// It goes with the window's app, and whoever waits for the window is told so.
impl Drop for Crews {
    fn drop(&mut self) {
        self.wishes.close();
    }
}

impl Held for Crews {
    fn make(app: &App) -> Self {
        Crews {
            engine: None,
            sleep: None,
            swarm: None,
            learns: None,
            wishes: Wishes::new(app.waker.clone()),
            beat: Beat(Arc::default(), app.waker.clone()),
            told: 0,
            shown: None,
            used: None,
            cut_off: None,
            waits: None,
            tray: Vec::new(),
            was: None,
            with_ai: None,
            read: Read::default(),
            reading: None,
            doing: Vec::new(),
            next: VecDeque::new(),
        }
    }
}

/// `crewLines()`: the swarm of `conversation` the person started, as `usage_status` says it: under what it runs, what it waits
/// for and what its budget came to.
pub(crate) fn budget_lines(app: &App, conversation: &str) -> Vec<String> {
    let shown = engine(app).and_then(|engine| engine.shown(conversation));
    let Some((crew, profile)) = shown.and_then(|crew| Some((crew.clone(), crew.profile?))) else { return Vec::new() };
    let mut out = vec![format!(
        "This conversation's swarm runs under '{}', with a budget of {}.",
        profile.name,
        profile.budget.words()
    )];
    out.extend(crew.asking.map(|asks| format!("Waiting for the person: {asks}")));
    let after = crew.overrun.output + crew.overrun.read();
    let more = if after > 0 { format!(" Its reports took {after} tokens more.") } else { String::new() };
    out.extend(crew.limit.map(|limit| format!("{limit}{more}")));
    out
}

/// Whether the swarm of `conversation` goes on when that leaves the panel ([`Engine::outlives`]).
pub(super) fn outlives(app: &App, conversation: &str) -> bool {
    engine(app).is_some_and(|engine| engine.outlives(conversation))
}

/// Why the swarm of `conversation` stopped short; none for one that did what it was for, or goes on.
pub(super) fn why_stopped(app: &App, conversation: &str) -> Option<String> {
    crew_ends::stopped(&engine(app)?.shown(conversation)?)
}

/// The crews with tasks at work, each in words: what starting the app again would cut short (`AppWork.kt`).
pub fn at_work(app: &App) -> Vec<String> {
    let one = |(conversation, n): (String, usize)| format!("swarm {conversation}: {n} task{} at work", s(n));
    engine(app).map_or_else(Vec::new, |engine| engine.working()).into_iter().map(one).collect()
}

/// Heavy Swarm's units at work, in words.
pub fn units_at_work(app: &App) -> Option<String> {
    let n = swarm(app)?.at_work();
    (n > 0).then(|| format!("Heavy Swarm: {n} unit{} at work", s(n)))
}

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// How often an engine has said that something is another, as of the last tick: what is read of its files is read again when
/// this moves on.
pub(crate) fn told(app: &App) -> u64 {
    app.held::<Crews>().map_or(0, |crews| crews.told)
}

/// From here on the crews, the schedules and Heavy Swarm go on whenever Ai is on, at launch or turned on later, and Heavy Swarm
/// ends with it (`NeueEffects`).
pub fn goes_with_ai(app: &mut App) {
    app.with(|crews: &mut Crews, _| crews.with_ai = Some(false));
}

/// Whether crews run here (`crews.here`).
pub fn here(app: &App) -> bool {
    app.held::<Crews>().is_some_and(|crews| crews.engine.is_some())
}

/// What reads, away from the window, what waits of deleted conversations ([`Engine::left_behind`]), and can do nothing else.
pub(in crate::ai) fn left_behind(app: &App) -> Option<impl FnOnce() -> Vec<(String, Vec<CrewWrite>)> + Send + 'static> {
    let engine = engine(app)?;
    Some(move || engine.left_behind())
}

/// What reads, away from the window, the reports of the nights ([`Engine::nights`]), and can do nothing else.
pub(crate) fn nights(app: &App) -> Option<impl FnOnce() -> Option<NightsRead> + Send + 'static> {
    let engine = engine(app)?;
    Some(move || engine.nights())
}

/// The conversations whose crews have a task at work now, for what only reads ([`Engine::working`]).
pub(crate) fn busy(app: &App) -> Vec<String> {
    let working = engine(app).map(|engine| engine.working()).unwrap_or_default();
    working.into_iter().map(|(conversation, _)| conversation).collect()
}

/// Whoever runs them, for a screen that asks it something away from the window.
pub(crate) fn engine(app: &App) -> Option<Arc<dyn Engine>> {
    app.held::<Crews>()?.engine.clone()
}

/// The conversation whose file is at `path`, as a sync's items and a backup's entries name it.
#[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin's `endsWith`: case for case.
pub(crate) fn talk_of(path: &str) -> Option<&str> {
    path.strip_prefix("ai/sessions/")?.strip_suffix(".json").filter(|name| !name.contains('/'))
}

/// Told of the conversations a sync or a backup is about to bring ([`Engine::arrived`]).
pub(crate) type Arrivals = Arc<dyn Fn(&[String]) -> Result<(), String> + Send + Sync>;

/// All that a sync, or a restore, has of the crews: to say what it brings, and nothing it could decide or start with. None where no crews are.
pub(crate) fn arrivals(app: &App) -> Option<Arrivals> {
    let engine = engine(app)?;
    Some(Arc::new(move |conversations| engine.arrived(conversations)))
}

/// What makes a player at a match's seat one whose cues are tasks ([`Engine::seat`]): the player, the match, the seat, and what ends a cue.
pub(crate) type Seats =
    Arc<dyn Fn(Box<dyn MatchPlayer>, &str, usize, Arc<dyn Fn() + Send + Sync>) -> Box<dyn MatchPlayer> + Send + Sync>;

/// All that a match of Ai against Ai has of the crews: its seats, and nothing it could decide or start with. None where no crews are.
pub(crate) fn seats(app: &App) -> Option<Seats> {
    let engine = engine(app)?;
    Some(Arc::new(move |player, of, seat, ends| engine.seat(player, of, seat, ends)))
}

/// Sleep, where it runs.
pub fn sleeps(app: &App) -> Option<Arc<dyn Sleeps>> {
    app.held::<Crews>()?.sleep.clone()
}

/// Sleep given by itself, where no crews run: a phone sleeps on a deck too.
pub fn sleeps_by(app: &mut App, sleep: Arc<dyn Sleeps>) {
    app.with(|crews: &mut Crews, _| crews.sleep = Some(sleep));
}

/// Who holds what is learned of a deck, for a course's study and its exam; none where no crews run, and nothing is held.
pub fn learns(app: &App) -> Option<Arc<dyn Learns>> {
    app.held::<Crews>()?.learns.clone()
}

/// What asks something of the window from a thread of its own.
pub(crate) fn window(app: &App) -> Option<Wishes> {
    Some(app.held::<Crews>()?.wishes.clone())
}

/// Heavy Swarm, where it runs: whether its switch is on is the caller's to ask.
pub fn swarm(app: &App) -> Option<Arc<dyn Campaigns>> {
    app.held::<Crews>()?.swarm.clone()
}

/// Something the person pressed done of Heavy Swarm away from the window; what it says of it is noted, and the campaigns are
/// read again.
pub fn swarms(app: &mut App, what: impl FnOnce(&dyn Campaigns) -> Said + Send + 'static) {
    let Some(swarm) = swarm(app) else { return };
    does(app, "ai-swarm", move |_| what(&*swarm));
}

/// The lane of what the person does to a conversation's own: Keep and Undo in its review, and deleting it.
pub(super) const REVIEW: &str = "ai-crew-review";

/// Something the person pressed done by the engine away from the window, after what was pressed before it in the same `lane`:
/// Pause, then Go on, are never done the other way round. What it says of it is noted when it is done.
pub(crate) fn does(app: &mut App, lane: &str, what: impl FnOnce(&dyn Engine) -> Said + Send + 'static) {
    if !here(app) {
        return;
    }
    // What was chosen in this very press is what it reads.
    let now = hears::sees(app);
    app.with(|crews: &mut Crews, app| {
        crews.wishes.sees(now);
        crews.next.push_back((lane.to_string(), Box::new(what)));
        crews.goes_on(app);
    });
}
