//! `Dates.parseDay` of `core/text/Dates.kt`, what a person types for a day, `Dates.short`, a moment as it is read, and
//! `IsoDate.of` of `core/prep/PrepPlan.kt`, a day's date.
//!
//! Parity lanes: `days-typed` and `short-dates`.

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

/// `IsoDate.of(day)`: the date `day` days after 1970-01-01.
#[must_use]
pub fn iso(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * of_year + 2) / 153;
    let d = of_year - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = year_of_era + era * 400 + i64::from(m <= 2);
    // `padStart(4, '0')` counts a minus sign among the four.
    let y = y.to_string();
    format!("{}{y}-{m:02}-{d:02}", "0".repeat(4_usize.saturating_sub(y.len())))
}

/// The months as they are read.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A day of milliseconds.
const DAY_MS: i64 = 86_400_000;

/// `Dates.short`: a moment as `3 Oct, 23:46`, `offset_minutes` from UTC (the device's); a moment in another year than
/// `now_millis`'s says it, `3 Oct 2025, 23:46`.
#[must_use]
pub fn short(at_millis: i64, offset_minutes: i32, now_millis: Option<i64>) -> String {
    let offset = i64::from(offset_minutes) * 60_000;
    let local = at_millis.wrapping_add(offset);
    let date = iso(local.div_euclid(DAY_MS));
    let minutes = local.rem_euclid(DAY_MS) / 60_000;
    let mut parts = date.split('-');
    let (y, m, d) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let now = now_millis.map(|now| iso(now.wrapping_add(offset).div_euclid(DAY_MS)));
    let year = match now.as_deref().and_then(|now| now.get(..4)) {
        Some(year) if year != y => format!(" {y}"),
        _ => String::new(),
    };
    let month = m.parse::<usize>().ok().and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().unwrap_or("");
    let day = d.trim_start_matches('0');
    format!("{day} {month}{year}, {:02}:{:02}", minutes / 60, minutes % 60)
}
