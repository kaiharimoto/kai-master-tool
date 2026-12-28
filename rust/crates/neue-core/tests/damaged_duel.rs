//! A duel's record that no app wrote, damaged or made by hand: what it says of seats and places stops nothing.

use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{Pile, Place, Zone};
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::turn_search::{Settings, TurnSearch};
use neue_core::duel::search::turn_solve;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::notation;

/// B1154.
#[test]
fn a_duel_in_which_nobody_goes_first_has_no_turn_to_solve() {
    let kit = bench::kit();
    let deck = bench::decks()[0].main.clone();
    let seat = SeatSetup { main: deck, ..SeatSetup::default() };
    for first in [-1, 2, i32::MAX, i32::MIN] {
        let header = DuelHeader { seed: 7, seats: vec![seat.clone(), seat.clone()], first, ..DuelHeader::default() };
        let Ok(mut game) = DuelGame::start(&header, 0) else { continue };
        let mut state = (*game.state).clone();
        state.phase = DuelPhase::Main1;
        game.state = Rc::new(state);
        for by in [0, 1, first] {
            assert!(turn_solve::refusal(&game, by).is_some(), "{by} where {first} goes first");
            assert!(turn_solve::solve(&game, by, &kit, "self", Settings::default(), None).is_none());
        }
        let table = FxTable {
            state: game.state.clone(),
            fx: Rc::new(fx_fold::fold(&game.header, game.played(), &kit.book, &kit.facts, &game.state)),
            book: kit.book.clone(),
            facts: kit.facts.clone(),
            seed: 7,
        };
        for by in [0, first] {
            let mut search = TurnSearch::new(&kit, Settings::default());
            let found = search.search(&table, by, &[]);
            assert!(found.steps.is_empty() && found.end.is_none() && !found.complete);
            assert!(search.options(&table, by, by, &[]).is_empty() && !search.complete());
        }
    }
}

/// B1153: the largest number there is goes round, as Kotlin's does.
#[test]
fn a_place_past_any_zone_is_named_all_the_same() {
    for (index, said) in [(2, "m3"), (400, "m401"), (i32::MAX, "m-2147483648")] {
        let zone = Place::Zone(Zone { seat: 0, kind: ZoneKind::Monster, index });
        assert_eq!(notation::slot_coord(&zone, 0).as_deref(), Some(said));
    }
    let pile = Place::Pile(Pile { seat: 1, kind: PileKind::Gy, at: Some(i32::MAX) });
    assert_eq!(notation::slot_coord(&pile, 0).as_deref(), Some("ogy-2147483648"));
}
