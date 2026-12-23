//! `core/data/PoolSync.kt`: whether a card pool is current, how far an update of it has got, and the sizes it says.
//!
//! Pure, as Kotlin's is, so the rules are held by the `pool-sync` lane rather than trusted. Fetching and saving are the
//! app's (`neue-net` and `neue-store`); this decides when, and how it is said.

use std::cmp::Ordering;

use crate::kotlin;
use crate::stored::generated::PoolRecord;

/// `PoolRecord.KEY`: the preferences row that holds what is known about the pool beside it.
pub const KEY: &str = "card.pool";

/// `CardRepository.DEFAULT_MAX_AGE_MS`: banlists move monthly, and a week keeps the pool fresh without nagging.
pub const DEFAULT_MAX_AGE_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// A day: `last_update` carries no time zone, so a pool counts as newer than it only by this much.
const SLACK_MS: i64 = 24 * 60 * 60 * 1000;

/// `PoolVersion`: what YGOPRODeck says its card database is at, `checkDBVer.php`'s one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolVersion {
    /// `database_version`, such as `147.20`.
    pub database: String,
    /// `last_update`, `yyyy-MM-dd HH:mm:ss` with no time zone.
    pub updated: String,
}

/// `PoolCheck`: what asking whether the card pool is current said, and when it was asked (epoch milliseconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PoolCheck {
    /// Nothing newer than what is here.
    Current {
        /// The version here, when it was written down.
        version: Option<String>,
        /// Cards here.
        cards: i64,
        /// When it was asked.
        checked_at: i64,
    },
    /// There is a newer one.
    Behind {
        /// The version here; none when it was never written down and its age cannot vouch for it.
        local: Option<String>,
        /// The version there is.
        remote: String,
        /// Cards here.
        cards: i64,
        /// When it was asked.
        checked_at: i64,
    },
    /// The database did not answer.
    Unreachable {
        /// Cards here.
        cards: i64,
        /// When it was asked.
        checked_at: i64,
    },
}

impl PoolCheck {
    /// When it was asked, epoch milliseconds.
    #[must_use]
    pub fn checked_at(&self) -> i64 {
        match self {
            Self::Current { checked_at, .. }
            | Self::Behind { checked_at, .. }
            | Self::Unreachable { checked_at, .. } => *checked_at,
        }
    }
}

/// `PoolFreshness.isCurrent`: whether a pool fetched at `local` (and at `synced_at`) is as new as the database at
/// `remote`.
///
/// The same version is current, and so is a newer one (a CDN answering from a stale copy). A pool whose version was
/// never written down is current only if it was fetched more than a day after the database last changed.
#[must_use]
pub fn is_current(local: Option<&str>, synced_at: Option<i64>, remote: &PoolVersion) -> bool {
    if let Some(local) = local {
        return compare(local, &remote.database) != Ordering::Less;
    }
    let Some(changed) = parse_utc(&remote.updated) else { return false };
    synced_at.is_some_and(|synced| synced >= changed.wrapping_add(SLACK_MS))
}

/// `PoolFreshness.compare`: dotted versions compared part by part as numbers (`147.9` < `147.20`), as text where a part
/// is not a number.
#[must_use]
pub fn compare(left: &str, right: &str) -> Ordering {
    let lefts: Vec<&str> = kotlin::split(kotlin::trim(left), '.').collect();
    let rights: Vec<&str> = kotlin::split(kotlin::trim(right), '.').collect();
    for i in 0..lefts.len().max(rights.len()) {
        let mine = lefts.get(i).copied().unwrap_or("0");
        let theirs = rights.get(i).copied().unwrap_or("0");
        let order = match (kotlin::to_long_or_null(mine), kotlin::to_long_or_null(theirs)) {
            (Some(m), Some(t)) => m.cmp(&t),
            _ => kotlin::compare(mine, theirs),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    Ordering::Equal
}

/// Whether `bytes[at..]` starts with `n` ASCII digits; `\d` in a Java pattern is `[0-9]`.
fn digits(bytes: &[u8], at: usize, n: usize) -> Option<i64> {
    let part = bytes.get(at..at + n)?;
    part.iter().try_fold(0, |value, byte| byte.is_ascii_digit().then(|| value * 10 + i64::from(byte - b'0')))
}

/// `PoolFreshness.parseUtc`: the first `yyyy-MM-dd HH:mm(:ss)` in the trimmed text (a `T` may stand for the space), read
/// as UTC, to epoch milliseconds. The month and day are not checked; `None` when there is no such run.
#[must_use]
pub fn parse_utc(text: &str) -> Option<i64> {
    // Every character the pattern takes is ASCII, and no byte of a longer UTF-8 character is, so a match is found at
    // the same place reading bytes as reading characters.
    let bytes = kotlin::trim(text).as_bytes();
    (0..bytes.len()).find_map(|at| {
        let year = digits(bytes, at, 4)?;
        (bytes.get(at + 4) == Some(&b'-')).then_some(())?;
        let month = digits(bytes, at + 5, 2)?;
        (bytes.get(at + 7) == Some(&b'-')).then_some(())?;
        let day = digits(bytes, at + 8, 2)?;
        matches!(bytes.get(at + 10), Some(b' ' | b'T')).then_some(())?;
        let hour = digits(bytes, at + 11, 2)?;
        (bytes.get(at + 13) == Some(&b':')).then_some(())?;
        let minute = digits(bytes, at + 14, 2)?;
        let second = if bytes.get(at + 16) == Some(&b':') { digits(bytes, at + 17, 2).unwrap_or(0) } else { 0 };
        let days = days_from_civil(year, month, day);
        Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000)
    })
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm), in Kotlin's `Int`s where Kotlin's
/// are: every value here is at most four digits, so none of them wraps.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `PoolProgress`: how far an update of the pool has got, in the order it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolProgress {
    /// Asking which version is current.
    Asking,
    /// Downloading the whole database, sent with no length, so measured against the last one's size.
    Downloading {
        /// Bytes so far.
        bytes: i64,
        /// The size measured against ([`expected`]).
        expected: i64,
    },
    /// Reading it.
    Reading,
    /// Writing it into the database.
    Saving {
        /// Cards written.
        done: i32,
        /// Cards in all.
        total: i32,
    },
}

/// `Long.toFloat()` and `Int.toFloat()`: the nearest `Float`, ties to even, which is what `as` gives.
#[allow(clippy::as_conversions, clippy::cast_precision_loss, reason = "the JVM's l2f and i2f round the same way")]
fn to_float(n: i64) -> f32 {
    n as f32
}

/// `Float.coerceIn`.
fn coerce_in(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

impl PoolProgress {
    /// 0..1 across the whole update. The download is most of the wait and gets most of the bar; it never reaches its
    /// end on an estimate, only when the download does.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        match *self {
            Self::Asking => 0.02,
            Self::Downloading { bytes, expected } => {
                let share =
                    if expected <= 0 { 0.0 } else { coerce_in(to_float(bytes) / to_float(expected), 0.0, 0.97) };
                0.05 + 0.75 * share
            }
            Self::Reading => 0.82,
            Self::Saving { done, total } => {
                let share =
                    if total <= 0 { 0.0 } else { coerce_in(to_float(done.into()) / to_float(total.into()), 0.0, 1.0) };
                0.85 + 0.15 * share
            }
        }
    }

    /// What is happening, in a few words for a status line.
    #[must_use]
    pub fn words(&self) -> String {
        match *self {
            Self::Asking => String::from("Asking YGOPRODeck"),
            Self::Downloading { bytes, expected } => {
                let of = if expected > 0 { format!(" of about {}", megabytes(expected)) } else { String::new() };
                format!("Downloading \u{b7} {}{of}", megabytes(bytes))
            }
            Self::Reading => String::from("Reading the cards"),
            Self::Saving { done, total } => {
                format!("Saving {} of {}", grouped(i64::from(done)), grouped(i64::from(total)))
            }
        }
    }
}

/// `PoolProgress.BYTES_PER_CARD`: a card is about fifteen hundred bytes of JSON.
pub const BYTES_PER_CARD: i64 = 1_500;

/// `PoolProgress.FIRST_GUESS`: the whole database in 2026, about 21 MB, when nothing is known.
pub const FIRST_GUESS: i64 = 21_000_000;

/// `PoolProgress.expected`: the size to measure a download against, the last one's, else the pool's card count's, else
/// the first guess.
#[must_use]
pub fn expected(record: Option<&PoolRecord>, cards: i32) -> i64 {
    match record {
        Some(record) if record.bytes > 0 => record.bytes,
        _ if cards > 0 => i64::from(cards) * BYTES_PER_CARD,
        _ => FIRST_GUESS,
    }
}

/// `Sizes.grouped`: `14590` is `14,590`. `Long.MIN_VALUE` keeps Kotlin's answer, whose `abs` leaves it negative.
#[must_use]
pub fn grouped(n: i64) -> String {
    let digits = n.wrapping_abs().to_string();
    let length = digits.len();
    let mut out = String::with_capacity(length + length / 3 + 1);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (length - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `Sizes.megabytes`: megabytes to a tenth under ten, whole above (`4.2 MB`, `21 MB`).
#[must_use]
pub fn megabytes(bytes: i64) -> String {
    let tenths = bytes.max(0) / 100_000;
    if tenths < 100 { format!("{}.{} MB", tenths / 10, tenths % 10) } else { format!("{} MB", tenths / 10) }
}

/// `Sizes.disk`: the art library's size, binary megabytes, gigabytes to a tenth past one. Kotlin's `Long` arithmetic
/// wraps past nine hundred million gigabytes, and so does this.
#[must_use]
pub fn disk(bytes: i64) -> String {
    let gb = 1_i64 << 30;
    if bytes >= gb {
        let tenths = bytes.wrapping_mul(10) / gb;
        format!("{}.{} GB", tenths / 10, tenths % 10)
    } else {
        format!("{} MB", bytes / (1_i64 << 20))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_read_part_by_part() {
        assert_eq!(compare("147.9", "147.20"), Ordering::Less);
        assert_eq!(compare("147.20", "147.20.0"), Ordering::Equal);
        assert!(is_current(Some("148"), None, &PoolVersion { database: "147.99".into(), updated: String::new() }));
    }

    #[test]
    fn a_pool_with_no_version_is_judged_by_its_age() {
        let remote = PoolVersion { database: "147.20".into(), updated: "1970-01-02 00:00:00".into() };
        assert_eq!(parse_utc(&remote.updated), Some(SLACK_MS));
        assert!(!is_current(None, Some(2 * SLACK_MS - 1), &remote));
        assert!(is_current(None, Some(2 * SLACK_MS), &remote));
        assert!(!is_current(None, None, &remote));
    }
}
