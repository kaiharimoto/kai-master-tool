//! `core/duel/effects/FxRules.kt`: the game's rules the engine holds, as pure functions, one list. The engine refuses
//! what card text and these rules forbid; `DuelRules` refuses only what the table cannot hold. Each refusal is a
//! sentence a person reads.
//!
//! A seat a two-seat table does not have, which Kotlin would throw on, never reaches these: the engine only ever asks
//! of seat 0 and seat 1.
//!
//! Parity lanes: `fx-rules`, `fx-moves`.

use std::borrow::Cow;

use crate::board::board_card::DuelPhase;
use crate::duel::action::{Place, Zone};
use crate::duel::state::{DuelState, PileKind, ZoneKind};

use super::card_script::{Ban, CardFrame, CardType, Effect, Kind, Opt, ProcKind, Rel, SummonRule};
use super::fx_facts::FxCard;
use super::fx_filters::{self as filters, FxScope};
use super::fx_state::{Deed, FxState, FxTable, InForce, OptUse};
use crate::duel::word::Word;

/// `NOT_TURN`.
pub const NOT_TURN: &str = "It is not your turn.";
/// `NOT_MAIN`.
pub const NOT_MAIN: &str = "Monsters are Normal Summoned or Set in your Main Phase.";
/// `NOT_OPEN`.
pub const NOT_OPEN: &str = "Not while a chain is open or triggers wait: summons are made with nothing pending.";
/// `USED`.
pub const USED: &str = "You have Normal Summoned or Set this turn already.";
/// `NOT_MAIN_DECK_MONSTER`.
pub const NOT_MAIN_DECK_MONSTER: &str = "Only a Main Deck monster is Normal Summoned.";
/// `CANNOT_NORMAL`.
pub const CANNOT_NORMAL: &str = "This card cannot be Normal Summoned or Set.";
/// `RITUAL_NORMAL`.
pub const RITUAL_NORMAL: &str = "A Ritual Monster is Ritual Summoned, never Normal Summoned or Set.";
/// `SET_TURN`.
pub const SET_TURN: &str = "A Trap, or a set Quick-Play Spell, is activated from the turn after it was Set.";
/// `QUICK_PLAY_HAND`.
pub const QUICK_PLAY_HAND: &str = "A Quick-Play Spell is activated from the hand only on your own turn.";
/// `NO_SPELL_ZONE`.
pub const NO_SPELL_ZONE: &str = "No Spell & Trap Zone is free for it.";
/// `NO_BATTLE_FIRST`.
pub const NO_BATTLE_FIRST: &str = "No Battle Phase on the duel's first turn.";
/// `OPT_USED`.
pub const OPT_USED: &str = "Once per turn: used.";
/// `OPD_USED`.
pub const OPD_USED: &str = "Once per Duel: used.";
/// `OPT_UNREAD`.
pub const OPT_UNREAD: &str = "Its once-per-turn rule is written in a newer build's words.";
/// `ONCE_SPECIAL`.
pub const ONCE_SPECIAL: &str = "It can be Special Summoned only once per turn: done.";
/// `OWN`: the turn's own Normal Summon, as against a grant's index.
pub const OWN: i32 = -1;

/// The table's card in a zone of seat 0 or 1.
pub(crate) fn at(s: &DuelState, z: &Zone) -> Option<i32> {
    s.at(z).expect("a seat of the table's")
}

/// The free zones of seat 0 or 1.
pub(crate) fn free(s: &DuelState, seat: i32, kind: ZoneKind) -> Vec<Zone> {
    s.free_zones(seat, kind).expect("a seat of the table's")
}

/// A phase's place in the turn.
pub(crate) fn ordinal(p: DuelPhase) -> usize {
    DuelPhase::ENTRIES.iter().position(|x| *x == p).expect("a phase")
}

/// `DuelPhase.label`.
fn label(p: DuelPhase) -> &'static str {
    match p {
        DuelPhase::Draw => "Draw",
        DuelPhase::Standby => "Standby",
        DuelPhase::Main1 => "Main 1",
        DuelPhase::Battle => "Battle",
        DuelPhase::Main2 => "Main 2",
        DuelPhase::End => "End",
    }
}

// ---- the turn -----------------------------------------------------------------------------------------------------

/// `main(phase)`.
#[must_use]
pub fn main(phase: DuelPhase) -> bool {
    matches!(phase, DuelPhase::Main1 | DuelPhase::Main2)
}

/// `open(t)`: no chain, no trigger waiting.
#[must_use]
pub fn open(t: &FxTable) -> bool {
    t.state.chain.is_empty() && t.fx.pending.is_empty()
}

/// `phaseRefusal(s, to, open)`: why the phase may not move on to `to`.
#[must_use]
pub fn phase_refusal(s: &DuelState, to: DuelPhase, open: bool) -> Option<String> {
    if ordinal(to) <= ordinal(s.phase) {
        Some(format!("The phases only go forward: it is the {} Phase.", label(s.phase)))
    } else if !open {
        Some("Finish the chain first: the phase moves on with nothing pending.".to_string())
    } else if to == DuelPhase::Battle && s.turn == 1 {
        Some(NO_BATTLE_FIRST.to_string())
    } else {
        None
    }
}

/// `phases(t, seat)`: the phases `seat` may move on to now.
#[must_use]
pub fn phases(t: &FxTable, seat: i32) -> Vec<DuelPhase> {
    let s = &t.state;
    if s.active != seat && !s.solo {
        return Vec::new();
    }
    let open = open(t);
    DuelPhase::ENTRIES
        .iter()
        .copied()
        .filter(|p| ordinal(*p) > ordinal(s.phase) && phase_refusal(s, *p, open).is_none())
        .collect()
}

// ---- Normal Summons -----------------------------------------------------------------------------------------------

/// `tributes(level, rule)`: the script's say, else 1 for Level 5 and 6, 2 for 7 and above.
#[must_use]
pub fn tributes(level: i32, rule: Option<&SummonRule>) -> i32 {
    rule.and_then(|r| r.tributes).unwrap_or(if level >= 7 { 2 } else { i32::from(level >= 5) })
}

/// `normalKindRefusal(c, rule)`: why the card cannot be Normal Summoned or Set at all.
#[must_use]
pub fn normal_kind_refusal(c: Option<&FxCard>, rule: Option<&SummonRule>) -> Option<&'static str> {
    match c {
        None => Some(NOT_MAIN_DECK_MONSTER),
        Some(c) if !c.monster() || c.frames.contains(&CardFrame::Token) || c.extra_deck() => {
            Some(NOT_MAIN_DECK_MONSTER)
        }
        Some(c) if c.frames.contains(&CardFrame::Ritual) => Some(RITUAL_NORMAL),
        _ if rule.is_some_and(|r| !r.normal) => Some(CANNOT_NORMAL),
        _ => None,
    }
}

/// `normalRefusal(c, rule, phase, used, allowed)`.
#[must_use]
pub fn normal_refusal(
    c: Option<&FxCard>,
    rule: Option<&SummonRule>,
    phase: DuelPhase,
    used: i32,
    allowed: i32,
) -> Option<&'static str> {
    if !main(phase) {
        Some(NOT_MAIN)
    } else if used >= allowed {
        Some(USED)
    } else {
        normal_kind_refusal(c, rule)
    }
}

/// `tributeRefusal(level, rule, paid)`.
#[must_use]
pub fn tribute_refusal(level: i32, rule: Option<&SummonRule>, paid: i32) -> Option<String> {
    let need = tributes(level, rule);
    if paid == need {
        return None;
    }
    Some(if need == 0 {
        format!("A Level {level} monster needs no Tribute.")
    } else {
        format!("A Level {level} monster needs {need} Tribute{}.", if need == 1 { "" } else { "s" })
    })
}

/// `normalSlot(t, seat, uid)`: [`OWN`], a grant's index, or none when none is left for it.
#[must_use]
pub fn normal_slot(t: &FxTable, seat: i32, uid: i32) -> Option<i32> {
    if t.fx.normals_used(seat) == 0 {
        return Some(OWN);
    }
    t.fx.grants
        .iter()
        .position(|g| {
            !g.used && g.seat == seat && filters::matches(&g.filter, uid, &FxScope::new(t, seat, Some(g.source)))
        })
        .map(|i| i32::try_from(i).expect("a few grants"))
}

/// `normalSummonRefusal(t, seat, uid)`.
#[must_use]
pub fn normal_summon_refusal(t: &FxTable, seat: i32, uid: i32) -> Option<String> {
    let s = &t.state;
    if s.active != seat && !s.solo {
        return Some(NOT_TURN.to_string());
    }
    if !open(t) {
        return Some(NOT_OPEN.to_string());
    }
    match s.place_of(uid) {
        Some(Place::Pile(p)) if p.kind == PileKind::Hand && p.seat == seat => {}
        _ => return Some("A Normal Summon or Set is made from your hand.".to_string()),
    }
    let c = t.card(uid);
    let rule = t.script(uid).and_then(|s| s.summon.as_ref());
    let slot = normal_slot(t, seat, uid);
    if let Some(why) = normal_refusal(c.as_deref(), rule, s.phase, i32::from(slot.is_none()), 1) {
        return Some(why.to_string());
    }
    restricted(t, seat, Ban::NormalSummon, uid).map(|r| words(&r))
}

// ---- Spells and Traps ---------------------------------------------------------------------------------------------

/// `speed(e, c)`: ignition and trigger 1, quick 2; a Spell's or Trap's own activation by its kind; continuous 0.
#[must_use]
pub fn speed(e: &Effect, c: Option<&FxCard>) -> i32 {
    match e.kind {
        Kind::Ignition | Kind::Trigger => 1,
        Kind::Quick => 2,
        Kind::Continuous => 0,
        Kind::Activation => match c {
            Some(c) if c.type_ == CardType::Trap && c.is_spell_sub("Counter") => 3,
            Some(c) if c.type_ == CardType::Trap => 2,
            Some(c) if c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play") => 2,
            _ => 1,
        },
    }
}

/// `setTurnRefusal(t, uid, e)`: a Trap, or a set Quick-Play Spell, waits a turn unless the effect says it may not.
#[must_use]
pub fn set_turn_refusal(t: &FxTable, uid: i32, e: &Effect) -> Option<&'static str> {
    let c = t.card(uid)?;
    let inst = t.inst(uid)?;
    let waits = c.type_ == CardType::Trap || (c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play"));
    let set = matches!(t.state.place_of(uid), Some(Place::Zone(z)) if z.kind == ZoneKind::Spell) && !inst.face_up();
    (waits && set && t.fx.set_cards.contains(&uid) && !e.same_turn && e.kind == Kind::Activation).then_some(SET_TURN)
}

/// `quickPlayRefusal(t, seat, uid)`: a Quick-Play Spell is activated from the hand only on its own turn.
#[must_use]
pub fn quick_play_refusal(t: &FxTable, seat: i32, uid: i32) -> Option<&'static str> {
    let c = t.card(uid)?;
    let from_hand = matches!(t.state.place_of(uid), Some(Place::Pile(p)) if p.kind == PileKind::Hand);
    (from_hand && c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play") && t.state.active != seat && !t.state.solo)
        .then_some(QUICK_PLAY_HAND)
}

/// `spellZones(t, seat, uid)`: a Field Spell the Field Zone, else a free Spell & Trap Zone.
#[must_use]
pub fn spell_zones(t: &FxTable, seat: i32, uid: i32) -> Vec<Zone> {
    let Some(c) = t.card(uid) else { return Vec::new() };
    if c.type_ == CardType::Spell && c.is_spell_sub("Field") {
        vec![Zone { seat, kind: ZoneKind::Field, index: 0 }]
    } else {
        free(&t.state, seat, ZoneKind::Spell)
    }
}

// ---- where monsters go --------------------------------------------------------------------------------------------

fn cell(zone: &Zone) -> Option<(i32, i32)> {
    match zone.kind {
        ZoneKind::Monster => Some(if zone.seat == 0 { (zone.index, 0) } else { (4 - zone.index, 2) }),
        ZoneKind::Emz => Some((1 + 2 * zone.index, 1)),
        _ => None,
    }
}

fn zone_at((x, y): (i32, i32), seat: i32) -> Option<Zone> {
    if !(0..=4).contains(&x) {
        return None;
    }
    match (y, x) {
        (0, _) => Some(Zone { seat: 0, kind: ZoneKind::Monster, index: x }),
        (2, _) => Some(Zone { seat: 1, kind: ZoneKind::Monster, index: 4 - x }),
        (1, 1) => Some(Zone { seat, kind: ZoneKind::Emz, index: 0 }),
        (1, 3) => Some(Zone { seat, kind: ZoneKind::Emz, index: 1 }),
        _ => None,
    }
}

/// `pointsTo(t, uid, seatOfEmz)`: the Monster Zones the face-up Link Monster `uid` points to.
#[must_use]
pub fn points_to(t: &FxTable, uid: i32, seat_of_emz: i32) -> Vec<Zone> {
    let Some(inst) = t.inst(uid) else { return Vec::new() };
    if !inst.face_up() {
        return Vec::new();
    }
    let Some(c) = t.card(uid) else { return Vec::new() };
    if c.link.is_none() {
        return Vec::new();
    }
    let Some(Place::Zone(at)) = t.state.place_of(uid) else { return Vec::new() };
    let Some((x, y)) = cell(&at) else { return Vec::new() };
    let flip = if filters::controller(uid, &t.state) == Some(1) { -1 } else { 1 };
    c.arrows
        .iter()
        .filter_map(|a| {
            let (dx, dy) = a.step();
            zone_at((x + dx * flip, y + dy * flip), seat_of_emz)
        })
        .collect()
}

/// `linkedZones(t, seat, gone)`: `seat`'s Main Monster Zones some face-up Link Monster points to, each once.
#[must_use]
pub fn linked_zones(t: &FxTable, seat: i32, gone: &[i32]) -> Vec<Zone> {
    let mut out: Vec<Zone> = Vec::new();
    for u in t.state.on_field().into_iter().filter(|u| !gone.contains(u)) {
        for z in points_to(t, u, seat) {
            if z.kind == ZoneKind::Monster && z.seat == seat && !out.contains(&z) {
                out.push(z);
            }
        }
    }
    out
}

/// `summonZones(t, seat, uid, gone)`: where `seat` may summon `uid` from where it is now, `gone` having left first.
#[must_use]
pub fn summon_zones(t: &FxTable, seat: i32, uid: i32, gone: &[i32]) -> Vec<Zone> {
    let s = &t.state;
    let Some(c) = t.card(uid) else { return Vec::new() };
    let Some(inst) = t.inst(uid) else { return Vec::new() };
    let from_extra = matches!(s.place_of(uid), Some(Place::Pile(p)) if p.kind == PileKind::Extra);
    let free = |z: &Zone| at(s, z).is_none_or(|u| gone.contains(&u) || u == uid);
    let main: Vec<Zone> =
        (0..5).map(|i| Zone { seat, kind: ZoneKind::Monster, index: i }).filter(|z| free(z)).collect();
    let holds_emz = s
        .emz
        .iter()
        .flatten()
        .any(|u| !gone.contains(u) && *u != uid && s.card(*u).is_some_and(|c| c.controller == seat));
    let emz: Vec<Zone> = if holds_emz {
        Vec::new()
    } else {
        (0..s.emz.len())
            .map(|i| Zone { seat, kind: ZoneKind::Emz, index: crate::duel::state::index_of(i) })
            .filter(|z| free(z))
            .collect()
    };
    let needs_link = from_extra && (c.link.is_some() || (c.pendulum() && inst.face_up()));
    if needs_link {
        let mut linked: Vec<Zone> = linked_zones(t, seat, gone).into_iter().filter(|z| free(z)).collect();
        linked.sort_by_key(|z| z.index);
        emz.into_iter().chain(linked).collect()
    } else if from_extra {
        main.into_iter().chain(emz).collect()
    } else {
        main
    }
}

/// `closedZones(t, seat, open)`: the zones of the kinds in `open` that are not among them, each with why.
#[must_use]
pub fn closed_zones(t: &FxTable, seat: i32, open: &[Zone]) -> Vec<(Zone, String)> {
    if open.is_empty() {
        return Vec::new();
    }
    let s = &t.state;
    let kinds: Vec<ZoneKind> = open.iter().map(|z| z.kind).collect();
    let mut all: Vec<Zone> = Vec::new();
    if kinds.contains(&ZoneKind::Monster) || kinds.contains(&ZoneKind::Emz) {
        all.extend((0..5).map(|i| Zone { seat, kind: ZoneKind::Monster, index: i }));
        all.extend((0..s.emz.len()).map(|i| Zone {
            seat,
            kind: ZoneKind::Emz,
            index: crate::duel::state::index_of(i),
        }));
    }
    if kinds.contains(&ZoneKind::Spell) {
        all.extend((0..5).map(|i| Zone { seat, kind: ZoneKind::Spell, index: i }));
    }
    let holds_emz = s.emz.iter().flatten().any(|u| s.card(*u).is_some_and(|c| c.controller == seat));
    let mut out: Vec<(Zone, String)> = Vec::new();
    for z in all.into_iter().filter(|z| !open.contains(z)) {
        let why = if let Some(there) = at(s, &z) {
            if s.card(there).is_some_and(|c| c.face_up()) {
                format!("Taken by {}", t.card(there).map_or_else(|| "a card".to_string(), |c| c.name.clone()))
            } else {
                "Taken by a set card".to_string()
            }
        } else if z.kind == ZoneKind::Emz && holds_emz {
            "You already use an Extra Monster Zone".to_string()
        } else if z.kind == ZoneKind::Emz {
            "Not a zone this summon can use".to_string()
        } else if kinds.contains(&ZoneKind::Emz) {
            "No Link Monster points here".to_string()
        } else {
            "Not a zone this can use".to_string()
        };
        if !out.iter().any(|(k, _)| *k == z) {
            out.push((z, why));
        }
    }
    out
}

// ---- restrictions -------------------------------------------------------------------------------------------------

/// `inForce(t)`: the restrictions binding now: those left by effects, and those a face-up card's continuous effects
/// apply while their condition holds.
#[must_use]
pub fn in_force(t: &FxTable) -> Vec<InForce> {
    let mut out = t.fx.restrictions.to_vec();
    out.extend(continuous(t));
    out
}

fn continuous(t: &FxTable) -> Vec<InForce> {
    let mut out = Vec::new();
    for uid in t.state.on_field() {
        let Some(inst) = t.inst(uid) else { continue };
        if !inst.face_up() || t.negated(uid) {
            continue;
        }
        let Some(script) = t.script(uid) else { continue };
        let Some(owner) = filters::controller(uid, &t.state) else { continue };
        for e in &script.effects {
            if e.kind != Kind::Continuous || e.leaves.is_empty() || t.book.unread(script.card, &e.id) {
                continue;
            }
            if e.condition.as_ref().is_some_and(|c| !filters::holds(c, &FxScope::new(t, owner, Some(uid)))) {
                continue;
            }
            for r in &e.leaves {
                for seat in seats_of(r.seat, owner) {
                    out.push(InForce {
                        restriction: r.clone(),
                        seat,
                        source: uid,
                        turn: t.state.turn,
                        lock: None,
                        link: None,
                    });
                }
            }
        }
    }
    out
}

/// `seatsOf(rel, owner)`: the absolute seats a restriction binds, from its source's controller.
#[must_use]
pub fn seats_of(rel: Rel, owner: i32) -> Vec<i32> {
    match rel {
        Rel::You => vec![owner],
        Rel::Them => vec![1 - owner],
        Rel::Any => vec![0, 1],
    }
}

/// `restricted(t, seat, ban, uid)`: the restriction that forbids `seat` to `ban` with `uid`.
#[must_use]
pub fn restricted(t: &FxTable, seat: i32, ban: Ban, uid: i32) -> Option<InForce> {
    let binds = |r: &InForce| {
        r.seat == seat
            && bans(r.restriction.ban, ban)
            && r.restriction
                .except
                .as_ref()
                .is_none_or(|e| !filters::matches(e, uid, &FxScope::new(t, seat, Some(r.source))))
    };
    // `inForce(t)`'s order, without a list made of it: Kotlin keeps that list once a table, the port has nowhere to.
    t.fx.restrictions.iter().find(|r| binds(r)).cloned().or_else(|| continuous(t).into_iter().find(binds))
}

/// `bans(held, asked)`: no Special Summons forbids those from the Extra Deck too.
pub(crate) fn bans(held: Ban, asked: Ban) -> bool {
    held == asked || (held == Ban::SpecialSummon && asked == Ban::SpecialSummonFromExtra)
}

/// `words(r)`.
#[must_use]
pub fn words(r: &InForce) -> String {
    let what = match r.restriction.ban {
        Ban::SpecialSummon => "Special Summon",
        Ban::SpecialSummonFromExtra => "Special Summon from the Extra Deck",
        Ban::NormalSummon => "Normal Summon or Set",
        Ban::Activate => "activate cards or effects",
    };
    format!(
        "A restriction is in force: you cannot {what}{}",
        if r.restriction.except.is_some() { " except as it allows." } else { "." }
    )
}

/// `specialRefusal(t, seat, uid, kind)`: why `seat` may not Special Summon `uid` now as a `kind` Summon.
#[must_use]
pub fn special_refusal(t: &FxTable, seat: i32, uid: i32, kind: ProcKind) -> Option<String> {
    special_refused(t, seat, uid, kind, true).map(Cow::into_owned)
}

/// Whether [`special_refusal`] refuses, its words left unwritten.
pub(crate) fn special_barred(t: &FxTable, seat: i32, uid: i32, kind: ProcKind) -> bool {
    special_refused(t, seat, uid, kind, false).is_some()
}

/// A reason in words when `told`, else empty: most are asked only whether there is one.
#[allow(clippy::unnecessary_wraps)] // A reason is always a refusal's, which is a reason or none.
pub(crate) fn why(told: bool, words: impl FnOnce() -> String) -> Option<Cow<'static, str>> {
    Some(if told { Cow::Owned(words()) } else { Cow::Borrowed("") })
}

fn special_refused(t: &FxTable, seat: i32, uid: i32, kind: ProcKind, told: bool) -> Option<Cow<'static, str>> {
    let Some(c) = t.card(uid) else { return Some("That card is not known.".into()) };
    if !c.monster() {
        return Some("Only a monster is Special Summoned.".into());
    }
    let p = t.state.place_of(uid);
    let from_extra = matches!(p, Some(Place::Pile(x)) if x.kind == PileKind::Extra);
    if let Some(r) = restricted(t, seat, if from_extra { Ban::SpecialSummonFromExtra } else { Ban::SpecialSummon }, uid)
    {
        return why(told, || words(&r));
    }
    let rule = t.script(uid).and_then(|s| s.summon.as_ref());
    let code = t.code(uid);
    if rule.is_some_and(|r| r.once_per_turn)
        && let Some(code) = code
        && t.fx.specials.get(&seat).is_some_and(|s| s.contains(&code))
    {
        return Some(ONCE_SPECIAL.into());
    }
    let proper = t.fx.proper.contains(&uid);
    if let Some(first) = rule.and_then(|r| r.must_first_be)
        && kind != first
        && !proper
    {
        return why(told, || format!("It must first be {} Summoned.", proc_word(first)));
    }
    let revived = matches!(p, Some(Place::Pile(x)) if matches!(x.kind, PileKind::Gy | PileKind::Banished));
    if revived && !proper && (c.extra_deck() || c.frames.contains(&CardFrame::Ritual)) {
        return Some("It was not properly summoned, so it is not Special Summoned from there.".into());
    }
    if let Some(own) = c.frame_proc()
        && from_extra
        && c.extra_deck()
        && kind != ProcKind::Special
        && kind != own
        && rule.is_none_or(|r| r.must_first_be.is_none())
    {
        return why(told, || format!("A {} Monster comes from the Extra Deck by its own summon.", proc_word(own)));
    }
    None
}

/// `procWord(k)`.
#[must_use]
pub fn proc_word(k: ProcKind) -> &'static str {
    match k {
        ProcKind::Normal => "Normal",
        ProcKind::Tribute => "Tribute",
        ProcKind::Flip => "Flip",
        ProcKind::Special | ProcKind::Inherent => "Special",
        ProcKind::Fusion => "Fusion",
        ProcKind::Synchro => "Synchro",
        ProcKind::Xyz => "Xyz",
        ProcKind::Link => "Link",
        ProcKind::Ritual => "Ritual",
        ProcKind::Pendulum => "Pendulum",
    }
}

// ---- once per turn ------------------------------------------------------------------------------------------------

/// `optKey(card, effect, opt, uid, life)`: what a use is counted under; none for a rule this build cannot read.
#[must_use]
pub fn opt_key(card: i32, effect: &str, opt: &Opt, uid: i32, life: i32) -> Option<String> {
    match opt {
        Opt::ByName(b) => Some(format!("name:{card}:{}", b.group.as_deref().unwrap_or(effect))),
        Opt::PerCopy => Some(format!("copy:{uid}:{life}:{effect}")),
        Opt::PerDuel => Some(format!("duel:{card}:{effect}")),
        Opt::Unknown(_) => None,
    }
}

/// `optRefusal(t, seat, uid, effect, opt)`: why `seat` may not use the effect under `opt` again now.
#[must_use]
pub fn opt_refusal(t: &FxTable, seat: i32, uid: i32, effect: &str, opt: Option<&Opt>) -> Option<&'static str> {
    let opt = opt?;
    let card = t.code(uid)?;
    let Some(key) = opt_key(card, effect, opt, uid, t.fx.life(uid)) else { return Some(OPT_UNREAD) };
    let used = t.fx.uses.iter().filter(|u| u.seat == seat && u.key == key).count();
    let times = match opt {
        Opt::ByName(b) => b.times,
        _ => 1,
    };
    (i64::try_from(used).expect("a count") >= i64::from(times)).then_some(if *opt == Opt::PerDuel {
        OPD_USED
    } else {
        OPT_USED
    })
}

/// `use(t, seat, uid, effect, opt, link)`: the state with the use counted (nothing when there is no rule).
#[must_use]
pub fn use_(t: &FxTable, seat: i32, uid: i32, effect: &Word, opt: Option<&Opt>, link: Option<i32>) -> FxState {
    let mut fx = FxState::clone(&t.fx);
    let Some(opt) = opt else { return fx };
    let Some(card) = t.code(uid) else { return fx };
    let life = t.fx.life(uid);
    let Some(key) = opt_key(card, effect, opt, uid, life) else { return fx };
    let refunds = matches!(opt, Opt::ByName(b) if b.refunds());
    fx.uses.push(OptUse {
        seat,
        card,
        effect: effect.clone(),
        key,
        uid,
        life,
        turn: t.state.turn,
        duel: *opt == Opt::PerDuel,
        link,
        refunds,
    });
    fx
}

/// `conditionRefusal(t, seat, uid, e)`: why `seat` may not activate `e` because of its own "the turn you activate
/// this" conditions.
#[must_use]
pub fn condition_refusal(t: &FxTable, seat: i32, uid: i32, e: &Effect) -> Option<String> {
    if e.leaves.is_empty() || e.kind == Kind::Continuous {
        return None;
    }
    for r in &e.leaves {
        if !seats_of(r.seat, seat).contains(&seat) {
            continue;
        }
        let done = t.fx.deeds.iter().find(|d| {
            d.seat == seat
                && !(r.ban == Ban::Activate && d.uid == uid)
                && bans(r.ban, if d.ban == Ban::SpecialSummon && d.extra { Ban::SpecialSummonFromExtra } else { d.ban })
                && (r.except.is_none()
                    || t.inst(d.uid).is_none()
                    || !filters::matches(
                        r.except.as_ref().expect("an exception"),
                        d.uid,
                        &FxScope::new(t, seat, Some(uid)),
                    ))
        });
        let Some(done) = done else { continue };
        return Some(format!(
            "It cannot be activated the turn you {}{}",
            deed_words(done),
            if r.except.is_some() { " other than as it allows." } else { "." }
        ));
    }
    None
}

fn deed_words(d: &Deed) -> &'static str {
    match d.ban {
        Ban::NormalSummon => "Normal Summon or Set",
        Ban::SpecialSummon | Ban::SpecialSummonFromExtra => {
            if d.extra {
                "Special Summon from the Extra Deck"
            } else {
                "Special Summon"
            }
        }
        Ban::Activate => "activate another card or effect",
    }
}
