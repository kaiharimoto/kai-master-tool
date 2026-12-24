//! What Ai's tools ask of a model ([`Models`]), answered where no crew runs: a helper and an advisor ([`crate::helper`]), and a
//! video watched by Gemini (`AiVideo.kt`).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use neue_core::ai::agent_loop::{ModelBackend, Thrown, ToolRunner};
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::helping::{Asker, Ending, Models, Watched};
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::video::{gemini_video, you_tube};
use neue_core::ai::wire::unreachable;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::{self, Ask, Got, Place, Stop};

use crate::asking::answer;
use crate::crews::running::runs_as_cli;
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
        let mut model = match (self.backend)(connection, None, &stop) {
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

/// One tool's first call kept for the app to read; another, or any other tool's, refused.
#[derive(Clone)]
struct Once {
    tool: &'static str,
    alone: &'static str,
    got: Arc<Mutex<Option<Object>>>,
}

impl ToolRunner for Once {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut got = self.got.lock().unwrap_or_else(PoisonError::into_inner);
        if bare(&call.name) != self.tool || got.is_some() {
            return Ok(answer(call, &format!("{}, with {} alone.", self.alone, self.tool), true));
        }
        *got = Some(call.input.clone());
        Ok(answer(call, "Noted.", false))
    }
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
        let stop = stopping(ending);
        let role = agent_role::critic();
        let verdict = Once { tool: code_critic::TOOL, alone: "One verdict", got: Arc::default() };
        let model = connection.model.as_str();
        // A command-line app reaches the one tool through a server of the critic's own, open for as long as it is asked.
        let served = if runs_as_cli(connection) {
            let own = verdict.clone();
            let runners = Box::new(move || Box::new(own.clone()) as Box<dyn ToolRunner>);
            match mcp_desk::own(&self.version, vec![code_critic::spec()], runners) {
                Ok(served) => Some(served),
                Err(_) => return Some(closed("the critic's tool could not be opened", "")),
            }
        } else {
            None
        };
        let mut backend = match (self.backend)(connection, served.as_ref(), &stop) {
            Ok(backend) => backend,
            Err(why) => return Some(closed(&why, model)),
        };
        let steps = usize::try_from(role.steps).unwrap_or(1);
        let asked = Helper {
            session: &format!("critic-{}@{}", p.name, p.version),
            connection,
            prefs: &by.prefs,
            model: &mut *backend,
            tools: &[],
            runner: &mut verdict.clone(),
            traces: &self.traces,
            stop: &stop,
        }
        .asks(
            (&role.name, steps, &role.effort),
            (code_critic::SYSTEM, &code_critic::brief(p, a)),
            vec![code_critic::spec()],
        )?;
        if let Err(why) = asked {
            return Some(closed(&why, model));
        }
        let got = verdict.got.lock().unwrap_or_else(PoisonError::into_inner);
        Some(Verdict { gate: code_critic::read(got.as_ref()), model: model.to_string() })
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
        let said = Self::asked(ask, &stop)?;
        // Gemini's own refusals are in words already; a key it says back is held back from them.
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
