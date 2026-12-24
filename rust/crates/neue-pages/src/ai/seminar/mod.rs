//! The seminars kept (`seminar/Seminars.kt`), what the person did and said while they taught a deck: the text under
//! `ai/seminars`, which travels with the decks, and the sound and the duels under `seminar-audio`, this computer's alone.
//! Recording one and writing its sound out are not here yet. Nothing is swept here either: only the person's own press
//! deletes one, and the app that records them lets go of a sound whose text is gone.

pub mod list;
pub mod start;

use neue_core::ai::seminar::seminar::{DONE, PARTIAL, Seminar};
use neue_core::ai::seminar::{seminar as paths, seminar_codec, seminar_recovery};
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_profile::DataRoot;

use crate::shell::App;

/// Where the text of them is, a folder a deck.
const FOLDER: &str = "ai/seminars";

/// A seminar kept, as the list shows it (`Seminars.Entry`).
struct Entry {
    seminar: Seminar,
    /// How large its sound on this computer is; none, nothing.
    sound: u64,
    /// The duels played in it that are kept here.
    duels: Vec<String>,
}

fn at(path: &str) -> String {
    format!("ai/{path}")
}

/// A sound as it was recorded, before it was made smaller (`SeminarAudio.rawOf`).
fn raw(sound: &str) -> String {
    format!("{}.raw.wav", sound.strip_suffix(".wav").unwrap_or(sound))
}

/// Every seminar kept, the newest first (`readAll`).
fn read_all(root: &DataRoot) -> Vec<Entry> {
    let read = |path: String| seminar_codec::read(Some(&String::from_utf8(root.read(&path).ok()?).ok()?));
    let own = |path: &String| {
        let name = path.rsplit('/').next().unwrap_or(path);
        !name.starts_with('.') && name.strip_suffix(".json").is_some()
    };
    let entry = |seminar: Seminar| {
        let sound = paths::audio(&seminar.deck, &seminar.id);
        let size = |path: &str| root.size(path).unwrap_or(0);
        let mut duels = root.list(&paths::duels_dir(&seminar.deck, &seminar.id)).unwrap_or_default();
        duels = duels.iter().filter_map(|name| name.strip_suffix(".json")).map(str::to_string).collect();
        duels.sort_unstable();
        Entry { sound: size(&sound) + size(&raw(&sound)), duels, seminar }
    };
    let mut decks = root.list(FOLDER).unwrap_or_default();
    decks.sort_unstable();
    let files = decks.iter().flat_map(|deck| root.files(&format!("{FOLDER}/{deck}")).unwrap_or_default());
    let mut all: Vec<Entry> = files.filter(own).filter_map(read).map(entry).collect();
    all.sort_by_key(|entry| std::cmp::Reverse(entry.seminar.started_at));
    all
}

/// What deleting `s` takes: its sound and its working copy, and its duels and its text unless `sound_only` (`deleteFiles`).
/// Whether what was to go is gone.
fn delete(root: &DataRoot, s: &Seminar, sound_only: bool) -> bool {
    let sound = paths::audio(&s.deck, &s.id);
    let mut files = vec![raw(&sound), sound, paths::working(&s.deck, &s.id)];
    if !sound_only {
        let duels = paths::duels_dir(&s.deck, &s.id);
        files.extend(root.list(&duels).unwrap_or_default().into_iter().map(|name| format!("{duels}/{name}")));
        files.push(at(&paths::path(&s.deck, &s.id)));
    }
    files.iter().filter(|path| root.size(path).is_ok()).all(|path| root.remove_file(path).is_ok())
}

/// `Seminars.clock(ms)`.
pub(super) fn clock(ms: i64) -> String {
    let s = ms / 1000;
    let (hours, minutes, seconds) = (s / 3600, s / 60, s % 60);
    if hours > 0 { format!("{hours}:{:02}:{seconds:02}", minutes % 60) } else { format!("{minutes}:{seconds:02}") }
}

/// The day it began, by the device's own clock (`Seminars.day`).
fn day(app: &App, at: i64) -> String {
    if at <= 0 { String::new() } else { prep_plan::iso_of((at + (app.zone)(at)).div_euclid(86_400_000)) }
}

/// Where it stands, in words (`Seminars.state`).
fn state(s: &Seminar, sound: bool) -> String {
    let written = match s.transcription.state.as_str() {
        DONE => format!("written out, {} lines", s.speech.len()),
        PARTIAL => format!("written out to {}", clock(s.transcription.up_to_ms)),
        _ => "not written out".to_string(),
    };
    let sound = if sound { "its sound on this computer" } else { "no sound here" };
    let cut = if seminar_recovery::interrupted(s) { " \u{b7} the app closed during it" } else { "" };
    format!("{} things done \u{b7} {written} \u{b7} {sound}{cut}", s.events.len())
}

/// What it is called.
fn called(s: &Seminar) -> &str {
    let named = [&s.title, &s.deck_name].into_iter().find(|name| !kotlin::is_blank(name));
    named.map_or("A seminar", String::as_str)
}
