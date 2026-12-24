//! Ai's answers on the desk: the panel's run ([`neue_pages::ai::run::Run`]) made of a conversation that runs
//! ([`neue_ai::talk`]). The panel knows no provider and the conversation no page, so what turns one into the other is here.
//!
//! What is not here yet is said, and nothing stands in for it:
//! - **The app's tools** are R6.7c's: none is offered, and each message says so, so that Ai promises nothing it cannot do.
//! - **The command-line apps** reach the app through its tools' server, and wait for it with them.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_ai::anthropic::AnthropicBackend;
use neue_ai::critic::Critic;
use neue_ai::offers;
use neue_ai::open_ai::OpenAiBackend;
use neue_ai::talk::{self, Desk, Talk, Talker, Work};
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{ModelBackend, Thrown, ToolRunner};
use neue_core::ai::chat::{AiSession, Part, Role, ToolResult, ToolUse};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::persona;
use neue_core::ai::prompt::prompt_builder::{self, Setup};
use neue_core::ai::providers::providers::{self, Provider, Wire};
use neue_core::ai::queued::Queued;
use neue_core::ai::wire::unreachable;
use neue_core::ai::withheld::WithheldBackend;
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_pages::ai::AiState;
use neue_pages::ai::run::{Answer, Begin, Inbox, Problem, Run, Told};
use neue_pages::ai::setup::secret_name;
use neue_pages::shell::App;
use neue_pages::tools::code::{self, Stopped, judged_by};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::machine;

/// What this version cannot do yet, said in front of each message and never in the instructions: those are written once and
/// kept, and would go on saying it after it had stopped being true. One begun in the Kotlin app names tools that are not here.
const MISSING: &str = "In this version of the app you have no tools, whatever your instructions or earlier messages say: you cannot \
                       see or change the person's decks, cards, webs or settings, search, look anything up, or keep anything in \
                       your memory. Answer from what is said here, and say so when something would need a tool.";

/// Ai answers in `app`'s panel from now on, its conversations kept in `root` and its keys with the app's others.
pub fn answers(app: &mut App, root: DataRoot, secrets: Secrets) {
    let clock = Arc::new(Here { ahead: app.zone });
    let (talker, traces) = {
        let traces = Traces::new(root.clone(), clock);
        (Talker::new(Talks::new(root.clone()), traces.clone()), traces)
    };
    app.with(|ai: &mut AiState, _| {
        ai.reaches(Arc::new(machine::Here), Some(secrets.clone()));
        ai.runs_on(Box::new(Desktop { root, talker, secrets: secrets.clone(), talk: None }));
    });
    let version = app.version.clone();
    // A command-line app's own tools are not served here yet, so its model is refused in `model`'s words, and the package with it.
    let models =
        Box::new(move |connection: &AiConnection, _: Option<&_>, stop: &Stop| model(connection, &secrets, stop));
    judged_by(app, Arc::new(Judge(Critic { models, traces, version })));
}

/// How often a package's critic looks at whether the call was let go of.
const LOOK: Duration = Duration::from_millis(100);

/// The critic of Ai's code, asked through the person's own connections.
struct Judge(Critic);

impl code::Critic for Judge {
    fn judge(&self, p: &CodePackage, a: &Admission, connection: &AiConnection, stopped: &Stopped) -> Verdict {
        let stop = Stop::new();
        thread::scope(|scope| {
            // Its end is heard as this is let go of, however it ends.
            let (over, ends) = channel::<()>();
            let ask = stop.clone();
            scope.spawn(move || {
                while ends.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
                    if stopped() {
                        return ask.stop();
                    }
                }
            });
            let verdict = self.0.judge(p, a, connection, &stop);
            drop(over);
            verdict
        })
    }
}

/// The desk's clock, and how far its day is ahead of UTC.
struct Here {
    ahead: fn(i64) -> i64,
}

impl Clock for Here {
    fn now(&self) -> i64 {
        now()
    }

    fn today(&self) -> String {
        let at = now();
        prep_plan::iso_of((at + (self.ahead)(at)).div_euclid(86_400_000))
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The panel's run.
struct Desktop {
    root: DataRoot,
    talker: Talker,
    /// The person's keys.
    secrets: Secrets,
    /// The conversation under way.
    talk: Option<Talk>,
}

impl Run for Desktop {
    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        let Begin { mut session, connection, prefs, inbox, waker } = begin;
        let stop = Stop::new();
        let model = model(&connection, &self.secrets, &stop)?;
        if session.system.is_empty() {
            // Written once, and never again for this conversation.
            session.system = self.instructions(&prefs.name);
        }
        if let Some(message) = session.turns.last_mut().filter(|turn| turn.role == Role::User) {
            message.parts.insert(0, Part::of_context(MISSING));
        }
        let talk = self.talker.begin(talk::Begin {
            session,
            connection,
            prefs,
            model,
            stop,
            tools: Vec::new(),
            runner: Box::new(NoTools),
            desk: Box::new(NoTools),
            inbox: Arc::new(Queue(inbox)),
            wake: Arc::new(move || waker.wake()),
            strength: String::new(),
            rounds: None,
            work: Work::Answer,
        })?;
        self.talk = Some(talk);
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        Some(match self.talk.as_ref()?.next()? {
            talk::Told::Event(event) => Told::Event(event),
            talk::Told::Session(session) => Told::Session(session),
            // Told of a conversation begun afresh alone, and an answer is all that is asked for here.
            talk::Told::Summed(_) => return self.next(),
            talk::Told::Over { problem, out_of_steps } => {
                self.talk = None;
                let problem = problem.map(|why| Problem { message: why.message, auth: why.auth });
                Told::Over { problem, out_of_steps }
            }
        })
    }

    /// Only a tool asks, and there is none.
    fn answer(&mut self, _: u64, _: Answer) {}

    fn stop(&mut self) -> Option<AiSession> {
        let talk = self.talk.take()?;
        // One that ended before it was stopped may have told of its end already: what it left is the last it told.
        talk.stop().or_else(|| {
            let told = std::iter::from_fn(|| talk.next());
            told.filter_map(|told| if let talk::Told::Session(left) = told { Some(*left) } else { None }).last()
        })
    }

    /// What waits is let go, and what is being written now is waited for: its file is there to be deleted then.
    fn forget(&mut self) {
        let talks = self.talker.talks();
        talks.forget_saves();
        talks.settle();
    }

    fn clear_results(&mut self, turn: i32) -> bool {
        self.talk.as_ref().is_some_and(|talk| {
            talk.change(|session| {
                session.cleared_before = turn;
                session.context = 0;
            })
        })
    }

    fn reads_queue(&self) -> bool {
        self.talk.as_ref().is_some_and(Talk::reads_queue)
    }
}

impl Desktop {
    /// `systemPrompt`: what a conversation begins with, from who Ai is and what it knows of the person.
    fn instructions(&self, name: &str) -> String {
        let read = |path: &str| String::from_utf8(self.root.read(&format!("ai/{path}")).ok()?).ok();
        let known = |kind: MemoryKind| {
            let doc = read(&ai_memory::path(kind, None)).map(|text| ai_memory::parse(&text));
            let lines = doc.into_iter().flat_map(|doc| doc.entries).map(|entry| format!("- {entry}"));
            lines.collect::<Vec<_>>().join("\n")
        };
        let soul = read(persona::FILE).unwrap_or_else(|| persona::default(name));
        // Its own notes may be of any length, and are read through tools past what fits: they wait for them.
        prompt_builder::system(&Setup::new(name, &soul, &known(MemoryKind::User), "", "", "desktop"))
    }
}

/// `newBackend(connection)`: the model a connection reaches, or why it cannot be yet. No key of the person's is ever in what it
/// says back.
fn model(connection: &AiConnection, secrets: &Secrets, stop: &Stop) -> Result<Box<dyn ModelBackend + Send>, String> {
    let provider = providers::by_id(Some(&connection.provider))
        .ok_or_else(|| format!("Unknown provider {}", connection.provider))?;
    let key = secrets.look(&secret_name(&connection.id))?.filter(|key| !kotlin::is_blank(key));
    let missing = || format!("No key saved for {}.", provider.label);
    let own = connection.base_url.as_deref();
    let kept = secrets.clone();
    let held: Box<dyn Fn() -> Vec<String> + Send> = Box::new(move || kept.values());
    match provider.wire {
        Wire::Anthropic => {
            let key = key.ok_or_else(missing)?;
            let backend = AnthropicBackend::new(&key, own, stop.clone(), Box::new(now));
            Ok(Box::new(WithheldBackend::new(backend, held)))
        }
        Wire::OpenaiCompat => {
            if key.is_none() && provider.needs_key {
                return Err(missing());
            }
            let base = address(own, provider)?;
            let endpoint = offers::endpoint(provider, key.as_deref().unwrap_or_default(), base);
            let backend = OpenAiBackend::new(endpoint, stop.clone(), Box::new(now));
            Ok(Box::new(WithheldBackend::new(backend, held)))
        }
        Wire::ClaudeCli | Wire::CodexCli => Err(later(&format!("Answering through {}", provider.label))),
    }
}

/// Where `provider` is asked, and so where the key goes: `own`, the connection's address, or the provider's where that is blank.
/// One not encrypted is refused, but on this machine or its network.
fn address<'a>(own: Option<&'a str>, provider: &'a Provider) -> Result<&'a str, String> {
    let base = own.filter(|base| !kotlin::is_blank(base)).or(provider.base_url).ok_or("No server address.")?;
    if !providers::plain_http_allowed(base) {
        let host = unreachable::host(base);
        return Err(format!("{host} is not encrypted; use https, or a server on this machine or network."));
    }
    Ok(base)
}

fn later(what: &str) -> String {
    format!("{what} is not in this version yet. The app you have now has it.")
}

/// The panel's queue as the conversation reads it.
struct Queue(Arc<dyn Inbox>);

impl talk::Inbox for Queue {
    fn take(&self) -> Vec<Queued> {
        self.0.take()
    }
}

/// No tool is offered, so none is run, and nothing stands beside a summary.
struct NoTools;

impl ToolRunner for NoTools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut refused = ToolResult::new(&call.id, &call.name, "There are no tools in this version.");
        refused.is_error = true;
        Ok(refused)
    }
}

impl Desk for NoTools {
    fn standing(&self, _: &AiSession) -> String {
        String::new()
    }
}

#[cfg(test)]
#[path = "talk_tests.rs"]
mod tests;
