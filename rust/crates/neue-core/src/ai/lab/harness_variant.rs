//! `core/ai/lab/HarnessVariant.kt`: one arm of a trial, as data: what differs from the shipped harness, every default the
//! harness as it ships ([`HarnessVariant`]), its file read and written ([`read`], [`write`]), and why one may not be used
//! ([`problems`]).
//!
//! Parity lane: `harness-lab`.

use std::sync::LazyLock;

use super::{distinct, joined, lab_budget, lab_prompt, lab_tools, lab_wire};
use crate::ai::tune_intensity::TuneIntensity;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;

kotlinx_class! {
    /// `HarnessVariant`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HarnessVariant {
        /// Its id; [`BASELINE`] is the shipped harness.
        "id" => pub id: String = BASELINE.to_string(),
        /// What it changes, in a line, and the problem it names.
        "note" => pub note: String = String::new(),
        /// The gap it tests; empty for the baseline.
        "gap" => pub gap: String = String::new(),
        /// Edits of the shipped system prompt, applied in order.
        "prompt" => pub prompt: Vec<PromptEdit> = Vec::new(),
        /// Skills whose whole text is written into the system prompt.
        "skillsInPrompt" => pub skills_in_prompt: Vec<String> = Vec::new(),
        /// Edits of skills' words.
        "skills" => pub skills: Vec<SkillEdit> = Vec::new(),
        /// The tools offered.
        "tools" => pub tools: ToolEdits = ToolEdits::default(),
        /// The loop's numbers and the lab's behaviours.
        "loop" => pub run: LoopOptions = LoopOptions::default(),
        /// Words added after the shipped first message.
        "brief" => pub brief: Option<String> = None,
    }
}

impl Default for HarnessVariant {
    fn default() -> Self {
        Self {
            id: BASELINE.to_string(),
            note: String::new(),
            gap: String::new(),
            prompt: Vec::new(),
            skills_in_prompt: Vec::new(),
            skills: Vec::new(),
            tools: ToolEdits::default(),
            run: LoopOptions::default(),
            brief: None,
        }
    }
}

impl HarnessVariant {
    /// `isBaseline`: it changes nothing, whatever it is called.
    #[must_use]
    pub fn is_baseline(&self) -> bool {
        let shipped = Self { id: self.id.clone(), note: self.note.clone(), gap: self.gap.clone(), ..Self::default() };
        kotlinx::Typed::same(self, &shipped)
    }
}

/// `HarnessVariant.BASELINE`.
pub const BASELINE: &str = "baseline";
/// `HarnessVariant.MAX_CHARS`: the longest variant file read.
pub const MAX_CHARS: usize = 200_000;

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z0-9][a-z0-9-]{0,39}", false));

/// `HarnessVariant.json`: a field this build does not know is refused, never ignored.
const JSON: Config = Config { pretty_print: true, explicit_nulls: false, ..Config::DEFAULT };

/// `HarnessVariant.read(text)`.
///
/// # Errors
///
/// It is too long, or does not read whole: an arm must mean what it says.
pub fn read(text: &str) -> Result<HarnessVariant, Failure> {
    if kotlin::length(text) > MAX_CHARS {
        return Err(Failure::new(format!("A variant is at most {MAX_CHARS} characters.")));
    }
    kotlinx::decode(text, &JSON)
}

/// `HarnessVariant.write(v)`.
///
/// # Errors
///
/// A number of its loop is not finite, which JSON cannot hold.
pub fn write(v: &HarnessVariant) -> Result<String, Failure> {
    kotlinx::encode(v, &JSON)
}

kotlinx_class! {
    /// `PromptEdit`: one edit of the shipped system prompt.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PromptEdit {
        /// What it does, one of [`OPS`].
        "op" => pub op: String,
        /// The section it edits, or adds after.
        "section" => pub section: String = String::new(),
        /// An added section's heading.
        "heading" => pub heading: String = String::new(),
        /// The new words.
        "text" => pub text: String = String::new(),
        /// The words replaced.
        "old" => pub old: String = String::new(),
    }
}

/// `PromptEdit.REPLACE_SECTION`.
pub const REPLACE_SECTION: &str = "replace_section";
/// `PromptEdit.REMOVE_SECTION`.
pub const REMOVE_SECTION: &str = "remove_section";
/// `PromptEdit.ADD_SECTION`.
pub const ADD_SECTION: &str = "add_section";
/// `PromptEdit.REPLACE_TEXT`.
pub const REPLACE_TEXT: &str = "replace_text";
/// `PromptEdit.APPEND`.
pub const APPEND: &str = "append";
/// `PromptEdit.OPS`.
pub const OPS: &[&str] = &[REPLACE_SECTION, REMOVE_SECTION, ADD_SECTION, REPLACE_TEXT, APPEND];

kotlinx_class! {
    /// `SkillEdit`: a skill's words changed: the whole text, or old words for new.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SkillEdit {
        /// The skill.
        "name" => pub name: String,
        /// Its whole text.
        "text" => pub text: Option<String> = None,
        /// The words replaced.
        "old" => pub old: String = String::new(),
        /// The words in their place.
        "new" => pub new: String = String::new(),
    }
}

kotlinx_class! {
    /// `ToolEdits`: the offered tools.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct ToolEdits {
        /// These alone; none for the shipped mode's own list.
        "only" => pub only: Option<Vec<String>> = None,
        /// Less these.
        "remove" => pub remove: Vec<String> = Vec::new(),
        /// Plus these.
        "add" => pub add: Vec<String> = Vec::new(),
        /// A tool's description in other words.
        "describe" => pub describe: Map<String, String> = Map::default(),
    }
}

kotlinx_class! {
    /// `LoopOptions`: the loop's numbers and the lab's named behaviours; none and false are the shipped harness.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct LoopOptions {
        /// The most rounds.
        "maxSteps" => pub max_steps: Option<i32> = None,
        /// Any one tool result's characters.
        "resultCap" => pub result_cap: Option<i32> = None,
        /// The share of the window past which old tool results are shortened.
        "pruneAt" => pub prune_at: Option<f64> = None,
        /// How many newest turns pruning leaves whole.
        "pruneKeep" => pub prune_keep: Option<i32> = None,
        /// The characters an old tool result is cut to.
        "pruneTo" => pub prune_to: Option<i32> = None,
        /// The model's effort.
        "effort" => pub effort: Option<String> = None,
        /// The intensity the run is told and sized by.
        "intensity" => pub intensity: Option<String> = None,
        /// The share of the window the guide's notes may take.
        "notesShare" => pub notes_share: Option<f64> = None,
        /// H3: a chapter written is kept in the history as a line.
        "clear_written" => pub clear_written: bool = false,
        /// H5: a chapter keeps the sections that pass.
        "partial_chapters" => pub partial_chapters: bool = false,
        /// H6: the app's own checklist is handed back once.
        "verify" => pub verify: bool = false,
        /// H7: the deck's facts are in the first message.
        "facts_up_front" => pub facts_up_front: bool = false,
        /// H13: in this many last rounds, the rounds left are said; 0 is off.
        "steps_left" => pub steps_left: i32 = 0,
    }
}

/// `LoopOptions.CLEAR_AFTER`.
pub const CLEAR_AFTER: usize = 4;
/// `LoopOptions.STEPS_LEFT_MAX`: the most rounds `steps_left` may count down.
pub const STEPS_LEFT_MAX: i32 = 10;

/// `HarnessVariant.problems(sections, skills, shippedTools)`: why a variant may not be used, in words; empty when it may.
#[must_use]
pub fn problems(v: &HarnessVariant, sections: &[String], skills: &[String], shipped_tools: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if !ID.matches(&v.id) {
        out.push("id: lower-case letters, digits and dashes, at most 40, starting with a letter or digit.".to_string());
    }
    if v.id == BASELINE && !v.is_baseline() {
        out.push("\"baseline\" is the shipped harness: a variant that changes anything needs its own id.".to_string());
    }
    if v.id != BASELINE && kotlin::is_blank(&v.note) {
        out.push("note: say what it changes and the problem it names (AUTONOMY A8).".to_string());
    }
    if !(0..=STEPS_LEFT_MAX).contains(&v.run.steps_left) {
        out.push(format!("loop.steps_left: 0 (off) to {STEPS_LEFT_MAX}."));
    }
    for (i, stored) in v.prompt.iter().enumerate() {
        edit_problems(&mut out, i, &lab_prompt::resolve(stored, sections), sections);
    }
    let named = v.skills_in_prompt.iter().chain(v.skills.iter().map(|s| &s.name)).map(String::as_str);
    let unknown = distinct(named.filter(|n| !skills.iter().any(|s| s == n)));
    out.extend(unknown.iter().map(|n| format!("No skill \"{n}\".")));
    for (i, s) in v.skills.iter().enumerate() {
        if s.text.is_none() && s.old.is_empty() {
            out.push(format!("skills[{i}]: give text (the whole skill) or old and new."));
        }
    }
    tool_problems(&mut out, &v.tools, shipped_tools);
    loop_problems(&mut out, &v.run);
    out
}

fn edit_problems(out: &mut Vec<String>, i: usize, e: &PromptEdit, sections: &[String]) {
    let at = format!("prompt[{i}]");
    if !OPS.contains(&e.op.as_str()) {
        out.push(format!("{at}: op is one of {}.", joined(OPS)));
    }
    let written = sections.iter().filter(|s| **s == e.section).count();
    match e.op.as_str() {
        REPLACE_SECTION | REMOVE_SECTION => {
            if written == 0 {
                let all: Vec<String> = sections.iter().map(|s| format!("\"{s}\"")).collect();
                out.push(format!(
                    "{at}: no section \"{}\" in the shipped prompt (its sections: {}).",
                    e.section,
                    joined(&all)
                ));
            }
            if written > 1 {
                out.push(format!("{at}: \"{}\" is a heading {written} times: name a heading written once.", e.section));
            }
        }
        ADD_SECTION => {
            if kotlin::is_blank(&e.heading) {
                out.push(format!("{at}: add_section needs a heading."));
            }
            if !e.section.is_empty() && written != 1 {
                out.push(format!("{at}: add after \"{}\", a heading written once.", e.section));
            }
        }
        REPLACE_TEXT if e.old.is_empty() => {
            out.push(format!("{at}: replace_text needs old, the words as written."));
        }
        _ => {}
    }
}

fn tool_problems(out: &mut Vec<String>, tools: &ToolEdits, shipped: &[String]) {
    let answered = lab_tools::answered();
    let only = || tools.only.iter().flatten().chain(&tools.add);
    let named = only().chain(&tools.remove).chain(tools.describe.0.iter().map(|(name, _)| name)).map(String::as_str);
    let unknown = distinct(named.filter(|n| !answered.contains(n) && !shipped.iter().any(|s| s == n)));
    out.extend(unknown.iter().map(|n| format!("tools: no tool \"{n}\" in this harness.")));
    // Never wider than a lab run answers (A5): a tool the lab does not answer is offered only as the shipped mode offers it.
    let mut sorted = answered.clone();
    sorted.sort_unstable();
    for n in distinct(only().map(String::as_str).filter(|n| !answered.contains(n))) {
        out.push(format!("tools: \"{n}\" is not answered in a lab run; a variant offers only {}.", joined(&sorted)));
    }
}

fn loop_problems(out: &mut Vec<String>, run: &LoopOptions) {
    if run.max_steps.is_some_and(|n| !(1..=lab_budget::MAX_ROUNDS).contains(&n)) {
        out.push(format!("loop.maxSteps: 1 to {}.", lab_budget::MAX_ROUNDS));
    }
    if run.result_cap.is_some_and(|n| !(1_000..=64_000).contains(&n)) {
        out.push("loop.resultCap: 1,000 to 64,000 characters.".to_string());
    }
    if run.prune_at.is_some_and(|x| !(0.3..=0.95).contains(&x)) {
        out.push("loop.pruneAt: 0.3 to 0.95.".to_string());
    }
    if run.prune_keep.is_some_and(|n| !(2..=40).contains(&n)) {
        out.push("loop.pruneKeep: 2 to 40 turns.".to_string());
    }
    if run.prune_to.is_some_and(|n| !(200..=8_000).contains(&n)) {
        out.push("loop.pruneTo: 200 to 8,000 characters.".to_string());
    }
    if run.notes_share.is_some_and(|x| x <= 0.0 || x > 0.5) {
        out.push("loop.notesShare: above 0 and at most 0.5.".to_string());
    }
    if run.intensity.as_ref().is_some_and(|id| !TuneIntensity::ENTRIES.iter().any(|t| t.id() == id)) {
        out.push(format!("loop.intensity: one of {}.", joined(&TuneIntensity::ENTRIES.map(TuneIntensity::id))));
    }
    let efforts: Vec<&str> =
        distinct(lab_tools::efforts().iter().copied().chain(lab_wire::DEEPSEEK_EFFORTS.iter().copied()));
    if run.effort.as_ref().is_some_and(|e| !efforts.contains(&e.as_str())) {
        out.push(format!("loop.effort: one of {}.", joined(&efforts)));
    }
}
