//! `core/ai/Withheld.kt`: what is taken out of a failure's words before they are kept or shown: every key the app holds, and
//! all of a web address but its host. A provider may repeat the key it was sent, and a failed request names its address,
//! which may hold one.
//!
//! What Kotlin's backend throws is said here as a failure, so [`WithheldBackend`] has only its events to read.
//!
//! Parity lane: `ai-wire`.

use std::ops::ControlFlow;
use std::sync::LazyLock;

use super::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use super::distinct;
use super::queued::Queued;
use crate::kotlin::{self, regex::Regex};

/// `Withheld.KEY`.
pub const KEY: &str = "[a key, withheld]";
/// `Withheld.SHORTEST`: a value shorter than this is a word more often than a key, and is left.
pub const SHORTEST: usize = 8;

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s"'<>)\]]+"#, true));

/// `Withheld.from(text, secrets)`: `text` less each of `secrets`, and with each web address its host alone.
#[must_use]
pub fn from(text: &str, secrets: &[String]) -> String {
    ADDRESS.replace_with(&keys(text, secrets), |found| {
        Some(host(found.value())).filter(|h| !kotlin::is_blank(h)).unwrap_or_else(|| "an address".to_string())
    })
}

/// `Withheld.keys(text, secrets)`: `text` less each of `secrets`, the longest first so that none leaves its end behind.
#[must_use]
pub fn keys(text: &str, secrets: &[String]) -> String {
    let mut all = distinct(secrets.iter().map(|s| kotlin::trim(s)).filter(|s| kotlin::length(s) >= SHORTEST));
    all.sort_by_key(|s| std::cmp::Reverse(kotlin::length(s)));
    all.into_iter().fold(text.to_string(), |text, key| text.replace(key, KEY))
}

/// `Withheld.host(url)`: the host of `url` alone, with no name or password before it, no port, path, query or fragment
/// after. Blank when it has none.
#[must_use]
pub fn host(url: &str) -> String {
    let after = url.find("://").map_or(url, |at| &url[at + 3..]);
    let authority = after.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit('@').next().unwrap_or_default();
    if authority.starts_with('[') {
        format!("{}]", authority.split(']').next().unwrap_or_default())
    } else {
        authority.split(':').next().unwrap_or_default().to_string()
    }
}

/// `WithheldBackend`: a backend whose every failure and status is said as [`from`] leaves it. The secrets are read then.
pub struct WithheldBackend<B> {
    /// `inner`.
    pub inner: B,
    secrets: Box<dyn Fn() -> Vec<String>>,
}

impl<B> WithheldBackend<B> {
    /// `WithheldBackend(inner, secrets)`.
    #[must_use]
    pub fn new(inner: B, secrets: Box<dyn Fn() -> Vec<String>>) -> Self {
        Self { inner, secrets }
    }
}

impl<B: ModelBackend> ModelBackend for WithheldBackend<B> {
    fn runs_own_loop(&self) -> bool {
        self.inner.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.inner.takes_queue_mid_run()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let secrets = &self.secrets;
        self.inner.turn(request, inbox, &mut |event| {
            emit(match event {
                BackendEvent::Failed { message, auth, retryable } => {
                    BackendEvent::Failed { message: from(&message, &secrets()), auth, retryable }
                }
                BackendEvent::Status(text) => BackendEvent::Status(from(&text, &secrets())),
                other => other,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Says(Vec<BackendEvent>);

    impl ModelBackend for Says {
        fn runs_own_loop(&self) -> bool {
            true
        }

        fn takes_queue_mid_run(&self) -> bool {
            true
        }

        fn turn(
            &mut self,
            _: &TurnRequest,
            _: Option<&mut dyn FnMut() -> Vec<Queued>>,
            emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        ) -> ControlFlow<()> {
            self.0.iter().cloned().try_for_each(emit)
        }
    }

    #[test]
    fn a_provider_s_words_are_said_without_the_key() {
        let key = "made-up-key-0123456789";
        let said = |text: &str| BackendEvent::Failed { message: text.to_string(), auth: true, retryable: false };
        let words = BackendEvent::TextDelta(format!("the answer may say {key}"));
        let inner =
            Says(vec![BackendEvent::Status(format!("Sent {key}")), words.clone(), said(&format!("Received={key}"))]);
        let mut backend = WithheldBackend::new(inner, Box::new(move || vec![key.to_string()]));
        assert!(backend.runs_own_loop() && backend.takes_queue_mid_run());
        let mut heard = Vec::new();
        let request = TurnRequest::new("", Vec::new(), Vec::new());
        assert!(
            backend
                .turn(&request, None, &mut |e| {
                    heard.push(e);
                    ControlFlow::Continue(())
                })
                .is_continue()
        );
        assert_eq!(heard, [BackendEvent::Status(format!("Sent {KEY}")), words, said(&format!("Received={KEY}"))]);
    }
}
