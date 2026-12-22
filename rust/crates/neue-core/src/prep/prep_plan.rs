//! `IsoDate` of `core/prep/PrepPlan.kt`, borrowed: only the day a date is. The countdown and its words are Prep's slice.
//!
//! Parity lane: `ai-predict`.

use crate::ai::take;
use crate::kotlin;

/// `IsoDate.epochDay(iso)`: days since 1970-01-01, anything after the tenth character ignored.
#[must_use]
pub fn epoch_day(iso: Option<&str>) -> Option<i64> {
    let s = take(kotlin::trim(iso?), 10);
    let parts: Vec<&str> = kotlin::split(&s, '-').collect();
    let [y, m, d] = parts[..] else { return None };
    let y = i64::from(kotlin::to_int_or_null(y)?);
    let m = i64::from(kotlin::to_int_or_null(m).filter(|m| (1..=12).contains(m))?);
    let d = i64::from(kotlin::to_int_or_null(d).filter(|d| (1..=31).contains(d))?);
    let yy = if m <= 2 { y - 1 } else { y };
    let era = (if yy >= 0 { yy } else { yy - 399 }) / 400;
    let of_era = yy - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let day = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some(era * 146_097 + day - 719_468)
}
