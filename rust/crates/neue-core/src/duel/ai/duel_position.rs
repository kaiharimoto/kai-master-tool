//! `core/duel/ai/DuelPosition.kt`: the position a cue asks the playbook about, read as its viewer sees the table. A card
//! the viewer does not see is in none of the lists.
//!
//! Parity lane: `duel-brief`.

use crate::ai;
use crate::ai::playbook::playbook_search::Position;
use crate::duel::action::Place;
use crate::duel::state::{DuelState, PileKind};
use crate::duel::verbs::DuelCatalog;
use crate::duel::view::DuelSight;

/// `of(s, seat, viewer, catalog, against)`.
#[must_use]
pub fn of(s: &DuelState, seat: i32, viewer: Option<i32>, catalog: &dyn DuelCatalog, against: Option<&str>) -> Position {
    let mut hand: Vec<String> = Vec::new();
    let mut mine: Vec<String> = Vec::new();
    let mut theirs: Vec<String> = Vec::new();
    for c in s.cards.values() {
        if !DuelSight::sees(s, c.uid, viewer) {
            continue;
        }
        let Some(name) = c.name.clone().or_else(|| catalog.info(c.code).map(|i| i.name)) else { continue };
        match s.place_of(c.uid) {
            Some(Place::Pile(p)) if p.kind == PileKind::Deck => {}
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => {
                // The other seat's hand is no part of a position, seen or not.
                if p.seat == seat {
                    hand.push(name);
                }
            }
            Some(Place::Pile(p)) => if p.seat == seat { &mut mine } else { &mut theirs }.push(name),
            Some(Place::Zone(_) | Place::Under(_)) => {
                if c.controller == seat { &mut mine } else { &mut theirs }.push(name);
            }
            _ => {}
        }
    }
    let first = (s.turn > 0).then_some((s.turn % 2 == 1) == (s.active == seat));
    Position {
        hand: ai::distinct(hand),
        mine: ai::distinct(mine),
        theirs: ai::distinct(theirs),
        first,
        against: against.map(str::to_string),
    }
}
