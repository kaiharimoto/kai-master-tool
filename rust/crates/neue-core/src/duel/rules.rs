//! `core/duel/DuelRules.kt`: the table's physics, and nothing more. One card to a zone, the Extra Monster Zones shared,
//! a card goes to its owner's piles whoever controls it, a token that leaves the field leaves the duel, materials
//! follow their card, a draw needs a deck. Whether a card's text allows a play is the players' business.
//!
//! Pure: the same table and action always give the same answer, which is what lets the log be the duel. A move keeps
//! Kotlin's order of copies, so the same lists are shared and the same are made, which the place index reads.
//!
//! [`DuelRandom`] is chance written down: Fisher-Yates spelled out, and one `Random` per thing left to chance.
//!
//! Parity lanes: `duel-rules` (the physics), `duel-log` (chance).

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::kotlin::{self, random::Random};
use crate::kotlinx::{Map, Set};

use super::Thrown;
use super::action::{self, DuelAction, Pile, Place, Zone};
use super::dice::throw::DiceThrow;
use super::dice::toss::Toss;
use super::opening;
use super::state::{
    Arrow, Attack, CardInst, ChainLink, Chance, DuelState, Lock, PileKind, Proposal, SeatState, UNTIL_CHAIN,
    UNTIL_DUEL, ZoneKind,
};
use super::view::DuelSight;

/// `Outcome`: the next table, or why the table could not do it.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// `Ok`.
    Ok(Rc<DuelState>),
    /// `Refused`.
    Refused(String),
}

/// `MAIN_TO_EXTRA`: why a Main Deck card face-down is refused the Extra Deck.
pub const MAIN_TO_EXTRA: &str = "A Main Deck card goes to the Extra Deck only face-up, as a Pendulum Monster does";

type Applied = Result<Outcome, Thrown>;

// Every answer of the rules is an `Applied`, so the two that cannot throw are one too.
#[allow(clippy::unnecessary_wraps)]
fn ok(s: DuelState) -> Applied {
    Ok(Outcome::Ok(Rc::new(s)))
}

#[allow(clippy::unnecessary_wraps)]
fn refused(reason: impl Into<String>) -> Applied {
    Ok(Outcome::Refused(reason.into()))
}

/// `seatOk`: refused when the table has no such seat.
fn seat_ok(s: &DuelState, seat: i32) -> Option<Applied> {
    if usize::try_from(seat).is_ok_and(|i| i < s.seats.len()) { None } else { Some(refused("No such seat")) }
}

/// `apply(s, a, by)`: `a` made on `s` by `by` (none: the table itself).
///
/// # Errors
///
/// Where Kotlin throws: a seat or a card the table does not hold, named by a file.
pub fn apply(s: &Rc<DuelState>, a: &DuelAction, by: Option<i32>) -> Applied {
    let out = applied(s, a, by)?;
    // The new table's place index, when it is built, starts from the last one built: only what changed is walked.
    if let Outcome::Ok(next) = &out {
        next.made_from(s);
    }
    Ok(out)
}

#[allow(clippy::too_many_lines)]
fn applied(s: &Rc<DuelState>, a: &DuelAction, by: Option<i32>) -> Applied {
    // The turn waits for the opening roll: no phase, no End Turn, no attack before who goes first is chosen.
    if let Some(why) = opening::waits(s, a) {
        return refused(why);
    }
    let out = match a {
        DuelAction::Move(m) => do_move(s, m)?,
        DuelAction::Draw(d) => draw(s, d)?,
        DuelAction::Shuffle(sh) => shuffle(s, sh)?,
        DuelAction::Pick(p) => pick(s, p)?,
        DuelAction::Position(p) => position(s, p)?,
        DuelAction::Counter(c) => counter(s, c)?,
        DuelAction::Token(t) => token(s, t)?,
        // In Long, so a gain past the top stays at the top rather than wrapping to 0.
        DuelAction::Lp(lp) => match seat_ok(s, lp.seat) {
            Some(no) => no?,
            None => ok(with_seat(s, lp.seat, |it| {
                let wide = lp.set.map_or_else(|| i64::from(it.lp) + i64::from(lp.delta), i64::from);
                SeatState { lp: i32::try_from(wide.clamp(0, i64::from(i32::MAX))).expect("clamped"), ..it.clone() }
            }))?,
        },
        DuelAction::Phase(p) => ok(DuelState { phase: p.phase, proposal: None, ..(**s).clone() })?,
        DuelAction::EndTurn => {
            let mut next = rehidden(s);
            next.turn = s.turn.wrapping_add(1);
            next.active = if s.solo { s.active } else { 1_i32.wrapping_sub(s.active) };
            next.phase = DuelPhase::Draw;
            next.chain = Rc::default();
            next.arrows = Rc::default();
            next.window = None;
            next.proposal = None;
            next.resolved = Rc::default();
            next.attacks = Rc::default();
            // What lasted the turn (or a chain) is over.
            next.locks = Rc::new(s.locks.iter().filter(|l| l.until == UNTIL_DUEL).cloned().collect());
            ok(next)?
        }
        DuelAction::Propose(p) => match seat_ok(s, p.seat) {
            Some(no) => no?,
            None if p.phase.is_none() && !p.end => refused("Ask for a phase, or the end of the turn")?,
            None => ok(DuelState {
                proposal: Some(Proposal { seat: p.seat, phase: p.phase, end: p.end }),
                ..(**s).clone()
            })?,
        },
        DuelAction::Decline(_) => {
            if s.proposal.is_none() {
                refused("Nothing was asked")?
            } else {
                ok(DuelState { proposal: None, ..(**s).clone() })?
            }
        }
        DuelAction::Lock(l) => match seat_ok(s, l.seat) {
            Some(no) => no?,
            None if kotlin::is_blank(&l.text) => refused("Lock what?")?,
            None => lock(s, l)?,
        },
        DuelAction::Unlock(u) => {
            if s.locks.iter().any(|l| l.id == u.id) {
                ok(DuelState {
                    locks: Rc::new(s.locks.iter().filter(|l| l.id != u.id).cloned().collect()),
                    ..(**s).clone()
                })?
            } else {
                refused(format!("No lock {}", u.id))?
            }
        }
        DuelAction::ChainAdd(c) => chain_add(s, c)?,
        DuelAction::ChainResolve => {
            let Some(top) = s.chain.last() else { return refused("There is no chain to resolve") };
            let chain: Vec<ChainLink> = s.chain[..s.chain.len() - 1].to_vec();
            let empty = chain.is_empty();
            let mut next = if empty { rehidden(s) } else { (**s).clone() };
            next.arrows =
                Rc::new(s.arrows.iter().filter(|ar| !(top.uid.is_some() && ar.from == top.uid)).cloned().collect());
            next.locks = if empty {
                Rc::new(s.locks.iter().filter(|l| l.until != UNTIL_CHAIN).cloned().collect())
            } else {
                s.locks.clone()
            };
            // Its card waits on the field until the chain is over.
            next.resolved = match top.uid {
                Some(u) if !s.resolved.contains(&u) => Rc::new([s.resolved.as_slice(), &[u]].concat()),
                _ => s.resolved.clone(),
            };
            next.chain = Rc::new(chain);
            ok(next)?
        }
        DuelAction::ChainClear => {
            let links: Vec<i32> = s.chain.iter().filter_map(|l| l.uid).collect();
            let mut next = rehidden(s);
            next.chain = Rc::default();
            next.arrows =
                Rc::new(s.arrows.iter().filter(|ar| !ar.from.is_some_and(|f| links.contains(&f))).cloned().collect());
            next.locks = Rc::new(s.locks.iter().filter(|l| l.until != UNTIL_CHAIN).cloned().collect());
            next.resolved = Rc::default();
            ok(next)?
        }
        DuelAction::Keep(k) => ok(DuelState { resolved: Rc::new(minus_first(&s.resolved, k.uid)), ..(**s).clone() })?,
        DuelAction::Negate(n) => {
            if let Some(no) = seat_ok(s, n.seat) {
                return no;
            }
            {
                let size = s.chain.len();
                match usize::try_from(n.link).ok().filter(|l| (1..=size).contains(l)) {
                    None if s.chain.is_empty() => refused("There is no chain")?,
                    None => refused(format!("There is no Chain Link {}", n.link))?,
                    Some(l) if s.chain[l - 1].negated => refused(format!("Chain Link {} is negated already", n.link))?,
                    Some(l) => {
                        let chain =
                            s.chain
                                .iter()
                                .enumerate()
                                .map(|(i, link)| {
                                    if i == l - 1 { ChainLink { negated: true, ..link.clone() } } else { link.clone() }
                                })
                                .collect();
                        ok(DuelState { chain: Rc::new(chain), ..(**s).clone() })?
                    }
                }
            }
        }
        DuelAction::Target(t) => target(s, t)?,
        DuelAction::Attack(at) => attack(s, at)?,
        DuelAction::Reveal(r) => reveal(s, r)?,
        DuelAction::Coin(c) => thrown(s, c.seat, true, i32::from(c.heads), c.toss.as_ref()),
        DuelAction::Dice(d) => thrown(s, d.seat, false, d.value, d.toss.as_ref()),
        DuelAction::Stow(st) => match seat_ok(s, st.seat) {
            Some(no) => no?,
            None => stow(s, st)?,
        },
        DuelAction::Chat(_) | DuelAction::Ping(_) | DuelAction::Note(_) | DuelAction::Unknown(_) => {
            Outcome::Ok(s.clone())
        }
        DuelAction::Thinking(t) => {
            let thinking = if t.on { set_plus(&s.thinking, t.seat) } else { set_minus(&s.thinking, t.seat) };
            ok(DuelState { thinking: Rc::new(thinking), ..(**s).clone() })?
        }
        DuelAction::Answer(_) => ok(DuelState { window: None, ..(**s).clone() })?,
        DuelAction::Concede(c) => match seat_ok(s, c.seat) {
            Some(no) => no?,
            None => ok(DuelState { conceded: Some(c.seat), ..(**s).clone() })?,
        },
        DuelAction::OpeningRoll(r) => opening::roll(s, r)?,
        DuelAction::GoFirst(g) => opening::choose(s, g),
    };
    // The die and the coin are put back by the next move that is not talk or chance.
    let after = match out {
        Outcome::Ok(next)
            if !next.chance.is_empty()
                && !a.social()
                && !matches!(
                    a,
                    DuelAction::Coin(_) | DuelAction::Dice(_) | DuelAction::Thinking(_) | DuelAction::Answer(_)
                ) =>
        {
            Outcome::Ok(Rc::new(DuelState { chance: Rc::default(), ..(*next).clone() }))
        }
        other => other,
    };
    // A seat that acts is no longer thinking.
    if let (Outcome::Ok(next), Some(by)) = (&after, by)
        && !a.social()
        && next.thinking.0.contains(&by)
    {
        return ok(DuelState { thinking: Rc::new(set_minus(&next.thinking, by)), ..(**next).clone() });
    }
    Ok(after)
}

/// `thrown`: the seat's die or coin landed, in place of its last one; a roll with no throw lies nowhere.
fn thrown(s: &Rc<DuelState>, seat: i32, coin: bool, value: i32, toss: Option<&Toss>) -> Outcome {
    let Some(toss) = toss else { return Outcome::Ok(s.clone()) };
    if !usize::try_from(seat).is_ok_and(|i| i < s.seats.len()) {
        return Outcome::Ok(s.clone());
    }
    let mut chance: Vec<Chance> = s.chance.iter().filter(|c| !(c.seat == seat && c.coin == coin)).cloned().collect();
    chance.push(Chance { seat, coin, value, toss: *toss });
    Outcome::Ok(Rc::new(DuelState { chance: Rc::new(chance), ..(**s).clone() }))
}

/// `stow`: the seat's die, coin or both back beside its Extra Deck; refused when none of them is out.
fn stow(s: &DuelState, a: &action::Stow) -> Applied {
    let out = |c: &Chance| c.seat == a.seat && a.coin.is_none_or(|coin| c.coin == coin);
    if !s.chance.iter().any(out) {
        return refused(match a.coin {
            None => "The die and the coin are beside the Extra Deck already",
            Some(true) => "The coin is beside the Extra Deck already",
            Some(false) => "The die is beside the Extra Deck already",
        });
    }
    ok(DuelState { chance: Rc::new(s.chance.iter().filter(|c| !out(c)).cloned().collect()), ..s.clone() })
}

/// `applyAll(s, actions, by)`: in order, all or nothing; the first refusal names its step when there are several.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn apply_all(
    s: &Rc<DuelState>,
    actions: &[DuelAction],
    by: Option<i32>,
) -> Result<Result<Rc<DuelState>, String>, Thrown> {
    let mut state = s.clone();
    for (i, a) in actions.iter().enumerate() {
        match apply(&state, a, by)? {
            Outcome::Ok(next) => state = next,
            Outcome::Refused(reason) => {
                return Ok(Err(if actions.len() > 1 { format!("Step {}: {reason}", i + 1) } else { reason }));
            }
        }
    }
    Ok(Ok(state))
}

// ---- cards -------------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn do_move(s: &DuelState, a: &action::Move) -> Applied {
    let Some(card) = s.card(a.uid).cloned() else { return refused("No such card") };
    let Some(from) = s.place_of(a.uid) else { return refused("That card has left the duel") };
    // Piles are the owner's, whoever controls the card; a token leaving the field leaves the duel.
    let to: Place = match a.to {
        Place::Pile(t) => {
            if card.token {
                Place::Void
            } else {
                Place::Pile(Pile { seat: card.owner, ..t })
            }
        }
        Place::Zone(t) => {
            if !(0..=1).contains(&t.seat) || !(0..zone_count(t.kind)).contains(&t.index) {
                return refused("No such zone");
            }
            let there = s.at(&t)?;
            if there.is_some_and(|u| u != a.uid) && !(a.over && matches!(t.kind, ZoneKind::Monster | ZoneKind::Emz)) {
                return refused("That zone is taken");
            }
            if let Some(there) = there
                && a.over
                && s.card_value(there)?.under.contains(&a.uid)
            {
                return refused("A material cannot go on top of its own card");
            }
            Place::Zone(t)
        }
        Place::Under(t) => {
            let Some(host) = s.card(t.host) else { return refused("No such card to attach to") };
            if t.host == a.uid {
                return refused("A card cannot be its own material");
            }
            if !matches!(s.place_of(t.host), Some(Place::Zone(_))) {
                return refused("Materials go under a card on the field");
            }
            if host.under.contains(&a.uid) && t.index == -1 {
                return refused("It is already a material of that card");
            }
            Place::Under(t)
        }
        Place::Void => {
            if card.token {
                Place::Void
            } else {
                return refused("Only a token leaves the duel");
            }
        }
    };
    if let (Place::Zone(t), Place::Zone(f)) = (&to, &from)
        && t == f
        && a.pos.is_none()
    {
        return refused("It is already there");
    }

    let knowers = DuelSight::knowers_at(s, a.uid, Some(&from));
    let mut next = without(s, a.uid, &from)?;
    // On top of the card there: it and its materials are lifted out, to go beneath this one.
    let covered = match (&to, a.over) {
        (Place::Zone(z), true) => s.at(z)?.filter(|u| *u != a.uid),
        _ => None,
    };
    let beneath: Vec<i32> = match covered {
        Some(c) => [&[c][..], &next.card_value(c)?.under].concat(),
        None => Vec::new(),
    };
    if let Some(c) = covered {
        next = without(&next, c, &to)?;
        next = with_card(&next, c, |it| CardInst {
            under: Vec::new(),
            counters: Map::default(),
            controller: it.owner,
            ..it.clone()
        })?;
        next = DuelState {
            arrows: Rc::new(drop_uid(&next.arrows, c)),
            attacks: Rc::new(next.attacks.iter().filter(|at| at.attacker != c).cloned().collect()),
            ..next
        };
    }
    // Materials follow their card onto the field or beneath another; anywhere else they go to the graveyard.
    let materials = next.card_value(a.uid)?.under.clone();
    if !materials.is_empty() && !matches!(to, Place::Zone(_)) {
        next = with_card(&next, a.uid, |it| CardInst { under: Vec::new(), ..it.clone() })?;
        if let Place::Under(u) = &to {
            next = with_card(&next, u.host, |it| CardInst {
                under: [it.under.as_slice(), &materials].concat(),
                ..it.clone()
            })?;
        } else {
            for m in &materials {
                let mat = next.card_value(*m)?.clone();
                next = if mat.token {
                    DuelState { cards: Rc::new(next.cards.without(*m)), ..next }
                } else {
                    let placed = insert_in_pile(&next, mat.owner, PileKind::Gy, *m, Some(0));
                    with_card(&placed, *m, |it| CardInst {
                        pos: CardPosition::FaceUpAtk,
                        controller: it.owner,
                        ..it.clone()
                    })?
                };
            }
        }
    }

    if to == Place::Void {
        return ok(DuelState {
            cards: Rc::new(next.cards.without(a.uid)),
            seen: Rc::new(map_minus(&next.seen, a.uid)),
            arrows: Rc::new(drop_uid(&next.arrows, a.uid)),
            resolved: Rc::new(minus_first(&next.resolved, a.uid)),
            attacks: Rc::new(next.attacks.iter().filter(|at| at.attacker != a.uid).cloned().collect()),
            ..next
        });
    }
    let on_field = matches!(from, Place::Zone(_));
    let pos = position_for(&to, a.pos, Some(&card), on_field);
    // The Extra Deck takes back its own cards; a Main Deck card only face-up, as a Pendulum Monster goes there.
    if let Place::Pile(p) = &to
        && p.kind == PileKind::Extra
        && !card.extra_deck
        && !pos.face_up()
    {
        return refused(MAIN_TO_EXTRA);
    }
    next = match &to {
        Place::Zone(z) => {
            let n = in_zone(&next, z, a.uid);
            if beneath.is_empty() {
                n
            } else {
                with_card(&n, a.uid, |it| CardInst { under: [it.under.as_slice(), &beneath].concat(), ..it.clone() })?
            }
        }
        Place::Pile(p) => insert_in_pile(&next, p.seat, p.kind, a.uid, p.at),
        Place::Under(u) => with_card(&next, u.host, |h| {
            let mut under = h.under.clone();
            match usize::try_from(u.index).ok().filter(|i| *i <= under.len()) {
                Some(i) => under.insert(i, a.uid),
                None => under.push(a.uid),
            }
            CardInst { under, ..h.clone() }
        })?,
        Place::Void => next,
    };
    let stays = matches!(to, Place::Zone(_)) && on_field;
    let controller = match &to {
        Place::Zone(z) => Some(z.seat),
        _ => None,
    };
    next = with_card(&next, a.uid, |it| CardInst {
        pos,
        controller: controller.unwrap_or(it.owner),
        counters: if stays { it.counters.clone() } else { Map::default() },
        ..it.clone()
    })?;
    next = if to.is_pile(PileKind::Hand) || hides_on_set(Some(&from), &to, pos) {
        // Into a hand, or Set from the hand: what anyone saw of it is forgotten.
        DuelState { seen: Rc::new(map_minus(&next.seen, a.uid)), ..next }
    } else {
        DuelState { seen: Rc::new(seen_with(&next.seen, a.uid, &knowers)), ..next }
    };
    if !matches!(to, Place::Zone(_)) {
        // A card that left the field no longer attacks; a monster whose target left has still attacked this turn.
        next = DuelState {
            arrows: Rc::new(drop_uid(&next.arrows, a.uid)),
            resolved: Rc::new(minus_first(&next.resolved, a.uid)),
            attacks: Rc::new(next.attacks.iter().filter(|at| at.attacker != a.uid).cloned().collect()),
            ..next
        };
    }
    if let Place::Pile(f) = &from
        && f.kind == PileKind::Hand
        && !matches!(&to, Place::Pile(t) if t.kind == PileKind::Hand && t.seat == f.seat)
    {
        // A card left the hand: it and every card still in it take a new veil.
        let mut uids = next.seat(f.seat)?.hand.to_vec();
        uids.push(a.uid);
        next = reveiled(&next, &uids);
    }
    ok(next)
}

/// `rehidden`: the chain is over; a card activated from a hand, shown while its link stood, takes a new veil.
fn rehidden(s: &DuelState) -> DuelState {
    let uids: Vec<i32> = s
        .chain
        .iter()
        .filter_map(|l| l.uid)
        .chain(s.resolved.iter().copied())
        .filter(|u| s.place_of(*u).is_some_and(|p| p.is_pile(PileKind::Hand)))
        .collect();
    reveiled(s, &uids)
}

/// `reveiled`: `uids` take new veils, and nothing still points at them by an old one.
fn reveiled(s: &DuelState, uids: &[i32]) -> DuelState {
    if uids.is_empty() {
        return s.clone();
    }
    let set = distinct(uids);
    let mut epoch = s.epoch.0.clone();
    for u in &set {
        let next = s.epoch.0.iter().find(|(k, _)| k == u).map_or(0, |(_, v)| *v).wrapping_add(1);
        match epoch.iter_mut().find(|(k, _)| k == u) {
            Some(entry) => entry.1 = next,
            None => epoch.push((*u, next)),
        }
    }
    let arrows = set.iter().fold(s.arrows.to_vec(), |arrows, u| drop_uid(&arrows, *u));
    let chain = s
        .chain
        .iter()
        .map(|l| {
            if l.targets.iter().any(|t| set.contains(t)) {
                ChainLink { targets: l.targets.iter().filter(|t| !set.contains(t)).copied().collect(), ..l.clone() }
            } else {
                l.clone()
            }
        })
        .collect();
    DuelState { epoch: Rc::new(Map(epoch)), arrows: Rc::new(arrows), chain: Rc::new(chain), ..s.clone() }
}

/// `hidesOnSet`: whether a move hides the card from all but its controller, from a hand to a zone face-down.
#[must_use]
pub fn hides_on_set(from: Option<&Place>, to: &Place, pos: CardPosition) -> bool {
    from.is_some_and(|f| f.is_pile(PileKind::Hand)) && matches!(to, Place::Zone(_)) && !pos.face_up()
}

fn draw(s: &DuelState, a: &action::Draw) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.n < 1 {
        return refused("Draw at least one card");
    }
    let deck = s.seat(a.seat)?.deck.clone();
    let n = usize::try_from(a.n).expect("at least one");
    if deck.len() < n {
        return refused(if deck.is_empty() {
            "The deck is empty".to_string()
        } else {
            format!("The deck holds only {}", deck.len())
        });
    }
    let drawn = &deck[..n];
    let mut next = with_seat(s, a.seat, |it| SeatState {
        deck: Rc::new(it.deck[n..].to_vec()),
        hand: Rc::new([it.hand.as_slice(), drawn].concat()),
        ..it.clone()
    });
    for u in drawn {
        next = with_card(&next, *u, |it| CardInst { pos: CardPosition::FaceUpAtk, ..it.clone() })?;
    }
    // A card drawn is its owner's alone, whatever was seen of it on the deck.
    ok(DuelState { seen: Rc::new(map_minus_all(&next.seen, drawn)), ..next })
}

/// `picked(s, a)`: the cards `a` picks on `s`, in the order they are moved; empty when it cannot.
#[must_use]
pub fn picked(s: &DuelState, a: &action::Pick) -> Vec<i32> {
    let pool = pool(s, a);
    if pool.is_empty() || !usize::try_from(a.n).is_ok_and(|n| (1..=pool.len()).contains(&n)) {
        return Vec::new();
    }
    let mut out = DuelRandom::riffle(&pool, a.salt);
    out.truncate(usize::try_from(a.n).expect("in range"));
    out
}

fn pool(s: &DuelState, a: &action::Pick) -> Vec<i32> {
    let source: Vec<i32> = if a.among.is_empty() {
        a.from
            .and_then(|f| {
                usize::try_from(f.seat).ok().and_then(|i| s.seats.get(i)).map(|seat| seat.pile(f.kind).to_vec())
            })
            .unwrap_or_default()
    } else {
        a.among.clone()
    };
    distinct(&source)
}

fn pick(s: &Rc<DuelState>, a: &action::Pick) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.among.is_empty() && a.from.is_none() {
        return refused("Pick from where?");
    }
    if a.among.iter().any(|u| !s.cards.contains(*u)) {
        return refused("No such card");
    }
    let pool = pool(s, a);
    if pool.is_empty() {
        return refused("There is nothing to pick from");
    }
    if a.n < 1 {
        return refused("Pick at least one");
    }
    if usize::try_from(a.n).is_ok_and(|n| n > pool.len()) {
        return refused(if pool.len() == 1 {
            "There is only 1 to pick from".to_string()
        } else {
            format!("There are only {} to pick from", pool.len())
        });
    }
    let mut st = s.clone();
    for u in picked(s, a) {
        let step = action::Move { uid: u, to: Place::Pile(a.to), pos: a.pos, how: a.how.clone(), over: false };
        match do_move(&st, &step)? {
            Outcome::Ok(next) => st = next,
            no @ Outcome::Refused(_) => return Ok(no),
        }
    }
    Ok(Outcome::Ok(st))
}

fn shuffle(s: &DuelState, a: &action::Shuffle) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if matches!(a.pile, PileKind::Gy | PileKind::Banished) {
        return refused("Only a deck, a hand or an Extra Deck is shuffled");
    }
    let pile = s.seat(a.seat)?.pile(a.pile).clone();
    let shuffled = DuelRandom::riffle(&pile, a.salt);
    let next = with_seat(s, a.seat, |it| it.with_pile(a.pile, shuffled.clone()));
    let next = DuelState { seen: Rc::new(map_minus_all(&s.seen, &pile)), ..next };
    ok(reveiled(&next, &pile))
}

fn position(s: &DuelState, a: &action::Position) -> Applied {
    let Some(place @ Place::Zone(_)) = s.place_of(a.uid) else {
        return refused("Only a card on the field changes position");
    };
    let card = s.card_value(a.uid)?.clone();
    let pos = position_for(&place, Some(a.pos), Some(&card), true);
    if pos == card.pos {
        return refused("It is already in that position");
    }
    let knowers = DuelSight::knowers_at(s, a.uid, Some(&place));
    let next = with_card(s, a.uid, |it| CardInst { pos, ..it.clone() })?;
    ok(DuelState { seen: Rc::new(seen_with(&next.seen, a.uid, &knowers)), ..next })
}

fn counter(s: &DuelState, a: &action::Counter) -> Applied {
    let Some(card) = s.card(a.uid) else { return refused("No such card") };
    if !matches!(s.place_of(a.uid), Some(Place::Zone(_))) {
        return refused("Counters sit on cards on the field");
    }
    let held = card.counters.0.iter().find(|(k, _)| *k == a.kind).map_or(0, |(_, v)| *v);
    let n = held.wrapping_add(a.delta);
    if n < 0 {
        return refused("It has no counters to remove");
    }
    ok(with_card(s, a.uid, |it| {
        let mut counters = it.counters.0.clone();
        if n == 0 {
            counters.retain(|(k, _)| *k != a.kind);
        } else {
            match counters.iter_mut().find(|(k, _)| *k == a.kind) {
                Some(entry) => entry.1 = n,
                None => counters.push((a.kind.clone(), n)),
            }
        }
        CardInst { counters: Map(counters), ..it.clone() }
    })?)
}

fn token(s: &DuelState, a: &action::Token) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.to.kind == ZoneKind::Field {
        return refused("A token goes to a Monster Zone");
    }
    if !(0..zone_count(a.to.kind)).contains(&a.to.index) {
        return refused("No such zone");
    }
    if s.at(&a.to)?.is_some() {
        return refused("That zone is taken");
    }
    // Stamped on commit, so a token put into the past never renumbers the ones after it; a log written before has
    // none, and takes the table's next uid as it did.
    let uid = a.uid.unwrap_or(s.next_uid);
    if s.cards.contains(uid) {
        return refused("That token is already on the table");
    }
    let card = CardInst {
        uid,
        code: a.code,
        owner: a.seat,
        controller: a.to.seat,
        pos: position_for(&Place::Zone(a.to), Some(a.pos), None, false),
        counters: Map::default(),
        token: true,
        name: Some(a.name.clone()),
        under: Vec::new(),
        atk: a.atk,
        def: a.def,
        extra_deck: false,
    };
    let next = DuelState {
        cards: Rc::new(s.cards.plus(uid, card)),
        next_uid: s.next_uid.max(uid.wrapping_add(1)),
        ..s.clone()
    };
    ok(in_zone(&next, &a.to, uid))
}

/// `lock`: its stamped id, or in a log from before the highest held + 1.
fn lock(s: &DuelState, a: &action::Lock) -> Applied {
    let id = a.id.unwrap_or_else(|| s.locks.iter().map(|l| l.id).max().unwrap_or(0).wrapping_add(1));
    if s.locks.iter().any(|l| l.id == id) {
        return refused(format!("Lock {id} is already written"));
    }
    let mut locks = s.locks.to_vec();
    locks.push(Lock { id, seat: a.seat, text: kotlin::trim(&a.text).to_string(), until: a.until.clone() });
    ok(DuelState { locks: Rc::new(locks), last_lock: s.last_lock.max(id), ..s.clone() })
}

fn attack(s: &DuelState, a: &action::Attack) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if s.phase != DuelPhase::Battle {
        return refused("Attacks are declared in the Battle Phase");
    }
    // Only the turn player attacks.
    if !s.solo && s.active != a.seat {
        return refused("Only the turn player attacks");
    }
    let Some(attacker) = s.card(a.attacker) else { return refused("No such card") };
    let monster =
        |p: Option<Place>| matches!(p, Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
    if !monster(s.place_of(a.attacker)) || attacker.controller != a.seat {
        return refused("Only a monster you control attacks");
    }
    if !attacker.face_up() || attacker.defense() {
        return refused("A monster attacks in face-up Attack Position");
    }
    if let Some(t) = a.target {
        let Some(target) = s.card(t) else { return refused("No such card") };
        if !monster(s.place_of(t)) || target.controller == a.seat {
            return refused("It attacks a monster the other player controls");
        }
    }
    let mut attacks = s.attacks.to_vec();
    attacks.push(Attack { seat: a.seat, attacker: a.attacker, target: a.target });
    ok(DuelState { attacks: Rc::new(attacks), ..s.clone() })
}

fn chain_add(s: &DuelState, a: &action::ChainAdd) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.uid.is_some_and(|u| !s.cards.contains(u)) {
        return refused("No such card");
    }
    let mut arrows = s.arrows.to_vec();
    if !a.targets.is_empty() {
        arrows.push(Arrow { seat: a.seat, from: a.uid, to: a.targets.clone() });
    }
    // A new chain begins with nothing waiting from the last one.
    let resolved = if s.chain.is_empty() { Rc::default() } else { s.resolved.clone() };
    let mut chain = s.chain.to_vec();
    chain.push(ChainLink {
        seat: a.seat,
        uid: a.uid,
        note: a.note.clone(),
        targets: a.targets.clone(),
        negated: false,
    });
    ok(DuelState { chain: Rc::new(chain), arrows: Rc::new(arrows), resolved, ..s.clone() })
}

fn target(s: &DuelState, a: &action::Target) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.on {
        if a.to.is_empty() {
            return refused("Target at least one card");
        }
        if a.to.iter().any(|u| !s.cards.contains(*u)) {
            return refused("No such card");
        }
        let mut arrows = s.arrows.to_vec();
        arrows.push(Arrow { seat: a.seat, from: a.from, to: a.to.clone() });
        ok(DuelState { arrows: Rc::new(arrows), ..s.clone() })
    } else {
        let arrows = s
            .arrows
            .iter()
            .filter(|ar| !(ar.seat == a.seat && ar.from == a.from && (a.to.is_empty() || ar.to == a.to)))
            .cloned()
            .collect();
        ok(DuelState { arrows: Rc::new(arrows), ..s.clone() })
    }
}

fn reveal(s: &DuelState, a: &action::Reveal) -> Applied {
    if let Some(no) = seat_ok(s, a.seat) {
        return no;
    }
    if a.uids.is_empty() {
        return refused("Reveal at least one card");
    }
    if a.uids.iter().any(|u| !s.cards.contains(*u)) {
        return refused("No such card");
    }
    let to: Vec<i32> = a.to.map_or_else(|| vec![0, 1], |t| vec![t]);
    // A card revealed from a hand is shown for that moment, the log naming it, and stays its owner's.
    let kept: Vec<i32> =
        a.uids.iter().copied().filter(|u| !s.place_of(*u).is_some_and(|p| p.is_pile(PileKind::Hand))).collect();
    let seen = kept.iter().fold(s.seen.as_ref().clone(), |m, u| seen_with(&m, *u, &to));
    ok(DuelState { seen: Rc::new(seen), ..s.clone() })
}

// ---- helpers -----------------------------------------------------------------------------------------------------

/// `positionFor(to, wanted, card, fromField)`: the position a card lands in.
#[must_use]
pub fn position_for(
    to: &Place,
    wanted: Option<CardPosition>,
    card: Option<&CardInst>,
    from_field: bool,
) -> CardPosition {
    match to {
        Place::Zone(z) => match z.kind {
            ZoneKind::Spell | ZoneKind::Field => {
                let up = wanted.map_or_else(
                    || if from_field && let Some(c) = card { c.face_up() } else { true },
                    CardPosition::face_up,
                );
                if up { CardPosition::FaceUpAtk } else { CardPosition::FaceDownAtk }
            }
            ZoneKind::Monster | ZoneKind::Emz => wanted.unwrap_or_else(|| match card {
                Some(c) if from_field && c.pos != CardPosition::FaceDownAtk => c.pos,
                _ => CardPosition::FaceUpAtk,
            }),
        },
        Place::Pile(p) => match p.kind {
            PileKind::Gy | PileKind::Hand => CardPosition::FaceUpAtk,
            PileKind::Deck => CardPosition::FaceDownDef,
            PileKind::Extra | PileKind::Banished => {
                if wanted.is_some_and(|w| !w.face_up()) {
                    CardPosition::FaceDownDef
                } else if p.kind == PileKind::Banished || wanted.is_some_and(CardPosition::face_up) {
                    CardPosition::FaceUpAtk
                } else {
                    CardPosition::FaceDownDef
                }
            }
        },
        Place::Under(_) | Place::Void => CardPosition::FaceUpAtk,
    }
}

/// `zoneCount(kind)`.
#[must_use]
pub fn zone_count(kind: ZoneKind) -> i32 {
    match kind {
        ZoneKind::Monster | ZoneKind::Spell => 5,
        ZoneKind::Emz => 2,
        ZoneKind::Field => 1,
    }
}

/// `dropUid`: no arrow from `uid`, and `uid` out of every arrow's targets (its first time only), an arrow left with
/// none gone.
fn drop_uid(arrows: &[Arrow], uid: i32) -> Vec<Arrow> {
    arrows
        .iter()
        .filter(|ar| ar.from != Some(uid))
        .map(|ar| Arrow { to: minus_first(&ar.to, uid), ..ar.clone() })
        .filter(|ar| !ar.to.is_empty())
        .collect()
}

/// `List - element`: the first time it stands taken out.
pub(crate) fn minus_first(list: &[i32], uid: i32) -> Vec<i32> {
    let mut out = list.to_vec();
    if let Some(i) = out.iter().position(|u| *u == uid) {
        out.remove(i);
    }
    out
}

/// `distinct()`, `toSet()`: each value once, in its first place.
pub(crate) fn distinct(list: &[i32]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::with_capacity(list.len());
    for u in list {
        if !out.contains(u) {
            out.push(*u);
        }
    }
    out
}

fn set_plus(set: &Set<i32>, value: i32) -> Set<i32> {
    let mut out = set.0.clone();
    if !out.contains(&value) {
        out.push(value);
    }
    Set(out)
}

fn set_minus(set: &Set<i32>, value: i32) -> Set<i32> {
    Set(set.0.iter().copied().filter(|v| *v != value).collect())
}

fn map_minus<V: Clone>(map: &Map<i32, V>, key: i32) -> Map<i32, V> {
    Map(map.0.iter().filter(|(k, _)| *k != key).cloned().collect())
}

fn map_minus_all<V: Clone>(map: &Map<i32, V>, keys: &[i32]) -> Map<i32, V> {
    Map(map.0.iter().filter(|(k, _)| !keys.contains(k)).cloned().collect())
}

/// `Map.with(uid, seats)`: the seats that know `uid`, these added; none left takes the entry out.
fn seen_with(map: &Map<i32, Set<i32>>, uid: i32, seats: &[i32]) -> Map<i32, Set<i32>> {
    let mut all: Vec<i32> = map.0.iter().find(|(k, _)| *k == uid).map(|(_, v)| v.0.clone()).unwrap_or_default();
    for s in seats {
        if !all.contains(s) {
            all.push(*s);
        }
    }
    if all.is_empty() {
        return map_minus(map, uid);
    }
    let mut out = map.0.clone();
    match out.iter_mut().find(|(k, _)| *k == uid) {
        Some(entry) => entry.1 = Set(all),
        None => out.push((uid, Set(all))),
    }
    Map(out)
}

/// `withSeat(i, f)`: the seats a new list, seat `i` made `f` of it.
pub(crate) fn with_seat(s: &DuelState, i: i32, f: impl Fn(&SeatState) -> SeatState) -> DuelState {
    let seats = s
        .seats
        .iter()
        .enumerate()
        .map(|(j, seat)| if Some(j) == usize::try_from(i).ok() { Rc::new(f(seat)) } else { seat.clone() });
    DuelState { seats: Rc::new(seats.collect()), ..s.clone() }
}

/// `withCard(uid, f)`: the card made `f` of it, in its place, the cards kept as a `CardMap`.
pub(crate) fn with_card(s: &DuelState, uid: i32, f: impl FnOnce(&CardInst) -> CardInst) -> Result<DuelState, Thrown> {
    let card = f(s.card_value(uid)?);
    Ok(DuelState { cards: Rc::new(s.cards.with(uid, card)), ..s.clone() })
}

/// `inZone(zone, uid)`.
pub(crate) fn in_zone(s: &DuelState, zone: &Zone, uid: i32) -> DuelState {
    let put = |list: &[Option<i32>]| -> Vec<Option<i32>> {
        list.iter()
            .enumerate()
            .map(|(i, u)| if usize::try_from(zone.index).ok() == Some(i) { Some(uid) } else { *u })
            .collect()
    };
    match zone.kind {
        ZoneKind::Emz => DuelState { emz: Rc::new(put(&s.emz)), ..s.clone() },
        ZoneKind::Monster => {
            with_seat(s, zone.seat, |it| SeatState { monsters: Rc::new(put(&it.monsters)), ..it.clone() })
        }
        ZoneKind::Spell => with_seat(s, zone.seat, |it| SeatState { spells: Rc::new(put(&it.spells)), ..it.clone() }),
        ZoneKind::Field => with_seat(s, zone.seat, |it| SeatState { field: Some(uid), ..it.clone() }),
    }
}

/// `insertInPile(seat, kind, uid, at)`: at none its natural place, below 0 the bottom, else before index `at`.
pub(crate) fn insert_in_pile(s: &DuelState, seat: i32, kind: PileKind, uid: i32, at: Option<i32>) -> DuelState {
    with_seat(s, seat, |st| {
        let mut list = st.pile(kind).to_vec();
        let index = match at {
            None => {
                if kind == PileKind::Hand {
                    list.len()
                } else {
                    0
                }
            }
            Some(at) => usize::try_from(at).map_or(list.len(), |at| at.min(list.len())),
        };
        list.insert(index, uid);
        st.with_pile(kind, list)
    })
}

/// `without(uid, from)`: `uid` lifted out of `from`.
pub(crate) fn without(s: &DuelState, uid: i32, from: &Place) -> Result<DuelState, Thrown> {
    let clear = |list: &[Option<i32>]| -> Vec<Option<i32>> {
        list.iter().map(|u| if *u == Some(uid) { None } else { *u }).collect()
    };
    Ok(match from {
        Place::Zone(z) => match z.kind {
            ZoneKind::Emz => DuelState { emz: Rc::new(clear(&s.emz)), ..s.clone() },
            ZoneKind::Monster => {
                with_seat(s, z.seat, |it| SeatState { monsters: Rc::new(clear(&it.monsters)), ..it.clone() })
            }
            ZoneKind::Spell => {
                with_seat(s, z.seat, |it| SeatState { spells: Rc::new(clear(&it.spells)), ..it.clone() })
            }
            ZoneKind::Field => with_seat(s, z.seat, |it| SeatState { field: None, ..it.clone() }),
        },
        Place::Pile(p) => with_seat(s, p.seat, |it| it.with_pile(p.kind, minus_first(it.pile(p.kind), uid))),
        Place::Under(u) => with_card(s, u.host, |it| CardInst { under: minus_first(&it.under, uid), ..it.clone() })?,
        Place::Void => s.clone(),
    })
}

/// `DuelRandom`: chance, written down.
pub struct DuelRandom;

impl DuelRandom {
    /// `riffle(list, seed)`: Fisher-Yates from the last place down, the first place drawn for too.
    #[must_use]
    pub fn riffle<T: Clone>(list: &[T], seed: i64) -> Vec<T> {
        let mut shuffled = list.to_vec();
        let mut random = Random::new(seed);
        for i in (0..shuffled.len()).rev() {
            let bound = i32::try_from(i + 1).expect("a list the size of an Int");
            let j = usize::try_from(random.next_int_until(bound)).expect("not below 0");
            shuffled.swap(i, j);
        }
        shuffled
    }

    /// `forEntry(seed, i)`: the dice for log entry `i` of a duel seeded `seed`.
    #[must_use]
    pub fn for_entry(seed: i64, i: i32) -> Random {
        Random::new(seed.wrapping_mul(1_000_003).wrapping_add(i64::from(i).wrapping_mul(7_919)).wrapping_add(17))
    }

    /// `forRoll(seed, n)`: the dice for the `n`th thing left to chance in a duel.
    #[must_use]
    pub fn for_roll(seed: i64, n: i32) -> Random {
        Self::for_entry(seed, n)
    }

    /// `rolls(a)`: whether `a` leaves something to chance, to be stamped.
    #[must_use]
    pub fn rolls(a: &DuelAction) -> bool {
        matches!(
            a,
            DuelAction::Shuffle(_)
                | DuelAction::Coin(_)
                | DuelAction::Dice(_)
                | DuelAction::Pick(_)
                | DuelAction::OpeningRoll(_)
        )
    }

    /// `stamp(a, random)`: what `a` leaves to chance filled in; anything else as it came.
    #[must_use]
    pub fn stamp(a: &DuelAction, random: &mut Random) -> DuelAction {
        match a {
            DuelAction::Shuffle(sh) => DuelAction::Shuffle(action::Shuffle { salt: random.next_long(), ..sh.clone() }),
            // The value first, then the throw when no hand made one: what it reads is what it read before throws.
            DuelAction::Coin(c) => {
                let heads = random.next_boolean();
                let toss = c.toss.filter(Toss::valid).map_or_else(|| Toss::random_coin(random), |t| t.rounded());
                DuelAction::Coin(action::Coin { heads, toss: Some(toss), ..c.clone() })
            }
            DuelAction::Dice(d) => {
                let value = random.next_int_range(1, 7);
                let toss = d.toss.filter(Toss::valid).map_or_else(|| Toss::random_die(random), |t| t.rounded());
                DuelAction::Dice(action::Dice { value, toss: Some(toss), ..d.clone() })
            }
            DuelAction::Pick(p) => DuelAction::Pick(action::Pick { salt: random.next_long(), ..p.clone() }),
            // The opening roll's two dice, and a throw for them when no hand made one: the values first.
            DuelAction::OpeningRoll(o) => {
                let values = vec![random.next_int_range(1, 7), random.next_int_range(1, 7)];
                let toss =
                    o.toss.as_ref().filter(|t| t.valid()).map_or_else(|| DiceThrow::random(random), DiceThrow::rounded);
                DuelAction::OpeningRoll(action::OpeningRoll { values, toss: Some(toss), ..o.clone() })
            }
            other => other.clone(),
        }
    }
}
