//! A call to a model that was cut off, by a stop, by an agent called off or by the app ending under it: it is paid for as far as
//! the provider got, so it counts against its crew's budget (LATER 39). [`Counted`] stands round the model and hears the wire when
//! nobody takes its words any more; what the app ended under is worked out from the log and the transcript as the crew is read
//! again.
//!
//! **How much**, where the provider does not say: the call before it again, with what came since read anew, while its cache is
//! warm; else all that was sent, at the price of putting it in the cache. It is said in words that it is reckoned.
//!
//! **Once.** A call whose use is known is the log's by whoever takes it ([`super::hosted::Task::spent`] writes it also for a task
//! that was called off); only one that nobody took is written here.
//!
//! What a tool asked of a model of its own (a second opinion, a helper) is not here.

use std::ops::ControlFlow;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Role, Usage};
use neue_core::ai::compaction;
use neue_core::ai::crew::crew_engine::CutCall;
use neue_core::ai::crew::crew_fold::{self, TaskState};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::{agent_role, schedules};
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::stored::generated::AiConnection;

use super::running::{self, API, CLI, Crews, runs_as_cli};

/// The words of a call that was cut off and reckoned.
pub const RECKONED: &str = "A call was cut off: counted at the most it can have cost.";
/// Those of a plan's command-line app, whose one run is many calls: only what it was sent first is known.
pub const AT_LEAST: &str = "A run was cut off: counted at the least it can have cost.";

/// How long a provider keeps what it read for the next call.
const WARM_MS: i64 = 5 * 60_000;

/// A call that was answered: what it used, when, and how large its request was by our own measure.
#[derive(Debug, Clone)]
struct Before {
    usage: Usage,
    at: i64,
    asked: i64,
    /// How many turns it had, where that is known.
    turns: Option<usize>,
}

impl Before {
    /// Whether `request` begins with other words than this call's did, as one whose old results were cut short does: the provider
    /// kept nothing of that.
    fn is_not_the_start_of(&self, request: &TurnRequest) -> bool {
        self.turns.is_some_and(|n| {
            let start = &request.history[..n.min(request.history.len())];
            i64::from(compaction::estimate(&request.system, start, &request.tools)) != self.asked
        })
    }
}

/// What a call that was cut off is reckoned from.
#[derive(Debug, Default)]
struct Cut<'a> {
    /// The size of its request by our own measure, in tokens.
    asked: i64,
    /// When it began; none where that is not known.
    began: Option<i64>,
    /// What the provider had told of it.
    told: Option<&'a Usage>,
    /// What was heard of its answer, in tokens.
    heard: i64,
    before: Option<&'a Before>,
    /// It does not begin as the call before it did.
    anew: bool,
}

/// All that a call read.
fn read(u: &Usage) -> i64 {
    u.input.saturating_add(u.cache_read).saturating_add(u.cache_write)
}

impl Cut<'_> {
    fn reckoned(&self, price: Option<&Price>) -> Usage {
        let written = |of: Option<&Usage>| of.map_or(0, |u| u.output);
        // Thinking that is not shown is not heard: it wrote what the call before it did at the least.
        let output = self.heard.max(written(self.told)).max(written(self.before.map(|b| &b.usage)));
        if let Some(told) = self.told {
            return Usage { output, cost_usd: None, ..told.clone() };
        }
        let grown = self.before.map_or(0, |b| self.asked.saturating_sub(b.asked).max(0));
        let warm =
            |b: &&Before| !self.anew && self.began.is_some_and(|at| (0..=WARM_MS).contains(&at.saturating_sub(b.at)));
        if let Some(before) = self.before.filter(warm) {
            let input = before.usage.input.saturating_add(grown);
            return Usage { input, output, cost_usd: None, ..before.usage.clone() };
        }
        let whole = self.before.map_or(0, |b| read(&b.usage).saturating_add(grown)).max(self.asked);
        // Not every provider takes more for what it keeps.
        if price.is_some_and(|p| p.cache_write > p.input) {
            Usage { cache_write: whole, output, ..Usage::default() }
        } else {
            Usage { input: whole, output, ..Usage::default() }
        }
    }
}

/// The list price of `on`'s model. A plan's is its model's on its maker's own API, where the table has it.
fn price_of(on: &AiConnection, plan: bool) -> Option<&'static Price> {
    if plan {
        return ["anthropic", "openai"].iter().find_map(|of| prices::of(of, &on.model));
    }
    prices::of_connection(&on.provider, on.base_url.as_deref(), &on.model)
}

/// `cut` as it goes into the log. One of a plan's that has no price costs nothing there: with none at all a budget in dollars could
/// not be read any more, and one agent called off would end a night's run.
fn priced(cut: &Cut<'_>, on: &AiConnection, plan: bool) -> (Usage, &'static str) {
    let price = price_of(on, plan);
    let used = cut.reckoned(price);
    let known = cut.told.and_then(|told| told.cost_usd);
    let cost = known.or_else(|| price.map(|p| prices::cost(p, &used))).or(plan.then_some(0.0));
    (Usage { cost_usd: cost, ..used }, if plan { AT_LEAST } else { RECKONED })
}

fn tokens(letters: usize) -> i64 {
    i64::try_from(letters).unwrap_or(i64::MAX) / i64::from(compaction::CHARS_PER_TOKEN)
}

fn size(request: &TurnRequest) -> i64 {
    compaction::estimate(&request.system, &request.history, &request.tools).into()
}

/// Whoever writes a call's use in the crew's log, with what is said of it.
pub(crate) type Writes<'a> = Box<dyn Fn(&Usage, &str) + 'a>;

/// A model whose calls are counted though whoever asked lets go of them.
pub(crate) struct Counted<'a> {
    pub model: &'a mut dyn ModelBackend,
    pub on: &'a AiConnection,
    pub now: Box<dyn Fn() -> i64 + 'a>,
    pub writes: Writes<'a>,
    before: Option<Before>,
}

/// How a call ended, as far as it was heard.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Not yet.
    No,
    /// Answered.
    Whole,
    /// Its use was handed on, for whoever takes it to write.
    Handed,
    /// It was begun on, broke off, and nothing was told of its cost.
    Lost,
    /// Refused before anything was begun, which costs nothing.
    Refused,
}

impl<'a> Counted<'a> {
    pub fn new(
        model: &'a mut dyn ModelBackend,
        on: &'a AiConnection,
        now: Box<dyn Fn() -> i64 + 'a>,
        writes: Writes<'a>,
    ) -> Self {
        Self { model, on, now, writes, before: None }
    }

    /// Its last call is that of `from` in `log`, where there is one.
    pub fn goes_on_from(&mut self, log: &[CrewEntry], from: &str) {
        self.before = last(log, from);
    }

    /// The call is over: written, where nobody else will.
    fn settles(
        &mut self,
        (ended, letters): (Ended, usize),
        used: Option<&Usage>,
        (request, asked, began): (&TurnRequest, i64, i64),
        stopped: bool,
    ) {
        match ended {
            // Its end was heard and whoever asked had let go: the whole of it is known. Else it is handed on now.
            Ended::Whole => {
                if let Some(used) = used.filter(|_| stopped) {
                    (self.writes)(&running::priced(used, self.on), "");
                }
                return;
            }
            Ended::Handed | Ended::Refused => return,
            Ended::No if !stopped => return,
            Ended::No | Ended::Lost => {}
        }
        let told = self.model.told_so_far().filter(|_| stopped);
        let plan = self.model.runs_own_loop();
        let before = self.before.as_ref().filter(|_| !plan);
        let anew = before.is_some_and(|before| before.is_not_the_start_of(request));
        let of = Cut { asked, began: Some(began), told: told.as_ref(), heard: tokens(letters), before, anew };
        let (used, words) = priced(&of, self.on, plan);
        (self.writes)(&used, words);
    }
}

impl ModelBackend for Counted<'_> {
    fn runs_own_loop(&self) -> bool {
        self.model.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.model.takes_queue_mid_run()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let (asked, began) = (size(request), (self.now)());
        let (mut ended, mut letters, mut used) = (Ended::No, 0, None);
        let over = self.model.turn(request, inbox, &mut |event| {
            match &event {
                BackendEvent::TextDelta(words) | BackendEvent::ReasoningDelta(words) => {
                    letters += words.chars().count();
                }
                BackendEvent::Finished { usage, .. } => (ended, used) = (Ended::Whole, usage.clone()),
                BackendEvent::Spent(_) | BackendEvent::Lost { usage: Some(_), .. } => ended = Ended::Handed,
                BackendEvent::Lost { usage: None, .. } => ended = Ended::Lost,
                // Why it broke off is told after that it did.
                BackendEvent::Failed { .. } if ended == Ended::No => ended = Ended::Refused,
                _ => {}
            }
            emit(event)
        });
        self.settles((ended, letters), used.as_ref(), (request, asked, began), over.is_break());
        if let Some(usage) = used {
            self.before = Some(Before { usage, at: (self.now)(), asked, turns: Some(request.history.len()) });
        }
        over
    }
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
fn last(log: &[CrewEntry], from: &str) -> Option<Before> {
    let e = log.iter().rev().find(|e| e.kind == crew_log::SPENT && e.from == from && !is_cut(e))?;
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
    (tools, on): (&[ToolSpec], &AiConnection),
) -> Option<(Usage, &'static str)> {
    let spent = log.iter().rposition(|e| e.kind == crew_log::SPENT && e.from == from);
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
            (turns.as_slice(), Some(began).filter(|_| last.at > 0))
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
    Some(priced(&Cut { asked, began, before: before.as_ref(), ..Cut::default() }, on, plan))
}

/// How many of `log`'s calls were cut off and reckoned, in the words the person reads; none where none was.
fn said(log: &[CrewEntry]) -> Option<String> {
    let count = |words: &str| log.iter().filter(|e| is_cut(e) && e.text == words).count();
    let line = |n: usize, what: &str, how: &str| match n {
        0 => None,
        1 => Some(format!("1 {what} was cut off: counted at the {how} it can have cost.")),
        n => Some(format!("{n} {what}s were cut off: counted at the {how} they can have cost.")),
    };
    let both = [line(count(RECKONED), "call", "most"), line(count(AT_LEAST), "run", "least")];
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
            Some(call(&t.id, owed(log, &t.id, &stood, &role.instructions, (&tools, on(id)?))?))
        });
        let mut out: Vec<CutCall> = agents.collect();
        let of_root = |e: &&CrewEntry| e.kind == crew_log::ROOT_BUSY || e.kind == crew_log::ROOT_IDLE;
        let busy = log.iter().rev().find(of_root).is_some_and(|e| e.kind == crew_log::ROOT_BUSY);
        if started
            && busy
            && let Some(session) = self.0.app.session(conversation)
            && let Some(on) = session.connection.as_deref().and_then(on)
        {
            let of = owed(log, crew_log::ROOT, &Stood::At(session.turns.clone()), &session.system, (&tools, on));
            out.extend(of.map(|of| call(crew_log::ROOT, of)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Answers the first call, and is cut off in every one after it.
    struct Once(Option<Usage>);

    impl ModelBackend for Once {
        fn runs_own_loop(&self) -> bool {
            false
        }

        fn turn(
            &mut self,
            _: &TurnRequest,
            _: Option<&mut dyn FnMut() -> Vec<Queued>>,
            emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        ) -> ControlFlow<()> {
            self.0.take().map_or(ControlFlow::Break(()), |usage| {
                let (stop, text) = (neue_core::ai::chat::StopReason::End, "Yes".to_string());
                emit(BackendEvent::Finished { stop, turn: None, usage: Some(usage), text, served: String::new() })
            })
        }
    }

    /// Its old results were cut short before the call that was cut off: another start than the call before it had, so nothing of it was
    /// kept, however little time went by and however much came since.
    #[test]
    fn a_call_that_begins_otherwise_than_the_one_before_it_is_not_taken_for_warm() {
        let on: AiConnection = neue_core::kotlinx::constant(r#"{"id":"c","provider":"anthropic","model":"made-up"}"#);
        let request = |first: &str, more: usize| {
            let user = |words: &str| ChatTurn::user(words, None, 1, Vec::new());
            let turns = std::iter::once(user(first)).chain((0..more).map(|_| user(&"lantern ".repeat(400)))).collect();
            TurnRequest::new("Made up.", turns, Vec::new())
        };
        let long = "newt ".repeat(400);
        for (then, warm) in [(request(&long, 2), true), (request("newt", 1), false), (request("newt", 9), false)] {
            let written = RefCell::new(Vec::new());
            let mut model = Once(Some(Usage { input: 1_000, cache_read: 100_000, ..Usage::default() }));
            let writes = |used: &Usage, _: &str| written.borrow_mut().push(used.clone());
            let mut counted = Counted::new(&mut model, &on, Box::new(|| 5), Box::new(writes));
            assert!(counted.turn(&request(&long, 1), None, &mut |_| ControlFlow::Continue(())).is_continue());
            assert!(counted.turn(&then, None, &mut |_| ControlFlow::Continue(())).is_break());
            drop(counted);
            let [cut] = &written.borrow()[..] else { panic!("one is counted") };
            assert_eq!(cut.cache_read, if warm { 100_000 } else { 0 }, "{cut:?}");
            assert!(cut.input >= if warm { 1_001 } else { 101_000 }, "{cut:?}");
        }
    }
}
