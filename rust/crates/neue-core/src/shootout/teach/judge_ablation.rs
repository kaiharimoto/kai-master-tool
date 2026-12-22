//! `core/shootout/teach/JudgeAblation.kt`: what each thing Ai is handed is worth, measured on the person's newest blind
//! answers held out. Its answers are never trials, so they move no rating and no trust.

use super::agreement::{Range, agrees_with, wilson80};
use super::example_bank::repeats;
use crate::duel::mapper::compare::paired::mcnemar;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::shootout::store::shootout_log::StoredTrial;
use crate::shootout::{double_of, whole};

/// `Variant`: what a brief may leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Nothing.
    Full,
    /// The rubric.
    NoRubric,
    /// The similar hands.
    NoExamples,
    /// The model's prediction.
    NoPrediction,
}

impl Variant {
    /// `entries`.
    pub const ENTRIES: [Self; 4] = [Self::Full, Self::NoRubric, Self::NoExamples, Self::NoPrediction];

    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "FULL",
            Self::NoRubric => "NO_RUBRIC",
            Self::NoExamples => "NO_EXAMPLES",
            Self::NoPrediction => "NO_PREDICTION",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Full => "Everything it is handed",
            Self::NoRubric => "Without the rubric",
            Self::NoExamples => "Without your similar hands",
            Self::NoPrediction => "Without the model's prediction",
        }
    }
}

/// `HANDS`: held out a run.
pub const HANDS: usize = 20;
/// `BEFORE`: blind answers needed before the held-out ones.
pub const BEFORE: usize = 30;
/// `TOKENS_EACH`: roughly what one judged hand costs.
pub const TOKENS_EACH: i32 = 5_000;

/// `blind(trials)`: the person's blind answers, oldest first.
#[must_use]
pub fn blind(trials: &[StoredTrial]) -> Vec<&StoredTrial> {
    let mut out: Vec<&StoredTrial> =
        trials.iter().filter(|t| t.blind() && (t.answer.is_some() || t.prefer.is_some())).collect();
    out.sort_by_key(|t| t.at);
    out
}

/// `pick(trials, n)`: the `n` newest that are no second answer to a hand, with [`BEFORE`] before them; none when too few.
#[must_use]
pub fn pick(trials: &[StoredTrial], n: usize) -> Option<Vec<&StoredTrial>> {
    let blind = blind(trials);
    let fresh = fresh(&blind, trials);
    let from = start(&fresh, n)?;
    Some(blind.into_iter().zip(fresh).skip(from).filter(|(_, fresh)| *fresh).map(|(t, _)| t).collect())
}

/// `short(trials, n)`: how many more blind answers a run needs, each a new hand.
#[must_use]
pub fn short(trials: &[StoredTrial], n: usize) -> usize {
    let mut fresh = fresh(&blind(trials), trials);
    for more in 0..=BEFORE + n {
        if start(&fresh, n).is_some() {
            return more;
        }
        fresh.push(true);
    }
    BEFORE + n
}

fn fresh(blind: &[&StoredTrial], trials: &[StoredTrial]) -> Vec<bool> {
    let again = repeats(trials);
    blind.iter().map(|t| !again.contains(&t.id.as_str())).collect()
}

/// Where the held-out hands begin: the `n`th fresh one from the end, with [`BEFORE`] before it.
fn start(fresh: &[bool], n: usize) -> Option<usize> {
    let back = n.checked_sub(1)?;
    (0..fresh.len()).rev().filter(|i| fresh[*i]).nth(back).filter(|i| *i >= BEFORE)
}

kotlinx_class! {
    /// `Said`: one of Ai's answers in a run.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Said {
        /// The person's trial.
        "trial" => pub trial: String,
        /// The variant.
        "variant" => pub variant: String,
        /// A rating's answer.
        "answer" => pub answer: Option<String> = None,
        /// A comparison's.
        "prefer" => pub prefer: Option<String> = None,
        /// How sure it said it was.
        "sure" => pub sure: Option<f64> = None,
        /// Within a step of the person's.
        "agrees" => pub agrees: bool = false,
    }
}

kotlinx_class! {
    /// `Run`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Run {
        /// Its id.
        "id" => pub id: String,
        /// When.
        "at" => pub at: i64,
        /// The model.
        "model" => pub model: Option<String> = None,
        /// The connection.
        "connection" => pub connection: Option<String> = None,
        /// The hands held out.
        "hands" => pub hands: Vec<String> = Vec::new(),
        /// Every answer.
        "said" => pub said: Vec<Said> = Vec::new(),
        /// Answers that failed.
        "failed" => pub failed: i32 = 0,
        /// The deck's print.
        "deckPrint" => pub deck_print: Option<String> = None,
    }
}

kotlinx_class! {
    /// `Log`: every run for one deck and target.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AblationLog {
        /// The format's version.
        "version" => pub version: i32 = 1,
        /// The deck's id.
        "deck" => pub deck: String = String::new(),
        /// The opponent deck's.
        "opponent" => pub opponent: Option<String> = None,
        /// The runs.
        "runs" => pub runs: Vec<Run> = Vec::new(),
    }
}

/// The ablation's settings: forgiving, every default written.
const CODEC: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    is_lenient: true,
    coerce_input_values: true,
    ..Config::DEFAULT
};

/// `encode(log)`.
///
/// # Errors
///
/// A certainty that is not finite.
pub fn encode(log: &AblationLog) -> Result<String, Failure> {
    kotlinx::encode(log, &CODEC)
}

/// `decode(text)`.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<AblationLog> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &CODEC).ok())
}

/// `said(person, variant, answer, prefer, sure)`: Ai's answer held to the person's.
#[must_use]
pub fn said(
    person: &StoredTrial,
    variant: Variant,
    answer: Option<&str>,
    prefer: Option<&str>,
    sure: Option<f64>,
) -> Said {
    Said {
        trial: person.id.clone(),
        variant: variant.name().to_string(),
        answer: answer.map(ToString::to_string),
        prefer: prefer.map(ToString::to_string),
        sure,
        agrees: agrees_with(person, answer, prefer) == Some(true),
    }
}

/// `Score`: what a variant came to, and against everything on the same hands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Score {
    /// The variant.
    pub variant: Variant,
    /// Agreed within a step.
    pub agreed: usize,
    /// Of.
    pub of: usize,
    /// The 80 % range.
    pub range: Range,
    /// The Brier score of its certainty.
    pub brier: Option<f64>,
    /// Hands it agreed on only with everything.
    pub lost: i32,
    /// Only without.
    pub gained: i32,
    /// The exact `McNemar` p of that split.
    pub p: f64,
}

impl Score {
    /// `share`.
    #[must_use]
    pub fn share(&self) -> f64 {
        if self.of == 0 { 0.0 } else { double_of(self.agreed) / double_of(self.of) }
    }
}

/// `score(run)`: each variant's, everything first.
#[must_use]
pub fn score(run: &Run) -> Vec<Score> {
    let of = |v: Variant| run.said.iter().filter(move |s| s.variant == v.name());
    let mut out = Vec::new();
    for v in Variant::ENTRIES {
        let said: Vec<&Said> = of(v).collect();
        if said.is_empty() {
            continue;
        }
        let agreed = said.iter().filter(|s| s.agrees).count();
        let gaps: Vec<f64> =
            said.iter().filter_map(|s| s.sure.map(|sure| sure - if s.agrees { 1.0 } else { 0.0 })).collect();
        let brier = (!gaps.is_empty()).then(|| gaps.iter().fold(0.0, |sum, g| sum + g * g) / double_of(gaps.len()));
        let (mut lost, mut gained) = (0, 0);
        if v != Variant::Full {
            for s in &said {
                // `associateBy`: the last answer given with everything to that hand.
                let Some(full) = of(Variant::Full).rfind(|f| f.trial == s.trial) else { continue };
                lost += i32::from(full.agrees && !s.agrees);
                gained += i32::from(!full.agrees && s.agrees);
            }
        }
        let range = wilson80(double_of(agreed), double_of(said.len()));
        out.push(Score { variant: v, agreed, of: said.len(), range, brier, lost, gained, p: mcnemar(lost, gained) });
    }
    out
}

/// `words(s)`: "Without the rubric: 14 of 20 within a step (70 %; …), 3 fewer than with everything (p 0.25)".
#[must_use]
pub fn words(s: &Score) -> String {
    let pct = |x: f64| format!("{} %", whole(x * 100.0));
    let mut out = format!(
        "{}: {} of {} within a step ({}; 80 %: {} to {})",
        s.variant.words(),
        s.agreed,
        s.of,
        pct(s.share()),
        pct(s.range.lower),
        pct(s.range.upper)
    );
    if let Some(brier) = s.brier {
        out += &format!(", sureness scored {}", two(brier));
    }
    if s.variant != Variant::Full {
        let d = s.gained - s.lost;
        out += &match d {
            ..0 => format!(", {} fewer than with everything (p {})", -d, two(s.p)),
            1.. => format!(", {d} more than with everything (p {})", two(s.p)),
            0 => ", as many as with everything".to_string(),
        };
    }
    out
}

/// Two decimals, the same everywhere.
fn two(x: f64) -> String {
    let h = whole(x * 100.0);
    format!("{}.{:0>2}", h / 100, (h % 100).to_string())
}
