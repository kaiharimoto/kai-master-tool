//! Whether agents together answer better than one (`AiCrewTrial.kt`): every question of the sets asked twice of a connection,
//! once of a lead that may send scouts out at once and once of one loop alone, each question held to the same budget and
//! graded by code, the two read as pairs. Its reading is kept nowhere: it measures how the app is made.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use neue_core::ai::agent_loop::{ModelBackend, Thrown, ToolRunner};
use neue_core::ai::chat::{ToolResult, ToolUse, Usage};
use neue_core::ai::crew::agent_role;
use neue_core::ai::eval::trials::{self, Arm, BUDGET, SCOUTS};
use neue_core::ai::eval::{self, EvalItem, EvalSet, ItemOutcome, eval_sets};
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::providers::prices;
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use crate::exams::{ANSWER, Ask, Heard, On, READ, STEPS, TOOLS, first, last, told};
use crate::helper::{Looking, bare};
use crate::traces::Traces;

/// Makes a model of its own, its requests ended by the trial's stop; why there is none to be had.
pub type Models = dyn Fn() -> Result<Box<dyn ModelBackend + Send>, String> + Send + Sync;
/// Makes what runs a loop's tools.
pub type Runners = dyn Fn() -> Box<dyn ToolRunner + Send> + Send + Sync;

/// How a trial is begun.
pub struct Trying {
    /// The sets whose questions are asked.
    pub sets: Vec<EvalSet>,
    /// The connection they are asked of.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// Ai's name and soul, which each scout is told.
    pub who: (String, String),
    /// Every loop has a model of its own.
    pub models: Box<Models>,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// What runs them, one for each loop.
    pub runners: Box<Runners>,
    /// Where each loop is traced.
    pub traces: Traces,
    /// Ends it.
    pub stop: Stop,
    /// Called, from its thread, when it is over.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Trying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trying").finish_non_exhaustive()
    }
}

/// The two arms, the crew first; or why it did not run.
pub type Arms = Result<(Arm, Arm), String>;

/// A trial under way. Let go of, it stops.
#[derive(Debug)]
pub struct Trial {
    over: Receiver<Arms>,
    stop: Stop,
}

impl Trial {
    /// One begun on a thread of its own.
    ///
    /// # Errors
    ///
    /// No thread could be had, in words.
    pub fn begin(trying: Trying) -> Result<Self, String> {
        let (to, over) = channel();
        let stop = trying.stop.clone();
        let made = thread::Builder::new().name("neue-ai-trial".into()).stack_size(64 << 20);
        let run = move || {
            if let Some(arms) = trying.arms().transpose() {
                let _ = to.send(arms);
            }
            drop(to);
            (trying.wake)();
        };
        made.spawn(run).map_err(|why| format!("The questions could not be asked: {why}"))?;
        Ok(Self { over, stop })
    }

    /// What it came to, once: none while it goes on.
    pub fn over(&self) -> Option<Arms> {
        match self.over.try_recv() {
            Ok(arms) => Some(arms),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("it ended without a word".into())),
        }
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

/// The lead's tools: those that look, and the one that sends scouts out.
struct Lead<'a, F> {
    look: Looking<'a>,
    send: F,
}

impl<F: FnMut(&ToolUse) -> ToolResult> ToolRunner for Lead<'_, F> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        if bare(&call.name) == "scouts" { Ok((self.send)(call)) } else { self.look.run(call) }
    }
}

/// An arm as it fills.
#[derive(Default)]
struct Filling {
    items: Vec<ItemOutcome>,
    usage: Usage,
    scouts: i32,
    over: i32,
}

impl Filling {
    /// An answer in, held to the budget with all that was `spent` on it.
    fn take(&mut self, item: &EvalItem, said: &str, spent: &Usage, ms: i64) {
        let graded = eval::grade(&item.grader, said);
        let outcome = ItemOutcome {
            id: item.id.clone(),
            passes: i32::from(graded.pass),
            tries: 1,
            first_pass: graded.pass,
            read: first(&graded.read, READ),
            answer: last(said, ANSWER),
            ms,
        };
        let tokens = trials::tokens(spent);
        self.usage = self.usage.plus(spent);
        self.over += i32::from(tokens > BUDGET);
        self.items.push(trials::held(&outcome, tokens));
    }

    fn arm(self, connection: &AiConnection) -> Arm {
        let price = prices::of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
        let dollars = prices::total(&[(price, self.usage)]);
        Arm { items: self.items, dollars, asked: self.scouts, over_budget: self.over }
    }
}

fn refused(call: &ToolUse, why: &str) -> ToolResult {
    ToolResult { is_error: true, ..ToolResult::new(&call.id, &call.name, why) }
}

impl Trying {
    fn on(&self) -> On<'_> {
        On { connection: &self.connection, traces: &self.traces, stop: &self.stop }
    }

    fn look(&self) -> Vec<ToolSpec> {
        self.tools.iter().filter(|tool| TOOLS.contains(&tool.name.as_str())).cloned().collect()
    }

    /// `crewTrial`: none once it was stopped.
    fn arms(&self) -> Result<Option<(Arm, Arm)>, String> {
        let (mut lead, mut alone) = ((self.models)()?, (self.models)()?);
        let (mut with, mut without) = ((self.runners)(), (self.runners)());
        let (mut crew, mut single) = (Filling::default(), Filling::default());
        let clock = self.traces.clock();
        for item in self.sets.iter().flat_map(|set| &set.items) {
            let begun = clock.now();
            let mut spent = Usage::default();
            let mut scouts = 0;
            let mut broke = None;
            let mut send = |call: &ToolUse| self.send(call, &mut spent, &mut scouts, &mut broke);
            let Some(heard) = self.asks(item, &mut *lead, &mut *with, Some(&mut send)) else { return Ok(None) };
            if let Some(why) = broke {
                return Err(why);
            }
            let (said, own) = heard.answer();
            crew.scouts += scouts;
            crew.take(item, &said, &own.plus(&spent), clock.now().wrapping_sub(begun));
            let begun = clock.now();
            let Some(heard) = self.asks(item, &mut *alone, &mut *without, None) else { return Ok(None) };
            let (said, spent) = heard.answer();
            single.take(item, &said, &spent, clock.now().wrapping_sub(begun));
        }
        Ok(Some((crew.arm(&self.connection), single.arm(&self.connection))))
    }

    /// `answer(…)`: a question asked as Test scores ask it, `send` the one tool more that a lead has.
    fn asks(
        &self,
        item: &EvalItem,
        model: &mut dyn ModelBackend,
        runner: &mut dyn ToolRunner,
        send: Option<&mut dyn FnMut(&ToolUse) -> ToolResult>,
    ) -> Option<Heard> {
        let mut tools = self.look();
        tools.extend(send.is_some().then(trials::scouts_tool));
        let ask = Ask {
            system: told(eval_sets::INSTRUCTIONS),
            prompt: &item.prompt,
            pictures: Vec::new(),
            tools,
            steps: STEPS,
            effort: &self.prefs.effort,
            trace: ("test-scores", "test-scores"),
        };
        let refusal = |_: &str| "Only look-ups are used while being tested.".to_string();
        let mut look =
            Looking { runner, open: TOOLS.map(str::to_string).into(), refusal: &refusal, heard: &mut |_, _| {} };
        match send {
            Some(send) => self.on().ask(model, ask, &mut Lead { look, send }),
            None => self.on().ask(model, ask, &mut look),
        }
    }

    /// The lead's call: up to three questions, a scout each, all at once, and their reports together.
    fn send(&self, call: &ToolUse, spent: &mut Usage, scouts: &mut i32, broke: &mut Option<String>) -> ToolResult {
        if trials::tokens(spent) > BUDGET {
            return refused(call, "The budget for this question is spent: answer with what you have.");
        }
        let most = usize::try_from(SCOUTS).unwrap_or(0);
        let asked = tool_spec::strings(&call.input, "questions").into_iter().filter(|q| !kotlin::is_blank(q));
        let questions: Vec<String> = asked.take(most).collect();
        if questions.is_empty() {
            return refused(call, "Give each scout a question.");
        }
        let reports: Vec<Result<Option<(String, Usage)>, String>> = thread::scope(|all| {
            let begun: Vec<_> = questions
                .iter()
                .map(|question| {
                    let made = thread::Builder::new().name("neue-ai-scout".into()).stack_size(64 << 20);
                    made.spawn_scoped(all, move || self.scout(question))
                })
                .collect();
            let ended = begun.into_iter().map(|scout| match scout {
                Ok(scout) => scout.join().unwrap_or_else(|_| Err("a scout broke down".into())),
                Err(why) => Err(format!("a scout could not be sent: {why}")),
            });
            ended.collect()
        });
        let mut words = Vec::new();
        for (question, report) in questions.iter().zip(reports) {
            match report {
                Ok(Some((report, used))) => {
                    *spent = spent.plus(&used);
                    words.push(format!("Scout asked: {question}\n{report}"));
                }
                // It was stopped, and so is the lead.
                Ok(None) => {}
                Err(why) => *broke = Some(why),
            }
        }
        *scouts += i32::try_from(questions.len()).unwrap_or(0);
        ToolResult::new(&call.id, &call.name, &words.join("\n\n"))
    }

    /// `scout(…)`: the look-ups alone, a scout's own instructions; its report and what it spent, a failed one's too.
    fn scout(&self, question: &str) -> Result<Option<(String, Usage)>, String> {
        let role = agent_role::scout();
        let (mut model, mut runner) = ((self.models)()?, (self.runners)());
        let ask = Ask {
            system: format!("{}\n\n{}", prompt_builder::helper(&self.who.0, &self.who.1), role.instructions),
            prompt: question,
            pictures: Vec::new(),
            tools: self.look(),
            steps: usize::try_from(role.steps).unwrap_or(STEPS),
            effort: &role.effort,
            trace: ("scout", "crew-trial"),
        };
        let refusal = |_: &str| "A scout here can only look up.".to_string();
        let mut look = Looking {
            runner: &mut *runner,
            open: TOOLS.map(str::to_string).into(),
            refusal: &refusal,
            heard: &mut |_, _| {},
        };
        let Some(heard) = self.on().ask(&mut *model, ask, &mut look) else { return Ok(None) };
        let said = heard.failed.map_or(heard.said, |why| format!("(the scout failed: {why})"));
        let said = if kotlin::is_blank(&said) { "(the scout gave no report)".to_string() } else { said };
        Ok(Some((said, heard.rounds)))
    }
}
