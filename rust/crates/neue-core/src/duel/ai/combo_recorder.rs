//! `core/duel/ai/Combos.kt`'s `ComboRecorder`: a span of the log turned back into steps a combo can replay, every move
//! written as the command that makes it. Read as a seat saw it, a card it never saw is named by its coordinate, and a
//! move of a card with neither is no step.
//!
//! Parity lane: `duel-combos`.

use std::rc::Rc;

use crate::ai;
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::log::DuelEntry;
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::text::notation;
use crate::duel::text::shortcut_line::{ShortcutAnswers, position_word};
use crate::duel::verbs::{self, CardKind, DuelCatalog, name_of};
use crate::duel::view::DuelSight;

/// Who a span is read for: a seat, or everyone; and how its cards are named.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    /// `catalog`.
    pub catalog: &'a dyn DuelCatalog,
    /// `seat`: none reads every card.
    pub seat: Option<i32>,
    /// `secret`: the duel's, for a hidden hand's order.
    pub secret: i64,
}

/// `steps(start, entries, catalog, seat, secret)`: the span as the lines a combo keeps.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn steps(start: &Rc<DuelState>, entries: &[DuelEntry], reader: Reader<'_>) -> Result<Vec<String>, Thrown> {
    let mut s = start.clone();
    let mut out = Vec::new();
    let mut written: Vec<i32> = Vec::new();
    // The card the last step written activated, and whether that step's own link has gone by: "activate" says both (B1079).
    let mut up: Option<(i32, bool)> = None;
    for (k, e) in entries.iter().enumerate() {
        let after = applied(&s, e)?;
        if !written.contains(&e.group) {
            if shortcut_kind(entries.iter().filter(|x| x.group == e.group)).is_some() {
                written.push(e.group);
                up = None;
                let end = entries[k..].iter().position(|x| x.group != e.group).map_or(entries.len(), |n| k + n);
                out.extend(shortcut(&s, &entries[k..end], reader)?);
            } else if let (Some((uid, linked)), DuelAction::ChainAdd(link)) = (up, &e.action)
                && link.uid == Some(uid)
            {
                // Its next effect, chained to its own: "link" there would read as the activation's.
                if linked {
                    let card = s.card(uid).ok_or(Thrown::NO_SUCH_ELEMENT)?;
                    out.push(format!("chain {} from field", name_of(reader.catalog, card)));
                }
                up = (!linked).then_some((uid, true));
            } else {
                let said = command(&s, &e.action, reader.catalog, &|uid| {
                    named(&s, &after, uid, reader)
                        .or_else(|| (!hidden(&s, &after, uid, reader)).then(|| format!("#{uid}")))
                });
                if let Some(step) = said {
                    up = match &e.action {
                        DuelAction::Move(m) if step.starts_with("activate ") => Some((m.uid, false)),
                        _ => None,
                    };
                    // Nor may another copy's, that stands there already.
                    let card = step.strip_prefix("link ");
                    let other = card.filter(|card| {
                        let last = out.last().and_then(|last| last.strip_prefix("activate "));
                        last.and_then(|last| last.strip_prefix(card)).is_some_and(|rest| rest.starts_with(' '))
                    });
                    let step = other.map_or_else(|| step.clone(), |card| format!("chain {card} from field"));
                    out.push(step);
                }
            }
        }
        s = after;
    }
    Ok(out)
}

fn applied(s: &Rc<DuelState>, e: &DuelEntry) -> Result<Rc<DuelState>, Thrown> {
    Ok(match rules::apply(s, &e.action, e.seat)? {
        Outcome::Ok(next) => next,
        Outcome::Refused(_) => s.clone(),
    })
}

/// How a step names a card: its name, or where it stands when the seat never saw it; none when neither can be said.
fn named(before: &DuelState, after: &DuelState, uid: i32, reader: Reader<'_>) -> Option<String> {
    match reader.seat {
        Some(seat) if !knew(before, after, uid, seat) => notation::coord_of(before, uid, seat, reader.secret),
        _ => before.card(uid).map(|c| name_of(reader.catalog, c)),
    }
}

/// What a group of entries was: an activation by a Shortcut (true), a resolution by one (false), or made by hand.
fn shortcut_kind<'a>(group: impl Iterator<Item = &'a DuelEntry>) -> Option<bool> {
    let mut resolved = false;
    for tag in group.filter_map(|e| e.fx.as_ref()) {
        if tag.part == FxTag::COST || tag.part == FxTag::ACTIVATE {
            return Some(true);
        }
        resolved |= tag.part == FxTag::RESOLVE;
    }
    resolved.then_some(false)
}

/// A group a Shortcut made, as the one line that makes it again: `u <card> <effect> …` with the answers it was given.
fn shortcut(start: &Rc<DuelState>, group: &[DuelEntry], reader: Reader<'_>) -> Result<Option<String>, Thrown> {
    if shortcut_kind(group.iter()) == Some(false) {
        let links = group.iter().filter(|e| matches!(e.action, DuelAction::ChainResolve)).count();
        return Ok(Some(if links > 1 { "resolve all by shortcut" } else { "resolve by shortcut" }.to_string()));
    }
    let tag = group
        .iter()
        .filter_map(|e| e.fx.as_ref())
        .find(|t| t.part == FxTag::COST || t.part == FxTag::ACTIVATE)
        .ok_or(Thrown::NO_SUCH_ELEMENT)?;
    let mut name: Option<String> = None;
    let mut said = ShortcutAnswers::default();
    let mut s = start.clone();
    for e in group {
        let after = applied(&s, e)?;
        let n = |uid: i32| named(&s, &after, uid, reader);
        if name.is_none() && s.cards.contains(tag.uid) {
            name = n(tag.uid);
        }
        let viewer = e.seat.or(reader.seat).unwrap_or(0);
        if e.fx.is_some() {
            match &e.action {
                DuelAction::ChainAdd(a) => said.target.extend(a.targets.iter().filter_map(|t| n(*t))),
                DuelAction::Target(a) if a.on => said.target.extend(a.to.iter().filter_map(|t| n(*t))),
                DuelAction::Move(a) => {
                    if a.uid != tag.uid
                        && let Some(picked) = n(a.uid)
                        && !said.pick.contains(&picked)
                    {
                        said.pick.push(picked);
                    }
                    if let Place::Zone(z) = &a.to {
                        said.zone.extend(notation::slot_coord(&a.to, viewer));
                        if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz)
                            && !matches!(s.place_of(a.uid), Some(Place::Zone(_)))
                        {
                            said.pos.extend(a.pos.map(|p| position_word(p).to_string()));
                        }
                    }
                }
                DuelAction::Token(a) => {
                    said.zone.extend(notation::slot_coord(&Place::Zone(a.to), viewer));
                    said.pos.push(position_word(a.pos).to_string());
                }
                _ => {}
            }
        }
        s = after;
    }
    said.target = ai::distinct(said.target);
    Ok(name.map(|card| format!("u {card} {}{}", tag.effect, said.words())))
}

fn hidden(before: &DuelState, after: &DuelState, uid: i32, reader: Reader<'_>) -> bool {
    reader.seat.is_some_and(|seat| !knew(before, after, uid, seat))
}

/// `knew(before, after, uid, seat)`: whether the seat knows which card this is, on either side of the move; a player
/// knows their own Deck and Extra Deck by their list.
fn knew(before: &DuelState, after: &DuelState, uid: i32, seat: i32) -> bool {
    if DuelSight::sees(before, uid, Some(seat)) || DuelSight::sees(after, uid, Some(seat)) {
        return true;
    }
    before.card(uid).is_some_and(|c| c.owner == seat)
        && matches!(before.place_of(uid), Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra))
}

/// `command(s, a, catalog, knows, coord)`: one action as a command line, or none for what a combo does not repeat. `name`
/// says a card, or that it cannot be said, and then nor can the move.
fn command(
    s: &DuelState,
    a: &DuelAction,
    catalog: &dyn DuelCatalog,
    name: &dyn Fn(i32) -> Option<String>,
) -> Option<String> {
    let mark = |n: Option<i32>, word: &str| n.map(|n| format!(" {word} {n}")).unwrap_or_default();
    let theirs = |seat: i32| if seat == 1 { "opp " } else { "" };
    match a {
        DuelAction::Move(a) => moved(s, a, catalog, name),
        DuelAction::Draw(a) => Some(if a.n == 1 { "draw".to_string() } else { format!("draw {}", a.n) }),
        DuelAction::Shuffle(a) => {
            Some(if a.pile == PileKind::Deck { "shuffle".to_string() } else { format!("shuffle {}", word(a.pile)) })
        }
        DuelAction::Position(a) => {
            let card = name(a.uid)?;
            let c = s.card(a.uid);
            // A Flip Summon: "flip" turns a monster up in Defence.
            let summons = a.pos == CardPosition::FaceUpAtk
                && c.is_some_and(|c| !c.face_up() && c.controller == s.active && name_of(catalog, c) == card)
                && matches!(s.place_of(a.uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
            if summons {
                return Some(format!("summon {card} from field"));
            }
            let flips = c.is_none_or(|c| c.face_up() != a.pos.face_up());
            Some(format!("{} {card}", if flips { "flip" } else { "pos" }))
        }
        DuelAction::ChainAdd(a) => {
            let uid = a.uid?;
            let card = name(uid)?;
            // "link" takes a copy in the hand before the one that stands here or lies in the GY.
            let at = match s.place_of(uid) {
                Some(Place::Zone(_)) => Some("field"),
                Some(Place::Pile(p)) if p.kind == PileKind::Gy => Some("graveyard"),
                _ => None,
            };
            Some(match at.filter(|_| twin(s, uid, &card, name)) {
                Some(at) => format!("chain {card} from {at}"),
                None => format!("link {card}"),
            })
        }
        DuelAction::Lp(a) => Some(match a.set {
            Some(set) => format!("lp {}={set}", theirs(a.seat)),
            None => format!("lp {}{}{}", theirs(a.seat), if a.delta >= 0 { "+" } else { "" }, a.delta),
        }),
        DuelAction::Phase(a) => Some(phase_word(a.phase).to_string()),
        DuelAction::Token(a) => {
            let pos = if a.pos == CardPosition::FaceUpAtk { " atk-pos" } else { "" };
            Some(format!("token {}{}{}{pos}", a.name, mark(a.atk, "atk"), mark(a.def, "def")))
        }
        DuelAction::Counter(a) => {
            Some(format!("{} {}", if a.delta > 0 { "counter" } else { "uncounter" }, name(a.uid)?))
        }
        DuelAction::Reveal(a) => Some(format!("reveal {}", name(*a.uids.first()?)?)),
        DuelAction::ChainResolve => Some("resolve".to_string()),
        DuelAction::ChainClear => Some("clear chain".to_string()),
        DuelAction::Negate(a) => Some(format!("negate {}", a.link)),
        DuelAction::Attack(a) => {
            let by = name(a.attacker)?;
            let at = a.target.map_or_else(|| Some("directly".to_string()), name)?;
            Some(format!("{by} attacks {at}"))
        }
        _ => None,
    }
}

/// Whether a card of the same name lies somewhere off the field, where `name` can say it.
fn twin(s: &DuelState, uid: i32, card: &str, name: &dyn Fn(i32) -> Option<String>) -> bool {
    s.cards.uids().iter().any(|u| {
        *u != uid && !matches!(s.place_of(*u), Some(Place::Zone(_))) && name(*u).is_some_and(|other| other == card)
    })
}

/// A phase as it is typed.
pub(super) fn phase_word(phase: DuelPhase) -> &'static str {
    match phase {
        DuelPhase::Draw => "dp",
        DuelPhase::Standby => "sp",
        DuelPhase::Main1 => "m1",
        DuelPhase::Battle => "bp",
        DuelPhase::Main2 => "m2",
        DuelPhase::End => "ep",
    }
}

fn moved(
    s: &DuelState,
    a: &action::Move,
    catalog: &dyn DuelCatalog,
    name: &dyn Fn(i32) -> Option<String>,
) -> Option<String> {
    let how = a.how.as_deref();
    if matches!(how, Some("resolve" | "negate")) {
        return None;
    }
    let card = name(a.uid)?;
    let from = s.place_of(a.uid);
    let source = match &from {
        Some(Place::Pile(p)) => format!(" from {}", word(p.kind)),
        // Another copy off the field would be taken for the one on it.
        Some(Place::Zone(_)) if twin(s, a.uid, &card, name) => " from field".to_string(),
        _ => String::new(),
    };
    let down = a.pos.is_some_and(|p| !p.face_up());
    // A monster dragged from the hand says no kind, and the turn's count takes it for its Normal Summon.
    let unsaid = how.is_none()
        && matches!(&from, Some(Place::Pile(p)) if p.kind == PileKind::Hand)
        && s.card(a.uid).is_some_and(|c| verbs::kind_of(c, catalog) == CardKind::Monster);
    match &a.to {
        Place::Zone(to) => {
            let zone = match to.kind {
                ZoneKind::Monster => format!("m{}", to.index.wrapping_add(1)),
                ZoneKind::Spell => format!("s{}", to.index.wrapping_add(1)),
                // Said from the actor's side: seat 1's left is the table's right.
                ZoneKind::Emz => if (to.index == 0) == (to.seat == 0) { "emz left" } else { "emz right" }.to_string(),
                ZoneKind::Field => "fz".to_string(),
            };
            let spell = matches!(to.kind, ZoneKind::Spell | ZoneKind::Field);
            let verb = if down {
                "set"
            } else if how == Some("place") {
                "place"
            } else if matches!(from, Some(Place::Zone(_))) {
                "move"
            } else if spell {
                if how == Some("activate") { "activate" } else { "place" }
            } else if matches!(how, Some("normal" | "tribute")) || unsaid {
                "summon"
            } else {
                "ss"
            };
            let def = if a.pos == Some(CardPosition::FaceUpDef) { " def" } else { "" };
            Some(format!("{verb} {card}{def}{source} to {zone}"))
        }
        Place::Pile(to) => Some(match to.kind {
            PileKind::Deck => {
                format!("{card}{source} to deck{}", if to.at == Some(Place::BOTTOM) { " bottom" } else { "" })
            }
            // "gy" at a line's end is a place to go to.
            PileKind::Banished if down => format!("bfd {card}{}", source.replace(" gy", " graveyard")),
            kind => format!("{card}{source} to {}", word(kind)),
        }),
        Place::Under(to) => Some(format!("attach {card}{source} to {}", name(to.host)?)),
        Place::Void => None,
    }
}

/// `needs(start, seat, entries, catalog)`: what a recorded line used from the hand it began with, by name.
///
/// # Errors
///
/// A seat the table does not hold.
pub fn needs(
    start: &DuelState,
    seat: i32,
    entries: &[DuelEntry],
    catalog: &dyn DuelCatalog,
) -> Result<Vec<String>, Thrown> {
    let hand = &start.seat(seat)?.hand;
    let used = ai::distinct(entries.iter().filter_map(|e| match &e.action {
        DuelAction::Move(a) => Some(a.uid),
        DuelAction::ChainAdd(a) => a.uid,
        _ => None,
    }));
    used.into_iter()
        .filter(|u| hand.contains(u) && DuelSight::sees(start, *u, Some(seat)))
        .map(|u| start.card_value(u).map(|c| name_of(catalog, c)))
        .collect()
}

/// A pile as a step says it.
fn word(kind: PileKind) -> &'static str {
    match kind {
        PileKind::Hand => "hand",
        PileKind::Deck => "deck",
        PileKind::Extra => "extra",
        PileKind::Gy => "gy",
        PileKind::Banished => "banished",
    }
}
