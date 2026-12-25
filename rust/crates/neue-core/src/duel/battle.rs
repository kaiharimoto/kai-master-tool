//! `core/duel/DuelBattle.kt`: what an attack would come to by the printed numbers, as a suggestion the players may
//! press or ignore. Unknown numbers give no suggestion at all rather than a wrong one.
//!
//! Parity lane: `duel-log`.

use std::cmp::Ordering;

use super::action::{self, DuelAction, Place};
use super::log::DuelGame;
use super::state::{Attack, CardInst, DuelState, PileKind, ZoneKind};
use super::text::words::seat_name;
use super::verbs::{DuelCatalog, name_of};
use super::word::Word;
use crate::board::board_card::{CardPosition, DuelPhase};

/// `BattleOutcome`: `damage` to `damaged` (none: no one), and the monsters battle would destroy, the attacker first.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleOutcome {
    /// `attack`.
    pub attack: Attack,
    /// `damaged`.
    pub damaged: Option<i32>,
    /// `damage`.
    pub damage: i32,
    /// `destroyed`.
    pub destroyed: Vec<i32>,
}

impl BattleOutcome {
    /// `nothing`: battle would change nothing.
    #[must_use]
    pub fn nothing(&self) -> bool {
        (self.damaged.is_none() || self.damage <= 0) && self.destroyed.is_empty()
    }
}

/// `DuelBattle`.
pub struct DuelBattle;

impl DuelBattle {
    /// `HOW`: a Move's `how` for a monster destroyed by battle.
    pub const HOW: &str = "battle";

    /// `atk(card, catalog)`: a token's own number, else the printed one.
    #[must_use]
    pub fn atk(card: &CardInst, catalog: &dyn DuelCatalog) -> Option<i32> {
        card.atk.or_else(|| catalog.info(card.code).and_then(|i| i.atk))
    }

    /// `def(card, catalog)`.
    #[must_use]
    pub fn def(card: &CardInst, catalog: &dyn DuelCatalog) -> Option<i32> {
        card.def.or_else(|| catalog.info(card.code).and_then(|i| i.def))
    }

    fn on_field(s: &DuelState, uid: i32) -> bool {
        matches!(s.place_of(uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz))
    }

    /// `outcome(s, attack, catalog)`.
    #[must_use]
    pub fn outcome(s: &DuelState, attack: &Attack, catalog: &dyn DuelCatalog) -> Option<BattleOutcome> {
        let a = s.card(attack.attacker)?;
        if !Self::on_field(s, attack.attacker) || !a.face_up() || a.defense() {
            return None;
        }
        let power = Self::atk(a, catalog)?;
        let made = |damaged: Option<i32>, damage: i32, destroyed: Vec<i32>| {
            Some(BattleOutcome { attack: attack.clone(), damaged, damage, destroyed })
        };
        let Some(tid) = attack.target else { return made(Some(1_i32.wrapping_sub(attack.seat)), power, Vec::new()) };
        let t = s.card(tid)?;
        if !Self::on_field(s, tid) || !t.face_up() {
            return None;
        }
        if t.defense() {
            let guard = Self::def(t, catalog)?;
            match power.cmp(&guard) {
                Ordering::Greater => made(None, 0, vec![tid]),
                Ordering::Less => made(Some(a.controller), guard.wrapping_sub(power), Vec::new()),
                Ordering::Equal => made(None, 0, Vec::new()),
            }
        } else {
            let other = Self::atk(t, catalog)?;
            if power > other {
                made(Some(t.controller), power.wrapping_sub(other), vec![tid])
            } else if power < other {
                made(Some(a.controller), other.wrapping_sub(power), vec![attack.attacker])
            } else if power == 0 {
                made(None, 0, Vec::new())
            } else {
                made(None, 0, vec![attack.attacker, tid])
            }
        }
    }

    /// The newest attack, when the last entry that counts is its declaration.
    fn standing(
        game: &DuelGame,
        catalog: &dyn DuelCatalog,
        counts: impl Fn(&DuelAction) -> bool,
    ) -> Option<BattleOutcome> {
        let s = &game.state;
        if s.phase != DuelPhase::Battle {
            return None;
        }
        let Some(DuelAction::Attack(last)) = game.played().iter().rev().map(|e| &e.action).find(|a| counts(a)) else {
            return None;
        };
        let attack = s.attacks.last().filter(|at| at.attacker == last.attacker && at.target == last.target)?;
        Self::outcome(s, attack, catalog).filter(|o| !o.nothing())
    }

    /// `pending(game, catalog)`: the suggestion standing now, put away by any other move.
    #[must_use]
    pub fn pending(game: &DuelGame, catalog: &dyn DuelCatalog) -> Option<BattleOutcome> {
        Self::standing(game, catalog, |a| !a.social())
    }

    /// `owed(game, catalog)`: as [`DuelBattle::pending`], but an attack the other seat only passed on is still owed, and so is
    /// one whose target was turned face-up for it (B1035).
    #[must_use]
    pub fn owed(game: &DuelGame, catalog: &dyn DuelCatalog) -> Option<BattleOutcome> {
        let target = Self::fought(game).and_then(|a| a.target);
        Self::standing(game, catalog, |a| {
            let passed = matches!(a, DuelAction::Answer(answer) if !answer.respond);
            let turned = matches!(a, DuelAction::Position(p) if Some(p.uid) == target);
            !a.social() && !passed && !turned
        })
    }

    /// The monster `seat`'s attack still finds face-down, which its battle turns up (B1035).
    #[must_use]
    pub fn unturned(game: &DuelGame, seat: i32) -> Option<i32> {
        let target = Self::fought(game).filter(|a| a.seat == seat)?.target?;
        game.state.card(target).filter(|c| !c.face_up() && Self::on_field(&game.state, target)).map(|_| target)
    }

    /// The newest attack while it is being settled: declared, and nothing since but its own battle put to the table by hand
    /// (its target turned face-up, life points, and its two monsters to the GY). The table forgets an attack as its attacker leaves; the log does not.
    #[must_use]
    pub fn fought(game: &DuelGame) -> Option<Attack> {
        let mut gone: Vec<i32> = Vec::new();
        let mut turned: Option<i32> = None;
        for e in game.played().iter().rev() {
            match &e.action {
                DuelAction::Attack(a) => {
                    let own = |u: &i32| *u == a.attacker || Some(*u) == a.target;
                    if turned.is_some() && turned != a.target {
                        return None;
                    }
                    let attack = Attack { seat: a.seat, attacker: a.attacker, target: a.target };
                    return gone.iter().all(own).then_some(attack);
                }
                a if a.social() => {}
                DuelAction::Answer(a) if !a.respond => {}
                DuelAction::Lp(_) if e.fx.is_none() => {}
                DuelAction::Position(p) if e.fx.is_none() && p.pos == CardPosition::FaceUpDef && turned.is_none() => {
                    turned = Some(p.uid);
                }
                DuelAction::Move(m) if e.fx.is_none() && m.to.is_pile(PileKind::Gy) => gone.push(m.uid),
                _ => return None,
            }
        }
        None
    }

    /// `actions(s, o)`: the outcome as moves, one group: the life points, then each monster destroyed to its owner's GY.
    #[must_use]
    pub fn actions(s: &DuelState, o: &BattleOutcome) -> Vec<DuelAction> {
        let mut out = Vec::new();
        if let Some(damaged) = o.damaged
            && o.damage > 0
        {
            out.push(DuelAction::Lp(action::Lp { seat: damaged, delta: o.damage.wrapping_neg(), set: None }));
        }
        for uid in &o.destroyed {
            if let Some(card) = s.card(*uid) {
                out.push(DuelAction::Move(action::Move {
                    uid: *uid,
                    to: Place::pile(card.owner, PileKind::Gy, None),
                    pos: None,
                    how: Some(Word::Known(Self::HOW)),
                    over: false,
                }));
            }
        }
        out
    }

    /// `words(s, o, catalog)`: the chip's lines.
    #[must_use]
    pub fn words(s: &DuelState, o: &BattleOutcome, catalog: &dyn DuelCatalog) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(damaged) = o.damaged
            && o.damage > 0
        {
            out.push(format!("Apply {} to {}", o.damage, seat_name(s, damaged)));
        }
        for uid in &o.destroyed {
            if let Some(card) = s.card(*uid) {
                out.push(format!("Destroy {}", name_of(catalog, card)));
            }
        }
        out
    }

    /// `arrow(game)`: the attack whose arrow stands on the table (B1077): the one declared last, until its battle is applied (life
    /// points lost, or a monster gone by battle) or the Battle Phase ends. What an effect takes is no battle. That it has
    /// attacked stays in [`DuelState::attacks`].
    #[must_use]
    pub fn arrow(game: &DuelGame) -> Option<Attack> {
        let s = &game.state;
        if s.phase != DuelPhase::Battle {
            return None;
        }
        for e in game.played().iter().rev() {
            match &e.action {
                DuelAction::Attack(a) => {
                    return s.attacks.last().filter(|at| at.attacker == a.attacker && at.target == a.target).cloned();
                }
                DuelAction::Lp(a) if e.fx.is_none() && (a.delta < 0 || a.set.is_some()) => return None,
                DuelAction::Move(a) if a.how.as_deref() == Some(Self::HOW) => return None,
                DuelAction::Phase(_) => return None,
                _ => {}
            }
        }
        None
    }

    /// `arrow(before, now, was)`: [`DuelBattle::arrow`] where there is no log to read, at a guest's table: from the one that stood
    /// and the table before and now. Coming to a table in the middle of a turn, none: whether the last
    /// battle was applied is not told there, and a question that still waits names its attack.
    #[must_use]
    pub fn arrow_sent(before: Option<&DuelState>, now: &DuelState, was: Option<&Attack>) -> Option<Attack> {
        let last = now.attacks.last().filter(|_| now.phase == DuelPhase::Battle)?;
        let before = before?;
        if now.attacks.len() > before.attacks.len() || before.turn != now.turn {
            return Some(last.clone());
        }
        let hurt = now.seats.iter().zip(before.seats.iter()).any(|(now, before)| now.lp < before.lp);
        was.filter(|was| !hurt && was.attacker == last.attacker).map(|_| last.clone())
    }
}
