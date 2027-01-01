//! A day a deck is checked for that has gone by (B1870): the event's is over, and what was legal then goes on being said of a deck that is not. Rust's
//! own; the setting itself is the older app's, which knows nothing of this, so what is needed beyond the day is kept on this device alone.

use super::legality::is_date;
use crate::kotlin;

pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A day chosen for the lists and the cards.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChosenDay {
    /// The day, `yyyy-MM-dd`.
    pub day: String,
    /// The day it was chosen on here; none where that is not known.
    pub on: String,
    /// Whether it was said that it is past.
    pub said: bool,
}

impl ChosenDay {
    /// `day`, chosen on `today`.
    #[must_use]
    pub fn new(day: &str, today: &str) -> Self {
        Self { day: day.to_string(), on: today.to_string(), said: false }
    }

    /// The line it is kept in.
    #[must_use]
    pub fn write(&self) -> String {
        format!("{} {} {}\n", self.day, if self.on.is_empty() { "-" } else { &self.on }, u8::from(self.said))
    }

    /// The same read; none of what is no such line.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let (day, on, said) = (words.next()?, words.next()?, words.next()?);
        let on = Some(on).filter(|on| is_date(on)).unwrap_or_default();
        is_date(day).then(|| Self { day: day.to_string(), on: on.to_string(), said: said == "1" })
    }
}

/// Whether `day` decides nothing any more on `today`: it has gone by, and was still to come when it was chosen here or, where nobody knows when that
/// was, it is the day of one of `events`. A day that was past when it was chosen was meant, and stays.
#[must_use]
pub fn is_over(day: &str, today: &str, chosen: Option<&ChosenDay>, mut events: impl Iterator<Item = String>) -> bool {
    if !is_date(day) || !is_date(today) || kotlin::compare(day, today).is_ge() {
        return false;
    }
    match chosen.filter(|chosen| chosen.day == day && !chosen.on.is_empty()) {
        Some(chosen) => kotlin::compare(&chosen.on, day).is_le(),
        None => events.any(|event| event == day),
    }
}

/// What is said of it, once.
#[must_use]
pub fn words(day: &str) -> String {
    let said = said(day, false);
    format!("{said} is past, so decks are checked against today's list again.")
}

/// `date` as it is said: "17 October", its year with it only where `year` asks.
pub(super) fn said(date: &str, year: bool) -> String {
    let parts: Vec<&str> = kotlin::split(date, '-').collect();
    let number = |at: usize| parts.get(at).and_then(|part| kotlin::to_int_or_null(part));
    let month = number(1).and_then(|m| usize::try_from(m.checked_sub(1)?).ok()).and_then(|m| MONTHS.get(m));
    match (number(2), month) {
        (Some(day), Some(month)) => {
            format!("{day} {month}{}", if year { format!(" {}", parts[0]) } else { String::new() })
        }
        _ => date.to_string(),
    }
}
