//! `AnthropicBackend` (`:neue`'s `AnthropicBackend.kt` and `AnthropicAdvisor.kt`): Claude through Anthropic's API. Kotlin
//! asks through Anthropic's own library, which Rust has none of: what it sends and how it reads the stream are
//! `neue-core`'s ([`neue_core::ai::wire::anthropic`], [`neue_core::ai::wire::anthropic_stream`]), held to that library's
//! answers; this asks, over [`neue_net::live`], and nothing is asked twice (the loop is the one that tries again).
//!
//! What the library says of itself with each request (its version, the system's name) is not sent.

use std::ops::ControlFlow;
use std::time::Duration;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::Usage;
use neue_core::ai::queued::Queued;
use neue_core::ai::wire::anthropic::{self, Request};
use neue_core::ai::wire::anthropic_stream::{self, AnthropicStream, Wrong};
use neue_core::ai::wire::provider_trouble;
use neue_core::ai::wire::unreachable::{self, NoList};
use neue_core::json::{self, Element};
use neue_net::live::{self, Ask, Got, Live, Place, Stop};

use crate::offers;
use crate::open_ai::LONGEST;
use crate::secrets;

/// `anthropic-version`, as the library says it (`AnthropicBackend.prepareRequest`).
const VERSION: &str = "2023-06-01";
/// The most of an error's page, and of a page of models, that is read.
const WORDS: usize = 4 * 1024 * 1024;
/// How long nothing may arrive, and how long an answer may take in all.
const TIMEOUT: Duration = Duration::from_mins(15);
/// The most pages of models asked for, where Kotlin goes on for as long as it is told there is another.
const PAGES: usize = 50;

/// Claude, by a key.
pub struct AnthropicBackend {
    key: String,
    base: Option<String>,
    stop: Stop,
    now: Box<dyn Fn() -> i64 + Send>,
    /// What the turn that was stopped had cost so far.
    so_far: Option<Usage>,
}

impl std::fmt::Debug for AnthropicBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnthropicBackend").finish_non_exhaustive()
    }
}

/// How asking ended short of an answer.
enum Short {
    Stopped,
    /// Why, and for how many seconds it asks to be left alone.
    Wrong(Wrong, Option<i64>),
}

/// Why the API did not answer, and whether to try again.
pub(crate) struct Refused {
    pub words: String,
    pub again: bool,
}

impl AnthropicBackend {
    /// One that asks with `key`, at `base` when a connection says one; `now` is the clock its turns are dated by, `stop`
    /// ends what is under way.
    #[must_use]
    pub fn new(key: &str, base: Option<&str>, stop: Stop, now: Box<dyn Fn() -> i64 + Send>) -> Self {
        Self { key: key.to_string(), base: base.map(str::to_string), stop, now, so_far: None }
    }

    /// Another run's stop: one that was stopped stays so.
    pub fn under(&mut self, stop: Stop) {
        self.stop = stop;
    }

    /// `models()`: the models this key can use, newest first as Anthropic lists them.
    ///
    /// # Errors
    ///
    /// Why it would not say, in words.
    pub fn models(&self) -> Result<Vec<String>, NoList> {
        let mut all = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..PAGES {
            let url = anthropic::models_address(self.base.as_deref(), after.as_deref());
            let page = self.begin(self.ask(&url, "application/json")).and_then(|mut live| rest(&mut live));
            let read = page.and_then(|page| anthropic_stream::models(&page).map_err(|why| Short::Wrong(why, None)));
            let (ids, next) = read.map_err(|short| match short {
                Short::Stopped => NoList { status: None, message: "Stopped.".to_string(), kind: None },
                Short::Wrong(why, _) => {
                    let none = offers::refused(&why);
                    NoList { message: self.kept_back(&none.message), ..none }
                }
            })?;
            all.extend(ids);
            after = next;
            if after.is_none() {
                break;
            }
        }
        Ok(all)
    }

    /// What the API answers at `url`, whole: asked with `body`, or read.
    pub(crate) fn said(&self, url: &str, body: Option<&str>) -> Result<String, Refused> {
        let mut ask = self.ask(url, "application/json");
        if let Some(body) = body {
            ask.headers.push(("Content-Type".to_string(), "application/json".to_string()));
            ask.body = Some(body.to_string());
        }
        self.begin(ask).and_then(|mut live| rest(&mut live)).map_err(|short| match short {
            Short::Stopped => Refused { words: "Stopped.".to_string(), again: false },
            Short::Wrong(why, _) => Refused {
                again: match &why {
                    Wrong::Service(status, _) => matches!(status, 408 | 409 | 429) || *status >= 500,
                    Wrong::Thrown(fault) => unreachable::is_network(fault),
                },
                words: self.kept_back(&anthropic_stream::said(&why)),
            },
        })
    }

    fn ask(&self, url: &str, accept: &str) -> Ask {
        let mut ask = Ask::new(Place::Model, url);
        ask.silence = TIMEOUT;
        // An answer goes on for as long as its words come.
        ask.whole = if accept == "text/event-stream" { LONGEST } else { TIMEOUT };
        ask.headers = vec![
            ("Accept".to_string(), accept.to_string()),
            ("anthropic-version".to_string(), VERSION.to_string()),
            ("x-api-key".to_string(), self.key.clone()),
        ];
        ask
    }

    /// Asks, and reads as far as an answer that is one: anything else is why there is none.
    fn begin(&self, ask: Ask) -> Result<Live, Short> {
        let mut live = live::ask(ask, &self.stop);
        match live.got() {
            Got::Head(head) if (200..300).contains(&head.status) => Ok(live),
            Got::Head(head) => {
                let said = match live.rest(WORDS) {
                    Ok(said) => said,
                    Err(Got::Stopped) => return Err(Short::Stopped),
                    // One that broke off still said what it is.
                    Err(_) => String::new(),
                };
                let asks = provider_trouble::after(Some(&head.retry_after));
                Err(Short::Wrong(anthropic_stream::refused(head.status, &said), asks))
            }
            Got::Failed(why) => {
                let why = if why.illegal_state {
                    // Refused here, before it was asked: in its own words.
                    Wrong::Thrown(why)
                } else {
                    anthropic_stream::broken_off_by("Request failed", why)
                };
                Err(Short::Wrong(why, None))
            }
            Got::Line(_) | Got::Bytes(_) | Got::End | Got::Stopped => Err(Short::Stopped),
        }
    }

    /// A server may say back what it was sent.
    fn kept_back(&self, said: &str) -> String {
        secrets::held_back(said, [self.key.as_str()])
    }

    fn failed(&self, why: &Wrong, model: &str) -> BackendEvent {
        let failed = match why {
            Wrong::Thrown(t) if t.illegal_state && t.message.is_some() => {
                BackendEvent::Failed { message: t.message.clone().unwrap_or_default(), auth: false, retryable: false }
            }
            _ => anthropic_stream::failed(why, model, self.base.as_deref()),
        };
        self.safe(failed)
    }

    fn safe(&self, event: BackendEvent) -> BackendEvent {
        match event {
            BackendEvent::Failed { message, auth, retryable } => {
                BackendEvent::Failed { message: self.kept_back(&message), auth, retryable }
            }
            other => other,
        }
    }

    /// `told`, but for the last of it, which is given back; none when whoever takes it stopped.
    fn told(
        &self,
        mut told: Vec<BackendEvent>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> Option<BackendEvent> {
        let last = told.pop()?;
        for event in told {
            if emit(event).is_break() {
                return None;
            }
        }
        Some(self.safe(last))
    }

    /// The answer, its last event given back; none when it was stopped, here or by whoever takes the events.
    fn answer(
        &mut self,
        request: &TurnRequest,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> Option<BackendEvent> {
        let model = anthropic::model(request);
        let Ok(Request { url, betas, body }) = anthropic::request(request, self.base.as_deref()) else {
            let message = format!("The app could not read the model's name: {model}");
            return Some(BackendEvent::Failed { message, auth: false, retryable: false });
        };
        let mut ask = self.ask(&url, "text/event-stream");
        ask.headers.push(("Content-Type".to_string(), "application/json".to_string()));
        ask.headers.extend(betas.iter().map(|beta| ("anthropic-beta".to_string(), (*beta).to_string())));
        ask.body = Some(json::to_text(&Element::Object(body)));
        let mut coming = match self.begin(ask) {
            Ok(coming) => coming,
            Err(Short::Stopped) => return None,
            Err(Short::Wrong(why, asks)) => {
                if asks.is_some_and(|seconds| emit(BackendEvent::AsksToWait(seconds)).is_break()) {
                    return None;
                }
                return Some(self.failed(&why, model));
            }
        };
        let mut stream = AnthropicStream::new(model, request.advisor.is_some());
        loop {
            match coming.got() {
                Got::Line(line) => match stream.line(&line) {
                    Ok(events) => {
                        for event in events {
                            if emit(event).is_break() {
                                self.so_far = stream.told_so_far();
                                return None;
                            }
                        }
                    }
                    Err(why) => {
                        let failure = anthropic_stream::failed(&why, model, self.base.as_deref());
                        return self.told(stream.lost(&why, failure), emit);
                    }
                },
                Got::End => {
                    let told = stream.finish((self.now)());
                    return self.told(told, emit);
                }
                Got::Failed(why) => {
                    let why = if why.illegal_state {
                        Wrong::Thrown(why)
                    } else {
                        anthropic_stream::broken_off_by("Stream failed", why)
                    };
                    return self.told(stream.lost(&why, self.failed(&why, model)), emit);
                }
                Got::Head(_) | Got::Bytes(_) | Got::Stopped => {
                    self.so_far = stream.told_so_far();
                    return None;
                }
            }
        }
    }
}

fn rest(live: &mut Live) -> Result<String, Short> {
    live.rest(WORDS).map_err(|end| match end {
        Got::Failed(why) if why.illegal_state => Short::Wrong(Wrong::Thrown(why), None),
        Got::Failed(_) => Short::Wrong(anthropic_stream::broken_off("Error reading response"), None),
        _ => Short::Stopped,
    })
}

impl ModelBackend for AnthropicBackend {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn told_so_far(&self) -> Option<Usage> {
        self.so_far.clone()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.so_far = None;
        match self.answer(request, emit) {
            Some(end) => emit(end),
            None => ControlFlow::Break(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This wire waits longer than any other, as Kotlin's client is told to.
    #[test]
    fn a_request_may_take_a_quarter_of_an_hour() {
        let backend = AnthropicBackend::new("made-up", None, Stop::new(), Box::new(|| 0));
        let ask = backend.ask("https://example.org", "application/json");
        assert_eq!((ask.silence.as_secs(), ask.whole.as_secs()), (900, 900));
        let ask = backend.ask("https://example.org", "text/event-stream");
        assert_eq!((ask.silence.as_secs(), ask.whole.as_secs()), (900, 6 * 3_600), "an answer goes on");
    }
}
