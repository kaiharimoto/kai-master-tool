//! `core/ai/course`: a guide someone wrote, studied on its own (R6.4b): the course as it is kept ([`course`]), what the
//! study may open and press ([`browse_guard`]), the chapters read off a contents page and a chapter's text read a part
//! at a time ([`chapters`]), how fast ([`human_pace`]), what comes next ([`study_queue`]), done in parts and tried again
//! ([`study_chunks`]), each step's words ([`course_brief`]), a chapter's page kept whole ([`page_snapshot`]), read
//! closely and searched ([`course_reading`]), its video ([`transcript`]), the replays it links to ([`db_replay`],
//! [`replay_stats`], [`replay_library`]), the course as one page ([`course_export`]) and a course whose deck is gone
//! ([`course_orphans`]). The browser it reads in is asked through [`web_surface`].
//!
//! Parity lanes: `course-guard`, `course-kept`, `course-replays`, `course-study`.

pub mod browse_guard;
pub mod chapters;
#[allow(clippy::module_inception)]
pub mod course;
pub mod course_brief;
pub mod course_export;
pub mod course_orphans;
pub mod course_reading;
pub mod db_replay;
pub mod human_pace;
pub mod page_snapshot;
pub mod replay_library;
pub mod replay_stats;
pub mod study_chunks;
pub mod study_queue;
pub mod transcript;
pub mod web_surface;

use crate::ai::{text_of, units};
use crate::kotlin;

/// `substringBefore(delimiter)`: the whole text when it is not there.
pub(crate) fn before<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.find(delimiter).map_or(text, |at| &text[..at])
}

/// `substringAfter(delimiter)`: the whole text when it is not there.
pub(crate) fn after<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.find(delimiter).map_or(text, |at| &text[at + delimiter.len()..])
}

/// `substringAfter(delimiter, "")`: nothing when it is not there.
pub(crate) fn after_or_empty<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.find(delimiter).map_or("", |at| &text[at + delimiter.len()..])
}

/// `substringAfterLast(delimiter)`: the whole text when it is not there.
pub(crate) fn after_last<'a>(text: &'a str, delimiter: &str) -> &'a str {
    text.rfind(delimiter).map_or(text, |at| &text[at + delimiter.len()..])
}

/// `removePrefix("www.")`.
pub(crate) fn no_www(text: &str) -> &str {
    text.strip_prefix("www.").unwrap_or(text)
}

/// `startsWith(prefix, ignoreCase = true)`, for a prefix of plain ASCII.
pub(crate) fn starts_ignoring_case(text: &str, prefix: &str) -> bool {
    let t = units(text);
    let p = units(prefix);
    t.len() >= p.len() && kotlin::equals_ignore_case(&text_of(&t[..p.len()]), prefix)
}

/// Every unit that is not a letter or a digit a space, in lower case: how names and words are compared.
pub(crate) fn spaced(text: &str) -> String {
    let mapped: Vec<u16> = units(&kotlin::lowercase(text))
        .into_iter()
        .map(|u| if kotlin::is_letter_or_digit(u) { u } else { u16::from(b' ') })
        .collect();
    text_of(&mapped)
}

/// The words of [`spaced`].
pub(crate) fn words_of(text: &str) -> Vec<String> {
    kotlin::split(&spaced(text), ' ').filter(|w| !kotlin::is_blank(w)).map(str::to_string).collect()
}

/// `"s"` but for one.
pub(crate) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
