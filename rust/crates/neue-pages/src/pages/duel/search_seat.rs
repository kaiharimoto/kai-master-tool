//! The app's own search in Ai's seat at a person's table (`SearchSeat.kt`, `TableDoor`): every change to the table asks
//! whether anything waits on that seat, its turn, a chain it has priority on or an ask, and the search makes its move.
//!
//! It thinks on a thread of its own, over a copy of the duel: a move it chooses is sent here, made on the table as the
//! table makes every other, and the table that came of it sent back. A table that moved meanwhile is sent back instead,
//! and the move made again on that. What it is handed to think with is [`Seen`]: what its seat has seen and nothing else.
//!
//! A choice one of its moves puts to the person is asked in the Shortcut window ([`Duels::ask_for`]), for as long as they
//! take, and the move is made again from its start with the answer. One they let go of is the first the effect allows.
//!
//! It sits at no networked table and in no replay, and stops as the page is left.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use neue_core::ai::playbook::playbook::Playbook;
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::ai::cue::AiCue;
use neue_core::duel::ai::{brief, combos};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::fx_engine::{self, CANCEL, Cards, Chooser, Decision, FxMove, FxPlay, FxSource};
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_state::{FxTable, Pending};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::opening::Opening;
use neue_core::duel::record::duel_results;
use neue_core::duel::search::deciders;
use neue_core::duel::search::playbook_order::LineHint;
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seat_door::{Choose, CueKind, DoorPlayer, FirstChoice, SeatDoor};
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::table_cue;
use neue_core::duel::search::worlds::Prior;
use neue_core::duel::state::DuelState;
use neue_core::duel::text::words::seat_name;
use neue_core::duel::text::{Eyes, spotlight};
use neue_core::duel::view::DuelSight;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use super::duels::{Acting, Duels};
use super::reviews::{field_of, prior_of, version_in_use};
use crate::ai::playbook_series;
use crate::effects;
use crate::shell::App;
use crate::work::{Asked, Came, Tell, Work};

/// `DuelPrefs.SEARCH`: the player that is the app's own search.
pub(super) const SEARCH: &str = "search";
/// How long after the duel is dealt the dice of its seat are thrown, and after the last lands it chooses, in milliseconds.
const THROW_MS: i64 = 1_200;
const CHOOSE_MS: i64 = 3_200;
/// How often a thread that waits looks whether it was asked to stop.
const LOOK: Duration = Duration::from_millis(20);
/// A move is made again on a table that moved under it, so many times.
const AGAIN: usize = 8;

const STOPPED: &str = "The search was stopped.";

/// What the thread tells the window.
enum Told {
    /// Something waits on the seat, and it is being thought about.
    Thinking,
    /// Moves to make, as a record of nothing else, on the table last sent.
    Moves { moves: String },
    /// A choice of the person's inside a move, on the table last sent.
    Asks { chooser: i32, question: Crossing },
}

/// A question on its way from the thread to the window: what makes it again there.
type Crossing = Box<dyn FnOnce() -> Decision + Send>;

/// What the window answers a move with.
enum Answer {
    /// Made, and the duel as it then stands.
    Made(String),
    /// Refused by the table, and why.
    Refused(String),
    /// The person's choice, none where they let it go; and the duel as it then stands.
    Chosen(String, Option<Vec<i32>>),
    /// The table had moved: the duel as it stands, for the move to be made again on.
    Moved(String),
    /// The seat is no longer the search's.
    Gone,
}

/// A cue being answered.
struct Cue {
    work: Work<Told>,
    answers: Sender<Answer>,
    /// The duel and the table it was cued on.
    at: (String, u64),
    /// The table it was last sent ([`Duels::turn`]). A log as long as that one's may be another's.
    sent: u64,
    /// Which search it is, stamped on its moves.
    engine: String,
    /// It was told the seat is no longer its own, so that it made nothing says nothing of the table.
    gone: bool,
}

/// What a seat was last cued on: the log's turn, the seat, and how it is played.
type Looked = (u64, i32, bool, String, String);

/// `SearchSeat`: the search at the table.
#[derive(Default)]
pub struct SearchSeat {
    cue: Option<Cue>,
    /// Where the log stood, and which table it was ([`Duels::turn`]), as a choice inside its move was put to the person,
    /// while they have it.
    asked: Option<(usize, u64)>,
    /// It is thinking on its seat.
    pub thinking: bool,
    /// Where a cue made no move: not cued again until the table moves.
    still: Option<(String, u64)>,
    looked: Option<Looked>,
    /// The opening roll as it last stood, and when its seat does its part of it.
    roll: Option<(Opening, i64)>,
}

impl SearchSeat {
    /// Whether a cue is being answered.
    pub fn busy(&self) -> bool {
        self.cue.is_some()
    }
}

/// Everything a cue is answered from, handed to its thread.
struct Input {
    record: String,
    seat: i32,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
    version: SearchVersion,
    strength: Strength,
    /// What its seat may see: its own eyes' view, or everything.
    knows: &'static str,
    /// The other seat's list, where it may see everything, or the one Ai named as theirs; else what the field plays.
    list: Option<Vec<i32>>,
    field: Vec<(i32, f64)>,
    /// Its deck's playbook, where the person lets it read the checked lines; none where it plays as it always did.
    book: Option<Playbook>,
    pace: Duration,
}

fn read(record: &str) -> Option<DuelGame> {
    DuelGame::of(&DuelCodec::decode(record)?).ok()
}

fn written(game: &DuelGame) -> String {
    DuelCodec::encode(&game.record("", None, None, 0)).unwrap_or_default()
}

/// The cue answered, on its thread.
fn answer(input: Input, asked: &Asked, tell: &Tell<Told>, answers: &Receiver<Answer>) {
    let game = read(&input.record).unwrap_or_else(|| panic!("the duel does not read"));
    let (kit, pool) = (effects::kit(input.root.as_ref(), &input.cards), input.cards);
    let Some(kind) = table_cue::of(&table(&game, &kit), input.seat) else { return };
    tell.say(Told::Thinking);
    let (list, field) = (input.list, input.field);
    let prior = move |_: &Seen| match list.clone() {
        Some(main) => Prior::Decklist { main, extra: Vec::new() },
        None => prior_of(field.clone()),
    };
    let stop = asked.clone();
    let cancelled = Rc::new(move || stop.stopped());
    let mut player = SearchPlayer::new(Rc::new(prior), input.strength, cancelled, input.version, Box::new(|_, _| {}));
    if input.book.is_some() {
        player = player.reading_lines();
    }
    let lines = input.book.as_ref().map(|book| playbook_series::read_by(book, &kit, &pool)).unwrap_or_default();
    let mut door = Door {
        game,
        seat: input.seat,
        kind,
        kit,
        lines,
        knows: input.knows,
        pace: input.pace,
        over: false,
        asked,
        tell,
        answers,
    };
    // The person sees that their turn is over, and what it drew, before it plays.
    if door.game.state.active == door.seat && door.game.state.phase == DuelPhase::Draw {
        door.wait();
    }
    player.cue(&mut door);
}

fn table(game: &DuelGame, kit: &GoldfishKit) -> FxTable {
    let fx = fx_fold::fold(&game.header, game.played(), &kit.book, &kit.facts, &game.state);
    let (book, facts) = (kit.book.clone(), kit.facts.clone());
    FxTable { state: game.state.clone(), fx: Rc::new(fx), book, facts, seed: game.header.seed }.current()
}

/// Why a move was not made.
enum Unmade {
    /// The table moved under it: [`Door::game`] is the table as it is.
    Moved,
    No(String),
}

/// `TableDoor`: the door over the person's own duel.
struct Door<'a> {
    /// The duel as it was last sent here.
    game: DuelGame,
    seat: i32,
    kind: CueKind,
    kit: GoldfishKit,
    /// Its own playbook's lines, handed to one that reads them.
    lines: Vec<LineHint>,
    knows: &'static str,
    pace: Duration,
    /// Nothing more is made: it was stopped, or the seat is another's.
    over: bool,
    asked: &'a Asked,
    tell: &'a Tell<Told>,
    answers: &'a Receiver<Answer>,
}

impl Door<'_> {
    /// Moves made on the person's table, as one group of the seat's.
    fn commit(&mut self, actions: &[DuelAction], tags: &[FxTag]) -> Result<(), Unmade> {
        if self.over || self.asked.stopped() {
            self.over = true;
            return Err(Unmade::No(STOPPED.into()));
        }
        let entry = |(i, action): (usize, &DuelAction)| DuelEntry {
            i: i32::try_from(i).unwrap_or(i32::MAX),
            at: 0,
            seat: Some(self.seat),
            group: 0,
            action: action.clone(),
            by: None,
            fx: tags.get(i).cloned(),
        };
        let entries: Vec<DuelEntry> = actions.iter().enumerate().map(entry).collect();
        let cursor = i32::try_from(entries.len()).unwrap_or(i32::MAX);
        let moves = DuelRecord { entries, cursor, ..self.game.record("", None, None, 0) };
        let Ok(moves) = DuelCodec::encode(&moves) else { return Err(Unmade::No("It does not write.".into())) };
        self.tell.say(Told::Moves { moves });
        self.hear().map(|_| ())
    }

    /// `shortcutPart.askFor(q, chooser)`: a choice of the person's inside a move of the search's, as they make it in the
    /// Shortcut window. One let go of there is the first the effect allows.
    fn ask(&mut self, question: Decision) -> Result<Vec<i32>, Unmade> {
        let first = deciders::first(&question);
        self.tell.say(Told::Asks { chooser: 1 - self.seat, question: crossing(question) });
        Ok(self.hear()?.unwrap_or(first))
    }

    /// The window's answer to what it was just told, waited for as long as it takes: what the person chose, if it was a choice.
    fn hear(&mut self) -> Result<Option<Vec<i32>>, Unmade> {
        loop {
            match self.answers.recv_timeout(LOOK) {
                Err(RecvTimeoutError::Timeout) if !self.asked.stopped() => {}
                Ok(Answer::Refused(why)) => return Err(Unmade::No(why)),
                Ok(Answer::Made(record)) => {
                    self.stands(&record);
                    return Ok(None);
                }
                Ok(Answer::Chosen(record, chosen)) => {
                    self.stands(&record);
                    return Ok(chosen);
                }
                Ok(Answer::Moved(record)) => {
                    self.stands(&record);
                    return Err(Unmade::Moved);
                }
                Ok(Answer::Gone) | Err(_) => {
                    self.over = true;
                    return Err(Unmade::No(STOPPED.into()));
                }
            }
        }
    }

    fn stands(&mut self, record: &str) {
        match read(record) {
            Some(game) => self.game = game,
            None => self.over = true,
        }
    }

    /// The table left as it is for as long as the person wants to see it.
    fn wait(&self) {
        let until = Instant::now() + self.pace;
        while !self.asked.stopped() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            std::thread::sleep(left.min(LOOK));
        }
    }

    /// An engine move made once on the table as it is, each choice of the person's asked.
    fn make(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Result<(), Unmade> {
        let mut given: Vec<Vec<i32>> = Vec::new();
        loop {
            let t = table(&self.game, &self.kit);
            choose.rewind();
            let mut ask = Asker { s: &self.game.state, seat: self.seat, choose, given: &given, k: 0, question: None };
            let played = fx_engine::play(&t, self.seat, m, &mut ask);
            if let Some(question) = ask.question {
                given.push(self.ask(question)?);
                continue;
            }
            return match played {
                FxPlay::Done(done) => self.commit(&done.actions, &done.tags),
                FxPlay::Refused(why) => Err(Unmade::No(why)),
                FxPlay::Cancelled => Err(Unmade::No("It was not made.".into())),
            };
        }
    }

    /// Typed moves made as Ai's lines are, held to what a player may do to a card they cannot see (`playOut`, guarded).
    fn play_out(&mut self, ops: &[String]) -> Result<(), Unmade> {
        let (s, seat) = (self.game.state.clone(), self.seat);
        let no = |why: neue_core::duel::Thrown| Unmade::No(why.what.to_string());
        let catalog = self.kit.catalog.clone();
        let with = combos::Playing {
            catalog: &catalog,
            secret: self.game.header.seed,
            shortcuts: None,
            guess: None,
            over: true,
        };
        let plan = combos::plan(&s, seat, ops, with).map_err(no)?;
        if let Some(why) = &plan.problem {
            return Err(Unmade::No(format!("Nothing was played. {why}")));
        }
        let plan = combos::redacted(&s, seat, &plan, &catalog).map_err(no)?;
        if let Some(why) = combos::reach(&s, seat, &plan).map_err(no)? {
            let words = "a player does not do that to a card they cannot see.";
            return Err(Unmade::No(format!("Nothing was played. {why}: {words}")));
        }
        for (i, (_, actions)) in plan.steps.iter().enumerate() {
            if i > 0 {
                self.wait();
            }
            match self.commit(actions, &[]) {
                // Once a step stands the rest are what they were, on the table as it is.
                Err(Unmade::Moved) if i > 0 => self.commit(actions, &[])?,
                made => made?,
            }
        }
        Ok(())
    }

    /// Made, and made again where the table moved under it; why not, when not.
    fn until_it_stands(&mut self, mut does: impl FnMut(&mut Self) -> Result<(), Unmade>) -> Option<String> {
        for _ in 0..AGAIN {
            match does(self) {
                Ok(()) => return None,
                Err(Unmade::No(why)) => return Some(why),
                Err(Unmade::Moved) => {}
            }
        }
        Some("The table does not stand still.".into())
    }
}

/// An effect as it crosses: its card, its id and its label.
type Apart = (i32, String, String);

/// A question taken apart, its words held as each thread's own ([`neue_core::duel::word`]), and put together again there.
fn crossing(question: Decision) -> Crossing {
    let apart = |of: Option<FxSource>| of.map(|e| (e.uid, e.effect.to_string(), e.label.to_string()));
    let whole =
        |of: Option<Apart>| of.map(|(uid, effect, label)| FxSource { uid, effect: effect.into(), label: label.into() });
    match question {
        Decision::Cards(cards) => {
            let effect = apart(cards.effect);
            let Cards { why, among, min, max, purpose, to, from, step, hidden, looked, by, refused, step_kind, .. } =
                cards;
            Box::new(move || {
                let effect = whole(effect);
                let (looked, refused) = (looked, refused);
                Decision::Cards(Cards {
                    why,
                    among,
                    min,
                    max,
                    purpose,
                    to,
                    from,
                    effect,
                    step,
                    hidden,
                    looked,
                    by,
                    refused,
                    step_kind,
                })
            })
        }
        Decision::Zone { among, card, positions, effect, closed } => {
            let effect = apart(effect);
            Box::new(move || Decision::Zone { among, card, positions, effect: whole(effect), closed })
        }
        Decision::Position { card, among, effect } => {
            let effect = apart(effect);
            Box::new(move || Decision::Position { card, among, effect: whole(effect) })
        }
        Decision::YesNo { why, effect, by } => {
            let effect = apart(effect);
            Box::new(move || Decision::YesNo { why, effect: whole(effect), by })
        }
        Decision::Option { among, effect, by } => {
            let effect = apart(effect);
            Box::new(move || Decision::Option { among, effect: whole(effect), by })
        }
        Decision::Declare { kind, among, effect, open } => {
            let effect = apart(effect);
            Box::new(move || Decision::Declare { kind, among, effect: whole(effect), open })
        }
        Decision::Order { triggers, labels, by } => {
            let triggers: Vec<_> = triggers
                .into_iter()
                .map(|Pending { uid, card, effect, seat, mandatory, event, last }| {
                    (effect.to_string(), move |effect: String| Pending {
                        uid,
                        card,
                        effect: effect.into(),
                        seat,
                        mandatory,
                        event,
                        last,
                    })
                })
                .collect();
            Box::new(move || {
                let triggers = triggers.into_iter().map(|(effect, with)| with(effect)).collect();
                Decision::Order { triggers, labels, by }
            })
        }
    }
}

impl SeatDoor for Door<'_> {
    fn seat(&self) -> i32 {
        self.seat
    }

    fn kind(&self) -> CueKind {
        self.kind
    }

    fn kit(&self) -> &GoldfishKit {
        &self.kit
    }

    fn waits_on_other(&self) -> bool {
        self.game.state.window.as_ref().is_some_and(|w| w.opener == self.seat)
    }

    fn seen(&mut self) -> Seen {
        Seen::with_lines(&self.game, self.seat, &self.kit, self.knows, &self.lines)
    }

    fn engine(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Option<String> {
        let why = self.until_it_stands(|door| door.make(m, choose));
        if why.is_none() {
            self.wait();
        }
        why
    }

    fn ops(&mut self, ops: &[&str]) -> (String, bool) {
        // The engine keeps the chain's priority at this table: a pass is the engine's.
        if ops == ["pass"] {
            let why = self.engine(&FxMove::Pass, &mut FirstChoice);
            let refused = why.is_some();
            return (why.unwrap_or_else(|| "passed".into()), refused);
        }
        let ops: Vec<String> = ops.iter().map(ToString::to_string).collect();
        let why = self.until_it_stands(|door| door.play_out(&ops));
        let refused = why.is_some();
        // Seen before the next: an attack stands on the table before what it comes to. Its turn over, the person's begins at
        // once.
        if !refused && self.game.state.active == self.seat {
            self.wait();
        }
        (why.unwrap_or_else(|| "played".into()), refused)
    }

    fn settle(&mut self) -> bool {
        let own = self.game.state.attacks.last().is_some_and(|a| a.seat == self.seat);
        // A battle already applied by hand is owed no more, and nobody is asked for it.
        let left =
            DuelBattle::unturned(&self.game).is_some() || DuelBattle::owed(&self.game, &self.kit.catalog).is_some();
        let held = DuelBattle::held_back(&self.game, &self.kit.catalog, &self.kit.book).filter(|_| own && left);
        if let Some((why, said)) = held {
            let note = DuelAction::Note(action::Note { text: why, seat: None });
            if !said {
                self.until_it_stands(|door| door.commit(std::slice::from_ref(&note), &[]));
            }
            return false;
        }
        // A Set monster it attacked is turned up by the rules, and by neither player: the window makes it the table's move.
        if let Some(uid) = DuelBattle::unturned(&self.game) {
            let up = DuelAction::Position(action::Position { uid, pos: CardPosition::FaceUpDef });
            if self.until_it_stands(|door| door.commit(std::slice::from_ref(&up), &[])).is_some() {
                return false;
            }
        }
        let owed = DuelBattle::owed(&self.game, &self.kit.catalog).filter(|o| o.attack.seat == self.seat);
        let line = owed.and_then(|o| {
            let eyes = Eyes { seat: self.seat, catalog: &self.kit.catalog, secret: self.game.header.seed };
            spotlight::battle_line(&self.game.state, &o, eyes)
        });
        let Some(line) = line else { return false };
        let steps: Vec<&str> = line.split(';').map(neue_core::kotlin::trim).collect();
        !self.ops(&steps).1
    }
}

/// `Asker`: the search's own choices by its own chooser, the person's from those given in order; the first not given yet
/// stops the move.
struct Asker<'a> {
    s: &'a DuelState,
    seat: i32,
    choose: &'a mut dyn Choose,
    given: &'a [Vec<i32>],
    k: usize,
    question: Option<Decision>,
}

impl Asker<'_> {
    /// What the search may know of the cards offered.
    fn codes(&self, d: &Decision) -> Vec<Option<i32>> {
        let Decision::Cards(cards) = d else { return Vec::new() };
        let code = |uid: &i32| {
            let c = self.s.card(*uid)?;
            let sees = c.token || DuelSight::sees(self.s, *uid, Some(self.seat));
            (sees || (cards.hidden && c.owner == self.seat)).then_some(c.code)
        };
        cards.among.iter().map(code).collect()
    }
}

impl Chooser for Asker<'_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        if self.question.is_some() {
            return CANCEL.to_vec();
        }
        if deciders::of(d, self.s, self.seat) == self.seat {
            let codes = self.codes(d);
            return self.choose.choose(d, &codes);
        }
        let given = self.given.get(self.k).cloned();
        self.k += 1;
        given.unwrap_or_else(|| {
            self.question = Some(d.clone());
            CANCEL.to_vec()
        })
    }
}

impl Duels {
    /// `on(force)`: whether the search plays Ai's seat at this table now; `force`: asked to play this turn, its turns not
    /// taken by itself.
    pub(super) fn search_on(&self, app: &App, force: bool) -> bool {
        let settings = app.settings();
        settings.duel.ai_player == SEARCH
            && (settings.duel.ai_plays || force)
            && settings.ai.enabled
            && !self.networked()
            && self.replay.is_none()
            && !self.spectating()
            && self.game.as_ref().is_some_and(|g| !g.state.solo)
    }

    /// The seat the app plays by itself at the person's table, by its name, and whether it is that seat's turn.
    pub(super) fn the_apps_seat(&self, app: &App) -> Option<(String, bool)> {
        let seat = app.settings().duel.ai_seat;
        let s = self.state().filter(|_| self.search_on(app, false))?;
        Some((seat_name(s, seat), s.active == seat))
    }

    /// Whether what an attack of this seat comes to is the app's to apply, so that the person is not asked to.
    pub(super) fn applies_its_own(&self, app: &App, seat: i32) -> bool {
        self.search_on(app, false) && self.search.busy() && app.settings().duel.ai_seat == seat
    }

    /// Why the person moves neither the phase nor the turn on now: the app is at it, or waits for their answer to its link. An End
    /// turn pressed twice ended their own next one, and one pressed in place of an answer ended the app's with its chain open.
    pub(super) fn not_theirs_to_end(&self, app: &App) -> Option<String> {
        let (who, _) = self.the_apps_seat(app).filter(|(_, its)| *its)?;
        if self.search.busy() {
            return Some(format!("{who} is still playing its turn."));
        }
        // Put back by Undo, the table is the person's to go on from.
        let newest = self.state()?.chain.last().map(|link| link.seat).filter(|_| !self.search_waits(app))?;
        Some(if newest == app.settings().duel.ai_seat {
            format!("{who} waits for your answer first: No response, or Respond.")
        } else {
            "The chain is resolved first.".to_string()
        })
    }

    /// `poke(force)`: the table changed. Where something may wait on the seat and the search is not at it already, it is cued.
    pub(super) fn poke_the_search(&mut self, app: &mut App, force: bool) {
        if crate::GUESTS_ALONE {
            return;
        }
        if !self.search_on(app, force) {
            // Turned off, or another table shown: what it was thinking of is no longer asked.
            // Only told not to begin by itself, what it is at goes on, and what it asked goes with its table.
            if self.search.cue.is_some() {
                if self.search_on(app, true) {
                    self.keep_the_question(app);
                } else {
                    self.stop_the_search();
                }
            }
            return;
        }
        if self.search.cue.is_some() {
            self.keep_the_question(app);
            return;
        }
        // A table put back by Undo or Redo waits for the person's move, or for them to ask.
        if force {
            self.go_on();
        } else if self.ai.answer.put_back {
            return;
        }
        // Not while the person is at a Shortcut of their own.
        if self.choosing().is_some() {
            return;
        }
        let prefs = app.settings().duel.clone();
        let looked =
            (self.turn(), prefs.ai_seat, prefs.ai_plays, prefs.ai_strength.clone(), self.ai_knows(app).to_string());
        if !force && self.search.looked.as_ref() == Some(&looked) {
            return;
        }
        self.search.looked = Some(looked);
        let seat = prefs.ai_seat;
        let Some(g) = self.game.as_ref().filter(|g| may_wait(&g.state, seat)) else { return };
        let at = (g.header.id.clone(), self.turn());
        if !force && self.search.still.as_ref() == Some(&at) {
            return;
        }
        let all = self.ai_knows(app) == brief::FULL;
        let version = version_in_use(&self.store);
        let engine = version.name();
        let deck = usize::try_from(seat).ok().and_then(|i| g.header.seats.get(i)?.deck_id.clone());
        let (book, off) = deck.map(|deck| playbook_series::table_lines(app, &deck)).unwrap_or_default();
        self.unsaid.extend(off);
        let input = Input {
            record: written(g),
            seat,
            cards: app.builder.cards.clone(),
            root: app.folder.clone(),
            version,
            strength: Strength::of(&prefs.ai_strength),
            knows: if all { brief::FULL } else { brief::SELF },
            list: list_told(&g.header, seat, all).or_else(|| Some(self.named(seat)?.main.clone())),
            field: field_of(app).map(|(cards, _)| cards).unwrap_or_default(),
            book,
            pace: Duration::from_millis(u64::try_from(prefs.ai_pace).unwrap_or(0)),
        };
        let (answers, heard) = channel();
        let begun = Work::begin("the search seat", app.waker.clone(), move |asked, tell| {
            answer(input, asked, tell, &heard);
        });
        match begun {
            Ok(work) => self.search.cue = Some(Cue { work, answers, sent: at.1, at, engine, gone: false }),
            Err(why) => self.problem = Some(format!("The search could not be asked: {why}")),
        }
    }

    /// `waits()`: whether the search has something to do on a table put back, and waits for the person to move or to ask it.
    pub(super) fn search_waits(&self, app: &App) -> bool {
        if !self.ai.answer.put_back || self.search.busy() || !self.search_on(app, false) {
            return false;
        }
        // The foot has Ai's answer to say first, where it is at one.
        if matches!(self.cue_now(app), AiCue::Busy | AiCue::DontWait) {
            return false;
        }
        let seat = app.settings().duel.ai_seat;
        let Some(g) = self.game.as_ref().filter(|g| may_wait(&g.state, seat)) else { return false };
        if g.state.chain.is_empty() || g.state.proposal.is_some() || g.state.window.is_some() {
            return true;
        }
        // Whose move it is on a chain is the engine's to say.
        let now = self.shortcuts();
        let Some((now, fx)) = now.as_ref().and_then(|now| Some((now, now.fx.clone()?))) else {
            return g.state.chain.last().is_some_and(|link| link.seat != seat);
        };
        let (book, facts) = (now.book.clone(), now.facts.clone());
        let t = FxTable { state: g.state.clone(), fx, book, facts, seed: g.header.seed };
        table_cue::of(&t.current(), seat).is_some()
    }

    /// `stop()`: the search stopped where it stands.
    pub fn stop_the_search(&mut self) {
        self.search.cue = None;
        self.search.thinking = false;
        self.search.looked = None;
        if self.search.asked.take().is_some() {
            self.close_choice();
        }
    }

    /// The question it put to the person stands while the table does. Where that moved, or the window was shut from elsewhere,
    /// it goes, and its move is made again on the table as it is, which asks again if it comes to that.
    fn keep_the_question(&mut self, app: &App) {
        let Some((at, turn)) = self.search.asked else { return };
        // As many words as the table turned: a step taken back and another made leave the log as long as it was.
        let turned = self.turn().wrapping_sub(turn);
        let only_words = |g: &DuelGame| {
            g.entries.get(at..g.cursor).is_some_and(|since| {
                u64::try_from(since.len()) == Ok(turned)
                    && since.iter().all(|e| matches!(e.action, DuelAction::Chat(_)))
            })
        };
        let another = self.choosing().is_some_and(|c| c.another);
        if another && self.game.as_ref().is_some_and(only_words) {
            return;
        }
        if another {
            self.close_choice();
        }
        self.search.asked = None;
        let again = self.elsewhere(app).or_else(|| self.game.as_ref().map(|g| Answer::Moved(written(g))));
        self.tell_the_search(again.unwrap_or(Answer::Gone));
    }

    /// The choice it put to the person as they made it, or none where they let it go.
    pub(super) fn answer_the_search(&mut self, chosen: Option<Vec<i32>>) {
        self.search.asked = None;
        if let Some(g) = &self.game {
            self.tell_the_search(Answer::Chosen(written(g), chosen));
        }
    }

    /// What the search has told since it was last asked. Whether anything drawn changed.
    pub(super) fn hear_the_search(&mut self, app: &App) -> bool {
        if crate::GUESTS_ALONE {
            return false;
        }
        let mut heard = false;
        while let Some(came) = self.search.cue.as_ref().and_then(|c| c.work.next()) {
            heard = true;
            match came {
                Came::Found(Told::Thinking) => self.search.thinking = true,
                Came::Found(Told::Asks { chooser, question }) => {
                    if let Some(answer) = self.elsewhere(app) {
                        self.tell_the_search(answer);
                    } else if let Some(g) = &self.game {
                        let (at, question) = (g.cursor, question());
                        if let Some(settled) = self.carried_to(&question) {
                            self.answer_the_search(Some(settled));
                        } else {
                            self.search.asked = Some((at, self.turn()));
                            self.ask_for(question, chooser);
                        }
                    }
                }
                Came::Found(Told::Moves { moves }) => {
                    let answer = self.moved_by_the_search(app, &moves);
                    self.tell_the_search(answer);
                }
                Came::Died(why) => self.unsaid.push(format!("The search failed: {why}")),
                Came::Over => {
                    self.move_over();
                    let was = self.search.cue.take().filter(|c| !c.gone).map(|c| c.at);
                    self.search.thinking = false;
                    // Nothing made: the same table is not cued again until it moves. One turned off meanwhile was told so and
                    // made nothing of it: turned on again, it is cued.
                    let now = self.game.as_ref().map(|g| (g.header.id.clone(), self.turn()));
                    let on = self.search_on(app, true);
                    self.search.still = now.filter(|now| on && was.as_ref() == Some(now));
                    self.search.looked = None;
                }
            }
        }
        heard
    }

    /// Its answer, and with it the table as it stands now.
    fn tell_the_search(&mut self, answer: Answer) {
        let turn = self.turn();
        if let Some(cue) = &mut self.search.cue {
            cue.sent = turn;
            cue.gone |= matches!(answer, Answer::Gone);
            let _ = cue.answers.send(answer);
        }
    }

    /// What the search is told where the table is no longer the one it was last sent; none where it is.
    fn elsewhere(&self, app: &App) -> Option<Answer> {
        let Some(g) = self.game.as_ref().filter(|_| self.search_on(app, true)) else { return Some(Answer::Gone) };
        let cue = self.search.cue.as_ref().filter(|c| c.at.0 == g.header.id);
        let Some(cue) = cue else { return Some(Answer::Gone) };
        (cue.sent != self.turn()).then(|| Answer::Moved(written(g)))
    }

    /// A move of the search's made on the table, as Ai's, the search that made it stamped on it.
    fn moved_by_the_search(&mut self, app: &App, moves: &str) -> Answer {
        if let Some(answer) = self.elsewhere(app) {
            return answer;
        }
        let Some(moves) = DuelCodec::decode(moves) else { return Answer::Refused("It does not read.".into()) };
        let engine = self.search.cue.as_ref().map(|c| c.engine.clone()).unwrap_or_default();
        let seat = moves.entries.first().and_then(|e| e.seat);
        let (actions, tags): (Vec<DuelAction>, Vec<Option<FxTag>>) =
            moves.entries.into_iter().map(|e| (e.action, e.fx)).unzip();
        // A turn it could do nothing in is said: passed without a word, it looks like a fault.
        let idle = actions.contains(&DuelAction::EndTurn) && self.nothing_done();
        // Insert here is the person's next move, never one of the search's.
        let past = self.insert_after.take();
        // What its battle turns up is turned by the table, in its controller's name.
        let turned = self.game.as_ref().and_then(DuelBattle::unturned).filter(|uid| {
            let up = DuelAction::Position(action::Position { uid: *uid, pos: CardPosition::FaceUpDef });
            actions == [up]
        });
        let whose = turned.and_then(|uid| self.game.as_ref()?.state.card(uid).map(|c| c.controller));
        let was = (std::mem::replace(&mut self.auto_acting, turned.is_some()), self.auto_group);
        if turned.is_some() {
            self.auto_group = None;
        }
        self.acting = turned.is_none().then_some(Acting::Engine(engine));
        let made = self.act_tagged(app, &actions, whose.or(seat), &tags);
        self.acting = None;
        (self.auto_acting, self.auto_group) = was;
        self.insert_after = past;
        if made
            && idle
            && let Some(game) = &self.game
        {
            let who = seat_name(&game.state, seat.unwrap_or(1));
            self.unsaid.push(format!("{who} has nothing it can play, and ends its turn."));
        }
        match &self.game {
            Some(g) if made => Answer::Made(written(g)),
            _ => Answer::Refused(self.problem.clone().unwrap_or_else(|| "The table refused it.".into())),
        }
    }

    /// Whether nobody has done anything this turn but draw and go from phase to phase.
    fn nothing_done(&self) -> bool {
        let Some(g) = &self.game else { return false };
        let made = g.entries.get(..g.cursor).unwrap_or_default().iter().rev().map(|e| &e.action);
        made.take_while(|a| !matches!(a, DuelAction::EndTurn | DuelAction::GoFirst(_)))
            .all(|a| matches!(a, DuelAction::Draw(_) | DuelAction::Phase(_) | DuelAction::Chat(_)))
    }

    /// `aiOpening`: the dice of its seat thrown a moment after the duel is dealt, and who goes first chosen once both have
    /// landed. Whether it did either.
    pub(super) fn roll_for_the_search(&mut self, app: &App) -> bool {
        let seat = self.ais_turns(app).filter(|_| self.replay.is_none() && !self.spectating());
        let opening = self.game.as_ref().and_then(|g| g.state.opening.clone());
        let waits = seat.zip(opening).and_then(|(seat, o)| {
            let after = if o.waits_on(seat) {
                THROW_MS
            } else if o.winner == Some(seat) && !o.decided() {
                CHOOSE_MS
            } else {
                return None;
            };
            Some((seat, o, after))
        });
        let Some((seat, opening, after)) = waits else {
            self.search.roll = None;
            return false;
        };
        let now = self.now();
        let due = match &self.search.roll {
            Some((was, due)) if *was == opening => *due,
            _ => now + after,
        };
        self.search.roll = Some((opening.clone(), due));
        if now < due {
            return false;
        }
        self.search.roll = None;
        self.acting = Some(Acting::Hand);
        let did = if opening.waits_on(seat) {
            self.throw_dice(app, seat, None)
        } else {
            self.act(app, &[DuelAction::GoFirst(action::GoFirst { seat, first: true })], Some(seat))
        };
        self.acting = None;
        did
    }

    /// When it does its part of the opening roll, on the wall's clock.
    pub(super) fn rolls_at(&self) -> Option<i64> {
        self.search.roll.as_ref().map(|(_, due)| *due)
    }
}

/// The other seat's Main Deck, where the search may see everything: with its own seat's eyes it is told of no deck but its own.
fn list_told(header: &DuelHeader, seat: i32, all: bool) -> Option<Vec<i32>> {
    let other = usize::try_from(1 - seat).ok().and_then(|i| header.seats.get(i))?;
    (all && !other.main.is_empty()).then(|| other.main.clone())
}

/// Whether anything can wait on a seat, by the table alone: which of two has priority on a chain is the engine's to say
/// ([`table_cue::of`]).
fn may_wait(s: &DuelState, seat: i32) -> bool {
    if s.solo || s.before_turn_one() || duel_results::ending(s).is_some() {
        return false;
    }
    match (&s.proposal, &s.window) {
        (Some(p), _) => p.seat != seat,
        (None, Some(w)) => w.responder == seat,
        (None, None) => !s.chain.is_empty() || s.active == seat,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use neue_core::board::board_card::CardPosition;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::duel::action::{self, DuelAction};
    use neue_core::duel::effects::fx_engine::{Cards, Decision};
    use neue_core::duel::effects::fx_ref;
    use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
    use neue_core::duel::search::ladder::bench;
    use neue_core::duel::search::seat_door::{CueKind, FirstChoice};
    use neue_core::duel::state::DuelState;
    use neue_core::model::deck::Deck;

    use super::{Answer, Asker, Cue, Door, DuelCodec, DuelEntry, DuelRecord, Duels, SEARCH, Told, Unmade, brief};
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::pages::duel::store::Store;
    use crate::shell::{App, Waker};
    use crate::work::{Came, Work};

    fn dealt() -> DuelGame {
        let seat = |i: usize| {
            let deck = &bench::decks()[i];
            SeatSetup { main: deck.main.clone(), extra: deck.extra.clone(), ..SeatSetup::default() }
        };
        let header = DuelHeader { id: "bench".into(), seed: 7, seats: vec![seat(0), seat(1)], ..DuelHeader::default() };
        DuelGame::start(&header, 0).expect("a duel")
    }

    /// What a chooser is told of the cards it may take: its own hand's, never a hand or a Set card across the table, and its
    /// own Deck's only where the effect looks there.
    #[test]
    fn a_chooser_is_told_only_what_its_seat_has_seen() {
        let game = dealt();
        let s: &DuelState = &game.state;
        let of = |seat: i32| s.seat(seat).expect("a seat");
        let (mine, theirs, deck) = (of(1).hand[0], of(0).hand[0], of(1).deck[0]);
        let code = |uid: i32| Some(s.card(uid).expect("a card").code);
        let told = |hidden: bool| {
            let cards = Cards { hidden, ..Cards::new("one of them", vec![mine, theirs, deck, -1], 1, 1) };
            let mut choose = FirstChoice;
            let ask = Asker { s, seat: 1, choose: &mut choose, given: &[], k: 0, question: None };
            ask.codes(&Decision::Cards(cards))
        };
        assert_eq!(told(false), [code(mine), None, None, None]);
        assert_eq!(told(true), [code(mine), None, code(deck), None]);
    }

    /// A typed line that does not read, or does to a card across the table what nobody does unseen, sends no move at all.
    #[test]
    fn a_line_a_player_would_not_play_is_never_sent() {
        let mut game = dealt();
        let set = game.state.seat(0).expect("a seat").hand[0];
        let to = action::Place::zone(0, neue_core::duel::state::ZoneKind::Monster, 1);
        let down = Some(CardPosition::FaceDownDef);
        let put = action::Move { uid: set, to, pos: down, how: Some("set".into()), over: false };
        let acted = game.act(&[DuelAction::Move(put)], Some(0), 0, false, None, &[]).expect("a table");
        assert!(acted.problem.is_none());
        game = acted.game;
        let record = super::written(&game);
        let work = Work::begin("a door", Waker::default(), move |asked, tell| {
            let (_answers, heard) = channel();
            let mut door = Door {
                game: super::read(&record).expect("a duel"),
                seat: 1,
                kind: CueKind::Play,
                kit: bench::kit(),
                lines: Vec::new(),
                knows: brief::SELF,
                pace: std::time::Duration::ZERO,
                over: false,
                asked,
                tell,
                answers: &heard,
            };
            let mut why = Vec::new();
            for line in ["no such words", "flip om2"] {
                match door.play_out(&[line.to_string()]) {
                    Err(Unmade::No(words)) => why.push(words),
                    Err(Unmade::Moved) => why.push("moved".into()),
                    Ok(()) => why.push("played".into()),
                }
            }
            assert!(why.iter().all(|w| w.starts_with("Nothing was played. ")), "{why:?}");
            assert!(why[1].contains("Only its controller turns that card face-up"), "{why:?}");
        });
        let work = work.expect("begun");
        loop {
            match work.next() {
                Some(Came::Over) => return,
                Some(Came::Found(Told::Moves { .. })) => panic!("a move was sent"),
                Some(Came::Died(why)) => panic!("{why}"),
                Some(Came::Found(_)) => {}
                None => std::thread::yield_now(),
            }
        }
    }

    /// The search across the table in its own turn, the person's last word in it one of their life points.
    fn cued() -> (App, Duels) {
        let builder = BuilderState::new(fx_ref::cards(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        app.update_settings(|s| {
            s.ai.enabled = true;
            (s.duel.ai_player, s.duel.ai_plays, s.duel.ai_seat) = (SEARCH.into(), true, 1);
        });
        let mut duels = Duels::new(Store::new(None));
        duels.game = Some(dealt());
        assert!(duels.act(&app, &[DuelAction::EndTurn], Some(0)));
        assert!(duels.act(&app, &[lp(-100)], Some(0)));
        (app, duels)
    }

    fn lp(delta: i32) -> DuelAction {
        DuelAction::Lp(action::Lp { seat: 0, delta, set: None })
    }

    /// A step taken back and another made in its place: the log is as long as it was, and is another duel.
    fn another_of_the_same_length(app: &App, duels: &mut Duels) {
        let was = duels.game.as_ref().expect("a duel").cursor;
        duels.undo(app);
        assert!(duels.act(app, &[lp(-900)], Some(0)));
        assert_eq!(duels.game.as_ref().expect("a duel").cursor, was);
    }

    #[test]
    fn a_move_thought_out_on_a_table_that_is_gone_is_not_made() {
        let (app, mut duels) = cued();
        let game = duels.game.clone().expect("a duel");
        let work = Work::begin("nothing", Waker::default(), |_, _| ()).expect("begun");
        let (answers, _heard) = channel();
        let (sent, id) = (duels.turn(), game.header.id.clone());
        duels.search.cue = Some(Cue { work, answers, at: (id, sent), sent, engine: "search-v0".into(), gone: false });
        let entry = DuelEntry {
            i: 0,
            at: 0,
            seat: Some(1),
            group: 0,
            action: DuelAction::Lp(action::Lp { seat: 1, delta: -1, set: None }),
            by: None,
            fx: None,
        };
        let moves = DuelRecord { entries: vec![entry], cursor: 1, ..game.record("", None, None, 0) };
        let moves = DuelCodec::encode(&moves).expect("a record");
        // Undo itself ends a search under way: this is any other road to a table as long as the last.
        let under_way = duels.search.cue.take();
        another_of_the_same_length(&app, &mut duels);
        duels.search.cue = under_way;
        let was = duels.game.as_ref().expect("a duel").entries.len();
        let Answer::Moved(record) = duels.moved_by_the_search(&app, &moves) else { panic!("it was made") };
        assert_eq!(duels.game.as_ref().expect("a duel").entries.len(), was);
        let theirs = super::read(&record).expect("the table as it is");
        assert_eq!(theirs.state.seat(0).expect("a seat").lp, 7_100);
        // On the table it was then sent, the same move is made.
        duels.search.cue.as_mut().expect("it").sent = duels.turn();
        assert!(matches!(duels.moved_by_the_search(&app, &moves), Answer::Made(_)));
    }

    /// A choice inside its move goes with the table it was put on, and stands through the words said meanwhile.
    #[test]
    fn a_choice_put_to_the_person_goes_with_its_table() {
        let (mut app, mut duels) = cued();
        let game = duels.game.clone().expect("a duel");
        let work = Work::begin("nothing", Waker::default(), |_, _| ()).expect("begun");
        let (answers, heard) = channel();
        let (sent, id) = (duels.turn(), game.header.id.clone());
        duels.search.cue = Some(Cue { work, answers, at: (id, sent), sent, engine: "search-v0".into(), gone: false });
        duels.search.asked = Some((game.cursor, sent));
        let hand = game.state.seat(0).expect("a seat").hand.to_vec();
        duels.ask_for(Decision::Cards(Cards::new("one of them", hand, 1, 1)), 0);
        let said = DuelAction::Chat(action::Chat { seat: 0, text: "a moment".into() });
        assert!(duels.act(&app, &[said], Some(0)));
        duels.poke_the_search(&mut app, false);
        assert!(duels.choosing().is_some() && heard.try_recv().is_err(), "words alone leave it standing");
        // Undo is one choice back here, so the other table is put there: its log as long as the one it was asked on.
        let back = game.undo_move().expect("a table before it");
        let other = back.act(&[lp(-900)], Some(0), 0, false, None, &[]).expect("a table").game;
        assert_eq!(other.cursor, game.cursor);
        duels.changed(other);
        duels.poke_the_search(&mut app, false);
        assert!(duels.choosing().is_none(), "the table it was put on is gone");
        let told = heard.try_recv().map(|a| match a {
            Answer::Made(_) => "made".to_string(),
            Answer::Refused(why) => why,
            Answer::Chosen(..) => "chosen".into(),
            Answer::Moved(_) => "moved".into(),
            Answer::Gone => "gone".into(),
        });
        assert_eq!(told.as_deref(), Ok("moved"));
    }

    /// A choice inside its move answered in the moment after the table moved is never taken for that table's.
    #[test]
    fn a_choice_inside_its_move_shuts_as_the_table_moves() {
        let (app, mut duels) = cued();
        let hand = duels.game.as_ref().expect("a duel").state.seat(0).expect("a seat").hand.to_vec();
        duels.ask_for(Decision::Cards(Cards::new("one of them", hand, 1, 1)), 0);
        assert!(duels.act(&app, &[lp(-100)], Some(0)));
        assert!(duels.choosing().is_none() && duels.problem.is_none(), "{:?}", duels.problem);
    }

    /// The position chosen with the zone answers the question after it: it is not asked twice.
    #[test]
    fn a_zone_chosen_inside_its_move_answers_the_position_after_it() {
        use neue_core::board::board_card::CardPosition::{FaceDownDef, FaceUpAtk, FaceUpDef};
        let (app, mut duels) = cued();
        let to = action::Zone { seat: 0, kind: neue_core::duel::state::ZoneKind::Monster, index: 2 };
        let zone = |card| Decision::Zone {
            among: vec![to],
            card: Some(card),
            positions: vec![FaceUpAtk, FaceUpDef],
            effect: None,
            closed: Vec::default(),
        };
        let position = |card, among| Decision::Position { card, among, effect: None };
        let card = duels.game.as_ref().expect("a duel").state.seat(0).expect("a seat").hand[0];
        for (asked, among, settled) in [
            (card, vec![FaceUpAtk, FaceUpDef], Some(vec![1])),
            (card, vec![FaceUpAtk, FaceDownDef], None),
            (card + 1, vec![FaceUpAtk, FaceUpDef], None),
        ] {
            duels.ask_for(zone(card), 0);
            assert!(duels.choose_position(&app, FaceUpDef) && duels.place_in(&app, 0));
            assert_eq!(duels.carried_to(&position(asked, among)), settled);
        }
        assert_eq!(duels.carried_to(&position(card, vec![FaceUpDef])), None, "once");
        // A zone it takes in one position only has no question after it.
        duels.ask_for(
            Decision::Zone {
                among: vec![to],
                card: Some(card),
                positions: vec![FaceUpAtk],
                effect: None,
                closed: Vec::default(),
            },
            0,
        );
        assert!(duels.place_in(&app, 0));
        assert_eq!(duels.carried_to(&position(card, vec![FaceUpAtk, FaceUpDef])), None);
        // Nor another effect's question of that card, nor one asked once the table has moved.
        let places = |duels: &mut Duels| {
            duels.ask_for(zone(card), 0);
            assert!(duels.choose_position(&app, FaceUpDef) && duels.place_in(&app, 0));
        };
        places(&mut duels);
        let effect =
            Some(neue_core::duel::effects::fx_engine::FxSource { uid: card, effect: "e2".into(), label: "".into() });
        assert_eq!(duels.carried_to(&Decision::Position { card, among: vec![FaceUpDef], effect }), None);
        places(&mut duels);
        assert!(duels.act(&app, &[DuelAction::Lp(action::Lp { seat: 0, delta: -100, set: None })], Some(0)));
        assert_eq!(duels.carried_to(&position(card, vec![FaceUpDef])), None, "on the table it was chosen on");
    }

    #[test]
    fn a_table_undone_and_played_otherwise_is_cued_again() {
        let (mut app, mut duels) = cued();
        duels.search.still = Some((duels.game.as_ref().expect("a duel").header.id.clone(), duels.turn()));
        duels.poke_the_search(&mut app, false);
        assert!(!duels.search.busy(), "nothing came of this one");
        another_of_the_same_length(&app, &mut duels);
        duels.poke_the_search(&mut app, false);
        assert!(duels.search.busy());
    }

    /// Turned off as a move of its came, it ends with nothing made: turned on again on the same table, it is cued.
    #[test]
    fn one_told_its_seat_was_gone_is_cued_again_there() {
        let (mut app, mut duels) = cued();
        let (answers, heard) = channel();
        let work = Work::begin("one move", Waker::default(), move |_, tell| {
            tell.say(Told::Thinking);
            tell.say(Told::Moves { moves: String::new() });
            assert!(matches!(heard.recv(), Ok(Answer::Gone)));
        })
        .expect("begun");
        let at = (duels.game.as_ref().expect("a duel").header.id.clone(), duels.turn());
        duels.search.cue = Some(Cue { work, answers, sent: at.1, at, engine: "search-v0".into(), gone: false });
        app.update_settings(|s| s.duel.ai_player = "model".into());
        while duels.search.busy() {
            duels.hear_the_search(&app);
        }
        app.update_settings(|s| s.duel.ai_player = SEARCH.into());
        duels.poke_the_search(&mut app, false);
        assert!(duels.search.busy());
    }

    /// `B331`: it ends with nothing made where it is turned off as it would make a move, and that says nothing of the table.
    #[test]
    fn one_turned_off_in_its_turn_and_on_again_is_cued_again() {
        for off in [true, false] {
            let (mut app, mut duels) = cued();
            let game = duels.game.clone().expect("a duel");
            let work = Work::begin("nothing", Waker::default(), |_, _| ()).expect("begun");
            let (answers, _heard) = channel();
            let (sent, id) = (duels.turn(), game.header.id.clone());
            duels.search.cue =
                Some(Cue { work, answers, at: (id, sent), sent, engine: "search-v0".into(), gone: false });
            if off {
                app.update_settings(|s| s.duel.ai_player = "model".into());
            }
            while duels.search.busy() {
                duels.hear_the_search(&app);
                std::thread::yield_now();
            }
            app.update_settings(|s| s.duel.ai_player = SEARCH.into());
            duels.poke_the_search(&mut app, false);
            assert_eq!(duels.search.busy(), off, "left on, it is not asked about the same table twice");
        }
    }

    /// Asked to play the turn, it thinks about it even where it has just found nothing to make of the same table.
    #[test]
    fn a_table_nothing_came_of_is_thought_about_again_when_it_is_asked() {
        let (mut app, mut duels) = cued();
        duels.search.still = Some((duels.game.as_ref().expect("a duel").header.id.clone(), duels.turn()));
        duels.poke_the_search(&mut app, false);
        assert!(!duels.search.busy());
        duels.poke_the_search(&mut app, true);
        assert!(duels.search.busy());
    }

    /// The deck across the table is the other player's to know, but where the search was let see everything.
    #[test]
    fn it_is_told_the_other_deck_only_where_it_may_see_everything() {
        let mut header = dealt().header;
        for seat in [0, 1] {
            assert_eq!(super::list_told(&header, seat, false), None);
            let other = &header.seats[usize::from(seat == 0)].main;
            assert_eq!(super::list_told(&header, seat, true).as_ref(), Some(other));
        }
        header.seats[0].main.clear();
        assert_eq!(super::list_told(&header, 1, true), None, "a deck of no cards tells nothing");
    }
}
