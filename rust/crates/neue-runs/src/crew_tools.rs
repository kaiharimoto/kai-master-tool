//! What the tools ask of the crews: the policy's questions ([`Policy`]) and the tools that are the crews' own ([`Tools`]):
//! starting agents and hearing them, proposing a swarm or a schedule, a helper and an advisor. What takes an agent's time or
//! the person's is waited for on a thread of its own, and ends with the call.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::task::Poll;

use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::reviews;
use neue_ai::crews::tools::{Answer as Told, Asks, Call, Proposal};
use neue_ai::helper;
use neue_core::ai::code::agent_recipe;
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::consult_brief;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::{crew_tools, schedule_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_net::live::Stop;
use neue_pages::ai::crew::start;
use neue_pages::ai::crews::Wish;
use neue_pages::shell::{App, Waker};
use neue_pages::sync;
use neue_pages::tools::crews::{Agent, Before, BookWrite, Crews, Read, Waits, Wrote};
use neue_pages::tools::helpers::Helpers;
use neue_pages::tools::{Answer, Caller, Calls, Desk, Ends, Group, Reply, Runner};

use super::crews::{Runs, away};
use super::talk::now;

/// A stop that stops when it is let go of: the wait it ends is nobody's any more.
struct LetGo(Stop);

impl Drop for LetGo {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// `does` on a thread of its own, and what it comes to once it has; `lost` where it ended without a word. Let go of, it is
/// stopped.
fn waits<T: Send + 'static>(
    (name, waker): (&str, Waker),
    lost: T,
    does: impl FnOnce(&Stop) -> T + Send + 'static,
) -> Waits<T> {
    let stop = LetGo(Stop::new());
    let (to, from): (_, Receiver<T>) = channel();
    let own = stop.0.clone();
    away(name, move || {
        // Told by its end too: a wait whose thread died is over.
        let told = Wakes(waker);
        let _ = to.send(does(&own));
        drop(to);
        drop(told);
    });
    let mut lost = Some(lost);
    Box::new(move |_| {
        let _held = &stop;
        match from.try_recv() {
            Ok(said) => Poll::Ready(said),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => lost.take().map_or(Poll::Pending, Poll::Ready),
        }
    })
}

/// What `then` begins once `first` came, waited for in its turn.
fn after<A: 'static, B: 'static>(mut first: Waits<A>, then: impl FnOnce(Option<A>) -> Waits<B> + 'static) -> Waits<B> {
    let (mut then, mut next) = (Some(then), None);
    Box::new(move |app| {
        if next.is_none() {
            let Poll::Ready(came) = first(app) else { return Poll::Pending };
            next = then.take().map(|then| then(Some(came)));
        }
        next.as_mut().map_or(Poll::Pending, |next| next(app))
    })
}

/// The window woken as it is let go of.
struct Wakes(Waker);

impl Drop for Wakes {
    fn drop(&mut self) {
        self.0.wake();
    }
}

fn run_of(agent: &Agent, stop: &Stop) -> CrewRun {
    let on = agent.connection.clone();
    CrewRun::new((&agent.crew, &agent.task), &agent.role, &agent.mode, on, stop.clone())
}

/// The crews as the policy reads and writes them.
pub struct Policy(Arc<Runs>);

impl Policy {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self(runs)
    }

    fn waker(&self) -> Waker {
        self.0.window().wishes.waker()
    }

    /// What a write that got no answer of its own came to, once it was looked for.
    fn unanswered(&self, put: Result<(), String>) {
        if let Err(why) = put {
            crate::event(&format!("crews: a write that was not told of could not be put in its review: {why}"));
        }
        self.0.window().shows();
    }
}

impl Crews for Policy {
    fn profile_of(&self, conversation: &str) -> Option<RunProfile> {
        self.0.crews().profile_of(conversation)
    }

    fn deck_of(&self, conversation: &str) -> Option<(String, bool)> {
        self.0.crews().deck_of(conversation)
    }

    fn before_root_tool(&mut self, conversation: &str) -> Waits<Option<String>> {
        let crews = self.0.crews().clone();
        if crews.budgeted(conversation).is_none() {
            return Box::new(|_| Poll::Ready(None));
        }
        let conversation = conversation.to_string();
        // It waits only while the person is asked whether to go past four fifths of the budget.
        let lost = Some("The budget could not be read.".to_string());
        let (root, own) = (conversation.clone(), crews.clone());
        let mut asks = waits(("ai-crew-budget", self.waker()), lost, move |stop| {
            crews.before_root_tool(&conversation, stop).unwrap_or_else(|_| Some("The swarm was stopped.".to_string()))
        });
        // Counted here, where the refusal is what the root is told: one that could not be read too.
        Box::new(move |app| {
            let said = asks(app);
            if matches!(said, Poll::Ready(Some(_))) {
                own.root_refused(&root);
            }
            said
        })
    }

    fn stands(&mut self, conversation: &str) -> Option<Waits<()>> {
        let time = self.0.crews().stands(conversation)?;
        Some(waits(("ai-crew-stands", self.waker()), (), move |stop| {
            let _ = stop.wait(time);
        }))
    }

    fn claudes_note(&self, conversation: &str) -> String {
        self.0.crews().claudes_note(conversation)
    }

    fn claims_of(&self, agent: &Agent) -> Vec<Claim> {
        self.0.crews().claims_of(&run_of(agent, &Stop::new()))
    }

    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, (detail, whole): (&str, &str)) -> Waits<Option<String>> {
        let (crews, agent) = (self.0.crews().clone(), agent.clone());
        let (tool, title) = (tool.to_string(), title.to_string());
        let (detail, whole) = (detail.to_string(), whole.to_string());
        let lost = Some(neue_core::ai::tool_tiers::DENIED.to_string());
        waits(("ai-crew-asks", self.waker()), lost, move |stop| {
            crews.ask(&run_of(&agent, stop), &tool, &title, (&detail, &whole))
        })
    }

    fn snapshot(&self, _: &App, tool: &str, needs: &[String]) -> Result<Before, String> {
        self.0.crews().reviews().snapshot(tool, needs)
    }

    fn begins_write(&mut self, by: Wrote<'_>, tool: &str, before: &Before) -> Result<(), String> {
        self.0.crews().reviews().begins(writer(by), tool, before, now())
    }

    fn writes_now(&mut self, by: Wrote<'_>, tool: &str, before: &Before) -> Result<(), String> {
        self.0.crews().reviews().stands_now(writer(by), tool, before, now())
    }

    fn cut_off(&mut self, by: Wrote<'_>) {
        self.unanswered(self.0.crews().reviews().cut_off(writer(by)));
    }

    fn failed(&mut self, by: Wrote<'_>) {
        self.unanswered(self.0.crews().reviews().failed(writer(by)));
    }

    fn outside_of(&self, _: &App, crew: &str, task: &str) -> Vec<String> {
        self.0.crews().reviews().outside().of(crew, task)
    }

    fn held_to_keep(&self, _: &App, conversation: &str) -> bool {
        self.0.crews().held_to_keep(conversation)
    }

    fn records(&self, conversation: &str) -> bool {
        self.0.crews().reviews().outside().unknown_of(conversation).is_empty()
    }

    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<String, String> {
        let crews = self.0.crews();
        let reviews = crews.reviews();
        match read {
            Read::Outside(source) => reviews.outside().taint(crew, task, std::slice::from_ref(source))?,
            Read::Reports => {
                let crew_now = crews.of(crew).snapshot();
                let started: Vec<String> = crew_now.children(task).map(|t| t.id.clone()).collect();
                reviews.outside().inherit(crew, task, &started)?;
            }
            Read::Knowledge(reach) => return reviews.launder(crew, task, reach),
        }
        Ok(String::new())
    }

    fn goes_on(&mut self, conversation: &str) -> Result<(), String> {
        self.0.crews().gone_on_in(conversation)
    }

    fn wrote(
        &mut self,
        _: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        let book = whole(book);
        self.0.crews().reviews().wrote(writer(by), (tool, summary), before, book.as_ref(), now())?;
        self.0.window().shows();
        Ok(())
    }

    fn wrote_unsure(
        &mut self,
        _: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        let book = whole(book);
        self.0.crews().reviews().wrote_unsure(writer(by), (tool, summary), before, book.as_ref(), now())?;
        self.0.window().shows();
        Ok(())
    }
}

fn writer(by: Wrote<'_>) -> reviews::Writer<'_> {
    match by {
        Wrote::Agent(agent) => reviews::Writer { crew: &agent.crew, task: &agent.task, role: &agent.role.name },
        Wrote::Root(crew) => reviews::Writer { crew, task: ROOT, role: ROOT },
    }
}

fn whole(book: Option<&BookWrite>) -> Option<reviews::BookWrite> {
    book.map(|b| reviews::BookWrite { before: b.before.clone(), after: b.after.clone() })
}

/// The tools that are the crews' own.
pub struct Tools {
    runs: Arc<Runs>,
    /// Who judges and runs an agent of Ai's own code.
    helpers: Helpers,
}

impl Tools {
    pub fn new(runs: Arc<Runs>, helpers: Helpers) -> Self {
        Self { runs, helpers }
    }

    /// The role "agent:<name>" is, as [`Asked::recipe`] gives it: worked out before the call is made, for a package is judged
    /// and run on the window's word. `Err` where it is refused at once.
    fn recipe(&self, desk: &mut Desk<'_>, asked: &str) -> Result<Waits<Recipe>, String> {
        let library = desk.app.builder.deck_id.clone();
        let library = library.ok_or("An agent of Ai's code belongs to a saved deck: open it in the builder.")?;
        let not = |why: String| format!("Not started: {why}");
        let mut role = self.helpers.agent_role(desk, &library, asked).map_err(not)?;
        Ok(Box::new(move |app| role(app).map(|role| role.map_err(not))))
    }
}

/// An agent of Ai's code, or why it is not started.
type Recipe = Result<AgentRole, String>;

/// What the crew's tools ask of the app, as it stood when they were called.
struct Asked {
    runs: Arc<Runs>,
    deck: Option<String>,
    web: Option<String>,
    device: String,
    recipe: Option<Recipe>,
}

impl Asks for Asked {
    fn recipe(&self, _: &str) -> Recipe {
        self.recipe.clone().unwrap_or_else(|| Err("Not started: its recipe was not read.".to_string()))
    }

    fn deck(&self) -> (Option<String>, Option<String>) {
        (self.deck.clone(), self.web.clone())
    }

    fn device(&self) -> String {
        self.device.clone()
    }

    fn propose(&self, of: Proposal) {
        let Proposal { brief, preset, minutes, dollars } = of;
        self.runs.window().wishes.make(Wish::Propose(start::Proposal { brief, preset, minutes, dollars }));
    }
}

fn said(of: Told) -> Answer {
    Answer { is_error: of.is_error, ..Answer::ok(of.content, of.summary) }
}

/// The first sixty letters of what was asked.
fn short(words: &str) -> String {
    let units: Vec<u16> = words.encode_utf16().collect();
    let cut = String::from_utf16_lossy(&units[..units.len().min(60)]);
    if units.len() > 60 { format!("{cut}\u{2026}") } else { cut }
}

impl Group for Tools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, input: &Object) -> Option<Reply> {
        let own = |names: &[String]| names.iter().any(|own| own == name);
        let crew = own(&crew_tools::names());
        if !(crew || own(&schedule_tools::names()) || matches!(name, "delegate" | "consult")) {
            return None;
        }
        let seen = self.runs.window().wishes.seen();
        let me = desk.caller.agent.clone().filter(|_| desk.caller.study.is_none());
        let conversation = desk.talk.session.as_ref().map(|s| s.id.clone());
        let asked = Asked {
            runs: self.runs.clone(),
            deck: seen.deck.map(|(id, _)| id),
            web: seen.web,
            device: sync::device_name(desk.app),
            recipe: None,
        };
        let (crews, name, input) = (self.runs.crews().clone(), name.to_string(), input.clone());
        let (waker, caller) = (desk.app.waker.clone(), desk.caller.clone());
        let lost =
            Told { content: "It ended without a word.".into(), summary: "It ended early".into(), is_error: true };
        let mut asks: Waits<Told> = match name.as_str() {
            "delegate" | "consult" => {
                let of =
                    Helped { crews, calls: self.runs.window().calls(), me, conversation, deck: asked.deck.clone() };
                let named: Arc<dyn Fn() -> Caller + Send + Sync> = {
                    // An agent's own look is made in its name; the panel's in the panel's.
                    let agent = caller.agent.clone();
                    Arc::new(move || Caller { agent: agent.clone(), ..Caller::default() })
                };
                waits(("ai-crew-helper", waker), lost, move |stop| of.answer(&name, &input, &named, stop))
            }
            _ => {
                let role = kotlin::trim(tool_spec::string(&input, "role").unwrap_or_default());
                let recipe =
                    (name == "agent_spawn" && role.starts_with(agent_recipe::PREFIX)).then(|| self.recipe(desk, role));
                let recipe = match recipe.transpose() {
                    Ok(recipe) => recipe,
                    Err(why) => return Some(Answer::fail(why).into()),
                };
                let does = move |stop: &Stop, asked: &Asked| {
                    let run = me.as_ref().map(|agent| run_of(agent, stop));
                    let me = run.as_ref();
                    let call = Call { me, conversation: conversation.as_deref(), stop };
                    crews
                        .tool(call, asked, &name, &input)
                        .or_else(|| crews.schedule_tool(me, asked, &name, &input, stop))
                };
                let begins = move |recipe| {
                    let asked = Asked { recipe, ..asked };
                    waits(("ai-crew-tool", waker), lost.clone(), move |stop| does(stop, &asked).unwrap_or(lost))
                };
                match recipe {
                    None => begins(None),
                    Some(recipe) => after(recipe, begins),
                }
            }
        };
        Some(Reply::Waits(Box::new(move |app| asks(app).map(|told| Reply::Done(said(told))))))
    }
}

/// `delegate` and `consult`: one agent of the conversation's crew, waited for.
struct Helped {
    crews: neue_ai::crews::running::Crews,
    calls: Calls,
    me: Option<Agent>,
    conversation: Option<String>,
    deck: Option<String>,
}

impl Helped {
    fn answer(&self, name: &str, i: &Object, caller: &Arc<dyn Fn() -> Caller + Send + Sync>, stop: &Stop) -> Told {
        let (done, asks) = if name == "delegate" {
            let task = tool_spec::string(i, "task").unwrap_or_default();
            let steps = tool_spec::int(i, "steps").unwrap_or(12).clamp(2, 30);
            let on = self.conversation.as_deref().unwrap_or("delegate");
            let done = self.crews.delegate(on, task, steps, stop);
            (done, format!("A helper read it through: {}", short(task)))
        } else {
            let question = tool_spec::string(i, "question").unwrap_or_default();
            (self.consult(question, i, caller, stop), format!("Asked an advisor: {}", short(question)))
        };
        match done {
            Some(Ok(report)) => Told { content: report, summary: asks, is_error: false },
            Some(Err(why)) => Told { content: why.clone(), summary: why, is_error: true },
            None => Told { content: "It was stopped.".into(), summary: "It was stopped".into(), is_error: true },
        }
    }

    /// `consult(question, refs)`: what is named read whole first, in the name of whoever asks, and never the conversation.
    fn consult(
        &self,
        question: &str,
        i: &Object,
        caller: &Arc<dyn Fn() -> Caller + Send + Sync>,
        stop: &Stop,
    ) -> Option<Result<String, String>> {
        if kotlin::is_blank(question) {
            return Some(Err("Say the question in full.".to_string()));
        }
        let ends = stop.clone();
        let until = move |end: Ends| Box::new(ends.also(end)) as Box<dyn std::any::Any>;
        let mut runner = Runner { calls: self.calls.clone(), caller: caller.clone(), until: Box::new(until) };
        let mut refs = tool_spec::strings(i, "refs");
        refs.truncate(usize::try_from(consult_brief::MOST_REFS).unwrap_or(0));
        let refs = match helper::read_refs(&mut runner, &refs, self.deck.as_deref()) {
            Ok(refs) => refs,
            Err(why) => return Some(Err(why)),
        };
        if stop.stopped() {
            return None;
        }
        let run = self.me.as_ref().map(|agent| run_of(agent, stop));
        let asker = self.me.as_ref().map(|a| format!("a {} of the person's crew", a.role.name)).unwrap_or_default();
        let brief = consult_brief::build(question, &refs, &asker);
        let on = self.me.as_ref().map(|a| a.crew.as_str()).or(self.conversation.as_deref()).unwrap_or("consult");
        let told = self.crews.consult(on, run.as_ref(), &brief, stop)?;
        Some(told.map(|told| consult_brief::answer(&told)))
    }
}
