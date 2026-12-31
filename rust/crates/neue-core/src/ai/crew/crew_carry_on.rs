//! `core/ai/crew/CrewCarryOn.kt`: a crew that keeps going until its work is done, not until its root says so. The
//! supervisor cues the root on while its plan or the profile's parts have something open, or when it ran out of rounds;
//! never past the person's Stop, an error or the budget, and never for ever.
//!
//! Parity lane: `crew-words`.

use super::run_profile::RunProfile;
use crate::ai::distinct_by;
use crate::kotlin;

/// `CrewCarryOn.BY`: the author of the supervisor's cue, never the person.
pub const BY: &str = "app:crew";
/// `CrewCarryOn.LEAD`: at the front of the cue.
pub const LEAD: &str = "The app (the crew's supervisor): ";
/// `CrewCarryOn.NO_CHANGE`: this many cues in a row that changed nothing end the run.
pub const NO_CHANGE: i32 = 3;
/// `CrewCarryOn.CUES_MAX`: cues a run.
pub const CUES_MAX: i32 = 40;
/// `CrewCarryOn.DONE`.
pub const DONE: &str = "its work is done: every part and item of its plan is marked done";
/// `CrewCarryOn.STOPPED`.
pub const STOPPED: &str = "the person stopped it";
/// `CrewCarryOn.WAIT_MS`: how long an unattended run waits for a provider that is busy, limited or out of reach before its root is
/// cued again, as a campaign waits.
pub const WAIT_MS: u64 = 20 * 60_000;
/// `CrewCarryOn.WAITS_MOST`: how many such waits in a row, with no answer between them, end the run: a day of them.
pub const WAITS_MOST: u32 = 72;
/// `CrewCarryOn.SILENT`.
pub const SILENT: &str = "its provider did not answer for a day";
/// `CrewCarryOn.UNREACHED`.
pub const UNREACHED: &str = "its connection was removed while it waited for the provider";

/// It was begun, and the app closed before its conversation had a word.
pub const UNSAID: &str = "the app closed before it was asked for anything";

/// `CrewCarryOn.WAITED`: what the root is cued with after such a wait. It is none of the cues that are counted.
#[must_use]
pub fn waited() -> String {
    lead("The provider was busy or could not be reached, and your swarm waited for it: carry on where you were.")
}

/// `CrewCarryOn.waits(at)`: what the panel says while it waits, `at` the time of day it asks again.
#[must_use]
pub fn waits(at: &str) -> String {
    format!("The provider is busy or could not be reached. It is asked again at {at}.")
}

/// `CrewCarryOn.waitsOut(…)`: whether a root's failed answer is waited out: in a run that uses its whole budget unattended, while
/// that lasts, where what went wrong `passes` by itself.
#[must_use]
pub fn waits_out(profile: &RunProfile, passes: bool, stopped: bool, budget_left: bool) -> bool {
    passes && !stopped && budget_left && !profile.asks_near_end()
}

/// `CrewCarryOn.FAILED`.
pub const FAILED: &str = "its answer ended in an error";
/// The same, where the error was that nothing is left to pay with: another night will end so too until somebody fills it.
pub const EMPTY: &str = "the account of its connection has no credit left";
/// And where the provider takes the key no more.
pub const LOCKED_OUT: &str = "its connection refused its key";
/// `CrewCarryOn.SPENT`.
pub const SPENT: &str = "its budget is spent";

/// `Memo`: what the supervisor remembers of a run's cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memo {
    /// How many.
    pub cues: i32,
    /// How many in a row changed nothing.
    pub unchanged: i32,
    /// The most work counted.
    pub changes: i64,
}

impl Default for Memo {
    fn default() -> Self {
        Self { cues: 0, unchanged: 0, changes: -1 }
    }
}

/// `Next`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// `Next.End(why, reason)`: let the run end.
    End {
        /// Why it ended short, when it did.
        why: Option<String>,
        /// Why it ended, always, as the log keeps it.
        reason: String,
    },
    /// `Next.Cue(words, memo)`: cue the root again.
    Cue {
        /// With these words.
        words: String,
        /// What is remembered.
        memo: Memo,
    },
}

/// How a root's answer ended, and what there is to go on with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Ended {
    /// It ran out of rounds.
    pub out_of_steps: bool,
    /// The budget is not spent.
    pub budget_left: bool,
    /// The person stopped it.
    pub stopped: bool,
    /// It ended in an error.
    pub failed: bool,
}

/// `CrewCarryOn.next(parts, plan, …, changes, memo, writes, timed)`: what follows a root's answer. `writes`: whether the crew may write at
/// all; one that only looks has done what it marks done. `timed`: whether it is to use its budget: not a
/// lesson's own crew, which has none, nor one started for a question that may only look; those are over with their answer.
#[must_use]
pub fn next(
    parts: &[String],
    plan: &[String],
    ended: Ended,
    changes: i64,
    memo: Memo,
    (writes, timed): (bool, bool),
) -> Next {
    let end = |reason: &str| Next::End { why: None, reason: reason.to_string() };
    let short = |why: String| Next::End { why: Some(why.clone()), reason: why };
    if ended.stopped {
        return end(STOPPED);
    }
    if ended.failed {
        return end(FAILED);
    }
    if !ended.budget_left {
        return end(SPENT);
    }
    let still = open(parts, plan);
    let planned = plan.iter().any(|item| !body(item).is_empty());
    if !ended.out_of_steps && still.is_empty() && (!timed || planned && (changes > 0 || !writes)) {
        return end(DONE);
    }
    // A strict rise over the last cue: an undo and a write back again are no change.
    let unchanged = if changes <= memo.changes { memo.unchanged.wrapping_add(1) } else { 0 };
    if unchanged >= NO_CHANGE {
        return short(unmoved(ended.out_of_steps));
    }
    if memo.cues >= CUES_MAX {
        return short(cued_out());
    }
    let todo = still.iter().take(3).map(String::as_str).collect::<Vec<_>>().join("; ");
    let words = if ended.out_of_steps {
        let open = if still.is_empty() { String::new() } else { format!(" Still open: {todo}.") };
        format!("You ran out of rounds mid-work and the swarm's budget is not spent: carry on where you were.{open}")
    } else if still.is_empty() && !planned {
        "You have no plan, and the swarm's budget is not spent: set out what there is to do with todo_write, carry on, and mark each item [x] once it is done."
            .to_string()
    } else if still.is_empty() {
        "Your plan is marked done, and nothing was written. Write what was found where it belongs, or set out what is still to do with todo_write, and carry on."
            .to_string()
    } else {
        format!(
            "Not done yet \u{2014} still open: {todo}. Carry on, and mark each part [x] in your plan (todo_write), in its own words, once it is done."
        )
    };
    Next::Cue {
        words: lead(&words),
        memo: Memo { cues: memo.cues.wrapping_add(1), unchanged, changes: memo.changes.max(changes) },
    }
}

/// Why a run whose cues brought nothing was ended, by whether its last answer ran out of rounds.
fn unmoved(out_of_steps: bool) -> String {
    let rounds = if out_of_steps { " (out of rounds)" } else { "" };
    format!("the supervisor stopped cueing: {NO_CHANGE} cues in a row changed nothing{rounds}")
}

/// Why a run that had all its cues was ended.
fn cued_out() -> String {
    format!("the supervisor stopped cueing after {CUES_MAX} cues")
}

/// Whether `why` is one of the two reasons [`next`] itself gives for ending a run short.
#[must_use]
pub(crate) fn is_short(why: &str) -> bool {
    [unmoved(false), unmoved(true), cued_out()].iter().any(|own| own == why)
}

/// `CrewCarryOn.open(parts, plan)`: the parts not marked done in the plan, then the plan's own open items, each once.
#[must_use]
pub fn open(parts: &[String], plan: &[String]) -> Vec<String> {
    let own = || parts.iter().map(|p| kotlin::trim(p)).filter(|p| !p.is_empty());
    let keys: Vec<String> = own().map(key).collect();
    // An item is one part's: the one it says the most of, so "Siding - going second" is not "Siding" where both are parts.
    let of = |item: String| {
        let fits = |part: &&String| item.strip_prefix(part.as_str()).is_some_and(|came| came.is_empty() || opens(came));
        keys.iter().filter(fits).max_by_key(|part| part.len())
    };
    let marked: Vec<&String> = plan.iter().filter(|i| done(i)).filter_map(|i| of(key(body(i)))).collect();
    let parts = own().filter(|p| !marked.contains(&&key(p)));
    let plan = plan.iter().filter(|i| !done(i)).map(|i| body(i)).filter(|i| !i.is_empty());
    distinct_by(parts.chain(plan).map(str::to_string), |i| kotlin::lowercase(i))
}

/// `CrewCarryOn.seed(parts)`: the plan a run begins with when its profile has parts.
#[must_use]
pub fn seed(parts: &[String]) -> Vec<String> {
    parts.iter().map(|p| kotlin::trim(p)).filter(|p| !p.is_empty()).map(|p| format!("[ ] {p}")).collect()
}

/// What an item or a part says, however it is written: its case, its number ("2. ") and its closing stop aside. An item is a
/// part's own when it says the same, alone or with what came of it after a dash or in brackets, and never when it only holds
/// the part's words: "[x] Read the siding notes" ended a crew whose part "Siding" was never begun (B417).
fn key(words: &str) -> String {
    let said = kotlin::lowercase(kotlin::trim(&words.replace('*', "")));
    let rest = said.trim_start_matches(|c: char| c.is_ascii_digit());
    let after = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")).filter(|_| rest.len() < said.len());
    let bare = after.map_or(said.as_str(), kotlin::trim);
    let bare = kotlin::trim(bare.trim_end_matches(['.', ':', ';', ',']));
    if bare.is_empty() { said } else { bare.to_string() }
}

/// Whether `came` is what came of a part, said after it.
fn opens(came: &str) -> bool {
    [" \u{2014} ", " \u{2013} ", " - ", " ("].iter().any(|tail| came.starts_with(tail))
}

fn done(item: &str) -> bool {
    let item = kotlin::trim_start(item);
    item.starts_with("[x]") || item.starts_with("[X]")
}

fn body(item: &str) -> &str {
    let marks = ["[ ]", "[>]", "[x]", "[X]"];
    kotlin::trim(marks.iter().fold(kotlin::trim(item), |left, mark| left.strip_prefix(mark).unwrap_or(left)))
}

/// Said in the conversation whose answer was ended because its budget was spent ([`crate::ai::agent_loop::Spent`]).
#[must_use]
pub fn ended_there() -> String {
    lead(
        "This run may spend no more, and the answer went on asking for tools, so it was ended there. What was done and written stays.",
    )
}

/// `CrewCarryOn.lead(words)`: led by [`LEAD`], once.
#[must_use]
pub fn lead(words: &str) -> String {
    if words.starts_with(LEAD) { words.to_string() } else { format!("{LEAD}{words}") }
}
