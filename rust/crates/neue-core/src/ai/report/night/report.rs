//! A report as it is kept, `ai/nights/<deck>/<id>.json`: written once by the device whose night it was, so two devices never write one file.

use crate::ai::crew::crew_carry_on;
use crate::ai::crew::crew_log;
use crate::ai::distinct;
use crate::ai::goal::judge;
use crate::ai::goal::record as goal;
use crate::ai::memory::ai_memory;
use crate::ai::proposals::proposals;
use crate::ai::questions::tray;
use crate::ai::swarm::swarm_paths;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The folder under `<data>/ai/`.
pub const FOLDER: &str = "nights";
/// The folder of what belongs to no deck.
const GENERAL: &str = "_general";
/// The longest file that is read, in bytes. A night's own is a small part of it.
pub const LONGEST: usize = 4_000_000;
/// The most lines and things of theirs that are read of one. A night has some hundreds.
const MOST: usize = 10_000;

/// What Ai wrote, and stands.
pub const CHANGED: &str = "changed";
/// What stood in an earlier report and was taken back since.
pub const UNDONE: &str = "undone";
/// What was tried and is not there: refused, taken back at once, or left to rest.
pub const DROPPED: &str = "dropped";
/// What waits for the person.
pub const WAITS: &str = "waits";
/// What the person answered.
pub const ANSWERED: &str = "answered";
/// What was to be done and is not.
pub const LEFT: &str = "left";
/// What ended short.
pub const FAILED: &str = "failed";
/// What was changed where nothing keeps what it was.
pub const UNSEEN: &str = "unseen";
/// How far its goals are. It has no lines: [`Report::aims`] says it.
pub const GOAL: &str = "goal";
/// What it cost.
pub const SPENT: &str = "spent";
/// Every part of a report there is.
pub const PARTS: [&str; 9] = [CHANGED, UNDONE, DROPPED, WAITS, ANSWERED, LEFT, FAILED, UNSEEN, SPENT];

/// It was not there before.
pub const NEW: &str = "new";
/// It says something else.
pub const OTHER: &str = "changed";
/// Its words are the same, and a run of the app's has been set on it or taken off.
pub const CHECKED: &str = "checked";
/// It is there no more.
pub const GONE: &str = "gone";

/// A crew, by its conversation.
pub const CREW: &str = "crew";
/// A campaign of Heavy Swarm.
pub const SWARM: &str = "swarm";
/// A deck's question tray.
pub const TRAY: &str = "questions";
/// A deck's changes that Ai proposed.
pub const PROPOSALS: &str = "proposals";
/// A deck's goals.
pub const GOALS: &str = "goals";
/// The traces of Ai's runs.
pub const TRACES: &str = "traces";

kotlinx_class! {
    /// Where a line is from, and what opens it.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Place {
        /// [`CREW`], [`SWARM`], [`TRAY`], [`PROPOSALS`], [`GOALS`] or [`TRACES`].
        "kind" => pub kind: String = String::new(),
        /// Which one, by its own id.
        "of" => pub of: String = String::new(),
        /// The number of the record in it; 0 for the whole.
        "n" => pub n: i32 = 0,
    }
}

impl Place {
    /// The record `n` of the `kind` with the id `of`.
    #[must_use]
    pub fn new(kind: &str, of: &str, n: i32) -> Self {
        Self { kind: kind.to_string(), of: of.to_string(), n }
    }

    /// The file it was read from, under `<data>/ai/`, worked out and never read out of a report; none for a kind of a newer version.
    #[must_use]
    pub fn file(&self) -> Option<String> {
        match self.kind.as_str() {
            CREW => Some(format!("{}/{}/", crew_log::FOLDER, ai_memory::safe_id(&self.of))),
            SWARM => Some(format!("{}/", swarm_paths::dir(&self.of))),
            TRAY => Some(tray::path(&self.of)),
            PROPOSALS => Some(proposals::path(&self.of)),
            GOALS => Some(goal::path(&self.of)),
            TRACES => Some("traces/".to_string()),
            _ => None,
        }
    }
}

kotlinx_class! {
    /// One thing a line is about.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Item {
        /// Its id in its store.
        "id" => pub id: String,
        /// [`NEW`], [`OTHER`], [`CHECKED`] or [`GONE`]; empty where it is nothing that changes.
        "how" => pub how: String = String::new(),
        /// What it is called, in the words of [`Line::whose`]. Empty where they may be somebody else's.
        "name" => pub name: String = String::new(),
        /// The app itself had run it as it was written.
        "proven" => pub proven: bool = false,
    }
}

/// The names are Ai's.
pub const AI: &str = "ai";
/// The names are the person's.
pub const PERSON: &str = "person";
/// Claude at the desk took it back, for the person.
pub const CLAUDE: &str = "claude";
/// The names are the app's.
pub const APP: &str = "app";

kotlinx_class! {
    /// One thing the night brought, out of one record.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Line {
        /// [`CHANGED`] and the others. One of a newer version's is kept, and counted as not said.
        "part" => pub part: String,
        /// What of: a playbook's `line`, a `chapter`, a `note`, a `question`.
        "what" => pub what: String,
        /// How many, where it has no items.
        "n" => pub n: i32 = 0,
        /// Each of them.
        "items" => pub items: Vec<Item> = Vec::new(),
        /// Whose words their names are.
        "whose" => pub whose: String = APP.to_string(),
        /// Whoever wrote it had read outside the app.
        "outside" => pub outside: bool = false,
        /// When.
        "at" => pub at: i64 = 0,
        /// Where it is from.
        "from" => pub from: Place = Place::default(),
        /// On [`UNDONE`]: the number of the record, in the same place, that it takes back.
        "undoes" => pub undoes: i32 = 0,
        /// Of what was taken back: [`CLAUDE`] where the record says that it was Claude for the person; empty where it names nobody.
        "by" => pub by: String = String::new(),
        /// And why, in Claude's own words and on one line; empty where it gave no reason.
        "why" => pub why: String = String::new(),
    }
}

/// Who took something back, and why, as its record says it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hand {
    /// [`Line::by`].
    pub by: String,
    /// [`Line::why`].
    pub why: String,
}

impl Hand {
    /// Claude's for the person, with its reason.
    #[must_use]
    pub fn of_claude(why: &str) -> Self {
        Self { by: CLAUDE.to_string(), why: why.trim_matches(['\u{201c}', '\u{201d}']).to_string() }
    }
}

impl Line {
    /// Taken back by `hand`.
    #[must_use]
    pub fn by_hand(self, hand: Hand) -> Self {
        Self { by: hand.by, why: hand.why, ..self }
    }

    /// How many it speaks of.
    #[must_use]
    pub fn count(&self) -> usize {
        if self.items.is_empty() { usize::try_from(self.n).unwrap_or(0) } else { self.items.len() }
    }
}

/// A run that is the person's to take up again: the app closed under it, or it was paused.
pub const RUN: &str = "run";

/// It works still.
pub const WORKING: &str = "working";
/// It ended by itself.
pub const OVER: &str = "over";
/// Its budget ran out.
pub const BUDGET: &str = "budget";
/// It waits for the person's Go on.
pub const PAUSED: &str = "paused";
/// The person stopped it.
pub const STOPPED: &str = "stopped";
/// The app closed under it.
pub const CUT_OFF: &str = "cut-off";

kotlinx_class! {
    /// A run whose work is in the report.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Run {
        /// Where it is.
        "from" => pub from: Place,
        /// Which of its conversation's it is, by its log's name; empty for a campaign, which is one.
        "log" => pub log: String = String::new(),
        /// When it began.
        "begun" => pub begun: i64 = 0,
        /// [`WORKING`] and the others, as the report was made.
        "how" => pub how: String = String::new(),
        /// Why, where the app itself said so. A provider's words, or a model's, are not taken.
        "why" => pub why: String = String::new(),
        /// How many pieces of work it was made of.
        "tasks" => pub tasks: i32 = 0,
        /// How many of them ended done, by their own word.
        "done" => pub done: i32 = 0,
    }
}

kotlinx_class! {
    /// What the runs cost.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Cost {
        /// In US dollars, of what has a price.
        "dollars" => pub dollars: f64 = 0.0,
        /// How many calls a plan paid for.
        "plan" => pub plan: i32 = 0,
        /// How many have no price on record.
        "unpriced" => pub unpriced: i32 = 0,
    }
}

kotlinx_class! {
    /// A record that is there and could not be read as the report was made.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Unread {
        /// Which.
        "from" => pub from: Place,
        /// The parts of the report it would have spoken in.
        "hides" => pub hides: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// A goal of the deck's, and how far the night brought it, as [`crate::ai::goal`] keeps it. Its words are those of whoever set it, and a
    /// file that came by a sync was checked by nobody: each is one line here, and is shown quoted.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Aim {
        /// Its id.
        "id" => pub id: String,
        /// It, in the words of whoever set it.
        "words" => pub words: String = String::new(),
        /// Whose it is: the person's, the app's, or Claude's for them.
        "by" => pub by: String = APP.to_string(),
        /// How much of what proves it was there as the report before this one was made. Never Ai's own tick.
        "before" => pub before: i32 = 0,
        /// How much is there now.
        "proven" => pub proven: i32 = 0,
        /// Of how much.
        "of" => pub of: i32 = 0,
        /// How it stands: [`goal::OPEN`] and the others.
        "state" => pub state: String = goal::OPEN.to_string(),
        /// Why it is over; empty while it is not.
        "ended" => pub ended: String = String::new(),
        /// What comes next for it, in Ai's words; empty where those may be somebody else's.
        "next" => pub next: String = String::new(),
        /// Pieces of work done for it since.
        "tried" => pub tried: i32 = 0,
    }
}

kotlinx_class! {
    /// A report.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Report {
        /// Its own ([`id`]).
        "id" => pub id: String,
        /// The deck; empty for what belongs to none.
        "deck" => pub deck: String = String::new(),
        /// The device whose night it was, by its id.
        "on" => pub on: String,
        /// And by its name.
        "onName" => pub on_name: String = String::new(),
        /// When the last one of this device's was made, or its first run began.
        "from" => pub from: i64 = 0,
        /// When it was made.
        "to" => pub to: i64,
        /// The runs.
        "runs" => pub runs: Vec<Run> = Vec::new(),
        /// What they brought, in the order it came.
        "lines" => pub lines: Vec<Line> = Vec::new(),
        /// What they cost.
        "cost" => pub cost: Cost = Cost::default(),
        /// What could not be read.
        "unread" => pub unread: Vec<Unread> = Vec::new(),
        /// The deck's goals: every one somebody set that is open, and of the app's own those that were worked on or came to an end.
        "aims" => pub aims: Vec<Aim> = Vec::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// The folder of a deck's, under `<data>/ai/`; of what belongs to none, for an empty `deck`.
#[must_use]
pub fn dir(deck: &str) -> String {
    let safe = ai_memory::safe_id(deck);
    format!("{FOLDER}/{}", if kotlin::is_blank(&safe) { GENERAL } else { &safe })
}

/// The id of the one made at `to` on the device `on` for `deck`: no other device makes it.
#[must_use]
pub fn id(deck: &str, on: &str, to: i64) -> String {
    let print = sha256::hex_text(&format!("{}:{on}{deck}", on.len()));
    format!("{to}-{}", &print[..12])
}

impl Report {
    /// Its file, under `<data>/ai/`.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{}/{}.json", dir(&self.deck), self.id)
    }

    /// The parts something that could not be read would have spoken in.
    #[must_use]
    pub fn hidden(&self) -> Vec<String> {
        distinct(self.unread.iter().flat_map(|u| u.hides.iter().cloned()))
    }
}

/// As it is written.
///
/// # Errors
///
/// A cost that is no number.
pub fn encode(report: &Report) -> Result<String, Failure> {
    kotlinx::encode(report, &JSON)
}

/// Whether `why` is one of the app's own reasons for a run's end. Any other is a provider's word, a model's or whoever wrote the file's.
#[must_use]
pub fn is_reason(why: &str) -> bool {
    let own = [
        crew_carry_on::STOPPED,
        crew_carry_on::FAILED,
        crew_carry_on::EMPTY,
        crew_carry_on::LOCKED_OUT,
        crew_carry_on::SPENT,
        crew_carry_on::SILENT,
        crew_carry_on::UNREACHED,
        crew_carry_on::UNSAID,
    ];
    own.contains(&why) || crew_carry_on::is_short(why) || judge::is_over(why)
}

/// The report at `path` (under `<data>/ai/`), or none: it says nothing this version reads, is too long to be one, or is not the one whose
/// place that is.
#[must_use]
pub fn read(path: &str, text: &str) -> Option<Report> {
    let mut report: Report = (text.len() <= LONGEST).then(|| kotlinx::decode(text, &JSON).ok())??;
    if report.lines.iter().map(|l| l.items.len().saturating_add(1)).sum::<usize>() > MOST {
        return None;
    }
    let own = report.id == id(&report.deck, &report.on, report.to) && report.path() == path;
    for run in report.runs.iter_mut().filter(|r| !is_reason(&r.why)) {
        run.why.clear();
    }
    (own && report.cost.dollars.is_finite() && report.cost.dollars >= 0.0).then_some(report)
}
