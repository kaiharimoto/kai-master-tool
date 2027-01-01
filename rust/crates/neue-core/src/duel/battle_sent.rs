//! What an attack comes to at a table that is only seen: a room's of the Lounge, where each player's app is sent the table and has no
//! log to read (`DuelBattle::pending` asks one). Each side's box does that side's part, its own life points and its own monsters, so
//! two boxes pressed at once never do a thing twice.

use super::battle::{BattleOutcome, DuelBattle};
use super::state::{Attack, DuelState};
use super::verbs::DuelCatalog;
use crate::board::board_card::DuelPhase;
use crate::duel::action::Place;
use crate::duel::state::ZoneKind;

/// The battle of the attack declared last, as it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleSent {
    /// What it comes to by the numbers on the cards.
    pub outcome: BattleOutcome,
    /// Each seat's life points as it was declared.
    lp: Vec<i32>,
}

fn on_field(s: &DuelState, uid: i32) -> bool {
    matches!(s.place_of(uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz))
}

fn shows(s: &DuelState, uid: i32) -> bool {
    on_field(s, uid) && s.card(uid).is_some_and(|c| c.face_up())
}

fn life(s: &DuelState) -> Vec<i32> {
    s.seats.iter().map(|seat| seat.lp).collect()
}

fn worked_out(s: &DuelState, attack: &Attack, lp: Vec<i32>, catalog: &dyn DuelCatalog) -> Option<BattleSent> {
    let outcome = DuelBattle::outcome(s, attack, catalog).filter(|o| !o.nothing())?;
    Some(BattleSent { outcome, lp })
}

impl BattleSent {
    /// The battle at the table `now`, from the table `before` and the battle that stood there. One is declared by an attack more; it is
    /// over with the Battle Phase, or once a chain is begun, as an effect may have changed what it comes to. While neither side has done
    /// its part it is worked out again from the cards as they lie.
    #[must_use]
    pub fn at(
        before: Option<&DuelState>,
        now: &DuelState,
        was: Option<&BattleSent>,
        catalog: &dyn DuelCatalog,
    ) -> Option<BattleSent> {
        let before = before.filter(|_| now.phase == DuelPhase::Battle && now.chain.is_empty())?;
        let last = now.attacks.last();
        if let Some(last) = last.filter(|_| now.attacks.len() > before.attacks.len() || before.turn != now.turn) {
            return worked_out(now, last, life(now), catalog);
        }
        let Some(was) = was else {
            // Its target lay face-down as it was declared, so nothing was worked out then: it is now that it is turned up. One that
            // was not on the field the moment before is brought back, and its battle is over.
            let turned = |uid| shows(now, uid) && on_field(before, uid) && !shows(before, uid);
            let last = last.filter(|last| last.target.is_some_and(turned))?;
            return worked_out(now, last, life(now), catalog);
        };
        let attacker = was.outcome.attack.attacker;
        // The record of an attack goes with its monster, whose other side may still have its part to do. Gone while the monster
        // stands there, it was taken back.
        let Some(last) = last.filter(|last| last.attacker == attacker) else {
            return (!on_field(now, attacker)).then(|| was.clone());
        };
        let whole = on_field(now, attacker) && last.target.is_none_or(|uid| on_field(now, uid));
        if whole && life(now) == was.lp {
            return worked_out(now, last, was.lp.clone(), catalog);
        }
        Some(was.clone())
    }

    /// What of it is `seat`'s to do and not done: the damage to its own life points, and its own monsters destroyed.
    #[must_use]
    pub fn part(&self, now: &DuelState, seat: i32) -> Option<BattleOutcome> {
        let at = usize::try_from(seat).ok()?;
        let untouched = now.seats.get(at).is_some_and(|s| self.lp.get(at) == Some(&s.lp));
        let damaged = self.outcome.damaged.filter(|hurt| *hurt == seat && untouched);
        let own = |uid: &i32| on_field(now, *uid) && now.card(*uid).is_some_and(|c| c.controller == seat);
        let part = BattleOutcome {
            attack: self.outcome.attack.clone(),
            damaged,
            damage: if damaged.is_some() { self.outcome.damage } else { 0 },
            destroyed: self.outcome.destroyed.iter().copied().filter(own).collect(),
        };
        (!part.nothing()).then_some(part)
    }
}
