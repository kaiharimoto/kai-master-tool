//! Which crews may be cleared, and the one line that is kept of each (`docs/rust/BUGS.md`, B814). kai, 25 December 2026: "30 days
//! after a crew ends, delete its full log and its agents' conversations, and keep one summary line of it (when, what for, how it
//! ended, what it cost). A crew with changes still waiting for my Keep is never cleared."
//!
//! It is judged of what is on the disk, and what is cleared cannot be brought back, so every doubt keeps ([`Stays`]). Doing it is
//! `neue_ai::crews::clearing`'s. Rust's own: the Kotlin app clears nothing.
//!
//! The lines are in `ai/crewhistory/ended-<whose>-<month>.jsonl`, which sync as every file of history does. **Each device writes only
//! its own files**, and only at their end, so there is nothing to merge: what is known is all of them, each crew once by its id.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::crew_ends;
use super::crew_fold::{self, CrewSnapshot, TaskState, TaskView};
use super::crew_log::{self, CrewEntry};
use super::{crew_history, crew_review};

use crate::ai::chat::Usage;
use crate::ai::memory::ai_memory::safe_id;
use crate::ai::swarm::keep::draft::{self, Draft};
use crate::ai::swarm::keep::keep_journal;
use crate::ai::swarm::{campaign, campaign_log};
use crate::ai::web::one_line;
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// How long after its end, and after the last decision on what its conversation wrote, a crew is kept whole.
pub const AFTER_MS: i64 = 30 * DAY_MS;
/// How long after its first start over the Kotlin app's data this app clears nothing.
pub const FIRST_MS: i64 = 14 * DAY_MS;
/// How long after one look the next may clear.
pub const DAY_MS: i64 = 24 * 3_600_000;
/// The most one look may count of the time that went by since the highest one seen (B1787).
pub const COUNTS_MS: i64 = 7 * DAY_MS;

kotlinx_class! {
    /// A task of a crew that was cleared: how it ended, and none of its words.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EndedTask {
        /// Its id.
        "id" => pub id: String,
        /// Its role.
        "role" => pub role: String = String::new(),
        /// How it ended, as its log says it: `done`, `failed`, `cancelled` or `stopped`.
        "state" => pub state: String,
        /// When.
        "at" => pub at: i64,
    }
}

kotlinx_class! {
    /// The line kept of a crew that was cleared.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EndedCrew {
        /// Its id, of which there is one line: its conversation's folder and its log's name.
        "id" => pub id: String,
        /// Its conversation's folder.
        "conversation" => pub conversation: String,
        /// Its log's name, without its ending: the file it came from.
        "run" => pub run: String,
        /// When it began.
        "began" => pub began: i64,
        /// When its log last said anything.
        "ended" => pub ended: i64,
        /// Its profile's name.
        "profile" => pub profile: String = String::new(),
        /// What for: the first thing asked of it, cut short.
        "what" => pub what: String = String::new(),
        /// How each of its tasks ended.
        "tasks" => pub tasks: Vec<EndedTask> = Vec::new(),
        /// The one that ended last of those that stopped short.
        "short" => pub short: String = String::new(),
        /// Why it did.
        "why" => pub why: String = String::new(),
        /// Its budget's words, when that ended it.
        "limit" => pub limit: Option<String> = None,
        /// New tokens read.
        "input" => pub input: i64 = 0,
        /// Tokens written.
        "output" => pub output: i64 = 0,
        /// Tokens read from the cache.
        "cacheRead" => pub cache_read: i64 = 0,
        /// Tokens written to the cache.
        "cacheWrite" => pub cache_write: i64 = 0,
        /// What it cost.
        "costUsd" => pub cost_usd: Option<f64> = None,
        /// Some of its calls had no price.
        "unpriced" => pub unpriced: bool = false,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, explicit_nulls: false, ..Config::DEFAULT };

/// Why a crew stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stays {
    /// It is open in the app.
    Open,
    /// Its log does not read, whole.
    Unread,
    /// A newer app wrote its log.
    Newer,
    /// Its log tells of no end, or it could be taken up again.
    NotOver,
    /// It says something of a day that has not come.
    Future,
    /// It ended, or something it wrote was decided, less than thirty days ago, by its own times or by those this device counted.
    Recent,
    /// Something its conversation wrote waits for the person, or that cannot be told.
    Waiting,
    /// It is of a unit of Heavy Swarm's that has not ended, or of which no campaign tells.
    Campaign,
    /// An earlier crew of its conversation stays, which would be taken for its last.
    Earlier,
}

/// What stands around a conversation's crews.
#[derive(Debug, Clone, Default)]
pub struct Around {
    /// One of them is open in the app.
    pub open: bool,
    /// The record of what they wrote.
    pub writes: Writes,
    /// The unit of Heavy Swarm's they are of.
    pub unit: Unit,
    /// Those this device has had before it, ended, for thirty days of its own count, by their logs' names ([`Looks::long`]).
    pub long: BTreeSet<String>,
}

/// How a conversation's crews stand to Heavy Swarm, whose units write drafts in their campaign's folder and nothing in `wrote.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// They are of none.
    None,
    /// They are of a unit that ended long ago, and nothing it drafted waits.
    Ended,
    /// They are of one that keeps them.
    Stays(Stays),
}

impl Default for Unit {
    /// What nobody asked is no end.
    fn default() -> Self {
        Self::Stays(Stays::Campaign)
    }
}

/// `wrote.json`, as it is on the disk.
#[derive(Debug, Clone, Default)]
pub enum Writes {
    /// There is none: they wrote nothing.
    #[default]
    None,
    /// It is there and does not read.
    Unread,
    /// Its words, and when it was last written: every decision writes it.
    Read(String, Option<i64>),
}

/// A crew by its log.
#[derive(Debug, Clone)]
pub struct Logged {
    /// Its log's name, without its ending.
    pub run: String,
    /// When it began, by that name.
    pub began: i64,
    /// The log; none when it is there and does not read.
    pub text: Option<String>,
}

/// Each crew of the conversation whose folder is `folder`, the earliest first: the line to be kept of it once it may be cleared at
/// `now`, or why it stays.
#[must_use]
pub fn judge(folder: &str, crews: &[Logged], around: &Around, now: i64) -> Vec<(String, Result<EndedCrew, Stays>)> {
    let whole = conversation(around, now);
    let mut crews: Vec<&Logged> = crews.iter().collect();
    crews.sort_by(|a, b| a.began.cmp(&b.began).then_with(|| a.run.cmp(&b.run)));
    let mut out: Vec<(String, Result<EndedCrew, Stays>)> = Vec::new();
    for crew in &crews {
        let one = whole.and_then(|()| ended(folder, crew, around, now));
        out.push((crew.run.clone(), one));
    }
    // One that does not read may name any task, whose transcript is then not known to be the others'.
    if let Some(why) = out.iter().find_map(|(_, one)| one.as_ref().err().filter(|w| **w <= Stays::Newer).copied()) {
        for (_, one) in &mut out {
            *one = Err(one.as_ref().err().copied().unwrap_or(why));
        }
    }
    // The latest log of a conversation is the crew it has: were it gone, an earlier one would be.
    if out.iter().rev().skip(1).any(|(_, one)| one.is_err())
        && let Some((_, last)) = out.last_mut().filter(|(_, one)| one.is_ok())
    {
        *last = Err(Stays::Earlier);
    }
    out
}

/// What keeps every crew of a conversation.
fn conversation(around: &Around, now: i64) -> Result<(), Stays> {
    if around.open {
        return Err(Stays::Open);
    }
    if let Unit::Stays(why) = around.unit {
        return Err(why);
    }
    match &around.writes {
        Writes::None => Ok(()),
        Writes::Unread | Writes::Read(_, None) => Err(Stays::Waiting),
        Writes::Read(text, Some(changed)) => {
            let writes = crew_review::readable(Some(text)).ok_or(Stays::Waiting)?;
            let decided = [crew_review::KEPT, crew_review::UNDONE];
            if writes.iter().any(|w| !decided.contains(&w.state.as_str())) {
                return Err(Stays::Waiting);
            }
            old(writes.iter().map(|w| w.at).fold(*changed, i64::max), now)
        }
    }
}

/// Whether what was at `at` is thirty days ago.
fn old(at: i64, now: i64) -> Result<(), Stays> {
    if at > now {
        Err(Stays::Future)
    } else if now.saturating_sub(at) < AFTER_MS {
        Err(Stays::Recent)
    } else {
        Ok(())
    }
}

/// Every kind of entry this app writes and the last Kotlin one did.
const KINDS: [&str; 22] = [
    crew_log::SPAWNED,
    crew_log::STARTED,
    crew_log::PROGRESS,
    crew_log::NOTE,
    crew_log::SPENT,
    crew_log::REPORT,
    crew_log::ENDED,
    crew_log::CLAIMED,
    crew_log::CONFLICT,
    crew_log::RELEASED,
    crew_log::PROFILE,
    crew_log::BUDGET,
    crew_log::RESUMED,
    crew_log::PART,
    crew_log::ALIVE,
    crew_log::TRANSCRIPT_FULL,
    crew_log::ROOT_BUSY,
    crew_log::ROOT_IDLE,
    crew_log::ROOT_WAITING,
    crew_log::ROOT_WOKE,
    crew_log::WAITING,
    crew_log::ANSWERED,
];
/// The states an entry may give.
const STATES: [&str; 8] = [
    crew_log::DONE,
    crew_log::FAILED,
    crew_log::CANCELLED,
    crew_log::STOPPED,
    crew_log::ASKED,
    crew_log::GOING_ON,
    crew_log::CLOSED,
    crew_log::OVER,
];
/// And the names of what it says.
const NAMES: [&str; 20] = [
    "seq",
    "at",
    "from",
    "to",
    "kind",
    "text",
    "role",
    "parent",
    "steps",
    "state",
    "input",
    "output",
    "cacheRead",
    "cacheWrite",
    "costUsd",
    "lane",
    "model",
    "claims",
    "served",
    "why",
];

/// Every entry of a log, or why it is not to be judged: one that [`crew_log::read`] would pass over is a reason.
fn entries(text: &str) -> Result<Vec<CrewEntry>, Stays> {
    // Cut off in the middle of a line, or of a letter.
    if !text.ends_with('\n') || text.contains('\u{fffd}') {
        return Err(Stays::Unread);
    }
    let mut out = Vec::new();
    for line in kotlin::lines(text).into_iter().filter(|line| !kotlin::is_blank(line)) {
        let Ok(Element::Object(said)) = json::parse_strict(line) else { return Err(Stays::Unread) };
        let one = crew_log::read(line).into_iter().next().ok_or(Stays::Unread)?;
        if !KINDS.contains(&one.kind.as_str())
            || one.state.as_ref().is_some_and(|state| !STATES.contains(&state.as_str()))
            || !said.keys().all(|name| NAMES.contains(&name))
        {
            return Err(Stays::Newer);
        }
        out.push(one);
    }
    Ok(out)
}

/// The line of one crew, once its own log tells that it ended thirty days ago and that nothing takes it up again.
fn ended(folder: &str, crew: &Logged, around: &Around, now: i64) -> Result<EndedCrew, Stays> {
    let all = entries(crew.text.as_deref().ok_or(Stays::Unread)?)?;
    let last = all.iter().map(|e| e.at).max().ok_or(Stays::NotOver)?;
    if crew.began <= 0 || all.iter().any(|e| e.at <= 0) {
        return Err(Stays::Unread);
    }
    let s = crew_fold::fold(&all, true);
    // The panel's own scouts have no profile, and their crew no other end than each of theirs. Nor has a unit's of Heavy Swarm: it has
    // no root to answer, its log never says that its run is over, and its campaign's says that the unit is.
    let unit = around.unit == Unit::Ended;
    let over = s.over || !s.tasks.is_empty() && (s.profile.is_none() || unit);
    // A task that was stopped could be taken up again, but for one of a unit that has ended since.
    let stopped = |t: &TaskView| t.state == TaskState::Stopped && t.resumable && !unit;
    let waits = |t: &TaskView| !t.state.ended() || stopped(t) || t.ended_at.is_none();
    if !over || s.asking.is_some() || s.tasks.iter().any(waits) {
        return Err(Stays::NotOver);
    }
    old(last.max(crew.began), now)?;
    if !around.long.contains(&crew.run) {
        return Err(Stays::Recent);
    }
    let line = of(folder, crew, &all, &s, last);
    // A cost no line can hold keeps the log that does.
    line_of(&line).map_err(|_| Stays::Unread)?;
    Ok(line)
}

fn state(of: TaskState) -> &'static str {
    match of {
        TaskState::Done => crew_log::DONE,
        TaskState::Cancelled => crew_log::CANCELLED,
        TaskState::Stopped => crew_log::STOPPED,
        _ => crew_log::FAILED,
    }
}

fn of(folder: &str, crew: &Logged, all: &[CrewEntry], s: &CrewSnapshot, last: i64) -> EndedCrew {
    let short = s.tasks.iter().filter(|t| t.state != TaskState::Done && !kotlin::is_blank(&t.why));
    // The first of several that ended together, as the crews' list has it.
    let short = short.rev().max_by_key(|t| t.ended_at.unwrap_or(0));
    let cut = |text: &str, most: usize| one_line::of(text, most, true);
    let asked = all.iter().find(|e| e.kind == crew_log::SPAWNED).map(|e| cut(&e.text, 160));
    EndedCrew {
        id: id(folder, &crew.run),
        conversation: folder.to_string(),
        run: crew.run.clone(),
        began: crew.began,
        ended: last,
        profile: s.profile.as_ref().map(|p| cut(&p.name, 80)).unwrap_or_default(),
        what: asked.unwrap_or_default(),
        tasks: s
            .tasks
            .iter()
            .map(|t| EndedTask {
                id: t.id.clone(),
                role: t.role.clone(),
                state: state(t.state).to_string(),
                at: t.ended_at.unwrap_or(last),
            })
            .collect(),
        short: short.map(|t| t.id.clone()).unwrap_or_default(),
        why: short.map(|t| cut(&t.why, crew_ends::WHY_MAX)).unwrap_or_default(),
        limit: s.limit.as_ref().map(|words| cut(words, crew_ends::WHY_MAX)),
        input: s.spent.input,
        output: s.spent.output,
        cache_read: s.spent.cache_read,
        cache_write: s.spent.cache_write,
        cost_usd: s.spent.cost_usd,
        unpriced: s.unpriced,
    }
}

impl EndedCrew {
    /// It as the crews' readers know one, with none of its words but the last reason: the same tasks, ends and costs.
    #[must_use]
    pub fn snapshot(&self) -> CrewSnapshot {
        let task = |t: &EndedTask| {
            let why = if t.id == self.short { self.why.clone() } else { String::new() };
            let how = match t.state.as_str() {
                crew_log::DONE => TaskState::Done,
                crew_log::CANCELLED => TaskState::Cancelled,
                crew_log::STOPPED => TaskState::Stopped,
                _ => TaskState::Failed,
            };
            TaskView {
                id: t.id.clone(),
                parent: crew_log::ROOT.to_string(),
                role: t.role.clone(),
                brief: String::new(),
                steps: 0,
                state: how,
                progress: String::new(),
                spent: Usage::default(),
                report: String::new(),
                why,
                spawned_at: self.began,
                ended_at: Some(t.at),
                lane: String::new(),
                model: String::new(),
                served: String::new(),
                part: String::new(),
                resumable: false,
                waiting_on: None,
                claims: Vec::new(),
                waiting_for: None,
            }
        };
        CrewSnapshot {
            tasks: self.tasks.iter().map(task).collect(),
            spent: Usage {
                input: self.input,
                output: self.output,
                cache_read: self.cache_read,
                cache_write: self.cache_write,
                cost_usd: self.cost_usd,
                advisor_read: 0,
            },
            limit: self.limit.clone(),
            begun_at: self.began,
            unpriced: self.unpriced,
            over: true,
            ..CrewSnapshot::default()
        }
    }
}

/// A crew's id among the lines.
#[must_use]
pub fn id(folder: &str, run: &str) -> String {
    format!("{folder}/{run}")
}

/// The folder a conversation's crews are in, by its name.
#[must_use]
pub fn folder_of(conversation: &str) -> String {
    safe_id(conversation)
}

/// A campaign's own records, as they are on the disk.
#[derive(Debug, Clone, Default)]
pub struct Campaigned {
    /// Its log; none where there is none, or it does not read.
    pub log: Option<String>,
    /// Its drafts, each by its file's name without its ending, with its words; none for one that does not read.
    pub drafts: Vec<(String, Option<String>)>,
    /// Its journal; none when it is there and does not read.
    pub journal: Option<String>,
}

/// A unit whose crew a conversation is, as its campaign's records tell it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitCrew {
    /// Its drafts, by their files' names.
    pub drafts: Vec<String>,
    /// Why it stays whatever its drafts say.
    pub stays: Option<Stays>,
    /// When its campaign last said anything of it, or anything of its was decided.
    pub last: i64,
}

/// The units a campaign's log names, each by the folder of every crew it ran in: a unit that was queued again has several, and all of
/// them wait for its end.
#[must_use]
pub fn units(of: &Campaigned) -> HashMap<String, UnitCrew> {
    let Some(log) = &of.log else { return HashMap::new() };
    let entries = campaign_log::read(Some(log));
    let view = campaign_log::fold(&entries, &|_| String::new());
    // A campaign that was stopped is so for good: a unit it cut off is queued again after that, and never begins.
    let stopped = view.state == campaign::STOPPED;
    let over: HashSet<&str> = view.ended().map(|u| u.unit.as_str()).collect();
    let journal = keep_journal::read(of.journal.as_deref());
    let read: Vec<(&String, Option<Draft>)> =
        of.drafts.iter().map(|(name, text)| (name, draft::read(text.as_deref()))).collect();
    // One that does not read may be any unit's, and wait.
    let unread = of.journal.is_none() || read.iter().any(|(_, draft)| draft.is_none());
    let mut out: HashMap<String, UnitCrew> = HashMap::new();
    for unit in entries.iter().filter(|e| !e.crew.is_empty()).map(|e| e.unit.as_str()).collect::<HashSet<_>>() {
        let own = || entries.iter().filter(|e| e.unit == unit);
        let named =
            own().flat_map(|e| e.drafts.iter().chain([&e.draft])).filter(|id| !id.is_empty()).map(|id| safe_id(id));
        let theirs =
            read.iter().filter(|(_, d)| d.as_ref().is_some_and(|d| d.unit == unit)).map(|(name, _)| (*name).clone());
        let mut drafts: Vec<String> = named.chain(theirs).collect();
        drafts.sort_unstable();
        drafts.dedup();
        let decided = journal.iter().filter(|e| e.unit == unit || drafts.contains(&safe_id(&e.draft))).map(|e| e.at);
        let stays = if !log.ends_with('\n') {
            Some(Stays::Unread)
        } else if !stopped && !over.contains(unit) {
            Some(Stays::Campaign)
        } else {
            unread.then_some(Stays::Waiting)
        };
        let last = own().map(|e| e.at).chain(decided).max().unwrap_or(i64::MAX);
        let crew = UnitCrew { drafts, stays, last };
        for e in own().filter(|e| !e.crew.is_empty()) {
            let twice = out.insert(safe_id(&e.crew), crew.clone()).is_some_and(|was| was != crew);
            if twice {
                out.insert(safe_id(&e.crew), UnitCrew { stays: Some(Stays::Campaign), ..crew.clone() });
            }
        }
    }
    out
}

/// How the unit `crew` stands at `now`, with each of its drafts as it is on the disk now, and when that was last written: a decision
/// writes the draft it is about. None of a draft is one that is not there, or does not read.
#[must_use]
pub fn unit(crew: Option<&UnitCrew>, drafts: &[Option<(String, i64)>], now: i64) -> Unit {
    let Some(crew) = crew else { return Unit::Stays(Stays::Campaign) };
    if let Some(why) = crew.stays {
        return Unit::Stays(why);
    }
    // Every unit has a draft from the start: one that is nowhere is no word that nothing waits.
    if drafts.is_empty() {
        return Unit::Stays(Stays::Waiting);
    }
    let mut last = crew.last;
    for one in drafts {
        let read = one.as_ref().and_then(|(text, changed)| Some((draft::read(Some(text))?, *changed)));
        match read {
            Some((d, changed)) if draft::SETTLED.contains(&d.state.as_str()) => last = last.max(changed).max(d.at),
            _ => return Unit::Stays(Stays::Waiting),
        }
    }
    old(last, now).map_or_else(Unit::Stays, |()| Unit::Ended)
}

const BEGINS: &str = "ended-";
const ENDS: &str = ".jsonl";

/// The file that the device known here as `whose` writes its lines of `now` in: another each thirty days, so that no sync sends more
/// than those again.
#[must_use]
pub fn file(whose: &str, now: i64) -> String {
    format!("{FOLDER}/{BEGINS}{whose}-{}{ENDS}", now.div_euclid(AFTER_MS))
}

/// Whether a file in the folder of histories is one of lines.
#[must_use]
pub fn is_file(name: &str) -> bool {
    name.starts_with(BEGINS) && name.ends_with(ENDS)
}

/// Whether it is one that the device known here as `whose` wrote.
#[must_use]
pub fn is_of(name: &str, whose: &str) -> bool {
    let month =
        name.strip_prefix(BEGINS).and_then(|rest| rest.strip_prefix(whose)?.strip_prefix('-')?.strip_suffix(ENDS));
    !whose.is_empty() && month.is_some_and(|month| month.parse::<i64>().is_ok())
}

/// The folder they are in, among the histories.
pub const FOLDER: &str = crew_history::FOLDER;

/// Its line, without the end of one.
///
/// # Errors
///
/// A cost that is no number.
pub fn line_of(crew: &EndedCrew) -> Result<String, Failure> {
    kotlinx::encode(crew, &JSON)
}

/// Every line of `text` that reads, in order.
#[must_use]
pub fn read(text: &str) -> Vec<EndedCrew> {
    kotlin::lines(text)
        .into_iter()
        .filter(|line| !kotlin::is_blank(line))
        .filter_map(|line| kotlinx::decode(line, &JSON).ok())
        .collect()
}

/// Every crew of `files`' words once, by its id: the first line there is of it.
#[must_use]
pub fn all<'a>(files: impl IntoIterator<Item = &'a str>) -> Vec<EndedCrew> {
    let mut seen = HashSet::new();
    files.into_iter().flat_map(read).filter(|crew| seen.insert(crew.id.clone())).collect()
}

/// What is said of one where its conversation is shown.
#[must_use]
pub fn words(crew: &EndedCrew, day: &str) -> String {
    let ended = crew_ends::crew_line(&crew.conversation, &crew.snapshot());
    let how = ended.strip_prefix(&format!("crew {} ", crew.conversation)).unwrap_or(&ended).to_string();
    let what = if crew.what.is_empty() { String::new() } else { format!(" \u{b7} {}", crew.what) };
    format!("{day} \u{b7} {how}{what}")
}

kotlinx_class! {
    /// A crew that this device saw ended, and since when by its own count (B1787). What was said and decided is told by its being
    /// another, never by its being later: a clock that is behind writes earlier times.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Had {
        /// Its id.
        "id" => pub id: String,
        /// How long its log is, in bytes.
        "said" => pub said: i64,
        /// When what its conversation or its unit wrote was last written, by the files' own times.
        "decided" => pub decided: i64,
        /// [`Looks::counted`] as it was first seen so.
        "from" => pub from: i64 = 0,
    }
}

kotlinx_class! {
    /// What this device keeps of its clearing: `ai/crews/clearing.json`, which is never sent.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Looks {
        /// When it first looked.
        "since" => pub since: i64,
        /// When it last did.
        "looked" => pub looked: i64,
        /// What its own files are named by.
        "whose" => pub whose: String = String::new(),
        /// The person was told of the first crews cleared.
        "told" => pub told: bool = false,
        /// The time counted from look to look, in milliseconds, which no clock can hurry by more than [`COUNTS_MS`] at once.
        "counted" => pub counted: i64 = 0,
        /// The highest time any look has seen, which the next counts from: a clock put on and back wins nothing by it.
        "highest" => pub highest: i64 = 0,
        /// The crews that only their age kept at the last look.
        "had" => pub had: Vec<Had> = Vec::new(),
    }
}

/// Where those are.
pub const LOOKS: &str = "crews/clearing.json";

impl Looks {
    /// What is kept; none when it does not read.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        kotlinx::decode(text, &JSON).ok()
    }

    /// Its words.
    #[must_use]
    pub fn words(&self) -> String {
        kotlinx::encode(self, &JSON).unwrap_or_default()
    }

    /// The look at `now` after this one, and whether it may clear: a day after the last, never within [`FIRST_MS`] of the first here
    /// nor of `began`, the first start over the Kotlin app's data. A clock that jumped is believed by neither: after more than
    /// [`FIRST_MS`] with no look, or a look in the future, it is a day later that clears. None before a day is over.
    #[must_use]
    pub fn next(&self, now: i64, began: Option<i64>) -> Option<(Self, bool)> {
        let since = self.since.min(now);
        let gone = now.saturating_sub(self.looked);
        if (0..DAY_MS).contains(&gone) {
            return None;
        }
        let known = (DAY_MS..=FIRST_MS).contains(&gone);
        let first = began.map_or(since, |began| began.max(since));
        let may = known && self.since <= now && now.saturating_sub(first) >= FIRST_MS;
        // So far from the highest, on or back, one of the two was no time to go by: it is begun again from this one, and nothing counted.
        let ahead = now.saturating_sub(self.highest);
        let (highest, went) = if ahead.saturating_abs() > FIRST_MS {
            (now, 0)
        } else {
            (self.highest.max(now), ahead.clamp(0, COUNTS_MS))
        };
        let counted = self.counted.saturating_add(went);
        Some((Self { since, looked: now, counted, highest, ..self.clone() }, may))
    }

    /// Whether this device has had the crew `of` before it, as it is, for thirty counted days.
    #[must_use]
    pub fn long(&self, of: &Had) -> bool {
        self.noted(of).is_some_and(|had| self.counted.saturating_sub(had.from) >= AFTER_MS)
    }

    /// What is to be kept of the crew `of` after a look that judged it so: since when it is as it is, or none where more than its age
    /// keeps it. One that is open in the app goes on being counted, and is not begun.
    #[must_use]
    pub fn note(&self, of: &Had, judged: Result<(), Stays>) -> Option<Had> {
        let was = self.noted(of).cloned();
        match judged {
            Ok(()) | Err(Stays::Recent | Stays::Earlier) => {
                Some(was.unwrap_or(Had { from: self.counted, ..of.clone() }))
            }
            Err(Stays::Open) => was,
            Err(_) => None,
        }
    }

    fn noted(&self, of: &Had) -> Option<&Had> {
        self.had.iter().find(|had| had.id == of.id && had.said == of.said && had.decided == of.decided)
    }
}
