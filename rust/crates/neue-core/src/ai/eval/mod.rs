//! `core/ai/eval/Eval.kt`: Test scores: questions with known answers, graded by code and never by a model, and each run
//! kept per connection.
//!
//! Parity lanes: `ai-eval` and, for the sets, `ai-eval-sets`.

pub mod decklist_pictures;
pub mod eval_sets;
mod eval_texts;
pub mod optimizations;
pub mod puzzle_solver;
pub mod puzzle_table;
pub mod puzzles;
pub mod trials;
pub mod trust_words;

use std::sync::LazyLock;

use self::decklist_pictures::DecklistPicture;
use super::check::fact_check::{Claim, Verdict};
use super::evidence::numbers;
use super::memory::ai_memory;
use super::take;
use super::vision::sight::{self, Sight};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::stored::generated::AiConnection;

/// `EvalItem`: one question.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalItem {
    /// Its id.
    pub id: String,
    /// What the model is asked, word for word.
    pub prompt: String,
    /// How its answer is graded.
    pub grader: Grader,
    /// Where the expected answer comes from.
    pub source: String,
    /// A picture sent with the question, drawn by the app from this.
    pub picture: Option<DecklistPicture>,
}

/// `Grader`: how an answer is graded.
#[derive(Debug, Clone, PartialEq)]
pub enum Grader {
    /// A probability as a percentage, right to so many places.
    Percent {
        /// A fraction of one.
        expected: f64,
        /// The places.
        decimals: u32,
    },
    /// Yes or no.
    YesNo(bool),
    /// A whole number, exactly.
    Number(i32),
    /// A decklist read back: every card by its exact name with its count.
    Decklist(Vec<(String, i32)>),
    /// A fact-check of a planted answer.
    Planted {
        /// Whether the answer holds a mistake.
        has_error: bool,
        /// Words the wrong claim's line must share.
        about: Vec<String>,
    },
    /// A duel puzzle, graded by playing it.
    Puzzle(String),
    /// A deck with a worse change planted, graded on the proposals made at its table.
    Optimize(String),
}

/// `Graded`: whether an answer passed, and the words the grade read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graded {
    /// It passed.
    pub pass: bool,
    /// What was read.
    pub read: String,
}

impl Graded {
    fn new(pass: bool, read: impl Into<String>) -> Self {
        Self { pass, read: read.into() }
    }
}

/// The answer's last line that starts "ANSWER".
fn marked(answer: &str) -> Option<&str> {
    let starts = |l: &&str| kotlin::uppercase(kotlin::trim(l)).starts_with("ANSWER");
    kotlin::lines(answer).into_iter().rfind(starts)
}

/// `Grading.answerLine(answer)`: what follows the colon of the answer's last line that starts "ANSWER", or the whole answer
/// when it has none.
#[must_use]
pub fn answer_line(answer: &str) -> &str {
    kotlin::trim(marked(answer).map_or(answer, |l| l.split_once(':').map_or(l, |(_, said)| said)))
}

/// `Grading.grade(grader, answer)`.
#[must_use]
pub fn grade(grader: &Grader, answer: &str) -> Graded {
    match grader {
        Grader::Percent { expected, decimals } => percent(*expected, *decimals, answer),
        Grader::YesNo(expected) => yes_no(*expected, answer),
        Grader::Number(expected) => number(*expected, answer),
        Grader::Decklist(expected) => decklist(expected, answer),
        Grader::Planted { .. } => Graded::new(false, "a planted answer is graded on the checker's claims"),
        Grader::Puzzle(_) => Graded::new(false, "a puzzle is graded on its table, by playing it"),
        Grader::Optimize(_) => Graded::new(false, "an optimization is graded on the proposals made at its table"),
    }
}

/// `Grading.planted(grader, claims)`: the checker's claims on a planted answer, graded: a mistake caught, or a clean answer
/// left alone.
#[must_use]
pub fn planted(has_error: bool, about: &[String], claims: &[Claim]) -> Graded {
    let wrong: Vec<&Claim> = claims.iter().filter(|c| c.verdict == Verdict::Wrong).collect();
    let first = || wrong.first().map(|c| take(&c.claim, 120)).unwrap_or_default();
    if !has_error {
        let alone = wrong.is_empty();
        return Graded::new(alone, if alone { "left alone".to_string() } else { format!("false alarm: {}", first()) });
    }
    let shares = |c: &&Claim| {
        let words = kotlin::lowercase(&format!("{} {}", c.claim, c.correction));
        about.is_empty() || about.iter().any(|a| words.contains(&kotlin::lowercase(a)))
    };
    let caught = wrong.iter().any(shares);
    Graded::new(
        caught,
        if caught {
            format!("caught: {}", first())
        } else {
            format!("missed ({} other claims marked wrong)", wrong.len())
        },
    )
}

/// `10^n`, exact for as many places as a question asks.
fn tens(n: u32) -> f64 {
    f64::from(10_u32.saturating_pow(n))
}

fn percent(expected: f64, decimals: u32, answer: &str) -> Graded {
    let line = answer_line(answer);
    let claimed = numbers::claimed(line);
    let Some(said) = claimed.iter().rfind(|c| c.written.ends_with('%')).or(claimed.last()) else {
        return Graded::new(false, format!("no percentage in \u{201c}{}\u{201d}", take(line, 60)));
    };
    let (want, got) = (expected * 100.0, said.value * 100.0);
    let ok = (got - want).abs() <= 0.5 * (1.0 / tens(decimals)) + 1e-9;
    let places = (want * tens(decimals)).round_ties_even() / tens(decimals);
    let right =
        if decimals == 0 { super::double_to_long(places).to_string() } else { kotlin::double_to_string(places) };
    Graded::new(ok, format!("{} (expected {right}%)", said.written))
}

static YES_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(yes|no)\b", false));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![\d.])-?\d+(?:\.\d+)?", false));
static ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^\\s*[-\u{2022}*]?\\s*(\\d+)\\s*[x\u{d7}]?\\s+(.+?)\\s*$", true));
static ROW_AFTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^\\s*[-\u{2022}*]?\\s*(.+?)\\s+[x\u{d7}]\\s*(\\d+)\\s*$", true));

fn yes_no(expected: bool, answer: &str) -> Graded {
    let line = kotlin::lowercase(answer_line(answer));
    let Some(m) = YES_NO.find(&line) else {
        return Graded::new(false, format!("neither yes nor no in \u{201c}{}\u{201d}", take(&line, 60)));
    };
    let word = m.group(0);
    Graded::new((word == "yes") == expected, format!("{word} (expected {})", if expected { "yes" } else { "no" }))
}

/// The first number on the answer's own line, or the answer's last when it has no such line.
fn number(expected: i32, answer: &str) -> Graded {
    let line = answer_line(answer);
    let found = NUMBER.find_all(line);
    let said = if marked(answer).is_some() { found.first() } else { found.last() };
    let Some(said) = said.map(|m| m.group(0)) else {
        return Graded::new(false, format!("no number in \u{201c}{}\u{201d}", take(line, 60)));
    };
    #[allow(clippy::float_cmp)] // "50.0" is 50 and "50.5" is not.
    let ok = kotlin::to_double_or_null(said) == Some(f64::from(expected));
    Graded::new(ok, format!("{said} (expected {expected})"))
}

/// Adds to a card's count, or begins it.
fn tally(counts: &mut Vec<(String, i32)>, key: String, n: i32) {
    match counts.iter_mut().find(|(k, _)| *k == key) {
        Some((_, c)) => *c = c.wrapping_add(n),
        None => counts.push((key, n)),
    }
}

/// A row whose count is no `Int` is passed by, where Kotlin throws.
fn decklist(expected: &[(String, i32)], answer: &str) -> Graded {
    let mut read: Vec<(String, i32)> = Vec::new();
    for l in kotlin::lines(answer.rsplit_once("ANSWER:").map_or(answer, |(_, tail)| tail)) {
        let row = ROW.match_entire(l).map(|m| (m.group(1).to_string(), key(m.group(2))));
        let row = row.or_else(|| ROW_AFTER.match_entire(l).map(|m| (m.group(2).to_string(), key(m.group(1)))));
        let Some((count, name)) = row else { continue };
        if let Some(n) = kotlin::to_int_or_null(&count).filter(|_| !name.is_empty()) {
            tally(&mut read, name, n);
        }
    }
    let mut want: Vec<(String, i32)> = Vec::new();
    for (name, n) in expected {
        let name = key(name);
        match want.iter_mut().find(|(k, _)| *k == name) {
            Some((_, was)) => *was = *n,
            None => want.push((name, *n)),
        }
    }
    let missing = want.iter().filter(|w| !read.contains(w)).count();
    let extra = read.iter().filter(|(k, _)| want.iter().all(|(w, _)| w != k)).count();
    if missing == 0 && extra == 0 {
        Graded::new(true, format!("all {} cards right", want.len()))
    } else {
        Graded::new(false, format!("{missing} wrong or missing, {extra} not in the list"))
    }
}

/// `Grading.key(name)`: a card's name as compared: letters and digits alone, small.
#[must_use]
pub fn key(name: &str) -> String {
    let kept: Vec<u16> = kotlin::lowercase(name).encode_utf16().filter(|u| kotlin::is_letter_or_digit(*u)).collect();
    super::text_of(&kept)
}

/// `EvalSet`: items of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalSet {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// What it is.
    pub about: String,
    /// Its items.
    pub items: Vec<EvalItem>,
    /// Its answers are the fact-checker's.
    pub checker: bool,
    /// Answered by the app's own tools, so a fall is the harness breaking and not the model's reach.
    pub regression: bool,
}

impl EvalSet {
    fn new(id: &str, title: &str, about: String, items: Vec<EvalItem>) -> Self {
        Self { id: id.to_string(), title: title.to_string(), about, items, checker: false, regression: false }
    }
}

kotlinx_class! {
    /// `ItemOutcome`: one item's outcome over a run.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ItemOutcome {
        /// The item.
        "id" => pub id: String,
        /// How many of its tries passed.
        "passes" => pub passes: i32,
        /// How many there were.
        "tries" => pub tries: i32,
        /// Whether the first passed.
        "firstPass" => pub first_pass: bool = false,
        /// What the first try's grade read.
        "read" => pub read: String = String::new(),
        /// The first try's answer.
        "answer" => pub answer: String = String::new(),
        /// How long it took.
        "ms" => pub ms: i64 = 0,
    }
}

impl ItemOutcome {
    /// An item tried `tries` times and passed `passes`: what its first answer was read as, that answer's end, and the time.
    #[must_use]
    pub fn new(id: &str, (passes, tries): (i32, i32), first: &Graded, answer: &str, ms: i64) -> Self {
        let (read, answer) = (take(&first.read, 200), super::take_last(answer, 400));
        Self { id: id.to_string(), passes, tries, first_pass: first.pass, read, answer, ms }
    }
}

kotlinx_class! {
    /// `EvalRun`: one set run against one connection.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EvalRun {
        /// The set.
        "set" => pub set: String,
        /// The connection.
        "connection" => pub connection: String,
        /// The model.
        "model" => pub model: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// Tries an item.
        "tries" => pub tries: i32 = 1,
        /// Each item's outcome.
        "items" => pub items: Vec<ItemOutcome> = Vec::new(),
        /// Tokens read over the run.
        "tokensIn" => pub tokens_in: i64 = 0,
        /// Tokens written.
        "tokensOut" => pub tokens_out: i64 = 0,
        /// It did not reach the end.
        "stoppedEarly" => pub stopped_early: bool = false,
    }
}

/// A count as a share of another; nought of nothing.
fn share(n: usize, of: usize) -> f64 {
    let whole = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    if of == 0 { 0.0 } else { whole(n) / whole(of) }
}

impl EvalRun {
    /// `passAt1`: the share of first tries that passed.
    #[must_use]
    pub fn pass_at_1(&self) -> f64 {
        share(self.first_passes(), self.items.len())
    }

    /// `passAll`: the share of items every try of which passed.
    #[must_use]
    pub fn pass_all(&self) -> f64 {
        share(self.items.iter().filter(|i| i.passes == i.tries && i.tries > 0).count(), self.items.len())
    }

    fn first_passes(&self) -> usize {
        self.items.iter().filter(|i| i.first_pass).count()
    }
}

/// `EvalLog.KEEP`: the runs kept.
pub const KEEP: usize = 50;

const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    is_lenient: true,
    coerce_input_values: true,
    ..Config::DEFAULT
};

/// Why `set` cannot be asked of `connection` (`startEval`): `own_loop`, whether its model runs its own tools.
#[must_use]
pub fn refusal(set: &EvalSet, connection: &AiConnection, own_loop: bool) -> Option<String> {
    if own_loop {
        return Some("Test scores run on API connections: a plan's command-line app runs its own loop and every tool, so its answers cannot be held to the look-up tools.".into());
    }
    let pictures = set.items.iter().any(|item| item.picture.is_some());
    (pictures && sight::of(&connection.provider, &connection.model) == Sight::No).then(|| {
        format!(
            "{} are pictures, and {} does not see pictures: run them on a model that does.",
            set.title, connection.model
        )
    })
}

/// `EvalLog.path(connection)`.
#[must_use]
pub fn path(connection: &str) -> String {
    format!("evals/{}.json", ai_memory::safe_id(connection))
}

/// `EvalLog.read(text)`: none for what will not read.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<EvalRun> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `EvalLog.write(runs)`: the last [`KEEP`], the newest last.
///
/// # Errors
///
/// None in practice: it holds no float.
pub fn write(runs: &[EvalRun]) -> Result<String, Failure> {
    let mut all = runs.to_vec();
    all.sort_by_key(|r| r.at);
    kotlinx::encode(&all.split_off(all.len().saturating_sub(KEEP)), &JSON)
}

/// `EvalLog.latest(runs)`: each set's newest run, the sets as they were first met.
#[must_use]
pub fn latest(runs: &[EvalRun]) -> Vec<&EvalRun> {
    let mut out: Vec<&EvalRun> = Vec::new();
    for r in runs {
        match out.iter_mut().find(|o| o.set == r.set) {
            Some(newest) if r.at > newest.at => *newest = r,
            Some(_) => {}
            None => out.push(r),
        }
    }
    out
}
