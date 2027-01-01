//! `core/duel/net/DuelHost.kt`: the host's side of a networked duel. What a guest's moves come to on the real table
//! ([`resolve`]), a move made at a table whose other seat may be asked to respond ([`act`]), the log's lines as one seat saw
//! them ([`lines`]), and all a guest is sent after a change ([`update`]).
//!
//! A guest names cards by the refs its view gave it, and anything it was never shown is refused.
//!
//! Parity lanes: `duel-host`, `duel-table`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::ai::web::one_line;
use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::{Acted, DuelGame, SeatSetup};
use crate::duel::provenance::Provenance;
use crate::duel::reach::DuelReach;
use crate::duel::record::duel_results;
use crate::duel::rules::{self, Outcome};
use crate::duel::shortcuts::NO_SHORTCUTS;
use crate::duel::state::{DuelState, PileKind, ResponseWindow, ZoneKind};
use crate::duel::text::words::{self, seat_name};
use crate::duel::verbs::{self, Cancels, CardKind, DuelCatalog, DuelVerb, With, name_of};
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
    let table_moves = actions.iter().any(|a| !a.social() && !matches!(a, DuelAction::Answer(_)));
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
    if !s.solo && duel_wire::opens(actions, setting.unwrap_or(duel_wire::OFF)) {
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

/// `MOVED_ON`: what a move is refused with that was made for a table which has moved on since.
pub const MOVED_ON: &str = "The table moved on while that was on its way. Look again, and answer what stands now.";

/// `DuelHost.late(game, seat, actions, seen)`: why moves made by a seat at the table as it stood at entry `seen` are not made now,
/// or none. Over a slow line the table a guest acts on is one that was: a Pass would answer a window they never saw, and a link
/// resolved by both players at once would take the one under it too. Nor is a window answered that has closed: whoever opened it
/// has gone on. Every other move names its cards, and is held to those.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn late(
    game: &DuelGame,
    seat: i32,
    actions: &[DuelAction],
    seen: Option<i32>,
) -> Result<Option<&'static str>, Thrown> {
    let cursor = i32::try_from(game.cursor).expect("a log");
    let Some(seen) = seen.filter(|seen| *seen != cursor) else { return Ok(None) };
    let stands = game.state.window.as_ref().is_some_and(|w| w.responder == seat && w.entry < seen);
    if !stands && actions.iter().any(|a| matches!(a, DuelAction::Answer(_))) {
        return Ok(Some(MOVED_ON));
    }
    let chain = |a: &DuelAction| matches!(a, DuelAction::ChainResolve | DuelAction::ChainClear | DuelAction::Negate(_));
    if !actions.iter().any(chain) {
        return Ok(None);
    }
    let Some(at) = usize::try_from(seen).ok().filter(|at| *at <= game.cursor) else { return Ok(Some(MOVED_ON)) };
    Ok((game.state_at(at)?.chain != game.state.chain).then_some(MOVED_ON))
}

/// `DuelHost.settle(s, seat, actions, catalog)`: a seat's moves, its own top card unseen among them, as they are made with the card
/// known. A guest does not know a card of its own Deck, so it Sets one as if it were a monster, and activates one where it lies.
/// The host puts it where such a card goes; with no room there it is as they asked, which says nothing of it. What the table
/// would refuse as they asked it stays as they asked it.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn settle(
    s: &Rc<DuelState>,
    seat: i32,
    actions: Vec<DuelAction>,
    catalog: &dyn DuelCatalog,
) -> Result<Vec<DuelAction>, Thrown> {
    let (uid, sets) = match &actions[..] {
        [DuelAction::Move(m)]
            if m.how.as_ref().is_some_and(|how| **how == *"set")
                && matches!(m.to, Place::Zone(z) if z.kind == ZoneKind::Monster) =>
        {
            (m.uid, true)
        }
        [DuelAction::ChainAdd(link)] if let Some(uid) = link.uid => (uid, false),
        _ => return Ok(actions),
    };
    let own = matches!(s.place_of(uid), Some(Place::Pile(at)) if at.kind == PileKind::Deck && at.seat == seat);
    let Some(card) = s.card(uid).filter(|_| own && !DuelSight::sees(s, uid, Some(seat))) else { return Ok(actions) };
    if matches!(rules::apply(s, &actions[0], Some(seat))?, Outcome::Refused(_)) {
        return Ok(actions);
    }
    if !matches!(verbs::kind_of(card, catalog), CardKind::Spell | CardKind::Trap | CardKind::FieldSpell) {
        return Ok(actions);
    }
    let placed = verbs::actions(s, seat, uid, DuelVerb::Set, catalog, &With::default(), &mut Cancels)?;
    let [DuelAction::Move(put)] = &placed.actions[..] else { return Ok(actions) };
    if sets {
        return Ok(vec![DuelAction::Move(put.clone())]);
    }
    let faced = action::Move { pos: Some(CardPosition::FaceUpAtk), how: Some("activate".into()), ..put.clone() };
    Ok(std::iter::once(DuelAction::Move(faced)).chain(actions).collect())
}

/// Why the moves [`act`] made of another seat's message are not kept, or none: each is held to what that seat may do at the table as
/// the move before it left it, where [`resolve`] reads all of them against the table the message came to. They are read as they
/// stand in the log of `after`, every number in them.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn one_after_the_other(before: &DuelGame, after: &DuelGame, seat: i32) -> Result<Option<&'static str>, Thrown> {
    let made = after.entries.get(before.cursor..after.cursor).unwrap_or_default();
    if made.len() < 2 {
        return Ok(None);
    }
    let made: Vec<DuelAction> = made.iter().map(|e| e.action.clone()).collect();
    DuelReach::check(&before.state, seat, &made)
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
pub const MAX_ACTIONS: usize = 400;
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
pub(super) const MAX_NAME: usize = 60;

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

/// What another seat typed, as it goes into the log: cut short, and on one line, or it could go on as the table's own words.
fn cut(text: &str) -> String {
    one_line::joined(&clip(text, MAX_TEXT))
}

fn cut_word(word: &Word) -> Word {
    let own = cut(word);
    if own == **word { word.clone() } else { Word::from(own) }
}

const NOT_THERE: &str = "That card is no longer in the deck";
/// `TAKE_IT_OUT`: why a card is not used where it lies in an open Deck: shown there, its place would be told.
pub const TAKE_IT_OUT: &str = "Take that card out of your Deck first";

/// `ONE_AT_A_TIME`: why a message that names a card in an open Deck does nothing else inside that Deck: the two together would
/// tell where the card lay.
pub const ONE_AT_A_TIME: &str = "Take that card out of your Deck first, and do the rest after it";

/// Whether a Deck tells nothing now, and answers nothing.
fn silent(s: &DuelState) -> bool {
    s.before_turn_one() || duel_results::ending(s).is_some()
}

/// `DuelHost.deck(s, seat, catalog)`: what is in a seat's own Deck, for them alone while it lies open on their screen: its cards
/// by name, and of one name by passcode, so nothing of its order is in it. None before anybody has chosen who goes first, when
/// what is missing would tell their hand, and none once the duel is over.
#[must_use]
pub fn deck(s: &DuelState, seat: i32, catalog: &dyn DuelCatalog) -> Vec<i32> {
    if silent(s) {
        return Vec::new();
    }
    let Ok(held) = s.seat(seat) else { return Vec::new() };
    let cards = held.deck.iter().filter_map(|uid| s.cards.get(*uid));
    let mut cards: Vec<(String, i32)> = cards.map(|card| (name_of(catalog, card), card.code)).collect();
    cards.sort_by(|a, b| kotlin::compare(&a.0, &b.0).then(a.1.cmp(&b.1)));
    cards.into_iter().map(|(_, code)| code).collect()
}

/// Whether somebody knows where a card lies.
fn placed(s: &DuelState, uid: i32) -> bool {
    s.seen.0.iter().any(|(of, seats)| *of == uid && !seats.0.is_empty())
}

/// Whether taking a card out of a Deck would show whether it lay over or under one whose place somebody knows: one with unknown
/// cards on both sides.
fn tells_places(s: &DuelState, seat: i32) -> bool {
    let Ok(held) = s.seat(seat) else { return false };
    let known: Vec<bool> = held.deck.iter().map(|uid| placed(s, *uid)).collect();
    let unknown = |known: &bool| !known;
    match (known.iter().position(unknown), known.iter().rposition(unknown)) {
        (Some(first), Some(last)) => known[first..last].contains(&true),
        _ => false,
    }
}

/// A guest's moves being read against the table: its first problem ends the reading.
struct Resolver<'a> {
    s: &'a DuelState,
    seat: i32,
    secret: i64,
    by_veil: Option<HashMap<i32, i32>>,
    problem: Option<String>,
    /// What the guest was told is in its Deck, when it lies open there.
    deck: Option<&'a [i32]>,
    /// The cards named out of it, each by the ref that named it.
    named: Vec<(i32, i32)>,
    /// Some move of the message names one.
    names: bool,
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

    /// The copy a named card stands for, taken out of the Deck by the first Move of it: any of that name, the host's to choose.
    /// One nobody knows the place of comes first, then the lowest uid, so which it was says nothing of where it lay.
    fn take(&mut self, reference: i32) {
        let (Some((of, i)), Some(told)) = (duel_mirror::name_of(reference), self.deck) else { return };
        if self.problem.is_some() || self.named.iter().any(|(r, _)| *r == reference) {
            return;
        }
        let may = of == self.seat;
        let code = usize::try_from(i).ok().and_then(|i| told.get(i)).filter(|_| may);
        let held = self.s.seat(self.seat).ok();
        let copy = held.zip(code).and_then(|(held, code)| {
            let free = |uid: &&i32| {
                let of_it = self.s.cards.get(**uid).is_some_and(|c| c.code == *code);
                of_it && !self.named.iter().any(|(_, taken)| taken == *uid)
            };
            held.deck.iter().filter(free).min_by_key(|uid| (placed(self.s, **uid), **uid)).copied()
        });
        match copy {
            Some(copy) => self.named.push((reference, copy)),
            None => self.refuse(NOT_THERE),
        }
    }

    /// The card a ref names, or the ref itself once there is a problem.
    fn uid(&mut self, reference: i32) -> i32 {
        if self.problem.is_some() {
            return reference;
        }
        if self.deck.is_some() && duel_mirror::name_of(reference).is_some() {
            let taken = self.named.iter().find(|(r, _)| *r == reference).map(|(_, uid)| *uid);
            if taken.is_none() {
                self.refuse(TAKE_IT_OUT);
            }
            return taken.unwrap_or(reference);
        }
        if self.names && duel_mirror::deck_of(reference).is_some_and(|(seat, _)| seat == self.seat) {
            self.refuse(ONE_AT_A_TIME);
            return reference;
        }
        if let Some((seat, i)) = duel_mirror::deck_of(reference) {
            let held = self.s.seat(seat).ok().and_then(|x| x.deck.get(usize::try_from(i).ok()?).copied());
            if held.is_none() {
                self.refuse(NOT_THERE);
            }
            return held.unwrap_or(reference);
        }
        if reference > 0 {
            if !self.s.cards.contains(reference) {
                self.refuse("No such card");
            } else if !DuelSight::sees(self.s, reference, Some(self.seat)) {
                self.refuse("That card is not one you can see");
            } else if self.in_own(reference) {
                self.refuse(ONE_AT_A_TIME);
            }
            return reference;
        }
        // Of a card in their Deck they are not shown, a veil says no more than one that stands for nothing.
        let held = self.veiled(reference);
        let held = held.filter(|uid| !self.in_own(*uid) || DuelSight::sees(self.s, *uid, Some(self.seat)));
        match held {
            None => self.refuse("That card has moved out of reach"),
            Some(uid) if self.in_own(uid) => self.refuse(ONE_AT_A_TIME),
            Some(_) => {}
        }
        held.unwrap_or(reference)
    }

    /// Whether a card lies in the Deck a message names one out of. Said only of a card its player is shown: they know every
    /// card's number, which goes by the decklist, so it would tell which of them were drawn.
    fn in_own(&self, uid: i32) -> bool {
        self.names && self.s.seat(self.seat).is_ok_and(|own| own.deck.contains(&uid))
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
            // On its top or at its bottom a card stays there whatever is taken from between.
            Place::Pile(at) if self.names && at.seat == self.seat && at.kind == PileKind::Deck => {
                if !matches!(at.at, None | Some(0 | -1)) {
                    self.refuse(ONE_AT_A_TIME);
                }
                p
            }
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
                self.take(m.uid);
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
            // Its number is the host's to give, and a lock's.
            A::Token(t) => A::Token(action::Token { seat, name: cut(&t.name), uid: None, ..t }),
            // Theirs is changed by an amount, as damage is dealt; set outright it would be a duel won by typing 0.
            A::Lp(lp) => {
                if lp.set.is_some() && lp.seat != seat {
                    self.refuse(NOT_YOUR_LP);
                }
                A::Lp(lp)
            }
            A::Propose(p) => A::Propose(action::Propose { seat, ..p }),
            A::Decline(_) => A::Decline(action::Decline { seat }),
            A::Lock(l) => A::Lock(action::Lock { seat, text: cut(&l.text), until: cut(&l.until), id: None }),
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

/// `DuelHost.resolve(s, seat, secret, actions, deck)`: another seat's moves with every ref turned into a card, each made that
/// seat's own.
///
/// # Errors
///
/// The first of them that names what the seat was never shown, or does what it may not, in words.
pub fn resolve(
    s: &DuelState,
    seat: i32,
    secret: i64,
    actions: &[DuelAction],
    deck: Option<&[i32]>,
) -> Result<Vec<DuelAction>, String> {
    if actions.len() > MAX_ACTIONS {
        return Err(format!("That is too many moves at once: at most {MAX_ACTIONS}"));
    }
    let takes = |a: &DuelAction| matches!(a, DuelAction::Move(m) if duel_mirror::name_of(m.uid).is_some());
    let names = deck.is_some() && actions.iter().any(takes);
    // A Deck that tells nothing answers nothing, whatever else is asked beside it: before the roll is decided, what is missing
    // from it would be the hand.
    if names && silent(s) {
        return Err(NOT_THERE.to_string());
    }
    let mut reading = Resolver { s, seat, secret, by_veil: None, problem: None, deck, named: Vec::new(), names };
    let mut active = s.active;
    let mut out: Vec<DuelAction> = actions.iter().map(|a| reading.read(a, &mut active)).collect();
    if let Some(why) = reading.problem {
        return Err(why);
    }
    if !reading.named.is_empty() && tells_places(s, seat) {
        out.insert(0, DuelAction::Shuffle(action::Shuffle { seat, pile: PileKind::Deck, salt: 0 }));
    }
    Ok(out)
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
        heard: None,
        unmade: None,
        deck: None,
        score: None,
        game: None,
        taken: None,
    })
}

/// `DuelHost.guestSeat(hello)`: the seat a guest sits at, its names cut short, each on one line.
#[must_use]
pub fn guest_seat(hello: &Hello) -> SeatSetup {
    let named = |name: &str| one_line::joined(&clip(kotlin::trim(name), MAX_NAME));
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
        too_large(hello.main.len(), hello.extra.len(), hello.side.as_ref().map_or(0, Vec::len))
    }
}
