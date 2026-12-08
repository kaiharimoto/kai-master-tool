//! `core/duel/DuelRules.kt`, ported line for line for the actions the engine makes (the trace's kinds): physics only,
//! never card text. Each function keeps Kotlin's order of copies, so the same objects are shared and the same are made.

use crate::random::KRandom;
use crate::state::*;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Action {
    Move { uid: i32, to: Place, pos: Option<Pos>, over: bool },
    Draw { seat: i32, n: i32 },
    Shuffle { seat: i32, pile: PileKind, salt: i64 },
    Position { uid: i32, pos: Pos },
    Counter { uid: i32, delta: i32, kind: Rc<str> },
    Token { seat: i32, to: Place, pos: Pos, code: i32, name: Rc<str>, atk: Option<i32>, def: Option<i32>, uid: Option<i32> },
    Lp { seat: i32, delta: i32, set: Option<i32> },
    Phase(Phase),
    EndTurn,
    Lock { seat: i32, text: Rc<str>, until: Rc<str>, id: Option<i32> },
    Unlock { id: i32 },
    ChainAdd { seat: i32, uid: Option<i32>, note: Rc<str>, targets: Rc<Vec<i32>> },
    ChainResolve,
    ChainClear,
    Negate { seat: i32, link: i32 },
    Keep { uid: i32 },
    Target { seat: i32, from: Option<i32>, to: Rc<Vec<i32>>, on: bool },
    Attack { seat: i32, attacker: i32, target: Option<i32> },
    Reveal { seat: i32, uids: Rc<Vec<i32>>, to: Option<i32> },
    Answer,
    /// Talk: chat, a note, a ping. The table is unchanged.
    Social,
}

pub type Outcome = Result<Rc<DuelState>, &'static str>;

const UNTIL_CHAIN: &str = "chain";
const UNTIL_DUEL: &str = "duel";

pub fn apply(s: &Rc<DuelState>, a: &Action) -> Outcome {
    let out = applied(s, a)?;
    out.made_from(s);
    Ok(out)
}

fn ok(s: DuelState) -> Outcome {
    Ok(Rc::new(s))
}

fn seat_ok(s: &DuelState, seat: i32) -> Result<(), &'static str> {
    if seat < 0 || seat as usize >= s.seats.len() {
        Err("No such seat")
    } else {
        Ok(())
    }
}

fn applied(s: &Rc<DuelState>, a: &Action) -> Outcome {
    match a {
        Action::Move { uid, to, pos, over } => mv(s, *uid, *to, *pos, *over),
        Action::Draw { seat, n } => draw(s, *seat, *n),
        Action::Shuffle { seat, pile, salt } => shuffle(s, *seat, *pile, *salt),
        Action::Position { uid, pos } => position(s, *uid, *pos),
        Action::Counter { uid, delta, kind } => counter(s, *uid, *delta, kind),
        Action::Token { seat, to, pos, code, name, atk, def, uid } => token(s, *seat, *to, *pos, *code, name, *atk, *def, *uid),
        Action::Lp { seat, delta, set } => {
            seat_ok(s, *seat)?;
            let mut n = (**s).clone();
            n.seats = with_seat(s, *seat as usize, |st| {
                let mut st = st.clone();
                st.lp = (set.map(|x| x as i64).unwrap_or(st.lp as i64 + *delta as i64)).clamp(0, i32::MAX as i64) as i32;
                st
            });
            ok(n)
        }
        Action::Phase(p) => {
            let mut n = (**s).clone();
            n.phase = *p;
            n.proposal = None;
            ok(n)
        }
        Action::EndTurn => {
            let mut n = rehidden(s);
            n.turn = s.turn + 1;
            n.active = if s.solo { s.active } else { 1 - s.active };
            n.phase = Phase::Draw;
            n.chain = Rc::new(Vec::new());
            n.arrows = Rc::new(Vec::new());
            n.window = false;
            n.proposal = None;
            n.resolved = Rc::new(Vec::new());
            n.attacks = Rc::new(Vec::new());
            n.locks = Rc::new(s.locks.iter().filter(|l| &*l.until == UNTIL_DUEL).cloned().collect());
            ok(n)
        }
        Action::Lock { seat, text, until, id } => {
            seat_ok(s, *seat)?;
            if text.trim().is_empty() {
                return Err("Lock what?");
            }
            let id = id.unwrap_or_else(|| s.locks.iter().map(|l| l.id).max().unwrap_or(0) + 1);
            if s.locks.iter().any(|l| l.id == id) {
                return Err("Lock is already written");
            }
            let mut n = (**s).clone();
            let mut locks = (*s.locks).clone();
            locks.push(Lock { id, seat: *seat, text: Rc::from(text.trim()), until: until.clone() });
            n.locks = Rc::new(locks);
            n.last_lock = s.last_lock.max(id);
            ok(n)
        }
        Action::Unlock { id } => {
            if !s.locks.iter().any(|l| l.id == *id) {
                return Err("No lock");
            }
            let mut n = (**s).clone();
            n.locks = Rc::new(s.locks.iter().filter(|l| l.id != *id).cloned().collect());
            ok(n)
        }
        Action::ChainAdd { seat, uid, note, targets } => {
            seat_ok(s, *seat)?;
            if let Some(u) = uid {
                if !s.cards.contains(*u) {
                    return Err("No such card");
                }
            }
            let arrows = if !targets.is_empty() {
                let mut v = (*s.arrows).clone();
                v.push(Arrow { seat: *seat, from: *uid, to: targets.clone() });
                Rc::new(v)
            } else {
                s.arrows.clone()
            };
            let resolved = if s.chain.is_empty() { Rc::new(Vec::new()) } else { s.resolved.clone() };
            let mut chain = (*s.chain).clone();
            chain.push(ChainLink { seat: *seat, uid: *uid, note: note.clone(), targets: targets.clone(), negated: false });
            let mut n = (**s).clone();
            n.chain = Rc::new(chain);
            n.arrows = arrows;
            n.resolved = resolved;
            ok(n)
        }
        Action::ChainResolve => {
            let top = match s.chain.last() {
                Some(t) => t.clone(),
                None => return Err("There is no chain to resolve"),
            };
            let chain: Vec<ChainLink> = s.chain[..s.chain.len() - 1].to_vec();
            let empty = chain.is_empty();
            let mut n = if empty { rehidden(s) } else { (**s).clone() };
            n.chain = Rc::new(chain);
            n.arrows = Rc::new(s.arrows.iter().filter(|a| !(top.uid.is_some() && a.from == top.uid)).cloned().collect());
            n.locks = if empty { Rc::new(s.locks.iter().filter(|l| &*l.until != UNTIL_CHAIN).cloned().collect()) } else { s.locks.clone() };
            n.resolved = match top.uid {
                Some(u) if !s.resolved.contains(&u) => {
                    let mut v = (*s.resolved).clone();
                    v.push(u);
                    Rc::new(v)
                }
                _ => s.resolved.clone(),
            };
            ok(n)
        }
        Action::ChainClear => {
            let links: Vec<i32> = s.chain.iter().filter_map(|l| l.uid).collect();
            let mut n = rehidden(s);
            n.chain = Rc::new(Vec::new());
            n.arrows = Rc::new(s.arrows.iter().filter(|a| !a.from.map_or(false, |f| links.contains(&f))).cloned().collect());
            n.locks = Rc::new(s.locks.iter().filter(|l| &*l.until != UNTIL_CHAIN).cloned().collect());
            n.resolved = Rc::new(Vec::new());
            ok(n)
        }
        Action::Keep { uid } => {
            let mut n = (**s).clone();
            n.resolved = Rc::new(s.resolved.iter().copied().filter(|u| u != uid).collect());
            ok(n)
        }
        Action::Negate { seat, link } => {
            seat_ok(s, *seat)?;
            if *link < 1 || *link as usize > s.chain.len() {
                return Err("There is no such Chain Link");
            }
            if s.chain[*link as usize - 1].negated {
                return Err("Chain Link is negated already");
            }
            let mut n = (**s).clone();
            n.chain = Rc::new(
                s.chain.iter().enumerate().map(|(i, l)| if i == *link as usize - 1 { ChainLink { negated: true, ..l.clone() } } else { l.clone() }).collect(),
            );
            ok(n)
        }
        Action::Target { seat, from, to, on } => {
            seat_ok(s, *seat)?;
            let mut n = (**s).clone();
            if *on {
                if to.is_empty() {
                    return Err("Target at least one card");
                }
                if to.iter().any(|u| !s.cards.contains(*u)) {
                    return Err("No such card");
                }
                let mut v = (*s.arrows).clone();
                v.push(Arrow { seat: *seat, from: *from, to: to.clone() });
                n.arrows = Rc::new(v);
            } else {
                n.arrows = Rc::new(s.arrows.iter().filter(|a| !(a.seat == *seat && a.from == *from && (to.is_empty() || a.to == *to))).cloned().collect());
            }
            ok(n)
        }
        Action::Attack { seat, attacker, target } => {
            seat_ok(s, *seat)?;
            if s.phase != Phase::Battle {
                return Err("Attacks are declared in the Battle Phase");
            }
            if !s.solo && s.active != *seat {
                return Err("Only the turn player attacks");
            }
            let att = s.cards.get(*attacker).ok_or("No such card")?;
            match s.place_of(*attacker) {
                Some(Place::Zone { kind: ZoneKind::Monster | ZoneKind::Emz, .. }) if att.controller == *seat => {}
                _ => return Err("Only a monster you control attacks"),
            }
            if !att.face_up() || att.defense() {
                return Err("A monster attacks in face-up Attack Position");
            }
            if let Some(t) = target {
                let tc = s.cards.get(*t).ok_or("No such card")?;
                match s.place_of(*t) {
                    Some(Place::Zone { kind: ZoneKind::Monster | ZoneKind::Emz, .. }) if tc.controller != *seat => {}
                    _ => return Err("It attacks a monster the other player controls"),
                }
            }
            let mut n = (**s).clone();
            let mut v = (*s.attacks).clone();
            v.push(Attack { seat: *seat, attacker: *attacker, target: *target });
            n.attacks = Rc::new(v);
            ok(n)
        }
        Action::Reveal { seat, uids, to } => {
            seat_ok(s, *seat)?;
            if uids.is_empty() {
                return Err("Reveal at least one card");
            }
            if uids.iter().any(|u| !s.cards.contains(*u)) {
                return Err("No such card");
            }
            let to_set: Vec<i32> = match to {
                Some(t) => vec![*t],
                None => vec![0, 1],
            };
            let kept: Vec<i32> = uids.iter().copied().filter(|u| !matches!(s.place_of(*u), Some(Place::Pile { kind: PileKind::Hand, .. }))).collect();
            let mut seen = s.seen.clone();
            for u in kept {
                seen = seen_with(&seen, u, &to_set);
            }
            let mut n = (**s).clone();
            n.seen = seen;
            ok(n)
        }
        Action::Answer => {
            let mut n = (**s).clone();
            n.window = false;
            ok(n)
        }
        Action::Social => ok((**s).clone()),
    }
}

// ---- cards ----------------------------------------------------------------------------------------------------------

fn mv(s: &Rc<DuelState>, uid: i32, to_req: Place, want: Option<Pos>, over: bool) -> Outcome {
    let card = s.cards.get(uid).ok_or("No such card")?.clone();
    let from = s.place_of(uid).ok_or("That card has left the duel")?;
    let to: Place = match to_req {
        Place::Pile { kind, at, .. } => {
            if card.token {
                Place::Void
            } else {
                Place::Pile { seat: card.owner, kind, at }
            }
        }
        Place::Zone { seat, kind, index } => {
            if !(0..=1).contains(&seat) || index < 0 || index >= zone_count(kind) {
                return Err("No such zone");
            }
            let there = s.at(seat, kind, index);
            if let Some(t) = there {
                if t != uid && !(over && (kind == ZoneKind::Monster || kind == ZoneKind::Emz)) {
                    return Err("That zone is taken");
                }
                if over && s.cards.get(t).unwrap().under.contains(&uid) {
                    return Err("A material cannot go on top of its own card");
                }
            }
            to_req
        }
        Place::Under { host, index } => {
            let h = s.cards.get(host).ok_or("No such card to attach to")?;
            if host == uid {
                return Err("A card cannot be its own material");
            }
            if !matches!(s.place_of(host), Some(Place::Zone { .. })) {
                return Err("Materials go under a card on the field");
            }
            if h.under.contains(&uid) && index == -1 {
                return Err("It is already a material of that card");
            }
            to_req
        }
        Place::Void => {
            if card.token {
                Place::Void
            } else {
                return Err("Only a token leaves the duel");
            }
        }
    };
    if let (Place::Zone { .. }, Place::Zone { .. }) = (to, from) {
        if to == from && want.is_none() {
            return Err("It is already there");
        }
    }

    let knowers = knowers(s, uid, Some(from));
    let mut next = without(s, uid, from);
    let covered = match to {
        Place::Zone { seat, kind, index } if over => s.at(seat, kind, index).filter(|&c| c != uid),
        _ => None,
    };
    let beneath: Vec<i32> = match covered {
        Some(c) => {
            let mut v = vec![c];
            v.extend(next.cards.get(c).unwrap().under.iter().copied());
            v
        }
        None => Vec::new(),
    };
    if let Some(c) = covered {
        let n0 = without(&next, c, to);
        let mut n1 = with_card(&n0, c, |it| CardInst { under: Rc::new(Vec::new()), counters: Rc::new(Vec::new()), controller: it.owner, ..it.clone() });
        n1.arrows = drop_uid(&n1.arrows, c);
        n1.attacks = Rc::new(n1.attacks.iter().filter(|a| a.attacker != c).cloned().collect());
        next = n1;
    }
    let materials = next.cards.get(uid).unwrap().under.clone();
    if !materials.is_empty() && !matches!(to, Place::Zone { .. }) {
        next = with_card(&next, uid, |it| CardInst { under: Rc::new(Vec::new()), ..it.clone() });
        if let Place::Under { host, .. } = to {
            next = with_card(&next, host, |it| {
                let mut u = (*it.under).clone();
                u.extend(materials.iter().copied());
                CardInst { under: Rc::new(u), ..it.clone() }
            });
        } else {
            for &m in materials.iter() {
                let mat = next.cards.get(m).unwrap().clone();
                next = if mat.token {
                    let mut n = next.clone();
                    n.cards = Rc::new(next.cards.without(m));
                    n
                } else {
                    let n = insert_in_pile(&next, mat.owner, PileKind::Gy, m, Some(0));
                    with_card(&n, m, |it| CardInst { pos: Pos::FaceUpAtk, controller: it.owner, ..it.clone() })
                };
            }
        }
    }

    if to == Place::Void {
        let mut n = next.clone();
        n.cards = Rc::new(next.cards.without(uid));
        n.seen = Rc::new({
            let mut m = (*next.seen).clone();
            m.remove(&uid);
            m
        });
        n.arrows = drop_uid(&next.arrows, uid);
        n.resolved = Rc::new(next.resolved.iter().copied().filter(|&u| u != uid).collect());
        n.attacks = Rc::new(next.attacks.iter().filter(|a| a.attacker != uid).cloned().collect());
        return ok(n);
    }
    let on_field = matches!(from, Place::Zone { .. });
    let pos = position_for(&to, want, Some(&card), on_field);
    if let Place::Pile { kind: PileKind::Extra, .. } = to {
        if !card.extra_deck && !pos.face_up() {
            return Err("A Main Deck card goes to the Extra Deck only face-up");
        }
    }
    next = match to {
        Place::Zone { seat, kind, index } => {
            let n = in_zone(&next, seat, kind, index, uid);
            if beneath.is_empty() {
                n
            } else {
                with_card(&n, uid, |it| {
                    let mut u = (*it.under).clone();
                    u.extend(beneath.iter().copied());
                    CardInst { under: Rc::new(u), ..it.clone() }
                })
            }
        }
        Place::Pile { seat, kind, at } => insert_in_pile(&next, seat, kind, uid, at),
        Place::Under { host, index } => with_card(&next, host, |h| {
            let mut under = (*h.under).clone();
            if index < 0 || index as usize > under.len() {
                under.push(uid)
            } else {
                under.insert(index as usize, uid)
            }
            CardInst { under: Rc::new(under), ..h.clone() }
        }),
        Place::Void => next,
    };
    let stays = matches!(to, Place::Zone { .. }) && on_field;
    let controller_to = if let Place::Zone { seat, .. } = to { Some(seat) } else { None };
    next = with_card(&next, uid, |it| CardInst {
        pos,
        controller: controller_to.unwrap_or(it.owner),
        counters: if stays { it.counters.clone() } else { Rc::new(Vec::new()) },
        ..it.clone()
    });
    let into_hand = matches!(to, Place::Pile { kind: PileKind::Hand, .. });
    if into_hand || hides_on_set(&Some(from), &to, pos) {
        let mut m = (*next.seen).clone();
        m.remove(&uid);
        next.seen = Rc::new(m);
    } else {
        next.seen = seen_with(&next.seen, uid, &knowers);
    }
    if !matches!(to, Place::Zone { .. }) {
        next.arrows = drop_uid(&next.arrows, uid);
        next.resolved = Rc::new(next.resolved.iter().copied().filter(|&u| u != uid).collect());
        next.attacks = Rc::new(next.attacks.iter().filter(|a| a.attacker != uid).cloned().collect());
    }
    if let Place::Pile { seat: fs, kind: PileKind::Hand, .. } = from {
        let same_hand = matches!(to, Place::Pile { kind: PileKind::Hand, seat, .. } if seat == fs);
        if !same_hand {
            let mut list = (*next.seats[fs as usize].hand).clone();
            list.push(uid);
            next = reveiled(&next, &list);
        }
    }
    ok(next)
}

fn hides_on_set(from: &Option<Place>, to: &Place, pos: Pos) -> bool {
    matches!(from, Some(Place::Pile { kind: PileKind::Hand, .. })) && matches!(to, Place::Zone { .. }) && !pos.face_up()
}

fn draw(s: &Rc<DuelState>, seat: i32, n: i32) -> Outcome {
    seat_ok(s, seat)?;
    if n < 1 {
        return Err("Draw at least one card");
    }
    let deck = &s.seats[seat as usize].deck;
    if (deck.len() as i32) < n {
        return Err("The deck holds too few");
    }
    let drawn: Vec<i32> = deck[..n as usize].to_vec();
    let mut next = (**s).clone();
    next.seats = with_seat(s, seat as usize, |st| {
        let mut st = st.clone();
        st.deck = Rc::new(st.deck[n as usize..].to_vec());
        let mut h = (*st.hand).clone();
        h.extend(drawn.iter().copied());
        st.hand = Rc::new(h);
        st
    });
    for &u in drawn.iter() {
        next = with_card(&next, u, |it| CardInst { pos: Pos::FaceUpAtk, ..it.clone() });
    }
    let mut m = (*next.seen).clone();
    for u in drawn.iter() {
        m.remove(u);
    }
    next.seen = Rc::new(m);
    ok(next)
}

fn shuffle(s: &Rc<DuelState>, seat: i32, pile: PileKind, salt: i64) -> Outcome {
    seat_ok(s, seat)?;
    if pile == PileKind::Gy || pile == PileKind::Banished {
        return Err("Only a deck, a hand or an Extra Deck is shuffled");
    }
    let list = s.seats[seat as usize].pile(pile).clone();
    let shuffled = riffle(&list, salt);
    let mut n = (**s).clone();
    n.seats = with_seat(s, seat as usize, |st| st.with_pile(pile, Rc::new(shuffled.clone())));
    let mut m = (*s.seen).clone();
    for u in list.iter() {
        m.remove(u);
    }
    n.seen = Rc::new(m);
    ok(reveiled(&n, &list))
}

/// `DuelRandom.riffle`: Fisher-Yates with Kotlin's `Random(seed)`.
pub fn riffle(list: &[i32], seed: i64) -> Vec<i32> {
    let mut v = list.to_vec();
    let mut r = KRandom::new(seed);
    for i in (0..v.len()).rev() {
        let j = r.next_int_until(i as i32 + 1) as usize;
        v.swap(i, j);
    }
    v
}

fn position(s: &Rc<DuelState>, uid: i32, want: Pos) -> Outcome {
    let place = match s.place_of(uid) {
        Some(p @ Place::Zone { .. }) => p,
        _ => return Err("Only a card on the field changes position"),
    };
    let card = s.cards.get(uid).unwrap().clone();
    let pos = position_for(&place, Some(want), Some(&card), true);
    if pos == card.pos {
        return Err("It is already in that position");
    }
    let k = knowers(s, uid, Some(place));
    let mut n = with_card(s, uid, |it| CardInst { pos, ..it.clone() });
    n.seen = seen_with(&n.seen, uid, &k);
    ok(n)
}

fn counter(s: &Rc<DuelState>, uid: i32, delta: i32, kind: &Rc<str>) -> Outcome {
    let card = s.cards.get(uid).ok_or("No such card")?;
    if !matches!(s.place_of(uid), Some(Place::Zone { .. })) {
        return Err("Counters sit on cards on the field");
    }
    let have = card.counters.iter().find(|(k, _)| k == kind).map(|(_, v)| *v).unwrap_or(0);
    let n = have + delta;
    if n < 0 {
        return Err("It has no counters to remove");
    }
    ok(with_card(s, uid, |it| {
        let mut c: Vec<(Rc<str>, i32)> = it.counters.iter().filter(|(k, _)| k != kind).cloned().collect();
        if n != 0 {
            match it.counters.iter().position(|(k, _)| k == kind) {
                Some(i) => c.insert(i, (kind.clone(), n)),
                None => c.push((kind.clone(), n)),
            }
        }
        CardInst { counters: Rc::new(c), ..it.clone() }
    }))
}

#[allow(clippy::too_many_arguments)]
fn token(s: &Rc<DuelState>, seat: i32, to: Place, pos: Pos, code: i32, name: &Rc<str>, atk: Option<i32>, def: Option<i32>, uid: Option<i32>) -> Outcome {
    seat_ok(s, seat)?;
    let (zs, kind, index) = match to {
        Place::Zone { seat, kind, index } => (seat, kind, index),
        _ => return Err("A token goes to a zone"),
    };
    if kind == ZoneKind::Field {
        return Err("A token goes to a Monster Zone");
    }
    if index < 0 || index >= zone_count(kind) {
        return Err("No such zone");
    }
    if s.at(zs, kind, index).is_some() {
        return Err("That zone is taken");
    }
    let uid = uid.unwrap_or(s.next_uid);
    if s.cards.contains(uid) {
        return Err("That token is already on the table");
    }
    let card = CardInst {
        uid,
        code,
        owner: seat,
        controller: zs,
        pos: position_for(&to, Some(pos), None, false),
        counters: Rc::new(Vec::new()),
        token: true,
        name: Some(name.clone()),
        under: Rc::new(Vec::new()),
        atk,
        def,
        extra_deck: false,
    };
    let mut n = (**s).clone();
    let mut held = s.cards.held.clone();
    held.push(Rc::new(card));
    n.cards = Rc::new(CardMap::of(held));
    n.next_uid = s.next_uid.max(uid + 1);
    ok(in_zone(&n, zs, kind, index, uid))
}

// ---- helpers --------------------------------------------------------------------------------------------------------

pub fn position_for(to: &Place, wanted: Option<Pos>, card: Option<&CardInst>, from_field: bool) -> Pos {
    match *to {
        Place::Zone { kind, .. } => match kind {
            ZoneKind::Spell | ZoneKind::Field => {
                let up = wanted.map(|w| w.face_up()).unwrap_or_else(|| if from_field && card.is_some() { card.unwrap().face_up() } else { true });
                if up {
                    Pos::FaceUpAtk
                } else {
                    Pos::FaceDownAtk
                }
            }
            ZoneKind::Monster | ZoneKind::Emz => wanted.unwrap_or_else(|| match card {
                Some(c) if from_field && c.pos != Pos::FaceDownAtk => c.pos,
                _ => Pos::FaceUpAtk,
            }),
        },
        Place::Pile { kind, .. } => match kind {
            PileKind::Gy | PileKind::Hand => Pos::FaceUpAtk,
            PileKind::Deck => Pos::FaceDownDef,
            PileKind::Extra | PileKind::Banished => {
                if wanted.map(|w| !w.face_up()) == Some(true) {
                    Pos::FaceDownDef
                } else if kind == PileKind::Banished || wanted.map(|w| w.face_up()) == Some(true) {
                    Pos::FaceUpAtk
                } else {
                    Pos::FaceDownDef
                }
            }
        },
        Place::Under { .. } | Place::Void => Pos::FaceUpAtk,
    }
}

pub fn zone_count(kind: ZoneKind) -> i32 {
    match kind {
        ZoneKind::Monster | ZoneKind::Spell => ZONES as i32,
        ZoneKind::Emz => 2,
        ZoneKind::Field => 1,
    }
}

fn drop_uid(arrows: &Rc<Vec<Arrow>>, uid: i32) -> Rc<Vec<Arrow>> {
    Rc::new(
        arrows
            .iter()
            .filter_map(|a| {
                if a.from == Some(uid) {
                    None
                } else {
                    let to: Vec<i32> = a.to.iter().copied().filter(|&u| u != uid).collect();
                    if to.is_empty() {
                        None
                    } else {
                        Some(Arrow { seat: a.seat, from: a.from, to: Rc::new(to) })
                    }
                }
            })
            .collect(),
    )
}

/// `Map<Int, Set<Int>>.with`: the seats that know [uid], added to; a new map.
fn seen_with(seen: &Rc<Seen>, uid: i32, seats: &[i32]) -> Rc<Seen> {
    let mut all: Vec<i32> = seen.get(&uid).map(|v| (**v).clone()).unwrap_or_default();
    for s in seats {
        if !all.contains(s) {
            all.push(*s)
        }
    }
    let mut m = (**seen).clone();
    if all.is_empty() {
        m.remove(&uid);
    } else {
        m.insert(uid, Rc::new(all));
    }
    Rc::new(m)
}

fn with_seat(s: &DuelState, i: usize, f: impl FnOnce(&SeatState) -> SeatState) -> Rc<Vec<Rc<SeatState>>> {
    let mut f = Some(f);
    Rc::new(s.seats.iter().enumerate().map(|(j, seat)| if j == i { Rc::new((f.take().unwrap())(seat)) } else { seat.clone() }).collect())
}

fn with_card(s: &DuelState, uid: i32, f: impl FnOnce(&CardInst) -> CardInst) -> DuelState {
    let c = f(s.cards.get(uid).unwrap());
    let mut n = s.clone();
    n.cards = Rc::new(s.cards.with(uid, c));
    n
}

fn in_zone(s: &DuelState, seat: i32, kind: ZoneKind, index: i32, uid: i32) -> DuelState {
    let mut n = s.clone();
    let set = |v: &Vec<Option<i32>>| -> Rc<Vec<Option<i32>>> { Rc::new(v.iter().enumerate().map(|(i, u)| if i as i32 == index { Some(uid) } else { *u }).collect()) };
    match kind {
        ZoneKind::Emz => n.emz = set(&s.emz),
        ZoneKind::Monster => n.seats = with_seat(s, seat as usize, |st| SeatState { monsters: set(&st.monsters), ..st.clone() }),
        ZoneKind::Spell => n.seats = with_seat(s, seat as usize, |st| SeatState { spells: set(&st.spells), ..st.clone() }),
        ZoneKind::Field => n.seats = with_seat(s, seat as usize, |st| SeatState { field: Some(uid), ..st.clone() }),
    }
    n
}

fn insert_in_pile(s: &DuelState, seat: i32, kind: PileKind, uid: i32, at: Option<i32>) -> DuelState {
    let mut n = s.clone();
    n.seats = with_seat(s, seat as usize, |st| {
        let mut list = (**st.pile(kind)).clone();
        let index = match at {
            None => {
                if kind == PileKind::Hand {
                    list.len()
                } else {
                    0
                }
            }
            Some(a) if a < 0 => list.len(),
            Some(a) => (a as usize).min(list.len()),
        };
        list.insert(index, uid);
        st.with_pile(kind, Rc::new(list))
    });
    n
}

fn without(s: &DuelState, uid: i32, from: Place) -> DuelState {
    let mut n = s.clone();
    let clear = |v: &Vec<Option<i32>>| -> Rc<Vec<Option<i32>>> { Rc::new(v.iter().map(|u| if *u == Some(uid) { None } else { *u }).collect()) };
    match from {
        Place::Zone { seat, kind, .. } => match kind {
            ZoneKind::Emz => n.emz = clear(&s.emz),
            ZoneKind::Monster => n.seats = with_seat(s, seat as usize, |st| SeatState { monsters: clear(&st.monsters), ..st.clone() }),
            ZoneKind::Spell => n.seats = with_seat(s, seat as usize, |st| SeatState { spells: clear(&st.spells), ..st.clone() }),
            ZoneKind::Field => n.seats = with_seat(s, seat as usize, |st| SeatState { field: None, ..st.clone() }),
        },
        Place::Pile { seat, kind, .. } => {
            n.seats = with_seat(s, seat as usize, |st| {
                // Kotlin's `list - uid`: the first occurrence removed, a new list.
                let mut l = (**st.pile(kind)).clone();
                if let Some(i) = l.iter().position(|&x| x == uid) {
                    l.remove(i);
                }
                st.with_pile(kind, Rc::new(l))
            })
        }
        Place::Under { host, .. } => {
            return with_card(s, host, |it| {
                let mut u = (*it.under).clone();
                if let Some(i) = u.iter().position(|&x| x == uid) {
                    u.remove(i);
                }
                CardInst { under: Rc::new(u), ..it.clone() }
            })
        }
        Place::Void => {}
    }
    n
}

/// The chain is over: its hand cards take new veils.
fn rehidden(s: &DuelState) -> DuelState {
    let mut uids: Vec<i32> = s.chain.iter().filter_map(|l| l.uid).collect();
    uids.extend(s.resolved.iter().copied());
    let list: Vec<i32> = uids.into_iter().filter(|&u| matches!(s.place_of(u), Some(Place::Pile { kind: PileKind::Hand, .. }))).collect();
    reveiled(s, &list)
}

fn reveiled(s: &DuelState, uids: &[i32]) -> DuelState {
    if uids.is_empty() {
        return s.clone();
    }
    // `uids.toSet()`: first occurrences, in order.
    let mut set: Vec<i32> = Vec::with_capacity(uids.len());
    for &u in uids {
        if !set.contains(&u) {
            set.push(u)
        }
    }
    let mut n = s.clone();
    let mut epoch = (*s.epoch).clone();
    for &u in set.iter() {
        let e = s.epoch.get(&u).copied().unwrap_or(0) + 1;
        epoch.insert(u, e);
    }
    n.epoch = Rc::new(epoch);
    let mut arrows = s.arrows.clone();
    for &u in set.iter() {
        arrows = drop_uid(&arrows, u);
    }
    n.arrows = arrows;
    n.chain = Rc::new(
        s.chain
            .iter()
            .map(|l| {
                if l.targets.iter().any(|t| set.contains(t)) {
                    ChainLink { targets: Rc::new(l.targets.iter().copied().filter(|t| !set.contains(t)).collect()), ..l.clone() }
                } else {
                    l.clone()
                }
            })
            .collect(),
    );
    n
}

/// `DuelSight.knowers`: the seats that can see [uid] at [at] on [s].
fn knowers(s: &DuelState, uid: i32, at: Option<Place>) -> Vec<i32> {
    (0..s.seats.len() as i32).filter(|&v| sees(s, uid, v, at)).collect()
}

fn sees(s: &DuelState, uid: i32, viewer: i32, at: Option<Place>) -> bool {
    let card = match s.cards.get(uid) {
        Some(c) => c,
        None => return false,
    };
    let place = match at {
        Some(p) => p,
        None => return false,
    };
    if let Place::Pile { kind: PileKind::Hand, seat, .. } = place {
        return seat == viewer || on_chain(s, uid);
    }
    if let Some(v) = s.seen.get(&uid) {
        if v.contains(&viewer) {
            return true;
        }
    }
    match place {
        Place::Zone { .. } => card.face_up() || card.controller == viewer,
        Place::Pile { kind, seat, .. } => match kind {
            PileKind::Hand => seat == viewer,
            PileKind::Deck => false,
            PileKind::Gy => true,
            PileKind::Extra | PileKind::Banished => card.face_up() || seat == viewer,
        },
        Place::Under { .. } => true,
        Place::Void => false,
    }
}

fn on_chain(s: &DuelState, uid: i32) -> bool {
    !s.chain.is_empty() && (s.chain.iter().any(|l| l.uid == Some(uid)) || s.resolved.contains(&uid))
}
