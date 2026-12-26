//! `core/duel/mapper/puzzle/PuzzleSolve.kt`: a puzzle solved, the whole turn searched from the position on a fork of it
//! as the solving seat sees it, valued by the goal and against the other seat. Three answers: solved, no solution (a
//! proof, within what a turn's search plays), or not found.
//!
//! Parity lane: `mapper-puzzle`.

use std::rc::Rc;

use crate::duel::ai::brief;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::DuelGame;
use crate::duel::provenance::Provenance;
use crate::duel::search::turn_line;
use crate::duel::search::turn_search::Settings;
use crate::duel::search::turn_solve;

use super::board_goal;
use super::map_puzzle::{self, MapPuzzle, PuzzleAnswer};

/// `PuzzleSolve.BUDGET`: four turns' worth of engine moves.
pub const BUDGET: i32 = 200_000;

/// `PuzzleSolve.ASSUMES`: what every answer assumes.
pub const ASSUMES: &str = "Their cards you can see answer after each of your summons and effects, at the worst moment for you. Battle goes by the printed ATK and DEF, with no answer inside it; Main Phase 2 only Sets cards; changes of battle position and Flip Summons are not among the moves yet.";

/// `PuzzleSolve.HIDDEN`: said too when the solver could not see all of their cards.
pub const HIDDEN: &str = "Their cards you could not see when it was saved play nothing.";

/// `PuzzleSolve.Verdict`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// `SOLVED`.
    Solved,
    /// `NONE`: every line searched and none meets it.
    None,
    /// `UNKNOWN`: none found before the budget ran out.
    Unknown,
}

impl Verdict {
    /// The verdict's name as it is kept.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Solved => "SOLVED",
            Self::None => "NONE",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Solved => "Solved",
            Self::None => "No solution",
            Self::Unknown => "Not found",
        }
    }
}

/// `PuzzleSolve.Solved`.
#[derive(Debug, Clone)]
pub struct Solved {
    /// `puzzle`.
    pub puzzle: MapPuzzle,
    /// `turn`.
    pub turn: turn_solve::Solved,
    /// `verdict`.
    pub verdict: Verdict,
}

impl Solved {
    /// `met`.
    #[must_use]
    pub fn met(&self) -> bool {
        self.verdict == Verdict::Solved
    }
}

/// `refusal(p)`: why `p` cannot be solved, or none.
#[must_use]
pub fn refusal(p: &MapPuzzle) -> Option<String> {
    let Some(g) = p.game() else {
        return Some("The position could not be read: it may have been written by a newer version.".to_string());
    };
    if g.state.active != p.seat || g.state.seat(p.seat).is_err() {
        return Some("The position is not the solving seat's turn.".to_string());
    }
    map_puzzle::refusal(&g)
}

/// `position(p)`: the position as the solver sees it, a table of its own.
#[must_use]
pub fn position(p: &MapPuzzle) -> Option<DuelGame> {
    p.game().map(|g| turn_solve::fork(&g, p.seat, &p.knows))
}

/// `solve(p, kit, budget, by, cancelled)`: none when it cannot be.
#[must_use]
pub fn solve(
    p: &MapPuzzle,
    kit: &GoldfishKit,
    budget: i32,
    by: Option<&Provenance>,
    cancelled: Rc<dyn Fn() -> bool>,
) -> Option<Solved> {
    if refusal(p).is_some() {
        return None;
    }
    let g = p.game()?;
    let set = Settings { budget, cancelled, answers: true, goal: Some(Rc::new(p.goal.clone())), ..Settings::default() };
    let s = turn_solve::solve(&g, p.seat, kit, &p.knows, set, by)?;
    let verdict = if board_goal::met(s.result.value) {
        Verdict::Solved
    } else if s.result.complete {
        Verdict::None
    } else {
        Verdict::Unknown
    };
    Some(Solved { puzzle: p.clone(), turn: s, verdict })
}

/// `answer(s, kit, name, at)`: the answer kept on the puzzle.
#[must_use]
pub fn answer(s: &Solved, kit: &GoldfishKit, name: &dyn Fn(i32) -> String, at: i64) -> PuzzleAnswer {
    let r = &s.turn.result;
    let cards = &s.turn.fork.state;
    let uid_name =
        |u: i32| cards.card(u).map(|c| c.code).filter(|c| *c != 0).map_or_else(|| "a card".to_string(), name);
    PuzzleAnswer {
        verdict: s.verdict.name().to_string(),
        line: if s.met() { turn_line::words(&r.steps, s.puzzle.seat, name, &uid_name, true) } else { Vec::new() },
        read: r.end.as_ref().map(|e| s.puzzle.goal.read(e, s.puzzle.seat)).unwrap_or_default(),
        moves: r.moves,
        positions: r.positions,
        complete: r.complete,
        effects: kit.library(&map_puzzle::cards(&s.puzzle)),
        at,
    }
}

/// `stale(p, a, kit)`: whether `a` was found with other written effects than `kit` holds now.
#[must_use]
pub fn stale(p: &MapPuzzle, a: &PuzzleAnswer, kit: &GoldfishKit) -> bool {
    a.effects != kit.library(&map_puzzle::cards(p))
}

/// `words(a)`: the verdict in a sentence.
#[must_use]
pub fn words(a: &PuzzleAnswer) -> String {
    let v = [Verdict::Solved, Verdict::None, Verdict::Unknown].into_iter().find(|v| v.name() == a.verdict);
    match v {
        None => "Not solved yet.".to_string(),
        Some(Verdict::Solved) => {
            let n = a.line.len();
            format!(
                "Solved in {n} step{}{}",
                if n == 1 { "" } else { "s" },
                if a.read.is_empty() { ".".to_string() } else { format!(": {}.", a.read) }
            )
        }
        Some(Verdict::None) => format!(
            "No line reaches it: every line was searched ({} moves), so none exists within what the search plays.",
            a.moves
        ),
        Some(Verdict::Unknown) => {
            format!("No line was found before the budget ran out ({} moves): that proves nothing either way.", a.moves)
        }
    }
}

/// `assumes(p)`: what `p`'s answer assumes, in words.
#[must_use]
pub fn assumes(p: &MapPuzzle) -> String {
    if p.knows == brief::FULL { ASSUMES.to_string() } else { format!("{ASSUMES} {HIDDEN}") }
}
