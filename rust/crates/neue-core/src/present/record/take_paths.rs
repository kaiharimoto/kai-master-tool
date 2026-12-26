//! `core/present/record/TakePaths.kt`: where takes live, what they and their videos are called, and what this device
//! records with. A take is this device's own: it never syncs and is never backed up ([`syncs`]).
//!
//! Parity lane: `take-log`.

use std::sync::LazyLock;

use crate::backup::paths;
use crate::kotlin::{self, regex::Regex};
use crate::present::not_blank;
use crate::present::record::chapters;
use crate::present::record::take::{self, TakeEvent};
use crate::stored::generated::RecordPrefs;

/// `FOLDER`.
pub const FOLDER: &str = "takes";

/// `folder(presentationId, takeId)`: a take's, below `present/`.
#[must_use]
pub fn folder(presentation_id: &str, take_id: &str) -> String {
    format!("{presentation_id}/{FOLDER}/{take_id}")
}

/// `syncs(rel)`: whether a path below `present/` travels with sync and backups: anything but a take. What a backup asks
/// is the same function ([`paths::take_syncs`]).
#[must_use]
pub fn syncs(rel: &str) -> bool {
    paths::take_syncs(rel)
}

/// `id(now, salt)`: by the time it began, so a folder's listing sorts by age.
#[must_use]
pub fn id(now: i64, salt: i32) -> String {
    if salt > 0 { format!("t{now}-{salt}") } else { format!("t{now}") }
}

/// `fileName(name, extension)`: one that every system takes.
#[must_use]
pub fn file_name(name: &str, extension: &str) -> String {
    let refused = |c: char| c.is_ascii_control() || "\\/:*?\"<>|".contains(c);
    // `\s+` as Java reads it: ASCII's, every control one already a space.
    let words = name.replace(refused, " ");
    let words = words.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let clean = kotlin::trim(&words).trim_end_matches('.');
    format!("{}.{extension}", crate::ai::take(not_blank(clean).unwrap_or("Take"), 80))
}

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Take (\d+)$", false));

/// `TakeNames.next(existing)`: one past the highest number used.
#[must_use]
pub fn next_name(existing: &[String]) -> String {
    let number = |name: &String| kotlin::to_int_or_null(NUMBERED.find(kotlin::trim(name))?.group(1));
    format!("Take {}", existing.iter().filter_map(number).max().unwrap_or(0).wrapping_add(1))
}

/// `TakeNames.length(ms)`: `m:ss` under an hour, `h:mm:ss` from one.
#[must_use]
pub fn length(ms: i64) -> String {
    chapters::stamp(ms, ms >= 3_600_000)
}

/// `TakeNames.size(bytes)`: in words.
#[must_use]
pub fn size(bytes: i64) -> String {
    if bytes >= 1_000_000_000 {
        let tenths = bytes / 100_000_000;
        return format!("{} GB", kotlin::double_to_string(crate::ai::long_to_double(tenths) / 10.0));
    }
    if bytes >= 1_000_000 {
        return format!("{} MB", bytes / 1_000_000);
    }
    format!("{} KB", (bytes / 1000).max(1))
}

/// `TakeNames.TAKEN`: said while Android gives silence for the microphone. It does not say why: another app has it, or the
/// person switched it off for every app (B1226).
pub const TAKEN: &str = "The microphone is off, or another app has it: this part of the take has no sound.";

/// `TakeNames.told(events, durationMs)`: what a take in the list says of itself: where it has no sound and why, and why it
/// ended early.
#[must_use]
pub fn told(events: &[TakeEvent], duration_ms: i64) -> Vec<String> {
    let part = |(from, to): (i64, i64)| {
        let (a, b) = (length(from), length(to));
        if a == b { format!("at {a}") } else { format!("from {a} to {b}") }
    };
    let silent: Vec<String> = take::silences(events, duration_ms).into_iter().map(part).collect();
    let place = silent.split_last().map(|(last, others)| {
        if others.is_empty() { last.clone() } else { format!("{} and {last}", others.join(", ")) }
    });
    let left = events.iter().any(|e| e.kind == TakeEvent::LEFT);
    place
        .map(|place| format!("The microphone was off, or another app had it, so there is no sound {place}."))
        .into_iter()
        .chain(left.then(|| "It ended as the app went out of sight.".to_string()))
        .collect()
}

/// `RecordPrefs.renderFps`: what a render makes.
#[must_use]
pub fn render_fps(prefs: &RecordPrefs) -> i32 {
    if prefs.fps >= 60 { 60 } else { 30 }
}

/// `RecordPrefs.countIn`: seconds counted in, 0 to 10.
#[must_use]
pub fn count_in(prefs: &RecordPrefs) -> i32 {
    prefs.countdown.clamp(0, 10)
}
