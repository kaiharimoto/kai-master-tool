//! Who plays a seat of a match between two of Ai's on the desk ([`neue_pages::pages::duel::matches::Connect`]): a model of the
//! seat's own, its conversation kept with Ai's and its runs traced ([`neue_ai`]). The page knows no provider, and a provider no
//! page.
//!
//! What is not here yet is said, and nothing stands in for it: a connection that needs a key has nowhere to keep it on this
//! branch (R7.8d), and what a seat learned of its own deck comes with Ai's tools (R6.7c), so its instructions have no guide.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_ai::open_ai::OpenAiBackend;
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces, Tracing};
use neue_core::ai::agent_loop::{AgentEvent, ModelBackend};
use neue_core::ai::chat::{self, AiSession};
use neue_core::ai::providers::providers::{self, ConnectKind, Provider, Wire};
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::ai::wire::unreachable;
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_pages::pages::duel::matches::{self, Connect, Connections, Ender, Learned, Model};
use neue_pages::shell::App;
use neue_profile::DataRoot;

/// `app`'s matches reach the models of its connections from now on, what they say kept in `root`.
pub fn sit(app: &mut App, root: DataRoot) {
    let clock = Arc::new(Here { ahead: app.zone });
    let desk = Desk { talks: Talks::new(root.clone()), traces: Traces::new(root, clock) };
    app.with(|to: &mut Connections, _| to.0 = Some(Rc::new(desk)));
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

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

struct Desk {
    talks: Talks,
    traces: Traces,
}

impl Connect for Desk {
    fn model(&self, _: &App, connection: &AiConnection) -> Result<Box<dyn Model>, String> {
        let endpoint = endpoint(connection)?;
        Ok(Box::new(Server { endpoint, room: neue_ai::talk::window(connection) }))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        let talks = self.talks.clone();
        Arc::new(move |session| talks.save(session))
    }

    fn traces(&self, session: &str, connection: &AiConnection) -> Option<Box<dyn matches::Traces>> {
        let (session, connection) = (session.to_string(), connection.clone());
        Some(Box::new(Cues { traces: self.traces.clone(), session, connection, run: None }))
    }

    fn learned(&self, _: &App, _: &str, _: &str) -> Learned {
        Learned::default()
    }
}

/// A server that speaks `OpenAI`'s shape, asked anew for every request: one stopped stays so.
struct Server {
    endpoint: OpenAiEndpoint,
    room: i32,
}

impl Model for Server {
    fn room(&self) -> i32 {
        self.room
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stop = Stop::new();
        let model = OpenAiBackend::new(self.endpoint.clone(), stop.clone(), Box::new(now));
        (Box::new(model), Arc::new(move || stop.stop()))
    }
}

/// A seat's cues, each a run of its own.
struct Cues {
    traces: Traces,
    session: String,
    connection: AiConnection,
    run: Option<Tracing>,
}

impl matches::Traces for Cues {
    fn begins(&mut self) {
        self.run = Some(self.traces.begin(chat::MODE_MATCH, &self.session, &self.connection));
    }

    fn hears(&mut self, event: &AgentEvent) {
        if let Some(run) = &self.run {
            run.event(event);
        }
    }

    fn ends(&mut self, cut: bool) {
        if let Some(run) = self.run.take() {
            run.end(cut);
        }
    }
}

/// `newBackend(connection)`: where a connection is, or why it cannot be asked yet.
fn endpoint(connection: &AiConnection) -> Result<OpenAiEndpoint, String> {
    let provider = providers::by_id(Some(&connection.provider))
        .ok_or_else(|| format!("Unknown provider {}", connection.provider))?;
    if (provider.wire, provider.kind) != (Wire::OpenaiCompat, ConnectKind::Local) {
        return Err(format!("keeping a key for {} is not in this version yet", provider.label));
    }
    at(connection, provider)
}

fn at(connection: &AiConnection, provider: &Provider) -> Result<OpenAiEndpoint, String> {
    let own = connection.base_url.as_deref().filter(|base| !kotlin::is_blank(base));
    let base = own.or(provider.base_url).ok_or("it has no server address")?;
    if !providers::plain_http_allowed(base) {
        let host = unreachable::host(base);
        return Err(format!("{host} is not encrypted; use https, or a server on this machine or network"));
    }
    let headers = provider.headers.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect();
    Ok(OpenAiEndpoint { headers, sends_effort: provider.sends_effort, ..OpenAiEndpoint::new(base) })
}

#[cfg(test)]
#[path = "seats_tests.rs"]
mod tests;
