//! A day as people write it. Kotlin reads only a day that begins with its year (`Dates.parseDay`); this is this app's own.

use super::dates::parse_day;
use crate::kotlin;

/// What a day written as people write it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// This day, `yyyy-MM-dd`.
    Day(String),
    /// Two numbers either of which may be the month.
    Either,
    /// No day, or none yet.
    Nothing,
}

/// A day written with its year last and whole: `23 January 2027`, `January 23rd, 2027`, `23/01/2027`. One that begins with the year
/// is [`parse_day`]'s.
#[must_use]
pub fn written(text: &str) -> Written {
    let said = kotlin::lowercase(text);
    let parts: Vec<&str> = said.split(['-', '/', '.', ',', ' ']).filter(|p| !p.is_empty() && *p != "of").collect();
    let [first, second, year] = parts[..] else { return Written::Nothing };
    if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return Written::Nothing;
    }
    let number = |part: &str| {
        let plain = ["st", "nd", "rd", "th"].iter().find_map(|end| part.strip_suffix(end)).unwrap_or(part);
        plain.parse::<usize>().ok().filter(|n| (1..=31).contains(n) && plain.len() <= 2)
    };
    let month = |part: &str| {
        let named = |name: &str| kotlin::lowercase(name).starts_with(part);
        (part.chars().count() >= 3).then(|| LONG_MONTHS.iter().copied().position(named)).flatten().map(|at| at + 1)
    };
    let day = |month: usize, day: usize| {
        parse_day(&format!("{year}-{month:02}-{day:02}")).map_or(Written::Nothing, Written::Day)
    };
    match (month(first), month(second), number(first), number(second)) {
        (Some(m), _, _, Some(d)) | (_, Some(m), Some(d), _) => day(m, d),
        (_, _, Some(d), Some(m)) if d > 12 || d == m => day(m, d),
        (_, _, Some(m), Some(d)) if d > 12 => day(m, d),
        (_, _, Some(_), Some(_)) => Written::Either,
        _ => Written::Nothing,
    }
}

const LONG_MONTHS: [&str; 12] = [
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
