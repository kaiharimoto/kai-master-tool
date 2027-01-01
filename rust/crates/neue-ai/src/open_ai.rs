//! `OpenAiChatBackend` (`core/ai/wire/OpenAiChat.kt`): any provider that speaks `OpenAI`'s Chat Completions, a server on the
//! person's own machine included. What is sent and how the stream is read are `neue-core`'s
//! ([`neue_core::ai::wire::open_ai_chat`]); this asks, over [`neue_net::live`].

use std::ops::ControlFlow;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::offers::thrown;
use crate::secrets;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::queued::Queued;
use neue_core::ai::wire::open_ai_chat::{self, OpenAiEndpoint, OpenAiStream};
use neue_core::ai::wire::provider_trouble;
use neue_core::ai::wire::unreachable::{self, Fault, NoList};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_net::live::{self, Ask, Got, Head, Live, Place, Stop};

/// The most of an error's page, and of a list of models, that is read.
const WORDS: usize = 4 * 1024 * 1024;

/// The longest a whole answer may take, as long as it goes on (B1174): a slow model on the person's own computer writes a chapter
/// for an hour.
pub(crate) const LONGEST: Duration = Duration::from_hours(6);

/// A provider that speaks `OpenAI`'s shape.
pub struct OpenAiBackend {
    endpoint: OpenAiEndpoint,
    stop: Stop,
    now: Box<dyn Fn() -> i64 + Send>,
}

impl std::fmt::Debug for OpenAiBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAiBackend")
            .field("host", &unreachable::host(&self.endpoint.base_url))
            .finish_non_exhaustive()
    }
}

impl OpenAiBackend {
    /// One at `endpoint`; `now` is the clock its turns are dated by, `stop` ends what is under way.
    #[must_use]
    pub fn new(endpoint: OpenAiEndpoint, stop: Stop, now: Box<dyn Fn() -> i64 + Send>) -> Self {
        Self { endpoint, stop, now }
    }

    /// Another run's stop: one that was stopped stays so.
    pub fn under(&mut self, stop: Stop) {
        self.stop = stop;
    }

    /// `models()`: the models it offers.
    ///
    /// # Errors
    ///
    /// Why it would not say, for [`unreachable::of`] to put in words.
    pub fn models(&self) -> Result<Vec<String>, NoList> {
        let stopped = || thrown(&refusal("Stopped."));
        let mut live = self.ask("models", None);
        let head = match live.got() {
            Got::Head(head) => head,
            Got::Failed(why) => return Err(thrown(&why)),
            Got::Line(_) | Got::Bytes(_) | Got::End | Got::Stopped => return Err(stopped()),
        };
        let ended = |end| if let Got::Failed(why) = end { thrown(&why) } else { stopped() };
        let said = live.rest(WORDS).map_err(ended)?;
        if !(200..300).contains(&head.status) {
            return Err(NoList { status: Some(head.status), message: self.error(&head, &said), kind: None });
        }
        Ok(open_ai_chat::model_ids(&said))
    }

    /// Whether the key opens `what`, a page of the service's that only a key does: its list of models may be open to anybody.
    ///
    /// # Errors
    ///
    /// It does not, or nobody was reached.
    pub fn opens(&self, what: &str) -> Result<(), NoList> {
        let mut live = self.ask(what, None);
        let head = match live.got() {
            Got::Head(head) => head,
            Got::Failed(why) => return Err(thrown(&why)),
            Got::Line(_) | Got::Bytes(_) | Got::End | Got::Stopped => return Err(thrown(&refusal("Stopped."))),
        };
        let said = live.rest(WORDS).unwrap_or_default();
        if matches!(head.status, 401 | 403) {
            return Err(NoList { status: Some(head.status), message: self.error(&head, &said), kind: None });
        }
        // Any other answer says nothing of the key, and is no reason to turn it away.
        Ok(())
    }

    fn ask(&self, what: &str, body: Option<String>) -> Live {
        live::ask(self.asks(what, body), &self.stop)
    }

    fn asks(&self, what: &str, body: Option<String>) -> Ask {
        let base = self.endpoint.base_url.trim_end_matches('/');
        let mut ask = Ask::new(Place::Model, &format!("{base}/{what}"));
        if let Some(key) = self.key() {
            ask.headers.push(("Authorization".to_string(), format!("Bearer {key}")));
        }
        ask.headers.extend(self.endpoint.headers.iter().cloned());
        if body.is_some() {
            ask.whole = LONGEST;
            ask.headers.push(("Accept".to_string(), "text/event-stream".to_string()));
            ask.headers.push(("Content-Type".to_string(), "application/json".to_string()));
        }
        ask.body = body;
        ask
    }

    fn key(&self) -> Option<&str> {
        self.endpoint.api_key.as_deref().filter(|key| !kotlin::is_blank(key))
    }

    /// An error's words. A server may say back what it was sent, so its keys are taken out before the words are cut short
    /// and again once they are decoded.
    fn error(&self, head: &Head, said: &str) -> String {
        self.kept_back(&open_ai_chat::error_message(i32::from(head.status), &self.kept_back(said)))
    }

    fn kept_back(&self, said: &str) -> String {
        let headers = self.endpoint.headers.iter().filter(|(name, _)| secrets::is_secret(name));
        secrets::held_back(said, headers.map(|(_, value)| value.as_str()).chain(self.key()))
    }

    /// What a failure says to the person (`Unreachable`).
    fn failed(&self, why: &Fault) -> BackendEvent {
        let base = &self.endpoint.base_url;
        let network = unreachable::is_network(why);
        let said = if network {
            let said = unreachable::say(base, why.message.as_deref().or(why.kind.as_deref()), why.kind.as_deref());
            // Of a computer on the person's own network why is told apart (`own_server`): asleep, refusing, or silent.
            let home = said.starts_with("Could not connect") && kotlin::lowercase(base).starts_with("http://");
            match why.message.as_deref().filter(|_| home) {
                Some(why) => format!("{said} ({why})"),
                None => said,
            }
        } else if why.illegal_state {
            // Refused here, before it was asked: in its own words, and not as an answer that did not read.
            why.message.clone().unwrap_or_default()
        } else {
            unreachable::unreadable(&unreachable::host(base), why)
        };
        BackendEvent::Failed { message: self.kept_back(&said), auth: false, retryable: network }
    }

    /// The stream's end; none when whoever takes it stopped.
    fn whole(
        &self,
        stream: &mut OpenAiStream,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> Option<BackendEvent> {
        match stream.finish((self.now)()) {
            BackendEvent::Failed { message, auth, retryable } => {
                if stream.so_far().lost().is_some_and(|lost| emit(lost).is_break()) {
                    return None;
                }
                Some(BackendEvent::Failed { message: self.kept_back(&message), auth, retryable })
            }
            whole => Some(whole),
        }
    }

    /// Why the stream failed before its end, what it had cost told first.
    fn lost(
        &self,
        stream: &OpenAiStream,
        why: &Fault,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> Option<BackendEvent> {
        let so_far = stream.so_far();
        if so_far.lost().is_some_and(|lost| emit(lost).is_break()) {
            return None;
        }
        Some(if so_far.begun && unreachable::is_network(why) { so_far.broke_off() } else { self.failed(why) })
    }

    /// The answer, to its last event; none when it was stopped, here or by whoever takes the events.
    fn answer(
        &self,
        request: &TurnRequest,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> Option<BackendEvent> {
        let body = json::to_text(&Element::Object(open_ai_chat::body(request, &self.endpoint)));
        let mut coming = self.ask("chat/completions", Some(body));
        let mut stream = OpenAiStream::new(Box::new(new_id), &self.endpoint.dialect);
        loop {
            match coming.got() {
                Got::Head(head) if (200..300).contains(&head.status) => {}
                Got::Head(head) => {
                    let said = match coming.rest(WORDS) {
                        Ok(said) => said,
                        Err(Got::Stopped) => return None,
                        // One that broke off still said what it is.
                        Err(_) => String::new(),
                    };
                    if let Some(seconds) = provider_trouble::after(Some(&head.retry_after))
                        && emit(BackendEvent::AsksToWait(seconds)).is_break()
                    {
                        return None;
                    }
                    let words = provider_trouble::said(&said);
                    return Some(BackendEvent::Failed {
                        message: self.error(&head, &said),
                        auth: provider_trouble::of_the_key(i32::from(head.status), words.as_deref()),
                        retryable: provider_trouble::passes(i32::from(head.status))
                            && !provider_trouble::no_credit_in(i32::from(head.status), &said),
                    });
                }
                Got::Line(line) => match stream.line(&line) {
                    Ok(events) => {
                        for event in events {
                            if emit(event).is_break() {
                                return None;
                            }
                        }
                        // Nothing comes after it, and a server that holds the line open has said all it has to say.
                        if stream.done() {
                            return self.whole(&mut stream, emit);
                        }
                    }
                    Err(why) => {
                        let why = Fault {
                            kind: Some("IllegalArgumentException".to_string()),
                            message: Some(why),
                            illegal_state: false,
                            cause: None,
                        };
                        return self.lost(&stream, &why, emit);
                    }
                },
                Got::End => return self.whole(&mut stream, emit),
                Got::Failed(why) => return self.lost(&stream, &why, emit),
                Got::Bytes(_) | Got::Stopped => return None,
            }
        }
    }
}

impl ModelBackend for OpenAiBackend {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        match self.answer(request, emit) {
            Some(end) => emit(end),
            None => ControlFlow::Break(()),
        }
    }
}

fn refusal(why: &str) -> Fault {
    Fault {
        kind: Some("IllegalStateException".to_string()),
        message: Some(why.to_string()),
        illegal_state: true,
        cause: None,
    }
}

/// A call's id where the server gave none: `call_`, when this app was opened, and a count. A conversation carried on another
/// day never holds the same one twice.
fn new_id() -> String {
    static MADE: LazyLock<AtomicU64> = LazyLock::new(|| {
        let opened = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        AtomicU64::new(opened.as_secs() << 20)
    });
    let mut n = MADE.fetch_add(1, Ordering::Relaxed);
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit(u32::try_from(n % 36).unwrap_or(0), 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            return format!("call_{}", digits.iter().rev().collect::<String>());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten minutes of silence end an answer, and its length does not (B1174).
    #[test]
    fn an_answer_goes_on_for_as_long_as_its_words_come() {
        let backend = OpenAiBackend::new(OpenAiEndpoint::new("http://127.0.0.1:1/v1"), Stop::new(), Box::new(|| 0));
        let of = |body: Option<String>| {
            let ask = backend.asks("made-up", body);
            (ask.silence.as_secs(), ask.whole.as_secs())
        };
        assert_eq!((of(Some("{}".into())), of(None)), ((600, 6 * 3_600), (600, 600)));
    }
}
