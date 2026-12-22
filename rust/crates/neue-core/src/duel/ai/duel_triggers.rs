//! `core/duel/ai/DuelTriggers.kt`: what Ai asked to be told of. It says once what its cards could answer (a [`Watch`]), and
//! the app checks every move of the other player's against that by itself; only a hit wakes Ai.
//!
//! Parity lane: `duel-triggers`.

use std::rc::Rc;

use crate::ai;
use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::text::words;
use crate::duel::verbs::{CardKind, DuelCatalog, kind_of, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;
use crate::kotlinx_class;

/// `Watch.BY_OPPONENT`.
pub const BY_OPPONENT: &str = "opponent";
/// `Watch.BY_SELF`.
pub const BY_SELF: &str = "self";
/// `Watch.BY_ANY`.
pub const BY_ANY: &str = "any";
/// `Watch.UNTIL_DUEL`.
pub const UNTIL_DUEL: &str = "duel";
/// `Watch.UNTIL_TURN`.
pub const UNTIL_TURN: &str = "turn";

kotlinx_class! {
    /// `Watch`: one thing watched for.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Watch {
        /// `id`.
        "id" => pub id: i32 = 0,
        /// `on`: the kinds of happening, any of them.
        "on" => pub on: Vec<String> = Vec::new(),
        /// `by`: whose.
        "by" => pub by: String = BY_OPPONENT.to_string(),
        /// `card`: a word of the card's name, where it is seen.
        "card" => pub card: String = String::new(),
        /// `phase`: only in this phase.
        "phase" => pub phase: String = String::new(),
        /// `atLeast`: only from this many Summons of theirs this turn.
        "atLeast" => pub at_least: i32 = 0,
        /// `note`: why it was asked for.
        "note" => pub note: String = String::new(),
        /// `once`: gone after its first hit.
        "once" => pub once: bool = false,
        /// `until`.
        "until" => pub until: String = UNTIL_DUEL.to_string(),
        /// `turn`: the turn it was made in.
        "turn" => pub turn: i32 = 0,
        /// `own`: made on Ai's own turn, for the turn that follows.
        "own" => pub own: bool = false,
    }
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            id: 0,
            on: Vec::new(),
            by: BY_OPPONENT.to_string(),
            card: String::new(),
            phase: String::new(),
            at_least: 0,
            note: String::new(),
            once: false,
            until: UNTIL_DUEL.to_string(),
            turn: 0,
            own: false,
        }
    }
}

/// `Trigger`: what may happen at the table that a watch can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Trigger {
    Summon,
    NormalSummon,
    SpecialSummon,
    Set,
    Activate,
    PhaseEnter,
    PhaseLeave,
    Attack,
    Draw,
    Search,
    Send,
    Banish,
}

impl Trigger {
    /// `entries`.
    pub const ENTRIES: [Self; 12] = [
        Self::Summon,
        Self::NormalSummon,
        Self::SpecialSummon,
        Self::Set,
        Self::Activate,
        Self::PhaseEnter,
        Self::PhaseLeave,
        Self::Attack,
        Self::Draw,
        Self::Search,
        Self::Send,
        Self::Banish,
    ];

    fn both(self) -> (&'static str, &'static str) {
        match self {
            Self::Summon => ("summon", "Summons"),
            Self::NormalSummon => ("normal_summon", "Normal Summons"),
            Self::SpecialSummon => ("special_summon", "Special Summons"),
            Self::Set => ("set", "cards Set"),
            Self::Activate => ("activate", "activations"),
            Self::PhaseEnter => ("phase_enter", "entering a phase"),
            Self::PhaseLeave => ("phase_leave", "leaving a phase"),
            Self::Attack => ("attack", "attacks"),
            Self::Draw => ("draw", "draws"),
            Self::Search => ("search", "cards added from the Deck"),
            Self::Send => ("send", "cards sent to the GY"),
            Self::Banish => ("banish", "cards banished"),
        }
    }

    /// `key`: as a watch keeps it.
    #[must_use]
    pub fn key(self) -> &'static str {
        self.both().0
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        self.both().1
    }

    /// `of(key)`: a kind as Ai may write it.
    #[must_use]
    pub fn of(key: &str) -> Option<Self> {
        let k = kotlin::lowercase(kotlin::trim(key)).replace([' ', '-'], "_");
        Self::ENTRIES.into_iter().find(|t| t.key() == k).or(match k.as_str() {
            "summons" | "summoned" => Some(Self::Summon),
            "normal" => Some(Self::NormalSummon),
            "special" => Some(Self::SpecialSummon),
            "activation" | "activations" | "chain" | "effect" => Some(Self::Activate),
            "enter" | "enter_phase" | "phase" => Some(Self::PhaseEnter),
            "leave" | "leave_phase" | "end_phase" | "phase_end" => Some(Self::PhaseLeave),
            "attacks" | "battle" => Some(Self::Attack),
            "add" | "add_to_hand" | "searches" => Some(Self::Search),
            "gy" | "send_gy" | "sent" | "mill" => Some(Self::Send),
            "banished" => Some(Self::Banish),
            "sets" => Some(Self::Set),
            "draws" => Some(Self::Draw),
            _ => None,
        })
    }
}

/// `Happening`: one thing that happened, as the watcher saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Happening {
    /// `kind`.
    pub kind: Trigger,
    /// `seat`: whose.
    pub seat: i32,
    /// `uid`.
    pub uid: Option<i32>,
    /// `name`: only where the watcher sees the card.
    pub name: Option<String>,
    /// `phase`.
    pub phase: DuelPhase,
    /// `words`: the log's line for it.
    pub words: String,
}

/// `Hit`: a watch and what set it off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// `watch`.
    pub watch: Watch,
    /// `happening`.
    pub happening: Happening,
}

/// `phaseOf(text)`: a phase as it may be written.
#[must_use]
pub fn phase_of(text: &str) -> Option<DuelPhase> {
    let t = kotlin::lowercase(kotlin::trim(text));
    let t = t.strip_suffix("phase").unwrap_or(&t).replace([' ', '_'], "");
    match t.as_str() {
        "draw" | "dp" => Some(DuelPhase::Draw),
        "standby" | "sp" => Some(DuelPhase::Standby),
        "main1" | "m1" | "mp1" | "main" => Some(DuelPhase::Main1),
        "battle" | "bp" => Some(DuelPhase::Battle),
        "main2" | "m2" | "mp2" => Some(DuelPhase::Main2),
        "end" | "ep" => Some(DuelPhase::End),
        _ => None,
    }
}

/// `make(…)`: a watch out of what was asked (`asked`, its words as they were written), or why it is none.
///
/// # Errors
///
/// The problem, in words.
pub fn make(asked: &Watch) -> Result<Watch, String> {
    let bad: Vec<&str> = asked.on.iter().map(String::as_str).filter(|k| Trigger::of(k).is_none()).collect();
    if asked.on.is_empty() {
        return Err(format!("Say what to watch for: {}.", known()));
    }
    if !bad.is_empty() {
        return Err(format!("Unknown: {}. Watch for: {}.", bad.join(", "), known()));
    }
    let one_of = |text: &str, among: &[&'static str]| {
        let t = kotlin::lowercase(kotlin::trim(text));
        if kotlin::is_blank(&t) { Some(among[0]) } else { among.iter().copied().find(|a| *a == t) }
    };
    let by = one_of(&asked.by, &[BY_OPPONENT, BY_SELF, BY_ANY]).ok_or("by is opponent, self or any.")?;
    if !kotlin::is_blank(&asked.phase) && phase_of(&asked.phase).is_none() {
        return Err(format!(
            "No phase called \u{201c}{}\u{201d}: draw, standby, main1, battle, main2 or end.",
            asked.phase
        ));
    }
    let until = one_of(&asked.until, &[UNTIL_DUEL, UNTIL_TURN]).ok_or("until is duel or turn.")?;
    Ok(Watch {
        on: ai::distinct(asked.on.iter().filter_map(|k| Trigger::of(k)).map(|t| t.key().to_string())),
        by: by.to_string(),
        card: kotlin::trim(&asked.card).to_string(),
        phase: kotlin::trim(&asked.phase).to_string(),
        at_least: asked.at_least.max(0),
        note: ai::take(kotlin::trim(&asked.note), 300),
        until: until.to_string(),
        ..asked.clone()
    })
}

/// `known()`: every kind, by its key.
#[must_use]
pub fn known() -> String {
    Trigger::ENTRIES.map(Trigger::key).join(", ")
}

/// `alive(watches, turn)`: the watches still standing in `turn`. One made on Ai's own turn for "this turn" stands
/// through the opponent's turn after it.
#[must_use]
pub fn alive(watches: &[Watch], turn: i32) -> Vec<Watch> {
    watches
        .iter()
        .filter(|w| w.until != UNTIL_TURN || w.turn == turn || (w.own && turn == w.turn.wrapping_add(1)))
        .cloned()
        .collect()
}

/// `happenings(before, entries, catalog, watcher, actor)`: what the entries made happen, each on the table the one before
/// left; `actor` whose moves they were, where one player moves for both seats.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn happenings(
    before: &Rc<DuelState>,
    entries: &[DuelEntry],
    catalog: &dyn DuelCatalog,
    watcher: i32,
    actor: Option<i32>,
) -> Result<Vec<Happening>, Thrown> {
    let mut out = Vec::new();
    let mut s = before.clone();
    for e in entries {
        let Outcome::Ok(after) = rules::apply(&s, &e.action, e.seat)? else { continue };
        for mut h in of(&s, &after, e, catalog, watcher)? {
            if let Some(actor) = actor.filter(|_| !matches!(h.kind, Trigger::PhaseEnter | Trigger::PhaseLeave)) {
                h.seat = actor;
            }
            out.push(h);
        }
        s = after;
    }
    Ok(out)
}

/// `summonsThisTurn(game, catalog)`: each seat's Summons this turn.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn summons_this_turn(game: &DuelGame, catalog: &dyn DuelCatalog) -> Result<[i32; 2], Thrown> {
    let played = game.played();
    let start = played.iter().rposition(|e| matches!(e.action, DuelAction::EndTurn)).map_or(0, |i| i + 1);
    let mut n = [0; 2];
    for h in happenings(&game.state_at(start)?, &played[start..], catalog, 0, None)? {
        if let Some(n) = usize::try_from(h.seat).ok().and_then(|i| n.get_mut(i)).filter(|_| h.kind == Trigger::Summon) {
            *n += 1;
        }
    }
    Ok(n)
}

fn monsters(z: &action::Zone) -> bool {
    matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz)
}

struct Seen<'a> {
    before: &'a DuelState,
    after: &'a DuelState,
    e: &'a DuelEntry,
    catalog: &'a dyn DuelCatalog,
    watcher: i32,
}

impl Seen<'_> {
    /// A card's name, where the watcher sees it: after the move, or before it for a card that has left the table.
    fn name(&self, uid: i32) -> Option<String> {
        let now = self.after.card(uid);
        let card = now.or_else(|| self.before.card(uid))?;
        let watcher = Some(self.watcher);
        let seen =
            DuelSight::sees(self.after, uid, watcher) || (now.is_none() && DuelSight::sees(self.before, uid, watcher));
        seen.then(|| name_of(self.catalog, card))
    }

    /// The happenings, all of one card or of none, in the phase the move was made in.
    fn all(
        &self,
        kinds: &[(Trigger, DuelPhase)],
        seat: i32,
        uid: Option<i32>,
        name: Option<&str>,
    ) -> Result<Vec<Happening>, Thrown> {
        if kinds.is_empty() {
            return Ok(Vec::new());
        }
        let book = ScriptBook::empty();
        let words = words::say(self.before, self.after, self.e, Some(self.watcher), self.catalog, &book)?;
        let one = |&(kind, phase): &(Trigger, DuelPhase)| Happening {
            kind,
            seat,
            uid,
            name: name.map(str::to_string),
            phase,
            words: words.clone(),
        };
        Ok(kinds.iter().map(one).collect())
    }

    fn moved(&self, a: &action::Move) -> Result<Vec<Happening>, Thrown> {
        let (Some(card), Some(from)) = (self.before.card(a.uid), self.before.place_of(a.uid)) else {
            return Ok(Vec::new());
        };
        let set = self.after.card(a.uid).is_some_and(|c| !c.face_up());
        let how = a.how.as_deref();
        let kinds: Vec<Trigger> = match &a.to {
            Place::Zone(z) if monsters(z) && !matches!(from, Place::Zone(_) | Place::Under(_)) => {
                if set {
                    vec![Trigger::Set]
                } else {
                    let normal = from.is_pile(PileKind::Hand)
                        && kind_of(card, self.catalog) == CardKind::Monster
                        && matches!(how, None | Some("normal" | "tribute"));
                    vec![Trigger::Summon, if normal { Trigger::NormalSummon } else { Trigger::SpecialSummon }]
                }
            }
            Place::Zone(z) if !monsters(z) && !matches!(from, Place::Zone(_)) && set => vec![Trigger::Set],
            Place::Pile(p) if p.kind == PileKind::Hand && from.is_pile(PileKind::Deck) => vec![Trigger::Search],
            Place::Pile(p) if p.kind == PileKind::Gy && !from.is_pile(PileKind::Gy) && how != Some("resolve") => {
                vec![Trigger::Send]
            }
            Place::Pile(p) if p.kind == PileKind::Banished && !from.is_pile(PileKind::Banished) => {
                vec![Trigger::Banish]
            }
            _ => Vec::new(),
        };
        let kinds: Vec<(Trigger, DuelPhase)> = kinds.into_iter().map(|k| (k, self.before.phase)).collect();
        self.all(&kinds, self.e.seat.unwrap_or(card.controller), Some(a.uid), self.name(a.uid).as_deref())
    }

    fn turned(&self, a: &action::Position) -> Result<Vec<Happening>, Thrown> {
        let (Some(was), Some(now)) = (self.before.card(a.uid), self.after.card(a.uid)) else {
            return Ok(Vec::new());
        };
        let zone = matches!(self.after.place_of(a.uid), Some(Place::Zone(z)) if monsters(&z));
        if !zone || was.face_up() || !now.face_up() {
            return Ok(Vec::new());
        }
        let kinds = [(Trigger::Summon, self.before.phase)];
        self.all(&kinds, self.e.seat.unwrap_or(now.controller), Some(a.uid), self.name(a.uid).as_deref())
    }

    fn ended(&self) -> Result<Vec<Happening>, Thrown> {
        let was = self.before.phase;
        let mut kinds = vec![(Trigger::PhaseLeave, was)];
        if was != DuelPhase::End {
            kinds.extend([(Trigger::PhaseEnter, DuelPhase::End), (Trigger::PhaseLeave, DuelPhase::End)]);
        }
        let mut out = self.all(&kinds, self.before.active, None, None)?;
        out.extend(self.all(&[(Trigger::PhaseEnter, self.after.phase)], self.after.active, None, None)?);
        Ok(out)
    }
}

/// `of(before, after, e, catalog, watcher)`: what one entry made happen, as `watcher` saw it.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn of(
    before: &DuelState,
    after: &DuelState,
    e: &DuelEntry,
    catalog: &dyn DuelCatalog,
    watcher: i32,
) -> Result<Vec<Happening>, Thrown> {
    let seen = Seen { before, after, e, catalog, watcher };
    let phase = before.phase;
    match &e.action {
        DuelAction::Move(a) => seen.moved(a),
        DuelAction::Position(a) => seen.turned(a),
        DuelAction::Token(a) => {
            let name = if kotlin::is_blank(&a.name) { "Token" } else { &a.name };
            let kinds = [(Trigger::Summon, phase), (Trigger::SpecialSummon, phase)];
            seen.all(&kinds, e.seat.unwrap_or(a.to.seat), None, Some(name))
        }
        DuelAction::Draw(a) => seen.all(&[(Trigger::Draw, phase)], a.seat, None, None),
        DuelAction::ChainAdd(a) => {
            let note = (!kotlin::is_blank(&a.note)).then(|| a.note.to_string());
            let name = a.uid.and_then(|u| seen.name(u)).or(note);
            seen.all(&[(Trigger::Activate, phase)], a.seat, a.uid, name.as_deref())
        }
        DuelAction::Attack(a) => {
            seen.all(&[(Trigger::Attack, phase)], a.seat, Some(a.attacker), seen.name(a.attacker).as_deref())
        }
        DuelAction::Phase(a) if a.phase != phase => {
            seen.all(&[(Trigger::PhaseLeave, phase), (Trigger::PhaseEnter, a.phase)], before.active, None, None)
        }
        DuelAction::EndTurn => seen.ended(),
        _ => Ok(Vec::new()),
    }
}

/// `hits(watches, happenings, watcher, summons)`: each watch set off, by the first thing that did.
#[must_use]
pub fn hits(watches: &[Watch], happenings: &[Happening], seat: i32, summons: &dyn Fn(i32) -> i32) -> Vec<Hit> {
    watches
        .iter()
        .filter_map(|w| {
            let h = happenings.iter().find(|h| fires(w, h, seat, summons))?;
            Some(Hit { watch: w.clone(), happening: h.clone() })
        })
        .collect()
}

/// `fires(w, h, watcher, summons)`: whether this happening is what the watch waits for.
#[must_use]
pub fn fires(w: &Watch, h: &Happening, watcher: i32, summons: &dyn Fn(i32) -> i32) -> bool {
    let theirs = match w.by.as_str() {
        BY_OPPONENT => h.seat != watcher,
        BY_SELF => h.seat == watcher,
        _ => true,
    };
    let named = kotlin::is_blank(&w.card) || h.name.as_ref().is_some_and(|n| kotlin::contains_ignore_case(n, &w.card));
    let summon = matches!(h.kind, Trigger::Summon | Trigger::NormalSummon | Trigger::SpecialSummon);
    w.on.iter().any(|k| k == h.kind.key())
        && theirs
        && named
        && (kotlin::is_blank(&w.phase) || phase_of(&w.phase) == Some(h.phase))
        && !(w.at_least > 0 && summon && summons(h.seat) < w.at_least)
}

/// `describe(w)`: a watch in a line.
#[must_use]
pub fn describe(w: &Watch) -> String {
    let mut out = format!("#{} {} by {}", w.id, w.on.join(", "), w.by);
    if !kotlin::is_blank(&w.card) {
        out.push_str(&format!(" \u{b7} card \u{201c}{}\u{201d}", w.card));
    }
    if let Some(p) = phase_of(&w.phase) {
        out.push_str(" \u{b7} ");
        out.push_str(p.label());
    }
    if w.at_least > 0 {
        out.push_str(&format!(" \u{b7} at least {} Summons this turn", w.at_least));
    }
    if w.once {
        out.push_str(" \u{b7} once");
    }
    if w.until == UNTIL_TURN {
        out.push_str(" \u{b7} this turn only");
    }
    if !kotlin::is_blank(&w.note) {
        out.push_str(" \u{2014} ");
        out.push_str(&w.note);
    }
    out
}

/// `kindsWords(watches)`: the kinds watched for, for the person's eyes: never which card or why.
#[must_use]
pub fn kinds_words(watches: &[Watch]) -> String {
    let on = ai::distinct(watches.iter().flat_map(|w| w.on.iter().cloned()));
    let said: Vec<&str> =
        on.iter().filter_map(|k| Trigger::ENTRIES.into_iter().find(|t| t.key() == k).map(Trigger::words)).collect();
    said.join(", ")
}
