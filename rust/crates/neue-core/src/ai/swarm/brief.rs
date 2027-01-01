//! What a unit is told beside its job: what it is for. The planner names a target and says why, the person marks a part and says
//! what they want of it, and the app knows what the part lacks and what was refused of it before; a worker heard none of that,
//! and got one fixed brief whatever was asked. Each is said once here, in one order, with whose word it is.
//!
//! The person's words are the person's. What a planner wrote is a model's: its reason is one line, and it can neither give a
//! permission nor lift a gate, for both are the code's.
//!
//! The goal is of the deck's goal record ([`crate::ai::goal`]), and each of its words is said to be whose it is ([`aim`]). It is told and
//! nothing else: it neither starts a unit nor chooses its part, and how far it is, is what that record counts by its own rule.

use std::collections::BTreeMap;

use crate::ai::goal::judge;
use crate::ai::goal::record::{AI, APP, CLAUDE, Goal, GoalBook, OPEN, PERSON, Wanted};
use crate::ai::operator_words;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;

/// A reason is no longer than this.
const WHY: usize = 300;
/// The person's words on a part, whole where they are no longer than this.
const WORDS: usize = 600;
/// So many refusals are shown, the newest first.
const REFUSED: usize = 8;

/// Who marked a part where the owner did not.
const AT_THE_DESK: &str = "Claude, who works for the owner from outside the app and is not the owner,";

/// What a unit is for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct For {
    /// The deck's goal the unit serves, a line each as [`aim`] has it; none where there is none.
    pub goal: Vec<String>,
    /// The part, in words ("the matchup against Lanterns").
    pub part: String,
    /// What the planner said to work on, by its name; empty where it named nothing.
    pub target: String,
    /// Why now, as the planner said it.
    pub why: String,
    /// The person's marks on the part, each its word and what they said with it.
    pub marks: Vec<(String, String)>,
    /// What the app counted of the part: what it lacks, how often it comes up, what mistakes there cost.
    pub facts: Vec<String>,
    /// What was refused of the part before, each with why.
    pub refused: Vec<String>,
}

/// Whose words something is, before them.
fn whose(by: &str) -> &'static str {
    match by {
        PERSON => "the owner's",
        CLAUDE => "Claude's",
        APP => "the app's",
        _ => "a model's and not the owner's",
    }
}

/// The goal of the deck a unit on `part` serves, as it is told: its words, why it matters and what proves it, each said to be whose.
///
/// Only one the person asked for, or Claude for them, on this device and in the words it has now (`asked`, as
/// [`judge::next`] takes it): a goal that came by a sync tells nobody here what to work for. That holds for its words alone: a why or a
/// measure changed on another device is told, as whose that device says it is. The app's own goals are the parts themselves,
/// which a unit is told of already. Of several the one about the very part, then the oldest. What came from outside the app is left out.
#[must_use]
pub fn aim(book: &GoalBook, asked: &BTreeMap<String, String>, part: &str) -> Vec<String> {
    let about =
        |g: &Goal| part.strip_prefix(g.part.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(':'));
    let serves = |id: &String, g: &Goal| {
        let theirs = [PERSON, CLAUDE].contains(&g.by.as_str()) && asked.get(id) == Some(&g.words);
        g.state == OPEN && theirs && (g.part.is_empty() || about(g))
    };
    let open = book.goals.iter().filter(|(id, g)| serves(id, g));
    let Some((_, goal)) = open.min_by_key(|(id, g)| (g.part.is_empty(), g.made_at, *id)) else { return Vec::new() };
    let whole = if goal.by == PERSON { "The owner's goal" } else { "The goal Claude set for the owner" };
    let mut out = vec![format!("{whole}: {}", one_line::of(&goal.words, WORDS, true))];
    if !kotlin::is_blank(&goal.why) && !goal.outside.iter().any(|w| w == "why") {
        let why = one_line::of(&goal.why, WORDS, true);
        out.push(format!("Why it matters, in words that are {}: {why}", whose(&goal.why_by)));
    }
    if !goal.proves.is_empty() {
        let one = |w: &Wanted| {
            let of = if w.of.is_empty() { String::new() } else { format!(" on {}", one_line::of(&w.of, WHY, true)) };
            format!("{} of {} {}{of}", judge::has(goal, w), w.count, judge::word(&w.kind))
        };
        let all: Vec<String> = goal.proves.iter().map(one).collect();
        let by = if goal.measure_by == AI { "a model set the measure and " } else { "" };
        out.push(format!("What proves it done ({by}the app alone counts it): {}", all.join("; ")));
    }
    out
}

impl For {
    /// The section that follows a unit's job; empty where nothing is known beside it.
    #[must_use]
    pub fn words(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        let said = |label: &str, words: &str, most: usize| {
            let words = one_line::of(words, most, true);
            (!kotlin::is_blank(&words)).then(|| format!("{label}: {words}"))
        };
        out.extend(self.goal.iter().cloned());
        out.extend(said("This unit is for", &self.part, WHY));
        out.extend(said("Work on", &self.target, WHY));
        out.extend(said("Why now, in the planner's words, a model's and not the owner's", &self.why, WHY));
        for (mark, words) in &self.marks {
            let words = kotlin::trim(words);
            // What Claude put on it says so at the front of its words (B1690).
            let claudes = words.strip_prefix(kotlin::trim(operator_words::LEAD));
            let (who, words) = claudes.map_or(("The owner", words), |rest| (AT_THE_DESK, kotlin::trim(rest)));
            let words = take(words, WORDS);
            let words = if words.is_empty() {
                String::new()
            } else {
                format!(", and said: {}", one_line::of(&words, WORDS, true))
            };
            out.push(format!("{who} marked it \u{201c}{}\u{201d}{words}", kotlin::lowercase(mark)));
        }
        let list = |head: &str, lines: &[String]| {
            let lines: Vec<String> = lines.iter().map(|l| format!("- {}", one_line::of(l, WHY, true))).collect();
            (!lines.is_empty()).then(|| format!("{head}\n{}", lines.join("\n")))
        };
        out.extend(list("What the app counted:", &self.facts));
        let newest = &self.refused[..self.refused.len().min(REFUSED)];
        out.extend(list("Refused before, and refused again if it is written the same way:", newest));
        if out.is_empty() { String::new() } else { format!("\n\n## What it is for\n{}", out.join("\n")) }
    }
}
