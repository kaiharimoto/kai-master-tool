//! `core/duel/coach/Review.kt`'s `Decisions` and `DecisionRoots`: the moments of a duel a player decided at, and which of
//! the search's ways the move played there is.
//!
//! Parity lane: `misplay-review`.

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{DuelAction, Move, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_summons::{HOW_NORMAL, HOW_SET};
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::provenance::Provenance;
use crate::duel::search::turn_search::Root;
use crate::duel::state::{DuelState, ZoneKind};

/// `Decision`: a group of a player's own moves, made at entry `at`.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// `seat`.
    pub seat: i32,
    /// `at`.
    pub at: usize,
    /// `end`.
    pub end: usize,
    /// `by`.
    pub by: Option<Provenance>,
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `tags`: the engine's, an entry each.
    pub tags: Vec<Option<FxTag>>,
}

/// `Decisions.of(game)`: talk, peeks and what the table itself does are nobody's decision.
#[must_use]
pub fn of(game: &DuelGame) -> Vec<Decision> {
    let entries = game.played();
    let mut out = Vec::new();
    let mut i = game.floor;
    while let Some(first) = entries.get(i) {
        let n = entries[i..].iter().take_while(|e| e.group == first.group && e.seat == first.seat).count();
        let group = &entries[i..i + n];
        if let Some(seat) = first.seat.filter(|_| decides(first, group)) {
            out.push(Decision {
                seat,
                at: i,
                end: i + n,
                by: first.by.clone(),
                actions: group.iter().map(|e| e.action.clone()).collect(),
                tags: group.iter().map(|e| e.fx.clone()).collect(),
            });
        }
        i += n;
    }
    out
}

fn decides(first: &DuelEntry, group: &[DuelEntry]) -> bool {
    !first.by.as_ref().is_some_and(|by| by.by == Provenance::TABLE || by.peek)
        && group.iter().any(|e| !DuelGame::is_talk(&e.action) && !e.action.social())
}

fn passes(d: &Decision) -> bool {
    d.actions.iter().all(|a| matches!(a, DuelAction::Answer(a) if !a.respond))
}

fn to_phase(d: &Decision, phase: DuelPhase) -> bool {
    d.actions.iter().any(|a| matches!(a, DuelAction::Phase(p) if p.phase == phase))
}

fn ends(d: &Decision) -> bool {
    d.actions.contains(&DuelAction::EndTurn)
}

/// `DecisionRoots.matches(d, root, before)`: whether the moves of `d` are the way `root`.
#[must_use]
pub fn matches(d: &Decision, root: &Root, before: &DuelState) -> bool {
    let moved = |of: &dyn Fn(&Move) -> bool| d.actions.iter().any(|a| matches!(a, DuelAction::Move(m) if of(m)));
    let normal = |m: &Move| m.how.as_deref().is_some_and(|how| how == HOW_NORMAL || how == HOW_SET);
    let tag = d.tags.iter().flatten().find(|t| [FxTag::ACTIVATE, FxTag::COST, FxTag::PROC].contains(&&*t.part));
    match root {
        Root::Move(FxMove::Activate { uid, effect }) => match tag {
            Some(tag) => tag.uid == *uid && *tag.effect == **effect,
            None => d.actions.iter().any(|a| matches!(a, DuelAction::ChainAdd(c) if c.uid == Some(*uid))),
        },
        Root::Move(FxMove::Procedure { uid, .. }) => {
            if let Some(tag) = tag {
                return *tag.part == *FxTag::PROC && tag.uid == *uid;
            }
            let field =
                |to: &Place| matches!(to, Place::Zone(z) if z.kind == ZoneKind::Monster || z.kind == ZoneKind::Emz);
            !d.actions.iter().any(|a| matches!(a, DuelAction::ChainAdd(_)))
                && !matches!(before.place_of(*uid), Some(Place::Zone(_)))
                && moved(&|m| m.uid == *uid && !normal(m) && field(&m.to))
        }
        Root::Move(FxMove::NormalSummon { uid, set }) => {
            moved(&|m| m.uid == *uid && normal(m) && (m.pos == Some(CardPosition::FaceDownDef)) == *set)
        }
        Root::Move(FxMove::Phase(to)) => to_phase(d, *to) || (*to == DuelPhase::End && ends(d)),
        Root::Move(FxMove::Pass | FxMove::Resolve) => {
            tag.is_none() && (passes(d) || d.tags.iter().flatten().any(|t| *t.part == *FxTag::RESOLVE))
        }
        Root::End(sets) => sets.is_empty() && (ends(d) || to_phase(d, DuelPhase::End)),
        Root::Battle => before.phase == DuelPhase::Main1 && to_phase(d, DuelPhase::Battle),
        Root::Attack { attacker, target } => d
            .actions
            .iter()
            .any(|a| matches!(a, DuelAction::Attack(a) if a.attacker == *attacker && a.target == *target)),
        Root::LetGo => passes(d),
    }
}
