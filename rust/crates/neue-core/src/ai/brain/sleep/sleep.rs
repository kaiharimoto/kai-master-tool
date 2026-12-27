//! `core/ai/brain/sleep/Sleep.kt`: what Sleep keeps under `ai/brain/<deck>/`: the marks on a deck's items, the archive of
//! what it merged, whole, and each sleep's record with its changeset. A change waits as `proposed` until the person's
//! Keep.
//!
//! Parity lane: `ai-sleep`.

use std::collections::HashMap;

use crate::ai::brain::brain_checks::BrainCheck;
use crate::ai::brain::brain_items::BrainState;
use crate::ai::evidence::ledger::Proven;
use crate::ai::memory::ai_memory;
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::ai::units;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map, Set, Typed};
use crate::kotlinx_class;

use super::sleep_answers::{Asked, Question, Reading};

kotlinx_class! {
    /// `BrainMarks`: the person's and Sleep's marks on a deck's items (`brain/<deck>/items.json`).
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct BrainMarks {
        /// Items out of the views that show what matters most, still searched and read.
        "cold" => pub cold: Set<String> = Set::default(),
        /// Items Sleep never touches.
        "pinned" => pub pinned: Set<String> = Set::default(),
        /// A guide entry's id to the one that now holds it.
        "guideForwards" => pub guide_forwards: Map<String, String> = Map::default(),
    }
}

kotlinx_class! {
    /// `Archived`: a playbook entry Sleep archived, whole, with the sleep and the entry that holds it now.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Archived {
        /// The entry.
        "play" => pub play: Play,
        /// The sleep's number.
        "sleep" => pub sleep: i32,
        /// The entry that holds it now.
        "into" => pub into: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `SleepOp.COOL`.
pub const COOL: &str = "cool";
/// `SleepOp.MERGE`.
pub const MERGE: &str = "merge";
/// `SleepOp.RESTATE`: a state moved by a run, never typed.
pub const RESTATE: &str = "restate";
/// `SleepOp.REWORD`: one entry made new by Ai, its id kept.
pub const REWORD: &str = "reword";
/// `SleepOp.DISTIL`: a label's guide entries written as fewer by Ai.
pub const DISTIL: &str = "distil";
/// `SleepOp.CODE`.
pub const CODE: &str = "code";
/// `SleepOp.AI`.
pub const AI: &str = "ai";
/// `SleepOp.PROPOSED`.
pub const PROPOSED: &str = "proposed";
/// `SleepOp.KEPT`.
pub const KEPT: &str = "kept";
/// `SleepOp.UNDONE`.
pub const UNDONE: &str = "undone";
/// `SleepOp.REFUSED`.
pub const REFUSED: &str = "refused";

kotlinx_class! {
    /// `SleepOp`: one change of a sleep.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SleepOp {
        /// Its number in the sleep.
        "n" => pub n: i32,
        /// [`COOL`], [`MERGE`], [`RESTATE`], [`REWORD`] or [`DISTIL`].
        "kind" => pub kind: String,
        /// The playbook items it touches, `p:<id>`.
        "ids" => pub ids: Vec<String>,
        /// A merge's successor.
        "into" => pub into: String = String::new(),
        /// Why.
        "why" => pub why: String = String::new(),
        /// Each touched entry's [`rev`] when it was proposed.
        "revs" => pub revs: Map<String, String> = Map::default(),
        /// Every touched entry as it was.
        "before" => pub before: Vec<Play> = Vec::new(),
        /// [`PROPOSED`], [`KEPT`], [`UNDONE`] or [`REFUSED`].
        "status" => pub status: String = PROPOSED.to_string(),
        /// Which rule refused it.
        "refused" => pub refused: String = String::new(),
        /// The brain's records a run made.
        "records" => pub records: Vec<BrainCheck> = Vec::new(),
        /// The ones they take the place of.
        "recordsBefore" => pub records_before: Vec<BrainCheck> = Vec::new(),
        /// Ai's merge or reword: the entry as it would stand.
        "content" => pub content: Option<Play> = None,
        /// Ai's distil: the guide entries it replaces.
        "guideBefore" => pub guide_before: Vec<String> = Vec::new(),
        /// Those it writes.
        "guideAfter" => pub guide_after: Vec<String> = Vec::new(),
        /// Each old id to the new one that carries it.
        "guideForwards" => pub guide_forwards: Map<String, String> = Map::default(),
        /// Who proposed it: [`CODE`] or [`AI`].
        "by" => pub by: String = CODE.to_string(),
    }
}

impl SleepOp {
    /// `SleepOp(n, kind, ids)`: everything else at its default.
    #[must_use]
    pub fn new(n: i32, kind: &str, ids: Vec<String>) -> Self {
        Self {
            n,
            kind: kind.to_string(),
            ids,
            into: String::new(),
            why: String::new(),
            revs: Map::default(),
            before: Vec::new(),
            status: PROPOSED.to_string(),
            refused: String::new(),
            records: Vec::new(),
            records_before: Vec::new(),
            content: None,
            guide_before: Vec::new(),
            guide_after: Vec::new(),
            guide_forwards: Map::default(),
            by: CODE.to_string(),
        }
    }
}

kotlinx_class! {
    /// `TableProbe`: an entry asked for at the table, at its own position.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TableProbe {
        /// The item's id.
        "id" => pub id: String,
        /// The hand.
        "hand" => pub hand: Vec<String>,
        /// The other seat's deck.
        "against" => pub against: Option<String> = None,
        /// Going first, second, or either.
        "first" => pub first: Option<bool> = None,
    }
}

kotlinx_class! {
    /// `ChatProbe`: an item asked for in chat.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChatProbe {
        /// The item's id.
        "id" => pub id: String,
        /// The query.
        "query" => pub query: String,
    }
}

kotlinx_class! {
    /// `Probes`: frozen before anything changes.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Probes {
        /// At the table.
        "table" => pub table: Vec<TableProbe> = Vec::new(),
        /// In chat.
        "chat" => pub chat: Vec<ChatProbe> = Vec::new(),
    }
}

impl Probes {
    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.table.len() + self.chat.len()
    }
}

kotlinx_class! {
    /// `SleepScores`: the probes that pass, and the brain's size, reported and never gated.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct SleepScores {
        /// Probes passed at the table.
        "table" => pub table: i32 = 0,
        /// In chat.
        "chat" => pub chat: i32 = 0,
        /// The playbook's entries.
        "entries" => pub entries: i32 = 0,
        /// Those not cold.
        "warm" => pub warm: i32 = 0,
        /// The playbook's titles and bodies, in characters.
        "playbookChars" => pub playbook_chars: i32 = 0,
        /// The guide, in characters.
        "guideChars" => pub guide_chars: i32 = 0,
    }
}

/// `SleepRecord.LIGHT`.
pub const LIGHT: &str = "light";
/// `SleepRecord.STANDARD`: with Ai's merge and distil.
pub const STANDARD: &str = "standard";
/// `SleepRecord.DEEP`: with the answer probes too.
pub const DEEP: &str = "deep";

kotlinx_class! {
    /// `SleepRecord`: one sleep: its probes, the scores before and after, and its changeset.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SleepRecord {
        /// Its number.
        "n" => pub n: i32,
        /// The deck.
        "deck" => pub deck: String,
        /// When it began.
        "at" => pub at: i64,
        /// [`LIGHT`], [`STANDARD`] or [`DEEP`].
        "level" => pub level: String = LIGHT.to_string(),
        /// The deck's print then.
        "deckPrint" => pub deck_print: String = String::new(),
        /// The probes.
        "probes" => pub probes: Probes = Probes::default(),
        /// The scores before.
        "before" => pub before: SleepScores = SleepScores::default(),
        /// The scores with every op kept.
        "after" => pub after: SleepScores = SleepScores::default(),
        /// The changeset.
        "ops" => pub ops: Vec<SleepOp> = Vec::new(),
        /// What it spent, in dollars.
        "spent" => pub spent: f64 = 0.0,
        /// The stale items it ran again.
        "rechecked" => pub rechecked: Vec<String> = Vec::new(),
        /// The ones left for the next sleep.
        "recheckLeft" => pub recheck_left: i32 = 0,
        /// The clusters and labels Ai was shown.
        "aiShown" => pub ai_shown: i32 = 0,
        /// Those the budget did not reach.
        "notReached" => pub not_reached: i32 = 0,
        /// Whether its cost is a plan's.
        "costUnknown" => pub cost_unknown: bool = false,
        /// Deep: the questions drawn before anything changed.
        "questions" => pub questions: Vec<Question> = Vec::new(),
        /// Every ask's grade.
        "asked" => pub asked: Vec<Asked> = Vec::new(),
        /// The paired reading.
        "answers" => pub answers: Option<Reading> = None,
        /// The provider's batch, while its answers are awaited.
        "batch" => pub batch: String = String::new(),
        /// What the person was told it would cost.
        "estimate" => pub estimate: Option<f64> = None,
        /// The deck's latest exam when the sleep began, in words.
        "examBefore" => pub exam_before: String = String::new(),
        /// When that exam was.
        "examAt" => pub exam_at: i64 = 0,
    }
}

impl SleepRecord {
    /// `SleepRecord(n, deck, at)`: everything else at its default.
    #[must_use]
    pub fn new(n: i32, deck: &str, at: i64) -> Self {
        Self {
            n,
            deck: deck.to_string(),
            at,
            level: LIGHT.to_string(),
            deck_print: String::new(),
            probes: Probes::default(),
            before: SleepScores::default(),
            after: SleepScores::default(),
            ops: Vec::new(),
            spent: 0.0,
            rechecked: Vec::new(),
            recheck_left: 0,
            ai_shown: 0,
            not_reached: 0,
            cost_unknown: false,
            questions: Vec::new(),
            asked: Vec::new(),
            answers: None,
            batch: String::new(),
            estimate: None,
            exam_before: String::new(),
            exam_at: 0,
        }
    }
}

/// `BrainView`: a deck's brain as Sleep reads and changes it, each item's state and whose word it is as
/// [`super::super::brain_items`] reads them for this view.
#[derive(Debug, Clone, PartialEq)]
pub struct BrainView {
    /// The playbook, with its forwards.
    pub book: Playbook,
    /// The guide's entries.
    pub guide: Vec<String>,
    /// The evidence ledger.
    pub ledger: Vec<Proven>,
    /// The marks.
    pub marks: BrainMarks,
    /// The archive.
    pub archive: Vec<Archived>,
    /// Each item's state, by id.
    pub states: Vec<(String, BrainState)>,
    /// Whose word each item is, by id.
    pub sources: Vec<(String, &'static str)>,
    /// The brain's own check records.
    pub checks: Vec<BrainCheck>,
}

impl BrainView {
    /// `BrainView(book)`: everything else empty.
    #[must_use]
    pub fn new(book: Playbook) -> Self {
        Self {
            book,
            guide: Vec::new(),
            ledger: Vec::new(),
            marks: BrainMarks::default(),
            archive: Vec::new(),
            states: Vec::new(),
            sources: Vec::new(),
            checks: Vec::new(),
        }
    }

    /// The states by id.
    pub(crate) fn by_id(&self) -> HashMap<&str, BrainState> {
        self.states.iter().map(|(id, s)| (id.as_str(), *s)).collect()
    }
}

/// `SleepRev.of(p)`: an entry's revision, a hash of all of it, so an edit made meanwhile is seen.
#[must_use]
pub fn rev(p: &Play) -> String {
    let all = Config { encode_defaults: true, ..Config::DEFAULT };
    let written = kotlinx::encode(p, &all).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in units(&written) {
        h = (h ^ u64::from(unit)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// `SleepPaths.dir(deck)`.
#[must_use]
pub fn dir(deck: &str) -> String {
    format!("brain/{}", ai_memory::safe_id(deck))
}

/// `SleepPaths.marks(deck)`.
#[must_use]
pub fn marks_path(deck: &str) -> String {
    dir(deck) + "/items.json"
}

/// `SleepPaths.archive(deck)`.
#[must_use]
pub fn archive_path(deck: &str) -> String {
    dir(deck) + "/archive.json"
}

/// `SleepPaths.record(deck, n)`.
#[must_use]
pub fn record_path(deck: &str, n: i32) -> String {
    format!("{}/sleep/{n}.json", dir(deck))
}

/// `SleepPaths.sleeps(deck)`.
#[must_use]
pub fn sleeps_path(deck: &str) -> String {
    dir(deck) + "/sleep"
}

/// `SleepCodec.json`.
const JSON: Config =
    Config { ignore_unknown_keys: true, pretty_print: true, coerce_input_values: true, ..Config::DEFAULT };

/// Nothing for a file that is not there or is blank, else what it reads as, none when it does not.
fn read<T: Typed>(text: Option<&str>, empty: impl FnOnce() -> T) -> Option<T> {
    match text {
        Some(t) if !kotlin::is_blank(t) => kotlinx::decode(t, &JSON).ok(),
        _ => Some(empty()),
    }
}

fn written<T: Typed>(value: &T) -> Result<String, Failure> {
    kotlinx::encode(value, &JSON)
}

/// `SleepCodec.marks(text)` and `marksOrNull(text)`: none when the text is not marks, so it is never written over.
#[must_use]
pub fn read_marks(text: Option<&str>) -> Option<BrainMarks> {
    read(text, BrainMarks::default)
}

/// `SleepCodec.write(m)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write_marks(m: &BrainMarks) -> Result<String, Failure> {
    written(m)
}

/// `SleepCodec.archive(text)` and `archiveOrNull(text)`: none when the text is not an archive.
#[must_use]
pub fn read_archive(text: Option<&str>) -> Option<Vec<Archived>> {
    read(text, Vec::new)
}

/// `SleepCodec.writeArchive(a)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write_archive(a: &[Archived]) -> Result<String, Failure> {
    written(&a.to_vec())
}

/// `SleepCodec.record(text)`: none when there is none, or it does not read.
#[must_use]
pub fn read_record(text: Option<&str>) -> Option<SleepRecord> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok())
}

/// `SleepCodec.write(r)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write_record(r: &SleepRecord) -> Result<String, Failure> {
    written(r)
}
