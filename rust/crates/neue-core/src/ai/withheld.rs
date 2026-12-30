//! `core/ai/Withheld.kt`: what is taken out of a failure's words before they are kept or shown: every key the app holds, and
//! all of a web address but its host. A provider may repeat the key it was sent, and a failed request names its address,
//! which may hold one.
//!
//! The rule, the same in both apps: every key the store holds is looked for, not only the one of this request, and the
//! tokens inside one stored as JSON; in the text as it stands and as it reads once its escapes are undone; and of a long
//! key every piece of [`PIECE`] characters, so one cut short by a limit is hidden as well.
//!
//! What Kotlin's backend throws is said here as a failure, so [`WithheldBackend`] has only its events to read.
//!
//! Parity lane: `ai-wire`.

use crate::ai::chat::Usage;
use std::collections::HashSet;
use std::ops::ControlFlow;
use std::sync::LazyLock;

use super::agent_loop::{BackendEvent, ModelBackend, Spent, TurnRequest};
use super::distinct;
use super::queued::Queued;
use crate::json::{self, Element};
use crate::kotlin::{self, regex::Regex};

/// `Withheld.KEY`.
pub const KEY: &str = "[a key, withheld]";
/// `Withheld.SHORTEST`: a value shorter than this is a word more often than a key, and is left.
pub const SHORTEST: usize = 8;
/// `Withheld.PIECE`: of a key of [`LONG`] characters or more any piece this long is hidden, so one cut short by a limit is
/// too; a shorter key only whole.
const PIECE: usize = 8;
/// `Withheld.LONG`.
const LONG: usize = 20;
/// How many times over a text's escapes are undone.
const DEEPEST: usize = 4;

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?:(?:\\?/){2}[^\s"'<>)\]]+"#, true));

/// `Withheld.from(text, secrets)`: `text` less each of `secrets`, and with each web address its host alone.
#[must_use]
pub fn from(text: &str, secrets: &[String]) -> String {
    ADDRESS.replace_with(&keys(text, secrets), |found| {
        let host = host(&found.value().replace("\\/", "/"));
        if kotlin::is_blank(&host) { "an address".to_string() } else { host }
    })
}

/// `Withheld.keys(text, secrets)`: `text` less each of `secrets`, however it is written there: as it stands, and as it
/// reads once its escapes are undone, one inside another too.
#[must_use]
pub fn keys(text: &str, secrets: &[String]) -> String {
    let in_pieces = |k: &Vec<u16>| k.len() >= LONG && k[0] != u16::from(b'{');
    let sought = held(secrets).into_iter().map(|s| s.encode_utf16().collect::<Vec<u16>>());
    let (long, short): (Vec<_>, Vec<_>) = sought.partition(in_pieces);
    if long.is_empty() && short.is_empty() {
        return text.to_string();
    }
    let pieces: HashSet<&[u16]> = long.iter().flat_map(|k| k.windows(PIECE)).collect();
    let raw: Vec<u16> = text.encode_utf16().collect();
    let mut hide = vec![false; raw.len()];
    let mut read = Some(Read { text: raw.clone(), spans: (0..raw.len()).map(|i| (i, i + 1)).collect() });
    for _ in 0..DEEPEST {
        let Some(r) = read else { break };
        let mut mark = |at: usize, length: usize| hide[r.spans[at].0..r.spans[at + length - 1].1].fill(true);
        for (at, piece) in r.text.windows(PIECE).enumerate() {
            if pieces.contains(piece) {
                mark(at, PIECE);
            }
        }
        for key in &short {
            for at in (0..r.text.len()).filter(|at| r.text[*at..].starts_with(key)) {
                mark(at, key.len());
            }
        }
        read = undone(&r);
    }
    let mut out: Vec<u16> = Vec::with_capacity(raw.len());
    for (i, unit) in raw.iter().enumerate() {
        if !hide[i] {
            out.push(*unit);
        } else if i == 0 || !hide[i - 1] {
            out.extend(KEY.encode_utf16());
        }
    }
    String::from_utf16_lossy(&out)
}

/// Every value to look for, a document only whole: each as it is, and of one that is JSON the texts in it that are long and of one word, but an
/// address of mail.
#[must_use]
pub fn held(secrets: &[String]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for s in secrets.iter().map(|s| kotlin::trim(s)) {
        all.push(s.to_string());
        if let Some(e) = s.starts_with('{').then(|| json::parse_strict(s).ok()).flatten() {
            texts(&e, &mut all);
        }
    }
    distinct(all.into_iter().filter(|s| kotlin::length(s) >= SHORTEST))
}

fn texts(e: &Element, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => o.entries().for_each(|(_, v)| texts(v, out)),
        Element::Array(a) => a.iter().for_each(|v| texts(v, out)),
        Element::Primitive { content, is_string: true } => {
            let word = !content.contains('@') && !content.chars().any(kotlin::is_whitespace_char);
            if word && kotlin::length(content) >= LONG {
                out.push(content.clone());
            }
        }
        Element::Primitive { .. } | Element::Null => {}
    }
}

/// A text as it reads, and where each of its units stands in the one it was read from.
struct Read {
    text: Vec<u16>,
    spans: Vec<(usize, usize)>,
}

/// `r` with one layer of escapes undone, or none where there is none.
fn undone(r: &Read) -> Option<Read> {
    let t = &r.text;
    let is = |at: usize, c: char| t.get(at).is_some_and(|u| u32::from(*u) == u32::from(c));
    let hex = |at: usize, digits: usize| {
        let text = String::from_utf16(t.get(at..at + digits)?).ok()?;
        text.chars().all(|c| c.is_ascii_hexdigit()).then(|| u16::from_str_radix(&text, 16).ok()).flatten()
    };
    let mut out = Read { text: Vec::with_capacity(t.len()), spans: Vec::with_capacity(t.len()) };
    let mut i = 0;
    while i < t.len() {
        let escaped = if is(i, '\\') && is(i + 1, 'u') {
            hex(i + 2, 4).map(|unit| (unit, 6))
        } else if is(i, '\\') && ['/', '\\', '"'].iter().any(|c| is(i + 1, *c)) {
            Some((t[i + 1], 2))
        } else if is(i, '%') {
            hex(i + 1, 2).filter(|unit| *unit < 0x80).map(|unit| (unit, 3))
        } else {
            None
        };
        let (unit, length) = escaped.unwrap_or((t[i], 1));
        out.text.push(unit);
        out.spans.push((r.spans[i].0, r.spans[i + length - 1].1));
        i += length;
    }
    (out.text.len() != t.len()).then_some(out)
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
    secrets: Box<dyn Fn() -> Vec<String> + Send>,
}

impl<B> WithheldBackend<B> {
    /// `WithheldBackend(inner, secrets)`.
    #[must_use]
    pub fn new(inner: B, secrets: Box<dyn Fn() -> Vec<String> + Send>) -> Self {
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

    fn held_to(&mut self, spent: &Spent) {
        self.inner.held_to(spent);
    }

    fn told_so_far(&self) -> Option<Usage> {
        self.inner.told_so_far()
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
