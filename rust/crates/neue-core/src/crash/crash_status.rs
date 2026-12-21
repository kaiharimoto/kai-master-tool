//! `core/crash/CrashStatus.kt`: a fingerprint's standing, computed and never stored, and the release notes kept for it.
//!
//! "fixed in vX" when release X's notes name it (`Fixes crash <id>`, or its readable fingerprint), "back in vY" when it
//! was seen on X or later, else "new". A map of notes is a list of pairs here, in the order Kotlin's `LinkedHashMap`
//! keeps.
//!
//! Parity lane: `crash-status`.

use std::cmp::Ordering;

use crate::kotlin::{self, NumberFormatError};
use crate::kotlinx::{self, Config, Map};
use crate::update::AppVersion;

/// `CrashStatus.PHRASE`.
pub const PHRASE: &str = "Fixes crash ";

/// `CrashStatus.of(id, key, seen, notes)`: `seen` the versions it was seen on, `notes` each release's version and
/// notes, in the map's order.
///
/// # Errors
///
/// A version that is read holds a number past an `Int`, where Kotlin's `AppVersion.parse` throws: one whose notes name
/// the crash, or, once one does, any version it was seen on.
pub fn of(id: &str, key: &str, seen: &[String], notes: &[(String, String)]) -> Result<String, NumberFormatError> {
    let mut fixes: Option<(&str, AppVersion)> = None;
    for (version, body) in notes {
        if !names(body, id, key) {
            continue;
        }
        let parsed = AppVersion::parse(version)?;
        if parsed.is_unknown() {
            continue;
        }
        // `minWithOrNull`: the first of the least.
        if fixes.as_ref().is_none_or(|(_, least)| parsed.compare(least) == Ordering::Less) {
            fixes = Some((version, parsed));
        }
    }
    let Some((fixes, least_fix)) = fixes else { return Ok("new".to_string()) };
    let mut back: Option<(&str, AppVersion)> = None;
    for version in seen {
        let parsed = AppVersion::parse(version)?;
        if parsed.is_unknown() || parsed.compare(&least_fix) == Ordering::Less {
            continue;
        }
        if back.as_ref().is_none_or(|(_, least)| parsed.compare(least) == Ordering::Less) {
            back = Some((version, parsed));
        }
    }
    Ok(match back {
        Some((back, _)) => format!("back in v{back} (fixed in v{fixes})"),
        None => format!("fixed in v{fixes}"),
    })
}

/// `names(body, id, key)`: a line of the notes holds the phrase, in any case, and what follows it, trimmed of
/// whitespace and then of backticks, stars, full stops and spaces, begins with the id or the readable fingerprint.
fn names(body: &str, id: &str, key: &str) -> bool {
    let phrase: Vec<u16> = PHRASE.encode_utf16().collect();
    kotlin::lines(body).into_iter().any(|line| {
        let units: Vec<u16> = line.encode_utf16().collect();
        // `indexOf(PHRASE, ignoreCase = true)`: unit by unit, Java's way.
        let Some(at) = units
            .windows(phrase.len())
            .position(|run| run.iter().zip(&phrase).all(|(a, b)| kotlin::unit_equals_ignore_case(*a, *b)))
        else {
            return false;
        };
        // The phrase is ASCII, and only a unit of the Basic Multilingual Plane equals one in any case, so the units
        // before what follows are whole characters.
        let rest = String::from_utf16_lossy(&units[at + phrase.len()..]);
        let rest = kotlin::trim(&rest).trim_matches(['`', '*', '.', ' ']);
        rest.starts_with(id) || rest.starts_with(key)
    })
}

/// `ReleaseNotesBook`: the notes the updater reads, kept as `<data>/updates/notes.json`, version to notes.
pub mod release_notes_book {
    use super::{Config, Map, kotlin, kotlinx};

    /// `PATH`.
    pub const PATH: &str = "updates/notes.json";

    /// `ReleaseNotesBook`'s `Json`: unknown keys ignored, pretty.
    const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

    /// `decode(text)`: the notes, or none for no text or a text that is not a map of words.
    #[must_use]
    pub fn decode(text: Option<&str>) -> Vec<(String, String)> {
        text.and_then(|text| kotlinx::decode::<Map<String, String>>(text, &JSON).ok())
            .map(|map| map.0)
            .unwrap_or_default()
    }

    /// `encode(notes)`: by version as text, in UTF-16 order, pretty.
    #[must_use]
    pub fn encode(notes: &[(String, String)]) -> String {
        let mut sorted = notes.to_vec();
        sorted.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
        kotlinx::encode(&Map(sorted), &JSON).unwrap_or_default()
    }

    /// `merge(old, fresh)`: `old + fresh`, a version kept where it was with its fresh notes, a new one after.
    #[must_use]
    pub fn merge(old: &[(String, String)], fresh: &[(String, String)]) -> Vec<(String, String)> {
        let mut out = old.to_vec();
        for (version, notes) in fresh {
            match out.iter_mut().find(|(v, _)| v == version) {
                Some(entry) => entry.1.clone_from(notes),
                None => out.push((version.clone(), notes.clone())),
            }
        }
        out
    }
}
