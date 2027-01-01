//! `core/prep/EventOdds.kt`: your odds at the event in one reading, the same number wherever it is shown.

use super::pct;
use super::policy::{self, Swiss};
use super::practice_plan::{self, Step};
use super::test_stats::{Other, Row, SURE, TurnCall, field as field_of, matrix, mirrored, turn_call};
use crate::kotlin;
use crate::shootout::double;
use crate::stored::generated::{PrepEvent, TestGame, WebEntry};
use crate::world::match_math::{self, FieldDraws, Interval};

/// `Reading`.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The matrix read.
    pub rows: Vec<Row>,
    /// The field's shares.
    pub shares: Vec<(String, i32)>,
    /// The expected match win and its 95 % range; none with no shares.
    pub interval: Option<Interval>,
    /// Decided games logged with this deck.
    pub games: usize,
    /// The rest of the room.
    pub other: Option<Other>,
    /// The event's rounds.
    pub swiss: Option<Swiss>,
    /// The chance of making the cut.
    pub cut: Option<f64>,
    /// The record that makes it.
    pub cut_record: Option<String>,
    /// What to practise next.
    pub next: Option<Step>,
    /// Each opponent's Game 1 call on a won roll.
    pub calls: Vec<(String, TurnCall)>,
}

/// The rest of an event's room, and whether a match too long for its round is counted as a loss.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Room {
    /// Everyone else, at the match win the person set.
    pub other: Option<Other>,
    /// Whether the clock is counted.
    pub timed: bool,
}

/// What `event` says of its room beside the decks of its web.
#[must_use]
pub fn room(event: &PrepEvent) -> Room {
    let other = (event.other_share > 0)
        .then(|| Other { share: event.other_share, match_win: double(event.other_win.clamp(0, 100)) / 100.0 });
    Room { other, timed: event.count_time }
}

/// `read(games, entries, event, mine, mineName, draws)`: the practice games (no round) played with `mine`, against the
/// web's `entries`. Kotlin's default is 4,000 draws.
#[must_use]
pub fn read(
    games: &[TestGame],
    entries: &[WebEntry],
    event: &PrepEvent,
    mine: Option<&str>,
    mine_name: Option<&str>,
    draws: i32,
) -> Reading {
    let played: Vec<TestGame> = games
        .iter()
        .filter(|g| g.round.is_none() && (mine.is_none() || g.deck_id.as_deref() == mine))
        .cloned()
        .collect();
    let names: Vec<&str> = mine_name.into_iter().collect();
    let rows = matrix(&mirrored(&played, mine, &names), None);
    let shares = field_of(entries);
    let Room { other, timed } = room(event);
    let how = FieldDraws { draws, other, timed, ..FieldDraws::default() };
    let interval = (!shares.is_empty()).then(|| match_math::field(&rows, &shares, how));
    let swiss = (event.attendance > 0).then(|| policy::swiss(event.tier, event.attendance));
    Reading {
        interval,
        games: played.iter().filter(|g| g.decided()).count(),
        other,
        swiss,
        cut: interval.zip(swiss).and_then(|(i, s)| policy::cut_chance(i.point, s, event.attendance)),
        cut_record: swiss.map(|s| policy::cut_record(s, event.attendance)),
        next: practice_plan::next(&rows, &shares, 5, other),
        calls: rows.iter().map(|r| (r.opponent.clone(), turn_call(Some(r), 200))).collect(),
        rows,
        shares,
    }
}

impl Reading {
    /// The same with a deck nobody has played yet called as `named` has it by its id, where the next games are against one (B89).
    #[must_use]
    pub fn named(mut self, named: impl Fn(&str) -> Option<String>) -> Self {
        if let Some(step) = self.next.as_mut().filter(|step| step.name == step.opponent) {
            step.name = match named(&step.opponent) {
                Some(name) if kotlin::is_blank(&name) => "Untitled Deck".into(),
                Some(name) => name,
                None => "a deck".into(),
            };
        }
        self
    }
}

/// `words(i, games)`: "49% (41%–58%), 37 games".
#[must_use]
pub fn words(i: Interval, games: i32) -> String {
    format!("{} ({}–{}), {}", pct(i.point), pct(i.low), pct(i.high), games_words(games))
}

/// `gamesWords(n)`: "1 game", "14 games".
#[must_use]
pub fn games_words(n: i32) -> String {
    if n == 1 { "1 game".to_string() } else { format!("{n} games") }
}

/// `callWords(call)`: "go second (83% sure, 14 games)", or why not yet.
#[must_use]
pub fn call_words(call: TurnCall) -> String {
    match call.choice(SURE) {
        Some(false) => format!("go second ({} sure, {})", pct(call.second_better), games_words(call.games)),
        Some(true) => format!("go first ({} sure, {})", pct(1.0 - call.second_better), games_words(call.games)),
        None if call.games == 0 => "no Game 1s yet".to_string(),
        None => format!("too close to call ({})", games_words(call.games)),
    }
}
