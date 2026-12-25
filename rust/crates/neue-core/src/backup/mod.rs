//! `core/backup/Backups.kt`: a `.nmtbackup`, everything the person made in one zip (`docs/formats/NMTBACKUP.md`).
//!
//! What a backup is, and what a restore does with each of its entries, is here, as plain values; reading and writing
//! the zip and putting entries back are `neue-store`'s (`backup`).

pub mod paths;

use crate::json::Object;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `Backups.EXTENSION`.
pub const EXTENSION: &str = "nmtbackup";

/// `BackupManifest.NAME`: the manifest's entry, written last.
pub const MANIFEST: &str = "manifest.json";

/// The settings documents' entries, by the document each holds.
pub const NEUE_UI: &str = "prefs/neue.ui.json";
/// `prefs/deckbuilder.ui.json`.
pub const CLASSIC_UI: &str = "prefs/deckbuilder.ui.json";
/// `prefs/neue.webs.json`.
pub const WEBS: &str = "prefs/neue.webs.json";
/// `prefs/neue.prep.json`.
pub const PREP: &str = "prefs/neue.prep.json";

/// `Backups.json`: unknown keys ignored, every default written, a null left out.
pub const CONFIG: Config =
    Config { ignore_unknown_keys: true, encode_defaults: true, explicit_nulls: false, ..Config::DEFAULT };

kotlinx_class! {
    /// `BackupManifest`: what wrote a backup, when and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BackupManifest {
        /// `format`: 1.
        "format" => pub format: i32 = 1,
        /// `app`.
        "app" => pub app: String = String::from("Neue Master Tool"),
        /// `version`: the app version that wrote it.
        "version" => pub version: String = String::new(),
        /// `at`: when, in milliseconds.
        "at" => pub at: i64 = 0,
        /// `reason`: why, in words.
        "reason" => pub reason: String = String::new(),
        /// `device`: the device's name.
        "device" => pub device: String = String::new(),
        /// `decks`: how many decks it holds.
        "decks" => pub decks: i32 = 0,
        /// `files`: how many files the folders added.
        "files" => pub files: i32 = 0,
    }
}

kotlinx_class! {
    /// `BackupDeck`: a deck as a backup keeps it, its id and times included.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BackupDeck {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `main`, by passcode.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// `extra`.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// `side`.
        "side" => pub side: Vec<i32> = Vec::new(),
        /// `notes`.
        "notes" => pub notes: String = String::new(),
        /// `extended`: the deck's whole `#ydkx-extended` payload, left out when it has none.
        "extended" => pub extended: Option<Object> = None,
        /// `createdAt`.
        "createdAt" => pub created_at: i64 = 0,
        /// `updatedAt`.
        "updatedAt" => pub updated_at: i64 = 0,
    }
}

/// The manifest in `text`, read as `BackupCenter` reads it; none for anything that is not one.
#[must_use]
pub fn manifest(text: &str) -> Option<BackupManifest> {
    kotlinx::decode(text, &CONFIG).ok()
}

/// The manifest's text, as a backup writes it.
///
/// # Errors
///
/// None in practice: a manifest holds no float.
pub fn manifest_text(manifest: &BackupManifest) -> Result<String, Failure> {
    kotlinx::encode(manifest, &CONFIG)
}

/// The deck in `text`, read as a restore reads a `decks/` entry; none for anything that is not one.
#[must_use]
pub fn deck(text: &str) -> Option<BackupDeck> {
    kotlinx::decode(text, &CONFIG).ok()
}

/// A deck's text, as a backup writes it.
///
/// # Errors
///
/// A float in its payload that is not finite.
pub fn deck_text(deck: &BackupDeck) -> Result<String, Failure> {
    kotlinx::encode(deck, &CONFIG)
}

/// `Backups.WEEK`: how often one is made while the app is used, in milliseconds.
pub const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;

/// `Backups.fileName`: the time, a space, the reason with every character but a letter, a digit, `.` and `-` made a
/// space and the spaces closed up, then the extension.
#[must_use]
pub fn file_name(stamp: &str, reason: &str) -> String {
    let units: Vec<u16> = reason
        .encode_utf16()
        .map(|u| {
            if kotlin::is_letter_or_digit(u) || u == u16::from(b'.') || u == u16::from(b'-') {
                u
            } else {
                u16::from(b' ')
            }
        })
        .collect();
    let why = String::from_utf16_lossy(&units);
    let mut closed = String::new();
    for c in kotlin::trim(&why).chars() {
        if !(c == ' ' && closed.ends_with(' ')) {
            closed.push(c);
        }
    }
    let mut name = format!("{stamp} {closed}.");
    name.push_str(EXTENSION);
    name
}

/// `Backups.freeName`: `name` where none of `taken` has it, else with the next number after it, which sorts after the name
/// alone: two backups for one reason in one minute are both kept, never the first written over.
#[must_use]
pub fn free_name(name: &str, taken: &[String]) -> String {
    let free = |name: &String| !taken.contains(name);
    let stem = name.strip_suffix(EXTENSION).and_then(|stem| stem.strip_suffix('.')).unwrap_or(name);
    let numbered = (2_u64..).map(|k| format!("{stem}_{k}.{EXTENSION}"));
    std::iter::once(name.to_string()).chain(numbered).find(free).unwrap_or_default()
}

/// `Backups.toDelete`: which of `names` to let go so `keep` remain (the app keeps ten), the oldest by name first.
#[must_use]
pub fn to_delete(names: &[String], keep: usize) -> Vec<String> {
    let mut sorted = names.to_vec();
    sorted.sort_by(|a, b| kotlin::compare(a, b));
    let drop = sorted.len().saturating_sub(keep);
    sorted.truncate(drop);
    sorted
}

/// `Backups.due`: why a backup is due as the app opens, or none: the first time a version opens over another's work,
/// and once a week.
#[must_use]
pub fn due(
    last_version: Option<&str>,
    current: &str,
    last_at: Option<i64>,
    now: i64,
    has_data: bool,
) -> Option<String> {
    if !has_data {
        return None;
    }
    match last_version {
        Some(last) if last != current => Some(format!("Before {current} (from {last})")),
        None => Some(format!("Before {current}")),
        Some(_) if last_at.is_none_or(|at| now - at >= WEEK) => Some(String::from("Weekly")),
        Some(_) => None,
    }
}
