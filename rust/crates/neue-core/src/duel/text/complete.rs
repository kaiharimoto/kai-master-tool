//! `core/duel/text/DuelComplete.kt`: what could come next as a move is typed, best first: a line from history, a verb, a
//! card in reach with its coordinate, a zone, a phase, a cue for Ai, a question. Only cards the seat can see are named;
//! a hidden one is offered by its coordinate alone, and nothing is offered in an order the seat could not see.
//!
//! A cursor is counted as Kotlin counts it, in UTF-16 units.
//!
//! Parity lane: `duel-complete`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{Place, Zone};
use crate::duel::rules::zone_count;
use crate::duel::state::{DuelState, PileKind, ZoneKind, index_of};
use crate::duel::verbs::{DuelVerb, can_attack, field_zone, kind_of, name_of, zone_kind};
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::command::verb_word;
use super::lookup::{Lookup, Search, listed, lookup};
use super::{Eyes, distinct, letters, name_score, notation, spaced, unit_slice, units};

/// `DuelComplete.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Kind {
    History,
    Verb,
    Card,
    Zone,
    Phase,
    Cue,
    Query,
}

/// `DuelComplete.Suggestion`: `insert` replaces the word under the cursor, from `from` to the cursor; a history line
/// replaces the whole line.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Suggestion {
    pub insert: String,
    pub label: String,
    pub kind: Kind,
    pub from: usize,
}

const VERBS: [(&str, &str); 31] = [
    ("summon", "Summon"),
    ("set", "Set"),
    ("activate", "Activate"),
    ("attack", "Attack"),
    ("ss", "Special Summon"),
    ("target", "Target"),
    ("gy", "Send to the GY"),
    ("banish", "Banish"),
    ("add", "Add to the hand"),
    ("flip", "Flip"),
    ("pos", "Change position"),
    ("attach", "Attach as material"),
    ("detach", "Detach"),
    ("reveal", "Reveal"),
    ("counter", "Counters"),
    ("move", "Move"),
    ("place", "Place"),
    ("chain", "Chain"),
    ("resolve", "Resolve the chain"),
    ("draw", "Draw"),
    ("mill", "Mill"),
    ("lp", "Life points"),
    ("token", "Token"),
    ("open", "Open a pile"),
    ("read", "Read a card"),
    ("say", "Say"),
    ("undo", "Undo"),
    ("swap", "Sit at the other seat"),
    ("random", "A card at random"),
    ("discard", "Discard"),
    ("spin", "Shuffle into the Deck"),
];

const PHASES: [(&str, DuelPhase); 6] = [
    ("dp", DuelPhase::Draw),
    ("sp", DuelPhase::Standby),
    ("m1", DuelPhase::Main1),
    ("bp", DuelPhase::Battle),
    ("m2", DuelPhase::Main2),
    ("ep", DuelPhase::End),
];

const CUES: [&str; 8] =
    ["no response", "your move", "over to you", "done", "don't wait", "catch up", "respond", "pass"];

const QUERIES: [(&str, &str); 11] = [
    ("hand", "Your hand"),
    ("field", "Your field"),
    ("their field", "Their field"),
    ("board", "Both fields"),
    ("gy", "Your GY"),
    ("ogy", "Their GY"),
    ("ban", "Your banished cards"),
    ("oban", "Their banished cards"),
    ("lp", "Life points"),
    ("chain", "The chain"),
    ("turn", "Turn and phase"),
];

const PILES: [(&str, &str); 5] = [
    ("gy", "The GY"),
    ("ban", "Banished"),
    ("hand", "The hand"),
    ("deck", "The top of the Deck"),
    ("ex", "The Extra Deck"),
];

const OPENS: [&str; 7] = ["gy", "ogy", "ban", "oban", "ex", "oex", "dk"];

const FACE_DOWN: &str = "Face-down card";

/// `cursor.coerceIn(0, text.length)`.
pub(super) fn within(cursor: i32, length: usize) -> usize {
    usize::try_from(cursor).unwrap_or(0).min(length)
}

/// The word under the cursor `at` and where it starts.
pub(super) fn word(text: &[u16], at: usize) -> (String, usize) {
    let stop = |u: &u16| *u == u16::from(b' ') || *u == u16::from(b';');
    let from = text[..at].iter().rposition(stop).map_or(0, |i| i + 1);
    (unit_slice(text, from, at), from)
}

/// `apply(text, cursor, s)`: `text` with `s` put in at the cursor: the new line and where the cursor goes.
#[must_use]
pub fn apply(text: &str, cursor: i32, s: &Suggestion) -> (String, i32) {
    if s.kind == Kind::History {
        return (s.insert.clone(), index_of(kotlin::length(&s.insert)));
    }
    let text = units(text);
    let at = within(cursor, text.len());
    let from = s.from.min(at);
    let tail = unit_slice(&text, at, text.len());
    let space = if tail.starts_with(' ') { "" } else { " " };
    let head = format!("{}{}{space}", unit_slice(&text, 0, from), s.insert);
    let cursor = index_of(from + kotlin::length(&s.insert) + space.len());
    (head + &tail, cursor)
}

/// What the table offers a word being typed, gathered with its score.
struct Offer<'a> {
    s: &'a DuelState,
    eyes: Eyes<'a>,
    prefix: String,
    from: usize,
    scored: Vec<(Suggestion, i32)>,
}

impl Offer<'_> {
    fn add(&mut self, insert: impl Into<String>, label: impl Into<String>, kind: Kind, score: i32) {
        self.at(insert.into(), label.into(), kind, self.from, score);
    }

    fn at(&mut self, insert: String, label: String, kind: Kind, from: usize, score: i32) {
        if !self.scored.iter().any(|(s, _)| s.insert == insert && s.kind == kind) {
            self.scored.push((Suggestion { insert, label, kind, from }, score));
        }
    }

    fn starts(&self, word: &str) -> bool {
        kotlin::lowercase(word).starts_with(&self.prefix)
    }

    fn sees(&self, uid: i32) -> bool {
        DuelSight::sees(self.s, uid, Some(self.eyes.seat))
    }

    fn name(&self, uid: i32) -> Option<String> {
        self.s.card(uid).map(|c| name_of(self.eyes.catalog, c))
    }

    /// The cards in reach, by name or coordinate.
    fn cards(&mut self, score: i32, keep: impl Fn(i32) -> bool) -> Result<(), Thrown> {
        for uid in reach(self.s, self.eyes)?.into_iter().filter(|u| keep(*u)) {
            let coord = notation::coord_of(self.s, uid, self.eyes.seat, self.eyes.secret);
            let name = if self.sees(uid) || listed(self.s, uid, self.eyes.seat) { self.name(uid) } else { None };
            let named = match &name {
                Some(name) if !self.prefix.is_empty() => name_score::of(&self.prefix, name),
                _ => 0,
            };
            if named <= 0 && !coord.as_ref().is_some_and(|c| self.starts(c)) {
                continue;
            }
            let called = name.as_deref().unwrap_or(FACE_DOWN);
            let (insert, label) = match coord {
                Some(at) => (at.clone(), format!("{called} \u{00b7} {at}")),
                None => (kotlin::lowercase(called), called.to_string()),
            };
            self.add(insert, label, Kind::Card, score + named / 10);
        }
        Ok(())
    }

    /// Zones free or taken, on the seat's side or the other's.
    fn zones(&mut self, score: i32, kinds: &[ZoneKind], free: bool, mine: bool) -> Result<(), Thrown> {
        let seat = self.eyes.seat;
        let side = if mine { seat } else { 1 - seat };
        for kind in [ZoneKind::Monster, ZoneKind::Emz, ZoneKind::Spell, ZoneKind::Field] {
            if !kinds.contains(&kind) {
                continue;
            }
            for index in 0..zone_count(kind) {
                let z = Zone { seat: if kind == ZoneKind::Emz { seat } else { side }, kind, index };
                let there = self.s.at(&z)?;
                if there.is_none() != free {
                    continue;
                }
                let Some(coord) = notation::slot_coord(&Place::Zone(z), seat).filter(|c| self.starts(c)) else {
                    continue;
                };
                let label = if let Some(uid) = there {
                    self.taken(uid, &coord)
                } else {
                    let at = notation::parse(&coord).map(|c| notation::label(&c)).unwrap_or_default();
                    format!("{at} (empty)")
                };
                self.add(coord, label, Kind::Zone, score);
            }
        }
        Ok(())
    }

    fn taken(&self, uid: i32, coord: &str) -> String {
        let name = if self.sees(uid) { self.name(uid) } else { None };
        format!("{} \u{00b7} {coord}", name.as_deref().unwrap_or(FACE_DOWN))
    }

    /// The first word: verbs, letters, phases, cues, questions, cards.
    fn first(&mut self) -> Result<(), Thrown> {
        if self.prefix.is_empty() {
            return Ok(());
        }
        for (v, label) in VERBS {
            if self.starts(v) {
                self.add(v, label, Kind::Verb, 70 - index_of(v.len()));
            }
        }
        if kotlin::length(&self.prefix) == 1 {
            for (letter, label) in letters::key_hints() {
                if letter == self.prefix {
                    self.add(letter, format!("{label} (key)"), Kind::Verb, 75);
                }
            }
        }
        for (p, phase) in PHASES {
            if self.starts(p) {
                self.add(p, format!("{} Phase", phase.label()), Kind::Phase, 60);
            }
        }
        for (word, label, score) in [("end", "End the turn", 58), ("next", "Next phase", 57)] {
            if self.starts(word) {
                self.add(word, label, Kind::Phase, score);
            }
        }
        for cue in CUES {
            if kotlin::length(&self.prefix) >= 2 && self.starts(cue) {
                self.add(cue, format!("Ai: {cue}"), Kind::Cue, 50);
            }
        }
        for (q, label) in QUERIES {
            if self.starts(q) {
                self.add(q, label, Kind::Query, 45);
            }
        }
        self.cards(40, |_| true)
    }

    /// After "attack X": their monsters, or direct.
    fn attacked(&mut self) -> Result<(), Thrown> {
        self.zones(80, &[ZoneKind::Monster], false, false)?;
        let s = self.s;
        for (at, uid) in ["e1", "e2"].into_iter().zip(s.emz.iter()) {
            if let Some(uid) = uid
                && s.card(*uid).is_none_or(|c| c.controller != self.eyes.seat)
                && self.starts(at)
            {
                self.add(at, self.taken(*uid, at), Kind::Zone, 80);
            }
        }
        if self.starts("direct") {
            self.add("direct", "Attack directly", Kind::Zone, 70);
        }
        Ok(())
    }

    /// After a verb and its card: where it goes.
    fn placed(&mut self, verb: Option<DuelVerb>, card: Option<&str>) -> Result<(), Thrown> {
        use ZoneKind::{Emz, Field, Monster, Spell};
        let (s, Eyes { seat, catalog, secret }) = (self.s, self.eyes);
        let card = match card {
            Some(q) => match lookup(q, s, seat, catalog, &Search { secret, ..Search::default() })? {
                Lookup::One(uid) => Some(uid),
                _ => None,
            },
            None => None,
        };
        let kind = card.filter(|u| self.sees(*u)).and_then(|u| {
            let of = |v| zone_kind(s, seat, u, v, catalog);
            verb.and_then(of).or_else(|| of(DuelVerb::Default))
        });
        // The Field Zone is no way to go for a card it does not take; where the card is not known yet, it may be.
        let of = |u: i32| s.card(u).filter(|_| self.sees(u)).map(|c| kind_of(c, catalog));
        let field = card.is_none_or(|u| field_zone(of(u)).is_none());
        match (verb, kind) {
            (Some(DuelVerb::Attach), _) => self.zones(80, &[Monster, Emz], false, true),
            (Some(DuelVerb::Target), _) => self.cards(70, |_| true),
            (_, Some(Monster)) => self.zones(80, &[Monster, Emz], true, true),
            (_, Some(Spell)) => self.zones(80, &[Spell], true, true),
            (_, Some(Field)) => self.zones(80, &[Field], true, true),
            _ => {
                let free = if field { &[Monster, Spell, Field, Emz][..] } else { &[Monster, Spell, Emz][..] };
                self.zones(60, free, true, true)?;
                for (p, label) in PILES {
                    if self.starts(p) {
                        self.add(p, label, Kind::Zone, 55);
                    }
                }
                Ok(())
            }
        }
    }

    /// After a verb: the cards it could take.
    fn taking(&mut self, head: &str, verb: DuelVerb) -> Result<(), Thrown> {
        let play =
            matches!(verb, DuelVerb::Summon | DuelVerb::Set | DuelVerb::Special | DuelVerb::Activate | DuelVerb::Place);
        // A key's letter is a verb only before a coordinate: a card with none is not offered.
        let letter = kotlin::length(head) == 1 || letters::ROWS.iter().any(|r| r.two_letter() && r.letter == head);
        let (s, Eyes { seat, secret, .. }) = (self.s, self.eyes);
        self.cards(70, |u| {
            (!letter || notation::coord_of(s, u, seat, secret).is_some())
                && !(play && s.place_of(u).is_some_and(|p| p.is_pile(PileKind::Deck)))
        })?;
        if verb == DuelVerb::Target {
            self.zones(65, &[ZoneKind::Monster, ZoneKind::Spell], false, false)?;
        }
        Ok(())
    }
}

/// `suggest(text, cursor, s, seat, catalog, history, secret, most)`: what could come next, best first.
pub fn suggest(
    text: &str,
    cursor: i32,
    s: &Rc<DuelState>,
    eyes: Eyes<'_>,
    history: &[String],
    most: usize,
) -> Result<Vec<Suggestion>, Thrown> {
    let text = units(text);
    let at = within(cursor, text.len());
    let (w, from) = word(&text, at);
    // The move being typed: after the last ";".
    let line = unit_slice(&text, 0, from);
    let step = line.rsplit_once(';').map_or(line.as_str(), |(_, step)| step);
    let before = spaced(&kotlin::lowercase(kotlin::trim(step)));
    let mut offer = Offer { s, eyes, prefix: kotlin::lowercase(&w), from, scored: Vec::new() };

    // History: the whole line so far is the start of a line typed before.
    let typed = kotlin::lowercase(kotlin::trim(&unit_slice(&text, 0, at)));
    if !typed.is_empty() {
        for h in distinct(history.iter().rev()) {
            if kotlin::lowercase(h).starts_with(&typed) && kotlin::length(h) > kotlin::length(&typed) {
                offer.at(h.clone(), h.clone(), Kind::History, 0, 95);
            }
        }
    }

    let head = before.first().map_or("", String::as_str);
    let verb = verb_word(head);
    let attacking =
        matches!(head, "attack" | "at") || (head == "a" && s.phase == DuelPhase::Battle && before.len() == 2);
    let placing = before.last().is_some_and(|w| matches!(w.as_str(), "to" | "in" | "into" | "on"));
    match verb {
        _ if before.is_empty() => offer.first()?,
        _ if attacking && before.len() >= 2 => offer.attacked()?,
        _ if attacking => offer.cards(80, |u| can_attack(s, eyes.seat, u))?,
        _ if (verb.is_some() && before.len() >= 2) || placing => {
            offer.placed(verb, before.get(1).map(String::as_str))?;
        }
        Some(verb) => offer.taking(head, verb)?,
        None if matches!(head, "open" | "look") => {
            for p in OPENS {
                if offer.starts(p) {
                    offer.add(p, p, Kind::Zone, 70);
                }
            }
        }
        None if matches!(head, "read" | "?") => offer.cards(70, |_| true)?,
        None => offer.cards(40, |_| true)?,
    }
    let mut scored = offer.scored;
    scored.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    scored.truncate(most);
    Ok(scored.into_iter().map(|(s, _)| s).collect())
}

/// `reach(s, seat, catalog, secret)`: every card the seat could name or point at. Never in an order the seat could not
/// see: their hand as it is shown, and the seat's Deck and Extra Deck by name, never top first.
pub fn reach(s: &DuelState, eyes: Eyes<'_>) -> Result<Vec<i32>, Thrown> {
    let Eyes { seat, catalog, secret } = eyes;
    let own = s.seat(seat)?;
    let mut out: Vec<i32> = own.hand.to_vec();
    out.extend(s.on_field());
    out.extend(own.gy.iter().chain(own.banished.iter()));
    let other = 1 - seat;
    if let Ok(theirs) = s.seat(other) {
        out.extend(theirs.gy.iter().chain(theirs.banished.iter()));
        out.extend(notation::hand_order(s, other, seat, secret));
    }
    let name = |uid: i32| s.card(uid).map(|c| name_of(catalog, c)).unwrap_or_default();
    let mut by_name = |mut uids: Vec<i32>| {
        uids.sort_by(|a, b| kotlin::compare(&name(*a), &name(*b)));
        out.extend(uids);
    };
    by_name(own.extra.to_vec());
    by_name(own.deck.iter().copied().filter(|u| listed(s, *u, seat)).collect());
    Ok(distinct(out))
}
