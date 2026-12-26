//! `core/ai/predict/Predictions.kt`: every chance Ai stated about a game the app will see end, `ai/predictions.json`,
//! settled from the duels' records and the rounds' games, never by Ai, and scored.
//!
//! Parity lanes: `ai-predict`, `ai-catalogue` (what one may be about).

use crate::ai::{double_to_int, first_max};
use crate::duel::record::duel_results::DuelResult;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::prep::backtest::{self, Call, Score};
use crate::prep::{prep_model, prep_plan};
use crate::stored::generated::{PrepEvent, TestGame};

/// `Prediction.DUEL`.
pub const DUEL: &str = "duel";
/// `Prediction.ROUND`.
pub const ROUND: &str = "round";
/// `PredictionLog.VERSION`.
pub const VERSION: i32 = 1;
/// `Predictions.PATH`: under `<data>/ai`.
pub const PATH: &str = "predictions.json";
/// `Predictions.ROUND_DAYS`: a round's games are known this many days after its event.
pub const ROUND_DAYS: i64 = 2;
/// `Predictions.ENOUGH`: at least this many settled before a score is called better or worse than a coin.
pub const ENOUGH: usize = 20;

const MS_DAY: i64 = 86_400_000;

/// `Predictions.json`.
const JSON: Config = Config { ignore_unknown_keys: true, explicit_nulls: false, ..Config::DEFAULT };

kotlinx_class! {
    /// `Prediction`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Prediction {
        /// `id`.
        "id" => pub id: String = String::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `about`: [`DUEL`] or [`ROUND`].
        "about" => pub about: String = DUEL.to_string(),
        /// `target`: the duel's header id, or a round's event and number.
        "target" => pub target: String = String::new(),
        /// `chance`: 0 to 1, that it goes as `words` say.
        "chance" => pub chance: f64 = 0.5,
        /// `seat`: for a duel, the seat it said wins.
        "seat" => pub seat: Option<i32> = None,
        /// `words`.
        "words" => pub words: String = String::new(),
        /// `turn`: the duel's turn when it was said.
        "turn" => pub turn: Option<i32> = None,
        /// `connection`.
        "connection" => pub connection: String = String::new(),
        /// `model`.
        "model" => pub model: String = String::new(),
        /// `happened`: none until the app knows.
        "happened" => pub happened: Option<bool> = None,
        /// `settled`.
        "settled" => pub settled: Option<i64> = None,
        /// `void`: why it will never be known.
        "void" => pub void: Option<String> = None,
        /// `brainChecked`: how many of the deck's entries stood checked when it was said.
        "brainChecked" => pub brain_checked: Option<i32> = None,
    }
}

impl Prediction {
    /// `open`.
    #[must_use]
    pub fn open(&self) -> bool {
        self.happened.is_none() && self.void.is_none()
    }
}

kotlinx_class! {
    /// `PredictionLog`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PredictionLog {
        /// `version`.
        "version" always => pub version: i32 = VERSION,
        /// `predictions`.
        "predictions" => pub predictions: Vec<Prediction> = Vec::new(),
    }
}

/// `Prediction.roundTarget(event, round)`.
#[must_use]
pub fn round_target(event: &str, round: i32) -> String {
    format!("{event}#{round}")
}

/// `Predictions.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<Prediction> {
    read_or_none(text).unwrap_or_default()
}

/// `Predictions.readOrNull(text)`: the same, none for a file that does not read: for whoever goes on to write it with one more.
#[must_use]
pub fn read_or_none(text: Option<&str>) -> Option<Vec<Prediction>> {
    match text {
        Some(t) if !kotlin::is_blank(t) => kotlinx::decode::<PredictionLog>(t, &JSON).ok().map(|log| log.predictions),
        _ => Some(Vec::new()),
    }
}

/// `Predictions.write(predictions)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write(predictions: &[Prediction]) -> Result<String, Failure> {
    let log = PredictionLog { version: VERSION, predictions: predictions.to_vec() };
    kotlinx::encode(&log, &JSON)
}

/// `Predictions.settle(…)`: every open prediction that can now be known, settled.
#[must_use]
pub fn settle(
    predictions: &[Prediction],
    duels: &[DuelResult],
    games: &[TestGame],
    events: &[PrepEvent],
    now: i64,
) -> Vec<Prediction> {
    let one = |p: &Prediction| match p.about.as_str() {
        DUEL if p.open() => by_duel(p, duels),
        ROUND if p.open() => by_round(p, games, events, now),
        _ => p.clone(),
    };
    predictions.iter().map(one).collect()
}

/// A duel by its newest record, never a what-if; a draw is void.
fn by_duel(p: &Prediction, duels: &[DuelResult]) -> Prediction {
    let of = duels.iter().filter(|r| r.duel == p.target && !r.what_if);
    match first_max(of, |r| r.ended) {
        None => p.clone(),
        Some(r) => {
            let (happened, void) = match r.winner {
                None => (p.happened, Some("the duel was a draw".to_string())),
                Some(w) => (Some(Some(w) == p.seat), p.void.clone()),
            };
            Prediction { happened, void, settled: Some(r.ended), ..p.clone() }
        }
    }
}

/// A round by its games: two won or two lost is the match, and two days after the event fewer stand; a round left even
/// is void.
fn by_round(p: &Prediction, games: &[TestGame], events: &[PrepEvent], now: i64) -> Prediction {
    let (event, round) = p.target.rsplit_once('#').unwrap_or((&p.target, &p.target));
    let round = kotlin::to_int_or_null(round);
    let played: Vec<&TestGame> =
        games.iter().filter(|g| g.event_id.as_deref() == Some(event) && g.round == round).collect();
    let of = |result: &str| played.iter().filter(|g| g.result == result).count();
    let (wins, losses) = (of(prep_model::WIN), of(prep_model::LOSS));
    let settled = played.iter().map(|g| g.at).max();
    let day = prep_plan::epoch_day(events.iter().find(|e| e.id == event).map(|e| e.date.as_str()));
    let over = day.is_some_and(|d| now / MS_DAY > d + ROUND_DAYS);
    if wins >= 2 || losses >= 2 || (over && wins != losses) {
        Prediction { happened: Some(wins > losses), settled, ..p.clone() }
    } else if over && !played.is_empty() {
        Prediction { void: Some("the round was left even".to_string()), settled, ..p.clone() }
    } else {
        p.clone()
    }
}

/// `Predictions.score(predictions)`: scored as the app's own calls are, each model apart.
#[must_use]
pub fn score(predictions: &[Prediction]) -> Score {
    let call = |p: &Prediction| {
        p.happened.map(|won| Call {
            event: p.about.clone(),
            round: p.turn.unwrap_or(0),
            opponent: p.model.clone(),
            name: if kotlin::is_blank(&p.model) { "a model".to_string() } else { p.model.clone() },
            at: p.at,
            said: p.chance,
            won,
            before: 0,
        })
    };
    backtest::score(
        predictions.iter().filter_map(call).collect(),
        predictions.iter().filter(|p| p.void.is_some()).count(),
    )
}

/// `Predictions.words(predictions)`.
#[must_use]
pub fn words(predictions: &[Prediction]) -> String {
    let s = score(predictions);
    let open = predictions.iter().filter(|p| p.open()).count();
    let n = s.calls.len();
    if n == 0 {
        return if predictions.is_empty() {
            "No prediction said yet.".to_string()
        } else {
            let said = predictions.len();
            format!("{said} said, none settled yet ({open} waiting on a duel or a round to end).")
        };
    }
    let mut out = format!("{n} settled: Brier {} against a coin's 0.25", dec(s.brier));
    if n < ENOUGH {
        out += " — too few to say whether better than a coin";
    } else if s.skill > 0.0 {
        out += &format!(" — better than a coin by {}", pct(s.skill));
    } else {
        out += " — no better than a coin";
    }
    out += ".";
    if open > 0 {
        out += &format!(" {open} still waiting.");
    }
    if s.undecided > 0 {
        out += &format!(" {} void (a draw, a round left even), not scored.", s.undecided);
    }
    let bin = |b: &backtest::Bin| {
        format!("said {}–{}: {} at {}, came true {}", pct(b.from), pct(b.to), b.n, pct(b.said), pct(b.won))
    };
    let filled: Vec<String> = s.bins.iter().filter(|b| b.n > 0).map(bin).collect();
    if !filled.is_empty() {
        out += &format!(" Calibration: {}.", filled.join("; "));
    }
    out
}

fn pct(x: f64) -> String {
    format!("{} %", double_to_int((x * 100.0).round_ties_even()))
}

fn dec(x: f64) -> String {
    kotlin::double_to_string((x * 1000.0).round_ties_even() / 1000.0)
}
