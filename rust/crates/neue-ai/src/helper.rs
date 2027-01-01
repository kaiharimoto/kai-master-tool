//! Helpers with a fresh mind (`AiHelpers.kt`): the look at an answer once it is written, a big reading job handed on
//! (`delegate`) and an advisor's opinion (`consult`), as they run where no crew does. Each is a request of its own on the
//! conversation's connection, with tools that look and no others: what a helper was not offered is refused here, before
//! whoever runs the tools hears of it. On the desk a crew answers `delegate` and `consult` instead (R6.8).
//!
//! None of it is heard once it was stopped: `None` says so, and whoever asked puts nothing in its place.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::time::Duration;

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::{self, AiSession, ChatTurn, Context, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::check::fact_check::{self, Check, Claim};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::consult_brief::{self, Ref};
use neue_core::ai::evidence::numbers;
use neue_core::ai::memory::reflection;
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::queued::Queued;
use neue_core::ai::text::chat_markdown;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::{ai_tools, tool_tiers};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use crate::talk::window;
use crate::traces::Traces;

/// `CHECKER_STEPS`: the checker's rounds.
pub const CHECKER_STEPS: usize = 8;

/// What a helper runs with.
pub struct Helper<'a> {
    /// The conversation it helps, for the traces.
    pub session: &'a str,
    /// The connection the run began on.
    pub connection: &'a AiConnection,
    /// The settings as they stand now.
    pub prefs: &'a AiPrefs,
    /// A model of its own, its requests ended by [`Self::stop`]: never the conversation's, which is in the middle of a turn.
    pub model: &'a mut dyn ModelBackend,
    /// Every tool there is.
    pub tools: &'a [ToolSpec],
    /// What runs them.
    pub runner: &'a mut dyn ToolRunner,
    /// Where its run is traced.
    pub traces: &'a Traces,
    /// Ends it.
    pub stop: &'a Stop,
}

impl std::fmt::Debug for Helper<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Helper").finish_non_exhaustive()
    }
}

/// `CheckerResult`: the checker's claims, what it spent, and whether it finished within its steps (H14).
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    /// Each claim, held to what was looked up.
    pub claims: Vec<Claim>,
    /// What it cost.
    pub spent: Usage,
    /// Whether it came to its end.
    pub complete: bool,
}

/// What came of a run.
#[derive(Default)]
struct Ran {
    /// The last words it wrote.
    said: String,
    failed: Option<String>,
    spent: Usage,
    /// Why its last words are no whole answer, where they are not ([`Ending`]).
    short: Option<&'static str>,
}

/// How a run of a helper's ends, watched as it goes: what it wrote last may be a note on the way, or the half of an answer.
#[derive(Default)]
pub(crate) struct Ending {
    /// A tool ran since it wrote anything.
    note: bool,
}

/// The answer was cut off at the model's length limit, or by the connection.
const CUT_OFF: &str = "(The helper's answer was cut off; this is what it had.)";
/// The model would not go on.
const REFUSED: &str = "(The helper's model refused to go on; this is what it had.)";
/// It ended with nothing said after its last tool.
pub(crate) const UNREPORTED: &str = "(The helper ended without a report; this is the last it wrote.)";

impl Ending {
    /// It wrote something.
    pub fn wrote(&mut self) {
        self.note = false;
    }

    /// A tool ran.
    pub fn ran(&mut self) {
        self.note = true;
    }

    /// It is over: what stands before its last words, where they are no whole answer.
    pub fn over(&self, stop: StopReason, out_of_steps: bool) -> Option<&'static str> {
        match stop {
            _ if out_of_steps => Some(prompt_builder::HELPER_CUT_SHORT),
            StopReason::MaxTokens | StopReason::Cancelled | StopReason::Error => Some(CUT_OFF),
            StopReason::Refusal => Some(REFUSED),
            _ => self.note.then_some(UNREPORTED),
        }
    }
}

/// `call.name.removePrefix("mcp__neue__")`.
pub(crate) fn bare(name: &str) -> &str {
    name.strip_prefix("mcp__neue__").unwrap_or(name)
}

/// The tools a helper was offered and no others; what each said is told to `heard`.
pub(crate) struct Looking<'a> {
    pub runner: &'a mut dyn ToolRunner,
    pub open: Vec<String>,
    pub refusal: &'a dyn Fn(&str) -> String,
    pub heard: &'a mut dyn FnMut(&str, &ToolResult),
}

impl ToolRunner for Looking<'_> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let name = bare(&call.name);
        if !self.open.iter().any(|open| open == name) {
            let mut refused = ToolResult::new(&call.id, &call.name, &(self.refusal)(&call.name));
            refused.is_error = true;
            return Ok(refused);
        }
        let result = self.runner.run(call)?;
        (self.heard)(name, &result);
        Ok(result)
    }
}

/// A model that is not asked once it was stopped, as in the wait before another try.
pub(crate) struct Unstopped<'a>(pub &'a mut dyn ModelBackend, pub &'a Stop);

impl ModelBackend for Unstopped<'_> {
    fn runs_own_loop(&self) -> bool {
        self.0.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.0.takes_queue_mid_run()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        if self.1.stopped() { ControlFlow::Break(()) } else { self.0.turn(request, inbox, emit) }
    }
}

impl Helper<'_> {
    /// One run of a helper's to its end, or until `enough` says so once a tool was used; none once it was stopped.
    fn run(
        &mut self,
        (mode, steps): (&str, usize),
        request: &TurnRequest,
        refusal: &dyn Fn(&str) -> String,
        heard: &mut dyn FnMut(&str, &ToolResult),
        enough: &dyn Fn() -> bool,
    ) -> Option<Ran> {
        let trace = self.traces.begin(mode, self.session, self.connection);
        let (clock, waits) = (self.traces.clock(), self.stop.clone());
        let mut agent = AgentLoop {
            max_steps: steps,
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                let _ = waits.wait(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
            }),
            budget: window(self.connection),
            ..AgentLoop::default()
        };
        let open = request.tools.iter().map(|t| t.name.clone()).collect();
        let mut runner = Looking { runner: &mut *self.runner, open, refusal, heard };
        let mut counted = trace.counted(&mut *self.model, self.connection);
        let mut model = Unstopped(&mut counted, self.stop);
        let mut ran = Ran::default();
        let stop = self.stop;
        let (mut had, mut ending) = (false, Ending::default());
        let end = agent.run(&mut model, &mut runner, request, &mut |event| {
            trace.event(&event);
            match event {
                AgentEvent::Appended(turn) if turn.role == Role::Assistant => {
                    let text = turn.text();
                    if !kotlin::is_blank(&text) {
                        ran.said = text;
                        ending.wrote();
                    }
                }
                AgentEvent::Failed { message, .. } => ran.failed = Some(message),
                // One that fails is paid for as far as it came.
                AgentEvent::Round { usage, .. } => ran.spent = ran.spent.plus(&usage),
                AgentEvent::Done { usage, stop, out_of_steps, .. } => {
                    (ran.spent, ran.short) = (usage, ending.over(stop, out_of_steps));
                }
                AgentEvent::ToolDone(..) => {
                    ending.ran();
                    had = enough();
                }
                _ => {}
            }
            if had || stop.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        let stopped = end.is_break() && !had || stop.stopped();
        trace.end(stopped);
        (!stopped).then_some(ran)
    }

    fn request(&self, system: &str, ask: &str, tools: Vec<ToolSpec>, effort: &str) -> TurnRequest {
        let mut request = TurnRequest::new(system, vec![ChatTurn::user(ask, None, 0, Vec::new())], tools);
        request.model.clone_from(&self.connection.model);
        request.effort = effort.to_string();
        request
    }

    /// The tools named that the person's word leaves open on this connection.
    fn open(&self, named: &[String]) -> Vec<ToolSpec> {
        let look: Vec<ToolSpec> = self.tools.iter().filter(|t| named.contains(&t.name)).cloned().collect();
        tool_tiers::offered(&look, self.prefs, Some(self.connection)).into_iter().cloned().collect()
    }

    /// `delegateHere(task, steps)`: a big reading job, done by the same model with a fresh history and the tools that look,
    /// `name` and `soul` being Ai's. Its report, so that the conversation carries that and not the reading.
    ///
    /// # Errors
    ///
    /// It could not begin, failed, or came back with nothing, in words.
    pub fn delegate(&mut self, (name, soul): (&str, &str), task: &str, steps: usize) -> Option<Result<String, String>> {
        if self.model.runs_own_loop() {
            let why = "A helper needs an API connection; on a plan's command-line app, do the reading yourself.";
            return Some(Err(why.to_string()));
        }
        let look = self.open(ai_tools::read_only());
        let system = prompt_builder::helper(name, soul);
        let mut request = self.request(&system, &format!("The job: {}", kotlin::trim(task)), look, "medium");
        request.server_web = tool_tiers::server_web(self.prefs, Some(self.connection));
        let refusal = |name: &str| format!("A helper can only look; {name} is not one of its tools.");
        let ran = self.run(("delegate", steps), &request, &refusal, &mut |_, _| {}, &|| false)?;
        Some(match ran {
            Ran { failed: Some(why), .. } => Err(why),
            // Stopped at its cap or cut off, its last words are a note on the way and not a report: the assistant is told so.
            Ran { said, short: Some(short), .. } if short != UNREPORTED || !said.is_empty() => {
                let had = if said.is_empty() { "(Nothing written yet.)" } else { &said };
                Ok(format!("{short}\n\n{had}"))
            }
            Ran { said, .. } if said.is_empty() => Err("The helper came back without a report.".to_string()),
            Ran { said, .. } => Ok(said),
        })
    }

    /// `consult(question, refs)` where no crew runs: an advisor's opinion on `question`, given `refs` read whole and nothing of
    /// the conversation. `deck` is the open one; `asked` how many this run of the conversation's has had, counted here.
    ///
    /// # Errors
    ///
    /// It could not begin, failed, or came back with nothing, in words.
    pub fn consult(
        &mut self,
        (name, soul): (&str, &str),
        question: &str,
        refs: &[String],
        deck: Option<&str>,
        asked: &mut i32,
    ) -> Option<Result<String, String>> {
        if kotlin::is_blank(question) {
            return Some(Err("Say the question in full.".to_string()));
        }
        let most = usize::try_from(consult_brief::MOST_REFS).unwrap_or(0);
        let refs = match read_refs(&mut *self.runner, &refs[..refs.len().min(most)], deck) {
            Ok(refs) => refs,
            Err(why) => return Some(Err(why)),
        };
        if self.stop.stopped() {
            return None;
        }
        let brief = consult_brief::build(question, &refs, "");
        if *asked >= consult_brief::DEFAULT_CAP {
            return Some(Err(format!(
                "No more consults in this answer: {} were asked. Decide with what you have.",
                consult_brief::DEFAULT_CAP
            )));
        }
        *asked += 1;
        if self.model.runs_own_loop() {
            let why =
                "An advisor needs an API connection here; on a plan's command-line app, think it through yourself.";
            return Some(Err(why.to_string()));
        }
        let role = agent_role::advisor();
        let look = self.open(&role.tools);
        let system = format!("{}\n\n{}", prompt_builder::helper(name, soul), role.instructions);
        let mut request = self.request(&system, &brief, look, &role.effort);
        request.server_web = tool_tiers::server_web(self.prefs, Some(self.connection));
        let steps = usize::try_from(role.steps).unwrap_or(1);
        let refusal = |name: &str| format!("An advisor can only look; {name} is not one of its tools.");
        let ran = self.run(("consult", steps), &request, &refusal, &mut |_, _| {}, &|| false)?;
        Some(match ran {
            Ran { failed: Some(why), .. } => Err(why),
            Ran { said, .. } if said.is_empty() => Err("The advisor came back without an answer.".to_string()),
            Ran { said, short: Some(short), .. } => Ok(consult_brief::answer(&format!("{short}\n\n{said}"))),
            Ran { said, .. } => Ok(consult_brief::answer(&said)),
        })
    }

    /// An ask that is no conversation's, answered by one tool alone: `ask` put to the model with `tools` and nothing else, any
    /// other refused with the words `alone`, and over once there is `enough`.
    ///
    /// # Errors
    ///
    /// It failed, in words.
    pub(crate) fn asks(
        &mut self,
        (mode, steps, effort): (&str, usize, &str),
        (system, ask): (&str, &str),
        tools: Vec<ToolSpec>,
        (alone, enough): (&str, &dyn Fn() -> bool),
    ) -> Option<Result<(), String>> {
        let request = self.request(system, ask, tools, effort);
        let ran = self.run((mode, steps), &request, &|_| alone.to_string(), &mut |_, _| {}, enough)?;
        Some(ran.failed.map_or(Ok(()), Err))
    }

    /// A conversation read back once it is over (`reflect`), with the memory tools alone: what it spent, also where it failed, and why
    /// it did, in words.
    pub fn reflect(&mut self, (system, ask): (&str, &str)) -> Option<(Usage, Result<(), String>)> {
        let tools = self.open(&reflection::TOOLS.map(String::from));
        let request = self.request(system, ask, tools, "low");
        let of = ("reflect", reflection::STEPS);
        let ran = self.run(of, &request, &reflection::refusal, &mut |_, _| {}, &|| false)?;
        Some((ran.spent, ran.failed.map_or(Ok(()), Err)))
    }

    /// The deck `id` as Ai's own tool reads it; none where it does not.
    fn deck_of(&mut self, id: &str) -> Option<String> {
        let mut input = Object::default();
        input.put("deck_id", Element::string(id));
        let (extra, extra_from) = (None, String::new());
        let call = ToolUse { id: "deck".to_string(), name: "get_deck".to_string(), input, extra, extra_from };
        self.runner.run(&call).ok().filter(|got| !got.is_error).map(|got| got.content)
    }

    /// `runChecker(model, connection, reply, table)`: the checker run on `reply`, its \u{201c}ok\u{201d}s held to what it
    /// looked up. `table`: coaching at the duel table, checked against the table, its rules and the app's own search too.
    /// `deck`: the saved deck the conversation is about.
    pub fn check(&mut self, reply: &str, index: &CardIndex, table: bool, deck: Option<&str>) -> Option<Checked> {
        let cards: Vec<(String, String)> = chat_markdown::cards(reply)
            .iter()
            .filter_map(|name| {
                let card = index.by_name(name).or_else(|| match card_words::resolve(name, index) {
                    Resolved::Found { card, .. } => Some(card),
                    Resolved::Unknown { .. } => None,
                })?;
                Some((card.name.clone(), card.description.clone()))
            })
            .collect();
        let (system, look): (_, &[&str]) = if table {
            (fact_check::DUEL_CHECKER, &fact_check::DUEL_LOOK)
        } else {
            (fact_check::CHECKER, &fact_check::LOOK)
        };
        let tools = self.tools.iter().filter(|t| look.contains(&t.name.as_str())).cloned().collect();
        // Away from the table alone: there a hand is hidden, and the deck's list is not what is asked of.
        let deck = deck.filter(|_| !table).and_then(|id| self.deck_of(id));
        let brief = fact_check::brief(reply, &cards) + &deck.as_deref().map(fact_check::deck_words).unwrap_or_default();
        let request = self.request(system, &brief, tools, "low");
        // What its look-ups said, and, apart, what is a bare number: a calculation's answer is read as one.
        let heard = RefCell::new((Vec::new(), Vec::new()));
        let refusal = |_: &str| {
            if table {
                "A checker can only look: cards, rulings, numbers, the table and the search."
            } else {
                "A checker can only look up cards, rulings and numbers."
            }
            .to_string()
        };
        let ran = self.run(
            ("fact-check", CHECKER_STEPS),
            &request,
            &refusal,
            &mut |name, result| {
                if !result.is_error {
                    let (looked, calculated) = &mut *heard.borrow_mut();
                    let into = if numbers::BARE_TOOLS.contains(&name) { calculated } else { looked };
                    into.push(numbers::answer(name, &result.content).to_string());
                }
            },
            &|| false,
        )?;
        let (looked, calculated) = heard.into_inner();
        let texts: Vec<String> = cards.into_iter().map(|(_, text)| text).collect();
        let grounded = fact_check::ground(fact_check::parse(&ran.said), &looked, &texts, &calculated);
        let cut = ran.short.is_some_and(|short| short != UNREPORTED);
        let refused = (ran.short == Some(REFUSED)).then(|| "the model refused to look at it".to_string());
        if let Some(why) = ran.failed.or(refused) {
            // Nothing was found of the answer, right or wrong, and the person is told why.
            return Some(Checked { claims: vec![fact_check::not_made(&why)], spent: ran.spent, complete: true });
        }
        let claims = if cut {
            // What it finished stands, and what it did not reach is listed as unchecked, never as ok and never dropped.
            fact_check::unfinished(reply, grounded)
        } else if grounded.is_empty() {
            fact_check::unreadable(&ran.said)
        } else {
            grounded
        };
        Some(Checked { claims, spent: ran.spent, complete: !cut })
    }
}

/// `readRefs(refs)`: each read whole by the tool that reads it: an entry of the open deck's brain, else a card. A replay is
/// never one: its own tools read it, and they keep a held-out one back.
///
/// # Errors
///
/// A tool threw.
pub fn read_refs(runner: &mut dyn ToolRunner, refs: &[String], deck: Option<&str>) -> Result<Vec<Ref>, String> {
    let mut read = Vec::new();
    let named = refs.iter().map(|r| kotlin::trim(r)).filter(|r| !r.is_empty());
    for (n, asked) in named.enumerate() {
        let entry = asked.starts_with("p:") || asked.starts_with("g:");
        let without = |why: &str| Ref { asked: asked.to_string(), text: None, why: why.to_string() };
        if asked.get(..6).is_some_and(|start| kotlin::equals_ignore_case(start, "replay")) {
            read.push(without(
                "a replay is not given to an advisor; replay_library reads it, and keeps held-out ones back",
            ));
            continue;
        }
        let one = Element::Array(vec![Element::string(asked)]);
        let mut input = Object::default();
        let tool = if entry {
            let Some(deck) = deck else {
                read.push(without("no deck is open"));
                continue;
            };
            input.put("deck_id", Element::string(deck));
            input.put("ids", one);
            "brain_read"
        } else {
            input.put("cards", one);
            "card_info"
        };
        let (extra, extra_from) = (None, String::new());
        let call = ToolUse { id: format!("ref-{n}"), name: tool.to_string(), input, extra, extra_from };
        let got = runner.run(&call).map_err(|why| why.message.unwrap_or(why.kind))?;
        read.push(if got.is_error || entry && got.content.contains("no such entry") {
            without(if entry { "no such entry in the open deck's brain" } else { "no card or entry by that name" })
        } else {
            Ref { asked: asked.to_string(), text: Some(got.content), why: String::new() }
        });
    }
    Ok(read)
}

/// `checkLastAnswer()`'s first half: which turn's answer is worth a check, if any. `asked`: at the table, whether it answers
/// the person's own words (F.2); a cue's answer is Ai's play.
#[must_use]
pub fn due(session: &AiSession, prefs: &AiPrefs, asked: bool) -> Option<usize> {
    let table = session.mode == chat::MODE_DUEL && asked;
    if !prefs.fact_check || session.mode != chat::MODE_CHAT && !table {
        return None;
    }
    let written = |t: &ChatTurn| t.role == Role::Assistant && !kotlin::is_blank(&t.text());
    let at = session.turns.iter().rposition(written)?;
    let known = session.checks.iter().any(|c| usize::try_from(c.turn).is_ok_and(|turn| turn == at));
    let reply = session.turns[at].text();
    let worth = if table { fact_check::worth_checking_coach(&reply) } else { fact_check::worth_checking(&reply) };
    (!known && worth).then_some(at)
}

/// Its second half: the conversation with the check of its turn `at` kept, and, when a claim was wrong, the turn that asks for
/// a correction, for a run of [`crate::talk::Work::Correction`]. The answer itself is never written again.
#[must_use]
pub fn kept(
    session: &AiSession,
    at: usize,
    checked: &Checked,
    correct: bool,
    now: i64,
) -> (AiSession, Option<AiSession>) {
    let mut next = session.clone();
    // Paid for, whatever it found.
    next.usage = next.usage.plus(&checked.spent);
    if checked.claims.is_empty() {
        return (next, None);
    }
    let turn = i32::try_from(at).unwrap_or(i32::MAX);
    let check = Check { turn, claims: checked.claims.clone(), complete: checked.complete };
    let wrong = check.wrong().next().is_some();
    let ask = fact_check::correction(&check, session.mode == chat::MODE_DUEL);
    next.checks.push(check);
    let corrected = (wrong && correct).then(|| {
        let mut corrected = next.clone();
        corrected.turns.push(ChatTurn::new(Role::User, vec![Part::Context(Context { text: ask })], now));
        corrected.updated_at = now;
        corrected
    });
    (next, corrected)
}
