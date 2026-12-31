//! `core/operator/OperatorKeep.kt`: Claude's Keep of a write that read from outside the app: verified by code alone, or, for a
//! crew's words on a conversation this desk knows, kept as read and said to be no more than that. Ai itself never keeps one.
//!
//! Parity lane: `operator-keep`.

use super::operator_codes;
use super::operator_lock::read_after;
use super::operator_log::{LENIENT, OperatorCall};
use crate::ai::crew::crew_review::{self, CrewWrite};
use crate::ai::crew::taint;
use crate::ai::crew::unwatched::{self, Unwatched};
use crate::ai::evidence::evidence::SCRIPT_TOOLS;
use crate::ai::evidence::ledger::{Proven, Status};
use crate::ai::evidence::numbers;
use crate::ai::playbook::playbook::{Confidence, Play, Playbook};
use crate::ai::playbook::playbook_edits;
use crate::ai::swarm::keep::draft::{self, Draft};
use crate::ai::{distinct, take};
use crate::kotlin;
use crate::kotlinx;

/// `Verdict`: kept by Claude on its proofs, or kai's own Keep and why.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Verdict {
    /// Claude may keep it.
    pub ok: bool,
    /// Why not.
    pub why: String,
    /// What it rests on.
    pub proofs: Vec<String>,
    /// What it read outside, when it is kept as read and not verified.
    pub unverified: Vec<String>,
}

impl Verdict {
    /// `said`: what a refusal says to Claude.
    #[must_use]
    pub fn said(&self) -> String {
        operator_codes::say(operator_codes::LAW, &self.why)
    }

    /// `journal`: what the journal keeps beside the Keep.
    #[must_use]
    pub fn journal(&self) -> String {
        let rests = if !self.unverified.is_empty() {
            format!("; read, not verified ({})", taint::words(&self.unverified))
        } else if self.proofs.is_empty() {
            String::new()
        } else {
            format!("; verified: {}", self.proofs.join("; "))
        };
        format!("Claude, for you at the desk{rests}")
    }

    fn on(proofs: Vec<String>) -> Self {
        Self { ok: true, proofs, ..Self::default() }
    }

    fn of(judged: Result<Vec<String>, String>, sources: &[String]) -> Self {
        judged.map_or_else(
            |what| Self {
                why: format!(
                    "This write read from outside the app ({}), so Claude keeps it only when the app has verified it, and {what}. It is the owner's own Keep until then. Undo stays open.",
                    taint::words(sources)
                ),
                ..Self::default()
            },
            Self::on,
        )
    }
}

/// `crewWrite(w, ledger, prints, unknown)`: a crew's write: untainted, Claude's to keep as ever. `prints` are the deck's as it
/// is now; none, when it could not be read, makes nothing current. `unknown` is what this desk does not know of the write's
/// conversation, judged as taint here and only here.
#[must_use]
pub fn crew_write(w: &CrewWrite, ledger: &[Proven], prints: &[String], unknown: &[Unwatched]) -> Verdict {
    let sources = unwatched::for_claude(&w.outside, unknown);
    if sources.is_empty() {
        return Verdict::on(Vec::new());
    }
    let judged = Verdict::of(verified(w, ledger, prints), &sources);
    // Words are Claude's to weigh once read. Ai's code never is, nor a write on a conversation this desk does not know.
    if !judged.ok && unknown.is_empty() && w.kind != crew_review::FILE {
        Verdict { ok: true, unverified: sources, ..Verdict::default() }
    } else {
        judged
    }
}

/// A write's proofs, or why code does not find it verified.
fn verified(w: &CrewWrite, ledger: &[Proven], prints: &[String]) -> Result<Vec<String>, String> {
    let resource = &w.resource;
    match w.kind.as_str() {
        crew_review::MEMORY => {
            if resource.split(':').next() != Some("guide") {
                return Err(format!(
                    "{resource}'s entries are not judged by the evidence ledger: nothing a check attaches to"
                ));
            }
            if !w.removed.is_empty() {
                return Err("it takes guide entries out: a removal has nothing a check attaches to".to_string());
            }
            if w.added.is_empty() {
                return Err("it adds nothing a check attaches to".to_string());
            }
            let mut proofs = Vec::new();
            for e in &w.added {
                proofs.extend(entry(e, ledger, prints)?);
            }
            Ok(distinct(proofs))
        }
        crew_review::PLAYBOOK => {
            if w.entries.is_empty() {
                return Err("it changes no entry a check attaches to".to_string());
            }
            let each = w.entries.iter().map(|c| {
                let after = c.after.as_ref().ok_or_else(|| {
                    format!("it takes playbook entry {} out: a removal has nothing a check attaches to", c.id)
                })?;
                let read: Play = kotlinx::decode(after, &LENIENT)
                    .map_err(|_| format!("playbook entry {} could not be read", c.id))?;
                play(&read, prints)
            });
            each.collect()
        }
        _ => Err(format!("it writes {resource} whole: nothing a check attaches to")),
    }
}

/// `draft(d, prints)`: a Heavy Swarm draft: tainted, kept only when each entry it would leave has a run that passed on it as it
/// stands, on this version of the deck, or a current check.
#[must_use]
pub fn swarm_draft(d: &Draft, prints: &[String]) -> Verdict {
    if !d.outside_sourced() {
        return Verdict::on(Vec::new());
    }
    if d.ops.is_empty() {
        return Verdict::of(Err("it leaves no entry a check attaches to".to_string()), &d.outside);
    }
    let each = d.ops.iter().map(|op| {
        let read = draft::play(Some(&op.after)).ok_or_else(|| format!("its entry {} could not be read", op.id))?;
        let current = |deck: &str| !kotlin::is_blank(deck) && prints.iter().any(|p| p == deck);
        let passed = d.passing(op).into_iter().find(|r| r.check.as_ref().is_some_and(|c| current(&c.deck)));
        if let Some(run) = passed {
            return Ok(format!("{}: {} run {} passed on this version of the deck", op.id, run.kind, run.n));
        }
        play(&read, prints).map_err(|_| {
            format!(
                "its entry {} has no run or check on this version of the deck: run it (playbook_check) first",
                op.id
            )
        })
    });
    Verdict::of(each.collect(), &d.outside)
}

/// A guide entry's proofs, or why it is not verified.
fn entry(e: &str, ledger: &[Proven], prints: &[String]) -> Result<Vec<String>, String> {
    let said = format!("“{}”", take(e, 80));
    if numbers::claimed(e).is_empty() {
        return Err(format!(
            "{said} has no number a check computed: prose from outside has nothing a check attaches to"
        ));
    }
    let record = ledger.iter().rev().find(|p| p.entry == e).ok_or_else(|| {
        format!("{said} has no proof in the evidence ledger: compute its numbers first (hand_odds, calculate, an instrument)")
    })?;
    let proofs = &record.proofs;
    if record.status != Status::Checked {
        let status = record.status.serial_name().to_ascii_lowercase();
        return Err(format!(
            "{said} is {status} in the evidence ledger, not checked: compute its numbers on the deck as it is"
        ));
    }
    if proofs.is_empty() {
        return Err(format!("{said} has no proof in the evidence ledger"));
    }
    if proofs.iter().any(|p| !p.code.is_empty() || SCRIPT_TOOLS.contains(&p.tool.as_str())) {
        return Err(format!("{said} rests on Ai's own code or a World script, never a check of the app's"));
    }
    if proofs.iter().any(|p| !kotlin::is_blank(&p.deck) && !prints.contains(&p.deck)) {
        return Err(format!("{said} was computed on another version of the deck: check it again"));
    }
    Ok(proofs.iter().map(|p| format!("{} ({})", p.tool, take(&p.input, 60))).collect())
}

/// A playbook entry's current check, or why it carries none.
fn play(p: &Play, prints: &[String]) -> Result<String, String> {
    let id = &p.id;
    let check = p
        .check
        .as_ref()
        .ok_or_else(|| format!("playbook entry {id} has no check: run it (playbook_check) on the deck first"))?;
    if prints.is_empty() {
        return Err(format!("the deck could not be read, so no check of playbook entry {id} can be called current"));
    }
    let book = Playbook { entries: vec![p.clone()], ..Playbook::new("") };
    let now = &playbook_edits::unprove_stale(&book, prints).entries[0];
    if !now.checked() {
        return Err(format!("playbook entry {id}'s check is not of this version of it, or of the deck: run it again"));
    }
    if now.trust() != Confidence::Verified {
        return Err(format!("playbook entry {id} is {}, not verified", now.trust().word()));
    }
    Ok(format!("{id}: {} check at {}", check.tool, check.at))
}

/// `readFirst(targets, since, calls)`: why a tainted write may not be kept yet: Claude has not read it since it was made.
#[must_use]
pub fn read_first(targets: &[String], since: i64, calls: &[OperatorCall]) -> Option<&'static str> {
    (!read_after(targets, since, calls)).then_some("Read it yourself first: this write came from outside the app, and a Keep is never taken on anyone's word for what it holds (desk_runs with its id, or desk_read of its log).")
}
