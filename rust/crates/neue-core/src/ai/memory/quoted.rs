//! Words of a past conversation given to another: whether they are to be read as read from outside the app. By the passage, for most
//! conversations look something up sooner or later: what a tool brought in, and what anybody but the person said after the first
//! such read. No Kotlin has it. Its tests: `neue-core/tests/quoted.rs`.

use crate::ai::chat::{AiSession, Part};
use crate::ai::check::fact_check;
use crate::ai::crew::{schedules, taint};

use super::reflection::REPORTS;

/// What is given of a conversation: where it stands there, and whose it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Passage {
    /// The turn.
    pub turn: usize,
    /// The part of it.
    pub part: usize,
    /// The tool whose answer it is; empty for what was said.
    pub tool: String,
    /// The person's own words.
    pub theirs: bool,
}

/// What this device knows of what a conversation read: `whole` where it saw all of it, and its `sources` ([`taint::source`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// Begun here, and never come from another device.
    pub whole: bool,
    /// What it read.
    pub sources: Vec<String>,
}

/// What may give words from outside and may not, beside a helper's report and what Ai knows: a past conversation's, a world's, what a program
/// printed, and a duel's. Only the record knows which it was.
const UNSURE: [&str; 10] = [
    "session_search",
    "world_run",
    "world_read",
    "world_state",
    "world_app",
    "world_open",
    "duel_log",
    "duel_state",
    "duel_act",
    "duel_records",
];

/// Whether any of `passages` of `session` is to be read as read from outside the app.
#[must_use]
pub fn is_outside(session: &AiSession, passages: &[Passage], record: &Record) -> bool {
    let Some(from) = from(session, record) else { return false };
    let brought =
        |tool: &str| taint::reads_outside(tool) || record.sources.iter().any(|s| s.split(' ').next() == Some(tool));
    passages.iter().filter(|p| !p.theirs).any(|p| match p.tool.as_str() {
        "" => (p.turn, p.part) >= from,
        tool => brought(tool) || from == WHOLE || !record.whole && is_unsure(tool) && (p.turn, p.part) >= from,
    })
}

const WHOLE: (usize, usize) = (0, 0);

fn is_unsure(tool: &str) -> bool {
    REPORTS.contains(&tool) || taint::KNOWLEDGE_READS.contains(&tool) || UNSURE.contains(&tool)
}

/// The turn and part from which on `session` holds something from outside; none where it holds nothing. All of it where nobody can say
/// where it came in: with what it was told at its beginning, or with a helper's report.
fn from(session: &AiSession, record: &Record) -> Option<(usize, usize)> {
    if schedules::is_run(session) || !record.whole && session.carried_from.is_some() {
        return Some(WHOLE);
    }
    let (mut first, mut named) = (None, vec![false; record.sources.len()]);
    for (turn, t) in session.turns.iter().enumerate() {
        for (part, p) in t.parts.iter().enumerate() {
            let reads = match p {
                Part::ToolUse(call) => {
                    let own = taint::add(&[], &[taint::source(&call.name, &call.input)]);
                    let kept = names(&mut named, &record.sources, |s| own.iter().any(|own| own == s));
                    kept || taint::reads_outside(&call.name) || !record.whole && is_unsure(&call.name)
                }
                // A command-line app's own, or one of the app's that it called: what it was asked is not kept.
                Part::Activity(seen) => {
                    let ours = seen.name.strip_prefix(taint::OURS);
                    let tool = ours.unwrap_or(&seen.name);
                    let led = format!("{}: {tool} ", taint::PROVIDER_WEB);
                    let kept = names(&mut named, &record.sources, |s| match ours {
                        Some(_) => s.split(' ').next() == Some(tool),
                        None => format!("{s} ").starts_with(&led),
                    });
                    let unsure = !record.whole && is_unsure(tool);
                    kept || unsure || ours.map_or_else(|| taint::provider_reads(tool), taint::reads_outside)
                }
                Part::Context(said) => !record.whole && said.text.starts_with(fact_check::CORRECTS),
                _ => false,
            };
            if reads && first.is_none() {
                first = Some((turn, part));
            }
        }
    }
    if named.contains(&false) { Some(WHOLE) } else { first }
}

/// Marks each of `sources` that `is` the one in hand; whether there was any.
fn names(named: &mut [bool], sources: &[String], is: impl Fn(&str) -> bool) -> bool {
    let mut any = false;
    for (named, source) in named.iter_mut().zip(sources) {
        if is(source) {
            (*named, any) = (true, true);
        }
    }
    any
}

/// The most of what was found that is looked through for an answer.
const LOOKED: usize = 400;

/// Which of `found`, the best first, an answer with room for `limit` gives, by where they stand; and how many are left out of it for they came
/// from `outside`, which whoever `asks` for those too is given in their places.
#[must_use]
pub fn given<T>(found: &[T], limit: usize, asks: bool, outside: &dyn Fn(&T) -> bool) -> (Vec<usize>, usize) {
    if asks {
        return ((0..found.len().min(limit)).collect(), 0);
    }
    let (mut given, mut left) = (Vec::new(), 0);
    for (at, one) in found.iter().enumerate().take(LOOKED) {
        if given.len() == limit {
            break;
        }
        if outside(one) { left += 1 } else { given.push(at) }
    }
    (given, left)
}

/// What is said of `left` of them: how many they are and never what they say. Empty for none.
#[must_use]
pub fn left_out(left: usize, more: bool) -> String {
    let more = if more { "more " } else { "" };
    match left {
        0 => String::new(),
        1 => format!(
            "1 {more}passage comes from a page read outside the app. Ask again with `outside: true` to read it."
        ),
        n => format!(
            "{n} {more}passages come from pages read outside the app. Ask again with `outside: true` to read them."
        ),
    }
}
