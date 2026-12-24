//! `core/operator/RunHours.kt`: how long each version has run on this device: what a release's crashes and spend are read
//! against.
//!
//! Parity lane: `operator-measures`.

use super::operator_log::LENIENT;
use crate::kotlin;
use crate::kotlinx;
use crate::kotlinx_class;

/// `FILE`.
pub const FILE: &str = "hours.json";
/// `UNKNOWN`: a version that gave no name.
pub const UNKNOWN: &str = "unknown";
/// `KEEP`: versions kept.
pub const KEEP: usize = 400;

kotlinx_class! {
    /// `Span`: a version's time here.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Span {
        /// The version.
        "version" => pub version: String,
        /// How often it started.
        "launches" => pub launches: i32 = 0,
        /// Its minutes up.
        "minutes" => pub minutes: i64 = 0,
        /// When it first ran.
        "first" => pub first: i64 = 0,
        /// And last.
        "last" => pub last: i64 = 0,
    }
}

kotlinx_class! {
    /// `RunHours`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct RunHours {
        /// Each version, by when it first ran.
        "versions" => pub versions: Vec<Span> = Vec::new(),
    }
}

impl RunHours {
    /// `launched(version, now)`.
    #[must_use]
    pub fn launched(&self, version: &str, now: i64) -> Self {
        self.with(version, now, |s| s.launches = s.launches.wrapping_add(1))
    }

    /// `ticked(version, now, minutes)`.
    #[must_use]
    pub fn ticked(&self, version: &str, now: i64, minutes: i64) -> Self {
        self.with(version, now, |s| s.minutes = s.minutes.wrapping_add(minutes))
    }

    fn with(&self, version: &str, now: i64, change: impl FnOnce(&mut Span)) -> Self {
        let v = kotlin::trim(version);
        let v = if v.is_empty() { UNKNOWN } else { v };
        let new = Span { version: v.to_string(), launches: 0, minutes: 0, first: now, last: 0 };
        let mut span = self.versions.iter().find(|s| s.version == v).cloned().unwrap_or(new);
        change(&mut span);
        span.first = if span.first > 0 { span.first } else { now };
        span.last = span.last.max(now);
        let mut versions: Vec<Span> = self.versions.iter().filter(|s| s.version != v).cloned().collect();
        versions.push(span);
        versions.sort_by_key(|s| s.first);
        versions.drain(..versions.len().saturating_sub(KEEP));
        Self { versions }
    }

    /// `read(text)`: a broken file is begun again.
    #[must_use]
    pub fn read(text: Option<&str>) -> Self {
        text.and_then(|t| kotlinx::decode(t, &LENIENT).ok()).unwrap_or_default()
    }

    /// `write(h)`.
    #[must_use]
    pub fn write(&self) -> String {
        kotlinx::encode(self, &LENIENT).unwrap_or_default()
    }
}
