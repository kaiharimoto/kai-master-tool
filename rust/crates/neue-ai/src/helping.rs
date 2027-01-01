//! What Ai's tools ask of a model ([`Models`]), answered where no crew runs: a helper and an advisor ([`crate::helper`]), and a
//! video watched by Gemini (`AiVideo.kt`).

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::helping::{Asker, Ending, Models, Plain, Question, Takes, Watched};
use neue_core::ai::providers::prices;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::trace::run_trace;
use neue_core::ai::video::{gemini_video, you_tube};
use neue_core::ai::wire::unreachable;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, TierCeiling};
use neue_net::live::{self, Ask, Got, Place, Stop};

use crate::asking::answer;
use crate::crews::running::{Crews, runs_as_cli};
use crate::helper::{Helper, bare};
use crate::mcp_desk::{self, McpHandle};
use crate::secrets;
use crate::traces::Traces;

/// `AiVideo.KEY`: where the person's own key for videos is kept, never in the settings.
pub const VIDEO_KEY: &str = "video:gemini";
/// `WATCH_MS`: a long video takes a while to watch.
const WATCH: Duration = Duration::from_mins(10);
/// How long a page that only says something may take.
const LOOK: Duration = Duration::from_secs(30);
/// The most of an answer that is read.
const MOST: usize = 4 * 1024 * 1024;

/// `newBackend(connection, served)`: a model of its own, its requests ended by the stop it is made with. `served`: the tools a
/// command-line app reaches.
pub type Backend =
    Box<dyn Fn(&AiConnection, Option<&McpHandle>, &Stop) -> Result<Box<dyn ModelBackend + Send>, String> + Send + Sync>;
/// `SecretStore.get(name)`.
pub type Key = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// `SecretStore.values()`: every secret the app holds.
pub type Secrets = Box<dyn Fn() -> Vec<String> + Send + Sync>;

/// The address of a video's own words, by its id.
pub type About = Box<dyn Fn(&str) -> String + Send + Sync>;

/// Where a video is watched: Google's own places, or a test's.
pub struct Places {
    /// `GeminiVideo.BASE`.
    pub gemini: String,
    /// The page that says a video's title, by its id: what may be asked for, and where.
    pub about: (Place, About),
}

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Places").field("gemini", &self.gemini).finish_non_exhaustive()
    }
}

impl Default for Places {
    fn default() -> Self {
        Places { gemini: gemini_video::BASE.to_string(), about: (Place::Page, Box::new(you_tube::oembed)) }
    }
}

/// Whoever reaches a model for the tools, in this app.
pub struct Reaching {
    /// Makes one.
    pub backend: Backend,
    /// Reads a key by its name.
    pub key: Key,
    /// All of them, to be held back from what is said.
    pub secrets: Secrets,
    /// The app's own version, which a tool server says.
    pub version: String,
    /// Where each run is traced.
    pub traces: Arc<Traces>,
    /// Where a video is watched.
    pub places: Places,
    /// `model`: the one videos are watched with, picked from the list once.
    pub picked: Mutex<Option<String>>,
    /// The crews, where any run: what one of theirs asks of a model here is theirs to pay for.
    pub crews: OnceLock<Crews>,
}

impl std::fmt::Debug for Reaching {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reaching").finish_non_exhaustive()
    }
}

/// A stop of its own, ended with `ending`.
fn stopping(ending: &Ending) -> Stop {
    let stop = Stop::new();
    let ends = stop.clone();
    ending.also(Box::new(move || ends.stop()));
    stop
}

impl Reaching {
    /// A model of `connection`'s as `by` asks it: counted for the crew that asks, where one does (B1632).
    fn model(
        &self,
        by: &Asker,
        connection: &AiConnection,
        served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend>, String> {
        let model = (self.backend)(connection, served, stop)?;
        Ok(match (self.crews.get(), &by.crew) {
            (Some(crews), Some((of, task))) => crews.beside((of, task), connection, model, self.traces.clock()),
            _ => model,
        })
    }

    /// `with` a helper of its own on the conversation's connection.
    fn helped<T>(
        &self,
        by: &Asker,
        runner: &mut dyn ToolRunner,
        ending: &Ending,
        with: impl FnOnce(&mut Helper<'_>) -> Option<Result<T, String>>,
    ) -> Option<Result<T, String>> {
        let Some(connection) = &by.connection else { return Some(Err("No connection is set up.".to_string())) };
        let stop = stopping(ending);
        let mut model = match self.model(by, connection, None, &stop) {
            Ok(model) => model,
            Err(why) => return Some(Err(why)),
        };
        with(&mut Helper {
            session: &by.session,
            connection,
            prefs: &by.prefs,
            model: &mut *model,
            tools: &by.tools,
            runner,
            traces: &self.traces,
            stop: &stop,
        })
    }

    /// One request, whole: its status and what it said. None once it was stopped.
    fn asked(ask: Ask, stop: &Stop) -> Option<Result<(u16, String), String>> {
        let url = ask.url.clone();
        let mut live = live::ask(ask, stop);
        let failed = |why: &unreachable::Fault| unreachable::of(&url, why);
        let status = match live.got() {
            Got::Head(head) => head.status,
            Got::Failed(why) => return Some(Err(failed(&why))),
            _ => return None,
        };
        match live.rest(MOST) {
            Ok(said) => Some(Ok((status, said))),
            Err(Got::Failed(why)) => Some(Err(failed(&why))),
            Err(_) => None,
        }
    }

    /// `key()`: the person's own for videos, else a Gemini connection's.
    fn video_key(&self, by: &Asker) -> Option<String> {
        let held = |name: &str| (self.key)(name).filter(|key| !kotlin::is_blank(key));
        let mut connections = by.prefs.connections.iter().filter(|c| c.provider == "gemini");
        held(VIDEO_KEY).or_else(|| connections.find_map(|c| held(&format!("connection:{}", c.id))))
    }

    /// The model a video is watched with: picked from what the key opens, once.
    fn watcher(&self, key: &str, stop: &Stop) -> Option<String> {
        if let Some(had) = self.picked.lock().unwrap_or_else(PoisonError::into_inner).clone() {
            return Some(had);
        }
        let mut ask = Ask::new(Place::Model, &format!("{}/models?pageSize=200", self.places.gemini));
        ask.headers.push(("x-goog-api-key".to_string(), key.to_string()));
        ask.whole = LOOK;
        let model = match Self::asked(ask, stop)? {
            Ok((200..=299, said)) => gemini_video::pick(&said),
            _ => gemini_video::FALLBACK_MODEL.to_string(),
        };
        *self.picked.lock().unwrap_or_else(PoisonError::into_inner) = Some(model.clone());
        Some(model)
    }
}

/// The first answer given through the one tool there is, read as it comes; another tool's call, and one after it, refused.
#[derive(Clone)]
struct Alone {
    tool: String,
    refusal: String,
    said: &'static str,
    model: String,
    held: Arc<Mutex<(bool, Takes)>>,
}

impl Alone {
    fn held(&self) -> MutexGuard<'_, (bool, Takes)> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answered(&self) -> bool {
        self.held().0
    }
}

impl ToolRunner for Alone {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut held = self.held();
        if bare(&call.name) != self.tool || held.0 {
            return Ok(answer(call, &self.refusal, true));
        }
        Ok(match (held.1)(&call.input, &self.model) {
            Ok(()) => {
                held.0 = true;
                answer(call, self.said, false)
            }
            Err(why) => answer(call, &why, true),
        })
    }
}

/// What came of a question: whether it was answered, and how it failed.
struct Put {
    answered: bool,
    failed: Option<String>,
}

/// How a question is put.
struct How<'a> {
    traced: (&'a str, &'a str),
    steps: usize,
    effort: &'a str,
    refusal: String,
    said: &'static str,
    /// What is said when a command-line app's tool server could not be opened.
    unserved: &'static str,
    /// Whether it is over as soon as it is answered.
    ends: bool,
}

impl Reaching {
    /// `system` and `words` put to `connection`, answered through `tool` alone: nothing else is offered or run. None once ended.
    fn put(
        &self,
        (by, connection): (&Asker, &AiConnection),
        (system, words, tool): (&str, &str, &ToolSpec),
        takes: Takes,
        how: How<'_>,
        ending: &Ending,
    ) -> Option<Put> {
        let failed = |why: String| Some(Put { answered: false, failed: Some(why) });
        let stop = stopping(ending);
        let mut alone = Alone {
            tool: tool.name.clone(),
            refusal: how.refusal,
            said: how.said,
            model: connection.model.clone(),
            held: Arc::new(Mutex::new((false, takes))),
        };
        // A command-line app reaches the one tool through a server of the question's own, open for as long as it is asked.
        let served = if runs_as_cli(connection) {
            let own = alone.clone();
            let runners = Box::new(move || Box::new(own.clone()) as Box<dyn ToolRunner>);
            match mcp_desk::own(&self.version, vec![tool.clone()], runners) {
                Ok(served) => Some(served),
                Err(_) => return failed(how.unserved.to_string()),
            }
        } else {
            None
        };
        let mut backend = match self.model(by, connection, served.as_ref(), &stop) {
            Ok(backend) => backend,
            Err(why) => return failed(why),
        };
        let (refusal, seen) = (alone.refusal.clone(), alone.clone());
        let (mode, session) = how.traced;
        let asked = Helper {
            session,
            connection,
            prefs: &by.prefs,
            model: &mut *backend,
            tools: &[],
            runner: &mut alone,
            traces: &self.traces,
            stop: &stop,
        }
        .asks(
            (mode, how.steps, how.effort),
            (system, words),
            vec![tool.clone()],
            (&refusal, &|| how.ends && seen.answered()),
        )?;
        Some(Put { answered: seen.answered(), failed: asked.err() })
    }
}

const NO_SERVER: &str = "This connection needs the desktop app. Choose an available connection in Assistant.";

/// What a request with no tools answers one that is called all the same.
struct NoTools;

impl ToolRunner for NoTools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut refused = ToolResult::new(&call.id, &call.name, "No tools in a writing pass.");
        refused.is_error = true;
        Ok(refused)
    }
}

/// What a judged hand is asked with where the person chose nothing: low, where the provider has it.
fn effort(by: &Asker, connection: &AiConnection, light: bool) -> String {
    if !kotlin::is_blank(&by.prefs.effort) {
        return by.prefs.effort.clone();
    }
    let provider = providers::by_id(Some(&connection.provider));
    provider
        .map(|p| if light && p.efforts.contains(&"low") { "low" } else { p.default_effort })
        .unwrap_or_default()
        .to_string()
}

impl Models for Reaching {
    fn delegate(
        &self,
        by: &Asker,
        (task, steps): (&str, usize),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>> {
        self.helped(by, runner, ending, |helper| helper.delegate((&by.name, &by.soul), task, steps))
    }

    fn consult(
        &self,
        by: &Asker,
        (question, refs): (&str, &[String]),
        asked: &mut i32,
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>> {
        self.helped(by, runner, ending, |helper| {
            helper.consult((&by.name, &by.soul), question, refs, by.deck.as_deref(), asked)
        })
    }

    fn critic(&self, by: &Asker, (p, a): (&CodePackage, &Admission), ending: &Ending) -> Option<Verdict> {
        let closed = |why: &str, model: &str| Verdict { gate: code_critic::closed(why), model: model.to_string() };
        let Some(connection) = &by.connection else { return Some(closed("no connection is set up", "")) };
        if providers::by_id(Some(&connection.provider)).is_some_and(|p| p.wire == Wire::CodexCli) {
            return Some(closed("the critic never runs on Codex, which can run what it reads", ""));
        }
        if let Some(why) = code_critic::too_long(p) {
            return Some(closed(&why, ""));
        }
        let (role, model) = (agent_role::critic(), connection.model.as_str());
        let got: Arc<Mutex<Option<Object>>> = Arc::default();
        let keeps = Arc::clone(&got);
        let takes: Takes = Box::new(move |input, _| {
            *keeps.lock().unwrap_or_else(PoisonError::into_inner) = Some(input.clone());
            Ok(())
        });
        let how = How {
            traced: (&role.name, &format!("critic-{}@{}", p.name, p.version)),
            steps: usize::try_from(role.steps).unwrap_or(1),
            effort: &role.effort,
            refusal: format!("One verdict, with {} alone.", code_critic::TOOL),
            said: "Noted.",
            unserved: "the critic's tool could not be opened",
            ends: false,
        };
        let asks = (code_critic::SYSTEM, code_critic::brief(p, a), code_critic::spec());
        let put = self.put((by, connection), (asks.0, &asks.1, &asks.2), takes, how, ending)?;
        if let Some(why) = put.failed {
            return Some(closed(&why, model));
        }
        let got = got.lock().unwrap_or_else(PoisonError::into_inner);
        Some(Verdict { gate: code_critic::read(got.as_ref()), model: model.to_string() })
    }

    fn question(&self, by: &Asker, asks: &Question, takes: Takes, ending: &Ending) -> Option<Result<(), String>> {
        let Some(connection) = &by.connection else { return Some(Err("No connection.".to_string())) };
        let how = How {
            traced: asks.traced,
            steps: asks.steps,
            effort: &effort(by, connection, asks.light),
            refusal: format!("Only {} answers here.", asks.tool.name),
            said: "Kept.",
            unserved: "The app could not open the tools to the command-line app.",
            ends: true,
        };
        let put = self.put((by, connection), (&asks.system, &asks.words, &asks.tool), takes, how, ending)?;
        // An answer kept stands, whatever became of the model after it.
        Some(if put.answered { Ok(()) } else { Err(put.failed.unwrap_or_else(|| asks.silent.to_string())) })
    }

    fn reflect(
        &self,
        by: &Asker,
        asks: (&str, &str),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<(Usage, Result<(), String>)> {
        let mut spent = Usage::default();
        let came = self.helped(by, runner, ending, |helper| {
            let (used, came) = helper.reflect(asks)?;
            spent = used;
            Some(came)
        })?;
        Some((spent, came))
    }

    fn writes(&self, by: &Asker, asks: &Plain, ending: &Ending) -> Option<Result<String, String>> {
        let Some(connection) = &by.connection else { return Some(Err("No connection is set up.".to_string())) };
        let stop = stopping(ending);
        // A command-line app has tools of its own app's to look for: it is given a server with none, or is not asked.
        let served = if runs_as_cli(connection) {
            match mcp_desk::own(&self.version, Vec::new(), Box::new(|| Box::new(NoTools) as Box<dyn ToolRunner>)) {
                Ok(served) => Some(served),
                Err(_) => return Some(Err(NO_SERVER.to_string())),
            }
        } else {
            None
        };
        let mut model = match self.model(by, connection, served.as_ref(), &stop) {
            Ok(model) => model,
            Err(why) => return Some(Err(why)),
        };
        let mut request =
            TurnRequest::new(&asks.system, vec![ChatTurn::user(&asks.words, None, 0, Vec::new())], Vec::new());
        request.model.clone_from(&connection.model);
        (request.effort, request.max_turns) = ("low".to_string(), Some(1));
        let trace = self.traces.begin(asks.traced.0, asks.traced.1, connection);
        let mut came = Err("No draft was returned. Try again.".to_string());
        let end = trace.counted(&mut *model, connection).turn(&request, None, &mut |event| {
            trace.turn_event(&event);
            match event {
                BackendEvent::Failed { message, .. } => came = Err(message),
                BackendEvent::Finished { stop: StopReason::End, turn, text, .. } => {
                    let said = turn.map(|turn| turn.text()).filter(|said| !kotlin::is_blank(said)).unwrap_or(text);
                    if !kotlin::is_blank(&said) {
                        came = Ok(said);
                    }
                }
                BackendEvent::Finished { .. } => {
                    came = Err("The assistant did not finish the draft. Try again.".to_string());
                }
                _ => {}
            }
            if stop.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        let stopped = end.is_break() || stop.stopped();
        trace.end(stopped);
        (!stopped).then_some(came)
    }

    fn watch(&self, by: &Asker, id: &str, focus: Option<&str>, ending: &Ending) -> Option<Watched> {
        let Some(key) = self.video_key(by) else { return Some(Watched::NeedsKey) };
        let stop = stopping(ending);
        let mut ask = Ask::new(self.places.about.0, &(self.places.about.1)(id));
        ask.whole = LOOK;
        // A title that cannot be had is done without.
        let about = match Self::asked(ask, &stop)? {
            Ok((200..=299, said)) => you_tube::title_of(&said),
            _ => None,
        };
        let model = self.watcher(&key, &stop)?;
        let title = about.as_ref().map(|(title, _)| title.as_str());
        let mut ask = Ask::new(Place::Model, &format!("{}/models/{model}:generateContent", self.places.gemini));
        ask.headers.push(("x-goog-api-key".to_string(), key.clone()));
        ask.headers.push(("Content-Type".to_string(), "application/json".to_string()));
        ask.body = Some(gemini_video::request(&you_tube::watch(id), &gemini_video::brief(title, focus)));
        (ask.silence, ask.whole) = (WATCH, WATCH);
        // On the person's own key, whoever asked: a run of its own in the traces. What one that is stopped has cost nobody says, and how long
        // a video is is not known here.
        let on = AiConnection {
            id: String::new(),
            provider: "gemini".to_string(),
            label: String::new(),
            model: model.clone(),
            base_url: None,
            program: None,
            window: None,
            ceiling: TierCeiling { write: String::new(), outward: String::new(), destructive: String::new() },
            advisor: String::new(),
        };
        let trace = self.traces.begin(run_trace::VIDEO, &by.session, &on);
        let said = Self::asked(ask, &stop)?;
        if let Some(used) = said.as_ref().ok().and_then(|(_, body)| gemini_video::used(body)) {
            trace.turn_event(&BackendEvent::Spent(used));
        }
        trace.end(false);
        // Gemini's own refusals are in words already; a key it says back is held back from them.
        if let (Ok((_, body)), Some(crews), Some((of, task))) = (&said, self.crews.get(), &by.crew)
            && let Some(used) = gemini_video::used(body)
        {
            let price = prices::of_connection("gemini", None, &model).map(|price| prices::cost(price, &used));
            crews.watched(of, task, &used, price);
        }
        let said = said.and_then(|(status, body)| gemini_video::read(i32::from(status), &body));
        Some(match said {
            Ok(text) => Watched::Seen { model, about, text },
            Err(why) => {
                let held = (self.secrets)();
                Watched::Failed(secrets::held_back(&why, held.iter().map(String::as_str).chain([key.as_str()])))
            }
        })
    }
}
