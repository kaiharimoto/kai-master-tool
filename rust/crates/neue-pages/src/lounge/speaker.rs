//! Ai's side of a room's table or of its conversation (`LoungeAiPlayers.kt`, `NeueLoungeAi.kt`; `docs/LOUNGE.md`, L5): a thread
//! that waits on its models, so the window never does. Every seat and every conversation is a session of its own, made here
//! with nothing of another's; the thread is handed words and hands back what was answered. What a session does at the table it
//! asks of the window, one call at a time: the duel is the window's, and a person may have moved while Ai thought.
//!
//! What a session reads and writes is counted as each of its requests is answered ([`Spent`]), so one that is cut short or let
//! go of has spent what it spent. Let go of, the thread's request under way is ended.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::{AgentEvent, Thrown, ToolRunner};
use neue_core::ai::chat::{self, AiSession, Role, ToolResult, ToolUse};
use neue_core::ai::learn_tools;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::providers::providers;
use neue_core::duel::Thrown as TableThrown;
use neue_core::duel::ai::strength;
use neue_core::duel::lounge::lounge_talk;
use neue_core::duel::matches::ai_match::{Asking, CueResult, Cut, MatchPlayer};
use neue_core::duel::matches::match_prompt::{self, Playing};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::Texts;
use neue_core::duel::net::duel_wire;
use neue_core::duel::verbs::{DuelCardInfo, DuelCatalog};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::prep::prep_plan;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;

use crate::pages::duel::ai_name;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::matches::{Clock, Connections, LOOK, Learned, Seat, Seated, seated, specs, unusable};
use crate::shell::{App, Waker};
use crate::work::{Came, Work};

/// `TALK_STEPS`: rounds of tools for one answer in a room's conversation: a card or two read, the table looked at again.
const TALK_STEPS: usize = 4;
/// `STREAM_MS`: how often a room is sent an answer being written, however fast its words come.
const STREAM: Duration = Duration::from_millis(250);

/// `NeueLoungeAi.rules`: a people's table: no turn cap and no match's budget (the day's is the cap), each person's own windows
/// kept by the table.
pub fn rules() -> MatchRules {
    MatchRules {
        turn_cap: i32::MAX,
        max_cues: i32::MAX,
        token_cap: i64::MAX,
        windows: duel_wire::ACTIVATIONS.into(),
        pace_ms: 600,
        ..MatchRules::default()
    }
}

/// Tokens read and written and not counted against the day yet, by whichever thread they were spent on.
pub(crate) type Spent = Arc<AtomicI64>;

/// Ai as the Lounge's rooms may have it, on the person's own connection (`NeueLoungeAi`).
pub struct Players<'a> {
    app: &'a App,
    duels: &'a Duels,
    /// The rules Ai plays a room's table by.
    pub rules: MatchRules,
}

/// Who a seat of Ai's plays as, and what it alone is told.
pub(crate) struct SeatOf<'a> {
    pub seat: i32,
    pub name: &'a str,
    pub deck: &'a str,
    /// The person across; none for another seat of Ai's.
    pub against: Option<&'a str>,
    /// The person's own library deck it plays; none for a friend's, which nothing of theirs applies to.
    pub library: Option<&'a str>,
    pub strength: &'a str,
}

/// A session about to be handed to its thread, and its deck's playbook, which the window reads each position by.
pub(crate) struct Ready {
    seat: Box<Seat>,
    pub playbook: Option<Playbook>,
}

/// The app's cards by their passcodes, held by whoever reads them.
struct Pool(Arc<CardIndex>);

impl DuelCatalog for Pool {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.0.by_id(CardId(code)).map(DuelCardInfo::of)
    }
}

impl<'a> Players<'a> {
    /// Ai as this window has it.
    pub fn of(app: &'a App, duels: &'a Duels) -> Self {
        Players { app, duels, rules: rules() }
    }

    /// `name`.
    pub(crate) fn name(&self) -> &str {
        ai_name(self.app)
    }

    fn connection(&self) -> Option<&AiConnection> {
        self.app.settings().ai.connection()
    }

    /// `aiDailyTokens`: the most of a day, all rooms together.
    pub(crate) fn cap(&self) -> i64 {
        self.app.settings().lounge.ai_daily_tokens
    }

    /// The day `now` is in, where the person is.
    pub(crate) fn today(&self, now: i64) -> String {
        prep_plan::iso_of(now.wrapping_add((self.app.zone)(now)).div_euclid(86_400_000))
    }

    /// `unavailable()`, but for what the day has spent: why Ai cannot play now.
    pub(crate) fn why_not(&self) -> Option<String> {
        let Some(c) = self.connection() else { return Some("kai has no Ai connection set up".into()) };
        if unusable(c).is_some() {
            let why = "kai's Ai runs on a plan's command-line app; the Lounge's tables need an API connection";
            return Some(why.into());
        }
        (self.cap() <= 0).then(|| "kai keeps Ai out of the Lounge".into())
    }

    pub(crate) fn waker(&self) -> Waker {
        self.app.waker.clone()
    }

    /// The cards, for a table of Ai's to read their kinds by.
    pub(crate) fn catalog(&self) -> Rc<dyn DuelCatalog> {
        Rc::new(Pool(self.app.builder.cards.clone()))
    }

    /// `cardText(name)`: a card's printed text.
    pub(crate) fn texts(&self) -> Texts {
        let cards = self.app.builder.cards.clone();
        Box::new(move |name| cards.by_name(name).map(|c| format!("{}\n{}", c.type_name, c.description)))
    }

    /// `player(seat, …)`: a session for one seat of a room's table.
    pub(crate) fn player(&self, of: &SeatOf<'_>) -> Result<Ready, String> {
        let learned = match (of.library, self.reach()) {
            (Some(deck), Ok(reach)) => reach.learned(self.app, deck, of.deck),
            _ => Learned::default(),
        };
        let who = Playing {
            name: self.name(),
            seat: of.seat,
            seat_name: of.name,
            deck_name: of.deck,
            guide: &learned.guide,
            against: of.against,
        };
        let asking = Asking {
            system: match_prompt::system(&who, &self.rules),
            specs: specs(&neue_core::duel::matches::ai_match::tools()),
            steps: strength::steps(of.strength, usize::try_from(self.rules.cue_steps).unwrap_or(0)),
            ..Asking::default()
        };
        let session = AiSession {
            title: format!("Lounge \u{b7} {} \u{b7} {}", of.name, of.deck),
            deck_id: of.library.map(str::to_string),
            deck_name: Some(of.deck.to_string()),
            ..self.session()
        };
        self.ready("lounge-seat", asking, session, learned, of.strength)
    }

    /// `talker(roomName, seatName)`: a room's conversation: everyone's, or one player's own.
    pub(crate) fn talker(&self, room: &str, seat_name: Option<&str>, strength: &str) -> Result<Ready, String> {
        let asking = Asking {
            system: lounge_talk::system(self.name(), seat_name),
            specs: specs(&lounge_talk::TOOLS),
            steps: TALK_STEPS,
            ..Asking::default()
        };
        let whose = seat_name.map(|seat| format!(" \u{b7} {seat}")).unwrap_or_default();
        let session = AiSession { title: format!("Lounge \u{b7} {room}{whose}"), ..self.session() };
        self.ready("lounge-talk", asking, session, Learned::default(), strength)
    }

    fn reach(&self) -> Result<Rc<dyn crate::pages::duel::matches::Connect>, String> {
        let reach = self.app.held::<Connections>().and_then(|c| c.0.clone());
        reach.ok_or_else(|| "nothing here reaches a model".to_string())
    }

    fn session(&self) -> AiSession {
        let now = self.duels.now();
        AiSession {
            created_at: now,
            updated_at: now,
            mode: chat::MODE_MATCH.into(),
            ..AiSession::new(&format!("{}{}", chat::SEAT_PREFIX, crate::library::new_id()))
        }
    }

    /// A model of the session's own, asked as hard as the room asks. Its conversation is the table's, never kept among the
    /// person's.
    fn ready(
        &self,
        word: &str,
        ask: Asking,
        session: AiSession,
        learned: Learned,
        hard: &str,
    ) -> Result<Ready, String> {
        let c = self.connection().ok_or("No Ai connection")?;
        let reach = self.reach()?;
        let model = reach.model(self.app, c)?;
        let provider = providers::by_id(Some(&c.provider));
        let usual = &self.app.settings().ai.effort;
        let usual = match provider {
            Some(p) if kotlin::is_blank(usual) => p.default_effort,
            _ => usual.as_str(),
        };
        let effort = strength::effort(hard, provider.map_or(&[][..], |p| p.efforts), usual).to_string();
        let ask = Asking { model: c.model.clone(), effort, budget: model.room(), ..ask };
        let session = AiSession { connection: Some(c.id.clone()), system: ask.system.clone(), ..session };
        let traces = reach.traces(word, &session.id, c);
        let playbook = learned.playbook.clone();
        let seat = Seat { model, ask, session, keeps: Arc::new(|_| {}), traces, learned };
        Ok(Ready { seat: Box::new(seat), playbook })
    }
}

/// What a room asks of its thread.
enum Order {
    /// A session takes its place.
    Sits(usize, Box<Seat>),
    /// It is cued: `CueResult` comes of it.
    Cue(usize, String),
    /// So many milliseconds and no longer, for the people at the table to follow.
    Rest(i64),
    /// A move of the call under way was shown: the same, before the next.
    Shown(u64),
    /// And its answer.
    Answer(u64, Result<ToolResult, String>),
}

/// What it tells the room.
pub(crate) enum Tells {
    /// A tool the session calls, by its number: it waits for its answer.
    Calls(u64, ToolUse),
    /// The last move of a call has stood for its moment.
    Shown(u64),
    /// The answer being written, so far.
    Words(String),
    /// The session's last words to its cue, and what the cue came to.
    Said(Option<String>, Result<CueResult, Cut>),
    /// It rested.
    Rested,
}

/// A thread of a room's, and what is asked of it. Let go of, it ends.
pub(crate) struct Speaker {
    orders: Sender<Order>,
    work: Work<Tells>,
}

impl Speaker {
    /// A thread for a table (`paced` as its rules say) or a conversation; why there is none.
    pub fn begin(name: &str, waker: Waker, rules: &MatchRules, spent: Spent) -> Result<Self, String> {
        let (orders, asked) = channel();
        let (millis, pace) = (rules.cue_millis, rules.pace_ms);
        let work = Work::begin(name, waker, move |stop, tell| {
            let clock = Clock::new(stop.clone(), millis);
            let desk = Desk { orders: asked, clock, pace, calls: Cell::new(0), tell: tell.clone(), spent };
            desk.serves();
        })?;
        Ok(Speaker { orders, work })
    }

    fn order(&self, order: Order) {
        // One that ended is told by its work.
        let _ = self.orders.send(order);
    }

    pub fn sits(&self, at: usize, ready: Ready) {
        self.order(Order::Sits(at, ready.seat));
    }

    pub fn cue(&self, at: usize, text: String) {
        self.order(Order::Cue(at, text));
    }

    pub fn rest(&self, millis: i64) {
        self.order(Order::Rest(millis));
    }

    pub fn shown(&self, call: u64) {
        self.order(Order::Shown(call));
    }

    pub fn answer(&self, call: u64, answer: Result<ToolResult, String>) {
        self.order(Order::Answer(call, answer));
    }

    /// The next thing it told.
    pub fn next(&self) -> Option<Came<Tells>> {
        self.work.next()
    }
}

/// The thread's own side.
struct Desk {
    orders: Receiver<Order>,
    clock: Arc<Clock>,
    pace: i64,
    calls: Cell<u64>,
    tell: crate::work::Tell<Tells>,
    spent: Spent,
}

/// A session at its place, what it studied of its own deck, and its last words.
struct Sitting {
    player: Seated,
    learned: Learned,
    said: Rc<RefCell<Option<String>>>,
}

fn time(millis: i64) -> Duration {
    Duration::from_millis(u64::try_from(millis).unwrap_or(0))
}

impl Desk {
    fn serves(&self) {
        let mut sitting: HashMap<usize, Sitting> = HashMap::new();
        while let Ok(order) = self.orders.recv() {
            match order {
                Order::Sits(at, seat) => drop(sitting.insert(at, self.sits(*seat))),
                Order::Rest(millis) => {
                    self.clock.waits(time(millis));
                    self.tell.say(Tells::Rested);
                }
                Order::Cue(at, text) => {
                    let Some(Sitting { player, learned, said }) = sitting.get_mut(&at) else { continue };
                    *said.borrow_mut() = None;
                    // While it is cued, and no longer: a person's turn may take an hour.
                    let _watch = self.clock.watched();
                    let came = player.cue(&text, &mut Calls { desk: self, learned });
                    self.tell.say(Tells::Said(said.borrow_mut().take(), came));
                }
                // Of a call whose cue ran out of time.
                Order::Shown(_) | Order::Answer(..) => {}
            }
        }
    }

    fn sits(&self, seat: Seat) -> Sitting {
        let (mut player, learned) = seated(seat, &self.clock, crate::library::now);
        let said = Rc::new(RefCell::new(None));
        let (spent, words) = (self.spent.clone(), said.clone());
        let mut traced = std::mem::replace(&mut player.player.trace, Box::new(|_| {}));
        player.player.trace = Box::new(move |event| {
            match event {
                AgentEvent::Round { usage, .. } => {
                    spent.fetch_add(usage.read().saturating_add(usage.output).max(0), Ordering::SeqCst);
                }
                // The last thing it says to this cue, never an earlier one's.
                AgentEvent::Appended(turn) if turn.role == Role::Assistant => {
                    let text = turn.text();
                    if !kotlin::is_blank(&text) {
                        *words.borrow_mut() = Some(text);
                    }
                }
                _ => {}
            }
            traced(event);
        });
        let (tell, mut last) = (self.tell.clone(), None::<Instant>);
        player.player.on_text = Some(Box::new(move |words| {
            if last.is_none_or(|at| at.elapsed() >= STREAM) {
                last = Some(Instant::now());
                tell.say(Tells::Words(words.to_string()));
            }
        }));
        Sitting { player, learned, said }
    }
}

/// A session's tools: what it studied of its own deck is read here, and everything else is the window's to answer.
struct Calls<'a> {
    desk: &'a Desk,
    learned: &'a Learned,
}

fn thrown(why: &str) -> Thrown {
    Thrown { message: Some(why.to_string()), kind: "Exception".to_string() }
}

impl ToolRunner for Calls<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
        if let Some(studied) = self.learned.studied.as_ref().filter(|_| learn_tools::READING.contains(&name)) {
            let none = || ("Nothing is kept on your deck for that.".to_string(), true);
            let (said, is_error) = studied(name, &call.input).map_or_else(none, |said| (said, false));
            return Ok(ToolResult { is_error, ..ToolResult::new(&call.id, &call.name, &said) });
        }
        let desk = self.desk;
        let number = desk.calls.get() + 1;
        desk.calls.set(number);
        desk.tell.say(Tells::Calls(number, call.clone()));
        loop {
            match desk.orders.recv_timeout(LOOK) {
                Ok(Order::Answer(of, answer)) if of == number => return answer.map_err(|why| thrown(&why)),
                Ok(Order::Shown(of)) if of == number => {
                    desk.clock.waits(time(desk.pace));
                    if desk.clock.cut().is_none() {
                        desk.tell.say(Tells::Shown(number));
                    }
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(thrown("the table is gone")),
            }
            if desk.clock.cut().is_some() {
                return Err(thrown("this cue is over"));
            }
        }
    }
}

/// `Runner.run`: what a table's tool answered, as the session is told it.
pub(crate) fn answered(call: &ToolUse, said: Result<(String, bool), TableThrown>) -> Result<ToolResult, String> {
    match said {
        Ok((text, is_error)) => Ok(ToolResult { is_error, ..ToolResult::new(&call.id, &call.name, &text) }),
        Err(why) => Err(why.to_string()),
    }
}
