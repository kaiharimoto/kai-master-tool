//! `core/ai/swarm/keep/SeminarCite.kt`: a draft that rests on the person's seminar cites it, `seminar:<id>@mm:ss` with the words
//! it rests on, and code finds each there. Ai's reading of a seminar is Ai's, never the person's own words.
//!
//! Parity lane: `swarm-keep`.

use std::sync::LazyLock;

use super::draft::{self, Draft};
use super::keep_gates::{G11, Refusal};
use crate::ai::brain::brain_items::{PERSON, source_of};
use crate::ai::playbook::playbook::Play;
use crate::ai::seminar::seminar::Seminar;
use crate::ai::seminar::seminar_timeline::moment;
use crate::ai::take;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `SeminarCite.PREFIX`.
pub const PREFIX: &str = "seminar:";
/// `SeminarCite.SEMINAR_READ`: the unit kind that reads a seminar.
pub const SEMINAR_READ: &str = "seminar-read";
/// `SeminarCite.MIN_WORDS`: the fewest words a quote holds: shorter, it could be found anywhere.
pub const MIN_WORDS: usize = 4;
const SLACK: i64 = 1_000;

/// `SeminarCite.Cite`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cite {
    /// The seminar's id.
    pub seminar: String,
    /// The moment on its clock.
    pub at: i64,
    /// The words it rests on.
    pub quote: String,
}

/// `SeminarCite.parse(ref, quote)`: none when it is no seminar's.
#[must_use]
pub fn parse(reference: &str, quote: &str) -> Option<Cite> {
    let rest = kotlin::trim(reference).strip_prefix(PREFIX)?;
    let (id, moment) = rest.split_once('@').unwrap_or((rest, ""));
    let id = kotlin::trim(id);
    let parts: Vec<i64> =
        kotlin::split(kotlin::trim(moment), ':').map(kotlin::to_long_or_null).collect::<Option<_>>()?;
    if id.is_empty() || !(2..=3).contains(&parts.len()) {
        return None;
    }
    let seconds = parts.iter().fold(0_i64, |all, p| all.wrapping_mul(60).wrapping_add(*p));
    Some(Cite { seminar: id.to_string(), at: seconds.wrapping_mul(1000), quote: kotlin::trim(quote).to_string() })
}

/// Text as words: lower case, every run of what is no letter or number one break.
fn words(text: &str) -> Vec<String> {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^\\p{L}\\p{N}]+", false));
    let mut out = BREAK.split(&kotlin::lowercase(text));
    out.retain(|w| !w.is_empty());
    out
}

/// `SeminarCite.saidIn(quote, said)`: whether the quote's words stand together there, whole.
#[must_use]
pub fn said_in(quote: &[String], said: &str) -> bool {
    !quote.is_empty() && words(said).windows(quote.len()).any(|w| w == quote)
}

/// `SeminarCite.refusal(c, s, minWords)`: why a citation is not found in the seminar.
#[must_use]
pub fn refusal(c: &Cite, s: Option<&Seminar>, min_words: usize) -> Option<String> {
    let Some(s) = s else { return Some(format!("no seminar {}", c.seminar)) };
    let at = moment(c.at);
    if kotlin::is_blank(&c.quote) {
        return Some(format!("it cites {PREFIX}{}@{at} without the words it rests on", c.seminar));
    }
    let quote = words(&c.quote);
    let spans = |from: i64, to: i64| (from.wrapping_sub(SLACK)..=to.wrapping_add(SLACK)).contains(&c.at);
    let said: Vec<&str> = s.speech.iter().filter(|x| spans(x.from, x.to)).map(|x| x.text.as_str()).collect();
    let near = |t: i64| t.wrapping_sub(c.at).wrapping_abs() <= SLACK;
    let done: Vec<&str> = s.events.iter().filter(|e| near(e.at)).map(|e| e.words.as_str()).collect();
    if said.is_empty() && done.is_empty() {
        return Some(format!("nothing was said or done at {at} in {}", c.seminar));
    }
    // An event's words are the app's own, short and whole, so quoted whole; speech by so many words or more.
    if done.iter().any(|w| words(w) == quote) {
        return None;
    }
    let shown = take(&c.quote, 60);
    if quote.len() < min_words {
        return Some(format!("“{shown}” is too short to show what was said: quote {MIN_WORDS} words or more"));
    }
    (!said.iter().any(|x| said_in(&quote, x))).then(|| format!("“{shown}” is not what was said at {at}"))
}

/// `SeminarCite.judge(draft, seminars)`: G11.
#[must_use]
pub fn judge<'a>(draft: &Draft, seminars: &dyn Fn(&str) -> Option<&'a Seminar>) -> Vec<Refusal> {
    let mut out = Vec::new();
    let mut refuse = |op: &str, words: String| out.push(Refusal::of(G11, op, words));
    for op in &draft.ops {
        let Some(p) = draft::play(Some(&op.after)) else { continue };
        for s in p.sources.iter().filter(|s| kotlin::trim(&s.ref_).starts_with(PREFIX)) {
            if parse(&s.ref_, &s.note).is_none() {
                let shown = take(&s.ref_, 60);
                refuse(&op.id, format!("{}: “{shown}” is not a seminar citation ({PREFIX}<id>@mm:ss)", op.id));
            }
        }
        let cites: Vec<Cite> = p.sources.iter().filter_map(|s| parse(&s.ref_, &s.note)).collect();
        for why in cites.iter().filter_map(|c| refusal(c, seminars(&c.seminar), MIN_WORDS)) {
            refuse(&op.id, format!("{}: {why}", op.id));
        }
        if draft.unit_kind == SEMINAR_READ {
            if cites.is_empty() {
                refuse(&op.id, format!("{}: a reading of the seminar cites it, with the words it rests on", op.id));
            }
            if source_of(&p) == PERSON {
                refuse(&op.id, format!("{}: Ai's reading of the seminar is Ai's, never the person's own words", op.id));
            }
        }
    }
    out
}

/// `SeminarCite.stale(book, s)`: the kept entries whose quotes are no longer in the seminar, transcribed again: marked for a
/// re-read, never rewritten.
#[must_use]
pub fn stale<'a>(book: &'a [Play], s: &Seminar) -> Vec<&'a str> {
    let gone = |p: &&Play| {
        let cites = p.sources.iter().filter_map(|x| parse(&x.ref_, &x.note));
        cites.into_iter().any(|c| c.seminar == s.id && refusal(&c, Some(s), 1).is_some())
    };
    book.iter().filter(gone).map(|p| p.id.as_str()).collect()
}
