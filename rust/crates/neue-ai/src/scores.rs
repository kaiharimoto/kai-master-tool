//! Test scores (`AiEval.kt`, `docs/phases/A.md`): a set of questions with known answers run against a connection, each answer
//! graded by code, and every run kept per connection in `ai/evals/<connection>.json`.
//!
//! A question is asked with the tools that look something up and no others; a puzzle and an optimization on a table of their
//! own, never the duel or the decks of the person's; a planted mistake is given to the very checker the chat uses. A run
//! stopped keeps what was graded.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::check::fact_check::Verdict;
use neue_core::ai::eval::decklist_pictures::DecklistPicture;
use neue_core::ai::eval::optimizations::{self, OptimizeTable};
use neue_core::ai::eval::puzzle_table::{self, PuzzleTable};
use neue_core::ai::eval::{self, EvalItem, EvalRun, EvalSet, Graded, Grader, ItemOutcome, eval_sets, puzzles};
use neue_core::ai::rules::rules_primer;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::vision::sight::{self, Sight};
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_profile::DataRoot;

use crate::helper::{Helper, Unstopped, bare};
use crate::talk::window;
use crate::traces::Traces;

/// `EVAL_TOOLS`: the tools a question is answered with. `banlist` reads any past list; `validate_deck` is left out, which
/// checks the person's own decks and never a list written in the question.
pub const EVAL_TOOLS: [&str; 7] =
    ["card_info", "search_cards", "rulings", "calculate", "hand_odds", "resolve_cards", "banlist"];

/// Rounds a question may take.
const STEPS: usize = 8;
/// `PUZZLE_STEPS`: rounds a puzzle may take beyond its budget of moves: reading the table and the menu.
const PUZZLE_STEPS: usize = 8;
/// `OPTIMIZE_STEPS`: the deck read, odds asked before and after a few changes, and the proposal.
const OPTIMIZE_STEPS: usize = 14;

/// `tokensEach(set)`: roughly what one of its questions costs, in tokens read and written, said before a run.
#[must_use]
pub fn tokens_each(set: &EvalSet) -> i32 {
    match set.id.as_str() {
        eval_sets::PUZZLES => 30_000,
        eval_sets::OPTIMIZE => 24_000,
        eval_sets::DECKLIST_PICTURES => 8_000,
        _ => 6_000,
    }
}

/// `evalRuns(connection)`: its runs, the oldest first.
#[must_use]
pub fn runs(root: &DataRoot, connection: &str) -> Vec<EvalRun> {
    let read = root.read(&kept_at(connection)).ok();
    eval::read(read.map(|b| String::from_utf8_lossy(&b).into_owned()).as_deref())
}

fn kept_at(connection: &str) -> String {
    format!("ai/{}", eval::path(connection))
}

/// Why `set` cannot run on `connection`: `own_loop`, whether its model runs its own tools.
#[must_use]
pub fn refusal(set: &EvalSet, connection: &AiConnection, own_loop: bool) -> Option<String> {
    if own_loop {
        return Some("Test scores run on API connections: a plan's command-line app runs its own loop and every tool, so its answers cannot be held to the look-up tools.".into());
    }
    let pictures = set.items.iter().any(|i| i.picture.is_some());
    (pictures && sight::of(&connection.provider, &connection.model) == Sight::No).then(|| {
        format!(
            "{} are pictures, and {} does not see pictures: run them on a model that does.",
            set.title, connection.model
        )
    })
}

/// What draws a decklist's picture for its question: its bytes are in the part and nowhere else.
pub type Drawing = dyn Fn(&DecklistPicture) -> Result<Image, String> + Send + Sync;

/// What answers a tool of an arm's own; none for one it does not know. It is given what runs the look-ups.
pub(crate) type Extra<'a> = &'a mut dyn FnMut(&ToolUse, &mut dyn ToolRunner) -> Option<Result<ToolResult, Thrown>>;

/// Who asks: a connection, the tools and what runs them.
pub struct Asker<'a> {
    /// The connection.
    pub connection: &'a AiConnection,
    /// The settings as they stand.
    pub prefs: &'a AiPrefs,
    /// Every tool there is.
    pub tools: &'a [ToolSpec],
    /// What runs the look-ups.
    pub runner: &'a mut dyn ToolRunner,
    /// Where its runs are traced.
    pub traces: &'a Traces,
    /// The cards, for the checker.
    pub index: &'a CardIndex,
    /// What draws a decklist.
    pub draws: &'a Drawing,
    /// Ends it.
    pub stop: &'a Stop,
}

impl std::fmt::Debug for Asker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asker").finish_non_exhaustive()
    }
}

/// An answer, graded, with its words and what it cost.
pub type Answered = (Graded, String, Usage);

/// One loop's bounds: what it is traced as and whose, its rounds, and how a failure is said.
#[derive(Clone, Copy)]
pub(crate) struct Loop<'a> {
    pub trace: (&'a str, &'a str),
    pub steps: usize,
    pub failed: &'a str,
}

const SCORED: Loop<'static> = Loop { trace: ("test-scores", "test-scores"), steps: STEPS, failed: "failed" };

/// What came of one: its last words, what it said it cost at its end, and what each of its rounds did.
pub(crate) struct Went {
    pub said: String,
    pub spent: Usage,
    pub rounds: Usage,
}

struct By<'a>(&'a mut dyn FnMut(&ToolUse) -> Result<ToolResult, Thrown>);

impl ToolRunner for By<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        (self.0)(call)
    }
}

pub(crate) fn told(call: &ToolUse, words: &str, is_error: bool) -> ToolResult {
    let mut result = ToolResult::new(&call.id, &call.name, words);
    result.is_error = is_error;
    result
}

/// `call` when it is a look-up, else `refused`.
pub(crate) fn looks(runner: &mut dyn ToolRunner, call: &ToolUse, refused: &str) -> Result<ToolResult, Thrown> {
    if EVAL_TOOLS.contains(&bare(&call.name)) { runner.run(call) } else { Ok(told(call, refused, true)) }
}

fn asked(system: &str, ask: &str, tools: Vec<ToolSpec>, model: &str, effort: &str) -> TurnRequest {
    let mut request = TurnRequest::new(system, vec![ChatTurn::user(ask, None, 0, Vec::new())], tools);
    (request.model, request.effort) = (model.to_string(), effort.to_string());
    request
}

/// One loop to its end; none once it was stopped.
pub(crate) fn run(
    (traces, stop, connection): (&Traces, &Stop, &AiConnection),
    model: &mut dyn ModelBackend,
    how: Loop<'_>,
    request: &TurnRequest,
    runs: &mut dyn FnMut(&ToolUse) -> Result<ToolResult, Thrown>,
) -> Option<Went> {
    let trace = traces.begin(how.trace.0, how.trace.1, connection);
    let (clock, waits) = (traces.clock(), stop.clone());
    let mut agent = AgentLoop {
        max_steps: how.steps,
        now: Box::new(move || clock.now()),
        sleep: Box::new(move |ms| {
            let _ = waits.wait(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
        }),
        budget: window(connection),
        ..AgentLoop::default()
    };
    let mut went = Went { said: String::new(), spent: Usage::default(), rounds: Usage::default() };
    let end = agent.run(&mut Unstopped(model, stop), &mut By(runs), request, &mut |event| {
        trace.event(&event);
        match event {
            AgentEvent::Appended(turn) if turn.role == Role::Assistant && !kotlin::is_blank(&turn.text()) => {
                went.said = turn.text();
            }
            AgentEvent::Round { usage, .. } => went.rounds = went.rounds.plus(&usage),
            AgentEvent::Done { usage, .. } => went.spent = usage,
            AgentEvent::Failed { message, .. } => went.said = format!("({}: {message})", how.failed),
            _ => {}
        }
        if stop.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    });
    let stopped = end.is_break() || stop.stopped();
    trace.end(stopped);
    (!stopped).then_some(went)
}

impl Asker<'_> {
    fn offered(&self, named: &[&str]) -> Vec<ToolSpec> {
        self.tools.iter().filter(|t| named.contains(&t.name.as_str())).cloned().collect()
    }

    /// The tools that look something up.
    pub(crate) fn look(&self) -> Vec<ToolSpec> {
        self.offered(&EVAL_TOOLS)
    }

    /// One try of `item`, of a set whose answers are the checker's or its own; none once it was stopped.
    pub fn try_one(&mut self, model: &mut dyn ModelBackend, item: &EvalItem, checker: bool) -> Option<Answered> {
        match &item.grader {
            _ if checker => self.planted(model, item),
            Grader::Puzzle(id) => self.puzzle(model, item, id),
            Grader::Optimize(id) => self.optimize(model, item, id),
            _ => {
                let name = self.connection.model.clone();
                self.answer(model, item, (&name, None), &mut |_, _| None)
            }
        }
    }

    /// `answer(…)`: a question asked as a person's would be, the rules primer in and the look-up tools offered, and its answer
    /// graded. A trial asks it on another `name` of the connection's models, with a tool of its own that `extra` answers.
    pub(crate) fn answer(
        &mut self,
        model: &mut dyn ModelBackend,
        item: &EvalItem,
        (name, more): (&str, Option<ToolSpec>),
        extra: Extra<'_>,
    ) -> Option<Answered> {
        let system = format!("{}\n\n{}", eval_sets::INSTRUCTIONS, rules_primer::TEXT);
        let mut tools = self.look();
        tools.extend(more);
        let mut request = asked(&system, &item.prompt, tools, name, &self.prefs.effort);
        if let Some(picture) = &item.picture {
            match (self.draws)(picture) {
                Ok(image) => request.history = vec![ChatTurn::user(&item.prompt, None, 0, vec![image])],
                // Nothing to look at: not asked, and not passed.
                Err(why) => return Some((Graded { pass: false, read: why }, String::new(), Usage::default())),
            }
        }
        let runner = &mut *self.runner;
        let went = run((self.traces, self.stop, self.connection), model, SCORED, &request, &mut |call| {
            if !EVAL_TOOLS.contains(&bare(&call.name))
                && let Some(answered) = extra(call, runner)
            {
                return answered;
            }
            looks(runner, call, "Only look-ups are used while being tested.")
        })?;
        Some((eval::grade(&item.grader, &went.said), went.said, went.spent))
    }

    /// `playPuzzle(…)`: a duel puzzle on a table of its own, the goal looked for there after its moves.
    fn puzzle(&mut self, model: &mut dyn ModelBackend, item: &EvalItem, id: &str) -> Option<Answered> {
        let missing = |why: String| Some((Graded { pass: false, read: why }, String::new(), Usage::default()));
        let Some(puzzle) = puzzles::by_id(id) else { return missing(format!("no puzzle {}", item.id)) };
        let mut table = match PuzzleTable::new(puzzle) {
            Ok(table) => table,
            Err(why) => return missing(why.what.to_string()),
        };
        let system = format!("{}\n\n{}", puzzle_table::RULES, rules_primer::TEXT);
        let tools = self.offered(&puzzle_table::TOOLS);
        let request = asked(&system, &item.prompt, tools, &self.connection.model, &self.prefs.effort);
        let how = Loop { steps: PUZZLE_STEPS + usize::try_from(puzzle.budget).unwrap_or(0), ..SCORED };
        let went = run((self.traces, self.stop, self.connection), model, how, &request, &mut |call| {
            let answered = table.tool(&call.name, &call.input);
            let (words, is_error) =
                answered.map_err(|why| Thrown { message: Some(why.what.to_string()), kind: String::new() })?;
            Ok(told(call, &words, is_error))
        })?;
        let moves = table.lines.join("; ");
        let moves = if kotlin::is_blank(&moves) { "no moves" } else { &moves };
        Some((table.grade(), format!("Played: {moves}\n{}", went.said), went.spent))
    }

    /// `optimize(…)`: a deck with a plant on a table of its own, passed by a proposal that undoes it with numbers the table
    /// worked out.
    fn optimize(&mut self, model: &mut dyn ModelBackend, item: &EvalItem, id: &str) -> Option<Answered> {
        let Some(case) = optimizations::by_id(id) else {
            let read = format!("no case {}", item.id);
            return Some((Graded { pass: false, read }, String::new(), Usage::default()));
        };
        let mut table = OptimizeTable::new(case, self.traces.clock().now());
        let system = format!("{}\n\n{}", optimizations::RULES, rules_primer::TEXT);
        let tools = self.offered(&optimizations::TOOLS);
        let request = asked(&system, &item.prompt, tools, &self.connection.model, &self.prefs.effort);
        let how = Loop { steps: OPTIMIZE_STEPS, ..SCORED };
        let went = run((self.traces, self.stop, self.connection), model, how, &request, &mut |call| {
            let (words, is_error) = table.tool(&call.name, &call.input);
            Ok(told(call, &words, is_error))
        })?;
        Some((table.grade(), went.said, went.spent))
    }

    /// `checkPlanted(…)`: a planted answer given to the checker the chat uses, and its claims graded.
    fn planted(&mut self, model: &mut dyn ModelBackend, item: &EvalItem) -> Option<Answered> {
        let mut helper = Helper {
            session: "test-scores",
            connection: self.connection,
            prefs: self.prefs,
            model,
            tools: self.tools,
            runner: &mut *self.runner,
            traces: self.traces,
            stop: self.stop,
        };
        let checked = helper.check(&item.prompt, self.index, false)?;
        let graded = match &item.grader {
            Grader::Planted { has_error, about } => eval::planted(*has_error, about, &checked.claims),
            other => eval::grade(other, ""),
        };
        let said = |v: Verdict| match v {
            Verdict::Ok => "OK",
            Verdict::Wrong => "WRONG",
            Verdict::Unsure => "UNSURE",
        };
        let claims: Vec<String> = checked.claims.iter().map(|c| format!("{}: {}", said(c.verdict), c.claim)).collect();
        Some((graded, claims.join("\n"), checked.spent))
    }
}

/// A run of a set to begin.
pub struct Begin {
    /// The set.
    pub set: EvalSet,
    /// How many times each item is tried.
    pub tries: i32,
    /// The connection.
    pub connection: AiConnection,
    /// The settings as they stand.
    pub prefs: AiPrefs,
    /// A model of its own.
    pub model: Box<dyn ModelBackend + Send>,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// What runs the look-ups.
    pub runner: Box<dyn ToolRunner + Send>,
    /// The cards.
    pub index: Arc<CardIndex>,
    /// What draws a decklist.
    pub draws: Arc<Drawing>,
    /// The app's folder.
    pub root: DataRoot,
    /// Where it is traced.
    pub traces: Traces,
    /// Ends its requests, and it.
    pub stop: Stop,
    /// Called when there is something new to see.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Begin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Begin").field("set", &self.set.id).finish_non_exhaustive()
    }
}

/// How far a run is.
#[derive(Default)]
struct Shown {
    done: AtomicUsize,
    over: AtomicBool,
    problem: Mutex<Option<String>>,
}

/// A run under way (`evalJob`, `evalProgress`).
pub struct Scoring {
    shown: Arc<Shown>,
    stop: Stop,
    set: String,
    of: usize,
}

impl std::fmt::Debug for Scoring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scoring").field("progress", &self.progress()).finish_non_exhaustive()
    }
}

/// `startEval(set, connection, tries)`: the set run in the background, and kept in the connection's log when it is done or
/// stopped.
///
/// # Errors
///
/// Why it does not begin.
pub fn begin(run: Begin) -> Result<Scoring, String> {
    if let Some(why) = refusal(&run.set, &run.connection, run.model.runs_own_loop()) {
        return Err(why);
    }
    let shown = Arc::<Shown>::default();
    let scoring =
        Scoring { shown: Arc::clone(&shown), stop: run.stop.clone(), set: run.set.id.clone(), of: run.set.items.len() };
    let scores = move || {
        struct Over(Arc<Shown>, Arc<dyn Fn() + Send + Sync>);
        impl Drop for Over {
            fn drop(&mut self) {
                if thread::panicking() {
                    let said = "The run broke off.".to_string();
                    *self.0.problem.lock().unwrap_or_else(PoisonError::into_inner) = Some(said);
                }
                self.0.over.store(true, Ordering::SeqCst);
                (self.1)();
            }
        }
        let over = Over(shown, Arc::clone(&run.wake));
        if let Err(why) = run.through(&over.0) {
            *over.0.problem.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
        }
    };
    let begun = thread::Builder::new().name("neue-test-scores".into()).stack_size(16 << 20).spawn(scores);
    begun.map(|_| scoring).map_err(|why| format!("Test scores could not begin: {why}"))
}

impl Scoring {
    /// The set, how many of its items are graded, and how many there are; none once it is over.
    #[must_use]
    pub fn progress(&self) -> Option<(&str, usize, usize)> {
        let done = self.shown.done.load(Ordering::SeqCst);
        (!self.is_over()).then_some((self.set.as_str(), done, self.of))
    }

    /// Whether it is over, and what it graded kept.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.shown.over.load(Ordering::SeqCst)
    }

    /// Why what it graded could not be kept.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        self.shown.problem.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// `stopEval()`.
    pub fn stop(&self) {
        self.stop.stop();
    }
}

impl Drop for Scoring {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Begin {
    fn through(mut self, shown: &Shown) -> Result<(), String> {
        let clock = self.traces.clock();
        let began = clock.now();
        let mut asker = Asker {
            connection: &self.connection,
            prefs: &self.prefs,
            tools: &self.tools,
            runner: &mut *self.runner,
            traces: &self.traces,
            index: &self.index,
            draws: &*self.draws,
            stop: &self.stop,
        };
        let (mut items, mut spent, mut stopped) = (Vec::new(), Usage::default(), false);
        'items: for item in &self.set.items {
            let (mut passes, mut first, at) = (0, None, clock.now());
            for _ in 0..self.tries {
                let Some((graded, answer, usage)) = asker.try_one(&mut *self.model, item, self.set.checker) else {
                    stopped = true;
                    break 'items;
                };
                spent = spent.plus(&usage);
                passes += i32::from(graded.pass);
                first.get_or_insert((graded, answer));
            }
            let none = || (Graded { pass: false, read: "not run".into() }, String::new());
            let (graded, answer) = first.unwrap_or_else(none);
            let ms = clock.now() - at;
            items.push(ItemOutcome::new(&item.id, (passes, self.tries), &graded, &answer, ms));
            shown.done.store(items.len(), Ordering::SeqCst);
            (self.wake)();
        }
        if items.is_empty() {
            return Ok(());
        }
        let path = kept_at(&self.connection.id);
        // The runs before are there and cannot be read: this one is not written over them.
        if self.root.read(&path).is_err() && self.root.size(&path).is_ok() {
            return Err(format!("{path} could not be read just now, so nothing is written over it. Try again."));
        }
        let mut all = runs(&self.root, &self.connection.id);
        all.push(EvalRun {
            set: self.set.id.clone(),
            connection: self.connection.id.clone(),
            model: self.connection.model.clone(),
            at: began,
            tries: self.tries,
            items,
            tokens_in: spent.input.wrapping_add(spent.cache_read),
            tokens_out: spent.output,
            stopped_early: stopped,
        });
        let text = eval::write(&all).map_err(|why| why.what)?;
        let kept = self.root.create_dir("ai/evals").and_then(|()| self.root.write(&path, text.as_bytes()));
        kept.map_err(|why| format!("The run could not be kept: {why}"))
    }
}
