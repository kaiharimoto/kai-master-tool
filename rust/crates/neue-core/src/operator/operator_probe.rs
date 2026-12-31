//! `core/operator/OperatorProbe.kt`: Settings' Test: this computer knocks on its own public address with a number only it
//! knows, and what came back is read into what to do about it.
//!
//! Parity lane: `operator-door`.

use super::operator_door::host;
use crate::duel::lounge::lounge_probe::{Probe, Verdict};
use crate::kotlin;

/// `PATH`.
pub const PATH: &str = "/probe-neue-desk";
/// `CLOSED`: the door's answer while it is off.
pub const CLOSED: &str = "door-closed";

/// `url(hostname, nonce)`.
#[must_use]
pub fn url(hostname: &str, nonce: &str) -> Option<String> {
    host(hostname).map(|h| format!("https://{h}{PATH}?n={nonce}"))
}

/// `answer(nonce)`.
#[must_use]
pub fn answer(nonce: &str) -> String {
    format!("neue-desk:{nonce}")
}

/// `unnamed(words, hostname)`: a check's words for the app's log, which may be sent to somebody: the person's own `hostname` is
/// not in them.
#[must_use]
pub fn unnamed(words: &str, hostname: &str) -> String {
    let typed = Some(kotlin::trim(hostname).to_string()).filter(|typed| !typed.is_empty());
    host(hostname).into_iter().chain(typed).fold(words.to_string(), |words, at| words.replace(&at, "your hostname"))
}

/// `read(status, body, error, nonce, hostname, port)`.
#[must_use]
pub fn read(
    status: Option<i32>,
    body: Option<&str>,
    error: Option<&str>,
    nonce: &str,
    hostname: &str,
    port: i32,
) -> Probe {
    let at = host(hostname).unwrap_or_else(|| hostname.to_string());
    let route = format!(
        "In Cloudflare, Networking › Tunnels › your tunnel › Routes › Add route › Published application: {at}, Service URL http://localhost:{port}."
    );
    let body = body.map(kotlin::trim);
    let (verdict, words) = match status {
        None => (
            Verdict::Fail,
            format!(
                "{at} did not answer ({}). Check the hostname is in your Cloudflare zone and the tunnel runs. {route}",
                error.unwrap_or("no answer")
            ),
        ),
        Some(200) if body == Some(answer(nonce).as_str()) => (
            Verdict::Ok,
            format!(
                "Claude can reach this desk at https://{at}/mcp. Add it in claude.ai › Customize › Connectors with the header Authorization: Bearer <token>."
            ),
        ),
        Some(403) if body == Some(CLOSED) => {
            (Verdict::Warn, "The tunnel reaches this desk, but its door is off: turn on Through your door.".to_string())
        }
        Some(200) => (Verdict::Fail, format!("Something else answered at {at}, not this desk. {route}")),
        Some(404) => {
            (Verdict::Fail, format!("Cloudflare answered, but {at} points somewhere that has no desk. {route}"))
        }
        Some(s @ (502 | 530 | 1033)) => (
            Verdict::Fail,
            format!(
                "Cloudflare reached no tunnel for {at} ({s}): is cloudflared running with the token from Settings › Sharing & integrations › Lounge hosting? {route}"
            ),
        ),
        Some(s @ 300..=399) => (
            Verdict::Warn,
            format!(
                "{at} sends visitors elsewhere ({s}): is Cloudflare Access in front of it? Claude cannot sign in there."
            ),
        ),
        Some(429) => {
            (Verdict::Warn, "The desk answered, but asks this check to wait. Try again in a minute.".to_string())
        }
        Some(s) => (Verdict::Fail, format!("{at} answered {s}. {route}")),
    };
    Probe { verdict, words }
}
