//! Two measurement runs of the app's own design (`AiAdvisorTrial.kt`, `AiCrewTrial.kt`; `docs/phases/O.md` §11): every item asked
//! twice on one connection, by an advised model or by a lead with scouts, and by one loop alone, each answer graded by code
//! and the two arms read as pairs. Neither is kept: they measure the design and not the person's connection.

use neue_core::ai::agent_loop::{ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{ChatTurn, ToolUse, Usage};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::consult_brief;
use neue_core::ai::eval::trials::{self, Arm, BUDGET, SCOUTS};
use neue_core::ai::eval::{EvalSet, ItemOutcome};
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use crate::helper::bare;
use crate::scores::{Asker, Loop, looks, run, told};
use crate::traces::Traces;

/// The first arm's outcomes and the loop's alone.
pub type Arms = (Arm, Arm);

/// Ai's name and soul, for whoever helps it.
pub type Ai<'a> = (&'a str, &'a str);

/// Whoever helps an arm: what it is, the words said when it may not, fails or says nothing, and what it is traced as.
struct Helps {
    role: AgentRole,
    trace: (&'static str, &'static str),
    refused: &'static str,
    failed: &'static str,
    silent: &'static str,
}

pub(crate) fn stopped() -> Thrown {
    Thrown { message: Some("it was stopped".into()), kind: "CancellationException".into() }
}

/// What a helper is run with, apart from the arm it helps.
struct Apart<'a> {
    traces: &'a Traces,
    stop: &'a Stop,
    connection: &'a AiConnection,
    look: Vec<ToolSpec>,
}

impl<'a> Apart<'a> {
    fn of(asker: &Asker<'a>) -> Self {
        Apart { traces: asker.traces, stop: asker.stop, connection: asker.connection, look: asker.look() }
    }

    /// One helper's loop: the look-ups only, its role's own instructions, its last words and what it spent: at its end, and
    /// round by round.
    fn helped(
        &self,
        runner: &mut dyn ToolRunner,
        model: &mut dyn ModelBackend,
        (name, soul): Ai<'_>,
        (by, ask): (&Helps, &str),
        on: &str,
    ) -> Result<(String, Usage, Usage), Thrown> {
        let system = format!("{}\n\n{}", prompt_builder::helper(name, soul), by.role.instructions);
        let history = vec![ChatTurn::user(ask, None, 0, Vec::new())];
        let mut request = TurnRequest::new(&system, history, self.look.clone());
        (request.model, request.effort) = (on.to_string(), by.role.effort.clone());
        let how = Loop { trace: by.trace, steps: usize::try_from(by.role.steps).unwrap_or(1), failed: by.failed };
        let went = run((self.traces, self.stop, self.connection), model, how, &request, &mut |call| {
            looks(runner, call, by.refused)
        });
        let went = went.ok_or_else(stopped)?;
        let said = if kotlin::is_blank(&went.said) { by.silent.to_string() } else { went.said };
        Ok((said, went.spent, went.rounds))
    }
}

fn ran(is: &str, call: &ToolUse) -> bool {
    bare(&call.name) == is
}

/// A scout of the crew's trial, as many times as it is sent: from any thread, each with a model and a runner of its own.
pub struct Scouts<'a> {
    apart: Apart<'a>,
    ai: Ai<'a>,
    by: Helps,
}

impl std::fmt::Debug for Scouts<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scouts").finish_non_exhaustive()
    }
}

impl Scouts<'_> {
    /// `scout(…)`: its report on `question`, and what it spent round by round: one that failed spent what its rounds did.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn ask(
        &self,
        model: &mut dyn ModelBackend,
        runner: &mut dyn ToolRunner,
        question: &str,
    ) -> Result<(String, Usage), Thrown> {
        let on = &self.apart.connection.model;
        self.apart.helped(runner, model, self.ai, (&self.by, question), on).map(|(said, _, rounds)| (said, rounds))
    }
}

/// Sends a scout out with each of the questions, and brings their reports back in the questions' order. It is given what runs
/// the lead's own look-ups too.
pub type Sends<'a> =
    &'a mut dyn FnMut(&Scouts<'_>, &[String], &mut dyn ToolRunner) -> Result<Vec<(String, Usage)>, Thrown>;

/// `crewTrial(sets, connection, …)`: a lead that may send scouts against one loop, each item held to
/// [`trials::BUDGET`] tokens with its scouts'. The two models are the lead's and the loop's; none once stopped.
#[must_use]
pub fn crew(
    asker: &mut Asker<'_>,
    ai: Ai<'_>,
    sets: &[EvalSet],
    (lead, alone): (&mut dyn ModelBackend, &mut dyn ModelBackend),
    sends: Sends<'_>,
    price: Option<&Price>,
) -> Option<Arms> {
    let by = Helps {
        role: agent_role::scout(),
        trace: ("scout", "crew-trial"),
        refused: "A scout here can only look up.",
        failed: "the scout failed",
        silent: "(the scout gave no report)",
    };
    let (clock, name) = (asker.traces.clock(), asker.connection.model.clone());
    let (spec, out) = (trials::scouts_tool(), Scouts { apart: Apart::of(asker), ai, by });
    let (mut first, mut second) = (Vec::new(), Vec::new());
    let (mut crews, mut loops) = (Usage::default(), Usage::default());
    let (mut scouts, mut over) = (0, (0, 0));
    for item in sets.iter().flat_map(|s| &s.items) {
        let (mut spent, at) = (Usage::default(), clock.now());
        let answered = asker.answer(lead, item, (&name, Some(spec.clone())), &mut |call, runner| {
            if !ran(&spec.name, call) {
                return None;
            }
            if trials::tokens(&spent) > BUDGET {
                let why = "The budget for this question is spent: answer with what you have.";
                return Some(Ok(told(call, why, true)));
            }
            let questions = tool_spec::strings(&call.input, "questions");
            let most = usize::try_from(SCOUTS).unwrap_or(0);
            let questions: Vec<String> = questions.into_iter().filter(|q| !kotlin::is_blank(q)).take(most).collect();
            if questions.is_empty() {
                return Some(Ok(told(call, "Give each scout a question.", true)));
            }
            let mut reports = Vec::new();
            let came = match sends(&out, &questions, runner) {
                Ok(came) => came,
                Err(why) => return Some(Err(why)),
            };
            for (q, (said, rounds)) in questions.iter().zip(came) {
                spent = spent.plus(&rounds);
                reports.push(format!("Scout asked: {q}\n{said}"));
            }
            scouts += i32::try_from(questions.len()).unwrap_or(0);
            Some(Ok(told(call, &reports.join("\n\n"), false)))
        });
        let (graded, said, usage) = answered?;
        let whole = usage.plus(&spent);
        crews = crews.plus(&whole);
        let tokens = trials::tokens(&whole);
        over.0 += i32::from(tokens > BUDGET);
        let out = ItemOutcome::new(&item.id, (i32::from(graded.pass), 1), &graded, &said, clock.now() - at);
        first.push(trials::held(&out, tokens));

        let at = clock.now();
        let (graded, said, usage) = asker.answer(alone, item, (&name, None), &mut |_, _| None)?;
        loops = loops.plus(&usage);
        let tokens = trials::tokens(&usage);
        over.1 += i32::from(tokens > BUDGET);
        let out = ItemOutcome::new(&item.id, (i32::from(graded.pass), 1), &graded, &said, clock.now() - at);
        second.push(trials::held(&out, tokens));
    }
    let dollars = |usage: Usage| prices::total(&[(price, usage)]);
    Some((
        Arm { items: first, dollars: dollars(crews), asked: scouts, over_budget: over.0 },
        Arm { items: second, dollars: dollars(loops), asked: 0, over_budget: over.1 },
    ))
}

/// The three models of the advisor's trial, by name: who answers, who is consulted, and who answers alone.
#[derive(Debug, Clone, Copy)]
pub struct Named<'a> {
    /// Answers with `consult` offered.
    pub executor: &'a str,
    /// Is consulted.
    pub advisor: &'a str,
    /// Answers with nothing more.
    pub alone: &'a str,
}

/// `advisorTrial(sets, connection, …)`: a model that may consult a stronger one against that one alone, each at its own price.
/// None once stopped.
#[must_use]
pub fn advised(
    asker: &mut Asker<'_>,
    ai: Ai<'_>,
    sets: &[EvalSet],
    names: Named<'_>,
    (executor, advisor, alone): (&mut dyn ModelBackend, &mut dyn ModelBackend, &mut dyn ModelBackend),
    price: &dyn Fn(&str) -> Option<&'static Price>,
) -> Option<Arms> {
    let by = Helps {
        role: agent_role::advisor(),
        trace: ("consult", "advisor-trial"),
        refused: "An advisor here can only look up.",
        failed: "the advisor failed",
        silent: "(the advisor gave no answer)",
    };
    let clock = asker.traces.clock();
    let (spec, apart) = (ai_tools::named("consult").cloned(), Apart::of(asker));
    let (mut first, mut second) = (Vec::new(), Vec::new());
    let mut spent = (Usage::default(), Usage::default(), Usage::default());
    let mut consults = 0;
    for item in sets.iter().flat_map(|s| &s.items) {
        let (mut had, at) = (0, clock.now());
        let answered = asker.answer(executor, item, (names.executor, spec.clone()), &mut |call, runner| {
            if !ran("consult", call) {
                return None;
            }
            if had >= consult_brief::DEFAULT_CAP {
                let why = "No more consults for this question: decide with what you have.";
                return Some(Ok(told(call, why, true)));
            }
            had += 1;
            consults += 1;
            let mut question = tool_spec::string(&call.input, "question").unwrap_or_default().to_string();
            let refs = tool_spec::strings(&call.input, "refs");
            if !refs.is_empty() {
                question += &format!("\n\nCards it names: {}", refs.join(", "));
            }
            let brief = consult_brief::build(&question, &[], "someone answering a test question");
            Some(apart.helped(runner, advisor, ai, (&by, &brief), names.advisor).map(|(said, used, _)| {
                spent.1 = spent.1.plus(&used);
                told(call, &consult_brief::answer(&said), false)
            }))
        });
        let (graded, said, usage) = answered?;
        spent.0 = spent.0.plus(&usage);
        first.push(ItemOutcome::new(&item.id, (i32::from(graded.pass), 1), &graded, &said, clock.now() - at));

        let at = clock.now();
        let (graded, said, usage) = asker.answer(alone, item, (names.alone, None), &mut |_, _| None)?;
        spent.2 = spent.2.plus(&usage);
        second.push(ItemOutcome::new(&item.id, (i32::from(graded.pass), 1), &graded, &said, clock.now() - at));
    }
    let both = prices::total(&[(price(names.executor), spent.0), (price(names.advisor), spent.1)]);
    let one = prices::total(&[(price(names.alone), spent.2)]);
    Some((
        Arm { items: first, dollars: both, asked: consults, over_budget: 0 },
        Arm { items: second, dollars: one, asked: 0, over_budget: 0 },
    ))
}
