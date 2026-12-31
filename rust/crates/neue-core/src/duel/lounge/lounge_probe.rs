//! `core/duel/lounge/LoungeProbe.kt`: whether the address friends open reaches this computer's Lounge: the check's own
//! address, the door's answer to it, and what came back read into what to do about it.
//!
//! Parity lane: `lounge-gate`.

use crate::ai::take;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::update::release_track::DesktopOs;

/// `PATH`: the door's answer to a check: no passcode asked, nothing about the Lounge told.
pub const PATH: &str = "/api/ping";

/// `Verdict`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// `OK`.
    Ok,
    /// `WARN`.
    Warn,
    /// `FAIL`.
    Fail,
}

impl Verdict {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

/// `Probe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// `verdict`.
    pub verdict: Verdict,
    /// `words`.
    pub words: String,
}

/// `url(address, nonce)`: the check's address for what kai typed, or none when there is none to check.
#[must_use]
pub fn url(address: &str, nonce: &str) -> Option<String> {
    let a = kotlin::trim(address);
    let (scheme, rest) = a.split_once("://").unwrap_or(("https", a));
    let host = rest.split(['/', '?']).next().filter(|h| !h.is_empty())?;
    Some(format!("{scheme}://{host}{PATH}?n={nonce}"))
}

fn quote(s: &str) -> String {
    let keeps = |c: &char| {
        let mut unit = [0; 2];
        matches!(c.encode_utf16(&mut unit), [u] if kotlin::is_letter_or_digit(*u) || *u == u16::from(b'-'))
    };
    format!("\"{}\"", s.chars().filter(keeps).collect::<String>())
}

/// `answer(nonce, door)`: the door's body: the nonce back, and which door it is.
#[must_use]
pub fn answer(nonce: &str, door: &str) -> String {
    format!(r#"{{"lounge":1,"n":{},"door":{}}}"#, quote(&take(nonce, 64)), quote(door))
}

/// What a check came to: `status` and `body` of the answer, or `error` when there was none.
#[derive(Debug, Clone, Copy, Default)]
pub struct Came<'a> {
    /// `status`.
    pub status: Option<i32>,
    /// `body`.
    pub body: Option<&'a str>,
    /// `error`.
    pub error: Option<&'a str>,
}

/// What was asked: the nonce sent, this computer's open door and its port, and what friends open.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked<'a> {
    /// `nonce`.
    pub nonce: &'a str,
    /// `door`.
    pub door: Option<&'a str>,
    /// `port`.
    pub port: i32,
    /// `address`.
    pub address: &'a str,
}

fn unreached(error: &str, address: &str) -> String {
    let e = kotlin::lowercase(error);
    let says = |words: &[&str]| words.iter().any(|w| e.contains(w));
    if says(&[
        "unknownhost",
        "unresolved",
        "name or service not known",
        "nodename",
        "no such host",
        "could not resolve",
    ]) {
        format!(
            "{address} does not resolve yet. Check that its domain's nameservers are Cloudflare's (it can take a few hours) and that the tunnel has a published application route for it (the tunnel's Routes tab)."
        )
    } else if says(&["certificate", "ssl", "tls", "handshake"]) {
        format!(
            "{address} has no certificate yet. Cloudflare issues one a few minutes after the hostname is added: try again shortly."
        )
    } else if says(&["timed out", "timeout"]) {
        format!(
            "Nothing answered at {address} in time. Is the tunnel connected (Settings \u{203a} Sharing & integrations \u{203a} Lounge hosting)?"
        )
    } else if says(&["refused", "connect"]) {
        format!(
            "{address} refused the connection. Check the address is the one the tunnel's published application route names."
        )
    } else {
        format!("{address} could not be reached: {error}")
    }
}

/// A key's text; one that is no single value is read as none, where Kotlin throws.
fn text<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    o.get(key).filter(|e| **e != Element::Null).and_then(Element::content)
}

/// `read(…)`: what the check came to, in words.
#[must_use]
pub fn read(came: &Came<'_>, asked: &Asked<'_>) -> Probe {
    let (address, port) = (asked.address, asked.port);
    let said = |verdict, words: String| Probe { verdict, words };
    let fail = |words: String| Probe { verdict: Verdict::Fail, words };
    if let Some(error) = came.error {
        return fail(unreached(error, address));
    }
    let body = came.body.unwrap_or_default();
    let Some(status) = came.status else { return fail(format!("{address} gave no answer.")) };
    if status == 530 || body.contains("1033") {
        return fail(format!(
            "Cloudflare knows {address}, but the tunnel is not connected. Open the Lounge with the tunnel on, and check its token."
        ));
    }
    let lower = kotlin::lowercase(body);
    match status {
        502 | 504 => fail(format!(
            "The tunnel is up but finds nothing at its service. In Cloudflare, the tunnel's Routes \u{203a} Published application should have the Service URL http://localhost:{port}."
        )),
        403 if lower.contains("cloudflare access") || lower.contains("cf-access") => said(
            Verdict::Warn,
            format!(
                "Cloudflare Access stands in front of {address}: this check cannot sign in, but friends on its list can."
            ),
        ),
        300..=399 => said(
            Verdict::Warn,
            format!(
                "{address} sends visitors elsewhere ({status}). If it is Cloudflare Access's sign-in, that is expected; otherwise check the tunnel's published application route."
            ),
        ),
        200 => {
            let answered = json::parse_strict(body).ok();
            let o = answered.as_ref().and_then(Element::as_object).filter(|o| text(o, "lounge") == Some("1"));
            let Some(o) = o else {
                return fail(format!(
                    "Something answers at {address}, but not a Lounge. Check the published application route's Service URL is http://localhost:{port}."
                ));
            };
            if text(o, "n") != Some(asked.nonce) {
                fail(format!("A Lounge answers at {address}, but not to this check (a cache in between?). Try again."))
            } else if asked.door.is_some() && text(o, "door") != asked.door {
                fail(format!(
                    "Another computer's Lounge answers at {address}. The tunnel's token may be that computer's."
                ))
            } else {
                said(Verdict::Ok, format!("Friends can reach this Lounge at {address}."))
            }
        }
        404 => fail(format!(
            "Something answers at {address}, but not the Lounge (404). Check the published application route's Service URL is http://localhost:{port}."
        )),
        429 => said(
            Verdict::Warn,
            "The Lounge answered, but asks this check to wait: it has been asked many times. Try again in a minute."
                .to_string(),
        ),
        _ => fail(format!("{address} answered {status}.")),
    }
}

/// `installLine(os)`: how to install `cloudflared`, the line to paste in a terminal; none off a computer.
#[must_use]
pub fn install_line(os: DesktopOs) -> Option<&'static str> {
    match os {
        DesktopOs::Windows => Some("winget install --id Cloudflare.cloudflared"),
        DesktopOs::Mac => Some("brew install cloudflared"),
        DesktopOs::Linux => Some(
            "curl -L -o cloudflared.deb https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64.deb && sudo dpkg -i cloudflared.deb",
        ),
        DesktopOs::Android => None,
    }
}
