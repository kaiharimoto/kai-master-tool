//! `core/duel/search/TurnSolve.kt`: "solve this turn", the best whole turn for the seat whose turn it is, searched on a
//! fork of the duel as that seat sees it, and the line made on the fork. Borrowed by the Mapper's puzzles (R4.4).
//!
//! Parity lane: `mapper-puzzle`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::fork::DuelFork;
use crate::duel::log::DuelGame;
use crate::duel::mapper::mapper_words::phase_label;
use crate::duel::provenance::Provenance;

use super::turn_line;
use super::turn_search::{Settings, TurnResult, TurnSearch};

/// `TurnSolve.ASSUMES`: said beside every answer.
pub const ASSUMES: &str = "Assuming they hold nothing they can use (their hand and Set cards are unknown to you), and that battle goes by the printed ATK and DEF.";

/// `TurnSolve.ASSUMES_SEEN`: the same, when the seat sees everything.
pub const ASSUMES_SEEN: &str = "Assuming they use nothing they hold, and that battle goes by the printed ATK and DEF.";

/// The fork's own seed: its Decks shuffled apart from the live duel's.
const FORK_SALT: i64 = 0x5f0e_7a11;

/// `TurnSolve.Solved`: the result, the fork it was searched on, and the fork with the line made on it.
#[derive(Debug, Clone)]
pub struct Solved {
    /// `seat`.
    pub seat: i32,
    /// `result`.
    pub result: TurnResult,
    /// `fork`.
    pub fork: DuelGame,
    /// `game`.
    pub game: DuelGame,
    /// `problem`.
    pub problem: Option<String>,
}

/// `refusal(game, seat)`: why `seat` cannot have its turn solved now, or none.
#[must_use]
pub fn refusal(game: &DuelGame, seat: i32) -> Option<String> {
    let s = &game.state;
    if s.conceded.is_some() || s.seats.iter().any(|x| x.lp <= 0) {
        Some("The duel is over.".to_string())
    } else if s.active != seat || s.seat(seat).is_err() {
        Some("It is not that seat's turn: a turn is solved by the player whose turn it is.".to_string())
    } else if s.phase != DuelPhase::Main1 && s.phase != DuelPhase::Main2 {
        Some(format!("A turn is solved from a Main Phase: it is the {} Phase.", phase_label(s.phase)))
    } else {
        None
    }
}

/// `fork(game, seat, knows)`: `game` as `seat` sees it with `knows`, a table of its own.
///
/// # Panics
///
/// A view Kotlin throws on building.
#[must_use]
pub fn fork(game: &DuelGame, seat: i32, knows: &str) -> DuelGame {
    let src = DuelFork::source(game, seat, knows).expect("a view of the duel");
    DuelFork::table(&src, game.header.seed ^ FORK_SALT, &format!("solve-{}", game.header.id))
}

/// `nothing(complete)`: said where the line has no step in it: every line was searched, or the search was cut short before it
/// found a better one.
#[must_use]
pub fn nothing(complete: bool) -> &'static str {
    if complete {
        "Nothing is worth doing: end the turn as it stands."
    } else {
        "The search was cut short before it found anything better than ending the turn as it stands."
    }
}

/// `solve(game, seat, kit, knows, budget, by, value, answers, cancelled)`, the search's settings given whole: none when
/// it cannot be ([`refusal`]).
#[must_use]
pub fn solve(
    game: &DuelGame,
    seat: i32,
    kit: &GoldfishKit,
    knows: &str,
    settings: Settings,
    by: Option<&Provenance>,
) -> Option<Solved> {
    if refusal(game, seat).is_some() {
        return None;
    }
    let forked = fork(game, seat, knows);
    let fx = fx_fold::fold(&game.header, game.played(), &kit.book, &kit.facts, &game.state);
    let t = FxTable {
        state: forked.state.clone(),
        fx: Rc::new(fx),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: forked.header.seed,
    };
    let result = TurnSearch::new(kit, settings).search(&t, seat, &[]);
    let played = turn_line::play(&forked, &t, seat, &result.steps, by);
    Some(Solved { seat, result, fork: forked, game: played.game, problem: played.problem })
}
