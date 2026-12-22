//! `core/ai/crew/CrewFold.kt`: a crew's log folded into its state, and what each reader of it is shown. Never stored
//! beside it.
//!
//! Parity lane: `crew-log`.

use super::crew_log::{self, CrewEntry, ROOT};
use super::run_profile::{self, RunProfile};
use crate::ai::chat::Usage;

/// `TaskState`: where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskState {
    /// It waits its turn.
    Queued,
    /// It works.
    Running,
    /// Done.
    Done,
    /// Failed.
    Failed,
    /// Cancelled.
    Cancelled,
    /// Begun and never ended: the app closed under it.
    Stopped,
}

impl TaskState {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Queued => "waiting its turn",
            Self::Running => "working",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Stopped => "stopped",
        }
    }

    /// `ended`.
    #[must_use]
    pub fn ended(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

/// `TaskView`: one task as the log tells it.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskView {
    /// Its id.
    pub id: String,
    /// Who started it.
    pub parent: String,
    /// Its role.
    pub role: String,
    /// Its brief.
    pub brief: String,
    /// The rounds of tools it may take.
    pub steps: i32,
    /// Where it stands.
    pub state: TaskState,
    /// Its latest line of progress.
    pub progress: String,
    /// What it spent.
    pub spent: Usage,
    /// Its report.
    pub report: String,
    /// Why it failed or was cancelled.
    pub why: String,
    /// When it was started.
    pub spawned_at: i64,
    /// When it ended.
    pub ended_at: Option<i64>,
    /// The lane it runs in.
    pub lane: String,
    /// The model its route resolved to.
    pub model: String,
    /// The model the provider last said answered it.
    pub served: String,
    /// The part it last began.
    pub part: String,
    /// False once its transcript passed its cap.
    pub resumable: bool,
    /// The question it waits on.
    pub waiting_on: Option<String>,
    /// What it claimed.
    pub claims: Vec<String>,
    /// What it waits for before it can begin.
    pub waiting_for: Option<String>,
}

/// `CrewSnapshot`: a crew's state at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct CrewSnapshot {
    /// Its tasks, in the order they were spawned.
    pub tasks: Vec<TaskView>,
    /// What all of them spent.
    pub spent: Usage,
    /// The last entry's place.
    pub last_seq: i32,
    /// The profile it runs under.
    pub profile: Option<RunProfile>,
    /// Its budget's words once it is spent.
    pub limit: Option<String>,
    /// The budget's question, while it waits for the person.
    pub asking: Option<String>,
    /// What was spent after the budget's stop.
    pub overrun: Usage,
    /// When it began under its profile.
    pub begun_at: i64,
    /// A call spent with no price.
    pub unpriced: bool,
    /// The time it waited on the person's answer to the budget's question.
    pub paused_ms: i64,
    /// Its run is over.
    pub over: bool,
    /// Why, when its log says.
    pub over_why: Option<String>,
}

impl Default for CrewSnapshot {
    /// `CrewSnapshot.EMPTY`.
    fn default() -> Self {
        fold(&[], true)
    }
}

impl CrewSnapshot {
    /// `task(id)`.
    #[must_use]
    pub fn task(&self, id: &str) -> Option<&TaskView> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// `active`: the tasks not yet ended.
    pub fn active(&self) -> impl Iterator<Item = &TaskView> {
        self.tasks.iter().filter(|t| !t.state.ended())
    }

    /// `children(id)`.
    pub fn children<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a TaskView> {
        self.tasks.iter().filter(move |t| t.parent == id)
    }

    /// `depth(id)`: how far a task is from the root; one the root started is 1.
    #[must_use]
    pub fn depth(&self, id: &str) -> i32 {
        let mut deep = 0_i32;
        let mut at = Some(id);
        while let Some(here) = at.filter(|h| *h != ROOT && usize::try_from(deep).is_ok_and(|d| d <= self.tasks.len())) {
            at = self.task(here).map(|t| t.parent.as_str());
            deep += 1;
        }
        deep
    }
}

/// `CrewFold.fold(entries, live)`: read back later (not live), a task begun and never ended is [`TaskState::Stopped`].
#[must_use]
pub fn fold(entries: &[CrewEntry], live: bool) -> CrewSnapshot {
    let mut s = CrewSnapshot {
        tasks: Vec::new(),
        spent: Usage::default(),
        last_seq: 0,
        profile: None,
        limit: None,
        asking: None,
        overrun: Usage::default(),
        begun_at: 0,
        unpriced: false,
        paused_ms: 0,
        over: false,
        over_why: None,
    };
    let mut asked_at = 0_i64;
    for e in entries {
        s.last_seq = s.last_seq.max(e.seq);
        match e.kind.as_str() {
            crew_log::SPAWNED => spawned(&mut s.tasks, e),
            crew_log::PROFILE => {
                s.profile = Some(run_profile::decode(Some(&e.text)));
                s.begun_at = e.at;
            }
            crew_log::BUDGET => {
                let state = e.state.as_deref();
                if s.asking.is_some() && state != Some(crew_log::ASKED) {
                    s.paused_ms = s.paused_ms.wrapping_add(e.at.wrapping_sub(asked_at).max(0));
                }
                s.asking = None;
                match state {
                    Some(crew_log::ASKED) => {
                        s.asking = Some(e.text.clone());
                        asked_at = e.at;
                    }
                    Some(crew_log::STOPPED) => s.limit = Some(e.text.clone()),
                    Some(crew_log::OVER) => {
                        s.over = true;
                        s.over_why.clone_from(&e.why);
                    }
                    _ => {}
                }
            }
            kind => {
                let used = Usage {
                    input: e.input,
                    output: e.output,
                    cache_read: e.cache_read,
                    cache_write: e.cache_write,
                    cost_usd: e.cost_usd,
                    advisor_read: 0,
                };
                if kind == crew_log::SPENT {
                    s.spent = s.spent.plus(&used);
                    if s.limit.is_some() {
                        s.overrun = s.overrun.plus(&used);
                    }
                    let tokens = e.input.wrapping_add(e.output).wrapping_add(e.cache_read).wrapping_add(e.cache_write);
                    s.unpriced |= e.cost_usd.is_none() && tokens > 0;
                }
                let of = if kind == crew_log::ANSWERED { &e.to } else { &e.from };
                if let Some(t) = s.tasks.iter_mut().find(|t| t.id == *of) {
                    told(t, e, &used);
                }
            }
        }
    }
    if !live {
        s.asking = None;
        for t in s.tasks.iter_mut().filter(|t| !t.state.ended()) {
            t.state = TaskState::Stopped;
        }
    }
    s
}

/// A task spawned; an id spawned again stands where it first did.
fn spawned(tasks: &mut Vec<TaskView>, e: &CrewEntry) {
    let task = TaskView {
        id: e.from.clone(),
        parent: e.parent.clone().unwrap_or_else(|| ROOT.to_string()),
        role: e.role.clone().unwrap_or_default(),
        brief: e.text.clone(),
        steps: e.steps.unwrap_or(0),
        state: TaskState::Queued,
        progress: String::new(),
        spent: Usage::default(),
        report: String::new(),
        why: String::new(),
        spawned_at: e.at,
        ended_at: None,
        lane: e.lane.clone().unwrap_or_default(),
        model: e.model.clone().unwrap_or_default(),
        served: String::new(),
        part: String::new(),
        resumable: true,
        waiting_on: None,
        claims: e.claims.clone().unwrap_or_default(),
        waiting_for: None,
    };
    match tasks.iter_mut().find(|t| t.id == e.from) {
        Some(was) => *was = task,
        None => tasks.push(task),
    }
}

/// What an entry says of its task.
fn told(t: &mut TaskView, e: &CrewEntry, used: &Usage) {
    let text = || e.text.clone();
    match e.kind.as_str() {
        crew_log::STARTED => t.state = TaskState::Running,
        crew_log::CONFLICT => t.waiting_for = Some(text()),
        crew_log::CLAIMED => t.waiting_for = None,
        crew_log::RESUMED => {
            t.state = TaskState::Running;
            t.why = String::new();
            t.ended_at = None;
        }
        crew_log::PART => t.part = text(),
        crew_log::TRANSCRIPT_FULL => t.resumable = false,
        crew_log::WAITING => t.waiting_on = Some(text()),
        crew_log::ANSWERED => t.waiting_on = None,
        crew_log::PROGRESS => t.progress = text(),
        crew_log::SPENT => {
            t.spent = t.spent.plus(used);
            served(t, e);
        }
        crew_log::REPORT => t.report = text(),
        crew_log::ENDED => {
            served(t, e);
            t.state = match e.state.as_deref() {
                Some(crew_log::DONE) => TaskState::Done,
                Some(crew_log::CANCELLED) => TaskState::Cancelled,
                Some(crew_log::STOPPED) => TaskState::Stopped,
                _ => TaskState::Failed,
            };
            t.why = if t.state == TaskState::Done { String::new() } else { text() };
            t.ended_at = Some(e.at);
            t.waiting_on = None;
        }
        // A note, or a kind of a newer build's: nothing to fold.
        _ => {}
    }
}

fn served(t: &mut TaskView, e: &CrewEntry) {
    if let Some(served) = &e.served {
        t.served.clone_from(served);
    }
}

/// `CrewView.inbox(entries, id, after)`: the notes sent to a task, and its children's reports and ends.
#[must_use]
pub fn inbox<'a>(entries: &'a [CrewEntry], id: &str, after: i32) -> Vec<&'a CrewEntry> {
    let kept = [crew_log::NOTE, crew_log::REPORT, crew_log::ENDED];
    entries.iter().filter(|e| e.seq > after && e.to == id && kept.contains(&e.kind.as_str())).collect()
}

/// `CrewView.footer(unread)`: what a tool's answer carries when its caller has unread messages.
#[must_use]
pub fn footer(unread: usize) -> String {
    match unread {
        0 => String::new(),
        1 => "\n\n(1 new message: agent_inbox to read it.)".to_string(),
        n => format!("\n\n({n} new messages: agent_inbox to read them.)"),
    }
}
