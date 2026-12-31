//! What a match's log counts of the game's own rules, where its seats typed their moves and the table held them to none
//! ([`HandCount`], B1068). A card may allow any of it, so it is a count beside the result and never a verdict.
//!
//! Not Kotlin's.

use std::collections::BTreeSet;

use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::log::DuelGame;
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::DuelCatalog;
use crate::kotlinx_class;

kotlinx_class! {
    /// What one seat did past what the rules alone give, by the log and each card's printed Level.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct HandCount {
        /// Normal Summons and Sets past the one of each of its own turns.
        "normals" => pub normals: i32 = 0,
        /// Of those made, the ones with fewer Tributes than the Level asks.
        "tributes" => pub tributes: i32 = 0,
        /// Attacks by a monster that had attacked already that turn, one declared again after a replay among them.
        "attacks" => pub attacks: i32 = 0,
    }
}

impl HandCount {
    /// Nothing over.
    #[must_use]
    pub fn nothing(&self) -> bool {
        self.normals == 0 && self.tributes == 0 && self.attacks == 0
    }

    /// The two together.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self {
            normals: self.normals.saturating_add(other.normals),
            tributes: self.tributes.saturating_add(other.tributes),
            attacks: self.attacks.saturating_add(other.attacks),
        }
    }

    /// "3 Normal Summons or Sets past the one of its own turn, 1 Normal Summon or Set with too few Tributes for its Level, 2 second attacks by one monster".
    #[must_use]
    pub fn words(&self) -> String {
        let s = |n: i32| if n == 1 { "" } else { "s" };
        let (normals, tributes, attacks) = (self.normals, self.tributes, self.attacks);
        let mut said = Vec::new();
        if normals > 0 {
            said.push(format!(
                "{normals} Normal Summon{} or Set{} past the one of its own turn",
                s(normals),
                s(normals)
            ));
        }
        if tributes > 0 {
            said.push(format!(
                "{tributes} Normal Summon{} or Set{} with too few Tributes for its Level",
                s(tributes),
                s(tributes)
            ));
        }
        if attacks > 0 {
            said.push(format!("{attacks} second attack{} by one monster", s(attacks)));
        }
        said.join(", ")
    }

    /// `each` seat's by its name, as a sentence after a result; empty where nobody has any.
    #[must_use]
    pub fn beside(each: &[(&str, &Self)]) -> String {
        let said: Vec<String> =
            each.iter().filter(|(_, c)| !c.nothing()).map(|(name, c)| format!("{name} made {}", c.words())).collect();
        if said.is_empty() {
            String::new()
        } else {
            format!(" By the log, which reads no card's text, {}.", said.join("; "))
        }
    }
}

/// What a turn has seen of one seat.
#[derive(Default)]
struct Turn {
    normals: i32,
    /// Tributes given and not yet used.
    given: i32,
    attacked: BTreeSet<i32>,
}

fn monster_zone(p: Option<&Place>) -> bool {
    matches!(p, Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz))
}

/// Each seat's count over the whole of `game`.
///
/// # Errors
///
/// A log the table cannot be made from.
pub fn of(game: &DuelGame, catalog: &dyn DuelCatalog) -> Result<[HandCount; 2], Thrown> {
    let mut out = [HandCount::default(), HandCount::default()];
    let mut turn = [Turn::default(), Turn::default()];
    let mut s = game.state_at(game.floor)?;
    for e in game.played().get(game.floor..).unwrap_or_default() {
        counted(&s, &e.action, catalog, &mut out, &mut turn);
        if let Outcome::Ok(next) = rules::apply(&s, &e.action, e.seat)? {
            s = next;
        }
    }
    Ok(out)
}

fn counted(
    s: &DuelState,
    made: &DuelAction,
    catalog: &dyn DuelCatalog,
    out: &mut [HandCount; 2],
    turn: &mut [Turn; 2],
) {
    match made {
        DuelAction::EndTurn => *turn = [Turn::default(), Turn::default()],
        DuelAction::Attack(attack) => {
            let Some(i) = usize::try_from(attack.seat).ok().filter(|i| *i < 2) else { return };
            if !turn[i].attacked.insert(attack.attacker) {
                out[i].attacks = out[i].attacks.saturating_add(1);
            }
        }
        DuelAction::Move(m) => {
            let (Some(card), from) = (s.card(m.uid), s.place_of(m.uid)) else { return };
            let Some(i) = usize::try_from(card.controller).ok().filter(|i| *i < 2) else { return };
            let how = m.how.as_deref();
            if !matches!(m.to, Place::Zone(_)) {
                // One that comes back is a new card, and may attack.
                turn[i].attacked.remove(&m.uid);
                if how == Some("tribute") && monster_zone(from.as_ref()) {
                    turn[i].given = turn[i].given.saturating_add(1);
                }
                return;
            }
            let hand = matches!(from, Some(Place::Pile(p)) if p.kind == PileKind::Hand);
            if !hand || !monster_zone(Some(&m.to)) || !matches!(how, Some("normal" | "tribute" | "set")) {
                return;
            }
            turn[i].normals = turn[i].normals.saturating_add(1);
            // One on its own turn, and none on the other player's.
            if turn[i].normals > 1 || usize::try_from(s.active).ok() != Some(i) {
                out[i].normals = out[i].normals.saturating_add(1);
            }
            let level = catalog.info(card.code).and_then(|c| c.level).unwrap_or(0);
            let asks = if level >= 7 { 2 } else { i32::from(level >= 5) };
            if turn[i].given < asks {
                out[i].tributes = out[i].tributes.saturating_add(1);
            }
            turn[i].given = 0;
        }
        _ => {}
    }
}
