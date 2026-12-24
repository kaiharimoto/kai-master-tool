//! `core/ai/avatar/AiMood.kt`: which face Ai wears, read off what it is doing, with the moments that pass, a face it chose
//! itself, and sleep after a minute of nobody doing anything. Time comes in as seconds, so the table needs no clock.
//!
//! Parity lane: `avatar-mood`.

use std::sync::LazyLock;

use super::expression::Expression;
use crate::kotlin::floats::coerce64;
use crate::kotlin::lowercase;
use crate::kotlin::regex::Regex;

/// `AiSignals`: what the assistant is doing this moment, as its face reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct AiSignals {
    /// A turn is under way.
    pub running: bool,
    /// Its reply is arriving.
    pub streaming: bool,
    /// The tool it is running, by name.
    pub tool: Option<String>,
    /// A confirm or a question is waiting on the person.
    pub waiting: bool,
    /// What went wrong, while it is shown.
    pub problem: Option<String>,
    /// The person is writing to it.
    pub drafting: bool,
    /// A Fine Tuning conversation: the person teaching, or Ai studying.
    pub tuning: bool,
    /// Ai is the one studying.
    pub studying: bool,
    /// The microphone is open: the person is speaking to it.
    pub hearing: bool,
    /// It is speaking its answer aloud.
    pub aloud: bool,
}

/// `MoodTracker`: see the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoodTracker {
    passing: Option<(Expression, f64)>,
    chosen: Option<(Expression, f64)>,
    asleep: bool,
    asleep_at: f64,
    last_problem: Option<String>,
}

impl MoodTracker {
    /// `sleeping`: asleep now, for the hand that pets it.
    #[must_use]
    pub fn sleeping(&self) -> bool {
        self.asleep
    }

    /// `moment`: a face that passes: `e` for `seconds` from `now`.
    pub fn moment(&mut self, e: Expression, seconds: f64, now: f64) {
        self.passing = Some((e, now + seconds));
    }

    /// `express`: Ai chose a face: it wears it for `seconds`, over everything but a question.
    pub fn express(&mut self, e: Expression, seconds: f64, now: f64) {
        self.chosen = Some((e, now + coerce64(seconds, 1.0, MAX_EXPRESS)));
    }

    /// `found`: a search came back with something.
    pub fn found(&mut self, now: f64) {
        self.moment(Expression::Found, FOUND, now);
    }

    /// `done`: a turn ended well.
    pub fn done(&mut self, now: f64) {
        self.moment(Expression::Done, DONE, now);
    }

    /// `stopped`: the person pressed Stop.
    pub fn stopped(&mut self, now: f64) {
        self.moment(Expression::Sad, SAD, now);
    }

    /// `thanked`: the person thanked it.
    pub fn thanked(&mut self, now: f64) {
        self.moment(Expression::Shy, SHY, now);
    }

    /// `at`: the face now, `now` seconds on any clock; `last_input` is when the person last touched the app on it.
    pub fn at(&mut self, s: &AiSignals, now: f64, last_input: f64) -> Expression {
        if let Some(problem) = &s.problem
            && s.problem != self.last_problem
        {
            let face = if is_limit(problem) { Expression::Crying } else { Expression::Oops };
            self.moment(face, PROBLEM, now);
        }
        self.last_problem.clone_from(&s.problem);
        if s.waiting {
            return self.awake(Expression::Waiting);
        }
        if let Some((face, until)) = self.chosen {
            if now < until {
                return self.awake(face);
            }
            self.chosen = None;
        }
        if let Some((face, until)) = self.passing {
            if now < until {
                return face;
            }
            self.passing = None;
        }
        if let Some(busy) = busy(s) {
            return self.awake(busy);
        }
        if self.asleep {
            if last_input > self.asleep_at {
                self.asleep = false;
                self.moment(Expression::Waking, WAKING, now);
                return Expression::Waking;
            }
            return Expression::Sleeping;
        }
        if now - last_input >= SLEEP_AFTER {
            self.asleep = true;
            self.asleep_at = now;
            return Expression::Sleeping;
        }
        Expression::Idle
    }

    /// When the face worn at `now` may next change though nothing else does: the end of a passing face, or of one it chose.
    #[must_use]
    pub fn until(&self, now: f64) -> Option<f64> {
        let ends = [&self.passing, &self.chosen].into_iter().flatten().map(|(_, until)| *until);
        ends.filter(|until| *until > now).min_by(f64::total_cmp)
    }

    fn awake(&mut self, e: Expression) -> Expression {
        self.asleep = false;
        e
    }
}

fn busy(s: &AiSignals) -> Option<Expression> {
    if s.hearing {
        return Some(Expression::Listening);
    }
    if s.aloud || (s.running && s.streaming) {
        return Some(Expression::Speaking);
    }
    if s.running {
        return Some(match &s.tool {
            Some(tool) => {
                let reads = READING.contains(&tool.strip_prefix("mcp__neue__").unwrap_or(tool));
                if reads { Expression::Reading } else { Expression::Working }
            }
            None if s.studying => Expression::Reading,
            None => Expression::Thinking,
        });
    }
    (s.drafting || (s.tuning && !s.studying)).then_some(Expression::Listening)
}

/// Seconds each passing face is worn: something found.
pub const FOUND: f64 = 1.2;
/// A turn ended well.
pub const DONE: f64 = 2.5;
/// Stopped.
pub const SAD: f64 = 2.0;
/// Thanked.
pub const SHY: f64 = 2.5;
/// Something went wrong.
pub const PROBLEM: f64 = 4.0;
/// Woken.
pub const WAKING: f64 = 4.2;
/// Seconds of nobody doing anything before it sleeps.
pub const SLEEP_AFTER: f64 = 60.0;
/// The longest a face Ai chose is worn.
pub const MAX_EXPRESS: f64 = 8.0;

/// `reading`: the tools that read: a card, a ruling, a page, a list someone pasted. The rest are work.
pub const READING: [&str; 15] = [
    "card_info",
    "rulings",
    "banlist",
    "web_fetch",
    "watch_video",
    "import_deck",
    "import_ygopro_deck",
    "ygopro_deck",
    "archetype_guide",
    "skill_view",
    "memory_read",
    "get_deck",
    "get_web",
    "get_siding",
    "session_search",
];

/// `finding`: the tools whose results are something found.
pub const FINDING: [&str; 5] = ["search_cards", "web_search", "ygopro_tournament_decks", "ygopro_player", "list_decks"];

/// `expressible`: the faces Ai may choose for itself: the ones nothing in the app sets.
pub const EXPRESSIBLE: [Expression; 5] =
    [Expression::Wink, Expression::Surprised, Expression::Delighted, Expression::Love, Expression::Angry];

/// `isLimit`: a problem that is a limit reached (a quota, a rate, the steps of a turn) is a loss, not a mistake.
#[must_use]
pub fn is_limit(problem: &str) -> bool {
    let p = lowercase(problem);
    ["limit", "quota", "429", "too many requests", "credit", "usage"].iter().any(|w| p.contains(w))
}

/// `isThanks`: the person said thank you, in a few of the ways people do.
#[must_use]
pub fn is_thanks(words: &str) -> bool {
    static THANKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(thanks|thank you|thank u|thx|ty|cheers|arigato|arigatou)\b", false));
    let w = lowercase(words);
    THANKS.contains_match_in(&w) || w.contains("ありがと")
}
