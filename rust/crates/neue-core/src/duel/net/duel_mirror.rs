//! `core/duel/net/DuelHost.kt`'s `DuelMirror`: the guest's table, built from what the host sent it. Its cards are the view's
//! refs, a uid for a card it sees and a veil for one it does not, so it can never hold more than its view.
//!
//! Parity lane: `duel-host`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::card_map::Cards;
use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::state::{CardInst, DuelState, SeatState, index_of};
use crate::duel::view::{DuelView, SeatView, ViewCard};
use crate::kotlin;
use crate::kotlin::java_hash_map::ints_in_java_order;
use crate::kotlinx::{Map, Set};
use crate::model::deck::Deck;

/// `DECK_BASE`.
const DECK_BASE: i32 = 2_000_000;
/// `DECK_SPAN`.
const DECK_SPAN: i32 = 100_000;

/// `DuelMirror.deckRef(seat, index)`: a deck's card by its place.
#[must_use]
pub fn deck_ref(seat: i32, index: i32) -> i32 {
    DECK_BASE.wrapping_add(seat.wrapping_mul(DECK_SPAN)).wrapping_add(index).wrapping_neg()
}

/// `DuelMirror.deckOf(ref)`: the seat and the place a deck's ref names, or none.
#[must_use]
pub fn deck_of(reference: i32) -> Option<(i32, i32)> {
    let n = reference.wrapping_neg().wrapping_sub(DECK_BASE);
    (reference < 0 && (0..DECK_SPAN * 2).contains(&n)).then_some((n / DECK_SPAN, n % DECK_SPAN))
}

/// `MOST`: the most of everything on one table: two of the largest decks that are opened, and room for tokens, counters and
/// chains.
const MOST: usize = 2 * Deck::MOST + 200;

/// Every card in these places, what lies under it and on it, and every empty place.
fn places<'a>(all: impl IntoIterator<Item = Option<&'a ViewCard>>) -> usize {
    all.into_iter().map(|c| c.map_or(1, |c| 1 + c.counters.0.len() + places(c.under.iter().map(Some)))).sum()
}

/// `things(v)`: how much there is on `v` to draw.
fn things(v: &DuelView) -> usize {
    let seat = |s: &SeatView| {
        // Told and not counted: no two of them pass the end of a number, on 32 bits either.
        let decks = usize::try_from(s.deck).unwrap_or_default().min(MOST + 1);
        let known = places(s.deck_known.0.iter().map(|(_, c)| Some(c))) - s.deck_known.0.len();
        let zones = places(s.monsters.iter().chain(&s.spells).map(Option::as_ref)) + places(s.field.iter().map(Some));
        let piles = [&s.hand, &s.extra, &s.gy, &s.banished].into_iter().flatten().map(Some);
        decks + known + zones + places(piles)
    };
    let links = v.chain.iter().map(|link| 1 + link.targets.len()).sum::<usize>();
    let arrows = v.arrows.iter().map(|arrow| 1 + arrow.to.len()).sum::<usize>();
    let rest = v.locks.len() + v.resolved.len() + v.attacks.len() + v.chance.len() + v.thinking.0.len();
    places(v.emz.iter().map(Option::as_ref)) + v.seats.iter().map(seat).sum::<usize>() + links + arrows + rest
}

/// The mirror being built: its cards and what the viewer knows, in the order they came.
struct Mirror {
    viewer: Option<i32>,
    cards: Vec<(i32, CardInst)>,
    seen: Vec<(i32, i32)>,
}

impl Mirror {
    /// A card of the view; `hidden` where it stands in a place the viewer could not otherwise see.
    fn add(&mut self, c: &ViewCard, hidden: bool) -> i32 {
        let under = c.under.iter().map(|u| self.add(u, false)).collect();
        let card = CardInst {
            uid: c.reference,
            code: c.code.unwrap_or(0),
            owner: c.owner,
            controller: c.controller,
            pos: c.pos,
            counters: c.counters.clone(),
            token: c.token,
            name: c.name.clone(),
            under,
            atk: c.atk,
            def: c.def,
            extra_deck: c.extra_deck,
        };
        self.cards.push((c.reference, card));
        if let Some(viewer) = self.viewer.filter(|_| hidden && c.code.is_some()) {
            self.seen.push((c.reference, viewer));
        }
        c.reference
    }

    fn all(&mut self, cards: &[ViewCard], hidden: bool) -> Rc<Vec<i32>> {
        Rc::new(cards.iter().map(|c| self.add(c, hidden)).collect())
    }

    fn zone(&mut self, c: &ViewCard) -> i32 {
        self.add(c, !c.pos.face_up() && self.viewer != Some(c.controller))
    }

    fn zones(&mut self, cards: &[Option<ViewCard>]) -> Rc<Vec<Option<i32>>> {
        Rc::new(cards.iter().map(|c| c.as_ref().map(|c| self.zone(c))).collect())
    }

    fn seat(&mut self, i: i32, sv: &SeatView, name: Option<&String>) -> Result<SeatState, Thrown> {
        let theirs = self.viewer.is_some_and(|v| v != i);
        let size = usize::try_from(sv.deck).map_err(|_| Thrown::COUNT)?;
        let mut deck = Vec::with_capacity(size.min(1_000));
        for k in 0..size {
            let k = index_of(k);
            deck.push(if let Some((_, known)) = sv.deck_known.0.iter().find(|(at, _)| *at == k) {
                self.add(known, true)
            } else {
                let back = deck_ref(i, k);
                self.cards.push((back, CardInst { pos: CardPosition::FaceDownDef, ..CardInst::new(back, 0, i) }));
                back
            });
        }
        let blank = kotlin::is_blank(&sv.name);
        Ok(SeatState {
            name: if blank { name.cloned().unwrap_or_default() } else { sv.name.clone() },
            lp: sv.lp,
            hand: self.all(&sv.hand, theirs),
            deck: Rc::new(deck),
            extra: self.all(&sv.extra, theirs),
            gy: self.all(&sv.gy, false),
            banished: Rc::new(
                sv.banished.iter().map(|c| self.add(c, !c.pos.face_up() && self.viewer != Some(i))).collect(),
            ),
            monsters: self.zones(&sv.monsters),
            spells: self.zones(&sv.spells),
            field: sv.field.as_ref().map(|c| self.zone(c)),
        })
    }
}

/// Each key once, where it first came and with its last value, in the order Java's table gives them back.
fn table<V>(entries: Vec<(i32, V)>) -> Vec<(i32, V)> {
    let mut places = std::collections::HashMap::new();
    let mut once: Vec<(i32, V)> = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let at = *places.entry(key).or_insert(once.len());
        match once.get_mut(at) {
            Some(was) => was.1 = value,
            None => once.push((key, value)),
        }
    }
    ints_in_java_order(once)
}

/// `DuelMirror.state(v, names)`: a table whose cards are the view's.
///
/// # Errors
///
/// What is no table to draw (`DuelMirror.refusal`, which Kotlin asks first): it has not two seats, a deck is of fewer than no
/// cards, or there is more on it than a duel has.
pub fn state(v: &DuelView, names: &[String]) -> Result<DuelState, Thrown> {
    if v.seats.len() != 2 {
        return Err(Thrown { what: "a table is of two seats" });
    }
    let known = |sv: &SeatView| usize::try_from(sv.deck).is_ok_and(|deck| sv.deck_known.0.len() <= deck);
    if !v.seats.iter().all(known) {
        return Err(Thrown::COUNT);
    }
    if things(v) > MOST {
        return Err(Thrown { what: "more on the table than a duel has" });
    }
    let mut m = Mirror { viewer: v.viewer, cards: Vec::new(), seen: Vec::new() };
    let mut seats = Vec::with_capacity(v.seats.len());
    for (i, sv) in v.seats.iter().enumerate() {
        seats.push(Rc::new(m.seat(index_of(i), sv, names.get(i))?));
    }
    let emz = m.zones(&v.emz);
    let seen = table(m.seen).into_iter().map(|(uid, viewer)| (uid, Rc::new(Set(vec![viewer])))).collect();
    Ok(DuelState {
        cards: Rc::new(Cards::plain(table(m.cards))),
        seats: Rc::new(seats),
        emz,
        turn: v.turn,
        active: v.active,
        phase: v.phase,
        chain: Rc::new(v.chain.clone()),
        arrows: Rc::new(v.arrows.clone()),
        seen: Rc::new(Map(seen)),
        thinking: Rc::new(v.thinking.clone()),
        solo: v.solo,
        proposal: v.proposal.clone(),
        locks: Rc::new(v.locks.clone()),
        resolved: Rc::new(v.resolved.clone()),
        attacks: Rc::new(v.attacks.clone()),
        opening: v.opening.clone(),
        chance: Rc::new(v.chance.clone()),
        conceded: v.conceded,
        ..DuelState::default()
    })
}

/// `DuelMirror.game(v, header)`: a guest's game to draw, with no log of its own.
///
/// # Errors
///
/// As [`state`].
pub fn game(v: &DuelView, header: &DuelHeader) -> Result<DuelGame, Thrown> {
    let state = Rc::new(state(v, &[])?);
    Ok(DuelGame { header: header.clone(), entries: Vec::new(), cursor: 0, state, floor: 0 })
}
