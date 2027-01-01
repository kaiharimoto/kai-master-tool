//! `core/duel/coach/Review.kt`'s `MisplayRate` and `MarkCount`: misplays by month and by review, of the decisions judged and
//! of no others.
//!
//! Parity lane: `misplay-words`.

use crate::kotlin;
use crate::world::world_stats::{Z95, wilson};

use super::review::{Judged, ReviewBook};
use super::win_chance::is_misplay;

/// `Judged.judged`.
#[must_use]
pub fn judged(j: &Judged) -> bool {
    j.why.is_none()
}

/// `MisplayRate.Month`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// `month`: "2026-12".
    pub month: String,
    /// `decisions`.
    pub decisions: i32,
    /// `misplays`: mistakes and blunders.
    pub misplays: i32,
    /// `inaccuracies`.
    pub inaccuracies: i32,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Month {
    /// `rate`: per hundred decisions.
    #[must_use]
    pub fn rate(&self) -> f64 {
        rate(self.misplays, self.decisions)
    }

    /// `label`: "Dec 26".
    #[must_use]
    pub fn label(&self) -> String {
        let mut parts = kotlin::split(&self.month, '-');
        let year = parts.next().unwrap_or_default();
        let n = parts.next().and_then(kotlin::to_int_or_null).and_then(|m| usize::try_from(m).ok());
        let Some(name) = n.and_then(|m| MONTHS.get(m.checked_sub(1)?)) else { return self.month.clone() };
        let units: Vec<u16> = year.encode_utf16().collect();
        format!("{name} {}", String::from_utf16_lossy(&units[units.len().saturating_sub(2)..]))
    }

    /// `range`: 95 %, per hundred.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        range(self.misplays, self.decisions)
    }
}

/// So many of so many, per hundred; none of none is none.
#[must_use]
pub(super) fn rate(misplays: i32, decisions: i32) -> f64 {
    if decisions == 0 { 0.0 } else { f64::from(misplays) * 100.0 / f64::from(decisions) }
}

/// Its 95 % range, per hundred.
#[must_use]
pub(super) fn range(misplays: i32, decisions: i32) -> (f64, f64) {
    let (low, high) = wilson(misplays, decisions, Z95);
    (low * 100.0, high * 100.0)
}

pub(super) fn count(list: &[&Judged], of: impl Fn(&Judged) -> bool) -> i32 {
    i32::try_from(list.iter().filter(|j| of(j)).count()).expect("as many decisions as a review holds")
}

/// Whether a decision was marked so.
fn marked(j: &Judged, mark: &str) -> bool {
    j.mark.as_deref() == Some(mark)
}

/// `byMonth(books, include, monthOf)`: a review by the month its duel was played in, or was reviewed in where the day it
/// was played is not known.
#[must_use]
pub fn by_month(
    books: &[ReviewBook],
    include: &dyn Fn(&ReviewBook, &Judged) -> bool,
    month_of: &dyn Fn(i64) -> String,
) -> Vec<Month> {
    let mut months: Vec<(String, Vec<&Judged>)> = Vec::new();
    for b in books {
        let month = month_of(if b.played > 0 { b.played } else { b.at });
        let at = months.iter().position(|(m, _)| *m == month).unwrap_or_else(|| {
            months.push((month, Vec::new()));
            months.len() - 1
        });
        months[at].1.extend(b.decisions.iter().filter(|j| judged(j) && include(b, j)));
    }
    let mut out: Vec<Month> = months
        .into_iter()
        .map(|(month, mine)| Month {
            month,
            decisions: count(&mine, |_| true),
            misplays: count(&mine, |j| is_misplay(j.mark.as_deref())),
            inaccuracies: count(&mine, |j| marked(j, "INACCURACY")),
        })
        .collect();
    out.sort_by(|a, b| kotlin::compare(&a.month, &b.month));
    out
}

/// The reviews among what [`by_month`] counts that were judged before the search and the rules were mended, where others were
/// judged since: their months do not compare. None where all are of one kind.
#[must_use]
pub fn from_before<'a>(books: &'a [ReviewBook], include: &dyn Fn(&ReviewBook, &Judged) -> bool) -> Vec<&'a ReviewBook> {
    let counted = books.iter().filter(|b| b.decisions.iter().any(|j| judged(j) && include(b, j)));
    let (now, before): (Vec<_>, Vec<_>) = counted.partition(|b| b.judged_as_now());
    if now.is_empty() { Vec::new() } else { before }
}

/// What is said of so many of them beside the months.
#[must_use]
pub fn before_words(reviews: usize) -> String {
    let (are, those) = if reviews == 1 { ("review is", "that duel") } else { ("reviews are", "those duels") };
    format!(
        "{reviews} {are} from before the app's search and its rules were mended, and judged a little otherwise: review {those} \
         again before you compare the months."
    )
}

/// `MarkCount`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkCount {
    /// `blunders`.
    pub blunders: i32,
    /// `mistakes`.
    pub mistakes: i32,
    /// `inaccuracies`.
    pub inaccuracies: i32,
    /// `judged`.
    pub judged: i32,
    /// `notJudged`.
    pub not_judged: i32,
}

impl MarkCount {
    /// `of(b, who)`: everyone's where `who` is none.
    #[must_use]
    pub fn of(b: &ReviewBook, who: Option<&str>) -> Self {
        let all: Vec<&Judged> =
            b.decisions.iter().filter(|j| who.is_none_or(|who| j.by.as_deref() == Some(who))).collect();
        let j: Vec<&Judged> = all.iter().copied().filter(|j| judged(j)).collect();
        Self {
            blunders: count(&j, |j| marked(j, "BLUNDER")),
            mistakes: count(&j, |j| marked(j, "MISTAKE")),
            inaccuracies: count(&j, |j| marked(j, "INACCURACY")),
            judged: count(&j, |_| true),
            not_judged: count(&all, |j| !judged(j)),
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        if self.judged == 0 {
            return "nothing judged".to_string();
        }
        let said: Vec<String> = [(self.blunders, "??"), (self.mistakes, "?"), (self.inaccuracies, "?!")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, sign)| format!("{n} {sign}"))
            .collect();
        let said = if said.is_empty() { "no misplays".to_string() } else { said.join(" \u{b7} ") };
        format!("{said} in {} decisions", self.judged)
    }
}
