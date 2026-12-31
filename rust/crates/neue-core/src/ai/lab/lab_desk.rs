//! `core/ai/lab/LabDesk.kt`: `desk_lab`, the operator's one door into the harness lab, never Ai's: its spec ([`spec`]) and
//! its input read as a command ([`read`]).
//!
//! Parity lane: `harness-lab`.

use super::lab_log::{ADOPT, LabEvent, REJECT, REVERT};
use super::lab_trial::{self, TrialPlan};
use super::{joined, lab_briefs, lab_judge, lab_start};
use crate::ai::take;
use crate::ai::tool_spec::{self, ToolGroup, ToolSpec, schema};
use crate::ai::tune_intensity::TuneIntensity;
use crate::json::{self, Element, Object};
use crate::kotlin;

/// `LabDesk.NAME`.
pub const NAME: &str = "desk_lab";
/// `LabDesk.STATUS`.
pub const STATUS: &str = "status";
/// `LabDesk.VARIANTS`.
pub const VARIANTS: &str = "variants";
/// `LabDesk.WRITE_VARIANT`.
pub const WRITE_VARIANT: &str = "write_variant";
/// `LabDesk.TRIALS`.
pub const TRIALS: &str = "trials";
/// `LabDesk.MAKE`.
pub const MAKE: &str = "make";
/// `LabDesk.START`.
pub const START: &str = "start";
/// `LabDesk.STOP`.
pub const STOP: &str = "stop";
/// `LabDesk.RESULTS`.
pub const RESULTS: &str = "results";
/// `LabDesk.JUDGE_NEXT`.
pub const JUDGE_NEXT: &str = "judge_next";
/// `LabDesk.JUDGE`.
pub const JUDGE: &str = "judge";
/// `LabDesk.DECIDE`.
pub const DECIDE: &str = "decide";

/// `LabDesk.OPS`.
pub const OPS: &[&str] =
    &[STATUS, VARIANTS, WRITE_VARIANT, TRIALS, MAKE, START, STOP, RESULTS, JUDGE_NEXT, JUDGE, DECIDE];

/// `LabDesk.SIDES`: what a verdict's side may be.
pub const SIDES: &[&str] = &["left", "right", "tie"];

/// `LabDesk.spec`.
#[must_use]
pub fn spec() -> ToolSpec {
    let fields = schema(|b| {
        b.enumeration("op", "What to do.", OPS, true);
        b.string("trial", "The trial's id (lower-case letters, digits and dashes).", false);
        b.string("text", "write_variant: the variant's JSON.", false);
        b.string("deck", "make: the deck's id.", false);
        b.string("connection", "make: the API connection the runs use (never a command-line app's).", false);
        b.strings("arms", "make: two variant ids, A then B.", false, None);
        b.integer("repeats", "make: pairs of runs (default 5).", false, Some(1), Some(lab_trial::MAX_REPEATS));
        b.enumeration(
            "intensity",
            "make: the write run's intensity (default quick).",
            &TuneIntensity::ENTRIES.map(TuneIntensity::id),
            false,
        );
        b.string("judge", "make: the API connection that judges blind, or empty for none.", false);
        b.enumeration(
            "brief",
            "make: what both arms are asked for (default the shipped brief).",
            lab_briefs::ALL,
            false,
        );
        b.string("focus_card", "make, textbook brief: the card taught from zero; empty lets the writer choose.", false);
        b.strings("chapters", "make: the chapter each pair writes, by title (pair k writes the k-th, cycling): a trial of the guide's real chapters. Empty: the whole brief.", false, None);
        b.enumeration(
            "start_from",
            "make: book (a read-only copy of the deck's own guide book, the default) or empty.",
            lab_start::ALL,
            false,
        );
        b.string(
            "why",
            "make: the gap it tests (docs/harness/AI-HARNESS.md). judge: your reason, a sentence or two.",
            false,
        );
        b.boolean(
            "unblind",
            "results: read the measures although your blind readings of this trial are still owed, giving them up.",
            false,
        );
        b.integer(
            "offset",
            "results, judge_next: where the next page starts, from the last page's footer.",
            false,
            Some(0),
            None,
        );
        b.integer("pair", "judge: the pair judge_next gave.", false, Some(0), None);
        b.integer(
            "ask",
            "judge: 1 or 2, as judge_next gave (each pair is asked twice, the sides swapped).",
            false,
            Some(1),
            Some(2),
        );
        b.enumeration("teaches", "judge: which teaches better.", SIDES, false);
        b.enumeration("reads", "judge: which reads better.", SIDES, false);
        b.string("variant", "decide: the variant's id.", false);
        b.enumeration("decision", "decide: adopt, reject or revert.", &[ADOPT, REJECT, REVERT], false);
        b.string("evidence", "decide: the reading's numbers and the owner's pick, in a line.", false);
    });
    ToolSpec {
        destructive: true,
        ..ToolSpec::new(
            NAME,
            "The harness lab (A/B trials of Ai's own harness on the owner's computer; docs/harness/LAB.md). op status: what runs, the day's spend against the owner's budget. variants: every variant, baseline first. write_variant: a variant from `text` (its JSON); refused if invalid. trials: every trial with its runs. make: a trial (`trial` id, `deck`, `connection`, `arms` two variant ids A then B, optional `repeats`, `intensity`, `judge`, `brief`, `focus_card`, `why`); its snapshot is taken now. start / stop: a trial's runs, one trial at a time, never beside a crew, study or campaign, and never before the owner allows trials in Settings. results: a trial's paired reading and its runs; reading them ends your blind judging of that trial, so while your readings are owed it needs unblind: true. judge_next: the next pair for you to judge blind, as two books Left and Right (offset pages it); judge: your verdict on it (`pair`, `ask`, `teaches` and `reads` each left, right or tie, `why`), kept once and never changed. decide: adopt, reject or revert a variant on a named trial (`variant`, `decision`, `trial`, `evidence`); refused without the owner's pick for it. the owner's pick and the budget are the owner's alone, in Settings.",
            fields,
            ToolGroup::App,
        )
    }
}

/// `LabDesk.Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `Status`.
    Status,
    /// `Variants`.
    Variants,
    /// `WriteVariant`: the variant's JSON.
    WriteVariant(String),
    /// `Trials`.
    Trials,
    /// `Make`: a plan already checked whole.
    Make(Box<TrialPlan>),
    /// `Start`: a trial.
    Start(String),
    /// `Stop`.
    Stop,
    /// `Results`.
    Results {
        /// The trial.
        trial: String,
        /// Read them although blind readings are owed.
        unblind: bool,
        /// Where the page starts.
        offset: i32,
    },
    /// `JudgeNext`.
    JudgeNext {
        /// The trial.
        trial: String,
        /// Where the page starts.
        offset: i32,
    },
    /// `Judge`.
    Judge {
        /// The trial.
        trial: String,
        /// The pair.
        pair: i32,
        /// 1 or 2.
        ask: i32,
        /// Which teaches better.
        teaches: String,
        /// Which reads better.
        reads: String,
        /// Why.
        why: String,
    },
    /// `Decide`.
    Decide {
        /// The trial.
        trial: String,
        /// The variant.
        variant: String,
        /// adopt, reject or revert.
        decision: String,
        /// What it rests on.
        evidence: String,
    },
}

/// The input's fields, as `read` asks for them.
struct Fields<'a>(&'a Object);

impl Fields<'_> {
    fn text(&self, key: &str) -> String {
        kotlin::trim(tool_spec::string(self.0, key).unwrap_or_default()).to_string()
    }

    fn need(&self, key: &str) -> Result<String, String> {
        Some(self.text(key)).filter(|t| !t.is_empty()).ok_or_else(|| format!("{key} is needed."))
    }

    fn or(&self, key: &str, default: &str) -> String {
        Some(self.text(key)).filter(|t| !t.is_empty()).unwrap_or_else(|| default.to_string())
    }

    /// `(input[k] as? JsonPrimitive)?.longOrNull?.toInt()`: the low 32 bits of a whole number.
    fn int(&self, key: &str) -> Option<i32> {
        let Some(Element::Primitive { content, .. }) = self.0.get(key) else { return None };
        let whole = json::decode_long(&Element::literal(content.trim_matches([' ', '\n', '\r', '\t']))).ok()?;
        let [a, b, c, d, ..] = whole.to_le_bytes();
        Some(i32::from_le_bytes([a, b, c, d]))
    }

    fn trial(&self) -> Result<String, String> {
        let id = self.need("trial")?;
        if lab_trial::is_id(&id) { Ok(id) } else { Err("trial: lower-case letters, digits and dashes.".to_string()) }
    }

    fn side(&self, key: &str) -> Result<String, String> {
        let side = self.need(key)?;
        if SIDES.contains(&side.as_str()) { Ok(side) } else { Err(format!("{key}: left, right or tie.")) }
    }

    fn offset(&self) -> i32 {
        self.int("offset").unwrap_or(0).max(0)
    }

    fn plan(&self) -> Result<TrialPlan, String> {
        let chapters = tool_spec::strings(self.0, "chapters");
        let plan = TrialPlan {
            id: self.trial()?,
            task: lab_trial::GUIDE.to_string(),
            deck_id: self.need("deck")?,
            deck_name: String::new(),
            connection: self.need("connection")?,
            model: String::new(),
            intensity: self.or("intensity", TuneIntensity::Quick.id()),
            arms: tool_spec::strings(self.0, "arms"),
            repeats: self.int("repeats").unwrap_or(5),
            created: 0,
            seed: 0,
            judge: self.text("judge"),
            brief: self.or("brief", lab_briefs::BASELINE),
            focus_card: self.text("focus_card"),
            deck_print: String::new(),
            why: self.need("why")?,
            start_from: self.or("start_from", lab_start::BOOK),
            chapters: chapters.iter().map(|c| kotlin::trim(c).to_string()).filter(|c| !c.is_empty()).collect(),
        };
        let problems = plan.problems();
        if problems.is_empty() { Ok(plan) } else { Err(problems.join(" ")) }
    }

    fn judge(&self) -> Result<Command, String> {
        let pair = self.int("pair").ok_or("pair is needed.")?;
        let ask = self.int("ask").ok_or("ask is needed.")?;
        if pair < 0 {
            return Err("pair: 0 or more.".to_string());
        }
        if !(1..=2).contains(&ask) {
            return Err("ask: 1 or 2.".to_string());
        }
        let (teaches, reads) = (self.side("teaches")?, self.side("reads")?);
        let why = take(&self.text("why"), lab_judge::WHY_MAX);
        Ok(Command::Judge { trial: self.trial()?, pair, ask, teaches, reads, why })
    }

    fn decide(&self) -> Result<Command, String> {
        let decision = self.need("decision")?;
        if ![ADOPT, REJECT, REVERT].contains(&decision.as_str()) {
            return Err("decision: adopt, reject or revert.".to_string());
        }
        Ok(Command::Decide {
            trial: self.trial()?,
            variant: self.need("variant")?,
            decision,
            evidence: self.need("evidence")?,
        })
    }
}

/// `LabDesk.read(input)`: the input as a command.
///
/// # Errors
///
/// It is not one: why, in words. A plan is checked whole before it is made.
pub fn read(input: &Object) -> Result<Command, String> {
    let f = Fields(input);
    match f.text("op").as_str() {
        STATUS => Ok(Command::Status),
        VARIANTS => Ok(Command::Variants),
        WRITE_VARIANT => f.need("text").map(Command::WriteVariant),
        TRIALS => Ok(Command::Trials),
        MAKE => f.plan().map(|p| Command::Make(Box::new(p))),
        START => f.trial().map(Command::Start),
        STOP => Ok(Command::Stop),
        RESULTS => {
            let unblind = tool_spec::bool(input, "unblind") == Some(true);
            Ok(Command::Results { trial: f.trial()?, unblind, offset: f.offset() })
        }
        JUDGE_NEXT => Ok(Command::JudgeNext { trial: f.trial()?, offset: f.offset() }),
        JUDGE => f.judge(),
        DECIDE => f.decide(),
        "" => Err(format!("op is needed: one of {}.", joined(OPS))),
        op => Err(format!("No op {op}: one of {}.", joined(OPS))),
    }
}

/// `LabDesk.BY`: who a decision written through here is by.
pub const BY: &str = "claude for kai";

/// `LabDesk.SEEN`: the log's line that Claude at the desk has read a trial's measures.
pub const SEEN: &str = "results-read";

/// `LabDesk.blindRefusal(events, trial)`: why Claude may no longer judge the trial blind, or none.
#[must_use]
pub fn blind_refusal(events: &[LabEvent], trial: &str) -> Option<String> {
    events.iter().any(|e| e.kind == SEEN && e.trial == trial).then(|| {
        format!(
            "You read trial {trial}'s measures: a verdict now would not be blind. Its books wait for the owner's pick and the API judge."
        )
    })
}

/// `LabDesk.reads(op)`: an op that only reads, under the operator's lock.
#[must_use]
pub fn reads(op: Option<&str>) -> bool {
    op.is_some_and(|op| [STATUS, VARIANTS, TRIALS, RESULTS, JUDGE_NEXT].contains(&op))
}
