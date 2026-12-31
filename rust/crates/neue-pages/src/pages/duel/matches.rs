//! Ai against Ai (`DuelMatches.kt`; `docs/phases/C.md` §6): a match of two players, one a seat, on a table of its own, which the
//! person watches and never plays into. The duel in play waits behind it, untouched. It runs on a thread of its own and only
//! tells the window what it did, so a page left, or a window busy, never holds it up; Stop ends both runs where they stand.
//!
//! - **Two seats share nothing but the table.** Each has its own model, its own words and its own deck's guide; what reaches a
//!   seat is made of its own view alone, in the core ([`neue_core::duel::matches`]).
//! - **A cue is bounded.** One that runs past its time is ended from beside it, whatever its model waits for, and what it had
//!   made by then stands.
//! - **What is kept.** A match that ends is a record of its own kind and a replay; a stopped one is a replay and no result. The
//!   replay is written as each turn begins, *not finished* in its name, so one the app ended under is there to be read.
//!
//! The app's own search plays a seat with no key and no model. A model's seat is opened by whoever knows how to reach one
//! ([`Connect`]); where nobody is, the dialog says so and it cannot start.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend, ToolRunner, TurnRequest};
use neue_core::ai::blind_work;
use neue_core::ai::chat::{self, AiSession, Usage};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::providers::model_names;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::providers::providers;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::duel::ai::{duel_guide, strength};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord, DuelSetup, SeatSetup};
use neue_core::duel::matches::ai_match::{self, AgentPlayer, AiMatch, Asking, CueResult, Cut, MatchPlayer, Player};
use neue_core::duel::matches::match_prompt::{self, Playing};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::{self, MatchSeat, MatchTable, Reaches};
use neue_core::duel::record::duel_results::{DuelResult, Engine};
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seat_door::{DoorPlayer, SeatDoor};
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_profile::DataRoot;

use super::duels::Duels;
use super::reviews::{field_of, prior_of, version_in_use};
use super::seat_calls::{Bounds, SeatCalls};
use super::store::{Kept, Store};
use crate::ai::context::runs_as_cli;
use crate::ai::crews;
use crate::effects;
use crate::shell::{App, Held, PageId, UNREACHED};
use crate::tools::Host;
use crate::work::{Asked, Came, Tell, Work};

/// `LiveMatch.ON_THE_TABLE`: what the person is told when they reach for a table Ai against Ai is played at.
pub const ON_THE_TABLE: &str = "Ai vs Ai is on the table. Stop it, or press Back to your duel.";
/// `SEARCH_PROVIDER`: the app's own search as a seat's connection: no key, no model, no tokens.
pub const SEARCH_PROVIDER: &str = "app-search";
const SEARCH_VERSION: &str = "search-v0";
/// What the search costs.
static FREE: Price = Price { input: 0.0, output: 0.0, cache_read: 0.0, cache_write: 0.0, above: None, beyond: None };
/// How often what waits beside a match looks at its clock.
pub(crate) const LOOK: Duration = Duration::from_millis(20);
/// No cue is under way.
const NEVER: i64 = i64::MAX;

/// `DuelMatches.SEARCH`.
pub fn search() -> AiConnection {
    let allow = || "allow".to_string();
    AiConnection {
        id: SEARCH_PROVIDER.into(),
        provider: SEARCH_PROVIDER.into(),
        label: "Search".into(),
        model: SEARCH_VERSION.into(),
        base_url: None,
        program: None,
        window: None,
        ceiling: TierCeiling { write: allow(), outward: allow(), destructive: allow() },
        advisor: String::new(),
    }
}

/// `priceOf(c)`: the search's is nothing, a model's from the table, none when it has none.
pub fn price_of(c: &AiConnection) -> Option<&'static Price> {
    if c.provider == SEARCH_PROVIDER {
        return Some(&FREE);
    }
    prices::of_connection(&c.provider, c.base_url.as_deref(), &c.model)
}

/// `label.ifBlank { p.label ?: provider }`: what a connection is called.
pub fn called(c: &AiConnection) -> &str {
    if !kotlin::is_blank(&c.label) {
        return &c.label;
    }
    providers::by_id(Some(&c.provider)).map_or(c.provider.as_str(), |p| p.label)
}

/// `playerName(c)`: what the table calls the player a connection seats: its model said short, so the score column never cuts
/// it; its own label when it names no model.
pub fn player_name(c: Option<&AiConnection>) -> String {
    let Some(c) = c else { return "Ai".into() };
    if c.provider == SEARCH_PROVIDER {
        return "Search".into();
    }
    let short = model_names::short(&c.model);
    if kotlin::is_blank(&short) { called(c).to_string() } else { short }
}

/// `unusable(connection)`: why it cannot play a seat; none when it can. A plan's command-line app plays by a server of its seat's own
/// ([`super::seat_calls`]), where Kotlin's plays none; but not one with a shell, by which it could read the duel, the other
/// hand in it, off this computer ([`blind_work`]).
pub fn unusable(c: &AiConnection) -> Option<String> {
    if c.provider == SEARCH_PROVIDER {
        return None;
    }
    if providers::by_id(Some(&c.provider)).is_none() {
        return Some(format!("Unknown provider {}.", c.provider));
    }
    blind_work::refusal(Some(&c.provider), SEAT).map(|_| {
        format!(
            "{} can read this computer's files, where the duel is kept, and the other seat's hand with it. Choose Claude Code or \
             an API connection.",
            called(c)
        )
    })
}

/// What a seat is, for the one refusal of blind work.
const SEAT: &str = "A seat of Ai against Ai";

/// What ends a request at once, from any thread.
pub type Ender = Arc<dyn Fn() + Send + Sync>;

/// A model on a connection of a seat's own, handed to its match's thread.
pub trait Model: Send {
    /// `windowOf(connection)`: how much it can read, in tokens; 0 where nobody knows.
    fn room(&self) -> i32;
    /// It opened for one request, and what ends that request.
    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender);
    /// Where a model with a loop of its own asks for its seat's tools; none for one the match goes round with.
    fn calls(&self) -> Option<SeatCalls> {
        None
    }
}

/// A seat's runs written down, a cue a run (`traced`).
pub trait Traces: Send {
    /// A cue begins.
    fn begins(&mut self);
    /// Something of it happened.
    fn hears(&mut self, event: &AgentEvent);
    /// It is over, or was cut short.
    fn ends(&mut self, cut: bool);
    /// `model`, asked in the cue under way: what a call of its cost is written down though it is cut off (LATER 39).
    fn counts(&mut self, model: Box<dyn ModelBackend>) -> Box<dyn ModelBackend> {
        model
    }
}

/// Answers a seat what it studied about its own deck.
pub type Studied = Box<dyn Fn(&str, &neue_core::json::Object) -> Option<String> + Send>;

/// What a seat knows of its own deck, and never of the other's.
#[derive(Default)]
pub struct Learned {
    /// Its guide and combos, in the words its instructions carry.
    pub guide: String,
    /// Its playbook.
    pub playbook: Option<Playbook>,
    /// What its tools read of it.
    pub studied: Option<Studied>,
}

/// Whoever knows how to reach a model (`AiState`): its connections, its conversations and what Ai has learned.
pub trait Connect {
    /// `newBackend(c)`: a model of a seat's own, never one another conversation uses. `tools` are the seat's, for one that is told of them
    /// by a server and not with each request.
    ///
    /// # Errors
    ///
    /// Why it cannot be reached, in words.
    fn model(&self, app: &App, connection: &AiConnection, tools: &[ToolSpec]) -> Result<Box<dyn Model>, String>;
    /// `save(session)`: a seat's conversation kept, from any thread.
    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync>;
    /// Where a seat's runs are written down, and the word they go by there.
    fn traces(&self, word: &str, session: &str, connection: &AiConnection) -> Option<Box<dyn Traces>>;
    /// What Ai has learned of the deck a seat was dealt.
    fn learned(&self, app: &App, dealt: &SeatSetup) -> Learned {
        learned(app, dealt)
    }
}

/// What Ai has learned of its seat's own deck: its guide and combos, its playbook, and what its tools read of it, which the
/// window answers. Nothing of a deck that is not saved.
fn learned(app: &App, dealt: &SeatSetup) -> Learned {
    let Some(deck) = dealt.deck_id.as_deref() else { return Learned::default() };
    let guide = super::at_table::table_guide(app, deck);
    // A file of combos that does not read tells nothing here; the dialog that keeps them says so.
    let combos = match Store::new(app.folder.clone()).read(&combos::path(deck), ComboBook::read) {
        Kept::Read(book) => book.combos,
        Kept::None | Kept::Unread => Vec::new(),
    };
    let guide =
        duel_guide::block(&dealt.deck_name, &guide, &combos, false, duel_guide::GUIDE_BUDGET, duel_guide::COMBO_BUDGET);
    let calls = app.held::<Host>().map(Host::calls);
    let its = dealt.clone();
    let studied = calls
        .map(|calls| -> Studied { Box::new(move |tool, input| calls.studied(&its, tool, input, |_| Box::new(()))) });
    Learned { guide, playbook: crate::tools::learn::table_view(app, dealt), studied }
}

/// Who reaches the models of this window; nobody until the app says.
#[derive(Default)]
pub struct Connections(pub Option<Rc<dyn Connect>>);

impl Held for Connections {
    fn make(_: &App) -> Self {
        Connections::default()
    }
}

/// `MatchChoice`: each seat's deck and connection, the seed and the bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchChoice {
    /// The seats, in order.
    pub seats: [MatchSeat; 2],
    /// Each seat's connection.
    pub connections: [AiConnection; 2],
    /// The deal's; none for a fresh one.
    pub seed: Option<i64>,
    /// The bounds.
    pub rules: MatchRules,
    /// The series this match is a game of, kept on its record.
    pub series: Option<String>,
}

/// How a match ended (`MatchEnd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    /// Its record; none for one stopped.
    pub result: Option<DuelResult>,
    /// In words.
    pub words: String,
    /// It never came to its end.
    pub stopped: bool,
}

/// What the match's thread tells the window.
enum Told {
    /// Moves made since it last told, as a record of nothing else.
    Moves(String),
    Status(String),
    Spent(i64),
    Used(Vec<Usage>),
    Over(Box<End>),
}

/// Who sits at a seat, as they are handed to the match's thread.
pub(super) enum Sits {
    /// The app's own search.
    Search(Box<SearchVersion>, Strength),
    /// A model.
    Model(Box<Seat>),
}

/// A model's seat: here, or at a table of the Lounge's.
pub(crate) struct Seat {
    pub model: Box<dyn Model>,
    pub ask: Asking,
    pub session: AiSession,
    pub keeps: Arc<dyn Fn(&AiSession) + Send + Sync>,
    pub traces: Option<Box<dyn Traces>>,
    pub learned: Learned,
}

/// What a match is played from, handed to its thread.
struct Input {
    id: String,
    seed: i64,
    seats: [MatchSeat; 2],
    /// When it was dealt.
    at: i64,
    rules: MatchRules,
    sits: [Sits; 2],
    engines: Vec<Engine>,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
    /// What the field plays, for a search's guess at the other hand.
    field: Vec<(i32, f64)>,
    /// Whoever runs the crews, for a model's cues to be tasks of the match's own; none in a scene.
    crews: Option<Arc<dyn crews::Engine>>,
    clock: fn() -> i64,
}

/// The match being watched (`DuelMatches`).
#[derive(Default)]
pub struct Matches {
    live: Option<DuelGame>,
    run: Option<Work<Told>>,
    ending: Option<End>,
    /// Who is moving now, in words.
    pub status: Option<String>,
    /// How it ended, in words; none while it runs.
    pub ended: Option<String>,
    /// Each seat's player, as the table names it.
    pub engines: Vec<String>,
    /// Each seat's deck, by name.
    pub decks: Vec<String>,
    /// Tokens spent so far, both seats, and the budget they are spent against.
    pub spent: i64,
    /// The budget.
    pub budget: i64,
    /// Each seat's tokens so far, by kind.
    pub usage: Vec<Usage>,
    /// Each seat's model's list prices, none where the table has none.
    pub prices: Vec<Option<&'static Price>>,
    /// Each seat's model said short.
    pub models: Vec<String>,
    /// Each seat's conversation by its id, empty for a search's.
    pub sessions: Vec<String>,
    series: Option<String>,
    written: Written,
}

/// What of a match is in the library while it is played (LATER 51).
#[derive(Default)]
struct Written {
    /// The turn it was last written in.
    turn: i32,
    /// Its replay's id, and what was written there.
    kept: Option<(String, String)>,
}

impl Matches {
    /// The match's table, in place of the duel in play from its start until it is closed.
    pub fn live(&self) -> Option<&DuelGame> {
        self.live.as_ref()
    }

    /// The referee is at work.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// `dollars`: what it has spent so far at list prices; none when a seat's model has no price.
    pub fn dollars(&self) -> Option<f64> {
        ai_match::dollars_spent(&self.usage, &self.prices)
    }

    /// What its replay is called.
    fn named(&self, how: &str) -> String {
        format!("Ai vs Ai: {}{how}", self.engines.join(" v "))
    }

    /// `stop()`: both runs end where they stand; the table stays to be read.
    pub fn stop(&mut self) {
        if let Some(run) = &self.run {
            run.stop();
        }
    }
}

/// How long without a look the computer was asleep, as the Lounge's door reads it.
const SLEPT: Duration = Duration::from_secs(30);

/// How long the computer was awake since this was made, for who looks at it all the while: what went by unseen for long, it slept.
#[derive(Debug, Clone, Copy)]
struct Gone {
    looked: Instant,
    gone: Duration,
}

impl Default for Gone {
    fn default() -> Self {
        Self { looked: Instant::now(), gone: Duration::ZERO }
    }
}

impl Gone {
    /// So long by now.
    fn look(&mut self) -> Duration {
        self.looks(Instant::now())
    }

    fn looks(&mut self, now: Instant) -> Duration {
        let since = now.saturating_duration_since(self.looked);
        self.looked = now;
        if since < SLEPT {
            self.gone += since;
        }
        self.gone
    }
}

/// The time a cue may take, kept beside the match: past it, or once the person stops it, whatever a model waits for is ended.
pub(crate) struct Clock {
    asked: Asked,
    gone: Mutex<Gone>,
    due: AtomicI64,
    late: AtomicBool,
    millis: i64,
    ender: Mutex<Option<Ender>>,
    /// The cue's task was stopped, and not the match.
    task_over: AtomicBool,
}

impl Clock {
    /// No cue is under way, and one may take so long.
    pub(crate) fn new(asked: Asked, millis: i64) -> Arc<Self> {
        Arc::new(Clock {
            asked,
            gone: Mutex::default(),
            due: AtomicI64::new(NEVER),
            late: AtomicBool::new(false),
            millis,
            ender: Mutex::new(None),
            task_over: AtomicBool::new(false),
        })
    }

    /// Somebody else looks at the clock for as long as what this gives is kept: a model may wait for longer than its cue.
    pub(crate) fn watched(self: &Arc<Self>) -> Result<Work<()>, String> {
        let beside = self.clone();
        Work::<()>::begin("the match's clock", crate::shell::Waker::default(), move |over, _| {
            while !over.stopped() {
                beside.looks();
                std::thread::sleep(LOOK);
            }
        })
    }

    fn at(&self) -> i64 {
        // Of the time this computer is awake (B1224): its watch looks at it all the while.
        let gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner).look();
        i64::try_from(gone.as_millis()).unwrap_or(NEVER)
    }

    fn begins(&self) {
        self.late.store(false, Ordering::Relaxed);
        self.due.store(self.at().saturating_add(self.millis), Ordering::Relaxed);
    }

    /// The cue is over. Whether it ran late is asked once more by the match, after a seat of the app's own.
    fn ends(&self) {
        self.late.store(self.cut() == Some(Cut::TimedOut), Ordering::Relaxed);
        self.due.store(NEVER, Ordering::Relaxed);
    }

    pub(crate) fn cut(&self) -> Option<Cut> {
        if self.asked.stopped() {
            Some(Cut::Stopped)
        } else {
            (self.late.load(Ordering::Relaxed) || self.at() > self.due.load(Ordering::Relaxed)).then_some(Cut::TimedOut)
        }
    }

    /// The same, for the model whose cue it is: its task's own Stop ends it as well.
    fn cut_of_cue(&self) -> Option<Cut> {
        self.cut().or_else(|| self.task_over.load(Ordering::Relaxed).then_some(Cut::Stopped))
    }

    fn ender(&self, ender: Option<Ender>) {
        *self.ender.lock().unwrap_or_else(PoisonError::into_inner) = ender;
    }

    /// Ends the request under way, if its time is up.
    fn looks(&self) {
        if self.cut_of_cue().is_some() {
            self.stops();
        }
    }

    /// Ends the request under way, if there is one.
    fn stops(&self) {
        let ender = self.ender.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(ender) = ender {
            ender();
        }
    }

    /// So long and no longer: Stop ends it, and so does the end of the cue's time.
    pub(crate) fn waits(&self, pace: Duration) {
        let until = Instant::now() + pace;
        while self.cut_of_cue().is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            std::thread::sleep(left.min(LOOK));
        }
    }
}

/// A model asked under the match's clock.
struct Timed {
    model: Box<dyn Model>,
    clock: Arc<Clock>,
    traces: Tracing,
    /// Where it asks for its seat's tools, if its loop is its own.
    calls: Option<SeatCalls>,
}

impl ModelBackend for Timed {
    fn runs_own_loop(&self) -> bool {
        self.calls.is_some()
    }

    /// Nobody queues words for a seat.
    fn takes_queue_mid_run(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        // Its time may have run out while it waited to ask again: nothing is asked then.
        if self.clock.cut_of_cue().is_some() {
            return ControlFlow::Break(());
        }
        let (mut backend, ender) = self.model.open();
        self.clock.ender(Some(ender));
        if let Some(traces) = &self.traces {
            backend = writing(traces).counts(backend);
        }
        let over = backend.turn(request, inbox, emit);
        self.clock.ender(None);
        over
    }

    /// One that asks for its tools while it works: it works beside, and its seat's table answers here.
    fn turn_with(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let Some(calls) = self.calls.clone() else { return self.turn(request, inbox, emit) };
        let clock = Arc::clone(&self.clock);
        let bounds = Bounds {
            most: request.max_turns.and_then(|n| usize::try_from(n).ok()).unwrap_or(0).saturating_mul(CALLS_A_ROUND),
            over: &|| clock.cut_of_cue().is_some(),
            ends: &|| clock.stops(),
        };
        calls.answered(tools, emit, &bounds, move |emit| self.turn(request, None, emit))
    }
}

/// How many calls a round of a seat's may hold, for one that goes round by itself.
const CALLS_A_ROUND: usize = 4;

/// Where a seat's runs are written down: asked for a moment at a time, by the match and by the thread its program works on.
type Tracing = Option<Arc<Mutex<Box<dyn Traces>>>>;

fn writing(traces: &Mutex<Box<dyn Traces>>) -> MutexGuard<'_, Box<dyn Traces>> {
    traces.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A session at its seat, each cue under the clock and a run of its own in the traces.
pub(crate) struct Seated {
    pub player: AgentPlayer,
    clock: Arc<Clock>,
    traces: Tracing,
}

impl MatchPlayer for Seated {
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        if let Some(traces) = &self.traces {
            writing(traces).begins();
        }
        self.clock.begins();
        let answered = self.player.cue(text, tools);
        self.clock.ends();
        if let Some(traces) = &self.traces {
            writing(traces).ends(answered.is_err());
        }
        answered
    }

    fn spent_in_cue(&self) -> Usage {
        self.player.spent_in_cue()
    }
}

/// The app's own search at its seat, under the clock.
struct Searching {
    player: SearchPlayer,
    clock: Arc<Clock>,
}

impl DoorPlayer for Searching {
    fn engine(&self) -> String {
        self.player.engine()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        self.clock.begins();
        self.player.cue(door);
        self.clock.ends();
    }
}

/// A seat whose every cue is a task of its match's crew. That one's Stop is over with its cue.
struct Tasked {
    seat: Box<dyn MatchPlayer>,
    clock: Arc<Clock>,
}

impl MatchPlayer for Tasked {
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        self.clock.task_over.store(false, Ordering::Relaxed);
        let answered = self.seat.cue(text, tools);
        self.clock.task_over.store(false, Ordering::Relaxed);
        answered
    }

    fn spent_in_cue(&self) -> Usage {
        self.seat.spent_in_cue()
    }
}

/// `seated`, the player at `seat` of the match called `of`, as a task of its crew at each cue where there are crews.
fn tasked(
    seated: Seated,
    clock: &Arc<Clock>,
    crews: Option<&Arc<dyn crews::Engine>>,
    (of, seat): (&str, usize),
) -> Box<dyn MatchPlayer> {
    let Some(crews) = crews else { return Box::new(seated) };
    let over = clock.clone();
    let ends = Arc::new(move || {
        over.task_over.store(true, Ordering::Relaxed);
        over.looks();
    });
    Box::new(Tasked { seat: crews.seat(Box::new(seated), of, seat, ends), clock: clock.clone() })
}

fn played(
    sits: Sits,
    clock: &Arc<Clock>,
    field: &[(i32, f64)],
    now: fn() -> i64,
    crews: Option<&Arc<dyn crews::Engine>>,
    at: (&str, usize),
) -> (Player, Learned) {
    match sits {
        Sits::Search(version, strength) => {
            let (field, over) = (field.to_vec(), clock.clone());
            let prior = Rc::new(move |_: &_| prior_of(field.clone()));
            let cancelled = Rc::new(move || over.cut().is_some());
            let player = SearchPlayer::new(prior, strength, cancelled, *version, Box::new(|_, _| {}));
            (Player::Door(Box::new(Searching { player, clock: clock.clone() })), Learned::default())
        }
        Sits::Model(seat) => {
            let (seated, learned) = seated(*seat, clock, now);
            (Player::Told(tasked(seated, clock, crews, at)), learned)
        }
    }
}

/// A model's session at its seat, on the thread that asks it.
pub(crate) fn seated(seat: Seat, clock: &Arc<Clock>, now: fn() -> i64) -> (Seated, Learned) {
    let Seat { model, ask, session, keeps, traces, learned } = seat;
    let traces: Tracing = traces.map(|t| Arc::new(Mutex::new(t)));
    let calls = model.calls();
    let model = Box::new(Timed { model, clock: clock.clone(), traces: traces.clone(), calls });
    let mut player = AgentPlayer::new(model, ask, Rc::new(now), session);
    player.keep = Box::new(move |session| keeps(session));
    if let Some(traces) = traces.clone() {
        player.trace = Box::new(move |event| writing(&traces).hears(event));
    }
    let over = clock.clone();
    player.cut = Box::new(move || over.cut_of_cue());
    let still = clock.clone();
    player.waits = Rc::new(move |ms| still.waits(Duration::from_millis(u64::try_from(ms).unwrap_or(0))));
    (Seated { player, clock: clock.clone(), traces }, learned)
}

/// The match played, on its thread.
fn play(input: Input, asked: &Asked, tell: &Tell<Told>) {
    let Input { id, seed, seats, at, rules, sits, engines, cards, root, field, crews, clock: now } = input;
    let header = match_table::header(&id, seed, &seats, at);
    let game = DuelGame::start(&header, at).unwrap_or_else(|thrown| panic!("{}", thrown.what));
    let kit = effects::kit(root.as_ref(), &cards);
    let printed = cards.clone();
    let clock = Clock::new(asked.clone(), rules.cue_millis);
    let _watch = clock.watched();
    let [one, two] = sits;
    let of = |sits, seat| played(sits, &clock, &field, now, crews.as_ref(), (&id, seat));
    let (one, two) = (of(one, 0), of(two, 1));
    let (players, learned) = (vec![one.0, two.0], Rc::new([one.1, two.1]));
    let of = |seat: i32| usize::try_from(seat).unwrap_or(usize::MAX);
    let (books, studied) = (learned.clone(), learned);
    let reaches = Reaches {
        card_text: Box::new(move |name| cards.by_name(name).map(|c| format!("{}\n{}", c.type_name, c.description))),
        now: Box::new(now),
        playbook: Box::new(move |seat| books.get(of(seat))?.playbook.clone()),
        knowledge: Box::new(move |seat, tool, input| studied.get(of(seat))?.studied.as_ref()?(tool, input)),
        ..Reaches::default()
    };
    let pace = Duration::from_millis(u64::try_from(rules.pace_ms).unwrap_or(0));
    let mut table = MatchTable::new(game, Rc::new(kit.catalog.clone()), rules, reaches);
    let (mut told, says, still) = (table.game.entries.len(), tell.clone(), clock.clone());
    table.on_move = Box::new(move |game| {
        let entries = game.entries.get(told..).unwrap_or_default().to_vec();
        told = game.entries.len();
        let cursor = i32::try_from(entries.len()).unwrap_or(i32::MAX);
        let moves = DuelRecord { entries, cursor, ..game.record("", None, None, 0) };
        if let Ok(moves) = DuelCodec::encode(&moves) {
            says.say(Told::Moves(moves));
        }
        still.waits(pace);
    });
    let says = tell.clone();
    let status = Rc::new(RefCell::new(move |words: &str| says.say(Told::Status(words.to_string()))));
    let mut m = AiMatch::new(table, players, engines, status, Some(kit));
    m.now = Box::new(now);
    m.cards = Some(printed);
    let says = tell.clone();
    m.spent = Box::new(move |tokens| says.say(Told::Spent(tokens)));
    let says = tell.clone();
    m.used = Box::new(move |usage| says.say(Told::Used(usage.to_vec())));
    m.cut = Box::new(move || clock.cut());
    let stopped = |words: String| End { result: None, words, stopped: true };
    let end = match m.run() {
        Ok(Some(end)) => End { result: end.result, words: end.words, stopped: end.stopped },
        Ok(None) => {
            let turn = m.table.state().turn;
            let _ = m.table.say("Stopped by the person: no result is kept.");
            stopped(format!("Stopped by the person in turn {turn}."))
        }
        Err(thrown) => stopped(format!("The match stopped: {}.", thrown.what)),
    };
    tell.say(Told::Over(Box::new(end)));
}

/// Whether a match is played now.
pub fn running(app: &App) -> bool {
    app.held::<Duels>().is_some_and(|duels| duels.matches.running())
}

/// A match on the table ends where it stands.
pub fn stop(app: &mut App) {
    if running(app) {
        app.with(|duels: &mut Duels, _| duels.matches.stop());
    }
}

/// `matchProblems(h, choice)`: what is wrong with starting it here, in words; none when it can start.
pub fn problems(app: &App, duels: Option<&Duels>, choice: &MatchChoice) -> Vec<String> {
    let mut out = Vec::new();
    if !app.settings().ai.enabled {
        out.push("Ai is off (Settings \u{203a} Assistant \u{203a} Connections): there is no Ai to play.".to_string());
    }
    if duels.is_some_and(Duels::networked) {
        out.push("This is a networked table: Ai vs Ai is never played on one.".to_string());
    }
    let [one, two] = &choice.connections;
    let reached = app.held::<Connections>().is_some_and(|c| c.0.is_some());
    for c in std::iter::once(one).chain((one.id != two.id).then_some(two)) {
        out.extend(unusable(c));
        if app.android && runs_as_cli(c) && unusable(c).is_none() {
            out.push(format!("{} runs on the desktop app only.", called(c)));
        }
        if c.provider != SEARCH_PROVIDER && unusable(c).is_none() && !reached {
            out.push(format!("{} cannot be asked. {UNREACHED} Search plays a seat without it.", called(c)));
        }
    }
    for s in choice.seats.iter().filter(|s| s.main.is_empty()) {
        let deck = if kotlin::is_blank(&s.deck_name) { "A seat's deck" } else { &s.deck_name };
        out.push(format!("{deck} has no Main Deck to draw from."));
    }
    out
}

/// `startAiVsAi(h, choice)`: a match begun, each seat a session of its own on the match's table. None when it began, else why
/// not.
pub fn start(app: &mut App, choice: &MatchChoice) -> Option<String> {
    app.with(|_: &mut Connections, _| ());
    // What a seat studied is asked of the tools, so they are there.
    app.with(|_: &mut Host, _| ());
    let why = app.with(|duels: &mut Duels, app| {
        let duels = &mut *duels;
        if let Some(why) = problems(app, Some(duels), choice).into_iter().next() {
            return Some(why);
        }
        if duels.matches.running() {
            return Some(ON_THE_TABLE.to_string());
        }
        let connect = app.held::<Connections>().and_then(|c| c.0.clone());
        let mut sits = Vec::new();
        for seat in 0..2 {
            match sit(app, duels, choice, seat, connect.as_ref()) {
                Ok(sat) => sits.push(sat),
                Err(why) => {
                    return Some(format!("Could not connect to {}: {why}", called(&choice.connections[seat])));
                }
            }
        }
        let [one, two] = <[Sits; 2]>::try_from(sits).ok()?;
        duels.begin_match(app, choice, [one, two])
    });
    if why.is_none() {
        app.go(PageId::Duel, None);
    }
    why
}

/// A deal nobody chose.
pub(super) fn fresh_seed() -> i64 {
    let id = crate::library::new_id().replace('-', "");
    i64::from_str_radix(&id[..8], 16).unwrap_or(1) & 0x7fff_ffff
}

/// A seat's player, with what it alone is told.
fn sit(
    app: &App,
    duels: &Duels,
    choice: &MatchChoice,
    seat: usize,
    connect: Option<&Rc<dyn Connect>>,
) -> Result<Sits, String> {
    let (c, s) = (&choice.connections[seat], &choice.seats[seat]);
    let (ai, prefs) = (&app.settings().ai, &app.settings().duel);
    if c.provider == SEARCH_PROVIDER {
        return Ok(Sits::Search(Box::new(version_in_use(&duels.store)), Strength::of(&prefs.ai_strength)));
    }
    let connect = connect.ok_or("nothing here reaches a model")?;
    let offered = specs(&ai_match::tools());
    let model = connect.model(app, c, &offered)?;
    // Its own deck's guide, and never the other's; none for a seat without its brain.
    let dealt = SeatSetup {
        name: s.name.clone(),
        main: s.main.clone(),
        extra: s.extra.clone(),
        deck_id: s.deck_id.clone(),
        deck_name: s.deck_name.clone(),
    };
    let learned = if s.deck_id.is_some() && !s.no_brain { connect.learned(app, &dealt) } else { Learned::default() };
    let who = Playing {
        name: super::library::ai_name(app),
        seat: i32::from(seat == 1),
        seat_name: &s.name,
        deck_name: &s.deck_name,
        guide: &learned.guide,
        against: None,
    };
    let system = match_prompt::system(&who, &choice.rules);
    let provider = providers::by_id(Some(&c.provider));
    let usual = match provider {
        Some(p) if kotlin::is_blank(&ai.effort) => p.default_effort,
        _ => ai.effort.as_str(),
    };
    let effort = strength::effort(&prefs.ai_strength, provider.map_or(&[][..], |p| p.efforts), usual);
    let id = format!("{}{}", chat::SEAT_PREFIX, crate::library::new_id());
    let now = duels.now();
    let session = AiSession {
        title: format!("Ai vs Ai \u{b7} {} \u{b7} {}", s.name, s.deck_name),
        created_at: now,
        updated_at: now,
        connection: Some(c.id.clone()),
        system: system.clone(),
        mode: chat::MODE_MATCH.into(),
        deck_id: s.deck_id.clone(),
        deck_name: Some(s.deck_name.clone()),
        ..AiSession::new(&id)
    };
    let ask = Asking {
        system,
        specs: offered,
        model: c.model.clone(),
        effort: effort.to_string(),
        steps: usize::try_from(choice.rules.cue_steps).unwrap_or(0),
        budget: model.room(),
    };
    let traces = connect.traces(chat::MODE_MATCH, &id, c);
    Ok(Sits::Model(Box::new(Seat { model, ask, session, keeps: connect.keeps(), traces, learned })))
}

/// The table's tools in this table's own words, and no other.
pub(crate) fn specs(names: &[&str]) -> Vec<ToolSpec> {
    let own: Vec<ToolSpec> =
        neue_core::ai::ai_tools::all().iter().filter(|t| names.contains(&t.name.as_str())).cloned().collect();
    match_prompt::tools(&own)
}

/// What a match told, whatever page is on show. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<Duels>().is_none_or(|d| !d.matches.running()) {
        return false;
    }
    let heard = app.with(|duels: &mut Duels, app| duels.hear_the_match(app));
    super::brain_pairs::go_on(app);
    heard
}

impl Duels {
    /// `spectating`: a match of Ai's is on the table: watched, never played into. One under way while this player sits at
    /// others' table is not.
    pub fn spectating(&self) -> bool {
        self.matches.live.is_some() && !self.net.guest()
    }

    /// `looksOn`: what is on the table is others' duel, a match of Ai's or a Lounge room's: read, and never played into.
    pub fn looks_on(&self) -> bool {
        self.spectating() || self.watching()
    }

    /// `DuelMatches.start`: the match dealt and begun; why it could not be.
    fn begin_match(&mut self, app: &App, choice: &MatchChoice, sits: [Sits; 2]) -> Option<String> {
        let now = self.now();
        let seed = choice.seed.unwrap_or_else(fresh_seed);
        // A record of its own, however soon after the last it begins.
        self.load_results();
        let taken = |id: &String| self.records.results.iter().any(|r| r.id == *id);
        let id = (now..now + 10_000).map(|at| format!("avai{at}")).find(|id| !taken(id)).unwrap_or_default();
        let header = match_table::header(&id, seed, &choice.seats, now);
        let game = match DuelGame::start(&header, now) {
            Ok(game) => game,
            Err(thrown) => return Some(thrown.what.to_string()),
        };
        let sessions = sits.iter().map(|s| match s {
            Sits::Search(..) => String::new(),
            Sits::Model(seat) => seat.session.id.clone(),
        });
        let sessions = sessions.collect();
        let engine =
            |s: &MatchSeat| Engine { connection: s.connection.clone(), model: s.model.clone(), no_brain: s.no_brain };
        let input = Input {
            id,
            seed,
            seats: choice.seats.clone(),
            at: now,
            rules: choice.rules.clone(),
            sits,
            engines: choice.seats.iter().map(engine).collect(),
            cards: app.builder.cards.clone(),
            root: app.folder.clone(),
            field: field_of(app).map(|(cards, _)| cards).unwrap_or_default(),
            crews: crews::engine(app),
            clock: self.clock,
        };
        let begun = Work::begin("Ai vs Ai", app.waker.clone(), move |asked, tell| play(input, asked, tell));
        let run = match begun {
            Ok(run) => run,
            Err(why) => return Some(why),
        };
        let short = |s: &MatchSeat| {
            let short = model_names::short(&s.model);
            if kotlin::is_blank(&short) { s.name.clone() } else { short }
        };
        self.matches = Matches {
            live: Some(game),
            run: Some(run),
            ending: None,
            status: Some("Dealing".into()),
            ended: None,
            engines: choice.seats.iter().map(|s| s.name.clone()).collect(),
            decks: choice.seats.iter().map(|s| s.deck_name.clone()).collect(),
            spent: 0,
            budget: choice.rules.token_cap,
            usage: vec![Usage::default(); 2],
            prices: choice.connections.iter().map(price_of).collect(),
            models: choice.seats.iter().map(short).collect(),
            sessions,
            series: choice.series.clone(),
            written: Written::default(),
        };
        self.close_replay();
        // What was half done at the duel in play waits for it to come back, but nothing of it stands over the match.
        self.close_spotlight();
        self.stop_the_search();
        self.strip = None;
        (self.attaching, self.attacking, self.lp_pad, self.placed) = (None, None, None, None);
        self.clear_selection();
        self.turned();
        None
    }

    /// `close()`: back to the duel in play: the match's table put away, once it is over.
    pub fn close_match(&mut self) {
        if self.matches.running() || self.matches.live.take().is_none() {
            return;
        }
        self.matches.ended = None;
        self.matches.engines = Vec::new();
        self.matches.decks = Vec::new();
        self.strip = None;
        self.clear_selection();
        self.turned();
    }

    /// What the match has told since it was last asked.
    fn hear_the_match(&mut self, app: &mut App) -> bool {
        let mut heard = false;
        while let Some(came) = self.matches.run.as_ref().and_then(Work::next) {
            heard = true;
            match came {
                Came::Found(Told::Moves(moves)) => self.goes_on(&moves),
                Came::Found(Told::Status(words)) => self.matches.status = Some(words),
                Came::Found(Told::Spent(tokens)) => self.matches.spent = tokens,
                Came::Found(Told::Used(usage)) => self.matches.usage = usage,
                Came::Found(Told::Over(end)) => self.matches.ending = Some(*end),
                Came::Died(why) => {
                    let words = format!("The match stopped: {why}.");
                    self.matches.ending = Some(End { result: None, words, stopped: true });
                }
                Came::Over => self.match_over(app),
            }
        }
        heard
    }

    /// The match's table moved on by what was just made on it.
    fn goes_on(&mut self, moves: &str) {
        let Some(game) = &mut self.matches.live else { return };
        let Some(moves) = DuelCodec::decode(moves) else { return };
        let Ok((state, _)) = DuelSetup::fold(&moves.entries, game.state.clone()) else { return };
        game.entries.extend(moves.entries);
        game.cursor = game.entries.len();
        game.state = state;
        self.writes_as_it_goes();
        self.turned();
    }

    /// The match so far in the library as another turn of it begins (LATER 51): what is lost with the app is a turn, and not the game
    /// that was paid for. It counts for nobody, and its name says that it is not finished.
    fn writes_as_it_goes(&mut self) {
        let Some(game) = &self.matches.live else { return };
        if self.matches.written.turn == game.state.turn {
            return;
        }
        self.matches.written.turn = game.state.turn;
        let record = game.record(&self.matches.named(" (not finished)"), None, None, self.now());
        let Some(text) = self.match_s_own(&record) else { return };
        // A disk that refuses is said once, as it ends.
        let id = self.matches.written.kept.as_ref().map(|(id, _)| id.clone());
        let id = id.unwrap_or_else(|| self.free_id(record.saved));
        // Refused, what is there is still the match's, and the next turn goes in its place.
        if self.writes_the_replay(&id, &text).is_ok() {
            self.matches.written.kept = Some((id, text));
        }
    }

    /// `record` as it is written; none once the person has had the match's replay in hand, which is left as they left it.
    fn match_s_own(&self, record: &DuelRecord) -> Option<String> {
        let text = DuelCodec::encode(record).ok()?;
        // One another program holds just now is not one the person changed.
        let theirs = |(id, was): &(String, String)| match self.replay_s_text(id) {
            Kept::Read(text) => text != *was,
            Kept::None => true,
            Kept::Unread => false,
        };
        (!self.matches.written.kept.as_ref().is_some_and(theirs)).then_some(text)
    }

    /// The match that is over kept, in the place of what was written of it as it went.
    fn keeps_the_match(&mut self, name: &str, game: &DuelGame) {
        let record = game.record(name, None, None, self.now());
        let own = self.match_s_own(&record);
        match (own, self.matches.written.kept.take()) {
            // Refused there, it is kept beside.
            (Some(text), Some((id, _))) if self.writes_the_replay(&id, &text).is_ok() => self.load_replays(),
            _ => self.keep_game(name, game),
        }
    }

    /// It is over: its record and its replay kept, and the person told, whatever page they are on.
    fn match_over(&mut self, app: &mut App) {
        self.matches.run = None;
        self.matches.status = None;
        let none = || End { result: None, words: "The match stopped.".into(), stopped: true };
        let end = self.matches.ending.take().unwrap_or_else(none);
        if let Some(result) = end.result {
            self.load_results();
            self.write_result(DuelResult { series: self.matches.series.clone(), ..result });
        }
        if let Some(game) = self.matches.live.clone() {
            let name = self.matches.named(if end.stopped { " (stopped)" } else { "" });
            self.keeps_the_match(&name, &game);
        }
        // A reach for its table refused in the same moment is answered by this: it is over.
        self.problem = None;
        app.note(format!("Ai vs Ai: {}", end.words));
        for words in self.unsaid.drain(..) {
            app.note(words);
        }
        self.pairs.ended = Some(if end.stopped { Err(end.words.clone()) } else { Ok(()) });
        self.matches.ended = Some(end.words);
    }
}

#[cfg(test)]
mod tests {
    use super::Gone;
    use std::time::Duration;

    #[test]
    fn what_nobody_looked_at_for_long_was_slept_through() {
        let mut gone = Gone::default();
        let start = gone.looked;
        let (second, evening) = (Duration::from_secs(1), Duration::from_secs(29));
        assert_eq!(gone.looks(start + evening), evening);
        let morning = start + Duration::from_hours(8);
        assert_eq!(gone.looks(morning), evening);
        assert_eq!(gone.looks(morning + second), evening + second);
    }
}
