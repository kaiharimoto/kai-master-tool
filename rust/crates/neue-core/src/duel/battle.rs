//! `core/duel/DuelBattle.kt`: what an attack would come to by the printed numbers, as a suggestion the players may
//! press or ignore. Unknown numbers give no suggestion at all rather than a wrong one.
//!
//! Parity lane: `duel-log`.

use std::cmp::Ordering;

use super::action::{self, DuelAction, Place};
use super::effects::script_book::ScriptBook;
use super::log::{DuelEntry, DuelGame};
use super::state::{Attack, CardInst, DuelState, PileKind, ZoneKind};
use super::text::words::seat_name;
use super::verbs::{DuelCatalog, name_of};
use super::word::Word;
use crate::board::board_card::DuelPhase;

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

    /// The newest attack of this Battle Phase, and the entry that declared it.
    fn newest(game: &DuelGame) -> Option<(usize, Attack)> {
        let ends = |a: &DuelAction| matches!(a, DuelAction::Attack(_) | DuelAction::Phase(_) | DuelAction::EndTurn);
        let at = game.played().iter().rposition(|e| ends(&e.action))?;
        let DuelAction::Attack(a) = &game.played()[at].action else { return None };
        Some((at, Attack { seat: a.seat, attacker: a.attacker, target: a.target }))
    }

    /// What was put to the table by hand since entry `at` with no chain standing, each with its entry: what a battle is settled
    /// by. What a chain or an effect did there is not.
    fn by_hand(game: &DuelGame, at: usize) -> Vec<(usize, &DuelEntry)> {
        let mut links = 0_i32;
        let mut out = Vec::new();
        for (i, e) in game.played().iter().enumerate().skip(at + 1) {
            match &e.action {
                DuelAction::ChainAdd(_) => links = links.saturating_add(1),
                DuelAction::ChainResolve => links = links.saturating_sub(1).max(0),
                DuelAction::ChainClear => links = 0,
                _ if links == 0 && e.fx.is_none() => out.push((i, e)),
                _ => {}
            }
        }
        out
    }

    /// The newest attack while its battle is still to be fought: no chain and no window stands, its two monsters do, each since
    /// it was declared, and nothing of the battle has been put to the table. What either seat answered it with is no matter. A
    /// direct attack that finds a monster come since is not: its player would have to choose again.
    fn unfought(game: &DuelGame) -> Option<(usize, Attack)> {
        let s = &game.state;
        if s.phase != DuelPhase::Battle || !s.chain.is_empty() || s.window.is_some() {
            return None;
        }
        let (at, attack) = Self::newest(game)?;
        let last = s.attacks.last()?;
        if last.attacker != attack.attacker || last.target != attack.target {
            return None;
        }
        // The other player has said that they respond, and has not yet.
        let newest = game.played().iter().rev().map(|e| &e.action).find(|a| !a.social());
        if matches!(newest, Some(DuelAction::Answer(a)) if a.respond) {
            return None;
        }
        let other = 1_i32.wrapping_sub(attack.seat);
        let theirs = |u: i32| s.card(u).is_some_and(|c| c.controller == other) && Self::on_field(s, u);
        let stands = if let Some(t) = attack.target {
            let left =
                |a: &DuelAction| matches!(a, DuelAction::Move(m) if m.uid == t && !matches!(m.to, Place::Zone(_)));
            theirs(t) && !game.played()[at + 1..].iter().any(|e| left(&e.action))
        } else {
            let now: Vec<i32> = s.cards.uids().iter().copied().filter(|u| theirs(*u)).collect();
            // One that stood there as it was declared was passed by.
            now.is_empty()
                || game.state_at(at).is_ok_and(|then| {
                    let stood = |u: &i32| then.card(*u).is_some_and(|c| c.controller == other);
                    now.iter().all(|u| stood(u) && Self::on_field(&then, *u))
                })
        };
        stands.then_some((at, attack))
    }

    /// `owed(game, catalog)`: what the newest attack still comes to, whatever it was answered with ([`Self::unfought`]).
    #[must_use]
    pub fn owed(game: &DuelGame, catalog: &dyn DuelCatalog) -> Option<BattleOutcome> {
        let (at, attack) = Self::unfought(game)?;
        let o = Self::outcome(&game.state, &attack, catalog).filter(|o| !o.nothing())?;
        // Life points the attacker's player takes off by hand are the battle's, whatever the number: its card may say another.
        let dealt = |i: usize, e: &DuelEntry| {
            let DuelAction::Lp(l) = &e.action else { return false };
            // "lp 5900" says as much as "lp -2100".
            let by = match l.set {
                None => Some(l.delta),
                Some(set) => game.state_at(i).ok().and_then(|s| s.seat(l.seat).ok().map(|x| set.wrapping_sub(x.lp))),
            };
            let by = by.unwrap_or(0);
            Some(l.seat) == o.damaged && ((e.seat == Some(attack.seat) && by < 0) || by == o.damage.wrapping_neg())
        };
        (!Self::by_hand(game, at).iter().any(|(i, e)| dealt(*i, e))).then_some(o)
    }

    /// Why the app does not fight a battle that is still owed: a card that has no written effect in `book` was chained by hand since
    /// the attack, and what that did is not in the log. It may have negated the attack, so whoever knows applies the battle.
    /// The words, said beside the attack so that nobody waits for it, and whether they were.
    #[must_use]
    pub fn held_back(game: &DuelGame, catalog: &dyn DuelCatalog, book: &ScriptBook) -> Option<(String, bool)> {
        let (at, attack) = Self::unfought(game)?;
        let since = &game.played()[at + 1..];
        let unwritten = |e: &DuelEntry| match &e.action {
            DuelAction::ChainAdd(link) if e.fx.is_none() => {
                let card = link.uid.and_then(|u| game.state.card(u));
                (!card.is_some_and(|c| book.has(c.code))).then_some(card)
            }
            _ => None,
        };
        let answer = since.iter().find_map(unwritten)?;
        let by = answer.filter(|c| c.face_up()).map_or_else(|| "a card".to_string(), |c| name_of(catalog, c));
        let who = game.state.card(attack.attacker).map_or_else(String::new, |c| name_of(catalog, c));
        let words = format!(
            "{who}'s attack was answered by {by}, whose effect is not written here. If the attack goes on, apply its battle by hand."
        );
        let said = since.iter().any(|e| matches!(&e.action, DuelAction::Note(n) if n.text == words));
        Some((words, said))
    }

    /// The monster the newest attack finds face-down, once nothing is waited for: its battle turns it up, and neither seat
    /// does (B1035).
    #[must_use]
    pub fn unturned(game: &DuelGame) -> Option<i32> {
        let target = Self::unfought(game)?.1.target?;
        game.state.card(target).filter(|c| !c.face_up()).map(|_| target)
    }

    /// Where the newest attack's monster has gone by hand and the table has forgotten its attack with it: the monsters that
    /// battle destroys, by the table it left (B1069).
    #[must_use]
    pub fn destroyed(game: &DuelGame, catalog: &dyn DuelCatalog) -> Vec<i32> {
        let Some((at, attack)) = Self::newest(game) else { return Vec::new() };
        if game.state.attacks.iter().any(|a| a.attacker == attack.attacker) {
            return Vec::new();
        }
        let gone =
            |a: &DuelAction| matches!(a, DuelAction::Move(m) if m.uid == attack.attacker && m.to.is_pile(PileKind::Gy));
        let left = Self::by_hand(game, at).into_iter().find(|(_, e)| gone(&e.action));
        let then = left.and_then(|(i, _)| game.state_at(i).ok());
        then.and_then(|s| Self::outcome(&s, &attack, catalog)).map_or_else(Vec::new, |o| o.destroyed)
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
