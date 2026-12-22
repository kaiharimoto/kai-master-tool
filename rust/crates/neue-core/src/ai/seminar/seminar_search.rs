//! `core/ai/seminar/SeminarSearch.kt`: seminars looked through for Ai ([`search`]), and a moment of one as a source
//! ([`source`], [`parse`], `SeminarSource`): `seminar:<id>@mm:ss`.
//!
//! Parity lane: `seminars`.

use super::seminar::Seminar;
use super::seminar_timeline::{lines, moment};
use crate::kotlin;

/// `SeminarSearch.Hit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Which seminar.
    pub seminar: String,
    /// Its deck.
    pub deck: String,
    /// When.
    pub at: i64,
    /// The line.
    pub text: String,
    /// How many of the asked words it has, speech above an action.
    pub score: usize,
}

impl Hit {
    /// `source`.
    #[must_use]
    pub fn source(&self) -> String {
        source(&self.seminar, self.at)
    }
}

/// `SeminarSearch.MOST`.
pub const MOST: usize = 40;

/// `SeminarSearch.search(seminars, query, most)`.
#[must_use]
pub fn search(seminars: &[Seminar], query: &str, most: usize) -> Vec<Hit> {
    let asked = words(query);
    if asked.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Hit> = Vec::new();
    for s in seminars {
        for line in lines(s, 0, i64::MAX) {
            let have = words(&line.text);
            let n = asked.iter().filter(|w| have.iter().any(|h| h.starts_with(w.as_str()))).count();
            if n > 0 {
                let score = n * 2 + usize::from(line.text.contains(" You: "));
                out.push(Hit { seminar: s.id.clone(), deck: s.deck.clone(), at: line.at, text: line.text, score });
            }
        }
    }
    out.sort_by(|a, b| {
        b.score.cmp(&a.score).then_with(|| kotlin::compare(&a.seminar, &b.seminar)).then(a.at.cmp(&b.at))
    });
    out.truncate(most);
    out
}

/// `SeminarSearch.words(text)`: lowercase words of letters and digits, each once.
#[must_use]
pub fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let units = crate::ai::units(text);
    for word in units.split(|u| !kotlin::is_letter_or_digit(*u)).filter(|w| !w.is_empty()) {
        let lower: Vec<u16> = word.iter().map(|u| kotlin::lowercase_char(*u)).collect();
        let word = crate::ai::text_of(&lower);
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// `SeminarSource.PREFIX`.
pub const PREFIX: &str = "seminar:";

/// `SeminarSource.of(id, ms)`.
#[must_use]
pub fn source(id: &str, ms: i64) -> String {
    format!("{PREFIX}{id}@{}", moment(ms))
}

/// `SeminarSource.parse(source)`: the seminar and the moment (ms) a source names; none when it is not one.
#[must_use]
pub fn parse(source: &str) -> Option<(String, i64)> {
    let rest = source.strip_prefix(PREFIX)?;
    let at = rest.rfind('@').filter(|at| *at > 0)?;
    let parts = kotlin::split(&rest[at + 1..], ':').map(kotlin::to_long_or_null).collect::<Option<Vec<i64>>>()?;
    let seconds = match parts[..] {
        [m, s] => m.wrapping_mul(60).wrapping_add(s),
        [h, m, s] => h.wrapping_mul(3600).wrapping_add(m.wrapping_mul(60)).wrapping_add(s),
        _ => return None,
    };
    Some((rest[..at].to_string(), seconds.wrapping_mul(1000)))
}
