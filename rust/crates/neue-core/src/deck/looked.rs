//! How long ago the lists were last looked at (B1873). With no network a deck goes on being legal by a list that may have been another one for months,
//! which was true once and is said as if it were today's. Rust's own.

use super::deck_rules::DeckRules;
use super::past_day;
use crate::kotlin;
use crate::prep::prep_plan::days_between;

/// For so many days a look is as good as one today: the pool is fetched once a week.
const FRESH_DAYS: i64 = 14;
/// From so many days on a month or a day is said with its year.
const YEAR_DAYS: i64 = 330;

/// A list that nobody has looked at for a while.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looked {
    /// What it is called, where the lists kept here know.
    list: Option<String>,
    /// The day it was last looked at, in words.
    on: String,
}

impl Looked {
    /// The list called `title` ("June 2026 Lists (TCG)") and last looked at `on`, as it is `today`; none of one looked at lately, or in a time still to
    /// come by a clock that was wrong.
    #[must_use]
    pub fn of(title: Option<&str>, on: &str, today: &str) -> Option<Self> {
        let ago = days_between(Some(on), Some(today)).filter(|ago| *ago > FRESH_DAYS)?;
        let list = title.and_then(|title| title.split_once(" Lists")).map(|(month, _)| kotlin::trim(month));
        // "June 2026" is this June to whoever reads it within the year, however lately it was looked at.
        let short = |month: &str| match month.rsplit_once(' ') {
            Some((name, year)) if began(name, year).is_some_and(|day| lately(&day, today)) => name.to_string(),
            _ => month.to_string(),
        };
        Some(Self { list: list.map(short), on: past_day::said(on, ago >= YEAR_DAYS) })
    }

    /// The list itself: "the list of June, last looked at on 1 October".
    #[must_use]
    pub fn words(&self) -> String {
        match &self.list {
            Some(list) => format!("the list of {list}, last looked at on {}", self.on),
            None => format!("the list last looked at on {}", self.on),
        }
    }
}

/// The first day of the month `name` of `year`.
fn began(name: &str, year: &str) -> Option<String> {
    let month = past_day::MONTHS.iter().position(|month| *month == name)?;
    Some(format!("{year}-{:02}-01", month + 1))
}

fn lately(day: &str, today: &str) -> bool {
    days_between(Some(day), Some(today)).is_some_and(|ago| ago < YEAR_DAYS)
}

impl DeckRules {
    /// Where a deck that nothing stops is legal, after "Legal ": in what it is checked against, or by a list nobody has looked at for a while.
    #[must_use]
    pub fn legal(&self) -> String {
        self.by_looks().unwrap_or_else(|| format!("in {}", self.words()))
    }

    /// The same in the bar's words ([`DeckRules::short`]); on a phone's, which would cut the day off, the day alone.
    #[must_use]
    pub fn legal_short(&self, points: Option<i32>, phone: bool) -> String {
        let day = || self.looked.as_ref().filter(|_| phone && self.is_default()).map(|old| format!("as of {}", old.on));
        day().or_else(|| self.by_looks()).unwrap_or_else(|| format!("in {}", self.short(points)))
    }

    /// A chosen day's list is that day's, and Genesys goes by none.
    fn by_looks(&self) -> Option<String> {
        self.looked.as_ref().filter(|_| self.is_default()).map(|old| format!("by {}", old.words()))
    }
}
