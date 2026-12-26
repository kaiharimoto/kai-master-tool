//! Shortcut at the table (`DuelShortcuts.kt`): a card's written effect does its moves, and asks the person each choice in the
//! Shortcut window. This is the window's state and what its presses, its keys and what is typed into it do; it is drawn by
//! [`super::shortcut_window`], and its words, groups and places are the core's.
//!
//! A use is asked by replay ([`ShortcutAsking`]): each answer runs it again from its start to its next question, and nothing
//! is on the table until the last is answered, when all of it goes to the log as one group, each action tagged with the
//! effect that made it. Esc takes one answer back.
//!
//! A choice that a move of the app's own search puts to the person stands in the window as any other ([`Duels::ask_for`]),
//! and its answer goes back to that move ([`super::search_seat`]).

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{DuelAction, Place, Zone};
use neue_core::duel::effects::card_script::{DeclareKind, FxTag};
use neue_core::duel::effects::fx_engine::{Cards, Decision, FxSource};
use neue_core::duel::effects::fx_state::Pending;
use neue_core::duel::effects::fx_trust::{self, FxPlayedUse};
use neue_core::duel::log::DuelGame;
use neue_core::duel::shortcut_asking::{ShortcutAsking, ShortcutStep};
use neue_core::duel::shortcuts::{NO_SHORTCUTS, NONE_AT_TABLE, ShortcutOption, ShortcutResult, Shortcuts};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::text::shortcut_line::{ShortcutAnswers, position_of};
use neue_core::duel::text::{notation, shortcut_window};
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::duel::view::DuelSight;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;

use super::duels::Duels;
use crate::shell::App;

/// `MOST_USES`: uses followed for undo and redo, the newest: a session's worth.
const MOST_USES: usize = 200;
/// How many rows a declaration lists, and how many of them are names on the table where the pool has some too.
const DECLARED: usize = 9;
const DECLARED_SEEN: usize = 4;
/// How many cards of the pool a declaration's words find.
const FOUND: usize = 12;
/// Said where a card cannot be used by Shortcut because nobody at the table's screen sees it: a word on whether anything is
/// written for it would name it.
const UNSEEN: &str = "Shortcut is for a card you can see";
/// What is said of a question the table moved from under.
const MOVED: &str = "The table moved on, so the Shortcut you had begun was let go: ask for it again";
const OVER_A_REPLAY: &str = "A replay is open: close it to use a Shortcut";
const ANOTHERS: &str = "The window waits on your choice inside the other seat's move";
const BY_HAND: &str = "Insert here takes moves made by hand: make it by hand, or let Insert here go";

/// A row of a declaration: a name on the table, by its place in the list, or any card of the pool, by its passcode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// The name.
    pub name: String,
    /// What it is.
    pub kind: String,
    /// Its place in the question's own list.
    pub index: Option<i32>,
    /// Its passcode, for one of the pool.
    pub code: Option<i32>,
}

/// The question standing, and the working answer to it.
#[derive(Debug, Clone)]
pub struct Choosing {
    /// `asking`: the Shortcut asked for, and its answers so far.
    pub asking: ShortcutAsking,
    /// `question.decision`.
    pub question: Decision,
    /// The questions answered on the way to it.
    pub asked: Vec<Decision>,
    /// It is the card's own "which Shortcut".
    pub which: bool,
    /// `foreign`: it stands inside a move of the other seat's, which waits on the answer.
    pub another: bool,
    /// The cards picked so far: indexes into the question's.
    pub picks: Vec<i32>,
    /// What the keys stand on: a candidate, a row, a lit zone.
    pub cursor: usize,
    /// The position chosen for the card being placed.
    pub position: Option<CardPosition>,
    /// The waiting triggers' order.
    pub order: Vec<i32>,
    /// What is typed into the window; none while its field is shut.
    pub typed: Option<String>,
    /// A word under the window: why Enter waits, or what an answer did not match.
    pub hint: Option<String>,
    declared: RefCell<Option<(String, Rc<Vec<Declared>>)>>,
}

impl Choosing {
    /// `reset(step)`: nothing picked, the first row, the first position, the order as asked.
    fn new(asking: ShortcutAsking, question: Decision, asked: Vec<Decision>, which: bool) -> Self {
        let position = match &question {
            Decision::Zone { positions, .. } => positions.first().copied(),
            Decision::Position { among, .. } => among.first().copied(),
            _ => None,
        };
        let order = if let Decision::Order { triggers, .. } = &question { indices(triggers.len()) } else { Vec::new() };
        Choosing {
            asking,
            question,
            asked,
            which,
            another: false,
            picks: Vec::new(),
            cursor: 0,
            position,
            order,
            typed: None,
            hint: None,
            declared: RefCell::default(),
        }
    }

    /// The card choice it is, when it is one.
    pub fn cards(&self) -> Option<&Cards> {
        if let Decision::Cards(c) = &self.question { Some(c) } else { None }
    }

    /// `size(q)`: how many rows or candidates it has, for the keys that walk them.
    fn size(&self) -> usize {
        match &self.question {
            Decision::Cards(c) => c.among.len(),
            Decision::Zone { among, .. } => among.len(),
            Decision::Position { among, .. } => among.len(),
            Decision::Order { triggers, .. } => triggers.len(),
            Decision::YesNo { .. } => 2,
            Decision::Option { among, .. } | Decision::Declare { among, .. } => among.len(),
        }
    }

    /// The seat its cards are listed for: the one that chooses.
    pub fn chooser(&self) -> i32 {
        self.cards().and_then(|c| c.by).unwrap_or(self.asking.seat)
    }

    /// `walkOrder(q)`: a card choice's candidates place by place, as the strip lists them.
    fn walk_order(&self, s: &DuelState) -> Vec<usize> {
        let Some(c) = self.cards() else { return Vec::new() };
        shortcut_window::groups(c, s, self.chooser()).into_iter().flat_map(|g| g.indices).collect()
    }

    /// It is a declaration, of a name or of a word from a short list.
    pub fn declares(&self) -> bool {
        matches!(self.question, Decision::Declare { .. })
    }

    /// It declares a name, which has a field of its own.
    pub fn declares_name(&self) -> bool {
        matches!(self.question, Decision::Declare { kind: DeclareKind::Name, .. })
    }

    fn allowed(&self) -> Option<&[CardPosition]> {
        match &self.question {
            Decision::Zone { positions, .. } => Some(positions),
            Decision::Position { among, .. } => Some(among),
            _ => None,
        }
    }
}

/// A use made on a duel: its first entry as committed, its uses, and whether it is kept now.
struct Use {
    duel: String,
    action: DuelAction,
    tag: Option<FxTag>,
    uses: Vec<FxPlayedUse>,
    kept: bool,
}

/// The written effects at one turn of the log, with the engine's state folded from it.
type Folded = (u64, u64, Option<Rc<Shortcuts>>);

/// A card's Shortcuts, by the table they were asked at, the card and the seat.
type Options = ((u64, u64, i32, i32), Rc<Vec<ShortcutOption>>);

/// `DuelShortcuts`: the table's Shortcuts.
#[derive(Default)]
pub struct Part {
    pub(super) open: Option<Choosing>,
    /// Shift Q's strip: by hand, or by Shortcut, while a written link stands.
    pub resolve_strip: bool,
    /// The position a zone was answered with, which answers the position question that follows it.
    settles: Option<CardPosition>,
    /// `carried`: a card put in a zone inside the other seat's move, in the position its chip said, which answers the
    /// same effect's question after it.
    carried: Option<(i32, Option<FxSource>, CardPosition)>,
    uses: Vec<Use>,
    memo: RefCell<Option<Folded>>,
    /// The options last asked for: at which table, of which card, for whom.
    options: RefCell<Option<Options>>,
}

fn at(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

fn index(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX)
}

fn indices(n: usize) -> Vec<i32> {
    (0..n).map(index).collect()
}

/// `DIGITS`: the digit keys, 1 to 9 and 0.
fn digit(action: DeskAction) -> Option<usize> {
    Some(match action {
        DeskAction::Shortcut0 => 0,
        DeskAction::Shortcut1 => 1,
        DeskAction::Shortcut2 => 2,
        DeskAction::Shortcut3 => 3,
        DeskAction::Shortcut4 => 4,
        DeskAction::Shortcut5 => 5,
        DeskAction::Shortcut6 => 6,
        DeskAction::Shortcut7 => 7,
        DeskAction::Shortcut8 => 8,
        DeskAction::Shortcut9 => 9,
        _ => return None,
    })
}

/// `ZONE_KEYS`: 1 to 5, Shift 1 to 5, 6 and 7 the Extra Monster Zones, 0 the Field Zone.
fn zone_key(action: DeskAction) -> Option<(ZoneKind, i32)> {
    Some(match action {
        DeskAction::Shortcut1 => (ZoneKind::Monster, 0),
        DeskAction::Shortcut2 => (ZoneKind::Monster, 1),
        DeskAction::Shortcut3 => (ZoneKind::Monster, 2),
        DeskAction::Shortcut4 => (ZoneKind::Monster, 3),
        DeskAction::Shortcut5 => (ZoneKind::Monster, 4),
        DeskAction::ShortcutS1 => (ZoneKind::Spell, 0),
        DeskAction::ShortcutS2 => (ZoneKind::Spell, 1),
        DeskAction::ShortcutS3 => (ZoneKind::Spell, 2),
        DeskAction::ShortcutS4 => (ZoneKind::Spell, 3),
        DeskAction::ShortcutS5 => (ZoneKind::Spell, 4),
        DeskAction::Shortcut6 => (ZoneKind::Emz, 0),
        DeskAction::Shortcut7 => (ZoneKind::Emz, 1),
        DeskAction::Shortcut0 => (ZoneKind::Field, 0),
        _ => return None,
    })
}

/// The place in a question's list of a zone pressed on the table: an Extra Monster Zone is either seat's.
fn zone_at(among: &[Zone], z: Zone) -> Option<usize> {
    among.iter().position(|a| a.kind == z.kind && a.index == z.index && (a.kind == ZoneKind::Emz || a.seat == z.seat))
}

impl Duels {
    // ---- the table's Shortcuts ----------------------------------------------------------------------------------------------

    /// `shortcuts()`: the written effects at the duel in play, the engine's state folded from its log once a turn of it. None
    /// over a replay; at a networked table they are listed, and refused in words.
    pub fn shortcuts(&self) -> Option<Rc<Shortcuts>> {
        let (turn, of) = (self.turn(), self.effects.revision());
        let mut memo = self.choice.memo.borrow_mut();
        if let Some((_, _, now)) = memo.as_ref().filter(|(t, r, _)| (*t, *r) == (turn, of)) {
            return now.clone();
        }
        let game = self.shown().filter(|_| self.replay.is_none() && !self.spectating());
        let now = self
            .effects
            .written()
            .zip(game)
            .map(|(base, game)| Rc::new(Shortcuts { networked: self.networked(), ..base.at(game) }));
        *memo = Some((turn, of, now.clone()));
        now
    }

    /// `defaultVerb(uid)`: what a default gesture runs on a card: its Shortcut where the card plays itself.
    pub fn default_verb(&self, app: &App, uid: i32, seat: i32) -> DuelVerb {
        let Some(s) = self.state() else { return DuelVerb::Target };
        let pool = self.pool(app);
        if !self.shows(app, uid) {
            return verbs::default_to(s, seat, uid, &pool, self.reads(app, uid));
        }
        // A card that plays itself says so by what its default gesture does, so only one the table's eyes see does.
        if !app.settings().duel.auto_effects || !self.sees(app, uid) {
            return verbs::default_verb(s, seat, uid, &pool);
        }
        let trust = self.effects.trust();
        let plays = |code: i32| trust.plays_itself(code);
        verbs::default_with(s, seat, uid, &pool, self.shortcuts().as_deref(), Some(&plays))
    }

    /// The written effects as the verbs of a card read them: none for a card the table's eyes do not see, since that there is
    /// something written for it would say what it is.
    pub fn offers(&self, app: &App, uid: i32) -> Option<Rc<Shortcuts>> {
        if self.sees(app, uid) { self.shortcuts() } else { None }
    }

    /// `writtenLink(s)`: some link of the chain was made by a Shortcut, so it may resolve as written.
    pub fn written_link(&self, s: &Rc<DuelState>) -> bool {
        let links = 1..=index(s.chain.len());
        self.shortcuts().is_some_and(|sc| links.into_iter().any(|link| sc.written(s, link)))
    }

    /// `options(uid)`: a card's Shortcuts for the seat acting on it, legal or greyed with their rule.
    pub fn options(&self, uid: i32) -> Rc<Vec<ShortcutOption>> {
        let (Some(sc), Some(s)) = (self.shortcuts(), self.state()) else { return Rc::default() };
        let seat = self.seat_for(uid);
        let of = (self.turn(), self.effects.revision(), uid, seat);
        let mut kept = self.choice.options.borrow_mut();
        if let Some((_, options)) = kept.as_ref().filter(|(asked, _)| *asked == of) {
            return options.clone();
        }
        let options = Rc::new(sc.options(s, seat, uid));
        *kept = Some((of, options.clone()));
        options
    }

    /// The question standing.
    pub fn choosing(&self) -> Option<&Choosing> {
        self.choice.open.as_ref()
    }

    /// `use(uid, effect)`: a card's Shortcut used, `effect` by its id or its name, or asked which.
    pub fn use_shortcut(&mut self, app: &App, uid: i32, effect: Option<&str>) -> bool {
        if !self.sees(app, uid) {
            self.problem = Some(UNSEEN.to_string());
            return false;
        }
        let seat = self.seat_for(uid);
        self.ask(app, ShortcutAsking::used(uid, seat, effect, ShortcutAnswers::default()))
    }

    /// `resolve(all)`: the chain resolved as written: its newest link, or the whole of it.
    pub fn resolve_by_shortcut(&mut self, app: &App, all: bool) -> bool {
        self.choice.resolve_strip = false;
        self.chain_menu = None;
        self.ask(app, ShortcutAsking::resolve(self.bottom, all))
    }

    /// `start(asking)`: a Shortcut asked for, by a key, a menu or a line with its answers.
    pub fn ask(&mut self, app: &App, asking: ShortcutAsking) -> bool {
        let anothers = self.choosing().is_some_and(|c| c.another).then_some(ANOTHERS);
        let none = || self.shortcuts().is_none().then_some(NONE_AT_TABLE);
        if let Some(why) = anothers.or_else(|| self.by_hand_only()).or_else(none) {
            self.problem = Some(why.to_string());
            return false;
        }
        self.show_verbs(false);
        self.chain_menu = None;
        self.attacking = None;
        self.attaching = None;
        self.advance(app, asking)
    }

    /// `askFor(q, chooser)`: a choice of `chooser`'s inside a move of the other seat's, asked in the window until it is answered
    /// or let go. What stood there of the person's own is let go.
    pub(super) fn ask_for(&mut self, question: Decision, chooser: i32) {
        self.close_choice();
        let source = match &question {
            Decision::Cards(Cards { effect, .. })
            | Decision::Zone { effect, .. }
            | Decision::Position { effect, .. }
            | Decision::YesNo { effect, .. }
            | Decision::Option { effect, .. }
            | Decision::Declare { effect, .. } => effect.as_ref().map_or(0, |e| e.uid),
            Decision::Order { .. } => 0,
        };
        // What the window reads of the use: the card whose effect asks, and the seat that answers.
        let asking = ShortcutAsking::used(source, chooser, None, ShortcutAnswers::default());
        self.choice.open = Some(Choosing { another: true, ..Choosing::new(asking, question, Vec::new(), false) });
    }

    /// What the zone just chosen inside the other seat's move answers `question` with: its card's position.
    pub(super) fn carried_to(&mut self, question: &Decision) -> Option<Vec<i32>> {
        let (put, by, chosen) = self.choice.carried.take()?;
        let Decision::Position { card, among, effect } = question else { return None };
        among.iter().position(|p| *card == put && *effect == by && *p == chosen).map(|i| vec![index(i)])
    }

    /// `moveOver()`: the other seat's move is over, and what was chosen inside it answers nothing any more.
    pub(super) fn move_over(&mut self) {
        self.choice.carried = None;
    }

    /// `answerForeign(a)`: the other seat's move answered, or its choice let go, when one of its stands.
    fn answer_another(&mut self, a: Option<&[i32]>) -> bool {
        if !self.choosing().is_some_and(|c| c.another) {
            return false;
        }
        self.choice.carried = match (self.choosing().map(|c| &c.question), self.choice.settles, a) {
            (Some(Decision::Zone { card: Some(card), effect, positions, .. }), Some(position), Some(_))
                if positions.len() > 1 =>
            {
                Some((*card, effect.clone(), position))
            }
            _ => None,
        };
        self.close_choice();
        self.answer_the_search(a.map(<[i32]>::to_vec));
        true
    }

    /// `advance(asking)`: the use run with the answers given: its next question shown, or all of it made, refused or let go.
    fn advance(&mut self, app: &App, asking: ShortcutAsking) -> bool {
        let mut asking = asking;
        loop {
            let (Some(sc), Some(s)) = (self.shortcuts(), self.state().cloned()) else {
                self.close_choice();
                self.problem = Some(NONE_AT_TABLE.to_string());
                return false;
            };
            let step = asking.run(&sc, &s, &self.pool(app), self.secret());
            match step {
                Ok(ShortcutStep::Asking { decision, asked, which }) => {
                    // The position chosen with the zone answers the position question that follows.
                    if let (Decision::Position { among, .. }, Some(chosen)) = (&*decision, self.choice.settles.take())
                        && let Some(i) = among.iter().position(|p| *p == chosen)
                    {
                        asking = asking.answer(&[index(i)]);
                        continue;
                    }
                    self.choice.open = Some(Choosing::new(asking, *decision, asked, which));
                    return true;
                }
                Ok(ShortcutStep::Done(result)) => {
                    let seat = asking.seat;
                    self.close_choice();
                    return self.commit(app, &result, seat);
                }
                Ok(ShortcutStep::Refused(why)) => {
                    self.close_choice();
                    self.problem = Some(why);
                }
                Ok(ShortcutStep::Cancelled) => self.close_choice(),
                Err(thrown) => {
                    self.close_choice();
                    self.problem = Some(thrown.what.to_string());
                }
            }
            return false;
        }
    }

    /// `close()`: the window shut, its answers let go: nothing is on the table.
    pub fn close_choice(&mut self) {
        self.choice.open = None;
        self.choice.settles = None;
    }

    /// `follow()`: the table was `was` and shows something else: the question standing goes with it, but for words said
    /// meanwhile (B614). Its answers are places in that one's lists. A choice inside the other seat's move is told so by
    /// [`Duels::poke_the_search`], and that move is made again on the table as it is.
    pub(super) fn follow_the_table(&mut self, was: Option<&DuelGame>) {
        if was.zip(self.game.as_ref()).is_some_and(|(was, now)| now.goes_on_from(was)) {
            return;
        }
        // Nor is a position chosen there the answer to a question asked here.
        self.choice.carried = None;
        if self.choice.open.is_none() {
            return;
        }
        let (Some(was), Some(now)) = (was, &self.game) else { return self.close_choice() };
        let same = now.header.id == was.header.id;
        let own = self.choosing().is_some_and(|c| !c.another);
        self.close_choice();
        if own && same {
            self.problem = Some(MOVED.to_string());
        }
    }

    /// Why a Shortcut's moves are not made here: they are made on this device's own table, as it stands now.
    pub(super) fn by_hand_only(&self) -> Option<&'static str> {
        if self.replay.is_some() {
            Some(OVER_A_REPLAY)
        } else if self.networked() {
            Some(NO_SHORTCUTS)
        } else {
            self.insert_after.is_some().then_some(BY_HAND)
        }
    }

    /// `commit(result, seat)`: the whole use made: one group, every entry tagged with the effect that made it.
    fn commit(&mut self, app: &App, r: &ShortcutResult, seat: i32) -> bool {
        let before = self.state().cloned();
        if !self.act_tagged(app, &r.actions, Some(seat), &r.tags) {
            return false;
        }
        self.problem.clone_from(&r.note);
        self.show_verbs(false);
        // The person's own use: not one of Ai's, nor one made while a combo plays.
        if self.acting.is_none() && !self.plays_out() {
            self.played(before.as_deref(), r);
        }
        true
    }

    // ---- "played by you" ------------------------------------------------------------------------------------------------------

    /// `played(before, result)`: the use just made is marked kept.
    fn played(&mut self, before: Option<&DuelState>, r: &ShortcutResult) {
        let sc = self.shortcuts();
        let Some(g) = &self.game else { return };
        let Some(first) = g.cursor.checked_sub(r.actions.len()).and_then(|i| g.entries.get(i)) else { return };
        let state = before.unwrap_or(&g.state);
        let uses = fx_trust::uses(r.tags.iter().map(Option::as_ref), |uid| {
            let card = state.card(uid).filter(|c| !c.token)?;
            Some(sc.as_ref().map_or(card.code, |sc| sc.book.canonical(card.code)))
        });
        if uses.is_empty() {
            return;
        }
        let made = Use {
            duel: g.header.id.clone(),
            action: first.action.clone(),
            tag: first.fx.clone(),
            uses: uses.clone(),
            kept: true,
        };
        self.choice.uses.push(made);
        let over = self.choice.uses.len().saturating_sub(MOST_USES);
        self.choice.uses.drain(..over);
        self.effects.play(&uses, true, self.now());
    }

    /// `settle()`: the table moved under undo or redo: each use is kept while its first entry is in play.
    pub(super) fn follow_uses(&mut self) {
        let Some(g) = &self.game else { return };
        let mut moved = Vec::new();
        for u in self.choice.uses.iter_mut().filter(|u| u.duel == g.header.id) {
            let kept = g.played().iter().any(|e| e.action == u.action && e.fx == u.tag);
            if kept != u.kept {
                u.kept = kept;
                moved.push((u.uses.clone(), kept));
            }
        }
        for (uses, kept) in moved {
            self.effects.play(&uses, kept, self.now());
        }
    }

    // ---- the answers ----------------------------------------------------------------------------------------------------------

    /// `answer(a)`: the answer to the question standing: the next is asked, or the use is made.
    pub fn answer_choice(&mut self, app: &App, a: &[i32]) -> bool {
        if self.answer_another(Some(a)) {
            return true;
        }
        let Some(next) = self.choosing().map(|c| c.asking.answer(a)) else { return false };
        self.advance(app, next)
    }

    /// `back()`: what is typed goes first, then an open pile, then the last answer, and with none left the whole use.
    pub fn choice_back(&mut self, app: &App) {
        let Some(c) = &mut self.choice.open else { return };
        if c.typed.take().is_some() {
            return;
        }
        if self.strip.is_some() {
            return self.close_strip();
        }
        if c.another {
            self.answer_another(None);
            return;
        }
        let Some(mut before) = c.asking.back() else { return self.close_choice() };
        // A position the zone's chips answered goes back with its zone: Esc takes the card out of the zone.
        if let [.., Decision::Zone { card: Some(placed), .. }, Decision::Position { card, .. }] = c.asked.as_slice()
            && placed == card
        {
            let Some(zone) = before.back() else { return self.close_choice() };
            before = zone;
        }
        self.advance(app, before);
    }

    /// `togglePick(i)`: a candidate picked, or let go. With one to pick another takes its place; with the count met, one must
    /// be let go first.
    pub fn toggle_pick(&mut self, i: i32) {
        let Some(c) = &mut self.choice.open else { return };
        let Decision::Cards(q) = &c.question else { return };
        if at(i) >= q.among.len() {
            return;
        }
        c.cursor = at(i);
        c.hint = None;
        if c.picks.contains(&i) {
            c.picks.retain(|p| *p != i);
        } else if index(c.picks.len()) < q.max {
            c.picks.push(i);
        } else if q.max == 1 {
            c.picks = vec![i];
        } else {
            c.hint = Some(format!("{}: let one go first", shortcut_window::count(&c.question, index(c.picks.len()))));
        }
    }

    /// `tableCard(uid)`: a card pressed on the table: picked when it is a candidate, else read.
    pub fn choose_card(&mut self, uid: i32) {
        let among = self.choosing().and_then(Choosing::cards).and_then(|q| q.among.iter().position(|u| *u == uid));
        match among {
            Some(i) => self.toggle_pick(index(i)),
            None => self.inspected = Some(uid),
        }
    }

    /// `tableZone(z)`: a zone pressed on the table: the answer, when it is one the question offers.
    pub fn choose_zone(&mut self, app: &App, z: Zone) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        let Decision::Zone { among, closed, .. } = &c.question else { return false };
        if let Some(i) = zone_at(among, z) {
            return self.place_in(app, i);
        }
        let why = closed.iter().find(|(shut, _)| shut.kind == z.kind && shut.index == z.index);
        c.hint = Some(why.map_or_else(|| "Not a zone this can take".to_string(), |(_, why)| why.clone()));
        false
    }

    /// `placeIn(i)`: the card being placed put in one of the question's zones, in the position chosen.
    pub fn place_in(&mut self, app: &App, i: usize) -> bool {
        let Some(c) = &self.choice.open else { return false };
        if !matches!(&c.question, Decision::Zone { among, .. } if i < among.len()) {
            return false;
        }
        self.choice.settles = c.position;
        self.answer_choice(app, &[index(i)])
    }

    /// `tablePile(seat, kind)`: a pile pressed on the table: laid open when it holds a candidate.
    pub fn choose_pile(&mut self, seat: i32, kind: PileKind) -> bool {
        let Some((q, s)) = self.choosing().and_then(Choosing::cards).zip(self.state()) else { return false };
        let in_it = |u: &i32| matches!(s.place_of(*u), Some(Place::Pile(p)) if p.seat == seat && p.kind == kind);
        if matches!(kind, PileKind::Deck | PileKind::Hand) || !q.among.iter().any(in_it) {
            return false;
        }
        self.open_pile(seat, kind);
        true
    }

    /// `hoverZone(z)`: the pointer over a lit zone: the one Enter takes. Whether that is another than it was.
    pub fn hover_zone(&mut self, z: Option<Zone>) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        let Decision::Zone { among, .. } = &c.question else { return false };
        let Some(i) = z.and_then(|z| zone_at(among, z)).filter(|i| *i != c.cursor) else { return false };
        c.cursor = i;
        true
    }

    /// `confirm()`: Enter: the answer the window holds, said on its chip.
    pub fn confirm_choice(&mut self, app: &App) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        let row = index(c.cursor.min(c.size().saturating_sub(1)));
        let answer = match &c.question {
            Decision::Cards(q) => {
                if let Some(why) = shortcut_window::waiting(q, index(c.picks.len())) {
                    c.hint = Some(why);
                    return false;
                }
                c.picks.clone()
            }
            Decision::Zone { .. } => return self.place_in(app, at(row)),
            Decision::Position { among, .. } => {
                let chosen = c.position.and_then(|p| among.iter().position(|a| *a == p));
                vec![index(chosen.unwrap_or(0))]
            }
            Decision::YesNo { .. } => vec![1],
            Decision::Option { .. } => vec![row],
            Decision::Order { .. } => c.order.clone(),
            // A name's own field answers for its rows.
            Decision::Declare { .. } if c.declares_name() => return false,
            Decision::Declare { among, .. } => match shortcut_window::declared(among, c.typed.as_deref(), c.cursor) {
                Some(i) => vec![index(i)],
                None => return false,
            },
        };
        self.answer_choice(app, &answer)
    }

    /// `cyclePosition()`: Attack, Defense, Set and round again, among those allowed.
    fn cycle_position(&mut self) {
        let Some(c) = &mut self.choice.open else { return };
        let Some(allowed) = c.allowed().filter(|a| !a.is_empty()) else { return };
        let next = c.position.and_then(|p| allowed.iter().position(|a| *a == p)).map_or(0, |i| i + 1);
        c.position = Some(allowed[next % allowed.len()]);
    }

    /// `choosePosition(p)`: that position where it is allowed, the reason said where it is not. Asked alone, it is the answer.
    pub fn choose_position(&mut self, app: &App, p: CardPosition) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        let Some(allowed) = c.allowed() else { return false };
        if !allowed.contains(&p) {
            let chips = shortcut_window::chips(allowed, false);
            c.hint = chips.iter().find(|chip| chip.position == p).and_then(|chip| chip.why).map(str::to_string);
            return false;
        }
        c.position = Some(p);
        c.hint = None;
        if matches!(c.question, Decision::Position { .. }) { self.confirm_choice(app) } else { true }
    }

    /// `moveOrder(by)`: the trigger the keys stand on moved earlier or later.
    pub fn move_order(&mut self, by: i32) {
        let Some(c) = &mut self.choice.open else { return };
        let Some(last) = c.order.len().checked_sub(1) else { return };
        let from = c.cursor.min(last);
        let to = from.saturating_add_signed(isize::try_from(by).unwrap_or(0)).min(last);
        if from == to {
            return;
        }
        let trigger = c.order.remove(from);
        c.order.insert(to, trigger);
        c.cursor = to;
    }

    /// The keys put on a row, or a candidate.
    pub fn stand_on(&mut self, i: usize) {
        if let Some(c) = &mut self.choice.open {
            c.cursor = i;
        }
    }

    // ---- whose eyes -------------------------------------------------------------------------------------------------------------

    /// Whether the window may name a card (`nameFor`'s rule): the eyes at the table's screen see it, or it is in the Deck or
    /// Extra Deck of the seat that chooses and that seat is one of them, as a search shows it. Whoever chooses may have
    /// seen more than whoever is looking.
    pub fn names_it(&self, app: &App, uid: i32, seat: i32) -> bool {
        let Some(s) = self.state() else { return false };
        let viewers = self.viewers(app);
        if viewers.iter().any(|v| DuelSight::sees(s, uid, Some(*v))) {
            return true;
        }
        let own = s.card(uid).is_some_and(|c| c.owner == seat)
            && matches!(s.place_of(uid), Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra));
        own && viewers.contains(&seat)
    }

    /// `nameFor(uid, seat)`: a card's name where it may be said, else where it is.
    pub fn choice_name(&self, app: &App, uid: Option<i32>, seat: i32) -> String {
        let Some((s, card)) = self.state().and_then(|s| Some((s, s.card(uid?)?))) else { return "it".to_string() };
        if self.names_it(app, card.uid, seat) {
            return verbs::name_of(&self.pool(app), card);
        }
        let place = shortcut_window::coord(s, card.uid, seat, self.secret());
        place.map_or_else(|| "a card".to_string(), |place| format!("the card in {place}"))
    }

    /// A question as its words may read it: the cards the screen's eyes may not name are none it knows.
    pub fn told(&self, app: &App, question: &Decision, seat: i32) -> Decision {
        let veiled = |uid: i32| if self.names_it(app, uid, seat) { uid } else { 0 };
        match question {
            Decision::Zone { among, card, positions, effect, closed } => Decision::Zone {
                among: among.clone(),
                card: card.map(veiled).filter(|u| *u != 0),
                positions: positions.clone(),
                effect: effect.clone(),
                closed: closed.clone(),
            },
            Decision::Position { card, among, effect } => {
                Decision::Position { card: veiled(*card), among: among.clone(), effect: effect.clone() }
            }
            Decision::Cards(c) => {
                Decision::Cards(Cards { among: c.among.iter().map(|u| veiled(*u)).collect(), ..c.clone() })
            }
            // These name the card whose effect waits, in words of the engine's own.
            Decision::YesNo { effect: Some(of), by, .. } if !self.names_it(app, of.uid, seat) => {
                let why = format!("Use {}?", self.unnamed_effect(app, of.uid, seat));
                Decision::YesNo { why, effect: Some(of.clone()), by: *by }
            }
            Decision::Order { triggers, labels, by } => {
                let label = |(t, label): (&Pending, &String)| {
                    if self.names_it(app, t.uid, seat) { label.clone() } else { self.unnamed_effect(app, t.uid, seat) }
                };
                let labels = triggers.iter().zip(labels).map(label).collect();
                Decision::Order { triggers: triggers.clone(), labels, by: *by }
            }
            other => other.clone(),
        }
    }

    /// An effect of a card that may not be named, by where the card is.
    fn unnamed_effect(&self, app: &App, uid: i32, seat: i32) -> String {
        format!("an effect of {}", self.choice_name(app, Some(uid), seat))
    }

    // ---- typed ------------------------------------------------------------------------------------------------------------------

    /// `type(text)`: a letter typed at the window that is no key of the question: its field opens holding it.
    pub fn type_in_choice(&mut self, text: &str) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        c.typed.get_or_insert_default().push_str(text);
        true
    }

    /// What stands in the window's field now.
    pub fn write_in_choice(&mut self, text: &str) {
        if let Some(c) = &mut self.choice.open {
            c.typed = Some(text.to_string());
            if c.declares_name() {
                c.cursor = 0;
            }
        }
    }

    /// `typedAnswer(text)`: an answer typed: a coordinate, a label or its number, yes or no, a position. The hint says so when
    /// it is none offered.
    pub fn typed_answer(&mut self, app: &App, text: &str) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        c.typed = None;
        let w = kotlin::trim(text);
        if w.is_empty() {
            return false;
        }
        let ok = self.answered_by(app, w);
        // What was answered may have left another question standing: the word is about this one.
        if !ok && let Some(c) = &mut self.choice.open {
            c.hint = Some(format!("\u{201c}{w}\u{201d} is not one of these"));
        }
        ok
    }

    fn answered_by(&mut self, app: &App, said: &str) -> bool {
        let (Some(c), Some(s)) = (&self.choice.open, self.state().cloned()) else { return false };
        let seat = c.asking.seat;
        let is = |offered: &str| kotlin::equals_ignore_case(offered, said);
        let one = |list: &[String]| list.iter().position(|o| is(o)).map(index);
        match &c.question {
            Decision::Cards(q) => {
                let pool = self.pool(app);
                let found = q.among.iter().position(|u| {
                    shortcut_window::coord(&s, *u, seat, self.secret()).is_some_and(|at| is(&at))
                        // Any candidate's name would tell which face-down card is which.
                        || (self.names_it(app, *u, c.chooser())
                            && s.card(*u).is_some_and(|card| is(&verbs::name_of(&pool, card))))
                });
                let Some(i) = found else { return false };
                self.toggle_pick(index(i));
                true
            }
            Decision::Zone { among, .. } => {
                let at =
                    among.iter().position(|z| notation::slot_coord(&Place::Zone(*z), seat).is_some_and(|at| is(&at)));
                at.is_some_and(|i| self.place_in(app, i))
            }
            Decision::Option { among, .. } => {
                let numbered =
                    kotlin::to_int_or_null(said).map(|n| n.saturating_sub(1)).filter(|i| at(*i) < among.len());
                let lower = kotlin::lowercase(said);
                let named = |o: &String| is(o) || kotlin::lowercase(o).starts_with(&lower);
                let picked = numbered.or_else(|| among.iter().position(named).map(index));
                picked.is_some_and(|i| self.answer_choice(app, &[i]))
            }
            Decision::YesNo { .. } => match kotlin::lowercase(said).as_str() {
                "yes" | "y" | "use" => self.answer_choice(app, &[1]),
                "no" | "n" | "skip" => self.answer_choice(app, &[0]),
                _ => false,
            },
            Decision::Position { .. } => position_of(said).is_some_and(|p| self.choose_position(app, p)),
            Decision::Declare { among, .. } => {
                let picked = one(among).filter(|i| self.may_declare(app, at(*i)));
                picked.is_some_and(|i| self.answer_choice(app, &[i]))
            }
            Decision::Order { .. } => false,
        }
    }

    // ---- a declaration ------------------------------------------------------------------------------------------------------------

    /// Whether a name of a declaration's own list is one the screen's eyes have seen, or no card's.
    fn may_declare(&self, app: &App, i: usize) -> bool {
        let (Some(c), Some(s)) = (self.choosing(), self.state()) else { return false };
        let Decision::Declare { kind: DeclareKind::Name, among, .. } = &c.question else { return true };
        if self.viewers(app).contains(&c.asking.seat) {
            return true;
        }
        let pool = self.pool(app);
        let Some(name) = among.get(i) else { return false };
        s.cards.values().any(|card| self.sees(app, card.uid) && verbs::name_of(&pool, card) == *name)
    }

    /// The rows a declared name is chosen from: the names seen first, then any card of the pool, a few of each.
    pub fn declared(&self, app: &App) -> Rc<Vec<Declared>> {
        let Some(c) = self.choosing() else { return Rc::default() };
        let Decision::Declare { among, open, .. } = &c.question else { return Rc::default() };
        let query = c.typed.clone().unwrap_or_default();
        let mut kept = c.declared.borrow_mut();
        if let Some((_, rows)) = kept.as_ref().filter(|(of, _)| *of == query) {
            return rows.clone();
        }
        let blank = kotlin::is_blank(&query);
        let seen: Vec<Declared> = (0..among.len())
            .filter(|i| (blank || kotlin::contains_ignore_case(&among[*i], &query)) && self.may_declare(app, *i))
            .map(|i| Declared { name: among[i].clone(), kind: "Seen".into(), index: Some(index(i)), code: None })
            .collect();
        let mut rows = seen.clone();
        if *open && !blank {
            let found = app.builder.cards.search(&query, &CardFilter::NONE, SearchScope::Names, FOUND, || false);
            let other =
                found.cards.iter().filter(|c| !seen.iter().any(|r| kotlin::equals_ignore_case(&r.name, &c.name)));
            let pool: Vec<Declared> = other
                .map(|card| Declared {
                    name: card.name.clone(),
                    kind: kind_of(&card.frame_type, card.level),
                    index: None,
                    code: Some(card.id.0),
                })
                .collect();
            if !pool.is_empty() {
                rows.truncate(DECLARED_SEEN);
                let room = DECLARED - rows.len();
                rows.extend(pool.into_iter().take(room));
            }
        }
        rows.truncate(DECLARED);
        let rows = Rc::new(rows);
        *kept = Some((query, rows.clone()));
        rows
    }

    /// A row of a declaration chosen (`choose(r)`).
    pub fn declare(&mut self, app: &App, row: usize) -> bool {
        let Some(row) = self.declared(app).get(row).cloned() else { return false };
        if let Some(code) = row.code {
            // The engine's list of names holds no other card, so for the other seat's move that is none of them.
            if self.answer_another(None) {
                return true;
            }
            let Some(next) = self.choosing().map(|c| c.asking.named(code)) else { return false };
            return self.advance(app, next);
        }
        row.index.is_some_and(|i| self.answer_choice(app, &[i]))
    }

    /// The arrows in a declaration's field: a row down, or up.
    pub(super) fn walk_declared(&mut self, app: &App, down: bool) {
        let last = self.declared(app).len().saturating_sub(1);
        if let Some(c) = &mut self.choice.open {
            c.cursor = if down { (c.cursor + 1).min(last) } else { c.cursor.saturating_sub(1) };
        }
    }

    // ---- the keys -----------------------------------------------------------------------------------------------------------------

    /// `key(action)`: one of the window's keys while it is open. False when it means nothing to the question.
    pub fn choice_key(&mut self, app: &App, action: DeskAction) -> bool {
        let Some(s) = self.state().cloned() else { return false };
        let Some(c) = &mut self.choice.open else {
            return false;
        };
        match action {
            DeskAction::ShortcutConfirm => {
                self.confirm_choice(app);
            }
            DeskAction::ShortcutToggle => match &c.question {
                Decision::Cards(_) => {
                    let on = index(c.cursor);
                    self.toggle_pick(on);
                }
                Decision::Zone { .. } | Decision::Position { .. } => self.cycle_position(),
                _ => return false,
            },
            DeskAction::ShortcutLeft | DeskAction::ShortcutUp => walk(c, &s, false),
            DeskAction::ShortcutRight | DeskAction::ShortcutDown => walk(c, &s, true),
            DeskAction::ShortcutEarlier => self.move_order(-1),
            DeskAction::ShortcutLater => self.move_order(1),
            DeskAction::ShortcutNextPlace => next_place(c, &s),
            DeskAction::ShortcutAttack => return self.letter_or(app, "a", CardPosition::FaceUpAtk),
            DeskAction::ShortcutDefense => return self.letter_or(app, "d", CardPosition::FaceUpDef),
            DeskAction::ShortcutSet => return self.letter_or(app, "e", CardPosition::FaceDownDef),
            DeskAction::ShortcutYes | DeskAction::ShortcutNo => {
                let yes = action == DeskAction::ShortcutYes;
                return if matches!(c.question, Decision::YesNo { .. }) {
                    self.answer_choice(app, &[i32::from(yes)])
                } else {
                    self.type_in_choice(if yes { "y" } else { "n" })
                };
            }
            DeskAction::ShortcutType => {
                c.typed.get_or_insert_default();
            }
            _ => return self.numbered(app, &s, action),
        }
        true
    }

    /// The number keys: a zone where a zone is asked, else a card or a row.
    fn numbered(&mut self, app: &App, s: &DuelState, action: DeskAction) -> bool {
        let Some(c) = &mut self.choice.open else { return false };
        if let Decision::Zone { among, .. } = &c.question {
            let Some((kind, zone)) = zone_key(action) else { return false };
            let Some(i) = shortcut_window::zone_for(among, kind, zone) else {
                c.hint = Some("That zone is not one it can take".to_string());
                return false;
            };
            return self.place_in(app, i);
        }
        let Some(digit) = digit(action) else { return false };
        // Counted from one; a nought is no row's.
        let row = |n: usize| digit.checked_sub(1).filter(|i| *i < n);
        let answer = match &c.question {
            Decision::Cards(_) => {
                let Some(i) = row(usize::MAX).and_then(|i| c.walk_order(s).get(i).copied()) else { return false };
                self.toggle_pick(index(i));
                return true;
            }
            Decision::Order { triggers, .. } => {
                let Some(i) = row(triggers.len()) else { return false };
                c.cursor = i;
                return true;
            }
            Decision::Declare { kind: DeclareKind::Level, among, .. } => {
                let level = if digit == 0 { 10 } else { digit }.to_string();
                among.iter().position(|a| *a == level)
            }
            Decision::Option { among, .. } | Decision::Declare { among, .. } => row(among.len()),
            Decision::YesNo { .. } => (digit == 1).then_some(1),
            Decision::Zone { .. } | Decision::Position { .. } => None,
        };
        answer.is_some_and(|i| self.answer_choice(app, &[index(i)]))
    }

    /// `letterOr`: a letter the question has a use for, else typed.
    fn letter_or(&mut self, app: &App, letter: &str, position: CardPosition) -> bool {
        if self.choosing().is_some_and(|c| c.allowed().is_some()) {
            self.choose_position(app, position)
        } else {
            self.type_in_choice(letter)
        }
    }
}

/// The arrows: a card choice's candidates place by place and round again, any other question's rows to their ends.
fn walk(c: &mut Choosing, s: &DuelState, on: bool) {
    let n = c.size();
    if n == 0 {
        return;
    }
    if c.cards().is_none() {
        c.cursor = if on { (c.cursor + 1).min(n - 1) } else { c.cursor.saturating_sub(1) };
        return;
    }
    let order = c.walk_order(s);
    let Some(last) = order.len().checked_sub(1) else { return };
    let from = order.iter().position(|i| *i == c.cursor).unwrap_or(0);
    c.cursor = order[if on { (from + 1) % order.len() } else { from.checked_sub(1).unwrap_or(last) }];
}

/// Tab: the first candidate of the strip's next place.
fn next_place(c: &mut Choosing, s: &DuelState) {
    let Some(q) = c.cards() else { return };
    let groups: Vec<_> =
        shortcut_window::groups(q, s, c.chooser()).into_iter().filter(|g| !g.indices.is_empty()).collect();
    if groups.is_empty() {
        return;
    }
    let next = groups.iter().position(|g| g.indices.contains(&c.cursor)).map_or(0, |i| i + 1);
    c.cursor = groups[next % groups.len()].indices[0];
}

/// What a card of the pool is, beside its name: "Effect · Level 4".
fn kind_of(frame: &str, level: Option<i32>) -> String {
    let first = frame.split('_').next().unwrap_or_default();
    let mut letters = first.chars();
    let frame = letters.next().map(|c| kotlin::uppercase(&c.to_string()) + letters.as_str()).unwrap_or_default();
    level.map_or(frame.clone(), |level| format!("{frame} \u{b7} Level {level}"))
}
