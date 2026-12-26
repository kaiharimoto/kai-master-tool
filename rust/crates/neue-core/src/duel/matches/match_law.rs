//! `core/duel/match/MatchLaw.kt`: what two sessions playing each other may do to the table. What only an effect does
//! happens only while a seat resolves its own link: the other player's cards, life points, a Deck, chance.
//!
//! Parity lane: `match-law`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::rules::{self, Outcome};
use crate::duel::search::seat_door::CueKind;
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::kotlin;

/// `TALK`: the characters of one thing said.
pub const TALK: usize = 300;
/// `LOCK`: the characters of a lock.
pub const LOCK: usize = 200;
/// `NAME`: the characters of a token's or a counter's name.
pub const NAME: usize = 40;
/// `TALK_PER_CUE`.
pub const TALK_PER_CUE: usize = 4;
/// `ROLLS_PER_CUE`.
pub const ROLLS_PER_CUE: usize = 2;
/// `EFFECT_ONLY`.
pub const EFFECT_ONLY: &str = "Only an effect does that, made while you resolve your own chain link";

/// `resolving(s, seat, kind)`: whether the seat is resolving its own link.
#[must_use]
pub fn resolving(s: &DuelState, seat: i32, kind: Option<CueKind>) -> bool {
    kind == Some(CueKind::Resolve) && s.chain.last().is_some_and(|l| l.seat == seat)
}

/// `refusal(s, seat, kind, actions, fought)`: why these moves may not be made, each on the table the one before left; none
/// where they may. `destroyed`: the monsters a battle still destroys though its attacker has left the field, and the table's own memory
/// of the attack with it (B1069).
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn refusal(
    s: &Rc<DuelState>,
    seat: i32,
    kind: Option<CueKind>,
    actions: &[DuelAction],
    destroyed: &[i32],
) -> Result<Option<String>, Thrown> {
    let mut state = s.clone();
    for a in actions {
        let law = Law { s: &state, seat, resolving: resolving(&state, seat, kind), destroyed };
        if let Some(why) = law.refusal(a) {
            return Ok(Some(why));
        }
        match rules::apply(&state, a, Some(seat))? {
            Outcome::Ok(next) => state = next,
            Outcome::Refused(_) => return Ok(None),
        }
    }
    Ok(None)
}

struct Law<'a> {
    s: &'a DuelState,
    seat: i32,
    resolving: bool,
    destroyed: &'a [i32],
}

impl Law<'_> {
    /// Whether a card is the other player's: on the field by who controls it, elsewhere by whose it is.
    fn theirs(&self, uid: i32) -> bool {
        self.s.card(uid).is_some_and(|c| match self.s.place_of(uid) {
            Some(Place::Zone(_) | Place::Under(_)) => c.controller != self.seat,
            _ => c.owner != self.seat,
        })
    }

    fn in_deck(&self, uid: i32) -> bool {
        self.s.place_of(uid).is_some_and(|p| p.is_pile(PileKind::Deck))
    }

    /// The other player's monster, sent to the GY by the battle an attack of this turn began.
    fn battled(&self, uid: i32, to: &Place) -> bool {
        let monster =
            matches!(self.s.place_of(uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
        self.battle()
            && to.is_pile(PileKind::Gy)
            && monster
            && (self.destroyed.contains(&uid)
                || self.s.attacks.iter().any(|a| a.attacker == uid || a.target == Some(uid)))
    }

    fn battle(&self) -> bool {
        self.s.phase == DuelPhase::Battle && self.s.active == self.seat
    }

    /// What an effect alone does, said with what this is; none while the seat resolves its own link.
    fn effect(&self, does: bool, what: &str) -> Option<String> {
        (does && !self.resolving).then(|| format!("{EFFECT_ONLY}{what}"))
    }

    fn refusal(&self, a: &DuelAction) -> Option<String> {
        const THEIR_CARD: &str = " (the other player's card)";
        let (s, seat) = (self.s, self.seat);
        let long = |text: &str| (kotlin::length(text) > TALK).then(|| format!("Say it in at most {TALK} characters"));
        match a {
            DuelAction::Move(m) => self
                .effect(self.theirs(m.uid) && !self.battled(m.uid, &m.to), THEIR_CARD)
                .or_else(|| self.effect(self.in_deck(m.uid), " (a card from a Deck)")),
            DuelAction::Draw(_) => {
                self.effect(true, ": the table draws for each turn; a draw beyond it is an effect's")
            }
            DuelAction::Shuffle(_) => self.effect(true, " (a shuffle)"),
            DuelAction::Reveal(r) => self.effect(r.uids.iter().any(|u| self.in_deck(*u)), " (a look at a Deck)"),
            DuelAction::Lp(a) => {
                let paid = a.seat == seat && a.set.is_none() && a.delta <= 0;
                let damage = self.battle() && a.seat != seat && a.set.is_none() && a.delta < 0;
                self.effect(!paid && !damage, " (life points)")
            }
            DuelAction::Position(p) => self.effect(self.theirs(p.uid), THEIR_CARD),
            DuelAction::Counter(c) => {
                if kotlin::length(&c.kind) > NAME {
                    return Some(format!("A counter's name is at most {NAME} characters"));
                }
                self.effect(self.theirs(c.uid), THEIR_CARD)
            }
            DuelAction::Token(t) => {
                if kotlin::length(&t.name) > NAME {
                    return Some(format!("A token's name is at most {NAME} characters"));
                }
                self.effect(t.to.seat != seat, " (a token on the other player's field)")
            }
            DuelAction::Negate(_) => self.effect(true, ": a link is negated by an effect resolving"),
            DuelAction::ChainResolve => s
                .chain
                .last()
                .filter(|top| top.seat != seat)
                .map(|_| format!("Chain Link {} is the other player's: they resolve it", s.chain.len())),
            DuelAction::ChainClear => Some("The chain resolves link by link: it is never cleared".to_string()),
            DuelAction::ChainAdd(c) => {
                if c.uid.is_some_and(|u| self.theirs(u)) {
                    return Some("Only your own cards go on the chain".to_string());
                }
                long(&c.note)
            }
            DuelAction::Target(t) => {
                t.from.filter(|u| self.theirs(*u)).map(|_| "Only your own card targets".to_string())
            }
            DuelAction::Unlock(u) => {
                let theirs = s.locks.iter().find(|l| l.id == u.id).is_some_and(|l| l.seat != seat);
                self.effect(theirs, " (the other player's lock)")
            }
            DuelAction::Lock(l) => {
                (kotlin::length(&l.text) > LOCK).then(|| format!("A lock is at most {LOCK} characters"))
            }
            DuelAction::Dice(_) | DuelAction::Coin(_) | DuelAction::Pick(_) => self.effect(true, " (chance)"),
            DuelAction::Phase(_) | DuelAction::EndTurn => {
                (!s.chain.is_empty()).then(|| "Resolve the chain first".to_string())
            }
            DuelAction::Chat(c) => long(&c.text),
            DuelAction::Note(n) => long(&n.text),
            _ => None,
        }
    }
}

/// `chance(a)`: a roll, a toss or a card at random.
#[must_use]
pub fn chance(a: &DuelAction) -> bool {
    matches!(a, DuelAction::Dice(_) | DuelAction::Coin(_) | DuelAction::Pick(_))
}

/// `talk(a)`: words, which a cue holds a few of.
#[must_use]
pub fn talk(a: &DuelAction) -> bool {
    matches!(a, DuelAction::Chat(_) | DuelAction::Note(_) | DuelAction::Lock(_) | DuelAction::Ping(_))
}
