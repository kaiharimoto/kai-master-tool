//! `core/ai/swarm/CampaignLog.kt`: a campaign's log, `ai/swarm/<id>/log.jsonl`: kai's stored data, append-only, a line that
//! does not read or a kind this build does not know passed over; and the campaign it folds to, the same however often it is
//! read.
//!
//! Parity lane: `swarm-campaign`.

use std::collections::HashMap;

use super::campaign::{PAUSED, RUNNING, STOPPED};
use crate::ai::distinct;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

kotlinx_class! {
    /// `CampaignEntry`: one line, every kind in one flat shape.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CampaignEntry {
        /// Its number.
        "n" => pub n: i32,
        /// When.
        "at" => pub at: i64,
        /// What happened ([`kinds`]).
        "kind" => pub kind: String,
        /// The unit.
        "unit" => pub unit: String = String::new(),
        /// Its kind.
        "unitKind" => pub unit_kind: String = String::new(),
        /// The part it works on, or a mark.
        "part" => pub part: String = String::new(),
        /// What it works on.
        "target" => pub target: String = String::new(),
        /// The connection.
        "connection" => pub connection: String = String::new(),
        /// Its provider.
        "provider" => pub provider: String = String::new(),
        /// Its model.
        "model" => pub model: String = String::new(),
        /// Why, or a mark's words.
        "why" => pub why: String = String::new(),
        /// What a round cost; none when it could not be priced.
        "dollars" => pub dollars: Option<f64> = None,
        /// Whether a plan paid for it.
        "plan" => pub plan: bool = false,
        /// Its drafts.
        "drafts" => pub drafts: Vec<String> = Vec::new(),
        /// The cycle.
        "cycle" => pub cycle: i32 = 0,
        /// The crew conversation it runs in.
        "crew" => pub crew: String = String::new(),
        /// The crew's task it is.
        "task" => pub task: String = String::new(),
        /// Its draft.
        "draft" => pub draft: String = String::new(),
        /// How long it worked.
        "hours" => pub hours: Option<f64> = None,
        /// How far its part's rating rose.
        "gain" => pub gain: Option<f64> = None,
    }
}

/// `CampaignKinds`.
pub mod kinds {
    /// `MADE`.
    pub const MADE: &str = "made";
    /// `CYCLE_BEGAN`.
    pub const CYCLE_BEGAN: &str = "cycle-began";
    /// `BOARD`.
    pub const BOARD: &str = "board";
    /// `PARTS`.
    pub const PARTS: &str = "parts";
    /// `PLANNED`.
    pub const PLANNED: &str = "planned";
    /// `ADMITTED`.
    pub const ADMITTED: &str = "admitted";
    /// `REFUSED`.
    pub const REFUSED: &str = "refused";
    /// `UNIT_QUEUED`.
    pub const UNIT_QUEUED: &str = "unit-queued";
    /// `UNIT_BEGAN`.
    pub const UNIT_BEGAN: &str = "unit-began";
    /// `UNIT_ENDED`.
    pub const UNIT_ENDED: &str = "unit-ended";
    /// `REQUEUED`: a unit moved off its connection, or one a restart could not take up.
    pub const REQUEUED: &str = "requeued";
    /// `HANDOVER`.
    pub const HANDOVER: &str = "handover";
    /// `GATE_DECLARED`.
    pub const GATE_DECLARED: &str = "gate-declared";
    /// `GATE_VERDICT`.
    pub const GATE_VERDICT: &str = "gate-verdict";
    /// `EXAM_SAT`.
    pub const EXAM_SAT: &str = "exam-sat";
    /// `STEER`: a mark of the person's.
    pub const STEER: &str = "steer";
    /// `PAUSED`.
    pub const PAUSED: &str = "paused";
    /// `RESUMED`.
    pub const RESUMED: &str = "resumed";
    /// `STOPPED`.
    pub const STOPPED: &str = "stopped";
    /// `SPENT`.
    pub const SPENT: &str = "spent";
    /// `WARNED`: the day's one notice.
    pub const WARNED: &str = "warned";
    /// `RATED`.
    pub const RATED: &str = "rated";
    /// `FAILED`: a step of the loop failed.
    pub const FAILED: &str = "failed";
    /// `SPOT`: the day's spot check as first drawn.
    pub const SPOT: &str = "spot";
    /// `REVIEW_WAITS`: it begins to wait for the person's review ([`super::super::failover::for_review`]).
    pub const REVIEW_WAITS: &str = "review-waits";
    /// `REVIEW_OVER`: it goes on. Neither changes its state.
    pub const REVIEW_OVER: &str = "review-over";
    /// `RESTS`: a part that only goes round in circles rests ([`super::super::rests`]); `target` is the deck and its field then.
    pub const RESTS: &str = "rests";
    /// `WAKES`: and is taken up again. Neither changes the campaign's state.
    pub const WAKES: &str = "wakes";
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// A file of one JSON object a line, as every log of a campaign's is read: a line that does not read is passed over.
pub(crate) fn lines_of<T: Typed>(text: Option<&str>) -> Vec<T> {
    let lines = kotlin::lines(text.unwrap_or_default());
    lines.into_iter().filter(|l| !kotlin::is_blank(l)).filter_map(|l| kotlinx::decode(l, &JSON).ok()).collect()
}

/// `max + 1`: the number the next line takes.
pub(crate) fn next_of(numbers: impl Iterator<Item = i32>) -> i32 {
    numbers.max().unwrap_or(0).wrapping_add(1)
}

/// One line of such a file.
pub(crate) fn line_of<T: Typed>(entry: &T) -> Result<String, Failure> {
    kotlinx::encode(entry, &JSON).map(|line| line + "\n")
}

/// `CampaignLog.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<CampaignEntry> {
    lines_of(text)
}

/// `CampaignLog.line(e)`.
///
/// # Errors
///
/// A number that is not finite.
pub fn line(e: &CampaignEntry) -> Result<String, Failure> {
    line_of(e)
}

/// `RESTORED`: why a campaign from a backup is paused.
pub const RESTORED: &str = "restored from a backup: press Go on to run it again";

/// `SwarmFiles.paused`, on the text of a log: it with the line that pauses its campaign at its end, at `now` and for `why`.
/// The two are written at once, so there is no moment at which a restored campaign could be run. A last line cut off stays alone
/// lost.
///
/// # Errors
///
/// The line could not be made.
pub fn paused(log: &str, now: i64, why: &str) -> Result<String, Failure> {
    let line = line(&entry(next(&read(Some(log))), now, kinds::PAUSED, why))?;
    let cut = !log.is_empty() && !log.ends_with('\n');
    Ok(format!("{log}{}{line}", if cut { "\n" } else { "" }))
}

/// `CampaignEntry(n, at, kind, why)`: a line with nothing else said.
#[must_use]
pub fn entry(n: i32, at: i64, kind: &str, why: &str) -> CampaignEntry {
    CampaignEntry {
        n,
        at,
        kind: kind.to_string(),
        unit: String::new(),
        unit_kind: String::new(),
        part: String::new(),
        target: String::new(),
        connection: String::new(),
        provider: String::new(),
        model: String::new(),
        why: why.to_string(),
        dollars: None,
        plan: false,
        drafts: Vec::new(),
        cycle: 0,
        crew: String::new(),
        task: String::new(),
        draft: String::new(),
        hours: None,
        gain: None,
    }
}

/// `CampaignLog.next(all)`.
#[must_use]
pub fn next(all: &[CampaignEntry]) -> i32 {
    next_of(all.iter().map(|e| e.n))
}

/// `UnitView.QUEUED`.
pub const UNIT_QUEUED: &str = "queued";
/// `UnitView.RUNNING`.
pub const UNIT_RUNNING: &str = "running";
/// `UnitView.ENDED`.
pub const UNIT_ENDED: &str = "ended";
/// `UnitView.CANCELLED`.
pub const UNIT_CANCELLED: &str = "cancelled";

/// `UnitView`: a unit as the log leaves it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnitView {
    /// Its id.
    pub unit: String,
    /// Its kind.
    pub kind: String,
    /// The part it works on.
    pub part: String,
    /// What it works on.
    pub target: String,
    /// [`UNIT_QUEUED`], [`UNIT_RUNNING`], [`UNIT_ENDED`] or [`UNIT_CANCELLED`].
    pub state: &'static str,
    /// The connection it began on.
    pub connection: String,
    /// The crew conversation it runs in.
    pub crew: String,
    /// Its drafts.
    pub drafts: Vec<String>,
    /// How many times it moved to another connection.
    pub handovers: i32,
    /// When it was queued.
    pub queued_at: i64,
    /// Why it ended.
    pub ended_why: String,
    /// The crew's task it is.
    pub task: String,
    /// Its draft.
    pub draft: String,
}

impl UnitView {
    fn drafted(&mut self, more: &[String]) {
        self.drafts = distinct(self.drafts.iter().chain(more).cloned());
    }
}

/// `CampaignView`: a campaign as its log leaves it.
#[derive(Debug, Clone, PartialEq)]
pub struct CampaignView {
    /// Running, paused or stopped.
    pub state: &'static str,
    /// The cycle it is in.
    pub cycle: i32,
    /// Its units, in the order they were first queued.
    pub units: Vec<UnitView>,
    /// Each day's priced dollars.
    pub spent: HashMap<String, f64>,
    /// Each day's connections with calls it could not price, each once.
    pub unpriced: HashMap<String, Vec<String>>,
    /// The days it warned on, each once.
    pub warned: Vec<String>,
}

impl Default for CampaignView {
    fn default() -> Self {
        Self {
            state: RUNNING,
            cycle: 0,
            units: Vec::new(),
            spent: HashMap::new(),
            unpriced: HashMap::new(),
            warned: Vec::new(),
        }
    }
}

impl CampaignView {
    /// `queued`.
    pub fn queued(&self) -> impl Iterator<Item = &UnitView> {
        self.units.iter().filter(|u| u.state == UNIT_QUEUED)
    }

    /// `running`.
    pub fn running(&self) -> impl Iterator<Item = &UnitView> {
        self.units.iter().filter(|u| u.state == UNIT_RUNNING)
    }

    /// `ended`: ended or cancelled.
    pub fn ended(&self) -> impl Iterator<Item = &UnitView> {
        self.units.iter().filter(|u| u.state == UNIT_ENDED || u.state == UNIT_CANCELLED)
    }
}

/// `CampaignFold.fold(entries, day)`: `day` names the desk's day of a moment.
#[must_use]
pub fn fold(entries: &[CampaignEntry], day: &dyn Fn(i64) -> String) -> CampaignView {
    let mut view = CampaignView::default();
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut ordered: Vec<&CampaignEntry> = entries.iter().collect();
    ordered.sort_by_key(|e| e.n);
    for e in ordered {
        let place = places.get(e.unit.as_str()).copied();
        let unit = place.and_then(|i| view.units.get_mut(i));
        match (e.kind.as_str(), unit) {
            (kinds::CYCLE_BEGAN, _) => view.cycle = view.cycle.max(e.cycle),
            (kinds::UNIT_QUEUED, was) => {
                let queued = UnitView {
                    unit: e.unit.clone(),
                    kind: e.unit_kind.clone(),
                    part: e.part.clone(),
                    target: e.target.clone(),
                    state: UNIT_QUEUED,
                    queued_at: e.at,
                    draft: e.draft.clone(),
                    ..UnitView::default()
                };
                if let Some(was) = was {
                    *was = queued;
                } else {
                    places.insert(&e.unit, view.units.len());
                    view.units.push(queued);
                }
            }
            (kinds::UNIT_BEGAN, Some(u)) => {
                u.state = UNIT_RUNNING;
                u.connection.clone_from(&e.connection);
                u.crew.clone_from(&e.crew);
                u.task.clone_from(&e.task);
            }
            (kinds::UNIT_ENDED, Some(u)) => {
                u.state = UNIT_ENDED;
                u.drafted(&e.drafts);
                u.ended_why.clone_from(&e.why);
            }
            (kinds::REQUEUED, Some(u)) => {
                u.state = UNIT_QUEUED;
                u.crew.clear();
                u.drafted(&e.drafts);
            }
            (kinds::HANDOVER, Some(u)) => u.handovers = u.handovers.wrapping_add(1),
            (kinds::PAUSED, _) if view.state != STOPPED => view.state = PAUSED,
            (kinds::RESUMED, _) if view.state != STOPPED => view.state = RUNNING,
            (kinds::STOPPED, _) => {
                view.state = STOPPED;
                view.units.iter_mut().filter(|u| u.state != UNIT_ENDED).for_each(|u| u.state = UNIT_CANCELLED);
            }
            (kinds::SPENT, _) => match e.dollars {
                Some(dollars) => *view.spent.entry(day(e.at)).or_insert(0.0) += dollars,
                None if !e.plan => {
                    let on = view.unpriced.entry(day(e.at)).or_default();
                    if !on.contains(&e.connection) {
                        on.push(e.connection.clone());
                    }
                }
                None => {}
            },
            (kinds::WARNED, _) => {
                let on = day(e.at);
                if !view.warned.contains(&on) {
                    view.warned.push(on);
                }
            }
            _ => {}
        }
    }
    view
}
