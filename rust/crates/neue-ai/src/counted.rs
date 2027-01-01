//! A model whose calls are counted though whoever asked lets go of them (LATER 39): a call that a stop cut off is paid for as far as the
//! provider got. [`Counted`] stands round the model and hears the wire when nobody takes its words any more.
//!
//! **How much**, where the provider does not say: the call before it again, with what came since read anew, while its cache is
//! warm; else all that was sent, at the price of putting it in the cache.
//!
//! **Once a record.** A crew's log is written by whoever takes an answer, or by [`Counted`] where nobody did. A trace and a conversation
//! are told of a call by what takes its use ([`Calls::taken`]) or by [`Calls::left`], which hands it out a single time: at the end of
//! the call, or as Stop is pressed, before the model's own thread knows.
//!
//! **The locks**: a conversation's first and [`Calls`]' second, never the other way; and it is never held while an event is told.

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Spent, ToolRunner, TurnRequest};
use neue_core::ai::chat::Usage;
use neue_core::ai::compaction;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::providers::providers;
use neue_core::ai::queued::Queued;
use neue_core::stored::generated::AiConnection;

use crate::crews::running::priced;
use crate::traces::{Clock, Traces};

/// The words of a call that was cut off and reckoned.
pub const RECKONED: &str = "A call was cut off: counted at the most it can have cost.";
/// Those of a plan's command-line app, whose one run is many calls: only what it was sent first is known.
pub const AT_LEAST: &str = "A run was cut off: counted at the least it can have cost.";

/// How long a provider keeps what it read for the next call.
const WARM_MS: i64 = 5 * 60_000;

/// A call that was answered: what it used, when, and how large its request was by our own measure.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    pub usage: Usage,
    pub at: i64,
    pub asked: i64,
    /// How many turns it had, where that is known.
    pub turns: Option<usize>,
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
#[derive(Debug, Clone, Default)]
pub(crate) struct Cut {
    /// The size of its request by our own measure, in tokens.
    pub asked: i64,
    /// When it began; none where that is not known.
    pub began: Option<i64>,
    /// What the provider had told of it.
    pub told: Option<Usage>,
    /// What was heard of its answer, in letters.
    pub heard: usize,
    pub before: Option<Before>,
    /// It does not begin as the call before it did.
    pub anew: bool,
}

/// All that a call read.
pub(crate) fn read(u: &Usage) -> i64 {
    u.input.saturating_add(u.cache_read).saturating_add(u.cache_write)
}

impl Cut {
    fn reckoned(&self, price: Option<&Price>) -> Usage {
        let written = |of: Option<&Usage>| of.map_or(0, |u| u.output);
        // Thinking that is not shown is not heard: it wrote what the call before it did at the least.
        let heard = tokens(self.heard);
        let output = heard.max(written(self.told.as_ref())).max(written(self.before.as_ref().map(|b| &b.usage)));
        if let Some(told) = &self.told {
            return Usage { output, ..told.clone() };
        }
        let grown = self.before.as_ref().map_or(0, |b| self.asked.saturating_sub(b.asked).max(0));
        let warm =
            |b: &&Before| !self.anew && self.began.is_some_and(|at| (0..=WARM_MS).contains(&at.saturating_sub(b.at)));
        if let Some(before) = self.before.as_ref().filter(warm) {
            let input = before.usage.input.saturating_add(grown);
            return Usage { input, output, cost_usd: None, ..before.usage.clone() };
        }
        let whole = self.before.as_ref().map_or(0, |b| read(&b.usage).saturating_add(grown)).max(self.asked);
        // Not every provider takes more for what it keeps.
        if price.is_some_and(|p| p.cache_write > p.input) {
            Usage { cache_write: whole, output, ..Usage::default() }
        } else {
            Usage { input: whole, output, ..Usage::default() }
        }
    }

    /// It, a call of `on`'s that nobody took to its end.
    pub fn left(&self, on: &AiConnection, (plan, by_key): (bool, bool)) -> Left {
        let price = price_of(on, plan);
        let used = self.reckoned(price);
        let price = price.map(|p| prices::cost(p, &used));
        Left { used, price, plan, by_key, words: if plan { AT_LEAST } else { RECKONED } }
    }
}

/// The list price of `on`'s model. A plan's is its model's on its maker's own API, where the table has it.
fn price_of(on: &AiConnection, plan: bool) -> Option<&'static Price> {
    if plan {
        return ["anthropic", "openai"].iter().find_map(|of| prices::of(of, &on.model));
    }
    prices::of_connection(&on.provider, on.base_url.as_deref(), &on.model)
}

fn tokens(letters: usize) -> i64 {
    i64::try_from(letters).unwrap_or(i64::MAX) / i64::from(compaction::CHARS_PER_TOKEN)
}

/// A call's use that nobody had taken yet.
#[derive(Debug, Clone)]
pub(crate) struct Left {
    used: Usage,
    /// Its list price, where there is one.
    price: Option<f64>,
    plan: bool,
    /// An API key pays for what the plan's app runs.
    by_key: bool,
    /// What is said of it.
    pub words: &'static str,
}

impl Left {
    /// As it goes into a crew's log. One of a plan's that has no price costs nothing there: with none at all a budget in dollars could
    /// not be read any more, and one agent called off would end a night's run.
    pub fn for_a_crew(self) -> (Usage, &'static str) {
        let cost = self.used.cost_usd.or(self.price).or((self.plan && !self.by_key).then_some(0.0));
        (Usage { cost_usd: cost, ..self.used }, self.words)
    }

    /// As it goes in with others, `costed` where one of them has a cost. Where none has, what has them all prices them together, and one
    /// cost would be read as the whole of it. A price nobody knows is left out here, and never nothing.
    pub fn beside(self, costed: bool) -> Usage {
        let price = self.price.filter(|_| self.plan || costed);
        Usage { cost_usd: self.used.cost_usd.or(price), ..self.used }
    }
}

/// How a call ended, as far as it was heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Not yet.
    No,
    /// Answered.
    Whole,
    /// It failed, and what it had used was told.
    Handed,
    /// It was begun on, broke off, and nothing was told of its cost.
    Lost,
    /// Refused before anything was begun, which costs nothing.
    Refused,
}

/// A call to a model, under way or over.
#[derive(Debug, Clone)]
struct Call {
    on: Arc<AiConnection>,
    plan: bool,
    by_key: bool,
    of: Cut,
    ended: Ended,
    /// What it used, once that was told whole.
    used: Option<Usage>,
}

impl Call {
    /// A command-line app that an API key pays for and that says what it used and not what that cost, as Codex does: at the list price of
    /// its model, where there is one. Its one answer is many requests.
    fn prices(&self, event: &mut BackendEvent) {
        let (BackendEvent::Finished { usage: Some(used), .. } | BackendEvent::Spent(used)) = event else { return };
        // Claude Code says it, and where it does not, it is known to be unknown.
        if self.by_key && used.cost_usd.is_none() && self.on.provider == providers::CODEX.id {
            used.cost_usd = prices::of("openai", &self.on.model).map(|price| prices::of_many(price, used));
        }
    }

    /// Whether `event` tells a use that is to be taken.
    fn hears(&mut self, event: &BackendEvent) -> bool {
        match event {
            BackendEvent::TextDelta(words) | BackendEvent::ReasoningDelta(words) => {
                self.of.heard += words.chars().count();
            }
            BackendEvent::Begun(usage) => self.of.told = Some(usage.clone()),
            BackendEvent::Finished { usage, .. } => (self.ended, self.used) = (Ended::Whole, usage.clone()),
            BackendEvent::Spent(usage) | BackendEvent::Lost { usage: Some(usage), .. } => {
                (self.ended, self.used) = (Ended::Handed, Some(usage.clone()));
            }
            BackendEvent::Lost { usage: None, .. } => self.ended = Ended::Lost,
            // Why it broke off is told after that it did.
            BackendEvent::Failed { .. } if self.ended == Ended::No => self.ended = Ended::Refused,
            _ => {}
        }
        matches!(
            event,
            BackendEvent::Finished { .. } | BackendEvent::Spent(_) | BackendEvent::Lost { usage: Some(_), .. }
        )
    }

    fn left(&self) -> Option<Left> {
        match self.ended {
            Ended::No | Ended::Lost => Some(self.of.left(&self.on, (self.plan, self.by_key))),
            Ended::Whole | Ended::Handed => self.used.clone().map(|used| {
                let price = price_of(&self.on, self.plan).map(|p| prices::cost(p, &used));
                Left { used, price, plan: self.plan, by_key: self.by_key, words: "" }
            }),
            Ended::Refused => None,
        }
    }
}

#[derive(Default)]
struct Known {
    /// The call whose use nobody has taken.
    call: Option<Call>,
    /// The one before it that was answered.
    before: Option<Before>,
    /// The run under way that they are traced in.
    run: Option<(Traces, u64)>,
}

/// The calls of a run of Ai's, or of several of one connection's in a row: what its trace and its conversation have not counted yet.
#[derive(Clone, Default)]
pub struct Calls(Arc<Mutex<Known>>);

impl std::fmt::Debug for Calls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calls").finish_non_exhaustive()
    }
}

impl Calls {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What was told of the use of the last one is in the trace, and in the conversation where there is one.
    pub(crate) fn taken(&self) {
        self.known().call = None;
    }

    /// What the last one used that nobody took, known or reckoned; never the same twice.
    pub(crate) fn left(&self) -> Option<Left> {
        self.known().call.take()?.left()
    }

    /// They are of the run `id` of `book` from now on.
    pub(crate) fn traced_in(&self, book: &Traces, id: u64) {
        self.known().run = Some((book.clone(), id));
    }

    /// What nobody took goes into the trace.
    fn told(&self) {
        let run = self.known().run.clone();
        if let (Some((book, id)), Some(left)) = (run, self.left()) {
            book.cut(id, left);
        }
    }

    /// `model` of `on`, each of its calls counted in the trace of the run these are of, though it is stopped.
    #[must_use]
    pub fn counts(
        &self,
        model: Box<dyn ModelBackend>,
        on: &AiConnection,
        clock: Arc<dyn Clock>,
    ) -> Box<dyn ModelBackend> {
        Box::new(Counted::new(model, on, clock, self.clone()))
    }
}

/// Whoever writes a call's use in the crew's log, with what is said of it.
type Writes<'a> = Box<dyn Fn(&Usage, &str) + 'a>;

/// See the head of this file.
pub(crate) struct Counted<'a, M> {
    model: M,
    on: Arc<AiConnection>,
    clock: Arc<dyn Clock>,
    calls: Calls,
    /// The crew it works for.
    writes: Option<Writes<'a>>,
    /// Who else than the trace has what nobody took ([`Calls::left`]).
    tells: Option<Box<dyn Fn() + 'a>>,
}

impl<'a, M: ModelBackend> Counted<'a, M> {
    pub fn new(model: M, on: &AiConnection, clock: Arc<dyn Clock>, calls: Calls) -> Self {
        Self { model, on: Arc::new(on.clone()), clock, calls, writes: None, tells: None }
    }

    /// Its calls are a crew's too, whose log `writes`.
    pub fn for_a_crew(self, writes: impl Fn(&Usage, &str) + 'a) -> Self {
        Self { writes: Some(Box::new(writes)), ..self }
    }

    /// `tells` takes what nobody did, for the trace and for more.
    pub fn telling(self, tells: impl Fn() + 'a) -> Self {
        Self { tells: Some(Box::new(tells)), ..self }
    }

    /// The last call before its first was `before`, where there was one.
    pub fn goes_on_from(&mut self, before: Option<Before>) {
        self.calls.known().before = before;
    }

    /// The call is over: written, where nobody else will.
    fn settles(&self, call: &Call, stopped: bool) {
        // One that nobody stopped and that says nothing is no answer, and as good as refused.
        let open = stopped || call.ended == Ended::Lost;
        if let Some(writes) = self.writes.as_ref().filter(|_| open) {
            match (call.ended, &call.used) {
                // Its end was heard and whoever asked had let go: the whole of it is known. Else it is handed on now.
                (Ended::Whole, Some(used)) => writes(&priced(used, &self.on), ""),
                (Ended::No | Ended::Lost, _) => {
                    let (used, words) = call.of.left(&self.on, (call.plan, call.by_key)).for_a_crew();
                    writes(&used, words);
                }
                _ => {}
            }
        }
        if open {
            self.tells.as_ref().map_or_else(|| self.calls.told(), |tells| tells());
        } else if call.used.is_none() {
            self.calls.taken();
        }
    }
}

impl<M: ModelBackend> Counted<'_, M> {
    /// `ask` made of the model for `request`, its words heard on the way to `emit`.
    fn asks(
        &mut self,
        request: &TurnRequest,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        ask: impl FnOnce(&mut M, &mut dyn FnMut(BackendEvent) -> ControlFlow<()>) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let asked = compaction::estimate(&request.system, &request.history, &request.tools).into();
        let plan = self.model.runs_own_loop();
        let began = self.clock.now();
        let mut call = {
            let mut known = self.calls.known();
            let before = known.before.clone().filter(|_| !plan);
            let anew = before.as_ref().is_some_and(|before| before.is_not_the_start_of(request));
            let of = Cut { asked, began: Some(began), before, anew, ..Cut::default() };
            let by_key = plan && known.run.as_ref().is_some_and(|(book, _)| book.by_key(&self.on));
            let call = Call { on: self.on.clone(), plan, by_key, of, ended: Ended::No, used: None };
            known.call = Some(call.clone());
            call
        };
        let calls = &self.calls;
        let over = ask(&mut self.model, &mut |mut event| {
            if let BackendEvent::PaidByKey(by_key) = event {
                let run = calls.known().run.clone();
                if let Some((book, _)) = run {
                    book.paid(&call.on.provider, by_key);
                }
                call.by_key = by_key;
                if let Some(open) = &mut calls.known().call {
                    open.by_key = by_key;
                }
                return ControlFlow::Continue(());
            }
            call.prices(&mut event);
            let uses = call.hears(&event);
            {
                let mut known = calls.known();
                if uses {
                    known.call = Some(call.clone());
                } else if let Some(open) = &mut known.call {
                    open.hears(&event);
                }
            }
            emit(event)
        });
        self.settles(&call, over.is_break());
        if let (Ended::Whole, Some(usage)) = (call.ended, call.used) {
            let at = self.clock.now();
            self.calls.known().before = Some(Before { usage, at, asked, turns: Some(request.history.len()) });
        }
        over
    }
}

impl<M: ModelBackend> ModelBackend for Counted<'_, M> {
    fn runs_own_loop(&self) -> bool {
        self.model.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.model.takes_queue_mid_run()
    }

    fn held_to(&mut self, spent: &Spent) {
        self.model.held_to(spent);
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.asks(request, emit, |model, emit| model.turn(request, inbox, emit))
    }

    fn turn_with(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.asks(request, emit, |model, emit| model.turn_with(request, inbox, tools, emit))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use neue_core::ai::agent_loop::Thrown;
    use neue_core::ai::chat::{ChatTurn, ToolResult};

    use super::*;

    struct Five;

    impl Clock for Five {
        fn now(&self) -> i64 {
            5
        }

        fn today(&self) -> String {
            "2099-01-02".to_string()
        }
    }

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
            let mut counted = Counted::new(&mut model, &on, Arc::new(Five), Calls::default()).for_a_crew(writes);
            assert!(counted.turn(&request(&long, 1), None, &mut |_| ControlFlow::Continue(())).is_continue());
            assert!(counted.turn(&then, None, &mut |_| ControlFlow::Continue(())).is_break());
            drop(counted);
            let [cut] = &written.borrow()[..] else { panic!("one is counted") };
            assert_eq!(cut.cache_read, if warm { 100_000 } else { 0 }, "{cut:?}");
            assert!(cut.input >= if warm { 1_001 } else { 101_000 }, "{cut:?}");
        }
    }

    /// A model that asks for the run's own tools while it answers has them, and is counted all the same.
    #[test]
    fn a_model_that_works_by_itself_is_lent_the_runs_tools() {
        struct Asks;
        impl ModelBackend for Asks {
            fn runs_own_loop(&self) -> bool {
                true
            }

            fn turn(
                &mut self,
                _: &TurnRequest,
                _: Option<&mut dyn FnMut() -> Vec<Queued>>,
                _: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
            ) -> ControlFlow<()> {
                panic!("asked without the tools")
            }

            fn turn_with(
                &mut self,
                request: &TurnRequest,
                inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
                tools: &mut dyn ToolRunner,
                emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
            ) -> ControlFlow<()> {
                assert!(tools.run_together(&[]).is_empty());
                Once(Some(Usage { input: 7, ..Usage::default() })).turn(request, inbox, emit)
            }
        }
        struct Nothing;
        impl ToolRunner for Nothing {
            fn run(&mut self, _: &neue_core::ai::chat::ToolUse) -> Result<ToolResult, Thrown> {
                panic!("none is asked for")
            }
        }
        let on: AiConnection = neue_core::kotlinx::constant(r#"{"id":"c","provider":"anthropic","model":"made-up"}"#);
        let request = TurnRequest::new("Made up.", vec![ChatTurn::user("newt", None, 1, Vec::new())], Vec::new());
        let written = RefCell::new(Vec::new());
        let writes = |used: &Usage, _: &str| written.borrow_mut().push(used.input);
        let mut counted = Counted::new(Asks, &on, Arc::new(Five), Calls::default()).for_a_crew(writes);
        // Whoever asked let go of it as its answer came.
        assert!(counted.turn_with(&request, None, &mut Nothing, &mut |_| ControlFlow::Break(())).is_break());
        drop(counted);
        assert_eq!(*written.borrow(), [7]);
    }
}
