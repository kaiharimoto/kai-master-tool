//! `core/duel/net/DuelHost.kt`: the host's side of a networked duel. What a guest's moves come to on the real table
//! ([`resolve`]), a move made at a table whose other seat may be asked to respond ([`act`]), the log's lines as one seat saw
//! them ([`lines`]), and all a guest is sent after a change ([`update`]).
//!
//! A guest names cards by the refs its view gave it, and anything it was never shown is refused.
//!
//! Parity lanes: `duel-host`, `duel-table`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::{Acted, DuelGame, SeatSetup};
use crate::duel::provenance::Provenance;
use crate::duel::reach::DuelReach;
use crate::duel::rules::{self, Outcome};
use crate::duel::shortcuts::NO_SHORTCUTS;
use crate::duel::state::{DuelState, PileKind, ResponseWindow};
use crate::duel::text::words::{self, seat_name};
use crate::duel::verbs::DuelCatalog;
use crate::duel::view::{DuelSight, DuelView};
use crate::duel::word::Word;
use crate::kotlin;

use super::duel_mirror;
use super::duel_wire::{self, Hello, Line, PROTO, Update};

/// `DuelHost.act`'s settings, each as Kotlin's default.
#[derive(Default)]
pub struct How<'a> {
    /// `windows`: what each seat is asked about, by seat; an absent one is off.
    pub windows: [Option<&'a str>; 2],
    /// `force`: past a window of the mover's own.
    pub force: bool,
    /// `at`.
    pub at: i64,
    /// `by`.
    pub by: Option<&'a Provenance>,
    /// `fx`: the engine's tags.
    pub fx: &'a [Option<FxTag>],
    /// `engine`: a move the engine made at a table on this computer; elsewhere its tags are refused.
    pub engine: bool,
    /// `aside`: the shuffle after a look: no move of the turn's, so it waits on no window, answers none and opens none.
    pub aside: bool,
}

/// `DuelHost.looked(game)`: whether the newest move is the shuffle that ends the host's look through their own Deck: a take-back
/// passes over it, and the Deck is shuffled again after, so the order seen never comes back.
#[must_use]
pub fn looked(game: &DuelGame) -> bool {
    let talk = |a: &DuelAction| DuelGame::is_talk(a);
    let mut back = game.entries.get(game.floor..game.cursor).unwrap_or_default().iter().rev().map(|e| &e.action);
    let Some(DuelAction::Shuffle(end)) = back.find(|a| !talk(a)) else { return false };
    let said = |a: &DuelAction| matches!(a, DuelAction::Note(n) if n.text == LOOKS && n.seat == Some(end.seat));
    end.pile == PileKind::Deck && back.take_while(|a| talk(a)).any(said)
}

fn refused(game: &DuelGame, why: String) -> Acted {
    Acted { game: game.clone(), problem: Some(why) }
}

/// `DuelHost.act(…)`: the moves of `seat` committed, with a window opened for the other where its setting asks.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn act(game: &DuelGame, seat: i32, actions: &[DuelAction], how: &How<'_>) -> Result<Acted, Thrown> {
    if !how.engine && how.fx.iter().any(Option::is_some) {
        return Ok(refused(game, NO_SHORTCUTS.to_string()));
    }
    let table_moves = !how.aside && actions.iter().any(|a| !a.social() && !matches!(a, DuelAction::Answer(_)));
    let window = game.state.window.as_ref();
    if let Some(w) = window.filter(|w| w.opener == seat && table_moves && !how.force) {
        let who = seat_name(&game.state, w.responder);
        return Ok(refused(game, format!("Waiting for {who} to respond or pass")));
    }
    let r = game.act(actions, Some(seat), how.at, false, how.by, if how.engine { how.fx } else { &[] })?;
    if r.problem.is_some() {
        return Ok(r);
    }
    let mut s: DuelState = (*r.game.state).clone();
    if window.is_some_and(|w| w.responder == seat && table_moves) {
        s.window = None;
    }
    let other = 1_i32.wrapping_sub(seat);
    let setting = usize::try_from(other).ok().and_then(|i| how.windows.get(i).copied().flatten());
    if !how.aside && !s.solo && duel_wire::opens(actions, setting.unwrap_or(duel_wire::OFF)) {
        s.window = Some(ResponseWindow {
            opener: seat,
            responder: other,
            entry: i32::try_from(r.game.cursor).expect("a log").wrapping_sub(1),
            what: actions.iter().find(|a| !a.social()).map(DuelAction::kotlin_name).unwrap_or_default(),
        });
    }
    let state = Rc::new(s);
    state.made_from(&r.game.state);
    Ok(Acted { game: DuelGame { state, ..r.game }, problem: None })
}

/// `DuelHost.lines(game, from, seat, catalog)`: the log from entry `from`, in words, as `seat` saw it.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn lines(game: &DuelGame, from: usize, seat: Option<i32>, catalog: &dyn DuelCatalog) -> Result<Vec<Line>, Thrown> {
    if from >= game.cursor {
        return Ok(Vec::new());
    }
    let book = ScriptBook::empty();
    let mut s = game.state_at(from)?;
    let mut out = Vec::with_capacity(game.cursor - from);
    for e in &game.entries[from..game.cursor] {
        let after = match rules::apply(&s, &e.action, e.seat)? {
            Outcome::Ok(next) => next,
            Outcome::Refused(_) => s.clone(),
        };
        out.push(Line {
            i: e.i,
            text: words::say(&s, &after, e, seat, catalog, &book)?,
            seat: e.seat,
            chat: matches!(e.action, DuelAction::Chat(_)),
            turn: after.turn,
            at: e.at,
        });
        s = after;
    }
    Ok(out)
}

/// `NOT_YOUR_LP`: another seat setting this seat's life points outright.
const NOT_YOUR_LP: &str = "Only your own life points are set outright: change theirs by an amount";
/// `MAX_ACTIONS`: the most moves one intent from another seat carries.
const MAX_ACTIONS: usize = 400;
/// `MAX_TEXT`: the longest words a move from another seat carries.
pub const MAX_TEXT: usize = 500;
/// `LOOKS`: what the log says when the host lays their own Deck open: only their screen shows it (a guest is sent its backs).
pub const LOOKS: &str = "looks through their Deck";
/// `MAX_MAIN`: the largest Main Deck a table deals.
const MAX_MAIN: usize = 200;
/// `MAX_EXTRA`.
const MAX_EXTRA: usize = 100;
/// `MAX_SIDE`.
const MAX_SIDE: usize = 100;
/// `MAX_NAME`: the longest name a guest gives itself or its deck.
const MAX_NAME: usize = 60;

/// `DuelHost.tooLarge(main, extra, side)`: why a deck of these sizes is too large for a table.
#[must_use]
pub fn too_large(main: usize, extra: usize, side: usize) -> Option<String> {
    (main > MAX_MAIN || extra > MAX_EXTRA || side > MAX_SIDE).then(|| {
        format!(
            "That deck is too large for the table: at most {MAX_MAIN} Main Deck, {MAX_EXTRA} Extra Deck and {MAX_SIDE} Side Deck cards."
        )
    })
}

/// `DuelHost.clip(text, max)`: cut to `max` characters as Kotlin counts them, never through the middle of one.
#[must_use]
pub fn clip(text: &str, max: usize) -> String {
    let mut left = max;
    let fits = |c: &char| {
        let fits = c.len_utf16() <= left;
        left = if fits { left - c.len_utf16() } else { 0 };
        fits
    };
    text.chars().take_while(fits).collect()
}

fn cut(text: &str) -> String {
    clip(text, MAX_TEXT)
}

fn cut_word(word: &Word) -> Word {
    if kotlin::length(word) <= MAX_TEXT { word.clone() } else { Word::from(cut(word)) }
}

/// A guest's moves being read against the table: its first problem ends the reading.
struct Resolver<'a> {
    s: &'a DuelState,
    seat: i32,
    secret: i64,
    by_veil: Option<HashMap<i32, i32>>,
    problem: Option<String>,
}

impl Resolver<'_> {
    fn refuse(&mut self, why: &str) {
        if self.problem.is_none() {
            self.problem = Some(why.to_string());
        }
    }

    fn veiled(&mut self, reference: i32) -> Option<i32> {
        let (s, secret) = (self.s, self.secret);
        let by_veil = self.by_veil.get_or_insert_with(|| {
            let epochs: HashMap<i32, i32> = s.epoch.0.iter().copied().collect();
            let veil = |uid: i32| DuelView::veil(secret, uid, epochs.get(&uid).copied().unwrap_or(0));
            s.cards.uids().iter().map(|uid| (veil(*uid), *uid)).collect()
        });
        by_veil.get(&reference).copied()
    }

    /// The card a ref names, or the ref itself once there is a problem.
    fn uid(&mut self, reference: i32) -> i32 {
        if self.problem.is_some() {
            return reference;
        }
        if let Some((seat, i)) = duel_mirror::deck_of(reference) {
            let held = self.s.seat(seat).ok().and_then(|x| x.deck.get(usize::try_from(i).ok()?).copied());
            if held.is_none() {
                self.refuse("That card is no longer in the deck");
            }
            return held.unwrap_or(reference);
        }
        if reference > 0 {
            if !self.s.cards.contains(reference) {
                self.refuse("No such card");
            } else if !DuelSight::sees(self.s, reference, Some(self.seat)) {
                self.refuse("That card is not one you can see");
            }
            return reference;
        }
        let held = self.veiled(reference);
        if held.is_none() {
            self.refuse("That card has moved out of reach");
        }
        held.unwrap_or(reference)
    }

    fn one(&mut self, reference: Option<i32>) -> Option<i32> {
        reference.map(|r| self.uid(r))
    }

    /// A list of cards names each once at most: one longer than the table's cards only repeats itself into the log.
    fn refs(&mut self, list: &[i32]) -> Vec<i32> {
        if list.len() > self.s.cards.len() {
            self.refuse("That names more cards than the table holds");
            return list.to_vec();
        }
        list.iter().map(|r| self.uid(*r)).collect()
    }

    fn place(&mut self, p: Place) -> Place {
        match p {
            Place::Under(u) => Place::Under(action::Under { host: self.uid(u.host), ..u }),
            other => other,
        }
    }

    /// Held to what a seat may do to a card it cannot see.
    fn reach(&mut self, a: DuelAction) -> DuelAction {
        if let Some(why) = DuelReach::refusal(self.s, self.seat, &a) {
            self.refuse(why);
        }
        a
    }

    /// `a` as this seat's own, its refs read; `active` the turn player through the batch.
    #[allow(clippy::too_many_lines)]
    fn read(&mut self, a: &DuelAction, active: &mut i32) -> DuelAction {
        use DuelAction as A;
        let seat = self.seat;
        match a.clone() {
            A::Move(m) => {
                let moved =
                    action::Move { uid: self.uid(m.uid), to: self.place(m.to), how: m.how.as_ref().map(cut_word), ..m };
                self.reach(A::Move(moved))
            }
            A::Position(p) => {
                let turned = action::Position { uid: self.uid(p.uid), ..p };
                self.reach(A::Position(turned))
            }
            A::Counter(c) => A::Counter(action::Counter { uid: self.uid(c.uid), kind: cut(&c.kind), ..c }),
            A::ChainAdd(c) => {
                let link = action::ChainAdd {
                    seat,
                    uid: self.one(c.uid),
                    note: cut_word(&c.note),
                    targets: self.refs(&c.targets),
                };
                self.reach(A::ChainAdd(link))
            }
            A::Target(t) => {
                let aimed = action::Target { seat, from: self.one(t.from), to: self.refs(&t.to), ..t };
                self.reach(A::Target(aimed))
            }
            // A guest reveals its own cards only: never the host's deck, hand or set cards.
            A::Reveal(r) => {
                let shown = action::Reveal { seat, uids: self.refs(&r.uids), ..r };
                self.reach(A::Reveal(shown))
            }
            A::Attack(x) => {
                let (attacker, target) = (self.uid(x.attacker), self.one(x.target));
                A::Attack(action::Attack { seat, attacker, target })
            }
            A::Keep(k) => A::Keep(action::Keep { uid: self.uid(k.uid) }),
            A::Negate(n) => A::Negate(action::Negate { seat, ..n }),
            A::Token(t) => A::Token(action::Token { seat, name: cut(&t.name), ..t }),
            // Theirs is changed by an amount, as damage is dealt; set outright it would be a duel won by typing 0.
            A::Lp(lp) => {
                if lp.set.is_some() && lp.seat != seat {
                    self.refuse(NOT_YOUR_LP);
                }
                A::Lp(lp)
            }
            A::Propose(p) => A::Propose(action::Propose { seat, ..p }),
            A::Decline(_) => A::Decline(action::Decline { seat }),
            A::Lock(l) => A::Lock(action::Lock { seat, text: cut(&l.text), until: cut(&l.until), ..l }),
            // The turn player moves the phase; the other player asks. Two End Turns must not end the host's turn too.
            turn @ (A::Phase(_) | A::EndTurn) => {
                if *active != seat {
                    self.refuse("It is not your turn: ask them to move on");
                }
                if turn == A::EndTurn && !self.s.solo {
                    *active = 1_i32.wrapping_sub(*active);
                }
                turn
            }
            A::Ping(p) => A::Ping(action::Ping { seat, kind: cut(&p.kind), uid: self.one(p.uid), ..p }),
            A::Draw(d) => A::Draw(action::Draw { seat, ..d }),
            A::Shuffle(x) => A::Shuffle(action::Shuffle { seat, ..x }),
            // The guest names a pick's pool by refs; chance is the host's.
            A::Pick(p) => A::Pick(action::Pick {
                seat,
                among: self.refs(&p.among),
                salt: 0,
                how: p.how.as_ref().map(cut_word),
                ..p
            }),
            A::Chat(c) => A::Chat(action::Chat { seat, text: cut(&c.text) }),
            A::Thinking(t) => A::Thinking(action::Thinking { seat, ..t }),
            // Only the player a window waits on answers it.
            A::Answer(x) => {
                if self.s.window.as_ref().is_some_and(|w| w.responder != seat) {
                    self.refuse("That window waits on the other player");
                }
                A::Answer(action::Answer { seat, ..x })
            }
            A::Concede(_) => A::Concede(action::Concede { seat }),
            A::Coin(c) => A::Coin(Box::new(action::Coin { seat, ..*c })),
            A::Dice(d) => A::Dice(Box::new(action::Dice { seat, ..*d })),
            A::Stow(x) => A::Stow(action::Stow { seat, ..x }),
            // The guest throws its own dice; what they read is the host's to stamp.
            A::OpeningRoll(o) => A::OpeningRoll(action::OpeningRoll {
                seat,
                values: Vec::new(),
                toss: o.toss.filter(crate::duel::dice::throw::DiceThrow::valid),
            }),
            A::GoFirst(g) => A::GoFirst(action::GoFirst { seat, ..g }),
            A::Note(n) => A::Note(action::Note { text: cut(&n.text), seat: Some(seat) }),
            unknown @ A::Unknown(_) => {
                self.refuse("That move is from another version of the duel");
                unknown
            }
            as_it_came @ (A::Unlock(_) | A::ChainResolve | A::ChainClear) => as_it_came,
        }
    }
}

/// `DuelHost.resolve(s, seat, secret, actions)`: another seat's moves with every ref turned into a card, each made that
/// seat's own.
///
/// # Errors
///
/// The first of them that names what the seat was never shown, or does what it may not, in words.
pub fn resolve(s: &DuelState, seat: i32, secret: i64, actions: &[DuelAction]) -> Result<Vec<DuelAction>, String> {
    if actions.len() > MAX_ACTIONS {
        return Err(format!("That is too many moves at once: at most {MAX_ACTIONS}"));
    }
    let mut reading = Resolver { s, seat, secret, by_veil: None, problem: None };
    let mut active = s.active;
    let out = actions.iter().map(|a| reading.read(a, &mut active)).collect();
    reading.problem.map_or(Ok(out), Err)
}

/// `DuelHost.update(game, seat, from, secret, catalog, takeBackFrom)`: everything a viewer is sent after a change; a seat,
/// or none for one who sees everything.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn update(
    game: &DuelGame,
    seat: Option<i32>,
    from: usize,
    secret: i64,
    catalog: &dyn DuelCatalog,
    take_back_from: Option<i32>,
) -> Result<Update, Thrown> {
    Ok(Update {
        cursor: i32::try_from(game.cursor).expect("a log"),
        view: DuelView::of(&game.state, seat, secret)?,
        lines: lines(game, from, seat, catalog)?,
        waiting_for: game.state.window.as_ref().map(|w| w.responder),
        take_back_from,
    })
}

/// `DuelHost.guestSeat(hello)`: the seat a guest sits at, its names cut short.
#[must_use]
pub fn guest_seat(hello: &Hello) -> SeatSetup {
    let named = |name: &str| clip(kotlin::trim(name), MAX_NAME);
    let name = Some(named(&hello.name)).filter(|n| !kotlin::is_blank(n)).unwrap_or_else(|| "Guest".to_string());
    SeatSetup {
        name,
        main: hello.main.clone(),
        extra: hello.extra.clone(),
        deck_id: None,
        deck_name: named(&hello.deck_name),
    }
}

/// `DuelHost.knows(hello, secret)`: why a guest is turned away, or none.
#[must_use]
pub fn knows(hello: &Hello, secret: i32) -> Option<String> {
    if hello.proto != PROTO {
        let theirs = hello.proto;
        Some(format!("That app speaks another version of the duel ({theirs}, this one {PROTO}). Update both."))
    } else if hello.secret != secret {
        Some("The code is not this table's.".to_string())
    } else if hello.main.is_empty() {
        Some("Bring a deck with a Main Deck.".to_string())
    } else {
        too_large(hello.main.len(), hello.extra.len(), 0)
    }
}
