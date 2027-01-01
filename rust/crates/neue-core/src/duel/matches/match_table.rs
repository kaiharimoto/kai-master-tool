//! `core/duel/match/MatchTable.kt`: the table two sessions sit at. Each seat has four tools and its own deck's playbook,
//! told and refused by what its own seat sees; a move is planned, cleared of its own hidden names, held to what a player
//! may reach and to the law, then made at a table that asks the other seat.
//!
//! Parity lane: `match-table`.

use crate::ai::web::one_line;
use std::rc::Rc;

use crate::ai::learn_tools;
use crate::ai::playbook::playbook::Playbook;
use crate::ai::tool_spec;
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction};
use crate::duel::ai::brief::{self, Told};
use crate::duel::ai::combos::{self, Playing};
use crate::duel::ai::duel_moves::{self, Asked};
use crate::duel::ai::{duel_guide, duel_position};
use crate::duel::battle::DuelBattle;
use crate::duel::effects::fx_engine::{self, Chooser, Decision, Done, FxMove, FxPlay};
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_state::{FxTable, Pending};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::{DuelGame, DuelHeader, SeatSetup};
use crate::duel::net::duel_host::{self, How};
use crate::duel::net::duel_wire;
use crate::duel::provenance::Provenance;
use crate::duel::record::duel_results;
use crate::duel::search::deciders;
use crate::duel::search::playbook_order::LineHint;
use crate::duel::search::seat_door::{Choose, CueKind};
use crate::duel::state::{DuelState, PileKind, ResponseWindow};
use crate::duel::tally::DuelTally;
use crate::duel::text::lookup::{Lookup, Search, Want, lookup};
use crate::duel::text::words::{seat_label, seat_name};
use crate::duel::verbs::{self, DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::duel::word::Word;
use crate::json::Object;
use crate::kotlin;
use crate::kotlin::random::Random;

use super::match_law;
use super::match_referee::MatchRules;

/// `MatchSeat`: one side of a match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchSeat {
    /// `name`.
    pub name: String,
    /// `deckId`.
    pub deck_id: Option<String>,
    /// `deckName`.
    pub deck_name: String,
    /// `main`.
    pub main: Vec<i32>,
    /// `extra`.
    pub extra: Vec<i32>,
    /// `connection`.
    pub connection: String,
    /// `model`.
    pub model: String,
    /// `noBrain`: given nothing its deck had learned.
    pub no_brain: bool,
}

/// What a table reaches of the app, each as Kotlin's default.
pub struct Reaches {
    /// `cardText(name)`: a card's printed text.
    pub card_text: Texts,
    /// `now()`.
    pub now: Box<dyn Fn() -> i64>,
    /// `knowledge(seat, tool, input)`: what a seat's own deck learned.
    pub knowledge: Knowledge,
    /// `playbook(seat)`.
    pub playbook: Box<dyn Fn(i32) -> Option<Playbook>>,
    /// `seatWindows(seat)`: what each seat is asked about, where the seats differ.
    pub seat_windows: Option<Box<dyn Fn(i32) -> String>>,
    /// `lines(seat)`: a seat's own playbook lines, for a search that reads them.
    pub lines: Box<dyn Fn(i32) -> Vec<LineHint>>,
}

/// A card's printed text by its name.
pub type Texts = Box<dyn Fn(&str) -> Option<String>>;
/// Hears a seat's first refusal of a call.
pub type Refusals = Box<dyn FnMut(i32, &str)>;
/// What a seat's own deck learned, asked by a tool of its own.
pub type Knowledge = Box<dyn Fn(i32, &str, &Object) -> Option<String>>;

impl Default for Reaches {
    fn default() -> Self {
        Self {
            card_text: Box::new(|_| None),
            now: Box::new(|| 0),
            knowledge: Box::new(|_, _, _| None),
            playbook: Box::new(|_| None),
            seat_windows: None,
            lines: Box::new(|_| Vec::new()),
        }
    }
}

/// The cue under way: whose, and what it has spent.
#[derive(Debug, Clone, Default)]
struct Cue {
    seat: Option<i32>,
    kind: Option<CueKind>,
    moves: i32,
    talk: usize,
    rolls: usize,
}

/// `MatchTable`.
pub struct MatchTable {
    /// `game`.
    pub game: DuelGame,
    /// `catalog`.
    pub catalog: Rc<dyn DuelCatalog>,
    /// `rules`.
    pub rules: MatchRules,
    /// What it reaches of the app.
    pub reaches: Reaches,
    /// `onMove`: told of the game after each move.
    pub on_move: Box<dyn FnMut(&DuelGame)>,
    /// `onRefused`: told of a call's first refusal.
    pub on_refused: Refusals,
    /// `engines`: the engine each seat the app plays is, by seat.
    pub engines: Vec<(i32, String)>,
    cue: Cue,
    /// The written effects, by which the table knows what a move set off; none where nobody plays by them.
    pub(super) kit: Option<GoldfishKit>,
    /// The triggers whose player was asked already: the card, its effect, and when it was set off.
    asked: Vec<(i32, Word, i32)>,
}

/// `WORDS`: a line that begins with one is words to its end, a semicolon and all.
const WORDS: &[&str] = &["say", "chat", "note", "lock", "ruling", "rule"];
/// `PASS`.
const PASS: &[&str] = &["pass", "no response", "no", "i pass", "pass priority"];
/// `WAIT`.
pub const WAIT: &str =
    "a response window is open for your opponent: wait for their answer. Stop here; you will be cued again.";
/// `OVER`: what `duel_moves` says once the duel is over, when every move would be refused (B104).
pub const OVER: &str = "The duel is over: there is nothing left to play.";
/// `PAIRING`: how a series' games are played, so that only those played alike are read together. 2: its seats named by place,
/// so that its versions are dealt the same games. 3: B1069 and the mends of the referee and the players that came with it.
pub const PAIRING: i32 = 3;

/// Whether what names `pairing` was played as games are now: the one rule by which a kept game counts and a kept pass holds good.
pub(crate) fn played_as_now(pairing: i32) -> bool {
    pairing == PAIRING
}

/// `seatName(i)`.
#[must_use]
pub fn place_name(i: usize) -> String {
    format!("Seat {}", i + 1)
}

/// `header(id, seed, seats, created)`: a match's duel, opened by the dice.
#[must_use]
pub fn header(id: &str, seed: i64, seats: &[MatchSeat], created: i64) -> DuelHeader {
    let seat = |s: &MatchSeat| SeatSetup {
        name: s.name.clone(),
        main: s.main.clone(),
        extra: s.extra.clone(),
        deck_id: s.deck_id.clone(),
        deck_name: s.deck_name.clone(),
    };
    DuelHeader {
        id: id.to_string(),
        seed,
        seats: seats.iter().map(seat).collect(),
        created,
        opening_roll: true,
        ..DuelHeader::default()
    }
}

/// `split(line)`: a line's moves, or its words whole.
#[must_use]
pub fn split(line: &str) -> Vec<&str> {
    let trimmed = kotlin::trim(line);
    let head = kotlin::lowercase(trimmed.split(' ').next().unwrap_or_default());
    if WORDS.contains(&head.as_str()) { vec![line] } else { line.split(';').collect() }
}

/// A problem without the step it names.
fn plain(problem: &str) -> &str {
    problem.split_once("): ").map_or(problem, |(_, why)| why)
}

/// A seat's choices inside an engine's move: its own by its door, the other seat's the first its effect allows.
struct Choosing<'a> {
    s: Rc<DuelState>,
    seat: i32,
    choose: &'a mut dyn Choose,
    theirs: i32,
}

impl Chooser for Choosing<'_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        if deciders::of(d, &self.s, self.seat) == self.seat {
            self.choose.choose(d, &seen_codes(d, &self.s, self.seat))
        } else {
            self.theirs += 1;
            deciders::first(d)
        }
    }
}

/// How many answers the table tries where a seat's own do not make its move.
const TRIES: i32 = 400;

/// A seat's move made with answers the table finds: the first of every choice, then others in an order that is the same for the
/// same table and tells nobody anything. None where no answer tried makes it.
fn answered_again(t: &FxTable, s: &Rc<DuelState>, seat: i32, wanted: &FxMove) -> Option<(Done, i32)> {
    struct Any {
        random: Option<Random>,
        s: Rc<DuelState>,
        seat: i32,
        theirs: i32,
    }
    impl Any {
        fn below(&mut self, n: usize) -> i32 {
            let n = i32::try_from(n).unwrap_or(i32::MAX);
            self.random.as_mut().filter(|_| n > 1).map_or(0, |r| r.next_int_until(n))
        }
    }
    impl Chooser for Any {
        fn choose(&mut self, d: &Decision) -> Vec<i32> {
            let own = deciders::of(d, &self.s, self.seat) == self.seat;
            self.theirs += i32::from(!own);
            if !own || self.random.is_none() {
                return deciders::first(d);
            }
            match d {
                Decision::Cards(c) => {
                    let count = i32::try_from(c.among.len()).unwrap_or(i32::MAX);
                    let (least, most) = (c.min.min(count), c.max.min(count));
                    let size = least + self.below(usize::try_from(most - least + 1).unwrap_or(1));
                    let mut left: Vec<i32> = (0..count).collect();
                    let mut out = Vec::new();
                    for _ in 0..size {
                        let at = self.below(left.len());
                        out.push(left.remove(usize::try_from(at).unwrap_or(0)));
                    }
                    out
                }
                Decision::Zone { among, .. } => vec![self.below(among.len())],
                Decision::Position { among, .. } => vec![self.below(among.len())],
                Decision::Option { among, .. } | Decision::Declare { among, .. } => vec![self.below(among.len())],
                Decision::YesNo { .. } => vec![self.below(2)],
                Decision::Order { .. } => deciders::first(d),
            }
        }
    }
    (0..TRIES).find_map(|k| {
        let random = (k > 0).then(|| Random::new(i64::from(k)));
        let mut any = Any { random, s: s.clone(), seat, theirs: 0 };
        match fx_engine::play(t, seat, wanted, &mut any) {
            FxPlay::Done(made) => Some((made, any.theirs)),
            _ => None,
        }
    })
}

/// The codes of the cards a choice offers that the seat sees, or knows as its own Deck's; none for the rest.
fn seen_codes(d: &Decision, s: &DuelState, seat: i32) -> Vec<Option<i32>> {
    let Decision::Cards(d) = d else { return Vec::new() };
    let code = |u: &i32| {
        let c = s.card(*u)?;
        let known = c.token || DuelSight::sees(s, *u, Some(seat)) || (d.hidden && c.owner == seat);
        known.then_some(c.code)
    };
    d.among.iter().map(code).collect()
}

/// What an op's step left: go on to the next, or the call ends there.
enum Step {
    On,
    Stop,
}

/// A call of `duel_act` under way.
#[derive(Default)]
struct Call {
    out: Vec<String>,
    refused: bool,
    /// The card just activated, which its targets and words may still join.
    activated: Option<i32>,
}

impl Call {
    fn refuse(&mut self, op: &str, why: &str) -> Step {
        self.out.push(format!("\u{2717} {op}: {why}"));
        self.refused = true;
        Step::Stop
    }
}

impl MatchTable {
    /// `MatchTable(game, catalog, rules, …)`.
    #[must_use]
    pub fn new(game: DuelGame, catalog: Rc<dyn DuelCatalog>, rules: MatchRules, reaches: Reaches) -> Self {
        Self {
            game,
            catalog,
            rules,
            reaches,
            on_move: Box::new(|_| {}),
            on_refused: Box::new(|_, _| {}),
            engines: Vec::new(),
            cue: Cue::default(),
            kit: None,
            asked: Vec::new(),
        }
    }

    /// `state`.
    #[must_use]
    pub fn state(&self) -> &Rc<DuelState> {
        &self.game.state
    }

    /// `by(seat)`: a seat's own moves, made with its own eyes.
    #[must_use]
    pub fn by(&self, seat: i32) -> Provenance {
        Provenance {
            by: Provenance::AI.to_string(),
            ai_seat: Some(seat),
            ai_knows: Some(brief::SELF.to_string()),
            engine: self.engines.iter().find(|(i, _)| *i == seat).map(|(_, e)| e.clone()),
            ..Provenance::default()
        }
    }

    fn now(&self) -> i64 {
        (self.reaches.now)()
    }

    fn put(&mut self, game: DuelGame) {
        self.game = game;
        (self.on_move)(&self.game);
    }

    /// The cue's moves counted from none: those made until now.
    pub(super) fn counts_anew(&mut self) -> i32 {
        std::mem::take(&mut self.cue.moves)
    }

    /// Those made before counted in again.
    pub(super) fn counts_on_from(&mut self, moves: i32) {
        self.cue.moves = self.cue.moves.saturating_add(moves);
    }

    /// What each seat is asked about by a move of this cue: nothing while it resolves its own link.
    fn windows(&self, seat: i32) -> [String; 2] {
        let resolving = match_law::resolving(self.state(), seat, self.cue.kind);
        [0, 1].map(|of| match &self.reaches.seat_windows {
            _ if resolving => duel_wire::OFF.to_string(),
            Some(windows) => windows(of),
            None => self.rules.windows.clone(),
        })
    }

    /// `engine(seat, move, kit, choose)`: a move the engine makes for the seat; none when made, else why not.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub(crate) fn engine(
        &mut self,
        seat: i32,
        wanted: &FxMove,
        kit: &GoldfishKit,
        choose: &mut dyn Choose,
    ) -> Result<Option<String>, Thrown> {
        if self.cue.seat != Some(seat) {
            return Ok(Some("It is not your cue: wait to be cued.".to_string()));
        }
        let s = self.state().clone();
        if duel_results::ending(&s).is_some() {
            return Ok(Some("The duel is over.".to_string()));
        }
        if s.window.as_ref().is_some_and(|w| w.opener == seat) {
            return Ok(Some(WAIT.to_string()));
        }
        if self.cue.moves >= self.rules.cue_moves {
            return Ok(Some(format!("This cue's {} moves are spent.", self.rules.cue_moves)));
        }
        let g = &self.game;
        let table = FxTable {
            state: s.clone(),
            fx: Rc::new(fx_fold::fold(&g.header, g.played(), &kit.book, &kit.facts, &s)),
            book: kit.book.clone(),
            facts: kit.facts.clone(),
            seed: g.header.seed,
        }
        .current();
        let mut chooser = Choosing { s: s.clone(), seat, choose, theirs: 0 };
        let first = fx_engine::play(&table, seat, wanted, &mut chooser);
        let (made, theirs) = match first {
            FxPlay::Done(made) => (made, chooser.theirs),
            FxPlay::Refused(why) => {
                // Its own link is resolved all the same: an effect is not lost by cards that do not make what it Summons.
                let resolves = match_law::resolving(&s, seat, self.cue.kind);
                let again = resolves.then(|| answered_again(&table, &s, seat, wanted)).flatten();
                let Some((made, theirs)) = again else { return Ok(Some(why)) };
                self.say(&format!("{}'s cards did not make it: the table chose others that do.", seat_name(&s, seat)))?;
                (made, theirs)
            }
            FxPlay::Cancelled => return Ok(Some("It was not made.".to_string())),
        };
        let windows = self.windows(seat);
        let by = self.by(seat);
        let tags: Vec<_> = made.tags.into_iter().map(Some).collect();
        let how = How {
            windows: [Some(&windows[0]), Some(&windows[1])],
            at: self.now(),
            by: Some(&by),
            fx: &tags,
            engine: true,
            ..How::default()
        };
        let r = duel_host::act(&self.game, seat, &made.actions, &how)?;
        if r.problem.is_some() {
            return Ok(r.problem);
        }
        self.put(r.game);
        if made.actions.iter().any(|a| !a.social()) {
            self.cue.moves += 1;
        }
        self.turn_up()?;
        if theirs > 0 {
            let who = seat_name(self.state(), 1_i32.wrapping_sub(seat));
            self.say(&format!("{who}'s choice inside that effect was the table's: the first the effect allows."))?;
        }
        Ok(None)
    }

    /// `table(seat, actions, note)`: the table's own move, said first; false where it could not be made. A pass made for a player who
    /// said nothing is one, and may be all an attack waited for.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn table(&mut self, seat: Option<i32>, actions: &[DuelAction], note: Option<&str>) -> Result<bool, Thrown> {
        if let Some(note) = note {
            self.say(note)?;
        }
        if actions.is_empty() {
            return Ok(true);
        }
        let by = Provenance { by: Provenance::TABLE.to_string(), ..Provenance::default() };
        let r = self.game.act(actions, seat, self.now(), false, Some(&by), &[])?;
        let made = r.problem.is_none();
        if made {
            self.put(r.game);
            self.turn_up()?;
        }
        Ok(made)
    }

    /// `say(text)`: the referee's line in the log, which names no player as its author.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn say(&mut self, text: &str) -> Result<(), Thrown> {
        let note = DuelAction::Note(action::Note { text: text.to_string(), seat: None });
        self.table(None, &[note], None).map(|_| ())
    }

    /// `resolveFor(seat, note)`: the newest link resolved for the seat whose it is.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn resolve_for(&mut self, seat: i32, note: Option<&str>) -> Result<bool, Thrown> {
        let actions = verbs::resolve(self.state(), &*self.catalog, false);
        self.table(Some(seat), &actions, note)
    }

    /// The monster an attack finds face-down turned up, once the other seat has had its say: the rules do it and neither
    /// player, so the table does (B1035). An app's own player and a model that types its moves are given the same.
    fn turn_up(&mut self) -> Result<(), Thrown> {
        let Some(uid) = DuelBattle::unturned(&self.game) else { return Ok(()) };
        let up = DuelAction::Position(action::Position { uid, pos: CardPosition::FaceUpDef });
        let whose = self.state().card(uid).map(|c| c.controller);
        self.table(whose, &[up], None).map(|_| ())
    }

    /// A move made by hand may set off an effect of the other player's: a monster an attack destroys. Its player is asked whether they
    /// use it, each once, before the turn goes on; the turn's player moved on over it, and it was lost. Once a battle is done with.
    fn asks_whose_it_is(&mut self, seat: i32, actions: &[DuelAction]) {
        let s = self.state().clone();
        let moved = actions.iter().any(|a| matches!(a, DuelAction::Move(_) | DuelAction::Lp(_)));
        let quiet = s.active == seat && !s.solo && s.window.is_none() && s.chain.is_empty();
        if !moved || !quiet || self.rules.windows == duel_wire::OFF || duel_results::ending(&s).is_some() {
            return;
        }
        let Some(kit) = self.kit.as_ref().filter(|_| DuelBattle::owed(&self.game, &*self.catalog).is_none()) else {
            return;
        };
        let owner = 1_i32.wrapping_sub(seat);
        let fx = fx_fold::fold(&self.game.header, self.game.played(), &kit.book, &kit.facts, &s);
        let named = |p: &Pending| (p.uid, p.effect.clone(), p.event.batch);
        let new: Vec<_> =
            fx.pending.iter().filter(|p| p.seat == owner).map(named).filter(|p| !self.asked.contains(p)).collect();
        if new.is_empty() {
            return;
        }
        self.asked.extend(new);
        let entry = i32::try_from(self.game.cursor).unwrap_or(i32::MAX).wrapping_sub(1);
        let what = actions.iter().find(|a| !a.social()).map(DuelAction::kotlin_name).unwrap_or_default();
        let window = ResponseWindow { opener: seat, responder: owner, entry, what };
        let asking = Rc::new(DuelState { window: Some(window), ..DuelState::clone(&s) });
        asking.made_from(&s);
        self.game.state = asking;
    }

    /// `adopt(g)`: a game changed elsewhere.
    pub fn adopt(&mut self, game: DuelGame) {
        self.game = game;
    }

    /// `beginCue(seat, kind)`.
    pub fn begin_cue(&mut self, seat: i32, kind: Option<CueKind>) {
        self.cue = Cue { seat: Some(seat), kind, ..Cue::default() };
    }

    /// `endCue()`: nobody's cue, what it spent kept until the next begins.
    pub fn end_cue(&mut self) {
        self.cue.seat = None;
        self.cue.kind = None;
    }

    fn lawful(&self, s: &Rc<DuelState>, seat: i32, actions: &[DuelAction]) -> Result<Option<String>, Thrown> {
        let sends = |a: &DuelAction| matches!(a, DuelAction::Move(m) if m.to.is_pile(PileKind::Gy));
        let destroyed = if self.rules.strict && actions.iter().any(sends) {
            DuelBattle::destroyed(&self.game, &*self.catalog)
        } else {
            Vec::new()
        };
        if self.rules.strict { match_law::refusal(s, seat, self.cue.kind, actions, &destroyed) } else { Ok(None) }
    }

    /// `movesSince(from, seat)`: the moves a seat's session has made since entry `from`, words apart.
    #[must_use]
    pub fn moves_since(&self, from: usize, seat: i32) -> usize {
        self.game.entries[from.min(self.game.cursor)..self.game.cursor]
            .iter()
            .filter(|e| e.by.as_ref().is_some_and(|b| b.by_ai() && b.ai_seat == Some(seat)))
            .filter(|e| !DuelGame::is_talk(&e.action))
            .count()
    }

    /// `tool(seat, name, input)`: a tool of the seat's, its words and whether they are a refusal.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn tool(&mut self, seat: i32, name: &str, input: &Object) -> Result<(String, bool), Thrown> {
        let name = name.strip_prefix("mcp__neue__").unwrap_or(name);
        Ok(match name {
            "duel_state" => (self.brief(seat)?, false),
            "duel_moves" => self.moves(seat, input)?,
            "duel_act" => self.act(seat, input)?,
            "card_info" => (self.cards(seat, &tool_spec::strings(input, "cards"))?, false),
            _ if learn_tools::READING.contains(&name) => match (self.reaches.knowledge)(seat, name, input) {
                Some(said) => (said, false),
                None => ("Nothing is kept on your deck for that.".to_string(), true),
            },
            _ => (
                "Only duel_state, duel_moves, duel_act, card_info and your deck's playbook and course are used at this table."
                    .to_string(),
                true,
            ),
        })
    }

    /// `forPosition(seat)`: what the seat's own playbook says of the position; nothing where it has none.
    #[must_use]
    pub fn for_position(&self, seat: i32) -> String {
        match (self.reaches.playbook)(seat).filter(|p| !p.entries.is_empty()) {
            None => String::new(),
            Some(book) => {
                let at = duel_position::of(self.state(), seat, Some(seat), &*self.catalog, None);
                duel_guide::playbook(&book, &at, duel_guide::PLAYBOOK_BUDGET, None)
            }
        }
    }

    /// `brief(seat)`: the table as the seat sees it.
    ///
    /// # Errors
    ///
    /// A seat or a card the table does not hold.
    pub fn brief(&self, seat: i32) -> Result<String, Thrown> {
        let g = &self.game;
        let s = &g.state;
        let deck =
            usize::try_from(seat).ok().and_then(|i| g.header.seats.get(i)).map(|h| one_line::joined(&h.deck_name));
        let deck = deck.filter(|n| !kotlin::is_blank(n)).unwrap_or_else(|| "your deck".into());
        let head = format!(
            "Ai vs Ai \u{2014} you play {} with \u{201c}{deck}\u{201d}. Turn {} of at most {}.",
            seat_label(s, seat),
            s.turn,
            self.rules.turn_cap
        );
        let tally = DuelTally::of(g, &*self.catalog, Some(seat))?;
        let history = brief::turn_lines(g, Some(seat), &*self.catalog, brief::TURN_LINES)?;
        let told = Told { seat: Some(seat), tally: Some(&tally), rulings: None, history: &history };
        let body = brief::describe(s, Some(seat), &*self.catalog, g.header.seed, &told)?;
        let own = self.cue.seat == Some(seat) && match_law::resolving(s, seat, self.cue.kind);
        if !own {
            return Ok(format!("{head}\n{body}"));
        }
        // The seat resolving its own link has priority itself: the other passed.
        let priority = format!(
            "Priority: yours \u{2014} {} passed on Chain Link {}: chain to it, or resolve it",
            seat_name(s, 1_i32.wrapping_sub(seat)),
            s.chain.len()
        );
        let lines = kotlin::lines(&body);
        let said: Vec<&str> =
            lines.into_iter().map(|l| if l.starts_with("Priority:") { priority.as_str() } else { l }).collect();
        Ok(format!("{head}\n{}", said.join("\n")))
    }

    fn moves(&self, seat: i32, input: &Object) -> Result<(String, bool), Thrown> {
        let g = &self.game;
        let s = &g.state;
        if duel_results::ending(s).is_some() {
            return Ok((OVER.to_string(), false));
        }
        let asked = tool_spec::string(input, "card").map(kotlin::trim).filter(|q| !q.is_empty());
        let only = match asked {
            None => None,
            Some(q) => {
                let how = Search { want: Want::Target, secret: g.header.seed, ..Search::default() };
                match lookup(q, s, seat, &*self.catalog, &how)? {
                    Lookup::One(uid) => Some(uid),
                    Lookup::Many(names) => {
                        let names = names.join(" or ");
                        return Ok((format!("\u{201c}{q}\u{201d} could be {names}: give its coordinate."), true));
                    }
                    Lookup::None(missing) => return Ok((missing.why, true)),
                }
            }
        };
        let law = |actions: &[DuelAction]| Ok(self.lawful(s, seat, actions)?.is_none());
        let ask = Asked { only, shortcuts: None, allow: Some(&law) };
        let menu = duel_moves::menu(s, seat, &*self.catalog, g.header.seed, ask)?;
        if menu.is_empty() {
            let none = if only.is_some() { "No move for that card now." } else { "No moves now." };
            return Ok((none.to_string(), false));
        }
        let cap = tool_spec::int(input, "limit")
            .map_or(duel_moves::CAP, |n| usize::try_from(n.clamp(10, 600)).expect("at least 10"));
        let head = format!(
            "Your moves as {} \u{2014} each `op` exactly as duel_act takes it; add a zone to put a card elsewhere (s h2 m4):",
            seat_label(s, seat)
        );
        Ok((format!("{head}\n{}", duel_moves::words(&menu, cap)), false))
    }

    fn cards(&self, seat: i32, asked: &[String]) -> Result<String, Thrown> {
        if asked.is_empty() {
            return Ok("Name the cards to read.".to_string());
        }
        let s = self.state();
        let how = Search { everywhere: true, secret: self.game.header.seed, ..Search::default() };
        let mut said = Vec::new();
        for q in asked.iter().take(8) {
            let name = if let Lookup::One(uid) = lookup(q, s, seat, &*self.catalog, &how)? {
                name_of(&*self.catalog, s.card_value(uid)?)
            } else {
                let q = kotlin::trim(q);
                let q = q.strip_prefix("[[").unwrap_or(q);
                q.strip_suffix("]]").unwrap_or(q).to_string()
            };
            said.push(match (self.reaches.card_text)(&name) {
                Some(text) => format!("{name}\n{text}"),
                None => format!("No card named \u{201c}{q}\u{201d}."),
            });
        }
        Ok(said.join("\n\n"))
    }

    fn act(&mut self, seat: i32, input: &Object) -> Result<(String, bool), Thrown> {
        if tool_spec::string(input, "at").is_some() {
            return Ok(("There is no going back at this table: play the moves now.".to_string(), true));
        }
        let asked = tool_spec::strings(input, "ops");
        let ops: Vec<&str> =
            asked.iter().flat_map(|l| split(l)).map(kotlin::trim).filter(|op| !op.is_empty()).collect();
        if ops.is_empty() {
            return Ok(("No ops to play.".to_string(), true));
        }
        if self.cue.seat != Some(seat) {
            return Ok(("It is not your cue: wait to be cued.".to_string(), true));
        }
        let mut call = Call::default();
        for op in ops {
            if matches!(self.op(seat, op, &mut call)?, Step::Stop) {
                break;
            }
        }
        if let Some(first) = call.out.iter().find(|l| l.starts_with('\u{2717}')) {
            (self.on_refused)(seat, first);
        }
        Ok((format!("{}\n\nThe table now:\n{}", call.out.join("\n"), self.brief(seat)?), call.refused))
    }

    /// One op of a call, on the table the one before left.
    fn op(&mut self, seat: i32, op: &str, call: &mut Call) -> Result<Step, Thrown> {
        let s = self.state().clone();
        if duel_results::ending(&s).is_some() {
            return Ok(call.refuse(op, "the duel is over."));
        }
        let lower = kotlin::lowercase(op);
        let passes = PASS.contains(&kotlin::trim(&lower).trim_end_matches(['.', '!']));
        let asked = s.window.as_ref().is_some_and(|w| w.responder == seat)
            || (s.window.is_none() && s.chain.last().is_some_and(|top| top.seat != seat));
        if passes && asked {
            let pass = DuelAction::Answer(action::Answer { seat, respond: false });
            let r = self.game.act(&[pass], Some(seat), self.now(), false, Some(&self.by(seat)), &[])?;
            if let Some(problem) = r.problem {
                return Ok(call.refuse(op, &problem));
            }
            self.put(r.game);
            self.turn_up()?;
            call.out
                .push(format!("\u{2713} {op} \u{2192} you passed. Stop here: you will be cued when it is your move."));
            return Ok(Step::Stop);
        }
        if passes && s.proposal.is_none() {
            return Ok(call.refuse(op, "there is nothing to pass on now. To end your turn, `end`."));
        }
        if s.window.as_ref().is_some_and(|w| w.opener == seat) {
            // Its own activation's targets and words may still join it.
            if let Some(card) = call.activated
                && let Some(joined) = self.attach(&s, seat, op, card)?
            {
                call.out.push(joined);
                return Ok(Step::On);
            }
            return Ok(call.refuse(op, WAIT));
        }
        if self.cue.moves >= self.rules.cue_moves {
            let spent =
                format!("this cue's {} moves are spent. Stop here; you will be cued again.", self.rules.cue_moves);
            return Ok(call.refuse(op, &spent));
        }
        let run = self.plan(&s, seat, op)?;
        if let Some(problem) = &run.problem {
            return Ok(call.refuse(op, plain(problem)));
        }
        let run = combos::redacted(&s, seat, &run, &*self.catalog)?;
        if let Some(why) = combos::reach(&s, seat, &run)? {
            let why = format!("{}: a player does not do that to a card they cannot see.", plain(&why));
            return Ok(call.refuse(op, &why));
        }
        for (text, actions) in &run.steps {
            if matches!(self.step(seat, text, actions, call)?, Step::Stop) {
                return Ok(Step::Stop);
            }
            // An activation that asks the other seat ends its op there, for its targets and words to join.
            if call.activated.is_some() && self.state().window.as_ref().is_some_and(|w| w.opener == seat) {
                break;
            }
        }
        Ok(Step::On)
    }

    fn plan(&self, s: &Rc<DuelState>, seat: i32, op: &str) -> Result<combos::ComboRun, Thrown> {
        let playing = Playing {
            catalog: &*self.catalog,
            secret: self.game.header.seed,
            shortcuts: None,
            guess: None,
            over: true,
        };
        combos::plan(s, seat, &[op.to_string()], playing)
    }

    /// One step of an op: refused, or made and said.
    fn step(&mut self, seat: i32, text: &str, actions: &[DuelAction], call: &mut Call) -> Result<Step, Thrown> {
        let s = self.state().clone();
        if let Some(why) = refusal(&s, seat, actions) {
            return Ok(call.refuse(text, why));
        }
        if let Some(why) = self.lawful(&s, seat, actions)? {
            return Ok(call.refuse(text, &format!("{why}.")));
        }
        let talk = actions.iter().filter(|a| match_law::talk(a)).count();
        let rolls = actions.iter().filter(|a| match_law::chance(a)).count();
        if self.rules.strict && talk > 0 && self.cue.talk >= match_law::TALK_PER_CUE {
            let most = match_law::TALK_PER_CUE;
            return Ok(call.refuse(text, &format!("you have said enough this cue ({most} lines).")));
        }
        if self.rules.strict && rolls > 0 && self.cue.rolls >= match_law::ROLLS_PER_CUE {
            let most = match_law::ROLLS_PER_CUE;
            let why = format!("an effect rolls once or twice, never until it suits ({most} a resolution).");
            return Ok(call.refuse(text, &why));
        }
        // Where every phase asks, a turn's end is its End Phase first.
        let ending =
            self.rules.windows == duel_wire::FULL && actions == [DuelAction::EndTurn] && s.phase != DuelPhase::End;
        let end_phase = [DuelAction::Phase(action::Phase { phase: DuelPhase::End })];
        let made = if ending { &end_phase[..] } else { actions };
        let windows = self.windows(seat);
        let before = self.game.cursor;
        let by = self.by(seat);
        let how =
            How { windows: [Some(&windows[0]), Some(&windows[1])], at: self.now(), by: Some(&by), ..How::default() };
        let r = duel_host::act(&self.game, seat, made, &how)?;
        if let Some(problem) = r.problem {
            return Ok(call.refuse(text, &problem));
        }
        self.put(r.game);
        self.turn_up()?;
        self.asks_whose_it_is(seat, made);
        let said = self.said_since(before, seat)?;
        let said = if kotlin::is_blank(&said) { "no change on the table" } else { &said };
        call.out.push(format!("\u{2713} {text} \u{2192} {said}"));
        if actions.iter().any(|a| !a.social()) {
            self.cue.moves += 1;
        }
        self.cue.talk += talk;
        self.cue.rolls += rolls;
        let them = seat_name(self.state(), 1_i32.wrapping_sub(seat));
        if ending {
            call.out.push(format!("The End Phase: {them} may answer. When you are cued again, `end` ends your turn."));
            return Ok(Step::Stop);
        }
        if made.contains(&DuelAction::EndTurn) {
            return Ok(Step::Stop);
        }
        if self.state().window.as_ref().is_some_and(|w| w.opener == seat) {
            let chained = |a: &DuelAction| if let DuelAction::ChainAdd(c) = a { Some(c.uid) } else { None };
            call.activated = actions.iter().rev().find_map(chained).flatten();
            if call.activated.is_some() {
                call.out.push(format!(
                    "A response window is open for {them}. In this same call you may still name its targets (`t om2 with <card>`) and say which effect (`say \u{2026}`); nothing else until they answer \u{2014} then stop."
                ));
                return Ok(Step::On);
            }
            call.out.push(format!(
                "A response window is open for {them}. Stop here: you will be cued again once they respond or pass."
            ));
            return Ok(Step::Stop);
        }
        Ok(if duel_results::ending(self.state()).is_some() { Step::Stop } else { Step::On })
    }

    fn said_since(&self, from: usize, seat: i32) -> Result<String, Thrown> {
        let lines = duel_host::lines(&self.game, from, Some(seat), &*self.catalog)?;
        Ok(lines.into_iter().map(|l| l.text).collect::<Vec<_>>().join("; "))
    }

    /// Targets and words that join the activation the other seat is being asked about; none where this op is neither.
    fn attach(&mut self, s: &Rc<DuelState>, seat: i32, op: &str, card: i32) -> Result<Option<String>, Thrown> {
        let run = self.plan(s, seat, op)?;
        if !run.ok() || run.steps.is_empty() {
            return Ok(None);
        }
        let run = combos::redacted(s, seat, &run, &*self.catalog)?;
        let actions: Vec<DuelAction> = run.steps.iter().flat_map(|(_, a)| a.iter().cloned()).collect();
        let joins = actions.iter().all(|a| match a {
            DuelAction::Target(t) => t.seat == seat && t.from == Some(card),
            DuelAction::Chat(_) | DuelAction::Note(_) => true,
            _ => false,
        });
        let talk = actions.iter().filter(|a| match_law::talk(a)).count();
        if !joins
            || combos::reach(s, seat, &run)?.is_some()
            || self.lawful(s, seat, &actions)?.is_some()
            || (talk > 0 && self.cue.talk >= match_law::TALK_PER_CUE)
        {
            return Ok(None);
        }
        let before = self.game.cursor;
        let by = self.by(seat);
        let how = How { force: true, at: self.now(), by: Some(&by), ..How::default() };
        let r = duel_host::act(&self.game, seat, &actions, &how)?;
        if let Some(problem) = r.problem {
            return Ok(Some(format!("\u{2717} {op}: {problem}")));
        }
        // The other seat is still the one being asked.
        let state = DuelState { window: s.window.clone(), ..(*r.game.state).clone() };
        self.put(DuelGame { state: Rc::new(state), ..r.game });
        self.cue.talk += talk;
        let said = self.said_since(before, seat)?;
        let said = if kotlin::is_blank(&said) { "joined to its activation" } else { &said };
        Ok(Some(format!("\u{2713} {op} \u{2192} {said}")))
    }
}

/// What a session may not do to the turn, the roll or the other player's own say.
fn refusal(s: &DuelState, seat: i32, actions: &[DuelAction]) -> Option<&'static str> {
    let mut active = s.active;
    for a in actions {
        match a {
            DuelAction::Phase(_) | DuelAction::EndTurn => {
                if active != seat {
                    return Some("It is not your turn: the turn player moves the phases.");
                }
                if *a == DuelAction::EndTurn {
                    active = 1_i32.wrapping_sub(active);
                }
            }
            DuelAction::OpeningRoll(_) => {
                return Some("The table throws the opening roll's dice for both seats.");
            }
            DuelAction::Concede(c) if c.seat != seat => return Some("Only a player concedes for themselves."),
            DuelAction::Answer(_) if s.window.as_ref().is_some_and(|w| w.responder != seat) => {
                return Some("That window waits on the other player.");
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::seen_codes;
    use crate::duel::effects::fx_engine::{Cards, Decision};
    use crate::duel::effects::fx_ref;
    use crate::duel::state::SEAT_UIDS;

    /// A choice's cards as the search is shown them: its own hand by name, the other's as cards there and no more, and
    /// its own Deck's only in a search of it. The `match-door` lane asks it
    /// of a send from the Deck and of a face-down target.
    #[test]
    fn a_choice_never_names_a_card_its_seat_cannot_see() {
        let (_, t) = fx_ref::full(7);
        let s = &t.state;
        let (mine, theirs) = (s.seats[0].hand[0], s.seats[1].hand[0]);
        let (own_deck, their_deck) = (s.seats[0].deck[0], s.seats[1].deck[0]);
        let code = |uid: i32| s.card(uid).map(|c| c.code);
        let mut choice = Cards::new("choose", vec![mine, theirs, own_deck, their_deck, 9 * SEAT_UIDS], 1, 1);
        assert_eq!(seen_codes(&Decision::Cards(choice.clone()), s, 0), [code(mine), None, None, None, None]);
        assert_eq!(seen_codes(&Decision::Cards(choice.clone()), s, 1), [None, code(theirs), None, None, None]);
        choice.hidden = true;
        assert_eq!(seen_codes(&Decision::Cards(choice.clone()), s, 0), [code(mine), None, code(own_deck), None, None]);
        assert_eq!(seen_codes(&Decision::Cards(choice), s, 1), [None, code(theirs), None, code(their_deck), None]);
    }
}
