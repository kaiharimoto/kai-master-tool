//! `core/ai/lab/LabTrial.kt`: a trial's plan ([`TrialPlan`]), one run of one arm as the lab writes it down
//! ([`RunRecord`]), and the lab's files ([`LabPaths`]).
//!
//! Parity lane: `harness-lab`.

use std::sync::LazyLock;

use super::{joined, lab_briefs, lab_start};
use crate::ai::chat::Usage;
use crate::ai::tune_intensity::TuneIntensity;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Config;
use crate::kotlinx_class;

kotlinx_class! {
    /// `TrialPlan`: two arms of the same task, as many runs an arm, interleaved.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrialPlan {
        /// Its id.
        "id" => pub id: String,
        /// The task measured.
        "task" => pub task: String = GUIDE.to_string(),
        /// The deck the guide is written for.
        "deckId" => pub deck_id: String,
        /// Its name.
        "deckName" => pub deck_name: String = String::new(),
        /// The connection the runs use.
        "connection" => pub connection: String,
        /// Its model when the trial was made.
        "model" => pub model: String = String::new(),
        /// The write run's intensity.
        "intensity" => pub intensity: String = TuneIntensity::Quick.id().to_string(),
        /// The two variants' ids, A first.
        "arms" => pub arms: Vec<String>,
        /// Pairs of runs.
        "repeats" => pub repeats: i32 = 5,
        /// When it was made.
        "created" => pub created: i64 = 0,
        /// For the sides kai's pick shows and the judge's order.
        "seed" => pub seed: i64 = 0,
        /// The connection that reads the books blind, or empty.
        "judge" => pub judge: String = String::new(),
        /// What the writer is asked for.
        "brief" => pub brief: String = lab_briefs::BASELINE.to_string(),
        /// The textbook brief's card taught from zero.
        "focusCard" => pub focus_card: String = String::new(),
        /// The deck's fingerprint when it was made.
        "deckPrint" => pub deck_print: String = String::new(),
        /// The gap it tests.
        "why" => pub why: String = String::new(),
        /// Where its runs start.
        "startFrom" => pub start_from: String = lab_start::BOOK.to_string(),
        /// The chapter each pair writes; empty for the whole brief.
        "chapters" => pub chapters: Vec<String> = Vec::new(),
    }
}

/// `TrialPlan.GUIDE`.
pub const GUIDE: &str = "guide";
/// `TrialPlan.MAX_REPEATS`.
pub const MAX_REPEATS: i32 = 20;

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z0-9][a-z0-9-]{0,59}", false));

/// `TrialPlan.ID.matches(id)`.
#[must_use]
pub fn is_id(id: &str) -> bool {
    ID.matches(id)
}

impl TrialPlan {
    /// `chapterOf(pair)`: the chapter pair `pair` writes, or none for the whole brief.
    ///
    /// # Panics
    ///
    /// On a pair below 0 that Kotlin's index refuses.
    #[must_use]
    pub fn chapter_of(&self, pair: i32) -> Option<&str> {
        let size = i32::try_from(self.chapters.len()).ok().filter(|n| *n > 0)?;
        let at = usize::try_from(pair % size).expect("a pair counts from 0");
        Some(&self.chapters[at])
    }

    /// `order()`: the runs in the order they are made: A B, B A, A B…
    ///
    /// # Panics
    ///
    /// With fewer than two arms, as Kotlin throws.
    #[must_use]
    pub fn order(&self) -> Vec<(i32, String)> {
        let mut out = Vec::new();
        for k in 0..self.repeats {
            let (a, b) = (self.arms[0].clone(), self.arms[1].clone());
            let (first, second) = if k % 2 == 0 { (a, b) } else { (b, a) };
            out.extend([(k, first), (k, second)]);
        }
        out
    }

    /// `problems()`: why it cannot run, in words; empty when it can.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut no = |wrong: bool, words: String| {
            if wrong {
                out.push(words);
            }
        };
        no(!is_id(&self.id), "id: lower-case letters, digits and dashes.".to_string());
        no(self.task != GUIDE, format!("task: only \"{GUIDE}\" is measured in this version."));
        no(self.arms.len() != 2, "arms: exactly two variants.".to_string());
        no(
            self.arms.len() == 2 && self.arms[0] == self.arms[1],
            "arms: two different variants (an A/A trial runs the baseline beside a copy under another id).".to_string(),
        );
        no(!(1..=MAX_REPEATS).contains(&self.repeats), format!("repeats: 1 to {MAX_REPEATS}."));
        no(
            !TuneIntensity::ENTRIES.iter().any(|t| t.id() == self.intensity),
            format!("intensity: one of {}.", joined(&TuneIntensity::ENTRIES.map(TuneIntensity::id))),
        );
        no(kotlin::is_blank(&self.deck_id), "deckId: the deck the guide is written for.".to_string());
        no(!lab_start::ALL.contains(&self.start_from.as_str()), format!("startFrom: {}.", lab_start::ALL.join(" or ")));
        no(
            self.chapters.iter().any(|c| kotlin::is_blank(c) || kotlin::length(c) > 80),
            "chapters: each a chapter's title, at most 80 characters.".to_string(),
        );
        no(kotlin::is_blank(&self.connection), "connection: the connection the runs use.".to_string());
        no(!lab_briefs::ALL.contains(&self.brief.as_str()), format!("brief: one of {}.", joined(lab_briefs::ALL)));
        out
    }

    /// `judgeWeak`: the judge is the writer's own connection.
    #[must_use]
    pub fn judge_weak(&self) -> bool {
        !self.judge.is_empty() && self.judge == self.connection
    }
}

kotlinx_class! {
    /// `RunRecord`: one run of one arm (`run.json`): never a word of what was written.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RunRecord {
        /// The trial.
        "trial" => pub trial: String,
        /// The arm.
        "arm" => pub arm: String,
        /// The pair.
        "pair" => pub pair: i32,
        /// Its place in the trial's order, from 0.
        "seq" => pub seq: i32,
        /// The connection.
        "connection" => pub connection: String = String::new(),
        /// The model asked for.
        "model" => pub model: String = String::new(),
        /// The model the provider said answered.
        "served" => pub served: String = String::new(),
        /// When it started.
        "started" => pub started: i64 = 0,
        /// When it ended.
        "ended" => pub ended: i64 = 0,
        /// How it ended.
        "end" => pub end: String = String::new(),
        /// Why, when it did not simply finish.
        "why" => pub why: String = String::new(),
        /// What it spent.
        "usage" => pub usage: Usage = Usage::default(),
        /// Its rounds.
        "rounds" => pub rounds: i32 = 0,
        /// At list price, in US cents; none when the price is not known.
        "cents" => pub cents: Option<f64> = None,
        /// Its calls.
        "calls" => pub calls: Vec<Call> = Vec::new(),
        /// The deck's fingerprint.
        "deckPrint" => pub deck_print: String = String::new(),
        /// The app's checklist was handed back once.
        "verified" => pub verified: bool = false,
        /// The share of the prompt read from the provider's cache.
        "cacheShare" => pub cache_share: f64 = 0.0,
        /// The round the first chapter was kept in, from 1; 0 when none was.
        "firstChapterRound" => pub first_chapter_round: i32 = 0,
    }
}

kotlinx_class! {
    /// `RunRecord.Call`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Call {
        /// The tool.
        "name" => pub name: String,
        /// `reader_guide`'s action.
        "action" => pub action: String = String::new(),
        /// It failed.
        "error" => pub error: bool = false,
        /// Not answered in a lab run.
        "notHere" => pub not_here: bool = false,
        /// A book write refused, and why.
        "refused" => pub refused: String = String::new(),
        /// How long it took.
        "ms" => pub ms: i64 = 0,
        /// Its answer's length.
        "chars" => pub chars: i32 = 0,
    }
}

/// `RunRecord.DONE`.
pub const DONE: &str = "done";
/// `RunRecord.OUT_OF_STEPS`.
pub const OUT_OF_STEPS: &str = "out of steps";
/// `RunRecord.BUDGET`.
pub const BUDGET: &str = "budget";
/// `RunRecord.FAILED`.
pub const FAILED: &str = "failed";
/// `RunRecord.STOPPED`: a person's Stop, not the arm's doing, so it does not count.
pub const STOPPED: &str = "stopped";
/// `RunRecord.VOID`: not counted, made again.
pub const VOID: &str = "void";

impl RunRecord {
    /// `counts`: it ran to an end of its own, on the trial's deck.
    #[must_use]
    pub fn counts(&self) -> bool {
        [DONE, OUT_OF_STEPS, BUDGET, FAILED].contains(&self.end.as_str())
    }

    /// `ms`.
    #[must_use]
    pub fn ms(&self) -> i64 {
        self.ended.wrapping_sub(self.started).max(0)
    }
}

/// `LabPaths`: the lab's files, under the data folder's `lab/`.
#[derive(Debug, Clone, Copy)]
pub struct LabPaths;

impl LabPaths {
    /// `FOLDER`.
    pub const FOLDER: &'static str = "lab";
    /// `LOG`.
    pub const LOG: &'static str = "log.jsonl";
    /// `DECISIONS`.
    pub const DECISIONS: &'static str = "decisions.jsonl";
    /// `SPEND`.
    pub const SPEND: &'static str = "spend.json";
    /// `KEPT`: the trials' chapters kai kept in the guide, and undid.
    pub const KEPT: &'static str = "kept.jsonl";
    /// `json`: how every document of the lab but a variant and a line of a log is read and written.
    pub const JSON: Config = Config {
        ignore_unknown_keys: true,
        encode_defaults: true,
        pretty_print: true,
        explicit_nulls: false,
        ..Config::DEFAULT
    };

    /// `variant(id)`.
    #[must_use]
    pub fn variant(id: &str) -> String {
        format!("variants/{id}.json")
    }

    /// `trial(id)`.
    #[must_use]
    pub fn trial(id: &str) -> String {
        format!("trials/{id}")
    }

    /// `plan(id)`.
    #[must_use]
    pub fn plan(id: &str) -> String {
        format!("trials/{id}/trial.json")
    }

    /// `snapshot(id)`.
    #[must_use]
    pub fn snapshot(id: &str) -> String {
        format!("trials/{id}/snapshot")
    }

    /// `run(trial, seq, arm)`.
    #[must_use]
    pub fn run(trial: &str, seq: i32, arm: &str) -> String {
        format!("trials/{trial}/runs/{:0>2}-{arm}", seq.to_string())
    }

    /// `judged(trial)`.
    #[must_use]
    pub fn judged(trial: &str) -> String {
        format!("trials/{trial}/judge.json")
    }

    /// `picks(trial)`.
    #[must_use]
    pub fn picks(trial: &str) -> String {
        format!("trials/{trial}/picks.json")
    }

    /// `reading(trial)`.
    #[must_use]
    pub fn reading(trial: &str) -> String {
        format!("trials/{trial}/reading.json")
    }
}
