//! `core/ai/swarm/keep/KeepJournal.kt`: every decision about every draft, one line each in `ai/swarm/<campaign>/journal.jsonl`:
//! kai's stored data, append-only. A reversal is a line of its own naming the one it reverses, never an edit.
//!
//! Parity lane: `swarm-journal`.

use super::chapter;
use super::draft::{Draft, Who};
use crate::ai::crew::crew_review::EntryChange;
use crate::ai::swarm::campaign_log::{line_of, lines_of, next_of};
use crate::ai::take;
use crate::duel::text::capital;
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::{kotlinx_class, kotlinx_enum};

kotlinx_enum! {
    /// `JournalOutcome`: what settled a draft.
    pub enum JournalOutcome {
        /// `KEPT`.
        Kept = "KEPT",
        /// `UNDONE`.
        Undone = "UNDONE",
        /// `HELD`.
        Held = "HELD",
        /// `REFUSED`: by a gate.
        Refused = "REFUSED",
        /// `WAITING`: said, and deciding nothing.
        Waiting = "WAITING",
    }
}

impl JournalOutcome {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Undone => "undone",
            Self::Held => "held",
            Self::Refused => "refused",
            Self::Waiting => "waiting",
        }
    }
}

/// `DecidedBy.DESK`: the person at the desk.
pub const DESK: &str = "desk";
/// `DecidedBy.OPERATOR`: Claude at the desk, for the person.
pub const OPERATOR: &str = "operator";

kotlinx_class! {
    /// `DecidedBy`: a gate, the advisor, or the person on a device.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct DecidedBy {
        /// The gate.
        "gate" => pub gate: String = String::new(),
        /// The keepers, one or two.
        "keepers" => pub keepers: Vec<Who> = Vec::new(),
        /// The person's device.
        "person" => pub person: String = String::new(),
    }
}

impl DecidedBy {
    /// `DecidedBy(person = device)`.
    #[must_use]
    pub fn person(device: &str) -> Self {
        Self { person: device.to_string(), ..Self::default() }
    }

    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        if self.person == OPERATOR {
            "Claude, for you at the desk".to_string()
        } else if self.person == DESK {
            "you at the desk".to_string()
        } else if !kotlin::is_blank(&self.person) {
            "you on your phone".to_string()
        } else if !kotlin::is_blank(&self.gate) {
            self.gate.clone()
        } else if self.keepers.is_empty() {
            "—".to_string()
        } else {
            let named = |k: &Who| if kotlin::is_blank(&k.model) { &k.provider } else { &k.model }.clone();
            format!("the advisor ({})", self.keepers.iter().map(named).collect::<Vec<_>>().join(" and "))
        }
    }
}

kotlinx_class! {
    /// `JournalEntry`: one decision about one draft.
    #[derive(Debug, Clone, PartialEq)]
    pub struct JournalEntry {
        /// Its number.
        "n" => pub n: i32,
        /// When.
        "at" => pub at: i64,
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The draft.
        "draft" => pub draft: String,
        /// The unit.
        "unit" => pub unit: String = String::new(),
        /// What the draft is about.
        "kind" => pub kind: String = String::new(),
        /// The deck.
        "deck" => pub deck: String = String::new(),
        /// The deck it is against.
        "against" => pub against: String = String::new(),
        /// The store it writes.
        "resource" => pub resource: String = String::new(),
        /// The app's words for it.
        "title" => pub title: String = String::new(),
        /// More of them.
        "summary" => pub summary: String = String::new(),
        /// What was decided.
        "outcome" => pub outcome: JournalOutcome,
        /// By whom.
        "by" => pub by: DecidedBy = DecidedBy::default(),
        /// Why.
        "reasons" => pub reasons: Vec<String> = Vec::new(),
        /// The runs and proofs it rested on.
        "relied" => pub relied: Vec<String> = Vec::new(),
        /// How sure the advisor was.
        "sure" => pub sure: i32 = 0,
        /// What the draft's task read from outside.
        "outside" => pub outside: Vec<String> = Vec::new(),
        /// Who wrote the draft.
        "writer" => pub writer: Who = Who::default(),
        /// Whether the model that wrote it judged it.
        "sameModel" => pub same_model: bool = false,
        /// What takes a Keep back.
        "undo" => pub undo: Vec<EntryChange> = Vec::new(),
        /// The store's items a Keep wrote.
        "items" => pub items: Vec<String> = Vec::new(),
        /// The kept items the draft's task read.
        "read" => pub read: Vec<String> = Vec::new(),
        /// The entry it reverses.
        "reverses" => pub reverses: Option<i32> = None,
        /// The person's words with a reversal.
        "why" => pub why: String = String::new(),
        /// The entry the person agreed with.
        "agrees" => pub agrees: Option<i32> = None,
        /// Whether it was in the day's spot check.
        "sampled" => pub sampled: bool = false,
    }
}

impl JournalEntry {
    /// `JournalEntry(n, at, campaign, draft, outcome = outcome)`.
    #[must_use]
    pub fn new(n: i32, at: i64, campaign: &str, draft: &str, outcome: JournalOutcome) -> Self {
        Self {
            n,
            at,
            campaign: campaign.to_string(),
            draft: draft.to_string(),
            unit: String::new(),
            kind: String::new(),
            deck: String::new(),
            against: String::new(),
            resource: String::new(),
            title: String::new(),
            summary: String::new(),
            outcome,
            by: DecidedBy::default(),
            reasons: Vec::new(),
            relied: Vec::new(),
            sure: 0,
            outside: Vec::new(),
            writer: Who::default(),
            same_model: false,
            undo: Vec::new(),
            items: Vec::new(),
            read: Vec::new(),
            reverses: None,
            why: String::new(),
            agrees: None,
            sampled: false,
        }
    }

    /// `outsideSourced`.
    #[must_use]
    pub fn outside_sourced(&self) -> bool {
        !self.outside.is_empty()
    }

    fn waits(&self) -> bool {
        self.outcome == JournalOutcome::Waiting
    }
}

/// `KeepJournal.read(text)`: a line that does not read is passed over, never the rest.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<JournalEntry> {
    lines_of(text)
}

/// `KeepJournal.line(e)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn line(e: &JournalEntry) -> Result<String, Failure> {
    line_of(e)
}

/// `KeepJournal.next(all)`.
#[must_use]
pub fn next(all: &[JournalEntry]) -> i32 {
    next_of(all.iter().map(|e| e.n))
}

/// `KeepJournal.decisions(all)`: the entries that decide something: no agreement, and no waiting line.
pub fn decisions(all: &[JournalEntry]) -> impl Iterator<Item = &JournalEntry> {
    all.iter().filter(|e| e.agrees.is_none() && !e.waits())
}

/// `KeepJournal.standing(all).values`: each draft's latest decision, in the order the drafts were first decided.
#[must_use]
pub fn standing(all: &[JournalEntry]) -> Vec<&JournalEntry> {
    let mut places = std::collections::HashMap::new();
    let mut out: Vec<&JournalEntry> = Vec::new();
    for e in decisions(all) {
        let place = *places.entry(e.draft.as_str()).or_insert(out.len());
        match out.get_mut(place) {
            Some(was) if e.n > was.n => *was = e,
            Some(_) => {}
            None => out.push(e),
        }
    }
    out
}

/// `KeepJournal.lastUndo(all, draft)`: what the draft's latest decision that carried one is taken back by.
#[must_use]
pub fn last_undo<'a>(all: &'a [JournalEntry], draft: &str) -> &'a [EntryChange] {
    all.iter().rev().find(|e| e.draft == draft && !e.undo.is_empty()).map_or(&[], |e| &e.undo)
}

/// `KeepJournal.KEEPING`: the first reason of a Keep's intent line, written before its save.
pub const KEEPING: &str = "keeping: the advisor kept it, and it is being written to the playbook";

fn says(e: &JournalEntry, why: &str) -> bool {
    e.waits() && e.reasons.first().is_some_and(|r| r == why)
}

/// `KeepJournal.keeping(all, draft)`: its Keep under way, when no decision followed it.
#[must_use]
pub fn keeping<'a>(all: &'a [JournalEntry], draft: &str) -> Option<&'a JournalEntry> {
    let mine = || all.iter().filter(|e| e.draft == draft && e.agrees.is_none());
    let intent = mine().rfind(|e| says(e, KEEPING))?;
    (!mine().any(|e| !e.waits() && e.n > intent.n)).then_some(intent)
}

/// `KeepJournal.saidWaiting(all, draft, why)`: a wait is said once, not at every step.
#[must_use]
pub fn said_waiting(all: &[JournalEntry], draft: &str, why: &str) -> bool {
    all.iter().rev().find(|e| e.draft == draft && e.agrees.is_none()).is_some_and(|e| says(e, why))
}

/// `KeepJournal.builtOn(all, n)`: the kept entries after `n` whose drafts read what it wrote.
#[must_use]
pub fn built_on(all: &[JournalEntry], n: i32) -> Vec<i32> {
    let Some(e) = all.iter().find(|e| e.n == n).filter(|e| !e.items.is_empty()) else { return Vec::new() };
    let standing = standing(all);
    let stands = |x: &JournalEntry| standing.iter().any(|s| s.draft == x.draft && s.n == x.n);
    all.iter()
        .filter(|x| x.n > n && x.outcome == JournalOutcome::Kept && x.read.iter().any(|r| e.items.contains(r)))
        .filter(|x| stands(x))
        .map(|x| x.n)
        .collect()
}

/// `KeepJournal.counts(all)`: the standing decisions by outcome, in the order each first stands.
#[must_use]
pub fn counts(all: &[JournalEntry]) -> Vec<(JournalOutcome, usize)> {
    let mut out: Vec<(JournalOutcome, usize)> = Vec::new();
    for e in standing(all) {
        match out.iter_mut().find(|(o, _)| *o == e.outcome) {
            Some((_, n)) => *n += 1,
            None => out.push((e.outcome, 1)),
        }
    }
    out
}

/// What a person's reversal comes to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reversal<'a> {
    /// The device it was made on.
    pub device: &'a str,
    /// Their words.
    pub why: &'a str,
    /// What takes it back, when it keeps.
    pub undo: Vec<EntryChange>,
    /// The items it wrote.
    pub items: Vec<String>,
    /// Whether it was in the day's spot check.
    pub sampled: bool,
}

/// `KeepJournal.reversal(all, of, to, …)`.
#[must_use]
pub fn reversal(
    all: &[JournalEntry],
    of: &JournalEntry,
    to: JournalOutcome,
    now: i64,
    by: Reversal<'_>,
) -> JournalEntry {
    JournalEntry {
        n: next(all),
        at: now,
        outcome: to,
        by: DecidedBy::person(by.device),
        reasons: Vec::new(),
        relied: Vec::new(),
        sure: 0,
        undo: by.undo,
        items: by.items,
        reverses: Some(of.n),
        why: take(kotlin::trim(by.why), 600),
        agrees: None,
        sampled: by.sampled,
        ..of.clone()
    }
}

/// `KeepJournal.agreement(all, of, device, now, sampled)`: a line of its own, never an edit.
#[must_use]
pub fn agreement(all: &[JournalEntry], of: &JournalEntry, device: &str, now: i64, sampled: bool) -> JournalEntry {
    let of = of.clone();
    JournalEntry {
        unit: of.unit,
        kind: of.kind,
        deck: of.deck,
        against: of.against,
        resource: of.resource,
        title: of.title,
        summary: of.summary,
        by: DecidedBy::person(device),
        agrees: Some(of.n),
        sampled,
        ..JournalEntry::new(next(all), now, &of.campaign, &of.draft, of.outcome)
    }
}

/// `KeepJournal.title(d)`: its first entry's kind and title, a line's steps counted.
#[must_use]
pub fn title(d: &Draft) -> String {
    if chapter::is(d) {
        let of = d.ops.first().and_then(|op| chapter::chapter(Some(&op.after)));
        return of.map_or_else(|| capital(&d.kind), |c| format!("{}: {}", capital(&d.kind), take(&c.title, 90)));
    }
    let after = d.after();
    let Some(first) = after.first() else { return capital(&d.kind) };
    let steps = match first.steps.len() {
        0 => String::new(),
        1 => " (1 step)".to_string(),
        n => format!(" ({n} steps)"),
    };
    let more = if d.ops.len() > 1 { format!(" and {} more", d.ops.len() - 1) } else { String::new() };
    format!("{}: {}{steps}{more}", capital(first.kind.word()), take(&first.title, 90))
}
