//! `core/ai/course/StudyChunks.kt`: a study done in parts, each saved before the next begins ([`parts`],
//! [`consolidate_parts`], [`distil_parts`]), and what a step that failed does: wait and try again, or wait for the
//! person (`StudyRetry`, [`kind`]).
//!
//! `Play.Kind`'s words are the playbook's (R6.4a), borrowed here as [`KINDS`].
//!
//! Parity lane: `course-study`.

use std::sync::LazyLock;

use super::after;
use super::course::{ChapterState, Course};
use super::course_reading::sections;
use crate::ai::{compaction, take};
use crate::kotlin::{self, regex::Regex};

/// `StudyChunks.WORDS`: the words a part holds, about.
pub const WORDS: usize = 3_000;
/// `StudyChunks.DISTIL_CHAPTERS`.
pub const DISTIL_CHAPTERS: usize = 6;
/// `StudyChunks.DISTIL_REPLAYS`.
pub const DISTIL_REPLAYS: usize = 12;
/// `StudyChunks.WHOLE`: the last part: everything at once, tied together.
pub const WHOLE: &str = "whole";
/// `Play.Kind.entries`' words, borrowed from the playbook.
const KINDS: [&str; 6] = ["line", "decision", "card", "matchup", "principle", "ruling"];

/// `StudyChunks.Part`: sections `first` to `last` of `of`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// The first section.
    pub first: i32,
    /// The last.
    pub last: i32,
    /// How many there are.
    pub of: i32,
}

impl Part {
    /// `label`.
    #[must_use]
    pub fn label(&self) -> String {
        if self.first == self.last {
            format!("\u{a7}{} of {}", self.first, self.of)
        } else {
            format!("\u{a7}{}\u{2013}\u{a7}{} of {}", self.first, self.last, self.of)
        }
    }
}

/// `StudyChunks.parts(text, words)`: the sections in parts of about `words` words, each at least one section.
#[must_use]
pub fn parts(text: &str, words: usize) -> Vec<Part> {
    let all = sections(text);
    let of = i32::try_from(all.len()).unwrap_or(i32::MAX);
    let mut out = Vec::new();
    let Some(mut first) = all.first().map(|s| s.n) else { return out };
    let mut count = 0;
    for (i, s) in all.iter().enumerate() {
        count += s.words();
        let next = all.get(i + 1);
        if count >= words || next.is_none() {
            out.push(Part { first, last: s.n, of });
            count = 0;
            if let Some(next) = next {
                first = next.n;
            }
        }
    }
    out
}

/// `StudyChunks.next(text, through)`: the part after section `through`; none when every part is noted.
#[must_use]
pub fn next(text: &str, through: i32) -> Option<Part> {
    parts(text, WORDS).into_iter().find(|p| p.last > through)
}

/// `StudyChunks.setBack(notes, mark)`: the notes set back to UTF-16 unit `mark`: what the part going when it stopped had
/// not finished goes.
#[must_use]
pub fn set_back(notes: &str, mark: i32) -> String {
    match usize::try_from(mark) {
        Ok(mark) if mark < kotlin::length(notes) => {
            let cut = take(notes, mark);
            let kept = kotlin::trim_end(&cut);
            if kept.is_empty() { String::new() } else { format!("{kept}\n") }
        }
        _ => notes.to_string(),
    }
}

/// `StudyChunks.consolidateParts`: the playbook a kind at a time, then whole.
#[must_use]
pub fn consolidate_parts() -> Vec<&'static str> {
    KINDS.into_iter().chain([WHOLE]).collect()
}

/// `StudyChunks.nextConsolidate(course)`.
#[must_use]
pub fn next_consolidate(course: &Course) -> Option<&'static str> {
    consolidate_parts().into_iter().find(|p| !course.consolidate_done.iter().any(|d| d == p))
}

/// `StudyChunks.distilParts(course)`: its noted chapters a few at a time, its replays, then whole; the exam's replays
/// never.
#[must_use]
pub fn distil_parts(course: &Course) -> Vec<String> {
    let mut chapters: Vec<i32> =
        course.chapters.iter().filter(|c| c.state == ChapterState::Noted).map(|c| c.n).collect();
    chapters.sort_unstable();
    let mut replays: Vec<i32> =
        course.replays.iter().filter(|r| r.state == ChapterState::Noted && !r.exam).map(|r| r.n).collect();
    replays.sort_unstable();
    let named = |kind: &str, ns: &[i32]| format!("{kind}:{}-{}", ns[0], ns[ns.len() - 1]);
    let mut out: Vec<String> = chapters.chunks(DISTIL_CHAPTERS).map(|ns| named("ch", ns)).collect();
    out.extend(replays.chunks(DISTIL_REPLAYS).map(|ns| named("replays", ns)));
    out.push(WHOLE.to_string());
    out
}

/// `StudyChunks.nextDistil(course)`.
#[must_use]
pub fn next_distil(course: &Course) -> Option<String> {
    distil_parts(course).into_iter().find(|p| !course.distil_done.contains(p))
}

/// `StudyChunks.range(part)`: a distil part's kind and numbers, first to last; none for [`WHOLE`].
#[must_use]
pub fn range(part: &str) -> Option<(String, i32, i32)> {
    let kind = part.find(':').map(|at| &part[..at]).filter(|k| !k.is_empty())?;
    let ns: Vec<i32> = after(part, ":").split('-').filter_map(kotlin::to_int_or_null).collect();
    match ns[..] {
        [a, b] => Some((kind.to_string(), a, b)),
        _ => None,
    }
}

/// `StudyChunks.words(part)`: a part of the playbook or the guide, in words, for the person.
#[must_use]
pub fn words(part: &str) -> String {
    if part == WHOLE {
        return "as a whole".to_string();
    }
    match range(part) {
        Some((kind, a, b)) => {
            let what = if kind == "ch" { "chapters" } else { "replays" };
            if a == b { format!("{what} {a}") } else { format!("{what} {a}\u{2013}{b}") }
        }
        None => format!("its {part}s"),
    }
}

/// `StudyRetry.Kind`: what a step that failed does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryKind {
    /// `WAIT`: a limit or a stumble, tried again with no end.
    Wait,
    /// `RETRY`: not known, tried again [`TRIES`] times.
    Retry,
    /// `BLOCK`: only the person can fix it.
    Block,
}

/// `StudyRetry.TRIES`.
pub const TRIES: i32 = 4;
/// `StudyRetry.LONGEST_MS`: an hour.
pub const LONGEST_MS: i64 = 60 * 60_000;
/// `StudyRetry.LOGGED_OUT`: what a step fails with when a page asks to log in again.
pub const LOGGED_OUT: &str = "The course asked to log in again";

const NO_BROWSER: [&str; 5] = [
    "the browser closed as it started",
    "the browser did not start",
    "the browser did not open in time",
    "no chrome",
    "no chrome or edge",
];

const NET_ERROR: &str = "net::err_";

/// Chrome's words for this computer being offline, not one site being down.
const OFFLINE: [&str; 4] = [
    "net::err_internet_disconnected",
    "net::err_network_changed",
    "net::err_network_access_denied",
    "net::err_proxy_connection_failed",
];

const BLOCKS: [&str; 14] = [
    "credit balance",
    "billing",
    "payment required",
    "insufficient_quota",
    "insufficient quota",
    "api key",
    "did not accept the key",
    "cannot use",
    "no connection set up",
    "unauthorized",
    "authentication",
    "not logged in",
    "please log in",
    "/login",
];

const WAITS: [&str; 27] = [
    "rate limit",
    "rate-limit",
    "rate_limit",
    "usage limit",
    "limit reached",
    "hit your limit",
    "limit will reset",
    "resets",
    "overloaded",
    "too many requests",
    "try again",
    "temporarily",
    "unavailable",
    "capacity",
    "busy",
    "timeout",
    "timed out",
    "connection",
    "network",
    "unreachable",
    "could not reach",
    "stumbled",
    "stopped without an answer",
    "socket",
    "reset by peer",
    "broken pipe",
    "did not answer",
];

/// An HTTP status of a busy or broken moment, standing alone.
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?<![\d.,])(?:429|50[0-4]|529)(?![\d.,]|\s*(?:tokens|characters|chars|words|ms))", false)
});

/// `StudyRetry.offline(message)`: whether it says this computer is offline.
#[must_use]
pub fn offline(message: &str) -> bool {
    let m = kotlin::lowercase(message);
    OFFLINE.iter().any(|w| m.contains(w))
}

/// `StudyRetry.kind(message, auth, retryable)`: what to do about a step that failed with `message`.
#[must_use]
pub fn kind(message: &str, auth: bool, retryable: bool) -> RetryKind {
    if auth {
        return RetryKind::Block;
    }
    let m = kotlin::lowercase(message);
    let any = |words: &[&str]| words.iter().any(|w| m.contains(w));
    if m.contains(&kotlin::lowercase(LOGGED_OUT)) || any(&NO_BROWSER) {
        RetryKind::Block
    } else if m.contains(NET_ERROR) {
        // Before the words below: a page that did not load names its address, which may hold "/login".
        RetryKind::Wait
    } else if compaction::overflowed(message) {
        RetryKind::Retry
    } else if any(&BLOCKS) {
        RetryKind::Block
    } else if retryable || any(&WAITS) || CODE.contains_match_in(&m) {
        RetryKind::Wait
    } else {
        RetryKind::Retry
    }
}

/// `StudyRetry.waitMs(tries)`: the wait before try `tries` (from 1): a minute, then doubling, never past an hour.
#[must_use]
pub fn wait_ms(tries: i32) -> i64 {
    (60_000_i64 << tries.wrapping_sub(1).clamp(0, 10)).min(LONGEST_MS)
}

/// `StudyRetry.givesUp(kind, tries)`: whether it waits for the person rather than trying again.
#[must_use]
pub fn gives_up(kind: RetryKind, tries: i32) -> bool {
    kind == RetryKind::Block || (kind == RetryKind::Retry && tries > TRIES)
}

/// `StudyRetry.unitGivesUp(kind, tries, message)`: whether a step about one chapter's page or one replay is passed over
/// for now; never while this computer is offline.
#[must_use]
pub fn unit_gives_up(kind: RetryKind, tries: i32, message: &str) -> bool {
    kind != RetryKind::Block && tries > TRIES && !offline(message)
}

/// `StudyRetry.note(why, minutes)`: what the person reads while it waits.
#[must_use]
pub fn note(why: &str, minutes: i64) -> String {
    let when = if minutes <= 1 {
        "a minute".to_string()
    } else if minutes < 60 {
        format!("{minutes} minutes")
    } else {
        "an hour".to_string()
    };
    format!("Stopped: {}. It goes on by itself from where it stopped in {when}.", take(kotlin::trim(why), 200))
}
