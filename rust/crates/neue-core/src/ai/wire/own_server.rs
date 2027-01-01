//! Why a model of one's own did not answer, in words its person can do something with (B1823): a computer that sleeps, one that
//! refuses, one whose firewall keeps quiet and a server with no model loaded each want something else done. The code a server
//! answered with stays in the run's trace, and is no person's.
//!
//! Rust's own; Kotlin says one sentence for all of them.

use super::unreachable::{self, NoList};
use crate::ai::providers::providers::{self, ConnectKind, Provider};
use crate::kotlin;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The computer is there, and nothing is open to others at that address.
    Refused,
    /// No computer answers at that address.
    NoRoute,
    /// It was asked, and said nothing at all.
    Silent,
    /// The server has no model loaded.
    NoneLoaded,
    /// The server does not have the model any more.
    Gone,
    /// It answered with an error, in these words.
    Said(String),
}

/// A server of one's own: what it is, where, and how the person stands to it.
#[derive(Debug, Clone, Copy)]
pub struct OwnServer<'a> {
    /// What runs it.
    pub provider: &'a Provider,
    /// Its address.
    pub url: &'a str,
    /// It is being set up from a phone or a tablet, where the steps are a message to send to whoever has the computer.
    pub message: bool,
    /// It answered once: nobody sets it up now, and what was done then need not be done again.
    pub known: bool,
    /// What is pressed once it is put right.
    pub again: &'a str,
}

/// What `said` tells of a server of one's own, as the app's own requests word it; none where it tells nothing of it.
#[must_use]
pub fn trouble(said: &str) -> Option<Trouble> {
    let low = kotlin::lowercase(said);
    let any = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if let Some(answered) = said.strip_prefix("HTTP ") {
        let words = answered.split_once(": ").map_or("", |(_, words)| words);
        return Some(if any(&["no models loaded", "no model loaded", "no model is loaded"]) {
            Trouble::NoneLoaded
        } else if low.contains("model") && any(&["not found", "does not exist", "try pulling"]) {
            Trouble::Gone
        } else {
            Trouble::Said(words.to_string())
        });
    }
    if any(&["connection refused", "actively refused"]) {
        Some(Trouble::Refused)
    } else if any(&["timed out", "timeout"]) {
        Some(Trouble::Silent)
    } else if any(&["no route to host", "host is down", "unreachable", "failed to connect"]) {
        Some(Trouble::NoRoute)
    } else {
        None
    }
}

/// [`trouble`] of a server that gave no list of its models.
#[must_use]
pub fn of_no_list(none: &NoList) -> Option<Trouble> {
    match none.status {
        // Its words may begin as the app says any answer, by the code.
        Some(status) if !none.message.starts_with("HTTP ") => trouble(&format!("HTTP {status}: {}", none.message)),
        _ => trouble(&none.message).or_else(|| trouble(none.kind.as_deref().unwrap_or_default())),
    }
}

/// `provider` inside a sentence: what the person calls it, and only *the server* where the app has no name for it.
#[must_use]
pub fn called(provider: &Provider) -> &'static str {
    if provider.id == providers::CUSTOM.id { "the server" } else { provider.label }
}

/// [`called`] as a sentence begins.
#[must_use]
pub fn named(provider: &Provider) -> &'static str {
    if provider.id == providers::CUSTOM.id { "The server" } else { provider.label }
}

/// The words for what went wrong while `model` was asked for at `of`.
#[must_use]
pub fn words(trouble: &Trouble, of: &OwnServer<'_>, model: &str) -> String {
    let OwnServer { provider, url, message, known, again } = *of;
    let (it, its, host) = (called(provider), named(provider), unreachable::host(url));
    let here = providers::is_this_device(url);
    let on = if here { "on this computer" } else { "on that computer" };
    // A name as a person knows it: its maker and its folder are the server's.
    let model = model.rsplit('/').next().unwrap_or(model);
    let model = if kotlin::is_blank(model) { "a model" } else { model };
    match trouble {
        Trouble::Refused | Trouble::NoRoute | Trouble::Silent if here => {
            format!("{its} does not answer on this computer. Open it, then {again}.")
        }
        // Most often it was not opened after the computer's last start.
        Trouble::Refused if known => format!(
            "That computer is there, but {it} is not running, or not open to other devices any more. Open it there, then {again}."
        ),
        Trouble::Refused if message && provider.id != providers::CUSTOM.id => format!(
            "That computer is there, but {it} is not open to other devices yet, or not running. Ask them to do the message's \
             steps once more: most often the switch was left off."
        ),
        Trouble::Refused => format!(
            "That computer is there, but {it} is not open to other devices, or not running. Open it to your network there, \
             then {again}."
        ),
        Trouble::NoRoute => format!(
            "Nothing answers at {host}. Is the computer awake, and is that still its address? It can change from one day to \
             the next."
        ),
        Trouble::Silent => format!(
            "{host} gives no answer. If the computer is awake, its firewall may be holding Neue off: on Windows, allow {it} on \
             private networks. A guest Wi-Fi keeps devices apart too."
        ),
        Trouble::NoneLoaded => format!("{its} has no model loaded. Load {model} {on}, then {again}."),
        Trouble::Gone => format!("{its} does not have {model} any more. Get it again {on}, then {again}."),
        Trouble::Said(said) if kotlin::is_blank(said) => {
            format!("{its} answered with an error, and did not say which. Is it all right {on}?")
        }
        Trouble::Said(said) => format!("{its} answered with an error: {said}"),
    }
}

/// Whether what [`said`] made of a failure is that nobody was reached at the address, which may be another by now: a computer's at home
/// changes by itself.
#[must_use]
pub fn unreached(shown: &str, provider: &Provider, url: &str) -> bool {
    let of = OwnServer { provider, url, message: false, known: true, again: AGAIN };
    provider.kind == ConnectKind::Local
        && [Trouble::Refused, Trouble::NoRoute, Trouble::Silent].iter().any(|t| words(t, &of, "") == shown)
}

/// What is pressed under a failure in the chat.
const AGAIN: &str = "Ask again";

/// What a failed answer says to its person in the chat, where the model is one of their own; none for any other, and for a
/// failure this knows nothing of.
#[must_use]
pub fn said(message: &str, provider: &str, url: Option<&str>, model: &str) -> Option<String> {
    let provider = providers::by_id(Some(provider)).filter(|p| p.kind == ConnectKind::Local)?;
    let url = url.filter(|url| !kotlin::is_blank(url)).or(provider.base_url).unwrap_or_default();
    let of = OwnServer { provider, url, message: false, known: true, again: AGAIN };
    let trouble = trouble(message)?;
    // A server the app has no name for may be a service like any other: what it says of itself stands as it came.
    let unknown = provider.id == providers::CUSTOM.id && matches!(trouble, Trouble::Said(_));
    (!unknown).then(|| words(&trouble, &of, model))
}
