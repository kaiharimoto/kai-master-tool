//! `core/ai/swarm/Failover.kt`: which step of a role's order a new unit starts on and when a connection is out; the handover
//! brief a moved unit goes on from, built by code from what it saved; the advisor's backlog; the daily line, which only
//! warns; and what a launch does with each unit the log leaves running.
//!
//! Parity lane: `swarm-campaign`.

use super::campaign::{Campaign, RUNNING, RouteStep};
use super::campaign_log::{CampaignEntry, CampaignView, UNIT_RUNNING, UnitView, kinds};
use super::keep::draft::{self, AWAITING_KEEPER, Draft, HELD, WAITING};
use crate::ai::blind_work;
use crate::ai::web::untrusted;
use crate::ai::{double_to_long, long_to_double, take};
use crate::kotlin;

/// `Failover.PATIENCE_MS`: how long a limit is waited out before the lane moves on.
pub const PATIENCE_MS: i64 = 20 * 60_000;

/// `Failover.Out`: why a connection is out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// `LIMIT`.
    Limit,
    /// `SPENT`.
    Spent,
    /// `KEY`.
    Key,
    /// `PERSON`.
    Person,
    /// `REFUSED`.
    Refused,
}

impl Out {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Limit => "LIMIT",
            Self::Spent => "SPENT",
            Self::Key => "KEY",
            Self::Person => "PERSON",
            Self::Refused => "REFUSED",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Limit => "its limit was waited out past 20 minutes",
            Self::Spent => "its budget reads spent",
            Self::Key => "its key was refused",
            Self::Person => "you moved the order",
            Self::Refused => "it refused what a unit asks of it",
        }
    }

    /// `lasts`: whether only the person can end it: waiting mends neither a key nor an empty account.
    #[must_use]
    pub fn lasts(self) -> bool {
        matches!(self, Self::Key | Self::Spent)
    }
}

/// `Failover.waits(out)`: what a campaign's log says, once a cycle, of units that wait for the connections `out`, by their names.
#[must_use]
pub fn waits(out: &[(String, Out)]) -> String {
    format!("units wait for a connection that is out: {}", each(out))
}

/// `Failover.nobody(refused, out)`: why a unit is given up: `refused` would not do it, and each other one is `out` until the person
/// sees to it.
#[must_use]
pub fn nobody(refused: &[String], out: &[(String, Out)]) -> String {
    format!("{NOBODY}. {} refused it; {}", refused.join(" and "), each(out))
}

/// How a unit's end begins that was given up so.
const NOBODY: &str = "failed: no connection can do it now";

/// `Failover.gaveUp(why)`: whether a unit that ended with `why` was given up for want of a connection: that says nothing of its
/// part, though it may have been paid for.
#[must_use]
pub fn gave_up(why: &str) -> bool {
    why.starts_with(NOBODY)
}

/// `Failover.stands(out)`: whether waiting alone brings none of `out`, every connection a campaign has, back to its work: one of
/// them needs the person.
#[must_use]
pub fn stands(out: &[Out]) -> bool {
    out.iter().any(|o| o.lasts()) && out.iter().all(|o| o.lasts() || *o == Out::Refused)
}

/// `Failover.standsNote(campaign, out)`: what the person is told of `campaign` then, once a cycle.
#[must_use]
pub fn stands_note(campaign: &str, out: &[(String, Out)]) -> String {
    let each = each(out);
    format!(
        "{campaign} stands still, since no connection can do its work now: {each}. It goes on by itself once one can."
    )
}

fn each(out: &[(String, Out)]) -> String {
    out.iter().map(|(name, why)| format!("{name}, {}", why.words())).collect::<Vec<_>>().join("; ")
}

/// `Failover.out(waitedMs, spent, keyRefused, person)`.
#[must_use]
pub fn out(waited_ms: i64, spent: bool, key_refused: bool, person: bool) -> Option<Out> {
    if person {
        Some(Out::Person)
    } else if key_refused {
        Some(Out::Key)
    } else if spent {
        Some(Out::Spent)
    } else {
        (waited_ms >= PATIENCE_MS).then_some(Out::Limit)
    }
}

/// `Failover.Conn`: one of this desk's connections as the order weighs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conn {
    /// Its id.
    pub id: String,
    /// Its provider.
    pub provider: String,
    /// Its model.
    pub model: String,
}

/// `Failover.Choice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// `On`: start there.
    On {
        /// The step's place in the order.
        index: usize,
        /// The step.
        step: RouteStep,
        /// Its connection, on the step's model when it pins one.
        conn: Conn,
        /// What was passed over, and why.
        skipped: Vec<String>,
    },
    /// `Wait`: no step can run it now.
    Wait {
        /// Why.
        why: &'static str,
        /// What was passed over, and why.
        skipped: Vec<String>,
    },
}

/// `Failover.choose(order, connections, out, blind, allows)`: the first step a unit can start on, always read from the top:
/// set up here, not out, allowed what the unit needs, and never Codex for blind work.
#[must_use]
pub fn choose(
    order: &[RouteStep],
    connections: &[Conn],
    out: &[String],
    blind: bool,
    allows: &dyn Fn(&Conn) -> bool,
) -> Choice {
    let mut skipped = Vec::new();
    for (index, step) in order.iter().enumerate() {
        let n = index + 1;
        let Some(c) = connections.iter().find(|c| c.id == step.connection) else {
            skipped.push(format!("step {n}: its connection is not set up on this desk"));
            continue;
        };
        if out.contains(&c.id) {
            skipped.push(format!("step {n}: {} is out", c.id));
        } else if blind && blind_work::refusal(Some(&c.provider), "x").is_some() {
            skipped.push(format!("step {n}: blind work never runs on Codex"));
        } else if !allows(c) {
            skipped.push(format!("step {n}: its ceiling does not allow what the unit needs"));
        } else {
            let model = if kotlin::is_blank(&step.model) { &c.model } else { &step.model }.clone();
            return Choice::On { index, step: step.clone(), conn: Conn { model, ..c.clone() }, skipped };
        }
    }
    let why = if order.is_empty() {
        "no failover order is set for this role"
    } else {
        "every step of the order is out or not allowed"
    };
    Choice::Wait { why, skipped }
}

/// `Handover.brief(unitBrief, drafts, required, from, why)`: from durable state alone: no transcript, and no summary by the
/// model before. A saved title is a model's words, so one line each inside the envelope.
#[must_use]
pub fn handover_brief(unit_brief: &str, drafts: &[Draft], required: &str, from: &str, why: &str) -> String {
    let mut out = format!(
        "{}\n\n## Taken over\nThis unit began on another connection ({from}) and moved here because {why}. Go on from what it saved; nothing else of its work exists.\n",
        kotlin::trim(unit_brief)
    );
    let lines: Vec<String> = drafts
        .iter()
        .flat_map(|d| d.ops.iter().map(move |op| (d, op)))
        .map(|(d, op)| {
            let title = draft::play(Some(&op.after)).map(|p| p.title).unwrap_or_default();
            let ran: Vec<String> = d
                .runs
                .iter()
                .filter(|r| r.key == op.id)
                .map(|r| format!("{} {}", r.kind, if r.ok { "passed" } else { "failed" }))
                .collect();
            let runs = if ran.is_empty() { "not checked".to_string() } else { ran.join(", ") };
            format!("- {}: {} — {runs}", op.id, take(&title.replace(['\n', '\r'], " "), 120))
        })
        .collect();
    if lines.is_empty() {
        out.push_str("It saved no drafts.\n");
    } else {
        out.push_str("\n### Drafts it saved\n");
        out.push_str(&untrusted::wrap("the drafts this unit saved", &lines.join("\n")));
        out.push('\n');
    }
    if !kotlin::is_blank(required) {
        out.push_str(&format!("\n### Still required\n{}\n", kotlin::trim(required)));
    }
    out
}

/// `Backlog.waiting(drafts)`: drafts waiting for a keeper.
#[must_use]
pub fn waiting(drafts: &[Draft]) -> usize {
    drafts.iter().filter(|d| d.state == WAITING || d.state == AWAITING_KEEPER).count()
}

/// `Backlog.writingAllowed(waiting, campaign)`: nothing is ever kept by time or by count, so writing waits.
#[must_use]
pub fn writing_allowed(waiting: usize, campaign: &Campaign) -> bool {
    usize::try_from(campaign.keep_backlog).is_ok_and(|most| waiting < most)
}

/// `Backlog.words(waiting, connection)`.
#[must_use]
pub fn backlog_words(waiting: usize, connection: &str) -> String {
    let s = if waiting == 1 { "" } else { "s" };
    format!("the advisor is waiting on {connection}; {waiting} draft{s} wait")
}

/// `ForReview`: the drafts held for the person (`X.md` §5.4). Once [`MOST`](for_review::MOST) of them wait, whatever held each, it
/// is told, once a spell, and the campaign goes on meanwhile (kai, 28 December 2026): nothing is held back by it, and nothing is
/// ever kept or thrown away for it. What keeps a night from writing the same thing again is [`super::rests`].
pub mod for_review {
    use super::{CampaignEntry, Draft, HELD, RUNNING, kinds};

    /// `ForReview.MOST`.
    pub const MOST: usize = 20;

    /// `ForReview.held(drafts)`.
    #[must_use]
    pub fn held(drafts: &[Draft]) -> usize {
        drafts.iter().filter(|d| d.state == HELD).count()
    }

    /// `ForReview.full(held)`.
    #[must_use]
    pub fn full(held: usize) -> bool {
        held >= MOST
    }

    /// `ForReview.words(state, held)`: what a campaign in `state` says beside it; empty while fewer wait, or it is paused or
    /// stopped.
    #[must_use]
    pub fn words(state: &str, held: usize) -> String {
        if state == RUNNING && full(held) { format!("Waiting for you: {held} drafts to review") } else { String::new() }
    }

    /// `ForReview.turn(log, held)`: the line its log takes now, as it begins to wait or goes on; none when that is said already,
    /// so that it is told once a spell.
    #[must_use]
    pub fn turn(log: &[CampaignEntry], held: usize) -> Option<&'static str> {
        let said = log.iter().rev().find(|e| e.kind == kinds::REVIEW_WAITS || e.kind == kinds::REVIEW_OVER);
        let waits = said.is_some_and(|e| e.kind == kinds::REVIEW_WAITS);
        (full(held) != waits).then_some(if waits { kinds::REVIEW_OVER } else { kinds::REVIEW_WAITS })
    }
}

/// `WarnLine.Reading`: a day's spend against the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The day.
    pub day: String,
    /// Its priced dollars.
    pub dollars: f64,
    /// The line.
    pub line: f64,
    /// The connections with calls it could not price.
    pub unpriced: Vec<String>,
}

impl Reading {
    /// `over`.
    #[must_use]
    pub fn over(&self) -> bool {
        self.dollars > self.line
    }
}

/// `WarnLine.read(view, day, line)`.
#[must_use]
pub fn warn_read(view: &CampaignView, day: &str, line: f64) -> Reading {
    Reading {
        day: day.to_string(),
        dollars: view.spent.get(day).copied().unwrap_or(0.0),
        line,
        unpriced: view.unpriced.get(day).cloned().unwrap_or_default(),
    }
}

/// `WarnLine.words(r)`.
#[must_use]
pub fn warn_words(r: &Reading) -> String {
    let cents = double_to_long(r.dollars * 100.0);
    let spent = if cents % 100 == 0 {
        (cents / 100).to_string()
    } else {
        kotlin::double_to_string(long_to_double(cents) / 100.0)
    };
    let line = double_to_long(r.line);
    let mut out = if r.over() {
        format!("Today: ${spent}, over your ${line} line")
    } else {
        format!("Today: ${spent} of your ${line} line")
    };
    if !r.unpriced.is_empty() {
        let mut on = r.unpriced.clone();
        on.sort_by(|a, b| kotlin::compare(a, b));
        out.push_str(&format!(", plus unpriced calls on {}", on.join(", ")));
    }
    out
}

/// `WarnLine.notify(r, view)`: whether to send the day's one notice.
#[must_use]
pub fn warn_notify(r: &Reading, view: &CampaignView) -> bool {
    r.over() && !view.warned.contains(&r.day)
}

/// `SwarmRestore.decide(unit, campaign, connections, crewResumable) == RESUME`: whether a unit the log leaves running goes on
/// where it was; else it is cancelled and queued again. A unit never runs twice.
#[must_use]
pub fn resumes(unit: &UnitView, campaign: &CampaignView, connections: &[String], crew_resumable: bool) -> bool {
    campaign.state == RUNNING && unit.state == UNIT_RUNNING && connections.contains(&unit.connection) && crew_resumable
}
