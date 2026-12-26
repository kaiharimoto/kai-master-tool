//! `core/ai/wire/ProviderTrouble.kt`: a provider's bad moment, in words a person can act on, whichever wire it came over (B1171
//! to B1175).
//!
//! Parity lane: `ai-wire`.

use std::sync::LazyLock;

use crate::ai::take;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `BROKE_BEFORE`: the line closed, or its answer ended, with no word of it said: asked again, nothing is said twice.
pub const BROKE_BEFORE: &str = "The connection broke off before the answer began. Try again in a moment.";
/// `BROKE_AFTER`: the same with some of it said, which is kept.
pub const BROKE_AFTER: &str =
    "The connection broke off before the answer was whole. Say \u{201c}go on\u{201d} for the rest.";
/// `NOTHING`: an answer that is whole and holds nothing at all.
pub const NOTHING: &str = "The model answered with nothing. Ask again, or say it another way.";
/// `REFUSED`: what a refusal with no words of its own says.
pub const REFUSED: &str = "I can't help with that one.";
/// `TOO_LONG`: what stands after a provider's own words for a conversation it cannot read whole.
pub const TOO_LONG: &str = "This conversation is longer than the model can read. Open Context and press \u{201c}Start fresh with a summary\u{201d} to go on with a short version of it.";
/// `PATIENCE`: the longest wait a provider may ask for, in seconds, that is waited rather than said.
pub const PATIENCE: i64 = 60;

const WORDS: usize = 200;

fn word(e: Option<&Element>) -> Option<&str> {
    match e {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// `said(body)`: what an error's body says: its message where it is JSON, a page's title where it is a page of the web, else its
/// beginning.
#[must_use]
pub fn said(body: &str) -> Option<String> {
    let read = json::parse_strict(body).ok();
    let top = match &read {
        Some(Element::Array(items)) if !items.is_empty() => items.first(),
        read => read.as_ref(),
    }
    .and_then(Element::as_object);
    let told = top.and_then(|top| match top.get("error") {
        Some(Element::Object(e)) => word(e.get("message")),
        Some(e @ Element::Primitive { .. }) => word(Some(e)),
        Some(Element::Null) => None,
        _ => word(top.get("message")),
    });
    if let Some(told) = told {
        return Some(told.to_string());
    }
    if kotlin::trim(body).starts_with('<') {
        let title = body.split_once("<title>").and_then(|(_, after)| Some(after.split_once("</title>")?.0));
        return title.map(|title| take(kotlin::trim(title), WORDS)).filter(|title| !title.is_empty());
    }
    Some(take(body, WORDS)).filter(|said| !kotlin::is_blank(said))
}

/// `worded(before, status, said)`: `before`, which names the status, the provider's words, and what to do about it.
#[must_use]
pub fn worded(before: &str, status: i32, said: Option<&str>) -> String {
    let all = said.map_or_else(|| before.to_string(), |said| format!("{before}: {said}"));
    let advice = match status {
        429 => {
            "The provider is busy, or this key has reached its limit: wait a little and try again, or look at its plan with the provider."
        }
        500.. => "The provider cannot answer just now: try again in a few minutes.",
        _ => return all,
    };
    format!("{}. {advice}", all.trim_end_matches(['.', ' ']))
}

/// `ofTheKey(status, said)`: whether a failure is the key's: 401 and 403, and the 400 Google answers a key it does not know.
#[must_use]
pub fn of_the_key(status: i32, said: Option<&str>) -> bool {
    matches!(status, 401 | 403)
        || (status == 400 && said.is_some_and(|said| kotlin::lowercase(said).contains("api key not valid")))
}

/// `passing(error)`: the status an error told in the middle of a stream would have had at the start, where it is one that passes: a
/// busy or broken moment, by its code or its kind. None for every other.
#[must_use]
pub fn passing(error: &Object) -> Option<i32> {
    let code = word(error.get("code")).unwrap_or_default();
    if let Some(code) = kotlin::to_int_or_null(code) {
        return Some(code).filter(|code| *code == 429 || *code >= 500);
    }
    let kind = kotlin::lowercase(&format!("{code} {}", word(error.get("type")).unwrap_or_default()));
    if kind.contains("rate_limit") {
        Some(429)
    } else {
        ["overloaded", "server_error", "unavailable"].iter().any(|word| kind.contains(word)).then_some(503)
    }
}

static STATUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)\\b(?:API Error|status)[: (]{1,3}([45][0-9]{2})\\b", false));

/// `ofAProgram(message)`: what a plan's command-line app says when its provider failed it, in words, and whether that passes
/// (B1177): Claude Code's "API Error: 529 {\u{2026}}", Codex's "unexpected status 503" and "last status: 429".
#[must_use]
pub fn of_a_program(message: &str) -> (String, bool) {
    let Some(found) = STATUS.find(message) else {
        return (message.to_string(), kotlin::lowercase(message).contains("stream disconnected"));
    };
    let status = kotlin::to_int_or_null(found.group(1)).unwrap_or(0);
    let end = message.char_indices().nth(found.end).map_or(message.len(), |(at, _)| at);
    let (up_to, after) = message.split_at(end);
    let after = after.trim_start_matches([':', ' ', ')']);
    let words = match after.rfind('}') {
        Some(end) if after.starts_with('{') => {
            said(&after[..=end]).map_or_else(|| up_to.to_string(), |said| format!("{up_to}: {said}"))
        }
        _ => message.to_string(),
    };
    (worded(&words, status, None), status == 429 || status >= 500)
}

/// `after(header)`: `Retry-After` in whole seconds, or none for none, for a date and for anything else.
#[must_use]
pub fn after(header: Option<&str>) -> Option<i64> {
    let header = header.map(kotlin::trim)?;
    let number = !header.is_empty() && header.len() < 10 && header.chars().all(|c| c.is_ascii_digit() || c == '.');
    header.parse::<f64>().ok().filter(|_| number)?;
    let (whole, part) = header.split_once('.').unwrap_or((header, ""));
    let more = i64::from(part.contains(|c| c != '0'));
    Some(whole.parse().unwrap_or(0) + more)
}

/// `asks(seconds)`: what a wait longer than [`PATIENCE`] adds to the failure.
#[must_use]
pub fn asks(seconds: i64) -> String {
    let time = if seconds < 120 {
        format!("{seconds} seconds.")
    } else if seconds < 7_200 {
        format!("about {} minutes.", (seconds + 30) / 60)
    } else {
        format!("about {} hours.", (seconds + 1_800) / 3_600)
    };
    format!("It asks to wait {time}")
}
