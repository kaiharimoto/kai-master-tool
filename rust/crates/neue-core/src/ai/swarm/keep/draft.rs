//! `core/ai/swarm/keep/Draft.kt`: a unit's writes, held apart from the stores until a Keep, at
//! `ai/swarm/<campaign>/drafts/<id>.json`: kai's stored data.
//!
//! Parity lane: `swarm-keep`.

use crate::ai::brain::sleep::sleep::rev;
use crate::ai::distinct;
use crate::ai::playbook::playbook::{Check, Kind, Play, line_print};
use crate::ai::swarm::keep::keep_journal::JournalEntry;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `Who`: what wrote a draft, or judged one. Words only, never a permission.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Who {
        /// The connection.
        "connection" => pub connection: String = String::new(),
        /// Its provider.
        "provider" => pub provider: String = String::new(),
        /// The model it ran.
        "model" => pub model: String = String::new(),
    }
}

impl Who {
    /// `Who(connection, provider, model)`.
    #[must_use]
    pub fn new(connection: &str, provider: &str, model: &str) -> Self {
        Self { connection: connection.to_string(), provider: provider.to_string(), model: model.to_string() }
    }
}

/// `DraftOp.ADD`.
pub const ADD: &str = "add";
/// `DraftOp.EDIT`.
pub const EDIT: &str = "edit";

kotlinx_class! {
    /// `DraftOp`: one change a draft would make: an add, or an edit of a kept entry, whole.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DraftOp {
        /// [`ADD`] or [`EDIT`].
        "op" => pub op: String,
        /// The entry's id.
        "id" => pub id: String,
        /// The entry as kept before, as JSON.
        "before" => pub before: Option<String> = None,
        /// The entry as the draft would leave it, as JSON.
        "after" => pub after: String,
        /// The revision the unit read.
        "rev" => pub rev: String = String::new(),
    }
}

kotlinx_class! {
    /// `DraftRun`: a run of the app's on a draft's entry, written by the host.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DraftRun {
        /// Its number.
        "n" => pub n: i32,
        /// What ran.
        "kind" => pub kind: String,
        /// The entry it ran.
        "key" => pub key: String,
        /// The entry's print when it ran.
        "entry" => pub entry: String,
        /// Whether it passed.
        "ok" => pub ok: bool,
        /// What it found.
        "verdict" => pub verdict: String = String::new(),
        /// What it printed.
        "excerpt" => pub excerpt: String = String::new(),
        /// Its seed.
        "seed" => pub seed: Option<i64> = None,
        /// When.
        "at" => pub at: i64 = 0,
        /// What it would put on the entry.
        "check" => pub check: Option<Check> = None,
    }
}

impl DraftRun {
    /// `ref`: how a brief and a verdict name it.
    #[must_use]
    pub fn reference(&self) -> String {
        format!("run-{}", self.n)
    }
}

kotlinx_class! {
    /// `DraftSource`: an answer of a unit's tool a number may rest on.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DraftSource {
        /// The tool.
        "tool" => pub tool: String,
        /// What it was asked.
        "input" => pub input: String,
        /// What it said.
        "content" => pub content: String,
    }
}

kotlinx_class! {
    /// `Draft`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Draft {
        /// Its id.
        "id" => pub id: String,
        /// Its campaign.
        "campaign" => pub campaign: String = String::new(),
        /// Its unit.
        "unit" => pub unit: String = String::new(),
        /// The crew's task.
        "task" => pub task: String = String::new(),
        /// The task's role.
        "role" => pub role: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// The store it would write, `playbook:<deck>`.
        "resource" => pub resource: String,
        /// Its changes.
        "ops" => pub ops: Vec<DraftOp> = Vec::new(),
        /// [`DraftKind`]'s word.
        "kind" => pub kind: String = String::new(),
        /// The deck.
        "deck" => pub deck: String = String::new(),
        /// The deck it is against.
        "against" => pub against: String = String::new(),
        /// What its task read from outside the app.
        "outside" => pub outside: Vec<String> = Vec::new(),
        /// The kept items its task was shown.
        "read" => pub read: Vec<String> = Vec::new(),
        /// The runs on it.
        "runs" => pub runs: Vec<DraftRun> = Vec::new(),
        /// Ledger ids for its numbers.
        "proofs" => pub proofs: Vec<String> = Vec::new(),
        /// What its unit's tools computed.
        "evidence" => pub evidence: Vec<DraftSource> = Vec::new(),
        /// Who wrote it.
        "writer" => pub writer: Who = Who::default(),
        /// Every connection that wrote into it.
        "writers" => pub writers: Vec<Who> = Vec::new(),
        /// The unit's kind.
        "unitKind" => pub unit_kind: String = String::new(),
        /// Whether the unit's work is blind.
        "blind" => pub blind: bool = false,
        /// Where it stands ([`OPEN`] …).
        "state" => pub state: String = OPEN.to_string(),
        /// The journal entry that settled it.
        "entry" => pub entry: i32 = 0,
        /// What a waiting draft waits on ([`wait_ready`]).
        "waitFor" => pub wait_for: String = String::new(),
        /// Since when.
        "waitedAt" => pub waited_at: i64 = 0,
        /// The decision already made when a Keep had to wait.
        "decided" => pub decided: Option<JournalEntry> = None,
    }
}

impl Draft {
    /// `Draft(id, resource)`: the rest at its defaults.
    #[must_use]
    pub fn new(id: &str, resource: &str) -> Self {
        Self {
            id: id.to_string(),
            campaign: String::new(),
            unit: String::new(),
            task: String::new(),
            role: String::new(),
            at: 0,
            resource: resource.to_string(),
            ops: Vec::new(),
            kind: String::new(),
            deck: String::new(),
            against: String::new(),
            outside: Vec::new(),
            read: Vec::new(),
            runs: Vec::new(),
            proofs: Vec::new(),
            evidence: Vec::new(),
            writer: Who::default(),
            writers: Vec::new(),
            unit_kind: String::new(),
            blind: false,
            state: OPEN.to_string(),
            entry: 0,
            wait_for: String::new(),
            waited_at: 0,
            decided: None,
        }
    }

    /// `after`: the entries it would leave; one that does not read is dropped.
    #[must_use]
    pub fn after(&self) -> Vec<Play> {
        self.ops.iter().filter_map(|op| play(Some(&op.after))).collect()
    }

    /// `outsideSourced`.
    #[must_use]
    pub fn outside_sourced(&self) -> bool {
        !self.outside.is_empty()
    }

    /// `allWriters`: everyone who wrote into it, each once.
    #[must_use]
    pub fn all_writers(&self) -> Vec<Who> {
        let named = |w: &&Who| !kotlin::is_blank(&w.connection) || !kotlin::is_blank(&w.provider);
        distinct(self.writers.iter().chain([&self.writer]).filter(named).cloned())
    }

    /// `passing(op)`: the runs that passed on an op as it stands now.
    #[must_use]
    pub fn passing(&self, op: &DraftOp) -> Vec<&DraftRun> {
        let Some(p) = play(Some(&op.after)) else { return Vec::new() };
        let print = line_print(&p);
        self.runs.iter().filter(|r| r.key == op.id && r.ok && r.entry == print).collect()
    }
}

/// `DraftKind`: what a draft is about, as the journal and the calibration count it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftKind {
    /// `LINE`.
    Line,
    /// `DECISION`.
    Decision,
    /// `CARD`.
    Card,
    /// `MATCHUP`.
    Matchup,
    /// `PRINCIPLE`.
    Principle,
    /// `RULING`.
    Ruling,
    /// `GUIDE`.
    Guide,
    /// `CHAPTER`.
    Chapter,
    /// `INSIGHT`.
    Insight,
}

impl DraftKind {
    /// `entries`.
    pub const ENTRIES: [Self; 9] = [
        Self::Line,
        Self::Decision,
        Self::Card,
        Self::Matchup,
        Self::Principle,
        Self::Ruling,
        Self::Guide,
        Self::Chapter,
        Self::Insight,
    ];

    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Decision => "decision",
            Self::Card => "card",
            Self::Matchup => "matchup",
            Self::Principle => "principle",
            Self::Ruling => "ruling",
            Self::Guide => "guide",
            Self::Chapter => "chapter",
            Self::Insight => "insight",
        }
    }

    /// `of(word)`.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        let word = kotlin::lowercase(kotlin::trim(word));
        Self::ENTRIES.into_iter().find(|k| k.word() == word)
    }

    /// `of(kind)`: an entry's.
    #[must_use]
    pub fn of_play(kind: Kind) -> Self {
        match kind {
            Kind::Line => Self::Line,
            Kind::Decision => Self::Decision,
            Kind::Card => Self::Card,
            Kind::Matchup => Self::Matchup,
            Kind::Principle => Self::Principle,
            Kind::Ruling => Self::Ruling,
        }
    }

    /// `CHECKED`: whether a check must pass before a Keep.
    #[must_use]
    pub fn checked(self) -> bool {
        matches!(self, Self::Line | Self::Decision | Self::Ruling)
    }
}

/// `WaitFor.ENGINE`: another run holds the engine.
pub const ENGINE: &str = "engine";
/// `WaitFor.CLAIM`: another job holds the playbook.
pub const CLAIM: &str = "claim";
/// `WaitFor.SITTING`: the deck's exam is sitting.
pub const SITTING: &str = "sitting";
/// `WaitFor.READ`: a store could not be read.
pub const READ: &str = "read";
/// `WaitFor.DECK`: the deck changed while the check ran.
pub const DECK: &str = "deck";
/// `WaitFor.REVIEW`: too many drafts wait for the person ([`super::super::failover::for_review`]): no advisor is asked.
pub const REVIEW: &str = "review";
/// `WaitFor.RETRY_MS`.
pub const RETRY_MS: i64 = 30 * 60_000;

/// What holds now, for a draft that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// A run holds the engine.
    pub engine: bool,
    /// A job holds the playbook.
    pub claim: bool,
    /// The exam is sitting.
    pub sitting: bool,
}

/// `WaitFor.ready(waitFor, waitedAt, now, engineBusy, claimBusy, sitting, reviewing)`: whether it may be judged again now;
/// `reviewing` while its campaign waits for the person's review.
#[must_use]
pub fn wait_ready(wait_for: &str, waited_at: i64, now: i64, held: Held, reviewing: bool) -> bool {
    match wait_for {
        ENGINE => !held.engine,
        CLAIM => !held.claim,
        SITTING => !held.sitting,
        REVIEW => !reviewing,
        "" => true,
        _ => now.wrapping_sub(waited_at) >= RETRY_MS,
    }
}

/// `DraftState.OPEN`.
pub const OPEN: &str = "open";
/// `DraftState.WAITING`.
pub const WAITING: &str = "waiting";
/// `DraftState.AWAITING_KEEPER`.
pub const AWAITING_KEEPER: &str = "awaiting-keeper";
/// `DraftState.KEPT`.
pub const KEPT: &str = "kept";
/// `DraftState.UNDONE`.
pub const UNDONE: &str = "undone";
/// `DraftState.HELD`.
pub const HELD: &str = "held";
/// `DraftState.REFUSED`.
pub const REFUSED: &str = "refused";
/// `DraftState.SETTLED`.
pub const SETTLED: &[&str] = &[KEPT, UNDONE, REFUSED];

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `DraftCodec.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Draft> {
    kotlinx::decode(text?, &JSON).ok()
}

/// `DraftCodec.write(d)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(d: &Draft) -> Result<String, Failure> {
    kotlinx::encode(d, &JSON)
}

/// `DraftCodec.play(text)`.
#[must_use]
pub fn play(text: Option<&str>) -> Option<Play> {
    kotlinx::decode(text?, &JSON).ok()
}

/// `DraftCodec.encode(p)`: an entry as the crew review writes one.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn encode(p: &Play) -> Result<String, Failure> {
    kotlinx::encode(p, &JSON)
}

/// `DraftCodec.add(p)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn add(p: &Play) -> Result<DraftOp, Failure> {
    Ok(DraftOp { op: ADD.to_string(), id: p.id.clone(), before: None, after: encode(p)?, rev: String::new() })
}

/// `DraftCodec.edit(was, now)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn edit(was: &Play, now: &Play) -> Result<DraftOp, Failure> {
    Ok(DraftOp {
        op: EDIT.to_string(),
        id: was.id.clone(),
        before: Some(encode(was)?),
        after: encode(now)?,
        rev: rev(was),
    })
}

/// An entry as the brain names it.
pub(crate) fn item(id: &str) -> String {
    format!("p:{id}")
}
