//! `core/duel/ai/DuelMoves.kt`: every move a seat may make now, each the exact line `duel_act` takes and a plain sentence.
//! Every one was planned on this very table and refused if the seat could not reach it, so nothing offered is refused.
//!
//! Parity lane: `duel-moves`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::shortcuts::Shortcuts;
use crate::duel::state::{DuelState, ZoneKind};
use crate::duel::text::letters;
use crate::duel::text::notation;
use crate::duel::verbs::{self, CardKind, DuelCatalog, DuelVerb, kind_of, name_of};
use crate::duel::view::DuelSight;

use super::combo_recorder::phase_word;
use super::combos::{self, Playing};

/// `DuelMoves.Move`: a line that makes a move, and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// `line`.
    pub line: String,
    /// `what`.
    pub what: String,
}

/// `DuelMoves.Group`: moves under a heading: a card's, the chain's, the turn's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// `title`.
    pub title: String,
    /// `moves`.
    pub moves: Vec<Move>,
    /// `card`.
    pub card: Option<i32>,
}

const HAND: &[DuelVerb] = &[
    DuelVerb::Summon,
    DuelVerb::Special,
    DuelVerb::Set,
    DuelVerb::Activate,
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::Reveal,
];
const FIELD: &[DuelVerb] = &[
    DuelVerb::Activate,
    DuelVerb::Summon,
    DuelVerb::Set,
    DuelVerb::Position,
    DuelVerb::Flip,
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::Hand,
    DuelVerb::Target,
];
const PILE: &[DuelVerb] = &[
    DuelVerb::Activate,
    DuelVerb::Special,
    DuelVerb::Set,
    DuelVerb::Hand,
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::Target,
];
const EXTRA: &[DuelVerb] = &[DuelVerb::Special, DuelVerb::Grave, DuelVerb::Banish];
const THEIRS: &[DuelVerb] = &[DuelVerb::Target, DuelVerb::Grave, DuelVerb::Banish, DuelVerb::Hand, DuelVerb::Special];

/// All of them, for the test that no verb is passed by ([`super::super::verb_lists`]).
#[cfg(test)]
pub(in crate::duel) const LISTS: [&[DuelVerb]; 5] = [HAND, FIELD, PILE, EXTRA, THEIRS];

/// `CAP`: how many moves are shown at once.
pub const CAP: usize = 160;

/// A table's own law: whether it would let these moves be made.
pub type Law<'a> = dyn Fn(&[DuelAction]) -> Result<bool, Thrown> + 'a;

/// A card, the verbs its place offers, and whether it is the other seat's.
type Row = (i32, &'static [DuelVerb], bool);

/// What [`menu`] is asked besides the table, each as Kotlin's default.
#[derive(Clone, Copy, Default)]
pub struct Asked<'a> {
    /// `only`: one card's moves alone, every one of them.
    pub only: Option<i32>,
    /// `shortcuts`: the table's, for effects written for the engine.
    pub shortcuts: Option<&'a Shortcuts>,
    /// `allow`: a table's own law, which leaves out what it would refuse.
    pub allow: Option<&'a Law<'a>>,
}

struct Menu<'a> {
    s: &'a Rc<DuelState>,
    seat: i32,
    catalog: &'a dyn DuelCatalog,
    secret: i64,
    ask: Asked<'a>,
    /// What was offered already, whatever line makes it.
    seen: Vec<Vec<DuelAction>>,
}

fn monster_zone(place: Option<&Place>) -> bool {
    matches!(place, Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz))
}

impl Menu<'_> {
    fn plan(&self, line: &str) -> Result<Option<Vec<DuelAction>>, Thrown> {
        let playing = Playing { catalog: self.catalog, secret: self.secret, shortcuts: None, guess: None, over: false };
        let run = combos::plan(self.s, self.seat, &[line.to_string()], playing)?;
        if !run.ok() || run.steps.is_empty() || combos::reach(self.s, self.seat, &run)?.is_some() {
            return Ok(None);
        }
        let actions: Vec<DuelAction> = run.steps.into_iter().flat_map(|(_, a)| a).collect();
        let allowed = !actions.is_empty() && self.ask.allow.map_or(Ok(true), |allow| allow(&actions))?;
        Ok(allowed.then_some(actions))
    }

    fn offer(&mut self, out: &mut Vec<Move>, line: &str, what: &str) -> Result<(), Thrown> {
        let Some(actions) = self.plan(line)? else { return Ok(()) };
        if self.seen.contains(&actions) {
            return Ok(());
        }
        let to = destination(self.seat, &actions);
        self.seen.push(actions);
        out.push(Move { line: line.to_string(), what: format!("{what}{to}") });
        Ok(())
    }

    fn all(&mut self, lines: Vec<(String, String)>) -> Result<Vec<Move>, Thrown> {
        let mut out = Vec::new();
        for (line, what) in lines {
            self.offer(&mut out, &line, &what)?;
        }
        Ok(out)
    }

    fn coord(&self, uid: i32) -> Option<String> {
        notation::coord_of(self.s, uid, self.seat, self.secret)
    }

    fn chain(&mut self) -> Result<Vec<Move>, Thrown> {
        let mut out = Vec::new();
        let top = self.s.chain.len();
        self.offer(&mut out, "resolve", &format!("Resolve Chain Link {top}"))?;
        if top > 1 {
            self.offer(&mut out, "resolve all", "Resolve the whole chain")?;
        }
        for (i, l) in self.s.clone().chain.iter().enumerate() {
            if !l.negated {
                self.offer(&mut out, &format!("negate {}", i + 1), &format!("Negate Chain Link {}", i + 1))?;
            }
        }
        if let Some(sc) = self.ask.shortcuts.filter(|sc| !sc.networked) {
            let written = |link: usize| sc.written(self.s, i32::try_from(link).expect("a chain"));
            let any = (1..=top).any(written);
            if written(top) {
                out.push(Move {
                    line: "resolve by shortcut".to_string(),
                    what: format!("Resolve Chain Link {top} as written"),
                });
            }
            if any && top > 1 {
                out.push(Move {
                    line: "resolve all by shortcut".to_string(),
                    what: "Resolve the whole chain, the written links as written".to_string(),
                });
            }
        }
        Ok(out)
    }

    /// The turn's own moves: its phases and its end, the opening's roll and choice, an ask answered.
    fn turn(&self) -> Vec<(String, String)> {
        let s = self.s;
        let mut out: Vec<(String, String)> = Vec::new();
        let mut add = |line: &str, what: &str| out.push((line.to_string(), what.to_string()));
        if let Some(o) = s.opening.as_ref().filter(|o| !o.decided()) {
            if o.winner.is_none() && !o.thrown(self.seat) {
                add("roll", "Throw your two dice for who goes first");
            }
            if o.winner == Some(self.seat) {
                add("go first", "Go first");
                add("go second", "Go second");
            }
            return out;
        }
        let own = s.solo || s.active == self.seat;
        if own && s.proposal.as_ref().is_some_and(|p| p.seat != self.seat) {
            add("accept", "Accept their ask");
            add("decline", "Decline it");
        }
        if own {
            for p in DuelPhase::ENTRIES.iter().skip_while(|p| **p != s.phase).skip(1) {
                add(phase_word(*p), &format!("{} Phase", p.label()));
            }
            add("end", "End the turn");
        } else {
            add("next", "Ask to move to the next phase");
        }
        out
    }

    /// Every attack the Battle Phase allows: at each of their monsters, or directly.
    fn attacks(&self) -> Result<Vec<(String, String)>, Thrown> {
        let s = self.s;
        if s.phase != DuelPhase::Battle {
            return Ok(Vec::new());
        }
        let field = s.on_field();
        let mut out = Vec::new();
        for a in field.iter().copied().filter(|u| verbs::can_attack(s, self.seat, *u)) {
            let Some(at) = self.coord(a) else { continue };
            let by = name_of(self.catalog, s.card_value(a)?);
            for t in field.iter().copied() {
                if s.card(t).is_some_and(|c| c.controller == self.seat) || !monster_zone(s.place_of(t).as_ref()) {
                    continue;
                }
                let Some(to) = self.coord(t) else { continue };
                let them = if DuelSight::sees(s, t, Some(self.seat)) {
                    name_of(self.catalog, s.card_value(t)?)
                } else {
                    "their face-down monster".to_string()
                };
                out.push((format!("a {at} {to}"), format!("{by} attacks {them}")));
            }
            out.push((format!("a {at} direct"), format!("{by} attacks directly")));
        }
        Ok(out)
    }

    /// The free zones a verb puts this card in: a set menu's fan, as coordinates.
    fn zones_for(&self, uid: i32, verb: DuelVerb) -> Result<Vec<String>, Thrown> {
        let Some(kind) = verbs::zone_kind(self.s, self.seat, uid, verb, self.catalog) else { return Ok(Vec::new()) };
        if kind == ZoneKind::Field {
            return Ok(Vec::new());
        }
        let mut zones = self.s.free_zones(self.seat, kind)?;
        if kind == ZoneKind::Monster && kind_of(self.s.card_value(uid)?, self.catalog) == CardKind::ExtraMonster {
            zones.extend(self.s.free_zones(self.seat, ZoneKind::Emz)?);
        }
        Ok(zones.into_iter().filter_map(|z| notation::slot_coord(&Place::Zone(z), self.seat)).collect())
    }

    fn turns(&mut self) -> Result<Vec<Group>, Thrown> {
        let mut groups = Vec::new();
        let mut put = |title: String, moves: Vec<Move>| {
            if !moves.is_empty() {
                groups.push(Group { title, moves, card: None });
            }
        };
        let lines = self.turn();
        let title = if self.s.before_turn_one() { "Before turn 1" } else { "The turn" };
        put(title.to_string(), self.all(lines)?);
        if !self.s.chain.is_empty() {
            put("The chain".to_string(), self.chain()?);
        }
        let lines = self.attacks()?;
        put("Attacks".to_string(), self.all(lines)?);
        let deck = self.s.seat(self.seat)?.deck.len();
        if deck > 0 {
            put(format!("Your Deck ({deck})"), self.all(vec![("draw".to_string(), "Draw a card".to_string())])?);
        }
        Ok(groups)
    }

    /// Every card a seat may move something of, the verbs its place offers, and whether it is the other seat's.
    fn cards(&self) -> Result<Vec<Row>, Thrown> {
        let s = self.s;
        let other = 1_i32.wrapping_sub(self.seat);
        let mine = s.seat(self.seat)?;
        let field = s.on_field();
        let of = |seat: i32| {
            field.iter().copied().filter(move |u| s.card(*u).is_some_and(|c| c.controller == seat)).collect::<Vec<_>>()
        };
        let mut out: Vec<Row> = Vec::new();
        let mut add = |uids: &[i32], verbs: &'static [DuelVerb], theirs: bool| {
            out.extend(uids.iter().map(|u| (*u, verbs, theirs)));
        };
        add(&notation::hand_order(s, self.seat, self.seat, self.secret), HAND, false);
        add(&of(self.seat), FIELD, false);
        add(&mine.gy, PILE, false);
        add(&mine.banished, PILE, false);
        add(&mine.extra, EXTRA, false);
        if !s.solo {
            let them = s.seat(other)?;
            add(&of(other), THEIRS, true);
            add(&them.gy, THEIRS, true);
            let banished: Vec<i32> =
                them.banished.iter().copied().filter(|u| DuelSight::sees(s, *u, Some(self.seat))).collect();
            add(&banished, THEIRS, true);
        }
        Ok(out)
    }

    fn card(&mut self, uid: i32, verbs: &[DuelVerb], theirs: bool) -> Result<Option<Group>, Thrown> {
        let s = self.s.clone();
        let whole = self.ask.only.is_some();
        let Some(card) = s.card(uid) else { return Ok(None) };
        let Some(at) = self.coord(uid) else { return Ok(None) };
        let offered = verbs::offered(&s, self.seat, uid, self.catalog, None);
        let offers = |v: &DuelVerb| {
            offered.contains(v) && !matches!(v, DuelVerb::Default | DuelVerb::Attack | DuelVerb::Shortcut)
        };
        let chosen: Vec<DuelVerb> = if theirs {
            verbs.to_vec()
        } else if whole {
            let first = offered.iter().filter(|v| offers(v));
            first.chain(verbs.iter().filter(|v| !offers(v))).copied().collect()
        } else {
            verbs.iter().filter(|v| offers(v)).copied().collect()
        };
        let mut out = Vec::new();
        if let Some(sc) = self.ask.shortcuts.filter(|_| !theirs) {
            for o in sc.options(&s, self.seat, uid).into_iter().filter(|o| o.legal) {
                let mark = if o.verified { "" } else { " (unverified)" };
                out.push(Move {
                    line: format!("{} {at} {}", word(DuelVerb::Shortcut).unwrap_or("null"), o.effect),
                    what: format!("Shortcut: {}{mark}", o.label),
                });
            }
        }
        for verb in chosen {
            let Some(word) = word(verb) else { continue };
            self.offer(&mut out, &format!("{word} {at}"), verb.label())?;
            if whole {
                for z in self.zones_for(uid, verb)? {
                    self.offer(&mut out, &format!("{word} {at} {z}"), &format!("{} to {z}", verb.label()))?;
                }
            }
        }
        if whole {
            for host in s.on_field() {
                let own = s.card(host).is_some_and(|c| c.controller == self.seat);
                if host == uid || !own || !monster_zone(s.place_of(host).as_ref()) {
                    continue;
                }
                if let Some(h) = self.coord(host) {
                    self.offer(&mut out, &format!("o {at} {h}"), &format!("Attach under {h}"))?;
                }
            }
            if let Some(Place::Zone(z)) = s.place_of(uid)
                && card.controller == self.seat
            {
                let kind = if z.kind == ZoneKind::Emz { ZoneKind::Monster } else { z.kind };
                for free in s.free_zones(self.seat, kind)? {
                    if let Some(z) = notation::slot_coord(&Place::Zone(free), self.seat) {
                        self.offer(&mut out, &format!("m {at} {z}"), &format!("Move to {z}"))?;
                    }
                }
            }
        }
        if !card.under.is_empty() && card.controller == self.seat {
            let what = format!("Detach a material ({} under it)", card.under.len());
            self.offer(&mut out, &format!("detach {at}"), &what)?;
        }
        if out.is_empty() {
            return Ok(None);
        }
        let who = if DuelSight::sees(&s, uid, Some(self.seat)) {
            name_of(self.catalog, card)
        } else {
            "a face-down card".to_string()
        };
        Ok(Some(Group { title: format!("{at} {who}"), moves: out, card: Some(uid) }))
    }
}

/// `menu(s, seat, catalog, secret, only, shortcuts, allow)`: every move the seat may make now, by where it is made.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn menu(
    s: &Rc<DuelState>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    secret: i64,
    ask: Asked<'_>,
) -> Result<Vec<Group>, Thrown> {
    let mut m = Menu { s, seat, catalog, secret, ask, seen: Vec::new() };
    let mut groups = if ask.only.is_none() { m.turns()? } else { Vec::new() };
    for (uid, verbs, theirs) in m.cards()? {
        if ask.only.is_none_or(|only| only == uid) {
            groups.extend(m.card(uid, verbs, theirs)?);
        }
    }
    Ok(groups)
}

/// `words(groups, cap)`: the menu in words, at most `cap` moves, and how many are left.
#[must_use]
pub fn words(groups: &[Group], cap: usize) -> String {
    let mut out = Vec::new();
    let mut shown = 0;
    let total: usize = groups.iter().map(|g| g.moves.len()).sum();
    for g in groups {
        if shown >= cap {
            break;
        }
        let room = &g.moves[..g.moves.len().min(cap - shown)];
        let said: Vec<String> = room.iter().map(|m| format!("`{}` {}", m.line, m.what)).collect();
        out.push(format!("{}: {}", g.title, said.join(" \u{b7} ")));
        shown += room.len();
    }
    if shown < total {
        out.push(format!(
            "\u{2026}and {} more not shown: duel_moves with card=<coordinate> lists one card's every move.",
            total - shown
        ));
    }
    crate::kotlin::trim_end(&out.join("\n")).to_string()
}

/// Where a plan puts its card, said after its words.
fn destination(seat: i32, actions: &[DuelAction]) -> String {
    let first = actions.iter().find_map(|a| if let DuelAction::Move(m) = a { Some(&m.to) } else { None });
    match first {
        Some(to @ Place::Zone(_)) => notation::slot_coord(to, seat).map(|c| format!(" to {c}")).unwrap_or_default(),
        _ => String::new(),
    }
}

/// `word(verb)`: the letter or word a verb is typed with, as the line reads it.
#[must_use]
pub fn word(verb: DuelVerb) -> Option<&'static str> {
    match verb {
        DuelVerb::Special => Some("ss"),
        DuelVerb::Place => Some("place"),
        DuelVerb::Default | DuelVerb::Attack | DuelVerb::Detach | DuelVerb::Attach | DuelVerb::Move => None,
        _ => letters::ROWS.iter().find(|r| r.verb == verb).map(|r| r.letter),
    }
}
