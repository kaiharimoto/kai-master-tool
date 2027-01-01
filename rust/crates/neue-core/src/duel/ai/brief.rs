//! `core/duel/ai/DuelBrief.kt`: the table in words, as a seat may see it ([`describe`]), what has happened since Ai's
//! last look ([`since`], [`turn_lines`]), and the four words of Ai's knowledge with the seat each reads through.
//!
//! **Nothing hidden is named**: every card is a [`ViewCard`] of the viewer's own [`DuelView`], and the same table with
//! its hidden cards dealt otherwise gives the same words.
//!
//! Parity lane: `duel-brief`.

use std::fmt::Write as _;

use crate::ai::web::one_line;
use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::house_rulings::HouseRulingBook;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::net::duel_host;
use crate::duel::net::duel_wire::Line;
use crate::duel::provenance::Provenance;
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::tally::Tally;
use crate::duel::text::notation;
use crate::duel::text::words::{place_name, possessive, seat_label, seat_name};
use crate::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use crate::duel::view::{DuelSight, DuelView, ViewCard};
use crate::kotlin;

/// `FULL`: everything.
pub const FULL: &str = "full";
/// `SELF`: its own seat's.
pub const SELF: &str = "self";
/// `OPPONENT`: the other seat's.
pub const OPPONENT: &str = "opponent";
/// `AUTO`: its own, peeking when it asks.
pub const AUTO: &str = "auto";

/// `DuelBrief.PERSPECTIVES`: whose eyes a brief may take, which `duel_state`'s schema offers.
pub(crate) const PERSPECTIVES: &[&str] = &[FULL, SELF, OPPONENT, AUTO];

/// `viewer(perspective, seat)`: the seat a perspective reads through, for Ai acting as `seat`; none is everything.
#[must_use]
pub fn viewer(perspective: &str, seat: i32) -> Option<i32> {
    match perspective {
        FULL => None,
        OPPONENT => Some(1_i32.wrapping_sub(seat)),
        _ => Some(seat),
    }
}

/// What [`describe`] is told besides the table, each as Kotlin's default.
#[derive(Default)]
pub struct Told<'a> {
    /// `seat`: whose side the coordinates are said from; the viewer's when none.
    pub seat: Option<i32>,
    /// `tally`: this turn's counts.
    pub tally: Option<&'a Tally>,
    /// `rulings`: what was agreed at this table.
    pub rulings: Option<&'a HouseRulingBook>,
    /// `history`: this turn's moves, as the viewer saw them.
    pub history: &'a [String],
}

struct Teller<'a> {
    s: &'a DuelState,
    viewer: Option<i32>,
    catalog: &'a dyn DuelCatalog,
    secret: i64,
    side: i32,
    /// The printed facts already told: a card's are at its first mention.
    told: Vec<(Option<i32>, String)>,
}

impl Teller<'_> {
    /// The uid behind a card of the view, by its veil when hidden.
    fn uid_of(&self, c: &ViewCard, among: &[i32]) -> Option<i32> {
        if c.reference > 0 {
            return Some(c.reference);
        }
        let epoch = |u: i32| self.s.epoch.0.iter().find(|(k, _)| *k == u).map_or(0, |(_, e)| *e);
        among.iter().copied().find(|u| DuelView::veil(self.secret, *u, epoch(*u)) == c.reference)
    }

    fn coord(&self, c: &ViewCard, among: &[i32]) -> Option<String> {
        notation::coord_of(self.s, self.uid_of(c, among)?, self.side, self.secret)
    }

    /// Whether the other player knows this card of the viewer's own Deck.
    fn known_to_other(&self, c: &ViewCard) -> bool {
        let Some(viewer) = self.viewer else { return false };
        let other = 1_i32.wrapping_sub(viewer);
        let seen = self.s.seen.0.iter().find(|(u, _)| *u == c.reference).is_some_and(|(_, who)| who.0.contains(&other));
        c.reference > 0
            && c.owner == viewer
            && seen
            && matches!(self.s.place_of(c.reference), Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra))
    }

    fn name(&mut self, c: &ViewCard, at: Option<&str>) -> String {
        let head = at.map(|a| format!("{a} ")).unwrap_or_default();
        let Some(code) = c.code else {
            return format!("{head}a face-down card [?{}]", c.reference.wrapping_neg());
        };
        let base = if c.token {
            c.name.clone().unwrap_or_else(|| "Token".to_string())
        } else {
            self.catalog.info(code).map_or_else(|| format!("#{code}"), |i| i.name)
        };
        let known = if self.known_to_other(c) { " (they know it)" } else { "" };
        let pos = match c.pos {
            CardPosition::FaceUpAtk => "",
            CardPosition::FaceUpDef => ", Defense",
            CardPosition::FaceDownDef | CardPosition::FaceDownAtk => ", set",
        };
        let mut extra: Vec<String> = Vec::new();
        if let Some(f) = facts(c, self.catalog) {
            let key = (c.code, f);
            if !self.told.contains(&key) {
                extra.push(key.1.clone());
                self.told.push(key);
            }
        }
        if !c.counters.0.is_empty() {
            let counters: Vec<String> = c
                .counters
                .0
                .iter()
                .map(|(k, n)| format!("{n} {}", if kotlin::is_blank(k) { "counter" } else { k }))
                .collect();
            extra.push(counters.join(", "));
        }
        if !c.under.is_empty() {
            let under: Vec<String> = c.under.iter().map(|u| self.name(u, None)).collect();
            extra.push(format!("materials: {}", under.join(", ")));
        }
        let extra = if extra.is_empty() { String::new() } else { format!(" ({})", extra.join("; ")) };
        format!("{head}#{} {base}{known}{pos}{extra}", c.reference)
    }

    fn list(&mut self, cards: &[ViewCard], among: &[i32]) -> String {
        if cards.is_empty() {
            return "none".to_string();
        }
        let said: Vec<String> = cards
            .iter()
            .map(|c| {
                let at = self.coord(c, among);
                self.name(c, at.as_deref())
            })
            .collect();
        said.join(", ")
    }

    fn zones(&mut self, cards: &[Option<ViewCard>], owner: i32, kind: ZoneKind) -> String {
        let letter = if kind == ZoneKind::Monster { 'M' } else { 'S' };
        let said: Vec<String> = (0_i32..)
            .zip(cards)
            .map(|(i, c)| {
                let at = notation::slot_coord(&Place::zone(owner, kind, i), self.side)
                    .unwrap_or_else(|| format!("{letter}{}", i + 1));
                c.as_ref().map_or_else(|| format!("{at} \u{2014}"), |c| self.name(c, Some(&at)))
            })
            .collect();
        said.join(" \u{b7} ")
    }

    /// A line of the brief for each thing the table waits on.
    fn waits(&self, v: &DuelView, out: &mut Vec<String>) {
        let s = self.s;
        out.extend(priority(s));
        if let Some(o) = s.opening.as_ref().filter(|o| !o.decided()) {
            let mut thrown = Vec::new();
            for seat in [0, 1] {
                if o.thrown(seat) {
                    let dice: Vec<String> = o.of(seat).iter().map(ToString::to_string).collect();
                    thrown.push(format!("{} rolled {} ({})", seat_label(s, seat), dice.join(" and "), o.sum(seat)));
                }
            }
            let thrown = thrown.join("; ");
            let what = if let Some(winner) = o.winner {
                format!("{thrown} \u{2014} {} won and chooses: `go first` or `go second`", seat_label(s, winner))
            } else if o.tied {
                format!("{thrown} \u{2014} a tie: both throw again (`roll`)")
            } else {
                let lead = if thrown.is_empty() { String::new() } else { format!("{thrown}; ") };
                format!("{lead}each seat throws its two dice (`roll`), the higher sum chooses")
            };
            out.push(format!("Opening roll, before turn 1: {what}"));
        }
        if let Some(p) = &s.proposal {
            let to = if p.end {
                "end the turn".to_string()
            } else {
                format!("go to the {} Phase", p.phase.map_or("null", crate::board::board_card::DuelPhase::label))
            };
            out.push(format!(
                "Asked: {} asks to {to} \u{2014} the turn player answers (accept / decline)",
                seat_label(s, p.seat)
            ));
        }
        if !s.chain.is_empty() {
            let mut links = Vec::new();
            for (i, l) in v.chain.iter().enumerate() {
                let known = l.uid.filter(|r| *r > 0);
                let card = match l.uid {
                    Some(r) if r > 0 => {
                        s.card(r).and_then(|c| self.catalog.info(c.code).map(|i| i.name).or_else(|| c.name.clone()))
                    }
                    Some(_) => Some("a face-down card".to_string()),
                    None => None,
                };
                let at = known
                    .and_then(|r| s.place_of(r))
                    .map(|p| format!(" (now in {})", place_name(&p, s)))
                    .unwrap_or_default();
                let card = card.unwrap_or_else(|| {
                    if kotlin::is_blank(&l.note) { "an effect".to_string() } else { l.note.to_string() }
                });
                let negated = if l.negated { ", negated" } else { "" };
                links.push(format!("{}) {card}{at} by {}{negated}", i + 1, seat_label(s, l.seat)));
            }
            out.push(format!("Chain: {}", links.join("; ")));
        }
    }

    fn extra_zones(&mut self, v: &DuelView) -> String {
        let said: Vec<String> = v
            .emz
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let at = match (self.s.solo, i) {
                    (true, 0) => "left",
                    (true, _) => "right",
                    (false, 0) => "seat 0's left / seat 1's right",
                    (false, _) => "seat 0's right / seat 1's left",
                };
                let card = c.as_ref().map_or_else(
                    || "\u{2014}".to_string(),
                    |c| format!("{} ({})", self.name(c, None), possessive(&seat_name(self.s, c.controller))),
                );
                format!("e{}, {at}: {card}", i + 1)
            })
            .collect();
        said.join(" \u{b7} ")
    }

    fn seat(&mut self, v: &DuelView, seat: i32, out: &mut Vec<String>) -> Result<(), Thrown> {
        let s = self.s;
        let i = usize::try_from(seat).expect("0 or 1");
        let st = v.seats.get(i).ok_or(Thrown::INDEX)?;
        let real = s.seat(seat)?;
        let thinking = if s.thinking.0.contains(&seat) { " \u{b7} thinking" } else { "" };
        out.push(format!("{} \u{b7} {} LP{thinking}", seat_label(s, seat), st.lp));
        // A hidden hand in the veil's order, the order its coordinates are said in.
        let order = notation::hand_order(s, seat, self.side, self.secret);
        let mut hand = st.hand.clone();
        hand.sort_by_key(|c| {
            self.uid_of(c, &real.hand).map_or(i32::MAX, |u| {
                order.iter().position(|o| *o == u).map_or(-1, |k| i32::try_from(k).expect("a hand"))
            })
        });
        out.push(format!("  Hand ({}): {}", st.hand.len(), self.list(&hand, &real.hand)));
        out.push(format!("  Monster Zones: {}", self.zones(&st.monsters, seat, ZoneKind::Monster)));
        out.push(format!("  Spell & Trap Zones: {}", self.zones(&st.spells, seat, ZoneKind::Spell)));
        let field = st.field.as_ref().map_or_else(
            || "\u{2014}".to_string(),
            |c| {
                let at = notation::slot_coord(&Place::zone(seat, ZoneKind::Field, 0), self.side);
                self.name(c, at.as_deref())
            },
        );
        out.push(format!("  Field Zone: {field}"));
        out.push(format!("  GY ({}, top first): {}", st.gy.len(), self.list(&st.gy, &real.gy)));
        out.push(format!("  Banished ({}): {}", st.banished.len(), self.list(&st.banished, &real.banished)));
        let known: Vec<ViewCard> = st.extra.iter().filter(|c| c.code.is_some()).cloned().collect();
        let extra = if known.is_empty() {
            "unseen".to_string()
        } else {
            let unseen = st.extra.len() - known.len();
            let rest = if unseen > 0 { format!(", and {unseen} unseen") } else { String::new() };
            self.list(&known, &real.extra) + &rest
        };
        out.push(format!("  Extra Deck ({}): {extra}", st.extra.len()));
        let mut deck = format!("  Deck: {} cards", st.deck);
        if !st.deck_known.0.is_empty() {
            let known: Vec<String> = st
                .deck_known
                .0
                .iter()
                .map(|(k, c)| format!("{} from the top {}", k.wrapping_add(1), self.name(c, None)))
                .collect();
            let _ = write!(deck, " (known: {})", known.join(", "));
        }
        out.push(deck);
        Ok(())
    }
}

/// `describe(s, viewer, catalog, secret, …)`: the whole table in words, as `viewer` may see it; none is full knowledge.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn describe(
    s: &DuelState,
    viewer: Option<i32>,
    catalog: &dyn DuelCatalog,
    secret: i64,
    with: &Told<'_>,
) -> Result<String, Thrown> {
    let v = DuelView::of(s, viewer, secret)?;
    let seat = with.seat;
    let side = seat.or(viewer).unwrap_or(0);
    let mut t = Teller { s, viewer, catalog, secret, side, told: Vec::new() };
    let mut out: Vec<String> = Vec::new();
    let solo = if s.solo { " \u{b7} one player's table" } else { "" };
    out.push(format!(
        "Turn {} \u{b7} {} to play \u{b7} {} Phase{solo}",
        s.turn,
        seat_label(s, s.active),
        s.phase.label()
    ));
    out.push(format!(
        "You read the table as: {}",
        viewer.map_or_else(
            || "everything (full knowledge)".to_string(),
            |w| format!("{} \u{2014} only what that player could see", seat_label(s, w)),
        )
    ));
    if let Some(seat) = seat {
        out.push(format!("You act as: {}", seat_label(s, seat)));
    }
    t.waits(&v, &mut out);
    out.push(format!(
        "Extra Monster Zones (\"emz left\" / \"emz right\" are your own left and right): {}",
        t.extra_zones(&v)
    ));
    out.push(format!(
        concat!(
            "Coordinates are {} (h1 the hand's first card, m1\u{2013}m5, s1\u{2013}s5, fz, gy1 the GY's top, ",
            "ban1, ex1; theirs with o: oh2, om3, ogy1; e1/e2 the Extra Monster Zones): any op takes one in place of a name. A card's printed facts are at its first mention."
        ),
        possessive(&seat_name(s, side))
    ));
    out.push(String::new());
    for seat in if s.solo { 0..1 } else { 0..2 } {
        t.seat(&v, seat, &mut out)?;
    }
    if !s.arrows.is_empty() {
        let said: Vec<String> = v
            .arrows
            .iter()
            .map(|a| {
                let to: Vec<String> = a.to.iter().map(|r| format!("#{r}")).collect();
                format!("{} \u{2192} {}", seat_name(s, a.seat), to.join(", "))
            })
            .collect();
        out.push(format!("Arrows: {}", said.join("; ")));
    }
    if !v.attacks.is_empty() {
        let said: Vec<String> = v
            .attacks
            .iter()
            .map(|a| {
                let at = a.target.map_or_else(|| "directly".to_string(), |r| format!("#{r}"));
                format!("#{} \u{2192} {at}", a.attacker)
            })
            .collect();
        out.push(format!("Attacks this turn: {}", said.join("; ")));
    }
    let mut part = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out.push(String::new());
            out.push(title.to_string());
            out.extend(lines.into_iter().map(|l| format!("  {l}")));
        }
    };
    part("This turn so far:", with.tally.map(|t| t.words(s)).unwrap_or_default());
    part("This turn's moves, as you saw them:", with.history.to_vec());
    let agreed = with.rulings.map_or_else(Vec::new, |book| {
        let seen: Vec<i32> = s.cards.values().filter(|c| DuelSight::sees(s, c.uid, viewer)).map(|c| c.code).collect();
        book.about(&seen)
            .into_iter()
            .map(|r| format!("{}{}", r.card.as_ref().map(|c| format!("{c}: ")).unwrap_or_default(), r.text))
            .collect()
    });
    part("House rulings (agreed at this table):", agreed);
    // A name or a word typed at the table goes on to no line of its own.
    let out: Vec<String> = out.iter().map(|line| one_line::joined(line)).collect();
    Ok(kotlin::trim_end(&(out.join("\n") + "\n")).to_string())
}

/// `priority(s)`: who may act now, in a sentence.
#[must_use]
pub fn priority(s: &DuelState) -> Option<String> {
    if s.before_turn_one() || s.conceded.is_some() || s.solo {
        return None;
    }
    if let Some(w) = &s.window {
        return Some(format!(
            "Priority: {} \u{2014} a response window is open on {} move (respond, or pass)",
            seat_label(s, w.responder),
            possessive(&seat_name(s, w.opener))
        ));
    }
    if let Some(top) = s.chain.last() {
        return Some(format!(
            "Priority: {} may chain to link {} or pass; when both pass, it resolves newest first (`resolve`)",
            seat_label(s, 1_i32.wrapping_sub(top.seat)),
            s.chain.len()
        ));
    }
    Some(format!("Priority: {}, the turn player", seat_label(s, s.active)))
}

fn spell(info: &DuelCardInfo, word: &str) -> String {
    info.sub.as_ref().map_or_else(|| word.to_string(), |sub| format!("{sub} {word}"))
}

/// `facts(c, catalog)`: a card's printed facts in a line, its ATK and DEF now where they changed; none for a card not
/// seen or not known.
#[must_use]
pub fn facts(c: &ViewCard, catalog: &dyn DuelCatalog) -> Option<String> {
    let code = c.code?;
    let or_unknown = |n: Option<i32>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
    if c.token {
        let stats = c.atk.is_some() || c.def.is_some();
        return Some(if stats {
            format!("Token \u{b7} ATK {} / DEF {}", or_unknown(c.atk), or_unknown(c.def))
        } else {
            "Token".to_string()
        });
    }
    let info = catalog.info(code)?;
    match info.kind {
        CardKind::Spell | CardKind::FieldSpell => return Some(spell(&info, "Spell")),
        CardKind::Trap => return Some(spell(&info, "Trap")),
        _ => {}
    }
    let stat = |word: &str, now: Option<i32>, printed: Option<i32>| {
        let n = now.or(printed)?;
        let was = printed.filter(|p| *p != n).map(|p| format!(" (printed {p})")).unwrap_or_default();
        Some(format!("{word} {n}{was}"))
    };
    let mut numbers: Vec<String> = stat("ATK", c.atk, info.atk).into_iter().collect();
    if info.link_rating.is_none() && !info.link {
        numbers.extend(stat("DEF", c.def, info.def));
    }
    let mut parts: Vec<String> = Vec::new();
    match (info.link_rating, info.level) {
        (Some(n), _) => parts.push(format!("Link-{n}")),
        (None, Some(n)) => parts.push(format!("{} {n}", if info.xyz { "Rank" } else { "Level" })),
        _ => {}
    }
    parts.extend(info.scale.map(|n| format!("Scale {n}")));
    parts.extend(info.attribute);
    parts.extend(info.race);
    if let Some(line) = info.type_line {
        let line = line.strip_suffix(" Monster").unwrap_or(&line).replace("XYZ", "Xyz");
        if !kotlin::is_blank(&line) {
            parts.push(line);
        }
    }
    if !numbers.is_empty() {
        parts.push(numbers.join(" / "));
    }
    (!parts.is_empty()).then(|| parts.join(" \u{b7} ")).filter(|said| !said.is_empty())
}

/// `since(game, from, aiSeat, viewer, catalog)`: what has happened since entry `from`, as `viewer` saw it, without Ai's
/// own moves.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn since(
    game: &DuelGame,
    from: usize,
    ai_seat: i32,
    viewer: Option<i32>,
    catalog: &dyn DuelCatalog,
) -> Result<Vec<Line>, Thrown> {
    if from >= game.cursor {
        return Ok(Vec::new());
    }
    let lines = duel_host::lines(game, from, viewer, catalog)?;
    let made = &game.entries[from..game.cursor];
    Ok(lines.into_iter().zip(made).filter(|(_, e)| !ais_own(e, ai_seat)).map(|(l, _)| l).collect())
}

/// `aisOwn(e, aiSeat)`: whether an entry is Ai's own move, by who made it and not by whose seat it is.
#[must_use]
pub fn ais_own(e: &DuelEntry, ai_seat: i32) -> bool {
    let Some(by) = &e.by else { return e.seat == Some(ai_seat) };
    (by.by_ai() && by.ai_seat.is_none_or(|s| s == ai_seat)) || (by.by == Provenance::TABLE && e.seat == Some(ai_seat))
}

/// `turnLines(game, viewer, catalog, cap)`: this turn's moves as `viewer` saw them, the newest `cap`.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn turn_lines(
    game: &DuelGame,
    viewer: Option<i32>,
    catalog: &dyn DuelCatalog,
    cap: usize,
) -> Result<Vec<String>, Thrown> {
    let ended = game.played().iter().rposition(|e| matches!(e.action, DuelAction::EndTurn));
    let from = ended.map_or(game.floor, |k| k + 1).max(game.floor);
    let lines = duel_host::lines(game, from, viewer, catalog)?;
    let first = lines.len().saturating_sub(cap);
    Ok(lines[first..].iter().map(|l| format!("{}. {}", l.i, one_line::joined(&l.text))).collect())
}

/// `turnLines`' own cap.
pub const TURN_LINES: usize = 40;
