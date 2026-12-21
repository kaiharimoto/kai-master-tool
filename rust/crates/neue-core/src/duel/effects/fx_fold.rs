//! `core/duel/effects/FxFold.kt`: the engine's state as a fold over a duel's log, the one place it is written. A tagged
//! entry is read exactly; a log made by hand has no tags and is inferred. Every move bumps its card's instance, and
//! the events read off each entry set off the triggers waiting for them.
//!
//! Parity lanes: `fx-state`, `fx-moves`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Pile, Place, Under};
use crate::duel::log::{DuelEntry, DuelGame, DuelHeader, DuelSetup};
use crate::duel::rules::{self, DuelRandom, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};

use super::card_script::{Ban, CardFrame, CardType, Cause, Event, FxMemo, FxTag, Kind, Pick, Proc, ProcKind};
use super::fx_chain;
use super::fx_facts::{FxCard, FxFacts};
use super::fx_filters;
use super::fx_procs;
use super::fx_rules;
use super::fx_state::{Deed, FxEvent, FxLink, FxState, FxTable, InForce, NormalGrant};
use super::fx_summons;
use super::script_book::ScriptBook;
use crate::duel::word::Word;

/// `HOW_RESOLVE`.
pub const HOW_RESOLVE: &str = "resolve";
/// `HOW_DESTROY`.
pub const HOW_DESTROY: &str = "destroy";
/// `HOW_DISCARD`.
pub const HOW_DISCARD: &str = "discard";
/// `HOW_DETACH`.
pub const HOW_DETACH: &str = "detach";

/// The words of `how` that name a summon an effect made, and the kind each is.
fn summon_word(how: &str) -> Option<ProcKind> {
    Some(match how {
        "fusion" => ProcKind::Fusion,
        "synchro" => ProcKind::Synchro,
        "xyz" => ProcKind::Xyz,
        "link" => ProcKind::Link,
        "ritual" => ProcKind::Ritual,
        "pendulum" => ProcKind::Pendulum,
        _ => return None,
    })
}

/// `fold(header, entries, book, facts, at)`: the state after `entries` on `header`'s deal, for the table `at`.
///
/// # Panics
///
/// An entry the physics throws on, where Kotlin throws.
#[must_use]
pub fn fold(
    header: &DuelHeader,
    entries: &[DuelEntry],
    book: &Rc<ScriptBook>,
    facts: &Rc<FxFacts>,
    at: &DuelState,
) -> FxState {
    let mut s = Rc::new(DuelSetup::initial(header));
    let mut fx = FxState::at(&s);
    for e in entries {
        let Outcome::Ok(next) = rules::apply(&s, &e.action, e.seat).expect("a log the physics reads") else { continue };
        fx = step(&fx, &s, e, &next, book, facts);
        s = next;
    }
    fx.for_turn(at.turn)
}

/// `step(fx, before, entry, after, book, facts)`: the state after one more entry.
#[must_use]
pub fn step(
    fx: &FxState,
    before: &Rc<DuelState>,
    entry: &DuelEntry,
    after: &Rc<DuelState>,
    book: &Rc<ScriptBook>,
    facts: &Rc<FxFacts>,
) -> FxState {
    read(fx, before, entry, after, book, facts).fx
}

/// `Read`: what one entry came to, the state after it and the events it was.
#[derive(Debug, Clone)]
pub struct Read {
    /// `fx`.
    pub fx: FxState,
    /// `events`.
    pub events: Vec<FxEvent>,
}

/// `read(fx, before, entry, after, book, facts)`.
#[must_use]
pub fn read(
    fx0: &FxState,
    before: &Rc<DuelState>,
    e: &DuelEntry,
    after: &Rc<DuelState>,
    book: &Rc<ScriptBook>,
    facts: &Rc<FxFacts>,
) -> Read {
    let mut fx = fx0.for_turn(before.turn);
    let a = &e.action;
    let tag = e.fx.as_ref();
    let memo = tag.and_then(|t| t.memo.as_deref());
    if DuelRandom::rolls(a) {
        fx.rolls = fx.rolls.wrapping_add(1);
    }
    let talk = DuelGame::is_talk(a);
    let setup = tag.is_none() && e.seat.is_none();
    let hand = tag.is_none() && !setup;
    if hand && !talk {
        fx.inferred = true;
    }
    let batch = memo.and_then(|m| m.batch).unwrap_or(fx.batch.wrapping_add(1));
    if !talk {
        fx.batch = fx.batch.max(batch);
    }
    // A player who moves on by hand with nothing on the chain lets waiting triggers go.
    if hand && !fx.pending.is_empty() && before.chain.is_empty() && moves(a) {
        let kept = matches!(a, DuelAction::ChainAdd(c) if fx.pending.iter().any(|p| Some(p.uid) == c.uid));
        if !kept {
            fx.pending.clear();
        }
    }
    let mut r = Reader { fx, before, after, e, tag, memo, book, facts, batch, setup, hand, events: Vec::new() };
    r.read();
    let mut fx = r.fx;
    // Anything that happens in a later batch: a waiting trigger's event is no longer last.
    if !setup && happening(a, tag) && fx.pending.iter().any(|p| p.last && p.event.batch < batch) {
        for p in &mut fx.pending {
            if p.last && p.event.batch < batch {
                p.last = false;
            }
        }
    }
    // A link resolved, whatever it did: what happened before its resolution began is no longer last.
    if !setup && *a == DuelAction::ChainResolve && fx.pending.iter().any(|p| p.last && p.event.batch <= fx.since) {
        let since = fx.since;
        for p in &mut fx.pending {
            if p.last && p.event.batch <= since {
                p.last = false;
            }
        }
    }
    if matches!(a, DuelAction::ChainAdd(_) | DuelAction::ChainResolve) {
        fx.since = fx.batch;
    }
    let events = r.events;
    if !events.is_empty() {
        let t = FxTable {
            state: after.clone(),
            fx: Rc::new(fx.for_turn(after.turn)),
            book: book.clone(),
            facts: facts.clone(),
            seed: 0,
        };
        fx = fx_chain::gather(&t, &events);
    }
    Read { fx: fx.into_turn(after.turn), events }
}

/// A move that changes the table, by which a player moves on.
fn moves(a: &DuelAction) -> bool {
    matches!(
        a,
        DuelAction::Move(_)
            | DuelAction::Draw(_)
            | DuelAction::Phase(_)
            | DuelAction::EndTurn
            | DuelAction::Token(_)
            | DuelAction::Position(_)
            | DuelAction::ChainAdd(_)
            | DuelAction::Pick(_)
    )
}

/// `happening(a, tag)`: whether `a` is something happening, for timing.
pub(crate) fn happening(a: &DuelAction, tag: Option<&FxTag>) -> bool {
    match a {
        DuelAction::Move(m) => !(m.how.as_deref() == Some(HOW_RESOLVE) && tag.is_none_or(|t| t.part == FxTag::RULE)),
        DuelAction::Draw(_)
        | DuelAction::Lp(_)
        | DuelAction::Token(_)
        | DuelAction::Position(_)
        | DuelAction::Counter(_)
        | DuelAction::Pick(_)
        | DuelAction::Negate(_) => true,
        _ => false,
    }
}

/// `settled(gone)`: every use, condition and deed that `gone` chain links counted no longer tied to a link.
fn settled(fx: &mut FxState, gone: impl Fn(i32) -> bool) {
    // Each list is walked for change only when something in it is tied to one, so the rest stay shared.
    if fx.uses.iter().any(|u| u.link.is_some_and(&gone)) {
        for u in &mut fx.uses {
            if u.link.is_some_and(&gone) {
                u.link = None;
            }
        }
    }
    if fx.restrictions.iter().any(|r| r.link.is_some_and(&gone)) {
        for r in &mut fx.restrictions {
            if r.link.is_some_and(&gone) {
                r.link = None;
            }
        }
    }
    if fx.deeds.iter().any(|d| d.link.is_some_and(&gone)) {
        for d in &mut fx.deeds {
            if d.link.is_some_and(&gone) {
                d.link = None;
            }
        }
    }
}

/// One entry read: the state as it goes, and the events.
struct Reader<'a> {
    fx: FxState,
    before: &'a Rc<DuelState>,
    after: &'a Rc<DuelState>,
    e: &'a DuelEntry,
    tag: Option<&'a FxTag>,
    memo: Option<&'a FxMemo>,
    book: &'a Rc<ScriptBook>,
    facts: &'a Rc<FxFacts>,
    batch: i32,
    setup: bool,
    hand: bool,
    events: Vec<FxEvent>,
}

impl Reader<'_> {
    fn table(&self, state: &Rc<DuelState>) -> FxTable {
        FxTable {
            state: state.clone(),
            fx: Rc::new(self.fx.clone()),
            book: self.book.clone(),
            facts: self.facts.clone(),
            seed: 0,
        }
    }

    fn part(&self) -> Option<&str> {
        self.tag.map(|t| t.part.as_str())
    }

    fn read(&mut self) {
        match &self.e.action {
            DuelAction::Move(m) => {
                let (before, after) = (self.before.clone(), self.after.clone());
                self.move_card(m.uid, &m.to, m.how.as_deref(), m.over, &before, &after);
            }
            DuelAction::Draw(d) => {
                let Some(side) = usize::try_from(d.seat).ok().and_then(|i| self.before.seats.get(i)) else { return };
                let n = usize::try_from(d.n).expect("a draw takes none or more");
                let hand = Place::pile(d.seat, PileKind::Hand, None);
                for u in side.deck.iter().take(n).copied().collect::<Vec<_>>() {
                    self.fx.move_card(u, Some(&hand));
                    let from = self.before.place_of(u);
                    let cause = self.cause_of(None);
                    self.event(Event::Drawn, u, d.seat, from, Some(hand), cause, None);
                }
            }
            DuelAction::Pick(p) => {
                // One at a time, each from the table the move before it left.
                let mut s = self.before.clone();
                for u in rules::picked(self.before, p) {
                    let step = DuelAction::Move(action::Move {
                        uid: u,
                        to: Place::Pile(p.to),
                        pos: p.pos,
                        how: p.how.clone(),
                        over: false,
                    });
                    let Ok(Outcome::Ok(next)) = rules::apply(&s, &step, None) else { break };
                    self.move_card(u, &Place::Pile(p.to), p.how.as_deref(), false, &s, &next);
                    s = next;
                }
            }
            DuelAction::Token(t) => self.token(t),
            DuelAction::Phase(p) => match p.phase {
                DuelPhase::Standby => self.event(Event::Standby, 0, self.before.active, None, None, None, None),
                DuelPhase::End => self.event(Event::EndPhase, 0, self.before.active, None, None, None, None),
                _ => {}
            },
            DuelAction::Position(p) => self.flip(p),
            DuelAction::ChainAdd(c) => self.chain_add(c),
            DuelAction::ChainResolve => {
                let top = i32::try_from(self.before.chain.len()).expect("a few links");
                self.fx.links.retain(|l| l.link != top);
                self.fx.passes = 0;
                self.fx.priority = None;
                self.fx.resolving = !self.after.chain.is_empty();
                settled(&mut self.fx, |l| l == top);
            }
            DuelAction::ChainClear => {
                self.fx.links.clear();
                self.fx.passes = 0;
                self.fx.priority = None;
                self.fx.resolving = false;
                settled(&mut self.fx, |_| true);
            }
            DuelAction::Negate(n) => {
                if self.memo.is_some_and(|m| m.effect_only) {
                    for l in &mut self.fx.links {
                        if l.link == n.link {
                            l.effect_negated = true;
                        }
                    }
                } else {
                    // A negated activation is as if it was never activated: "you can only activate" is given back,
                    // its "the turn you activate this" conditions are lifted, and it is no deed of the turn.
                    self.fx.uses.retain(|u| !(u.link == Some(n.link) && u.refunds));
                    self.fx.restrictions.retain(|r| r.link != Some(n.link));
                    self.fx.deeds.retain(|d| d.link != Some(n.link));
                }
            }
            DuelAction::Unlock(u) => self.fx.restrictions.retain(|r| r.lock != Some(u.id)),
            DuelAction::Answer(a) => {
                if !a.respond && !self.before.chain.is_empty() && !self.fx.resolving {
                    self.fx.passes = self.fx.passes.wrapping_add(1);
                    self.fx.priority = Some(if self.before.solo { a.seat } else { 1 - a.seat });
                }
            }
            DuelAction::Lock(l) => {
                if let Some(r) = self.memo.and_then(|m| m.restriction.clone()) {
                    let id = l.id.or_else(|| self.after.locks.iter().map(|k| k.id).max());
                    let link = self.tag.and_then(|t| t.link.filter(|_| t.part == FxTag::ACTIVATE));
                    self.fx.restrictions.push(InForce {
                        restriction: r,
                        seat: l.seat,
                        source: self.tag.map_or(0, |t| t.uid),
                        turn: self.before.turn,
                        lock: id,
                        link,
                    });
                }
            }
            DuelAction::Note(n) if self.tag.is_some() => self.note(n.seat),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn event(
        &mut self,
        event: Event,
        uid: i32,
        seat: i32,
        from: Option<Place>,
        to: Option<Place>,
        cause: Option<Cause>,
        summon: Option<ProcKind>,
    ) {
        if self.setup {
            return;
        }
        self.events.push(FxEvent {
            event,
            uid,
            seat,
            from,
            to,
            cause,
            summon,
            source: self.tag.map(|t| t.uid),
            batch: self.batch,
        });
    }

    /// Why a card moved: paid as a cost, a material, a Tribute, or an effect's doing.
    fn cause_of(&self, how: Option<&str>) -> Option<Cause> {
        if self.part() == Some(FxTag::COST) {
            Some(Cause::Cost)
        } else if how == Some(fx_procs::HOW_MATERIAL) {
            Some(Cause::Material)
        } else if how == Some(fx_summons::HOW_TRIBUTE) {
            Some(Cause::Tribute)
        } else if self.part() == Some(FxTag::RESOLVE) {
            Some(Cause::Effect)
        } else if self.tag.is_none() && how == Some("activate") {
            Some(Cause::Cost)
        } else {
            None
        }
    }

    /// The summon a material went to: its memo's, else a procedure's frame.
    fn material_kind(&self) -> Option<ProcKind> {
        if let Some(k) = self.memo.and_then(|m| m.summon) {
            return Some(k);
        }
        let t = self.tag.filter(|t| t.part == FxTag::PROC)?;
        self.before.card(t.uid).and_then(|c| self.facts.of_inst(c)).and_then(|c| c.frame_proc())
    }

    #[allow(clippy::too_many_lines)]
    fn move_card(&mut self, uid: i32, to: &Place, how: Option<&str>, over: bool, b: &Rc<DuelState>, a: &Rc<DuelState>) {
        let Some(inst) = b.card(uid).cloned() else { return };
        let from = b.place_of(uid);
        let dest = a.place_of(uid);
        let seat = fx_filters::controller_at(uid, from.as_ref(), b).unwrap_or(inst.owner);
        let t = self.table(b);
        let card = t.card(uid);
        let part = self.part().map(str::to_string);
        let part = part.as_deref();
        let from_hand = matches!(from, Some(Place::Pile(p)) if p.kind == PileKind::Hand);
        let to_monster = matches!(dest, Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
        let from_extra = matches!(from, Some(Place::Pile(p)) if p.kind == PileKind::Extra);
        let mut kind: Option<ProcKind> = None;
        let normalish = self.tag.is_none_or(|tg| tg.effect == FxTag::RULE && tg.part == FxTag::RULE)
            && from_hand
            && to_monster
            && (how == Some(fx_summons::HOW_NORMAL) || how == Some(fx_summons::HOW_SET));
        if normalish && !self.setup {
            let Some(Place::Zone(zone)) = dest else { unreachable!("a summon to a Monster Zone") };
            self.fx.deeds.push(Deed { seat: zone.seat, uid, ban: Ban::NormalSummon, extra: false, link: None });
            let slot = fx_rules::normal_slot(&t, zone.seat, uid);
            let used = self.fx.normals_used(zone.seat);
            self.fx.normals.insert(zone.seat, used.wrapping_add(1));
            if let Some(slot) = slot.filter(|s| *s != fx_rules::OWN) {
                let slot = usize::try_from(slot).expect("a grant's index");
                if let Some(g) = self.fx.grants.get_mut(slot) {
                    g.used = true;
                }
            }
            if how == Some(fx_summons::HOW_NORMAL) {
                let need = card
                    .as_ref()
                    .and_then(|c| c.level)
                    .map_or(0, |level| fx_rules::tributes(level, t.script(uid).and_then(|s| s.summon.as_ref())));
                kind = Some(if need > 0 { ProcKind::Tribute } else { ProcKind::Normal });
            }
        } else if to_monster && !matches!(from, Some(Place::Zone(_))) && !self.setup {
            kind = how.and_then(summon_word).or_else(|| {
                if how == Some(fx_procs::HOW_SUMMON) {
                    Some(if part == Some(FxTag::PROC) {
                        if from_extra {
                            card.as_ref().and_then(|c| c.frame_proc()).unwrap_or(ProcKind::Special)
                        } else {
                            ProcKind::Inherent
                        }
                    } else if self.tag.is_none() && from_extra {
                        card.as_ref().and_then(|c| c.frame_proc()).unwrap_or(ProcKind::Special)
                    } else {
                        ProcKind::Special
                    })
                } else {
                    None
                }
            });
        }
        let zone_seat = match dest {
            Some(Place::Zone(z)) => z.seat,
            _ => seat,
        };
        if let Some(k) = kind {
            if k == ProcKind::Inherent && part == Some(FxTag::PROC) {
                let proc = t.script(uid).and_then(|s| s.summon.as_ref()).and_then(|r| {
                    r.procs.iter().find_map(|p| match p {
                        Proc::Inherent(i) if fx_procs::at(from.as_ref(), i.from, zone_seat) => Some(i.clone()),
                        _ => None,
                    })
                });
                if let Some(proc) = proc {
                    self.fx = fx_rules::use_(
                        &t.with_fx(self.fx.clone()),
                        zone_seat,
                        uid,
                        &Word::Known(FxTag::PROC),
                        proc.opt.as_ref(),
                        None,
                    );
                }
            }
            self.fx.summoned.insert(uid, k);
            if k != ProcKind::Normal && k != ProcKind::Tribute {
                if let Some(code) = t.code(uid) {
                    self.fx.specials.entry(zone_seat).or_default().insert(code);
                }
                self.fx.deeds.push(Deed {
                    seat: zone_seat,
                    uid,
                    ban: Ban::SpecialSummon,
                    extra: from_extra,
                    link: None,
                });
            }
        }
        // Laid on top of a card: it goes beneath, a new instance.
        let covered = match to {
            Place::Zone(z) if over => fx_rules::at(b, z).filter(|c| *c != uid),
            _ => None,
        };
        if let Some(covered) = covered {
            let under = Place::Under(Under { host: uid, index: -1 });
            self.fx.move_card(covered, Some(&under));
            let cs = fx_filters::controller(covered, b).unwrap_or(seat);
            let mk = self.material_kind().unwrap_or(ProcKind::Xyz);
            self.event(Event::Material, covered, cs, Some(*to), Some(under), Some(Cause::Material), Some(mk));
            self.event(Event::LeftField, covered, cs, Some(*to), Some(under), Some(Cause::Material), Some(mk));
        }
        self.fx.move_card(uid, Some(&dest.unwrap_or(Place::Void)));
        if let Some(k) = kind
            && k != ProcKind::Normal
            && k != ProcKind::Tribute
        {
            let proper = match k {
                ProcKind::Special => {
                    card.as_ref().and_then(|c| c.frame_proc()).is_none()
                        && t.script(uid).and_then(|s| s.summon.as_ref()).and_then(|r| r.must_first_be).is_none()
                }
                _ => true,
            };
            if proper || part == Some(FxTag::PROC) {
                self.fx.proper.insert(uid);
            }
        }
        let gy = matches!(dest, Some(Place::Pile(p)) if p.kind == PileKind::Gy);
        if !self.setup {
            if (part == Some(FxTag::RULE) && how == Some(fx_summons::HOW_TRIBUTE)) || gy {
                self.fx.sent.insert(uid);
            }
            if how == Some(fx_summons::HOW_SET) {
                self.fx.set_cards.insert(uid);
            }
        }
        // What it was, for the triggers.
        if self.setup || (how == Some(HOW_RESOLVE) && (self.tag.is_none() || part == Some(FxTag::RULE))) {
            return;
        }
        // A token that left the field is gone: its events are as if it went where it was sent.
        let where_ = dest.or(match to {
            Place::Pile(p) => Some(Place::Pile(Pile { seat: inst.owner, ..*p })),
            _ => None,
        });
        let cause = self.cause_of(how);
        if matches!(from, Some(Place::Zone(_))) && !matches!(where_, Some(Place::Zone(_))) {
            self.event(Event::LeftField, uid, seat, from, where_, cause, None);
        }
        if how == Some(fx_procs::HOW_MATERIAL) {
            let mk = self.material_kind();
            self.event(Event::Material, uid, seat, from, where_, Some(Cause::Material), mk);
        }
        if let Some(Place::Pile(p)) = where_ {
            match p.kind {
                PileKind::Gy => {
                    let mk = if how == Some(fx_procs::HOW_MATERIAL) { self.material_kind() } else { None };
                    self.event(Event::SentToGy, uid, seat, from, where_, cause, mk);
                    if how == Some(HOW_DESTROY) {
                        self.event(Event::Destroyed, uid, seat, from, where_, cause, None);
                    }
                    if how == Some(HOW_DISCARD) && from_hand {
                        self.event(Event::Discarded, uid, seat, from, where_, cause, None);
                    }
                }
                PileKind::Banished => {
                    self.event(Event::Banished, uid, seat, from, where_, cause, None);
                    if how == Some(HOW_DESTROY) {
                        self.event(Event::Destroyed, uid, seat, from, where_, cause, None);
                    }
                }
                PileKind::Extra => {
                    if how == Some(HOW_DESTROY) {
                        self.event(Event::Destroyed, uid, seat, from, where_, cause, None);
                    }
                }
                PileKind::Hand => {
                    if !from_hand {
                        self.event(Event::AddedToHand, uid, seat, from, where_, cause, None);
                    }
                }
                PileKind::Deck => {}
            }
        }
        if matches!(from, Some(Place::Under(_))) && how == Some(HOW_DETACH) {
            self.event(Event::Detached, uid, seat, from, where_, cause, None);
        }
        if let Some(k) = kind {
            self.event(Event::Summoned, uid, zone_seat, from, dest, None, Some(k));
            let which = if matches!(k, ProcKind::Normal | ProcKind::Tribute) {
                Event::NormalSummoned
            } else {
                Event::SpecialSummoned
            };
            self.event(which, uid, zone_seat, from, dest, None, Some(k));
        }
    }

    fn token(&mut self, a: &action::Token) {
        let uid = a.uid.unwrap_or(self.before.next_uid);
        if self.after.card(uid).is_none() {
            return;
        }
        if let Some(k) = self.memo.and_then(|m| m.token.as_ref()) {
            let c = FxCard {
                frames: vec![CardFrame::Token, CardFrame::Normal],
                level: k.level,
                attribute: k.attribute,
                race: k.race.clone(),
                atk: a.atk,
                def: a.def,
                ..FxCard::new(a.code, &a.name, CardType::Monster)
            };
            self.fx.tokens.insert(uid, Rc::new(c));
        }
        if self.setup {
            return;
        }
        self.fx.summoned.insert(uid, ProcKind::Special);
        self.fx.deeds.push(Deed { seat: a.to.seat, uid, ban: Ban::SpecialSummon, extra: false, link: None });
        let to = Some(Place::Zone(a.to));
        self.event(Event::Summoned, uid, a.to.seat, None, to, None, Some(ProcKind::Special));
        self.event(Event::SpecialSummoned, uid, a.to.seat, None, to, None, Some(ProcKind::Special));
    }

    /// A face-down monster turned face-up: flipped; by hand in Attack Position, a Flip Summon.
    fn flip(&mut self, a: &action::Position) {
        let Some(inst) = self.before.card(a.uid) else { return };
        let Some(Place::Zone(at)) = self.before.place_of(a.uid) else { return };
        if self.setup || inst.face_up() || !a.pos.face_up() {
            return;
        }
        if !matches!(at.kind, ZoneKind::Monster | ZoneKind::Emz) {
            return;
        }
        if self.hand && a.pos == CardPosition::FaceUpAtk {
            self.fx.summoned.insert(a.uid, ProcKind::Flip);
        }
        let cause = if self.part() == Some(FxTag::RESOLVE) { Some(Cause::Effect) } else { None };
        self.event(Event::Flipped, a.uid, at.seat, Some(Place::Zone(at)), Some(Place::Zone(at)), cause, None);
    }

    fn chain_add(&mut self, a: &action::ChainAdd) {
        if self.setup {
            return;
        }
        let link = i32::try_from(self.after.chain.len()).expect("a few links");
        let uid = a.uid;
        let before = self.before.clone();
        let t = self.table(&before);
        let code = uid.and_then(|u| t.code(u)).unwrap_or(0);
        let effect = match (uid, self.tag) {
            (None, _) => Word::default(),
            (Some(_), Some(tag)) => tag.effect.clone(),
            (Some(u), None) => self.infer(&t, u),
        };
        if let Some(u) = uid
            && !effect.is_empty()
        {
            self.fx.pending.retain(|p| !(p.uid == u && p.effect == effect));
        }
        let e = match uid {
            Some(u) if !effect.is_empty() => t.script(u).and_then(|s| s.effect(&effect)).cloned(),
            _ => None,
        };
        if let (Some(e), Some(u)) = (&e, uid) {
            self.fx = fx_rules::use_(&t.with_fx(self.fx.clone()), a.seat, u, &effect, e.opt.as_ref(), Some(link));
        }
        if let Some(u) = uid {
            self.fx.deeds.push(Deed { seat: a.seat, uid: u, ban: Ban::Activate, extra: false, link: Some(link) });
            // An activation is an event too: a Trigger Effect it sets off waits for the chain.
            let at = self.after.place_of(u);
            self.event(Event::Activated, u, a.seat, at, at, None, None);
        }
        let bound: Vec<(Word, Vec<i32>)> = match self.memo {
            Some(m) => m.bound.0.clone(),
            None if !a.targets.is_empty() => vec![(Word::Known(Pick::TARGETS), a.targets.clone())],
            None => Vec::new(),
        };
        let mut lives = std::collections::BTreeMap::new();
        for u in bound.iter().flat_map(|(_, v)| v.iter().copied()) {
            lives.entry(u).or_insert_with(|| self.fx.life(u));
        }
        let speed = e.as_ref().map_or(2, |e| fx_rules::speed(e, uid.and_then(|u| t.card(u)).as_deref()));
        let l = FxLink {
            link,
            seat: a.seat,
            uid: uid.unwrap_or(0),
            card: code,
            effect,
            speed,
            bound: bound.into(),
            effect_negated: false,
            script: self.tag.map(|t| t.script.clone()).unwrap_or_default(),
            verified: self.tag.is_some_and(|t| t.verified),
            lives,
            declared: self.memo.map(|m| m.declared.0.clone().into()).unwrap_or_default(),
            life: uid.map_or(0, |u| self.fx.life(u)),
        };
        self.fx.links.retain(|x| x.link != link);
        self.fx.links.push(l);
        self.fx.priority = Some(if self.before.solo { a.seat } else { 1 - a.seat });
        self.fx.passes = 0;
        self.fx.resolving = false;
    }

    /// Which effect a link made by hand is: the trigger waiting for it, or its one effect that fits where it is.
    fn infer(&self, t: &FxTable, uid: i32) -> Word {
        if let Some(p) = self.fx.pending.iter().find(|p| p.uid == uid) {
            return p.effect.clone();
        }
        let Some(script) = t.script(uid) else { return Word::default() };
        let p = self.after.place_of(uid);
        let Some(seat) = fx_filters::controller(uid, self.after) else { return Word::default() };
        let fits: Vec<&super::card_script::Effect> = script
            .effects
            .iter()
            .filter(|e| {
                e.kind != Kind::Continuous
                    && e.kind != Kind::Trigger
                    && !t.book.unread(script.card, &e.id)
                    && (e.from.0.iter().any(|w| fx_procs::at(p.as_ref(), *w, seat))
                        || (e.kind == Kind::Activation
                            && e.from.0.contains(&super::card_script::Where::Hand)
                            && matches!(p, Some(Place::Zone(_)))))
            })
            .collect();
        if fits.len() == 1 { fits[0].id.clone() } else { Word::default() }
    }

    fn note(&mut self, seat: Option<i32>) {
        let Some(tg) = self.tag else { return };
        if tg.part == FxTag::SKIP {
            self.fx.pending.retain(|p| !(p.uid == tg.uid && p.effect == tg.effect));
            return;
        }
        if let Some(level) = self.memo.and_then(|m| m.level.clone()) {
            self.fx.levels.push(level);
        }
        if let Some(n) = self.memo.and_then(|m| m.negated.clone()) {
            self.fx.negated.push(n);
        }
        if let Some(f) = self.memo.and_then(|m| m.grant.clone()) {
            self.fx.grants.push(NormalGrant { seat: seat.unwrap_or(0), source: tg.uid, filter: f, used: false });
        }
    }
}
