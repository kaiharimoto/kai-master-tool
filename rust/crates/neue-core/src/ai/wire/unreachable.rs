//! `core/ai/wire/Unreachable.kt`: a request that never reached its service, said in words a person can act on. A
//! throwable is a [`Fault`]: its class's simple name, its message and what caused it.
//!
//! Parity lane: `ai-wire`.

use crate::ai::withheld;
use crate::kotlin;

const LOOKUP: &[&str] = &[
    "unable to resolve host",
    "no address associated with hostname",
    "unknownhostexception",
    "name or service not known",
    "nodename nor servname provided",
    "no such host is known",
    "temporary failure in name resolution",
];

/// The line closed by the other end, each library's way of saying so.
const CLOSED: &[&str] = &[
    "unexpected end of stream",
    "peer disconnected",
    "connection reset",
    "connection was reset",
    "broken pipe",
    "eof",
    "connection closed",
    "socket closed",
    "forcibly closed",
    "closed before",
];

const OFFLINE: &[&str] =
    &["network is unreachable", "no route to host", "failed to connect", "connection refused", "timed out", "timeout"];

/// A throwable, as these words read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// `t::class.simpleName`, none for a class with no name.
    pub kind: Option<String>,
    /// `t.message`.
    pub message: Option<String>,
    /// `t is IllegalStateException`: what `error("…")` throws, the app's own refusal.
    pub illegal_state: bool,
    /// `t.cause`.
    pub cause: Option<Box<Fault>>,
}

/// `Unreachable.isNetwork(failure)`: whether the failure, or one of the five causes under it, is the network's.
#[must_use]
pub fn is_network(failure: &Fault) -> bool {
    let mut at = Some(failure);
    for _ in 0..6 {
        let Some(t) = at else { return false };
        let kind = kotlin::lowercase(t.kind.as_deref().unwrap_or_default());
        let low = format!("{} {kind}", kotlin::lowercase(t.message.as_deref().unwrap_or_default()));
        let network = ["ioexception", "socket", "timeout", "connect", "eof", "ssl"].iter().any(|w| kind.contains(w))
            || LOOKUP.iter().any(|w| low.contains(w))
            || OFFLINE.iter().any(|w| low.contains(w))
            || low.contains("connection reset")
            || low.contains("broken pipe")
            || low.contains("unexpected end of stream");
        if network {
            return true;
        }
        at = t.cause.as_deref();
    }
    false
}

/// `Unreachable.unreadable(service, failure)`: what a failure that is not the network's says.
#[must_use]
pub fn unreadable(service: &str, failure: &Fault) -> String {
    let said = failure
        .message
        .as_deref()
        .filter(|m| !kotlin::is_blank(m))
        .map_or_else(|| failure.kind.clone().unwrap_or_else(|| "null".to_string()), str::to_string);
    format!("The app could not read {service}'s answer: {said}")
}

/// `Unreachable.host(url)`: the host of `url` ([`withheld::host`]), never the rest of it, which may hold a key.
#[must_use]
pub fn host(url: &str) -> String {
    let host = withheld::host(url);
    if kotlin::is_blank(&host) { "the address".to_string() } else { host }
}

/// `Unreachable.of(url, failure)`: the app's own refusal in its words, anything else as a failure to reach the service.
#[must_use]
pub fn of(url: &str, failure: &Fault) -> String {
    match failure.message.as_deref() {
        Some(m) if failure.illegal_state && !kotlin::is_blank(m) => m.to_string(),
        _ => say(url, failure.message.as_deref().or(failure.kind.as_deref()), failure.kind.as_deref()),
    }
}

/// `Unreachable.say(url, message, kind)`: what went wrong reaching `url`, from the error's own message; `kind` is read
/// for what happened, never shown.
#[must_use]
pub fn say(url: &str, message: Option<&str>, kind: Option<&str>) -> String {
    let raw = message.map(kotlin::trim).unwrap_or_default();
    let low = format!("{} {}", kotlin::lowercase(raw), kotlin::lowercase(kind.unwrap_or_default()));
    let name = host(url);
    if LOOKUP.iter().any(|w| low.contains(w)) {
        format!(
            "This device could not look up {name}, so the request never left it. It may be offline for a moment, or a Private DNS, ad blocker or VPN may be blocking it. Check the connection and try again."
        )
    } else if OFFLINE.iter().any(|w| low.contains(w)) {
        format!("Could not connect to {name}: the network did not answer. Check the connection and try again.")
    } else if CLOSED.iter().any(|w| low.contains(w)) {
        format!("{name} closed the connection before it had answered. Try again in a moment.")
    } else {
        format!("Could not reach {name}: {}", if raw.is_empty() { "no answer" } else { raw })
    }
}

/// `NoList`: a service that gave no list of its models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoList {
    /// Its answer's, none where none came.
    pub status: Option<u16>,
    /// What it said, or what went wrong.
    pub message: String,
    /// The failure's class, where no answer came.
    pub kind: Option<String>,
}

/// `Unreachable.keyTried(url, none)`: what trying a key came to where `url` gave no list of its models. Only a key the service
/// itself refused (401, 403, and Google's 400) did not work: any other was not tried.
#[must_use]
pub fn key_tried(url: &str, none: &NoList) -> String {
    if matches!(none.status, Some(400 | 401 | 403)) {
        format!("That key did not work: {}", none.message)
    } else {
        say(url, Some(&none.message), none.kind.as_deref())
    }
}
