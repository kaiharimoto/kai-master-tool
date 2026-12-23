//! `core/duel/search/SearchVersion.kt`'s `SearchWords`: a way on from a table in words, as the seat it is for may read it: a
//! card it cannot see is "a card". A whole decision in words is Ai's own instrument, and comes with it (R7.8).
//!
//! Parity lane: `search-words`.

use crate::board::board_card::DuelPhase;
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::state::DuelState;
use crate::duel::text::notation;
use crate::duel::verbs::{self, DuelCatalog};
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::turn_search::Root;

/// A phase as Kotlin's enum says it, small, its words apart: `main1`, `end`.
fn phase(p: DuelPhase) -> String {
    let at = DuelPhase::ENTRIES.iter().position(|e| *e == p).unwrap_or(0);
    kotlin::lowercase(DuelPhase::NAMES[at]).replace('_', " ")
}

/// `root(root, s, seat, catalog, kit, secret)`.
#[must_use]
pub fn root(
    root: &Root,
    s: &DuelState,
    seat: i32,
    catalog: &dyn DuelCatalog,
    kit: Option<&GoldfishKit>,
    secret: i64,
) -> String {
    let name = |uid: i32| match s.card(uid) {
        Some(c) if c.token || DuelSight::sees(s, uid, Some(seat)) => verbs::name_of(catalog, c),
        _ => "a card".to_string(),
    };
    let at = |uid: i32| notation::coord_of(s, uid, seat, secret).map(|coord| format!(" ({coord})")).unwrap_or_default();
    let placed = |uid: i32| format!("{}{}", name(uid), at(uid));
    match root {
        Root::Move(m) => match m {
            FxMove::Activate { uid, effect } => {
                let script = s.card(*uid).and_then(|c| kit?.book.script(c.code));
                let effect = script.and_then(|script| script.effects.iter().find(|e| e.id == *effect));
                let label = effect.filter(|e| !kotlin::is_blank(&e.label)).map(|e| format!(" \u{b7} {}", &*e.label));
                format!("Activate {}{}", placed(*uid), label.unwrap_or_default())
            }
            FxMove::NormalSummon { uid, set } => {
                format!("{}{}", if *set { "Set " } else { "Normal Summon " }, placed(*uid))
            }
            FxMove::Procedure { uid, .. } => format!("Summon {} by its procedure", placed(*uid)),
            FxMove::Phase(to) => format!("On to {}", phase(*to)),
            FxMove::Pass => "Pass".to_string(),
            FxMove::Resolve => "Resolve".to_string(),
        },
        Root::End(sets) if sets.is_empty() => "End the turn".to_string(),
        Root::End(sets) => {
            let sets: Vec<String> = sets.iter().map(|uid| placed(*uid)).collect();
            format!("End the turn, Setting {}", sets.join(", "))
        }
        Root::Battle => "Into the Battle Phase, the attacks planned whole".to_string(),
        Root::Attack { attacker, target } => {
            format!("{} attacks {}", placed(*attacker), target.map_or_else(|| "directly".to_string(), placed))
        }
        Root::LetGo => "Let the moment go".to_string(),
    }
}
