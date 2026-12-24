//! Test scores' runs (`AiEval.kt`): a set of questions with known answers asked of a connection, each answer graded by code. A
//! question is asked as a person's would be, with the tools that look things up; a puzzle and a deck to mend are played on
//! tables of their own, never on the person's; and a planted answer is given to the checker the panel uses.
//!
//! A run has a thread of its own and goes to its end whatever is on show. Stopped, what it had graded stands, marked so.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::check::fact_check::{Claim, Verdict};
use neue_core::ai::eval::decklist_pictures::DecklistPicture;
use neue_core::ai::eval::optimizations::{self, OptimizeTable};
use neue_core::ai::eval::puzzle_table::{self, PuzzleTable};
use neue_core::ai::eval::puzzles;
use neue_core::ai::eval::{self, EvalItem, EvalRun, EvalSet, Graded, Grader, ItemOutcome, eval_sets};
use neue_core::ai::rules::rules_primer;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_core::ydk::deck_exports;
use neue_net::live::Stop;

use crate::helper::{Helper, Looking, Unstopped, bare};
use crate::talk::window;
use crate::traces::Traces;

/// `EVAL_TOOLS`: the tools a question is answered with: the ones that look up. `validate_deck` is no part of them: it checks the
/// person's own decks, never a list written in the question.
pub const TOOLS: [&str; 7] =
    ["card_info", "search_cards", "rulings", "calculate", "hand_odds", "resolve_cards", "banlist"];

/// The rounds a question, a deck to mend and a puzzle may take, the last beyond its budget of moves.
const STEPS: usize = 8;
const OPTIMIZE_STEPS: usize = 14;
const PUZZLE_STEPS: usize = 8;

/// How much of what a grade read and of an answer's end is kept, in UTF-16 units.
const READ: usize = 200;
const ANSWER: usize = 400;

/// A decklist drawn as a picture: its file and its size.
pub type Draws = fn(&DecklistPicture) -> Result<(Vec<u8>, (i32, i32)), String>;

/// How a run is begun.
pub struct Sitting {
    /// The set.
    pub set: EvalSet,
    /// How many times each of its questions is asked.
    pub tries: i32,
    /// The connection it is asked of.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// The model, its requests ended by [`Self::stop`].
    pub model: Box<dyn ModelBackend + Send>,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// What runs them.
    pub runner: Box<dyn ToolRunner + Send>,
    /// Where each question's run is traced.
    pub traces: Traces,
    /// The cards the checker is told of.
    pub cards: Arc<CardIndex>,
    /// What draws a decklist's picture.
    pub draws: Draws,
    /// Ends it.
    pub stop: Stop,
    /// Called, from its thread, when [`Exam::told`] has something.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Sitting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sitting").field("set", &self.set.id).finish_non_exhaustive()
    }
}

/// What a run tells, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// So many of its questions are graded.
    Graded(usize),
    /// It is over, and what was graded, to be kept: none when nothing was.
    Over(Option<Box<EvalRun>>),
}

/// A run under way. Let go of, it stops.
#[derive(Debug)]
pub struct Exam {
    told: Receiver<Told>,
    stop: Stop,
    over: bool,
}

impl Exam {
    /// One begun on a thread of its own.
    ///
    /// # Errors
    ///
    /// No thread could be had, in words.
    pub fn begin(sitting: Sitting) -> Result<Self, String> {
        let (to, told) = channel();
        let stop = sitting.stop.clone();
        let made = thread::Builder::new().name("neue-ai-scores".into()).stack_size(64 << 20);
        made.spawn(move || sitting.all(&to)).map_err(|why| format!("The questions could not be asked: {why}"))?;
        Ok(Self { told, stop, over: false })
    }

    /// What it has told since, the oldest first. It never waits.
    pub fn told(&mut self) -> Option<Told> {
        if self.over {
            return None;
        }
        let told = match self.told.try_recv() {
            Ok(told) => told,
            Err(TryRecvError::Empty) => return None,
            // Its thread died: what it had is gone with it, and it is over all the same.
            Err(TryRecvError::Disconnected) => Told::Over(None),
        };
        self.over = matches!(told, Told::Over(_));
        Some(told)
    }

    /// It is to stop: what it graded comes with [`Told::Over`].
    pub fn stop(&self) {
        self.stop.stop();
    }
}

impl Drop for Exam {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

/// The last `n` UTF-16 units of `text`.
fn last(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(n)..])
}

fn first(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

fn wrong(read: impl Into<String>) -> Graded {
    Graded { pass: false, read: read.into() }
}

/// A table of a question's own, which answers every tool by itself.
struct Table<F>(F);

impl<F: FnMut(&str, &Object) -> Result<(String, bool), Thrown>> ToolRunner for Table<F> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let (text, is_error) = (self.0)(&call.name, &call.input)?;
        let mut result = ToolResult::new(&call.id, &call.name, &text);
        result.is_error = is_error;
        Ok(result)
    }
}

/// What a question's run is asked with.
struct Ask<'a> {
    /// What it is told first; the rules of the game follow.
    system: &'a str,
    prompt: &'a str,
    pictures: Vec<Image>,
    tools: Vec<ToolSpec>,
    steps: usize,
}

/// An answer graded, its words, and what it cost.
type Answered = (Graded, String, Usage);

impl Sitting {
    /// `startEval`'s work.
    fn all(mut self, to: &Sender<Told>) {
        let clock = self.traces.clock();
        let started = clock.now();
        let items = std::mem::take(&mut self.set.items);
        let (mut outcomes, mut usage) = (Vec::new(), Usage::default());
        for item in &items {
            let Some(outcome) = self.item(item, &mut usage) else { break };
            outcomes.push(outcome);
            let _ = to.send(Told::Graded(outcomes.len()));
            (self.wake)();
        }
        let run = (!outcomes.is_empty()).then(|| {
            Box::new(EvalRun {
                set: self.set.id.clone(),
                connection: self.connection.id.clone(),
                model: self.connection.model.clone(),
                at: started,
                tries: self.tries,
                stopped_early: outcomes.len() < items.len(),
                items: outcomes,
                tokens_in: usage.input.wrapping_add(usage.cache_read),
                tokens_out: usage.output,
            })
        });
        let _ = to.send(Told::Over(run));
        (self.wake)();
    }

    /// One question asked as often as it is to be; none once it was stopped.
    fn item(&mut self, item: &EvalItem, usage: &mut Usage) -> Option<ItemOutcome> {
        let clock = self.traces.clock();
        let (begun, mut passes, mut first_try) = (clock.now(), 0, None);
        for _ in 0..self.tries {
            let (graded, answer, spent) = match &item.grader {
                _ if self.set.checker => self.planted(item),
                Grader::Puzzle(id) => self.puzzle(item, id),
                Grader::Optimize(id) => self.optimize(item, id),
                _ => self.answer(item),
            }?;
            *usage = usage.plus(&spent);
            passes += i32::from(graded.pass);
            first_try.get_or_insert((graded, answer));
        }
        let (graded, answer) = first_try.unwrap_or_else(|| (wrong("not run"), String::new()));
        Some(ItemOutcome {
            id: item.id.clone(),
            passes,
            tries: self.tries,
            first_pass: graded.pass,
            read: first(&graded.read, READ),
            answer: last(&answer, ANSWER),
            ms: clock.now().wrapping_sub(begun),
        })
    }

    /// The tools there are of those named.
    fn offered(&self, named: &[&str]) -> Vec<ToolSpec> {
        self.tools.iter().filter(|tool| named.contains(&tool.name.as_str())).cloned().collect()
    }

    /// `answer(…)`: a question asked as a person's would be, the rules in and the look-up tools offered.
    fn answer(&mut self, item: &EvalItem) -> Option<Answered> {
        let pictures = match item.picture.as_ref().map(|of| (of, (self.draws)(of))) {
            None => Vec::new(),
            Some((of, Ok((bytes, (width, height))))) => vec![Image {
                file: format!("test-scores/{}.png", of.title),
                mime: "image/png".into(),
                width,
                height,
                // Its bytes are in the question alone, and kept nowhere.
                data: Some(deck_exports::base64(&bytes)),
            }],
            Some((_, Err(why))) => return Some((wrong(&why), why, Usage::default())),
        };
        let ask = Ask {
            system: eval_sets::INSTRUCTIONS,
            prompt: &item.prompt,
            pictures,
            tools: self.offered(&TOOLS),
            steps: STEPS,
        };
        let refusal = |_: &str| "Only look-ups are used while being tested.".to_string();
        let mut runner = Looking {
            runner: &mut *self.runner,
            open: TOOLS.map(str::to_string).into(),
            refusal: &refusal,
            heard: &mut |_, _| {},
        };
        let on = On { connection: &self.connection, prefs: &self.prefs, traces: &self.traces, stop: &self.stop };
        let (said, spent) = on.ask(&mut *self.model, ask, &mut runner)?;
        Some((eval::grade(&item.grader, &said), said, spent))
    }

    /// `playPuzzle(…)`: a table of its own with the puzzle's position, played within its budget; the goal is looked for on it.
    fn puzzle(&mut self, item: &EvalItem, id: &str) -> Option<Answered> {
        let Some(puzzle) = puzzles::by_id(id) else {
            return Some((wrong(format!("no puzzle {}", item.id)), String::new(), Usage::default()));
        };
        let mut table = match PuzzleTable::new(puzzle) {
            Ok(table) => table,
            Err(why) => return Some((wrong(format!("{why:?}")), String::new(), Usage::default())),
        };
        let ask = Ask {
            system: puzzle_table::RULES,
            prompt: &item.prompt,
            pictures: Vec::new(),
            tools: self.offered(&puzzle_table::TOOLS),
            steps: PUZZLE_STEPS + usize::try_from(puzzle.budget).unwrap_or(0),
        };
        let mut runner = Table(|name: &str, input: &Object| {
            table
                .tool(bare(name), input)
                .map_err(|why| Thrown { message: Some(why.to_string()), kind: "IllegalStateException".into() })
        });
        let on = On { connection: &self.connection, prefs: &self.prefs, traces: &self.traces, stop: &self.stop };
        let (said, spent) = on.ask(&mut *self.model, ask, &mut runner)?;
        let moves = table.lines.join("; ");
        let moves = if kotlin::is_blank(&moves) { "no moves" } else { &moves };
        Some((table.grade(), format!("Played: {moves}\n{said}"), spent))
    }

    /// `optimize(…)`: the deck's own table, graded on what was proposed there.
    fn optimize(&mut self, item: &EvalItem, id: &str) -> Option<Answered> {
        let Some(case) = optimizations::by_id(id) else {
            return Some((wrong(format!("no case {}", item.id)), String::new(), Usage::default()));
        };
        let mut table = OptimizeTable::new(case, self.traces.clock().now());
        let ask = Ask {
            system: optimizations::RULES,
            prompt: &item.prompt,
            pictures: Vec::new(),
            tools: self.offered(&optimizations::TOOLS),
            steps: OPTIMIZE_STEPS,
        };
        let mut runner = Table(|name: &str, input: &Object| Ok(table.tool(bare(name), input)));
        let on = On { connection: &self.connection, prefs: &self.prefs, traces: &self.traces, stop: &self.stop };
        let (said, spent) = on.ask(&mut *self.model, ask, &mut runner)?;
        Some((table.grade(), said, spent))
    }

    /// `checkPlanted(…)`: an answer with a mistake planted, or a clean one, given to the checker the panel uses.
    fn planted(&mut self, item: &EvalItem) -> Option<Answered> {
        let mut helper = Helper {
            session: "test-scores",
            connection: &self.connection,
            prefs: &self.prefs,
            model: &mut *self.model,
            tools: &self.tools,
            runner: &mut *self.runner,
            traces: &self.traces,
            stop: &self.stop,
        };
        let checked = helper.check(&item.prompt, &self.cards, false)?;
        let graded = match &item.grader {
            Grader::Planted { has_error, about } => eval::planted(*has_error, about, &checked.claims),
            _ => wrong("not a planted answer"),
        };
        let line = |claim: &Claim| {
            let verdict = match claim.verdict {
                Verdict::Ok => "OK",
                Verdict::Wrong => "WRONG",
                Verdict::Unsure => "UNSURE",
            };
            format!("{verdict}: {}", claim.claim)
        };
        let lines: Vec<String> = checked.claims.iter().map(line).collect();
        Some((graded, lines.join("\n"), checked.spent))
    }
}

/// What every question's run stands on.
struct On<'a> {
    connection: &'a AiConnection,
    prefs: &'a AiPrefs,
    traces: &'a Traces,
    stop: &'a Stop,
}

impl On<'_> {
    /// One question's run to its end: the last words said, or why it failed, and what it cost; none once it was stopped.
    fn ask(&self, model: &mut dyn ModelBackend, ask: Ask<'_>, runner: &mut dyn ToolRunner) -> Option<(String, Usage)> {
        let trace = self.traces.begin("test-scores", "test-scores", self.connection);
        let (clock, waits) = (self.traces.clock(), self.stop.clone());
        let mut agent = AgentLoop {
            max_steps: ask.steps,
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                let _ = waits.wait(std::time::Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
            }),
            budget: window(self.connection),
            ..AgentLoop::default()
        };
        let system = format!("{}\n\n{}", ask.system, rules_primer::TEXT);
        let history = vec![ChatTurn::user(ask.prompt, None, 0, ask.pictures)];
        let mut request = TurnRequest::new(&system, history, ask.tools);
        request.model.clone_from(&self.connection.model);
        request.effort.clone_from(&self.prefs.effort);
        let mut model = Unstopped(model, self.stop);
        let (mut said, mut spent) = (String::new(), Usage::default());
        let end = agent.run(&mut model, runner, &request, &mut |event| {
            trace.event(&event);
            match event {
                AgentEvent::Appended(turn) if turn.role == Role::Assistant && !kotlin::is_blank(&turn.text()) => {
                    said = turn.text();
                }
                AgentEvent::Done { usage, .. } => spent = usage,
                AgentEvent::Failed { message, .. } => said = format!("(failed: {message})"),
                _ => {}
            }
            if self.stop.stopped() { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) }
        });
        let stopped = end.is_break() || self.stop.stopped();
        trace.end(stopped);
        (!stopped).then_some((said, spent))
    }
}
