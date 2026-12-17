//! `core/duel/mapper/puzzle/MapPuzzle.kt`: a position and a goal for the seat whose turn it is, the position the duel's
//! own log up to the moment, never a table copied out of it. The puzzle's file (`MapPuzzles.encode`, `decode`) is the
//! Duel page's store, R7's.
//!
//! Parity lane: `mapper-puzzle`.

use crate::board::board_card::DuelPhase;
use crate::duel::log::{DuelGame, DuelRecord};
use crate::duel::search::{battle_plan, turn_solve};
use crate::kotlin;

use super::super::mapper_words::phase_label;
use super::board_goal::BoardGoal;

/// `MapPuzzle.VERSION`.
pub const VERSION: i32 = 1;

/// `PuzzleAnswer`: the last solve of a puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct PuzzleAnswer {
    pub verdict: String,
    pub line: Vec<String>,
    pub read: String,
    pub moves: i32,
    pub positions: i32,
    pub complete: bool,
    pub effects: String,
    pub at: i64,
}

/// `MapPuzzle`.
#[derive(Debug, Clone)]
pub struct MapPuzzle {
    /// `version`.
    pub version: i32,
    /// `id`.
    pub id: String,
    /// `title`.
    pub title: String,
    /// `record`.
    pub record: DuelRecord,
    /// `seat`: the seat that solves.
    pub seat: i32,
    /// `knows`.
    pub knows: String,
    /// `goal`.
    pub goal: BoardGoal,
    /// `from`.
    pub from: String,
    /// `created`.
    pub created: i64,
    /// `answer`.
    pub answer: Option<PuzzleAnswer>,
}

impl MapPuzzle {
    /// `game()`: the position as a duel, folded from its log; none when it cannot be read.
    #[must_use]
    pub fn game(&self) -> Option<DuelGame> {
        DuelGame::of(&self.record).ok()
    }
}

/// `MapPuzzles.FOLDER`.
pub const FOLDER: &str = "puzzles";

/// `MapPuzzles.SEATS`: the seats a puzzle may be solved for.
pub const SEATS: [i32; 2] = [0, 1];

/// `MapPuzzles.safe(id)`: letters, digits, '-' and '_' kept, the rest '-'.
#[must_use]
pub fn safe(id: &str) -> String {
    let out: String = id
        .encode_utf16()
        .map(|u| {
            if kotlin::is_letter_or_digit(u) || u == u16::from(b'-') || u == u16::from(b'_') {
                u
            } else {
                u16::from(b'-')
            }
        })
        .collect::<Vec<u16>>()
        .iter()
        .map(|u| String::from_utf16_lossy(&[*u]))
        .collect();
    if out.is_empty() { "puzzle".to_string() } else { out }
}

/// `MapPuzzles.path(id)`.
#[must_use]
pub fn path(id: &str) -> String {
    format!("{FOLDER}/{}.json", safe(id))
}

/// `MapPuzzles.refusal(game)`: why `game` cannot be a puzzle, or none.
#[must_use]
pub fn refusal(game: &DuelGame) -> Option<String> {
    let s = &game.state;
    if s.conceded.is_some() || s.seats.iter().any(|x| x.lp <= 0) {
        Some("The duel is over: a puzzle begins in a duel still going.".to_string())
    } else if !s.chain.is_empty() {
        Some("A chain is standing: a puzzle begins at an open table.".to_string())
    } else if s.phase != DuelPhase::Main1 && s.phase != DuelPhase::Main2 {
        Some(format!("A puzzle begins in a Main Phase: it is the {} Phase.", phase_label(s.phase)))
    } else {
        turn_solve::refusal(game, s.active)
    }
}

/// `MapPuzzles.of(game, knows, goal, id, title, from, at)`: a puzzle of `game` as it stands; none when it cannot be.
#[must_use]
pub fn of(
    game: &DuelGame,
    knows: &str,
    goal: BoardGoal,
    id: &str,
    title: &str,
    from: &str,
    at: i64,
) -> Option<MapPuzzle> {
    if refusal(game).is_some() {
        return None;
    }
    let kept = game.played().to_vec();
    let trimmed = kotlin::trim(title);
    let record = DuelRecord {
        header: game.header.clone(),
        cursor: i32::try_from(kept.len()).expect("a log"),
        entries: kept,
        name: trimmed.to_string(),
        version: DuelRecord::VERSION,
        parent: None,
        parent_at: None,
        saved: 0,
    };
    Some(MapPuzzle {
        version: VERSION,
        id: id.to_string(),
        title: if trimmed.is_empty() { format!("Turn {}", game.state.turn) } else { trimmed.to_string() },
        record,
        seat: game.state.active,
        knows: knows.to_string(),
        goal,
        from: from.to_string(),
        created: at,
        answer: None,
    })
}

/// `MapPuzzles.cards(p)`: the cards of the position, both seats', what the written effects' print is taken over, in
/// the order first met.
#[must_use]
pub fn cards(p: &MapPuzzle) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    let mut put = |c: i32| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    for s in &p.record.header.seats {
        s.main.iter().for_each(|c| put(*c));
        s.extra.iter().for_each(|c| put(*c));
    }
    if let Some(g) = p.game() {
        for c in g.state.cards.values() {
            if c.code != 0 {
                put(c.code);
            }
        }
    }
    out
}

/// `MapPuzzles.position(p)`: "Turn 3 · Main 1 · 8000 LP against 3000 · 2 in hand · 1 monster against 2".
#[must_use]
pub fn position(p: &MapPuzzle) -> String {
    let unread = "The position could not be read.".to_string();
    let Some(g) = p.game() else { return unread };
    let s = &g.state;
    let (Ok(me), Ok(them)) = (s.seat(p.seat), s.seat(1 - p.seat)) else { return unread };
    let mine = battle_plan::monsters(s, p.seat).len();
    [
        format!("Turn {}", s.turn),
        phase_label(s.phase).to_string(),
        format!("{} LP against {}", me.lp, them.lp),
        format!("{} in hand", me.hand.len()),
        format!(
            "{mine} monster{} against {}",
            if mine == 1 { "" } else { "s" },
            battle_plan::monsters(s, 1 - p.seat).len()
        ),
    ]
    .join(" \u{b7} ")
}
