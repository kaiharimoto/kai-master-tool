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
            } else if let (Some((uid, false)), DuelAction::ChainAdd(link)) = (up, &e.action)
                && link.uid == Some(uid)
            {
                up = Some((uid, true));
            } else if let Some(step) = (Saying { s: &s, after: &after, reader }).command(&e.action) {
                up = match &e.action {
                    DuelAction::Move(m) if step.starts_with("activate ") => Some((m.uid, false)),
                    _ => None,
                };
                // Its next effect, chained to its own, or another copy's that stands there already: "link" there would read as
                // the activation's.
                let card = step.strip_prefix("link ");
                let other = card.filter(|card| {
                    let last = out.last().and_then(|last| last.strip_prefix("activate "));
                    last.and_then(|last| last.strip_prefix(card)).is_some_and(|rest| rest.starts_with(' '))
                });
                let step = other.map_or_else(|| step.clone(), |card| format!("chain {card} from field"));
                out.push(step);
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

/// One move as a step of a combo: the table before it and after, and who it is said to.
#[derive(Clone, Copy)]
struct Saying<'a> {
    s: &'a DuelState,
    after: &'a DuelState,
    reader: Reader<'a>,
}

impl Saying<'_> {
    fn knows(self, uid: i32) -> bool {
        !hidden(self.s, self.after, uid, self.reader)
    }

    /// Its name, to who knows it.
    fn called(self, uid: i32) -> Option<String> {
        self.s.card(uid).filter(|_| self.knows(uid)).map(|c| name_of(self.reader.catalog, c))
    }

    /// The other cards of its name.
    fn others(self, uid: i32) -> impl Iterator<Item = i32> {
        let name = self.called(uid);
        let all = self.s.cards.uids().iter().copied().filter(move |u| *u != uid && name.is_some());
        let name = self.called(uid);
        all.filter(move |u| self.called(*u) == name)
    }

    /// Whether another copy lies off the field, that would be taken for this one.
    fn twin(self, uid: i32) -> bool {
        let one_side = |u: i32| self.reader.seat.is_none() || self.side(u) == self.side(uid);
        self.others(uid).any(|u| !self.stands(u) && one_side(u))
    }

    fn stands(self, uid: i32) -> bool {
        matches!(self.s.place_of(uid), Some(Place::Zone(_)))
    }

    fn side(self, uid: i32) -> Option<i32> {
        match self.s.place_of(uid) {
            Some(Place::Pile(at)) => Some(at.seat),
            Some(Place::Under(at)) => self.s.card(at.host).map(|c| c.controller),
            _ => self.s.card(uid).map(|c| c.controller),
        }
    }

    /// The zone it stands in, where its name would do for the copy beside it (B1234), or is not to be read there yet: Set by the
    /// other player, and face-up only once it is moved.
    fn exactly(self, uid: i32) -> Option<String> {
        let seat = self.reader.seat?;
        let at = self.s.place_of(uid).filter(|at| matches!(at, Place::Zone(_)))?;
        let beside = self.others(uid).any(|u| self.stands(u) && self.side(u) == self.side(uid));
        if beside || !DuelSight::sees(self.s, uid, Some(seat)) { notation::slot_coord(&at, seat) } else { None }
    }

    fn coord(self, uid: i32) -> Option<String> {
        notation::coord_of(self.s, uid, self.reader.seat?, self.reader.secret)
    }

    /// How a step names a card: its zone, its name, "their" before one of the other side's, or where it stands when the seat never
    /// saw it; none when it cannot be said, and then nor can the move.
    fn name(self, uid: i32) -> Option<String> {
        let plain = self.target(uid)?;
        let theirs = self.reader.seat.is_some_and(|seat| self.side(uid) != Some(seat));
        let named = self.called(uid).is_some_and(|name| name == plain) && self.exactly(uid).is_none();
        Some(if theirs && named { format!("their {plain}") } else { plain })
    }

    /// The same of a card that is attacked, which is the other side's always.
    fn target(self, uid: i32) -> Option<String> {
        if !self.knows(uid) {
            return self.coord(uid);
        }
        let Some(name) = self.called(uid) else { return Some(format!("#{uid}")) };
        Some(self.exactly(uid).unwrap_or(name))
    }

    /// `command(s, a, catalog, knows, coord, seat)`: the action as a command line, or none for what a combo does not repeat.
    fn command(self, a: &DuelAction) -> Option<String> {
        let mark = |n: Option<i32>, word: &str| n.map(|n| format!(" {word} {n}")).unwrap_or_default();
        // "opp" is the other player to who plays the combo (B1242), and the second seat to nobody in particular.
        let theirs = |seat: i32| if seat == self.reader.seat.unwrap_or(0) { "" } else { "opp " };
        match a {
            DuelAction::Move(a) => self.moved(a),
            DuelAction::Draw(a) => Some(if a.n == 1 { "draw".to_string() } else { format!("draw {}", a.n) }),
            DuelAction::Shuffle(a) => {
                Some(if a.pile == PileKind::Deck { "shuffle".to_string() } else { format!("shuffle {}", word(a.pile)) })
            }
            DuelAction::Position(a) => {
                let card = self.name(a.uid)?;
                let c = self.s.card(a.uid);
                // A Flip Summon: "flip" turns a monster up in Defence.
                let summons = a.pos == CardPosition::FaceUpAtk
                    && c.is_some_and(|c| !c.face_up() && c.controller == self.s.active && self.knows(a.uid))
                    && matches!(self.s.place_of(a.uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
                if summons {
                    let from = if self.exactly(a.uid).is_none() { " from field" } else { "" };
                    return Some(format!("summon {card}{from}"));
                }
                let flips = c.is_none_or(|c| c.face_up() != a.pos.face_up());
                Some(format!("{} {card}", if flips { "flip" } else { "pos" }))
            }
            DuelAction::ChainAdd(a) => {
                let uid = a.uid?;
                let card = self.name(uid)?;
                // "link" takes a copy in the hand before the one that stands here or lies in the GY.
                let at = match self.s.place_of(uid) {
                    Some(Place::Zone(_)) => Some("field"),
                    Some(Place::Pile(p)) if p.kind == PileKind::Gy => Some("graveyard"),
                    _ => None,
                };
                Some(match at.filter(|_| self.exactly(uid).is_none() && self.twin(uid)) {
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
                Some(format!("{} {}", if a.delta > 0 { "counter" } else { "uncounter" }, self.name(a.uid)?))
            }
            DuelAction::Reveal(a) => Some(format!("reveal {}", self.name(*a.uids.first()?)?)),
            DuelAction::ChainResolve => Some("resolve".to_string()),
            DuelAction::ChainClear => Some("clear chain".to_string()),
            DuelAction::Negate(a) => Some(format!("negate {}", a.link)),
            DuelAction::Attack(a) => {
                let by = self.name(a.attacker)?;
                let at = a.target.map_or_else(|| Some("directly".to_string()), |uid| self.target(uid))?;
                Some(format!("{by} attacks {at}"))
            }
            _ => None,
        }
    }

    fn moved(self, a: &action::Move) -> Option<String> {
        let how = a.how.as_deref();
        if matches!(how, Some("resolve" | "negate")) {
            return None;
        }
        let card = self.name(a.uid)?;
        let from = self.s.place_of(a.uid);
        let source = match &from {
            Some(Place::Pile(p)) => format!(" from {}", word(p.kind)),
            // Another copy off the field would be taken for the one on it.
            Some(Place::Zone(_)) if self.exactly(a.uid).is_none() && self.twin(a.uid) => " from field".to_string(),
            _ => String::new(),
        };
        let down = a.pos.is_some_and(|p| !p.face_up());
        // A monster dragged from the hand says no kind, and the turn's count takes it for its Normal Summon.
        let unsaid = how.is_none()
            && matches!(&from, Some(Place::Pile(p)) if p.kind == PileKind::Hand)
            && self.s.card(a.uid).is_some_and(|c| verbs::kind_of(c, self.reader.catalog) == CardKind::Monster);
        if let Some(turned) = self.turned(a, &card, &source) {
            return Some(turned);
        }
        match &a.to {
            Place::Zone(to) => {
                let theirs = if self.reader.seat.is_some_and(|seat| seat != to.seat) { "o" } else { "" };
                let zone = match to.kind {
                    ZoneKind::Monster => format!("{theirs}m{}", to.index.wrapping_add(1)),
                    ZoneKind::Spell => format!("{theirs}s{}", to.index.wrapping_add(1)),
                    // Said from the actor's side: seat 1's left is the table's right.
                    ZoneKind::Emz => if (to.index == 0) == (self.reader.seat.unwrap_or(to.seat) == 0) {
                        "emz left"
                    } else {
                        "emz right"
                    }
                    .to_string(),
                    ZoneKind::Field => format!("{theirs}fz"),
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
            Place::Under(to) => Some(format!("attach {card}{source} to {}", self.name(to.host)?)),
            Place::Void => None,
        }
    }

    /// A card turned over where it lies, banished or in the Extra Deck: "to" the pile it is in is no move (B1235).
    fn turned(self, a: &action::Move, card: &str, source: &str) -> Option<String> {
        let up = |uid: i32| self.s.card(uid).map(|c| c.face_up());
        let Some(Place::Pile(lies)) = self.s.place_of(a.uid) else { return None };
        let there =
            |at: Option<&Place>| matches!(at, Some(Place::Pile(p)) if (p.kind, p.seat) == (lies.kind, lies.seat));
        if !matches!(lies.kind, PileKind::Banished | PileKind::Extra)
            || !there(Some(&a.to))
            || a.pos.is_none_or(|pos| Some(pos.face_up()) == up(a.uid))
        {
            return None;
        }
        // Its place in the pile, where a copy there that is turned otherwise would do for it.
        let mixed = self.others(a.uid).any(|u| up(u) != up(a.uid) && there(self.s.place_of(u).as_ref()));
        let at = if mixed { self.coord(a.uid) } else { None };
        Some(at.map_or_else(|| format!("flip {card}{source}"), |at| format!("flip {at}")))
    }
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
