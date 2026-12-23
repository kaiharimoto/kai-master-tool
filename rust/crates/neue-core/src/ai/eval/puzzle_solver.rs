//! `core/ai/eval/PuzzleSolver.kt`: the duel puzzles solved by search: every op the referee admits, deeper by one move at a
//! time, so the first line found is a shortest one. A search that covered everything and found no line is a proof that none
//! exists within the budget.
//!
//! Parity lane: `ai-puzzles`.

use std::collections::HashMap;

use super::puzzle_table::{Position, PuzzleTable, PuzzleTurn, Table};
use super::puzzles::{Puzzle, PuzzleCatalog};
use crate::duel::Thrown;

/// `PuzzleSolver.MOST_POSITIONS`.
pub const MOST_POSITIONS: i32 = 200_000;

/// `PuzzleSolver.Solved`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solved {
    /// The line found.
    pub line: Option<Vec<String>>,
    /// Whether the search covered everything.
    pub complete: bool,
    /// The positions it visited.
    pub positions: i32,
}

/// A position as it is told from another: the table, and what the referee has seen.
type Key = (Table, PuzzleTurn);

struct Search<'a> {
    puzzle: &'a Puzzle,
    table: PuzzleTable,
    /// How deep each position was searched without a line.
    failed: HashMap<Key, i32>,
    /// Each position's moves, worked out once.
    menus: HashMap<Key, Vec<(String, Position)>>,
    most: i32,
    visited: i32,
    path: Vec<String>,
}

/// Why a search ended before it knew.
enum Stop {
    Most,
    Thrown(Thrown),
}

impl Search<'_> {
    fn dfs(&mut self, at: &Position, depth: i32) -> Result<bool, Stop> {
        if self.puzzle.goal.met(&at.game.state, &PuzzleCatalog).0 {
            return Ok(true);
        }
        if depth == 0 {
            return Ok(false);
        }
        let here = Table(at.game.state.clone());
        let key = (here.clone(), PuzzleTurn { moves: 0, ..at.turn.clone() });
        if self.failed.get(&key).is_some_and(|d| *d >= depth) {
            return Ok(false);
        }
        self.visited += 1;
        if self.visited > self.most {
            return Err(Stop::Most);
        }
        let menu = (here, at.turn.clone());
        if !self.menus.contains_key(&menu) {
            let moves = self.table.moves(at).map_err(Stop::Thrown)?;
            self.menus.insert(menu.clone(), moves);
        }
        for (op, next) in self.menus[&menu].clone() {
            self.path.push(op);
            if self.dfs(&next, depth - 1)? {
                return Ok(true);
            }
            self.path.pop();
        }
        self.failed.insert(key, depth);
        Ok(false)
    }
}

/// `PuzzleSolver.solve(puzzle, from, most)`: from its start, or from a position reached on its table with the moves it has
/// left.
///
/// # Errors
///
/// None in practice: the tables are the puzzles' own.
pub fn solve(puzzle: &Puzzle, from: Option<&Position>, most: i32) -> Result<Solved, Thrown> {
    let table = PuzzleTable::new(puzzle)?;
    let start = from.cloned().unwrap_or_else(|| table.position());
    let left = (puzzle.budget - start.turn.moves).max(0);
    let mut s =
        Search { puzzle, table, failed: HashMap::new(), menus: HashMap::new(), most, visited: 0, path: Vec::new() };
    for depth in 0..=left {
        s.path.clear();
        match s.dfs(&start, depth) {
            Ok(true) => return Ok(Solved { line: Some(s.path), complete: true, positions: s.visited }),
            Ok(false) => {}
            Err(Stop::Most) => return Ok(Solved { line: None, complete: false, positions: s.visited }),
            Err(Stop::Thrown(t)) => return Err(t),
        }
    }
    Ok(Solved { line: None, complete: true, positions: s.visited })
}
