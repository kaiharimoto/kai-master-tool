//! `core/duel/match/AiMatch.kt`: a match of two sessions, from the opening roll to its end. The referee says who is cued
//! ([`match_referee::next`]), the player answers through its own tools or its own door, and what a cue left undone the
//! table does ([`match_referee::after`]). A seat's own conversation only ever grows at its end ([`AgentPlayer`]).
//!
//! Parity lanes: `match-run`, `match-series`.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

use crate::ai;
use crate::ai::agent_loop::{self, AgentEvent, AgentLoop, ModelBackend, ToolRunner, TurnRequest};
use crate::ai::chat::{AiSession, ChatTurn, Part, Role, ToolResult, ToolUse, Usage};
use crate::ai::compaction;
use crate::ai::held;
use crate::ai::learn_tools;
use crate::ai::providers::prices::{self, Price};
use crate::ai::tool_spec::ToolSpec;
use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::ai::cue;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::DuelGame;
use crate::duel::provenance::Provenance;
use crate::duel::record::duel_results::{self, CONCEDE, DuelResult, Engine, LIMIT, LP};
use crate::duel::record::hand_count::{self, HandCount};
use crate::duel::search::seat_door::{CueKind, DoorPlayer};
use crate::duel::text::words::seat_name;
use crate::kotlin;
use crate::model::card::CardId;
use crate::search::card_index::CardIndex;

use super::match_door::MatchDoor;
use super::match_prompt;
use super::match_referee::{self, Cued, MatchMemo, MatchRules, Next, RESOLVE_FOR};
use super::match_table::MatchTable;

/// `CueResult`: what a cue spent, and why it failed if it did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CueResult {
    /// `tokens`.
    pub tokens: i64,
    /// `failed`.
    pub failed: Option<String>,
    /// `usage`.
    pub usage: Usage,
}

/// Why a cue was cut short, where Kotlin's would be cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cut {
    /// Its time ran out: the moves made before it stand.
    TimedOut,
    /// The person stopped the match.
    Stopped,
    /// The player threw, with what it said.
    Threw(String),
}

/// `MatchPlayer`: whoever plays a seat, cued with words and handed the seat's own tools.
pub trait MatchPlayer {
    /// `cue(text, tools)`.
    ///
    /// # Errors
    ///
    /// The cue was cut short.
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut>;

    /// `spentInCue`: what the cue under way has spent, for one that never says.
    fn spent_in_cue(&self) -> Usage {
        Usage::default()
    }
}

/// A seat's player: one told in words, or one the app plays through the seat's door.
pub enum Player {
    /// A session.
    Told(Box<dyn MatchPlayer>),
    /// The app's own.
    Door(Box<dyn DoorPlayer>),
}

/// `PAGE_TOKENS`: a conversation longer than this starts a new page.
pub const PAGE_TOKENS: i32 = 120_000;
/// `PAGE_SHARE`: or longer than this share of the model's room.
pub const PAGE_SHARE: f64 = 0.45;
/// `NEW_PAGE`.
pub const NEW_PAGE: &str = "(A new page of your record: what came before is kept, but not sent again. The table below is all you need; your plan, if you had one, say again to yourself in a line.)";

/// How an [`AgentPlayer`]'s model is asked.
#[derive(Debug, Clone, Default)]
pub struct Asking {
    /// `system`.
    pub system: String,
    /// `specs`.
    pub specs: Vec<ToolSpec>,
    /// `model`.
    pub model: String,
    /// `effort`.
    pub effort: String,
    /// `steps`: rounds a cue.
    pub steps: usize,
    /// `budget`: the model's room, none known.
    pub budget: i32,
}

/// Hears words as they are said.
pub type Hears = Box<dyn FnMut(&str)>;
/// Hears each seat's usage, after each cue.
pub type Uses = Box<dyn FnMut(&[Usage])>;

/// `AgentPlayer`: a session at a seat: its own backend, history and conversation, append-only. A conversation grown long
/// starts a new page, said, and the record keeps every turn.
pub struct AgentPlayer {
    backend: Box<dyn ModelBackend>,
    ask: Asking,
    now: Rc<dyn Fn() -> i64>,
    /// `session`.
    pub session: AiSession,
    /// `keep(session)`: after each cue, however it ended.
    pub keep: Box<dyn FnMut(&AiSession)>,
    /// `trace`: every event of the loop, for the traces.
    pub trace: Box<dyn FnMut(&AgentEvent)>,
    /// `onText`: the words being said now.
    pub on_text: Option<Hears>,
    /// Asked after each event: whether the cue ends there, and why.
    pub cut: Box<dyn FnMut() -> Option<Cut>>,
    /// `delay`: the wait before a model that stumbled is asked again, in milliseconds. It is the caller's, who knows what cuts
    /// a cue short; none waits at all, and a provider that asked for room would be asked again at once.
    pub waits: Rc<dyn Fn(i64)>,
    page: usize,
    spent: Usage,
}

impl AgentPlayer {
    /// `AgentPlayer(backend, system, specs, model, effort, steps, budget, now, session)`.
    #[must_use]
    pub fn new(backend: Box<dyn ModelBackend>, ask: Asking, now: Rc<dyn Fn() -> i64>, session: AiSession) -> Self {
        Self {
            backend,
            ask,
            now,
            session,
            keep: Box::new(|_| {}),
            trace: Box::new(|_| {}),
            on_text: None,
            cut: Box::new(|| None),
            waits: Rc::new(|_| {}),
            page: 0,
            spent: Usage::default(),
        }
    }

    fn page_at(&self) -> i32 {
        if self.ask.budget > 0 {
            ai::double_to_int(f64::from(self.ask.budget) * PAGE_SHARE).min(PAGE_TOKENS)
        } else {
            PAGE_TOKENS
        }
    }

    /// `sent()`: the turns the next request carries.
    #[must_use]
    pub fn sent(&self) -> &[ChatTurn] {
        &self.session.turns[self.page..]
    }

    fn told(&mut self, text: &str) {
        let at = (self.now)();
        let fresh = self.page > 0 || !self.session.turns.is_empty();
        let by = cue::BY.to_string();
        self.session.turns.push(ChatTurn { by: by.clone(), ..ChatTurn::user(text, None, at, Vec::new()) });
        self.session.updated_at = (self.now)();
        if fresh && compaction::estimate(&self.ask.system, self.sent(), &self.ask.specs) > self.page_at() {
            self.page = self.session.turns.len() - 1;
            let paged = ChatTurn::user(&format!("{NEW_PAGE}\n\n{text}"), None, (self.now)(), Vec::new());
            self.session.turns[self.page] = ChatTurn { by, ..paged };
            // A program that keeps the conversation itself begins another with it.
            self.session.resume = None;
        }
    }

    /// The conversation closed as a provider needs it: a call left open is answered, and what was spent is added.
    fn close(&mut self, cut: Option<&Cut>) {
        let open: Vec<ToolUse> = match self.session.turns.last().filter(|t| t.role == Role::Assistant) {
            Some(last) => last.tool_uses().into_iter().cloned().collect(),
            None => Vec::new(),
        };
        if !open.is_empty() {
            let stopped = |call: &ToolUse| {
                if cut == Some(&Cut::TimedOut) {
                    let why = "Not run: this cue's time ran out first. Moves made before it stand.";
                    ToolResult { is_error: true, ..ToolResult::new(&call.id, &call.name, why) }
                } else {
                    agent_loop::unanswered(call, None, false, true)
                }
            };
            let parts = open.iter().map(|c| Part::ToolResult(stopped(c))).collect();
            self.session.turns.push(ChatTurn::new(Role::User, parts, (self.now)()));
        }
        self.session.usage = self.session.usage.plus(&self.spent);
        self.session.updated_at = (self.now)();
        (self.keep)(&self.session);
    }
}

impl MatchPlayer for AgentPlayer {
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        self.told(text);
        self.spent = Usage::default();
        let mut request = TurnRequest::new(&self.ask.system, self.sent().to_vec(), self.ask.specs.clone());
        request.model.clone_from(&self.ask.model);
        request.effort.clone_from(&self.ask.effort);
        if self.backend.runs_own_loop() {
            // It goes round by itself, no oftener than this loop would, and keeps the conversation: it is told the new words alone.
            request.max_turns = i32::try_from(self.ask.steps).ok();
            request.resume.clone_from(&self.session.resume);
        }
        let (now, waits) = (self.now.clone(), self.waits.clone());
        let mut run = AgentLoop {
            max_steps: self.ask.steps,
            now: Box::new(move || now()),
            sleep: Box::new(move |ms| waits(ms)),
            budget: self.ask.budget,
            ..AgentLoop::default()
        };
        let mut saying = String::new();
        let mut failed: Option<String> = None;
        let mut done = false;
        let mut cut: Option<Cut> = None;
        let Self { backend, session, trace, on_text, cut: cutting, spent, .. } = &mut *self;
        let ended = run.run(&mut **backend, tools, &request, &mut |event| {
            trace(&event);
            match event {
                AgentEvent::Appended(turn) => {
                    session.turns.push(turn);
                    saying.clear();
                }
                AgentEvent::Text(delta) => {
                    if let Some(say) = on_text.as_mut() {
                        saying.push_str(&delta);
                        say(&saying);
                    }
                }
                AgentEvent::Round { usage, .. } => *spent = spent.plus(&usage),
                AgentEvent::Session(id) => session.resume = Some(id),
                AgentEvent::Failed { message, .. } => failed = Some(message),
                AgentEvent::Done { .. } => done = true,
                _ => {}
            }
            cut = cutting();
            if cut.is_some() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        if ended.is_break() && cut.is_none() {
            cut = Some((self.cut)().unwrap_or(Cut::Stopped));
        }
        self.close(cut.as_ref());
        if let Some(cut) = cut {
            return Err(cut);
        }
        if !done && failed.is_none() {
            failed = Some("the model stopped without an answer".to_string());
        }
        let usage = self.spent.clone();
        Ok(CueResult { tokens: tokens(&usage), failed, usage })
    }

    fn spent_in_cue(&self) -> Usage {
        self.spent.clone()
    }
}

/// What a cue counts against the match's budget: everything read and said.
fn tokens(usage: &Usage) -> i64 {
    usage.read().wrapping_add(usage.output)
}

/// `MatchEnd`: the match's record, and its end in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchEnd {
    /// `result`.
    pub result: Option<DuelResult>,
    /// `words`.
    pub words: String,
    /// `stopped`: a model of it may be asked no more. The person's own Stop has no end at all.
    pub stopped: bool,
}

/// A seat's own tools at the table: `table.runner(seat)`.
struct Runner<'a> {
    table: &'a mut MatchTable,
    seat: i32,
}

impl ToolRunner for Runner<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, agent_loop::Thrown> {
        match self.table.tool(self.seat, &call.name, &call.input) {
            Ok((text, is_error)) => Ok(ToolResult { is_error, ..ToolResult::new(&call.id, &call.name, &text) }),
            Err(why) => Err(agent_loop::Thrown { message: Some(why.to_string()), kind: "Exception".to_string() }),
        }
    }
}

/// `status`: the match's state in a line, heard by whoever watches.
pub type Status = Rc<RefCell<dyn FnMut(&str)>>;

/// `AiMatch`.
pub struct AiMatch {
    /// `table`.
    pub table: MatchTable,
    players: Vec<Player>,
    engines: Vec<Engine>,
    /// `now()`.
    pub now: Box<dyn Fn() -> i64>,
    status: Status,
    /// `spent(tokens)`: the match's, after each cue.
    pub spent: Box<dyn FnMut(i64)>,
    /// `used(usage)`: each seat's, after each cue.
    pub used: Uses,
    kit: Option<GoldfishKit>,
    /// `cards`: a printing as its card, for each deck's print: a deck with an alternate artwork is the deck it is at any other table
    /// (B106).
    pub cards: Option<Arc<CardIndex>>,
    /// Kotlin's cancellation and its limit on a cue, for the seats the app plays: asked before every cue and after a cue
    /// through a door. The clock is the caller's, who began it at the last `status`; the same answer is what ends the
    /// search a door's player is thinking with. A told player asks for itself ([`AgentPlayer::cut`]).
    pub cut: Box<dyn FnMut() -> Option<Cut>>,
    /// `memo`.
    pub memo: MatchMemo,
    /// `usage`: each seat's.
    pub usage: Vec<Usage>,
    /// Why a model of it may be asked no more.
    let_go: Option<String>,
}

fn place(seat: i32) -> usize {
    usize::try_from(seat).unwrap_or(usize::MAX)
}

impl AiMatch {
    /// `AiMatch(table, players, engines, now, status, spent, used, kit)`.
    #[must_use]
    pub fn new(
        mut table: MatchTable,
        players: Vec<Player>,
        engines: Vec<Engine>,
        status: Status,
        kit: Option<GoldfishKit>,
    ) -> Self {
        let names = [0, 1].map(|i| seat_name(table.state(), i));
        let heard = status.clone();
        table.on_refused = Box::new(move |seat, line| {
            let name = names.get(place(seat)).map_or("", String::as_str);
            (heard.borrow_mut())(&format!("{name}: {}", ai::take(line, 160)));
        });
        table.engines = (0_i32..)
            .zip(&players)
            .filter_map(|(i, p)| if let Player::Door(p) = p { Some((i, p.engine())) } else { None })
            .collect();
        let usage = vec![Usage::default(); players.len()];
        table.kit.clone_from(&kit);
        Self {
            table,
            players,
            engines,
            now: Box::new(|| 0),
            status,
            spent: Box::new(|_| {}),
            used: Box::new(|_| {}),
            kit,
            cards: None,
            cut: Box::new(|| None),
            memo: MatchMemo::default(),
            usage,
            let_go: None,
        }
    }

    fn told(&self, words: &str) {
        (self.status.borrow_mut())(words);
    }

    /// `run()`: the match to its end; none when the person stopped it.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn run(&mut self) -> Result<Option<MatchEnd>, Thrown> {
        let mut nudge = [false; 2];
        loop {
            match match_referee::next(&self.table.game, &self.memo, &self.table.rules)? {
                Next::Over { winner, how } => return self.end((winner, how), None).map(Some),
                Next::Limit(why) => return self.limit(&why).map(Some),
                Next::Table(t) => {
                    if !self.table.table(t.seat, &t.actions, t.note.as_deref())? {
                        let made: Vec<String> = t.actions.iter().map(DuelAction::kotlin_name).collect();
                        return self.limit(&format!("the table could not go on ({})", made.join(", "))).map(Some);
                    }
                }
                Next::Cue { seat, kind } => {
                    if let Some(Cut::Stopped) = (self.cut)() {
                        return Ok(None);
                    }
                    let s = self.table.state();
                    if kind == CueKind::Resolve && s.chain.last().is_some_and(|l| l.negated) {
                        // A negated link does nothing: the table resolves it, without a cue.
                        let note = format!("Chain Link {} is negated: the table resolves it.", s.chain.len());
                        self.resolved(seat, &note)?;
                        continue;
                    }
                    if !self.cue(seat, kind, &mut nudge)? {
                        return self.let_go.take().map(|why| self.stops(&why)).transpose();
                    }
                }
            }
        }
    }

    /// One cue, and what the table does after it; false when the person stopped the match.
    fn cue(&mut self, seat: i32, kind: CueKind, nudge: &mut [bool; 2]) -> Result<bool, Thrown> {
        let i = place(seat);
        let before = self.table.game.clone();
        self.table.begin_cue(seat, Some(kind));
        let said =
            nudge[i].then_some("You stopped last time without a move and without ending your turn: play on, or `end`.");
        let cues = self.memo.cues.wrapping_add(1);
        let text = match_prompt::cue(&self.table, seat, kind, cues, self.memo.read[i], said)?;
        nudge[i] = false;
        self.told(&format!("{} is {}", seat_name(&before.state, seat), words(kind)));
        let heard = match (&mut self.players[i], &self.kit) {
            (Player::Door(p), Some(kit)) => {
                p.cue(&mut MatchDoor::new(&mut self.table, seat, kind, kit.clone()));
                // Its moves stand; what it answered past its time does not count as an answer.
                (self.cut)().map_or_else(|| Ok(CueResult::default()), |cut| Err((cut, CueResult::default())))
            }
            (Player::Door(_), None) => {
                let why = "a seat the app plays is cued through its door";
                Ok(CueResult { failed: Some(why.to_string()), ..CueResult::default() })
            }
            (Player::Told(p), _) => p.cue(&text, &mut Runner { table: &mut self.table, seat }).map_err(|cut| {
                let usage = p.spent_in_cue();
                (cut, CueResult { tokens: tokens(&usage), failed: None, usage })
            }),
        };
        self.table.end_cue();
        let r = match heard {
            Ok(r) => r,
            Err((Cut::Stopped, _)) => return Ok(false),
            Err((Cut::TimedOut, r)) => {
                let seconds = self.table.rules.cue_millis / 1000;
                CueResult { failed: Some(format!("no answer in {seconds} s")), ..r }
            }
            Err((Cut::Threw(why), r)) => CueResult { failed: Some(why), ..r },
        };
        self.usage[i] = self.usage[i].plus(&r.usage);
        if let Some(why) = r.failed.as_ref().filter(|why| held::ends(why)) {
            self.let_go = Some(why.clone());
            self.memo.tokens = self.memo.tokens.wrapping_add(r.tokens);
            (self.spent)(self.memo.tokens);
            (self.used)(&self.usage);
            return Ok(false);
        }
        if let Some(why) = &r.failed {
            let name = seat_name(self.table.state(), seat);
            self.table.say(&format!("{name}'s session failed this cue: {}", ai::take(why, 160)))?;
        }
        let moves = self.table.moves_since(before.cursor, seat);
        let answered = Cued { seat, kind, moves, failed: r.failed, tokens: r.tokens };
        let (memo, left) = match_referee::after(&before, &self.table.game, &answered, &self.memo, &self.table.rules);
        self.memo = memo;
        (self.spent)(self.memo.tokens);
        (self.used)(&self.usage);
        for t in left {
            if t.note.as_deref() == Some(RESOLVE_FOR) {
                let name = seat_name(self.table.state(), seat);
                self.resolved(seat, &format!("{name} did not resolve its link: the table resolves it."))?;
            } else {
                self.table.table(t.seat, &t.actions, t.note.as_deref())?;
            }
        }
        if kind == CueKind::Play && self.memo.stalls > 0 && self.table.state().active == seat {
            nudge[i] = true;
        }
        Ok(true)
    }

    /// A link the table resolved for its player: the link under it was passed on with it.
    fn resolved(&mut self, seat: i32, note: &str) -> Result<(), Thrown> {
        self.table.resolve_for(seat, Some(note))?;
        let links = self.table.state().chain.len();
        self.memo.passed_on = (links > 0).then_some(links);
        Ok(())
    }

    /// A model of it may be asked no more: nobody lost by that, so the match stops where it stands.
    fn stops(&mut self, why: &str) -> Result<MatchEnd, Thrown> {
        self.table.say(&format!("Stopped: {why} No result is kept."))?;
        let words = format!("The match stopped in turn {}: {why}", self.table.state().turn);
        Ok(MatchEnd { result: None, words, stopped: true })
    }

    fn limit(&mut self, why: &str) -> Result<MatchEnd, Thrown> {
        let ending = match_referee::limit(self.table.state());
        self.table.say(&match_referee::limit_words(self.table.state(), why))?;
        self.end(ending, Some(why))
    }

    fn end(&mut self, ending: (Option<i32>, &str), limit: Option<&str>) -> Result<MatchEnd, Thrown> {
        let g = &self.table.game;
        // A forfeit and a Deck run out are concessions the table made: what it said of them is kept.
        let noted = g.played().iter().rev().find_map(|e| match &e.action {
            DuelAction::Note(n) if e.by.as_ref().is_some_and(|b| b.by == Provenance::TABLE) => Some(n.text.clone()),
            _ => None,
        });
        let forfeit =
            noted.filter(|n| g.state.conceded.is_some() && (n.contains("forfeits") || n.contains("decked out")));
        let said = limit.map(|why| match_referee::limit_words(&g.state, why)).or(forfeit);
        let end = (Some(ending), said.as_deref());
        let mut result = match &self.cards {
            Some(cards) => {
                let find = |id: CardId| cards.by_id(id);
                duel_results::ai_vs_ai(g, (self.now)(), &g.header.id, &self.engines, end, Some(&find))
            }
            None => duel_results::ai_vs_ai(g, (self.now)(), &g.header.id, &self.engines, end, None),
        };
        // Counted where a seat typed its moves: the engine makes an app's own player's, by the rules.
        if let Some(r) = &mut result {
            let counts = hand_count::of(g, &*self.table.catalog)?;
            for ((seat, count), p) in r.seats.iter_mut().zip(counts).zip(&self.players) {
                seat.by_hand = Some(count).filter(|c| matches!(p, Player::Told(_)) && !c.nothing());
            }
        }
        self.told("Over");
        let words =
            result.as_ref().map_or_else(|| "The match ended.".to_string(), |r| end_words(r, g) + &by_hand_words(r, g));
        if limit.is_none() {
            self.table.say(&words)?;
        }
        Ok(MatchEnd { result, words, stopped: false })
    }
}

/// What the seats typed past the rules' own, said after the end.
fn by_hand_words(r: &DuelResult, g: &DuelGame) -> String {
    let none = HandCount::default();
    let names = [0, 1].map(|i| seat_name(&g.state, i));
    let counts = r.seats.iter().map(|s| s.by_hand.as_ref().unwrap_or(&none));
    HandCount::beside(&names.iter().map(String::as_str).zip(counts).collect::<Vec<_>>())
}

/// A match's end in words, its reason after.
fn end_words(r: &DuelResult, g: &DuelGame) -> String {
    let name = |seat: i32| seat_name(&g.state, seat);
    if r.how == LIMIT {
        let why = r.said.as_deref().and_then(|s| s.split_once(": ")).map(|(_, why)| why);
        let lead = match r.winner {
            Some(w) => format!("{} won on life points at the limit in turn {}", name(w), r.turns),
            None => format!("A draw by limit in turn {}", r.turns),
        };
        return match why.filter(|w| !kotlin::is_blank(w)) {
            Some(why) => format!("{lead}: {why}"),
            None => format!("{lead}."),
        };
    }
    let who = r.winner.map_or_else(|| "A draw".to_string(), |w| format!("{} won", name(w)));
    let how = match r.how.as_str() {
        CONCEDE => "by concession",
        LP => "on life points",
        _ => "",
    };
    let said = r.said.as_ref().map(|s| format!(" {s}")).unwrap_or_default();
    format!("{who} {how} in turn {}.", r.turns).replace("  ", " ") + &said
}

/// `words(kind)`: what a seat is doing, for the status.
#[must_use]
pub fn words(kind: CueKind) -> &'static str {
    match kind {
        CueKind::Choose => "choosing first or second",
        CueKind::Play => "playing its turn",
        CueKind::Respond => "deciding whether to respond",
        CueKind::Chain => "deciding whether to chain",
        CueKind::Resolve => "resolving its link",
        CueKind::Answer => "answering an ask",
    }
}

/// `TOOLS`: what a session at the table is offered.
#[must_use]
pub fn tools() -> Vec<&'static str> {
    let own = ["duel_state", "duel_moves", "duel_act", "card_info"];
    own.into_iter().chain(learn_tools::READING.iter().copied().filter(|t| *t != "playbook_gaps")).collect()
}

/// `TOKENS_PER_CUE`: a cue's rough cost.
pub const TOKENS_PER_CUE: i64 = 18_000;
/// `CUES_PER_TURN`.
pub const CUES_PER_TURN: i32 = 4;
/// `BUDGETS`: the token budgets offered.
pub const BUDGETS: [i64; 4] = [250_000, 500_000, 1_000_000, 2_000_000];

/// `Cost`: what a match may spend, said before it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    /// `cues`.
    pub cues: i32,
    /// `estimate`.
    pub estimate: i64,
    /// `tokens`: the estimate within the budget.
    pub tokens: i64,
}

impl Cost {
    /// `capped`: the budget ends the match first.
    #[must_use]
    pub fn capped(&self) -> bool {
        self.estimate > self.tokens
    }
}

/// `cost(rules)`.
#[must_use]
pub fn cost(rules: &MatchRules) -> Cost {
    let cues = rules.turn_cap.wrapping_mul(CUES_PER_TURN).wrapping_add(2).min(rules.max_cues);
    let estimate = i64::from(cues).wrapping_mul(TOKENS_PER_CUE);
    Cost { cues, estimate, tokens: estimate.min(rules.token_cap) }
}

/// `dollars(cost, prices)`: the estimate, shared between the seats at their own models' prices.
#[must_use]
pub fn dollars(cost: &Cost, seats: &[Option<&Price>]) -> Option<f64> {
    let each = cost.tokens / i64::try_from(seats.len().max(1)).expect("two seats");
    prices::total(&seats.iter().map(|p| (*p, prices::assumed(each))).collect::<Vec<_>>())
}

/// `dollars(usage, prices)`: what each seat has spent, at its own model's price.
#[must_use]
pub fn dollars_spent(usage: &[Usage], seats: &[Option<&Price>]) -> Option<f64> {
    let used = |i: usize| usage.get(i).cloned().unwrap_or_default();
    prices::total(&seats.iter().enumerate().map(|(i, p)| (*p, used(i))).collect::<Vec<_>>())
}

/// `budgetFor(turnCap)`: the least budget offered that covers a match of these turns.
#[must_use]
pub fn budget_for(turn_cap: i32) -> i64 {
    let estimate = cost(&MatchRules { turn_cap, token_cap: i64::MAX, ..MatchRules::default() }).estimate;
    BUDGETS.into_iter().find(|b| *b >= estimate).unwrap_or(BUDGETS[BUDGETS.len() - 1])
}

/// `stopsAt(tokenCap)`: the turn a budget is likely to end a match in.
#[must_use]
pub fn stops_at(token_cap: i64) -> i32 {
    let turns = (token_cap / TOKENS_PER_CUE - 2) / i64::from(CUES_PER_TURN) + 1;
    i32::try_from(turns.max(1)).unwrap_or(i32::MAX)
}
