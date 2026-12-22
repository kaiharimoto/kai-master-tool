//! `Dates.parseDay` of `core/text/Dates.kt`: what a person types for a day.
//!
//! Parity lane: `days-typed`.

use crate::kotlin;

/// `Dates.parseDay(text)`: what was typed as a day, `yyyy-MM-dd`: with dashes, slashes, dots or spaces between, or nothing.
/// None for what is no day. A month or a day too long to be a number is none here, where Kotlin throws.
#[must_use]
pub fn parse_day(text: &str) -> Option<String> {
    let t = kotlin::trim(text);
    let digits = |p: &str| !p.is_empty() && p.encode_utf16().all(kotlin::is_digit);
    let chars: Vec<char> = t.chars().collect();
    let parts: Vec<String> = if kotlin::length(t) == 8 && digits(t) {
        [&chars[..4], &chars[4..6], &chars[6..]].into_iter().map(|p| p.iter().collect()).collect()
    } else {
        t.split(['-', '/', '.', ' ']).filter(|p| !p.is_empty()).map(str::to_string).collect()
    };
    let [year, month, day] = &parts[..] else { return None };
    if kotlin::length(year) != 4 || !parts.iter().all(|p| digits(p)) {
        return None;
    }
    if kotlin::length(month) > 2 || kotlin::length(day) > 2 {
        return None;
    }
    // A year in another script's digits is no day: the calendar gives back ASCII's, and the two must be the same.
    let y = year.bytes().all(|b| b.is_ascii_digit()).then(|| year.parse::<i32>().ok()).flatten()?;
    let (m, d) = (kotlin::to_int_or_null(month)?, kotlin::to_int_or_null(day)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + i32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (1..=days).contains(&d).then(|| format!("{year}-{m:02}-{d:02}"))
}
