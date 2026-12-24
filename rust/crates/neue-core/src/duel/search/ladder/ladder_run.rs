//! `core/duel/search/ladder/Ladder.kt`, `LadderRun`: a game the ladder owes, played to its end on a table of its own.
//! The referee's rules with no pace and no clock to beat: a cue's time is effort, counted, so a game is the same game on
//! any device.
//!
//! Parity lane: `ladder-book`.

use std::cell::RefCell;
use std::rc::Rc;

use super::super::super::Thrown;
use super::super::super::effects::goldfish::kit::GoldfishKit;
use super::super::super::log::DuelGame;
use super::super::super::matches::ai_match::{AiMatch, Cut, Player};
use super::super::super::matches::match_referee::MatchRules;
use super::super::super::matches::match_table::{self, MatchSeat, MatchTable, Reaches};
use super::super::super::record::duel_results::Engine;
use super::bench;
use super::ladder::{LadderGame, LadderMatch, LadderRoster, PAIRING};

/// `LadderRun.TURNS`: past it the seat ahead on life points wins, else a draw.
pub const TURNS: i32 = 10;
/// `LadderRun.UNTIMED`: a limit no search could reach, so a slow device never loses a game by its clock.
const UNTIMED: i64 = 24 * 60 * 60 * 1000;

/// A player or a deck the ladder does not know: Kotlin's `error(...)`.
const STRANGER: Thrown = Thrown { what: "no such ladder player or bench deck" };

/// What a game is played with: the bench's kit, the clock, and whether the person stopped the run.
pub struct Playing<'a> {
    /// `roster`.
    pub roster: &'a LadderRoster,
    /// `Bench.kit`.
    pub kit: &'a GoldfishKit,
    /// `now()`.
    pub now: Rc<dyn Fn() -> i64>,
    /// Kotlin's cancellation: asked before each cue, and by each search as it thinks.
    pub stop: Rc<dyn Fn() -> bool>,
}

/// `LadderRun.seats(m, roster)`: named by their place, so a pair's two games on one seed are dealt the same worlds
/// whoever plays.
///
/// # Errors
///
/// A player the roster does not know, or a deck the bench does not hold.
pub fn seats(m: &LadderMatch, roster: &LadderRoster) -> Result<Vec<MatchSeat>, Thrown> {
    let bench = bench::decks();
    [&m.seed.decks.0, &m.seed.decks.1]
        .into_iter()
        .zip(&m.players)
        .enumerate()
        .map(|(i, (deck, id))| {
            let deck = bench.iter().find(|d| d.id == *deck).ok_or(STRANGER)?;
            let p = roster.of(id).ok_or(STRANGER)?;
            Ok(MatchSeat {
                name: match_table::place_name(i),
                deck_name: deck.name.clone(),
                main: deck.main.clone(),
                extra: deck.extra.clone(),
                connection: p.name,
                model: p.model,
                ..MatchSeat::default()
            })
        })
        .collect()
}

/// `LadderRun.play(m, now, roster)`; none when it was stopped on the way.
///
/// # Errors
///
/// A player or a deck the ladder does not know, or a card its table does not hold.
pub fn play(m: &LadderMatch, with: &Playing<'_>) -> Result<Option<LadderGame>, Thrown> {
    let seats = seats(m, with.roster)?;
    let id = format!("ladder-{}-{}", m.seed.n, m.players.join("-"));
    let header = match_table::header(&id, m.seed.seed, &seats, (with.now)());
    let rules = MatchRules { turn_cap: TURNS, pace_ms: 0, cue_millis: UNTIMED, ..MatchRules::default() };
    let catalog = Rc::new(with.kit.catalog.clone());
    let table = MatchTable::new(DuelGame::start(&header, 0)?, catalog, rules, Reaches::default());
    let mut players = Vec::new();
    for id in &m.players {
        players.push(Player::Door(with.roster.make_until(id, &with.stop).ok_or(STRANGER)?));
    }
    let engine = |s: &MatchSeat| Engine { connection: s.connection.clone(), model: s.model.clone(), no_brain: false };
    let engines = seats.iter().map(engine).collect();
    let quiet = Rc::new(RefCell::new(|_: &str| {}));
    let mut game = AiMatch::new(table, players, engines, quiet, Some(with.kit.clone()));
    let stop = with.stop.clone();
    game.cut = Box::new(move || stop().then_some(Cut::Stopped));
    let Some(end) = game.run()? else { return Ok(None) };
    let r = end.result;
    Ok(Some(LadderGame {
        seed: m.seed.n,
        players: m.players.clone(),
        winner: r.as_ref().and_then(|r| r.winner),
        how: r.as_ref().map(|r| r.how.clone()).unwrap_or_default(),
        turns: r.as_ref().map_or(game.table.state().turn, |r| r.turns),
        bench: bench::print(with.kit),
        at: (with.now)(),
        pairing: PAIRING,
    }))
}
