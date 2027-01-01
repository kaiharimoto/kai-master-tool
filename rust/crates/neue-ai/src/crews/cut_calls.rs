//! What a call that was cut off costs its crew (LATER 39, [`crate::counted`]): what the app ended under is worked out from the log and
//! the transcript as the crew is read again, and what a person reads of it.
//!
//! What a tool asked of a model of its own is counted as it goes ([`super::beside`]), and says nothing of a task's own calls.

use neue_core::ai::chat::{ChatTurn, Role, Usage};
use neue_core::ai::compaction;
use neue_core::ai::crew::crew_engine::CutCall;
use neue_core::ai::crew::crew_fold::{self, TaskState};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::{agent_role, schedules};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::stored::generated::AiConnection;

use super::running::{API, CLI, Crews, runs_as_cli};
pub use crate::counted::{AT_LEAST, RECKONED};
use crate::counted::{Before, Cut, read};

/// What the log says of a call that was asked beside a task's own conversation, or the root's.
pub const BESIDE: &str = "asked beside its conversation";

/// The same of a video, by a model that the price list does not have: it counts as nothing in a budget of dollars, and the person is told.
pub const UNPRICED: &str = "a video, asked beside its conversation and not priced";

/// Whether `e` is a call of `from`'s own conversation, cut off or not.
fn is_own(e: &CrewEntry, from: &str) -> bool {
    e.kind == crew_log::SPENT && e.from == from && e.text != BESIDE && e.text != UNPRICED
}

fn usage_of(e: &CrewEntry) -> Usage {
    Usage {
        input: e.input,
        output: e.output,
        cache_read: e.cache_read,
        cache_write: e.cache_write,
        cost_usd: e.cost_usd,
        ..Usage::default()
    }
}

/// Whether `e` is a call that was cut off and reckoned.
pub fn is_cut(e: &CrewEntry) -> bool {
    e.kind == crew_log::SPENT && (e.text == RECKONED || e.text == AT_LEAST)
}

/// The last call of `from` that was answered. Its request's size is taken for what the provider read of it.
pub(super) fn last(log: &[CrewEntry], from: &str) -> Option<Before> {
    let e = log.iter().rev().find(|e| is_own(e, from) && !is_cut(e))?;
    let usage = usage_of(e);
    Some(Before { asked: read(&usage), usage, at: e.at, turns: None })
}

/// Where a task or the root stood as the app ended.
pub(super) enum Stood {
    /// Its conversation so far.
    At(Vec<ChatTurn>),
    /// Its transcript was past its cap, and says nothing.
    Unknown,
}

/// The call of `from`'s the app ended under, by the log it left and where it stood. None where it was in its tools, had answered, or
/// had a call that the log has already.
pub(super) fn owed(
    log: &[CrewEntry],
    from: &str,
    stood: &Stood,
    system: &str,
    (tools, on, by_key): (&[ToolSpec], &AiConnection, bool),
) -> Option<(Usage, &'static str)> {
    let spent = log.iter().rposition(|e| is_own(e, from));
    let begins = [crew_log::STARTED, crew_log::RESUMED, crew_log::ROOT_BUSY];
    let start = log.iter().rposition(|e| e.from == from && begins.contains(&e.kind.as_str()));
    let since = |at: usize| start.is_some_and(|start| at > start);
    // The app ended again before its task was marked: the log has it already, and nothing came after.
    let marks = |e: &CrewEntry| is_cut(e) || e.kind == crew_log::ENDED;
    if spent.is_some_and(|at| is_cut(&log[at]) && log[at..].iter().all(marks)) {
        return None;
    }
    let (turns, began) = match stood {
        Stood::Unknown => (&[][..], None),
        Stood::At(turns) => {
            let last = turns.last()?;
            if last.role == Role::Assistant || last.by == schedules::BY {
                return None;
            }
            // The log has a call before the transcript has its answer: one ended between the two is counted.
            // One before it last began says nothing: taken up again, it was asked the same once more. A brief, and what a call that was
            // interrupted is told, have no time, and go by the log's order alone.
            let counted = spent.is_some_and(|at| since(at) && (last.at <= 0 || last.at < log[at].at));
            if counted {
                return None;
            }
            // Taken up again since that was said, it began no sooner than then.
            let began = start.map_or(last.at, |start| last.at.max(log[start].at));
            (turns.as_slice(), (last.at > 0).then_some(began))
        }
    };
    let plan = runs_as_cli(on);
    // What its tools take is in what the call before it read. A first one has none before it: every tool there is, at the most.
    let size = |turns: &[ChatTurn], tools: &[ToolSpec]| i64::from(compaction::estimate(system, turns, tools));
    let before = last(log, from).filter(|_| !plan).map(|before| {
        let answered = turns.iter().rposition(|t| t.role == Role::Assistant).unwrap_or(turns.len());
        Before { asked: size(&turns[..answered], &[]), ..before }
    });
    let asked = size(turns, if before.is_some() { &[] } else { tools });
    Some(Cut { asked, began, before, ..Cut::default() }.left(on, (plan, by_key)).for_a_crew())
}

/// How many of `log`'s calls were cut off and reckoned, in the words the person reads; none where none was.
fn said(log: &[CrewEntry]) -> Option<String> {
    let count = |words: &str| log.iter().filter(|e| is_cut(e) && e.text == words).count();
    let line = |n: usize, what: &str, how: &str| match n {
        0 => None,
        1 => Some(format!("1 {what} was cut off: counted at the {how} it can have cost.")),
        n => Some(format!("{n} {what}s were cut off: counted at the {how} they can have cost.")),
    };
    let videos = match log.iter().filter(|e| e.kind == crew_log::SPENT && e.text == UNPRICED).count() {
        0 => None,
        1 => Some("1 video was not priced.".to_string()),
        n => Some(format!("{n} videos were not priced.")),
    };
    let both = [line(count(RECKONED), "call", "most"), line(count(AT_LEAST), "run", "least"), videos];
    Some(both.into_iter().flatten().collect::<Vec<_>>().join(" ")).filter(|words| !words.is_empty())
}

impl Crews {
    /// What the person reads of the calls that were cut off in `conversation`'s crew.
    #[must_use]
    pub fn cut_off(&self, conversation: &str) -> Option<String> {
        self.opened(conversation)?.crew.reads(said)
    }

    /// The calls to a model the app ended under, by the log it left: of each agent that worked, and of the root of a crew the person
    /// started. Asked as the crew is read, so nothing here waits for the files' own thread.
    pub(super) fn owed(&self, conversation: &str, started: bool, log: &[CrewEntry]) -> Vec<CutCall> {
        let was = crew_fold::fold(log, true);
        let (prefs, tools) = (self.0.app.prefs(), self.0.app.tools());
        let on = |id: &str| prefs.connections.iter().find(|c| c.id == id);
        let call = |from: &str, (used, words): (Usage, &str)| CutCall { from: from.into(), used, words: words.into() };
        // The app's own tasks ask no model of a crew's.
        let agents = was.tasks.iter().filter(|t| t.state == TaskState::Running).filter_map(|t| {
            let id = t.lane.strip_prefix(CLI).or_else(|| t.lane.strip_prefix(API))?;
            let stood = if t.resumable { Stood::At(self.left_at(conversation, &t.id)?) } else { Stood::Unknown };
            let role = agent_role::named(Some(&t.role))?;
            let on = on(id)?;
            let on = (&*tools, on, self.0.traces.by_key(on));
            Some(call(&t.id, owed(log, &t.id, &stood, &role.instructions, on)?))
        });
        let mut out: Vec<CutCall> = agents.collect();
        let of_root = |e: &&CrewEntry| e.kind == crew_log::ROOT_BUSY || e.kind == crew_log::ROOT_IDLE;
        let busy = log.iter().rev().find(of_root).is_some_and(|e| e.kind == crew_log::ROOT_BUSY);
        if started
            && busy
            && let Some(session) = self.0.app.session(conversation)
            && let Some(on) = session.connection.as_deref().and_then(on)
        {
            let of = owed(
                log,
                crew_log::ROOT,
                &Stood::At(session.turns.clone()),
                &session.system,
                (&tools, on, self.0.traces.by_key(on)),
            );
            out.extend(of.map(|of| call(crew_log::ROOT, of)));
        }
        out
    }
}
