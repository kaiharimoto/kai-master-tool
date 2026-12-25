//! A `.nmtbackup` read, restored and written as the Kotlin app does it (`BackupCenter`, `docs/formats/NMTBACKUP.md`).
//!
//! A restore puts each entry back by its name ([`paths::route`]): a deck through the library, a file at its place in the
//! data folder through the wall's doors, and the four settings documents decoded and saved, Neue's keeping this
//! device's own parts. Two differences from Kotlin, both on the side of keeping what is there: a settings document is
//! not saved over one the preview cannot read whole ([`prefs::SaveError`]), and a Heavy Swarm campaign's log is written with
//! the line that pauses it already in it, and first of its files, so that a restore cut off anywhere never leaves one that runs.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Cursor, Read as _, Write as _};

use neue_core::ai::course::course;
use neue_core::ai::swarm::{campaign_log, swarm_paths};
use neue_core::ai::tool_tiers::stricter;
use neue_core::backup::{self, BackupDeck, BackupManifest, paths};
use neue_core::kotlinx::{self, Failure};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::stored::documents;
use neue_core::stored::generated::{AiPrefs, NeuePreferences, TierPrefs, UiPreferences, WebLibrary};
use neue_profile::names::Names;
use neue_profile::{DataRoot, Refusal};
use rusqlite::Connection;

use crate::{decks, prefs};

/// A backup read whole: its manifest and its entries, each once, in the order first met.
#[derive(Debug, Clone)]
pub struct Backup {
    /// The manifest.
    pub manifest: BackupManifest,
    entries: Vec<(String, Vec<u8>)>,
}

impl Backup {
    /// Every entry, by name, in the order first met.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.entries.iter().map(|(name, data)| (name.as_str(), data.as_slice()))
    }

    /// An entry's bytes.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.entries.iter().find(|(n, _)| n == name).map(|(_, data)| data.as_slice())
    }
}

/// Why a file is not a backup the preview can read.
#[derive(Debug)]
pub enum ReadError {
    /// Not a zip, or a zip that does not read.
    Zip(String),
    /// A zip with no manifest that reads: "That file is not a Neue Master Tool backup".
    NotABackup,
}

/// `BackupRoom`: the room a backup has, counted as it is read. The bounds stand far above any real one: words pack to about a
/// tenth and pictures hardly at all, a year of duels is some thousands of files, and the largest thing in one is some tens
/// of megabytes.
#[derive(Debug, Clone, Copy)]
struct Room {
    left: u64,
    entry: u64,
    entries: usize,
}

impl Room {
    /// `GROWS`: how many times its file a backup's contents may be, beside [`Room::SPARE`].
    const GROWS: u64 = 60;
    /// `SPARE`: what a backup of any size may hold.
    const SPARE: u64 = 256 * 1024 * 1024;
    /// `ENTRY`: the most one entry may hold.
    const ENTRY: u64 = 1024 * 1024 * 1024;
    /// `WHOLE`: the most any backup may hold.
    const WHOLE: u64 = 8 * 1024 * 1024 * 1024;
    /// `ENTRIES`: the most entries one may have.
    const ENTRIES: usize = 500_000;
    /// `TOO_MUCH`.
    const TOO_MUCH: &str = "it holds far more than a file of its size should";

    fn of(size: usize) -> Self {
        let left = (size as u64).saturating_mul(Self::GROWS).saturating_add(Self::SPARE).min(Self::WHOLE);
        Room { left, entry: Self::ENTRY, entries: Self::ENTRIES }
    }

    /// `next`: the most the next entry may hold.
    fn next(&self) -> u64 {
        self.entry.min(self.left)
    }

    /// `take(bytes)`: an entry of `bytes` taken in, or that it does not fit.
    fn take(&mut self, bytes: usize) -> Result<(), ReadError> {
        let too_much = || ReadError::Zip(Self::TOO_MUCH.to_string());
        self.entries = self.entries.checked_sub(1).ok_or_else(too_much)?;
        if bytes as u64 > self.next() {
            return Err(too_much());
        }
        self.left -= bytes as u64;
        Ok(())
    }
}

/// `BackupCenter.unzip` and its manifest: a key given twice keeps its first place and its last bytes. A file whose
/// contents are out of all proportion to it is refused as they are read.
///
/// # Errors
///
/// Not a zip, an entry that does not read, contents out of proportion, or no manifest that reads.
pub fn read(bytes: &[u8]) -> Result<Backup, ReadError> {
    read_within(bytes, Room::of(bytes.len()))
}

/// [`read`], with `room` for all that is in it together.
fn read_within(bytes: &[u8], mut room: Room) -> Result<Backup, ReadError> {
    let zip_error = |e: zip::result::ZipError| ReadError::Zip(e.to_string());
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(zip_error)?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(zip_error)?;
        let (folder, name) = (file.is_dir(), file.name().map_err(zip_error)?.into_owned());
        let mut data = Vec::new();
        file.take(room.next() + 1).read_to_end(&mut data).map_err(|e| ReadError::Zip(e.to_string()))?;
        room.take(data.len())?;
        if folder {
            continue;
        }
        if let Some(place) = places.get(&name) {
            entries[*place].1 = data;
        } else {
            places.insert(name.clone(), entries.len());
            entries.push((name, data));
        }
    }
    let manifest = entries
        .iter()
        .find(|(n, _)| n == backup::MANIFEST)
        .and_then(|(_, data)| std::str::from_utf8(data).ok())
        .and_then(backup::manifest)
        .ok_or(ReadError::NotABackup)?;
    Ok(Backup { manifest, entries })
}

/// `MANIFEST_MOST`: a manifest is a few lines.
const MANIFEST_MOST: u64 = 1024 * 1024;

/// The manifest of the backup in `file`, found by the zip's own list of its entries, so nothing else of it is read
/// (`BackupCenter.readManifest`); none for a file that is not one.
#[must_use]
pub fn manifest_in(file: impl std::io::Read + std::io::Seek) -> Option<BackupManifest> {
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut text = String::new();
    archive.by_name(backup::MANIFEST).ok()?.take(MANIFEST_MOST).read_to_string(&mut text).ok()?;
    backup::manifest(&text)
}

/// What a restore put back, and what it left, by name.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Restored {
    /// Decks put back through the library.
    pub decks: usize,
    /// Files put back in the data folder.
    pub files: usize,
    /// The settings documents saved, by entry.
    pub settings: Vec<String>,
    /// What was left, each with why.
    pub left: Vec<(String, String)>,
}

impl Restored {
    /// How many decks of the backup were left.
    #[must_use]
    pub fn decks_left(&self) -> usize {
        self.left.iter().filter(|(name, _)| paths::route(name) == paths::Route::Deck).count()
    }
}

/// Why a restore stopped.
#[derive(Debug)]
pub enum RestoreError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// The wall refused a file.
    Wall(Refusal),
}

impl From<rusqlite::Error> for RestoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// `Restores.settings(restored, here)`: a backup's settings with this device's own parts kept: sync, the steps seen, the
/// window, what opens this computer or runs programs on it, recording, the lab's budget, and of Ai's what sync calls this
/// device's. What Ai may do by itself is the stricter of the two: a file never loosens it, and what the person turned off
/// before is off on a new computer too.
#[must_use]
pub fn kept_on_this_device(restored: NeuePreferences, here: &NeuePreferences) -> NeuePreferences {
    let (mine, theirs) = (&here.ai.tiers, &restored.ai.tiers);
    let tiers = TierPrefs {
        write: stricter(&mine.write, &theirs.write),
        outward: stricter(&mine.outward, &theirs.outward),
        destructive: stricter(&mine.destructive, &theirs.destructive),
    };
    let ai = AiPrefs {
        connections: here.ai.connections.clone(),
        active: here.ai.active.clone(),
        panel_open: here.ai.panel_open,
        panel_width: here.ai.panel_width,
        intro_seen: here.ai.intro_seen,
        voice_model: here.ai.voice_model.clone(),
        uses: here.ai.uses,
        takeover: here.ai.takeover.clone(),
        course_browser: here.ai.course_browser.clone(),
        sleep_connection: here.ai.sleep_connection.clone(),
        route_connections: here.ai.route_connections.clone(),
        heavy_swarm: here.ai.heavy_swarm,
        swarm_keep_awake: here.ai.swarm_keep_awake,
        swarm_login_start: here.ai.swarm_login_start,
        always_allow: here.ai.always_allow && restored.ai.always_allow,
        tiers,
        ..restored.ai
    };
    NeuePreferences {
        sync: here.sync.clone(),
        start: here.start.clone(),
        window: here.window.clone(),
        operator: here.operator.clone(),
        world: here.world.clone(),
        lounge: here.lounge.clone(),
        mapper_train: here.mapper_train.clone(),
        record: here.record.clone(),
        lab: here.lab.clone(),
        renderer: here.renderer.clone(),
        rest_give_back: here.rest_give_back,
        // Two gigabytes are asked about on each device: a file from another neither begins the download here nor stops it.
        hd_art: here.hd_art,
        ai,
        ..restored
    }
}

/// `Restores.toConnect(restored, here)`: whether `backup` was made where Ai was connected, and `here` it is not.
#[must_use]
pub fn to_connect(backup: &Backup, here: &NeuePreferences) -> bool {
    here.ai.connections.is_empty()
        && backup
            .get(backup::NEUE_UI)
            .and_then(text)
            .and_then(|t| kotlinx::decode::<NeuePreferences>(t, &backup::CONFIG).ok())
            .is_some_and(|restored| !restored.ai.connections.is_empty())
}

/// `Restores.file(name, data)`: the file at `name` as it is put back. A course that was being studied waits, paused, for the
/// person's Go on.
fn as_put_back<'a>(name: &str, data: &'a [u8]) -> Cow<'a, [u8]> {
    if !name.starts_with("ai/courses/") || !name.ends_with("/course.json") {
        return Cow::Borrowed(data);
    }
    let studied =
        course::read(Some(&String::from_utf8_lossy(data))).filter(|c| c.state == course::CourseState::Studying);
    let waits = studied.and_then(|c| course::write(&course::Course { state: course::CourseState::Paused, ..c }).ok());
    waits.map_or(Cow::Borrowed(data), |text| Cow::Owned(text.into_bytes()))
}

/// `Webs.restore`: each web of the backup in place of the one with its id, else last, its decks leaving any other web.
#[must_use]
pub fn webs_restored(mut library: WebLibrary, from: WebLibrary) -> WebLibrary {
    for web in from.webs {
        let owned: Vec<String> = web.entries.iter().map(|e| e.deck_id.clone()).collect();
        let had = library.webs.iter().any(|w| w.id == web.id);
        let mut next: Vec<_> = library
            .webs
            .into_iter()
            .map(|mut other| {
                if other.id == web.id {
                    web.clone()
                } else {
                    other.entries.retain(|e| !owned.contains(&e.deck_id));
                    other
                }
            })
            .collect();
        if !had {
            next.push(web);
        }
        library = WebLibrary { webs: next };
    }
    library
}

fn text(data: &[u8]) -> Option<&str> {
    std::str::from_utf8(data).ok()
}

/// A file put back at its place: its folder made, the wall's checks on every name.
fn put(root: &DataRoot, name: &str, data: &[u8]) -> Result<(), Refusal> {
    if let Some((folder, _)) = name.rsplit_once('/') {
        root.create_dir(folder)?;
    }
    root.write(name, data)
}

/// Why `name` cannot be put back here, if it cannot: this system has no files of that name ([`paths::named`]); a file here has it but for
/// capitals, on a disk that has one file for both ([`Names`]); or a file stands where a
/// folder of it would, or a folder where it would. One such entry never stops the rest from coming back.
fn in_the_way(root: &DataRoot, name: &str, windows: bool, names: &Names) -> Option<&'static str> {
    if !paths::named(name, windows) {
        return Some(UNNAMED);
    }
    if names.other(root, name, true).unwrap_or(false) {
        return Some(FOLDED);
    }
    let is = |path: &str, dir: bool| root.file_path(path).is_ok_and(|at| if dir { at.is_dir() } else { at.is_file() });
    let taken = is(name, true) || name.match_indices('/').any(|(at, _)| is(&name[..at], false));
    taken.then_some("something else of its name is here")
}

/// Why one was that is here and could not be replaced: another program has it open, and it is as it was (B1085).
pub const HELD: &str = "the file here could not be replaced";

/// `put`, and whether it is there now: one that is held is left out and said, and the rest comes back.
fn put_or_leave(root: &DataRoot, name: &str, data: &[u8], done: &mut Restored) -> Result<bool, RestoreError> {
    match put(root, name, data) {
        Ok(()) => Ok(true),
        Err(Refusal::Held { .. }) => {
            done.left.push((name.to_string(), HELD.to_string()));
            Ok(false)
        }
        Err(why) => Err(RestoreError::Wall(why)),
    }
}

/// Why a file was left out ([`Restored::left`]) that this system has none of the name of.
pub const UNNAMED: &str = "this system has no files of its name";

/// Why one was that would have been written over another, whose name this disk takes for its own.
pub const FOLDED: &str = "a file here differs from it only in capitals";

/// `BackupCenter.restore`, after the "Before restoring" backup the caller makes with [`write`]: every entry put back
/// by its name at `now`, nothing made since deleted. For a folder nobody has open: an app that holds the settings documents
/// itself puts back [`restore_work`] away from its window, and [`restore_settings`] on it.
///
/// # Errors
///
/// SQLite fails, or the wall refuses a file (which [`paths::safe`] passed).
pub fn restore(connection: &Connection, root: &DataRoot, backup: &Backup, now: i64) -> Result<Restored, RestoreError> {
    let mut done = restore_work(connection, root, backup, now)?;
    restore_settings(connection, backup, &mut done)?;
    Ok(done)
}

/// The first half of [`restore`]: the decks and the files, which nothing but the library and the folder holds.
///
/// # Errors
///
/// SQLite fails, or the wall refuses a file (which [`paths::safe`] passed).
pub fn restore_work(
    connection: &Connection,
    root: &DataRoot,
    backup: &Backup,
    now: i64,
) -> Result<Restored, RestoreError> {
    work_on(connection, root, backup, now, cfg!(windows), &Names::default())
}

/// [`restore_work`] by the names Windows has files of, or not.
fn work_on(
    connection: &Connection,
    root: &DataRoot,
    backup: &Backup,
    now: i64,
    windows: bool,
    names: &Names,
) -> Result<Restored, RestoreError> {
    let mut done = Restored::default();
    put_logs(root, backup, now, windows, names, &mut done)?;
    for (name, data) in backup.entries() {
        let route = paths::route(name);
        let file = matches!(route, paths::Route::Ai | paths::Route::File | paths::Route::AiCampaign);
        if let Some(why) = file.then(|| in_the_way(root, name, windows, names)).flatten() {
            done.left.push((name.to_string(), why.to_string()));
            continue;
        }
        match route {
            paths::Route::Deck => match text(data).and_then(backup::deck) {
                Some(deck) if save_deck(connection, &deck, now)? => done.decks += 1,
                Some(_) => {
                    done.left
                        .push((name.to_string(), "its groups, or those of the deck here, do not read".to_string()));
                }
                None => done.left.push((name.to_string(), "not a deck".to_string())),
            },
            paths::Route::Ai | paths::Route::File => {
                let there = put_or_leave(root, name, &as_put_back(name, data), &mut done)?;
                names.made(name);
                done.files += usize::from(there);
            }
            // Its log went first.
            paths::Route::AiCampaign if log_of(name).is_some() => {}
            paths::Route::AiCampaign => {
                let there = put_or_leave(root, name, data, &mut done)?;
                names.made(name);
                done.files += usize::from(there);
            }
            paths::Route::None => {}
        }
    }
    Ok(done)
}

/// The campaign whose log the entry `name` of a backup is.
fn log_of(name: &str) -> Option<&str> {
    swarm_paths::campaign_of_log(name.strip_prefix("ai/")?)
}

/// The logs of a backup's Heavy Swarm campaigns put back, each waiting, paused, for the person's Go on
/// (`SwarmFiles.pauseRestored`). One that came without its log, and has none here, is given one that says no more than that.
fn put_logs(
    root: &DataRoot,
    backup: &Backup,
    now: i64,
    windows: bool,
    names: &Names,
    done: &mut Restored,
) -> Result<(), RestoreError> {
    let campaigns = |name: &str| paths::route(name) == paths::Route::AiCampaign;
    for (name, data) in backup.entries().filter(|(name, _)| campaigns(name)) {
        let own = log_of(name).is_some();
        // A folder beside the campaigns, as a deck's gates have, is none.
        if !own && !name.ends_with("/campaign.json") {
            continue;
        }
        let Some(id) = name.split('/').nth(2) else { continue };
        let log = format!("ai/{}/{id}/log.jsonl", swarm_paths::ROOT);
        if !own && (backup.get(&log).is_some() || root.read(&log).is_ok()) {
            continue;
        }
        // It is said where the rest are put back.
        if in_the_way(root, &log, windows, names).is_some() {
            continue;
        }
        let was = if own { String::from_utf8_lossy(data) } else { Cow::Borrowed("") };
        match campaign_log::paused(&was, now, campaign_log::RESTORED) {
            Ok(text) => {
                let there = put_or_leave(root, &log, text.as_bytes(), done)?;
                names.made(&log);
                done.files += usize::from(own && there);
            }
            Err(why) => done.left.push((name.to_string(), format!("its campaign could not be paused: {}", why.what))),
        }
    }
    Ok(())
}

/// Whether it was saved: not over a deck here whose groups do not read, which would be lost, nor where its own cannot be kept.
fn save_deck(connection: &Connection, deck: &BackupDeck, now: i64) -> Result<bool, RestoreError> {
    let ids = |v: &[i32]| v.iter().copied().map(CardId).collect::<Vec<_>>();
    let cards = Deck { main: ids(&deck.main), extra: ids(&deck.extra), side: ids(&deck.side) };
    match decks::save(connection, &deck.id, &deck.name, &cards, deck.extended.as_ref(), &deck.notes, now) {
        Ok(_) => Ok(true),
        Err(decks::SaveError::Payload(_) | decks::SaveError::Unreadable) => Ok(false),
        Err(decks::SaveError::Sqlite(e)) => Err(RestoreError::Sqlite(e)),
    }
}

/// The second half of [`restore`]: the four settings documents, each decoded and saved over what is stored now; one that
/// does not decode, or whose place here does not read whole, is left and said in `done`. An app that keeps them itself
/// writes what it holds first, and reads them back after.
///
/// # Errors
///
/// SQLite fails.
pub fn restore_settings(connection: &Connection, backup: &Backup, done: &mut Restored) -> Result<(), RestoreError> {
    let mut outcome = |entry: &str, saved: Result<(), prefs::SaveError>| -> Result<(), RestoreError> {
        match saved {
            Ok(()) => done.settings.push(entry.to_string()),
            Err(prefs::SaveError::Sqlite(e)) => return Err(RestoreError::Sqlite(e)),
            Err(why) => done.left.push((entry.to_string(), format!("not saved over the settings here: {why:?}"))),
        }
        Ok(())
    };
    let decoded = |entry: &str| backup.get(entry).and_then(text);
    // What is in the backup and does not read is said: what is here stays, and nobody is told it came back.
    let unread = |entry: &str| (entry.to_string(), "it does not read, so what is here stays".to_string());
    let settings = decoded(backup::NEUE_UI).map(|t| kotlinx::decode::<NeuePreferences>(t, &backup::CONFIG));
    let classic =
        decoded(backup::CLASSIC_UI).map(|t| (t, kotlinx::decode::<UiPreferences>(t, &backup::CONFIG).is_ok()));
    let webs = decoded(backup::WEBS).map(|t| kotlinx::decode::<WebLibrary>(t, &backup::CONFIG));
    let (settings_read, webs_read) = (settings.as_ref().map(Result::is_ok), webs.as_ref().map(Result::is_ok));
    if let Some(Ok(restored)) = settings {
        let here = prefs::neue_ui(connection)?.value;
        outcome(backup::NEUE_UI, prefs::save_neue_ui(connection, &kept_on_this_device(restored, &here)))?;
    }
    if let Some((stored, true)) = classic {
        outcome(backup::CLASSIC_UI, prefs::replace_classic_ui(connection, stored))?;
    }
    if let Some(Ok(from)) = webs {
        let here = prefs::webs(connection)?.value;
        outcome(backup::WEBS, prefs::save_webs(connection, &webs_restored(here, from)))?;
    }
    if let Some(stored) = decoded(backup::PREP) {
        let read = documents::prep(Some(stored));
        // One that does not read is not an empty one: Prep here stays (Kotlin's `PrepCodec.decode` gives the empty one).
        if read.readable {
            outcome(backup::PREP, prefs::save_prep(connection, &read.value))?;
        } else {
            done.left.push(unread(backup::PREP));
        }
    }
    for (entry, bad) in [
        (backup::NEUE_UI, matches!(settings_read, Some(false))),
        (backup::CLASSIC_UI, matches!(classic, Some((_, false)))),
        (backup::WEBS, matches!(webs_read, Some(false))),
    ] {
        if bad {
            done.left.push(unread(entry));
        }
    }
    Ok(())
}

/// What a backup is made with that the database does not say.
#[derive(Debug, Clone)]
pub struct Made<'a> {
    /// The app version writing it.
    pub version: &'a str,
    /// Why, in words: "By hand", "Before restoring".
    pub reason: &'a str,
    /// The device's name.
    pub device: &'a str,
    /// When, in milliseconds.
    pub at: i64,
}

/// Why a backup was not written.
#[derive(Debug)]
pub enum WriteError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// The wall refused a file.
    Wall(Refusal),
    /// A document did not write.
    Encoding(Failure),
    /// The zip did not write.
    Zip(String),
}

impl From<rusqlite::Error> for WriteError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<Failure> for WriteError {
    fn from(error: Failure) -> Self {
        Self::Encoding(error)
    }
}

/// The data folder's folders a backup carries, each with what of it travels (`BackupCenter.write`, pinned).
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn travels(folder: &str, rel: &str) -> bool {
    match folder {
        "ai" => !paths::ai_private(rel) || paths::swarm_backed_up(rel),
        "present" => paths::take_syncs(rel),
        "world" => paths::world_syncs(rel),
        "deckversions" => rel.ends_with(".json"), // Case for case, as Kotlin's `endsWith`.
        "effects" => paths::fx_syncs(rel),
        _ => true,
    }
}

/// The folders, in the order a backup writes them.
const FOLDERS: &[&str] = &["ai", "custom-art", "present", "duel", "world", "shootout", "deckversions", "effects"];

/// `BackupCenter.write`'s zip: every deck, the four settings documents, the folders that travel, and the manifest
/// last.
///
/// # Errors
///
/// SQLite fails, the wall refuses a file, a document does not write, or the zip does not.
pub fn write(connection: &Connection, root: &DataRoot, made: &Made<'_>) -> Result<Vec<u8>, WriteError> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let zipped = |e: zip::result::ZipError| WriteError::Zip(e.to_string());
    let add = |zip: &mut zip::ZipWriter<Cursor<Vec<u8>>>, name: &str, data: &[u8]| -> Result<(), WriteError> {
        zip.start_file(name, options).map_err(zipped)?;
        zip.write_all(data).map_err(|e| WriteError::Zip(e.to_string()))
    };
    let mut deck_count: usize = 0;
    for stored in decks::all(connection)? {
        let e = &stored.entry;
        let ids = |v: &[CardId]| v.iter().map(|id| id.0).collect::<Vec<_>>();
        let deck = BackupDeck {
            id: e.id.clone(),
            name: e.name.clone(),
            main: ids(&e.deck.main),
            extra: ids(&e.deck.extra),
            side: ids(&e.deck.side),
            notes: e.notes.clone(),
            extended: stored.extended.clone(),
            created_at: e.created_at,
            updated_at: e.updated_at,
        };
        add(&mut zip, &format!("decks/{}.json", e.id), backup::deck_text(&deck)?.as_bytes())?;
        deck_count += 1;
    }
    // A document this build cannot read whole goes in as it is stored: as this build reads it, it would be the defaults, or
    // short of what a newer build keeps, and a restore would put that over good settings elsewhere without a word.
    let as_stored = |key: &str| -> Result<Option<String>, WriteError> {
        Ok(prefs::get(connection, key)?.filter(|text| prefs::kept_as_it_is(key, text).is_some()))
    };
    let neue = match as_stored(documents::NEUE_UI)? {
        Some(text) => text,
        None => kotlinx::encode(&prefs::neue_ui(connection)?.value, &backup::CONFIG)?,
    };
    add(&mut zip, backup::NEUE_UI, neue.as_bytes())?;
    let classic = prefs::classic_ui(connection)?.value;
    add(&mut zip, backup::CLASSIC_UI, kotlinx::encode(&classic, &backup::CONFIG)?.as_bytes())?;
    let webs = match as_stored(documents::WEBS)? {
        Some(text) => text,
        None => kotlinx::encode(&prefs::webs(connection)?.value, &backup::CONFIG)?,
    };
    add(&mut zip, backup::WEBS, webs.as_bytes())?;
    let prep = match as_stored(documents::PREP)? {
        Some(text) => text,
        None => documents::prep_text(&prefs::prep(connection)?.value)?,
    };
    add(&mut zip, backup::PREP, prep.as_bytes())?;
    let mut file_count: usize = 0;
    for folder in FOLDERS {
        for name in root.files(folder).map_err(WriteError::Wall)? {
            let rel = name.strip_prefix(&format!("{folder}/")).unwrap_or(&name);
            if travels(folder, rel) {
                add(&mut zip, &name, &root.read(&name).map_err(WriteError::Wall)?)?;
                file_count += 1;
            }
        }
    }
    let manifest = BackupManifest {
        format: 1,
        app: String::from("Neue Master Tool"),
        version: made.version.to_string(),
        at: made.at,
        reason: made.reason.to_string(),
        device: made.device.to_string(),
        decks: i32::try_from(deck_count).unwrap_or(i32::MAX),
        files: i32::try_from(file_count).unwrap_or(i32::MAX),
    };
    add(&mut zip, backup::MANIFEST, backup::manifest_text(&manifest)?.as_bytes())?;
    Ok(zip.finish().map_err(zipped)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::ai::swarm::campaign;
    use neue_core::json::{self, Element};

    fn store(dir: &std::path::Path) -> (Connection, DataRoot) {
        let root = DataRoot::open_at(&dir.join("data")).expect("a data folder");
        let connection = crate::open(&root).expect("the database");
        (connection, root)
    }

    fn made(reason: &str) -> Made<'_> {
        Made { version: "0.0.1", reason, device: "made-up", at: 1000 }
    }

    /// A zip of `entries`, written as Java writes one: deflated, in order.
    fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            zip.start_file(*name, options).expect("an entry");
            zip.write_all(data).expect("its bytes");
        }
        zip.finish().expect("a zip").into_inner()
    }

    #[test]
    fn a_backup_written_restores_into_another_store_as_it_was() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (from, from_root) = store(&dir.path().join("a"));
        let Element::Object(payload) = json::parse_strict(r#"{"groups":{"x":1},"later":[1]}"#).expect("JSON") else {
            panic!("an object")
        };
        let deck = Deck { main: vec![CardId(1), CardId(1)], extra: vec![CardId(2)], side: vec![] };
        decks::save(&from, "d1", "Made-up", &deck, Some(&payload), "notes", 50).expect("a deck");
        let mut ui = prefs::neue_ui(&from).expect("read").value;
        ui.scale = 1.25;
        ui.foil = String::from("made-up");
        prefs::save_neue_ui(&from, &ui).expect("settings");
        from_root.create_dir("duel/replays").expect("a folder");
        from_root.write("duel/replays/r1.json", b"{\"r\":1}").expect("a replay");
        from_root.create_dir("ai").expect("a folder");
        from_root.write("ai/MEMORY.md", b"- kept\n").expect("notes");
        from_root.write("ai/credentials.json", b"key").expect("a key");
        from_root.create_dir("operator").expect("a folder");
        from_root.write("operator/log.jsonl", b"{}").expect("a log");
        from_root.create_dir("deckversions/d1").expect("a folder");
        from_root.write("deckversions/d1/p1.json", b"{}").expect("a version");
        from_root.write("deckversions/d1/p1.txt", b"x").expect("not a version");

        let bytes = write(&from, &from_root, &made("By hand")).expect("written");
        let backup = read(&bytes).expect("read");
        assert_eq!(manifest_in(Cursor::new(&bytes)).as_ref(), Some(&backup.manifest), "read alone, the same");
        assert_eq!(manifest_in(Cursor::new(b"not a zip")), None);
        assert_eq!(backup.manifest.decks, 1);
        assert_eq!(backup.manifest.files, 3, "the replay, the notes and the version");
        assert_eq!(backup.entries().last().map(|(n, _)| n), Some("manifest.json"), "the manifest last");
        assert!(backup.get("ai/credentials.json").is_none(), "never a key");
        assert!(backup.get("operator/log.jsonl").is_none(), "nor what Claude did here");
        assert!(backup.get("deckversions/d1/p1.txt").is_none());

        let (to, to_root) = store(&dir.path().join("b"));
        let done = restore(&to, &to_root, &backup, 900).expect("restored");
        assert_eq!((done.decks, done.files), (1, 3));
        let back = decks::by_id(&to, "d1").expect("asked").expect("the deck");
        assert_eq!(
            (back.entry.name.as_str(), &back.entry.deck, back.entry.notes.as_str()),
            ("Made-up", &deck, "notes")
        );
        assert_eq!(back.extended.as_ref(), Some(&payload), "its payload's unknown keys too");
        assert_eq!((back.entry.created_at, back.entry.updated_at), (900, 900), "its times are not restored");
        let settings = prefs::neue_ui(&to).expect("read").value;
        assert_eq!((settings.scale, settings.foil.as_str()), (1.25, "made-up"));
        assert_eq!(to_root.read("duel/replays/r1.json").expect("the replay"), b"{\"r\":1}");
        assert_eq!(to_root.read("ai/MEMORY.md").expect("the notes"), b"- kept\n");
    }

    #[test]
    fn a_document_this_build_cannot_read_whole_is_backed_up_as_it_is_stored() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let kept = [
            (documents::NEUE_UI, backup::NEUE_UI, r#"{"scale":1.25,"fromLater":[1]}"#),
            (documents::WEBS, backup::WEBS, r#"{"webs":"in another shape"}"#),
            (documents::PREP, backup::PREP, r#"{"events": cut off"#),
        ];
        for (key, _, text) in kept {
            prefs::upsert(&connection, key, text).expect("stored");
        }
        let backup = read(&write(&connection, &root, &made("By hand")).expect("written")).expect("a backup");
        for (_, entry, text) in kept {
            assert_eq!(backup.get(entry).map(String::from_utf8_lossy).as_deref(), Some(text), "{entry}");
        }
        // Restored over good Prep, one that does not read leaves it.
        let (to, to_root) = store(&dir.path().join("b"));
        let good = r#"{"events":[],"active":"e1"}"#;
        prefs::upsert(&to, documents::PREP, good).expect("stored");
        restore(&to, &to_root, &backup, 5).expect("restored");
        assert_eq!(prefs::prep(&to).expect("read").value.active.as_deref(), Some("e1"));
    }

    #[test]
    fn a_settings_document_that_does_not_read_is_said_and_the_one_here_stays() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let webs = r#"{"webs":[{"id":"w1","name":"Lake","entries":[]}]}"#;
        prefs::upsert(&connection, documents::WEBS, webs).expect("stored");
        let bad = |entry: &str| (entry.to_string(), b"[not one]".as_slice());
        let entries = [backup::NEUE_UI, backup::CLASSIC_UI, backup::WEBS, backup::PREP].map(bad);
        let mut files: Vec<(&str, &[u8])> = entries.iter().map(|(name, bytes)| (name.as_str(), *bytes)).collect();
        files.push(("manifest.json", br#"{"format":1,"version":"1.0.69"}"#));
        let done = restore(&connection, &root, &read(&zipped(&files)).expect("a backup"), 5).expect("restored");
        let mut left: Vec<&str> = done.left.iter().map(|(name, _)| name.as_str()).collect();
        left.sort_unstable();
        let mut all = [backup::NEUE_UI, backup::CLASSIC_UI, backup::WEBS, backup::PREP];
        all.sort_unstable();
        assert_eq!((left.as_slice(), done.settings.len()), (all.as_slice(), 0));
        assert_eq!(prefs::webs(&connection).expect("read").value.webs.len(), 1, "the webs here stay");
    }

    #[test]
    fn this_devices_own_settings_stay() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let mut here = prefs::neue_ui(&connection).expect("read").value;
        here.operator.on = true;
        here.ai.heavy_swarm = true;
        here.sync.service = String::from("folder");
        prefs::save_neue_ui(&connection, &here).expect("settings");
        let backed = br#"{"theme":"INK","operator":{"on":false,"door":true},"ai":{"heavySwarm":false,"name":"Made-up"},"sync":{"service":"off"}}"#;
        let manifest = br#"{"format":1,"version":"1.0.69"}"#;
        let bytes = zipped(&[
            ("prefs/neue.ui.json", backed),
            ("ai/swarm/c1/drafts/x.json", b"{}"),
            ("secrets/key.bin", b"key"),
            ("operator/log.jsonl", b"{}"),
            ("duel/../escape.json", b"{}"),
            ("decks/bad.json", b"not json"),
            ("manifest.json", manifest),
        ]);
        let done = restore(&connection, &root, &read(&bytes).expect("a backup"), 5).expect("restored");
        let after = prefs::neue_ui(&connection).expect("read").value;
        assert_eq!(after.ai.name, "Made-up", "the backup's settings");
        assert!(after.operator.on && after.ai.heavy_swarm && after.sync.service == "folder", "this device's own kept");
        assert!(!after.operator.door, "the door kept as here, never opened by a restore");
        assert_eq!(done.files, 0);
        assert!(done.left.iter().any(|(n, _)| n == "decks/bad.json"));
        assert!(root.read("operator/log.jsonl").is_err(), "what the operator wrote is this device's");
        assert!(root.read("secrets/key.bin").is_err() && root.files("ai").expect("listed").is_empty());
    }

    #[test]
    fn a_campaign_comes_back_with_its_record_and_waits_for_the_person() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (from, from_root) = store(&dir.path().join("a"));
        let begun = campaign_log::line(&campaign_log::entry(7, 5, campaign_log::kinds::RESUMED, "")).expect("a line");
        // Cut off in its last line, as a crash leaves it.
        let log = format!("{begun}{{\"n\":8,\"at\":6,\"ki");
        let kept = [
            ("ai/swarm/c1/campaign.json", "{\"id\":\"c1\"}"),
            ("ai/swarm/c1/journal.jsonl", "{\"n\":1}\n"),
            ("ai/swarm/c1/gates.jsonl", "{\"n\":2}\n"),
            ("ai/swarm/c1/log.jsonl", log.as_str()),
            ("ai/swarm/c2/campaign.json", "{\"id\":\"c2\"}"),
            // No campaign: what its gates said of a deck, and what the person kept by hand.
            ("ai/swarm/gates-d1/gates.jsonl", "{\"n\":3}\n"),
            ("ai/swarm/hand-d1/journal.jsonl", "{\"n\":4}\n"),
        ];
        for (name, text) in kept.iter().chain(&[("ai/swarm/c1/drafts/d.json", "{}"), ("ai/swarm/desk-id", "desk-1")]) {
            put(&from_root, name, text.as_bytes()).expect("written");
        }
        let backup = read(&write(&from, &from_root, &made("By hand")).expect("written")).expect("read");
        let (to, to_root) = store(&dir.path().join("b"));
        // The same campaign at work here: what the backup holds takes its place, and that waits too.
        put(&to_root, "ai/swarm/c1/log.jsonl", begun.as_bytes()).expect("written");
        let done = restore(&to, &to_root, &backup, 900).expect("restored");
        assert_eq!((done.files, done.left.len()), (kept.len(), 0));
        let text = |name: &str| String::from_utf8(to_root.read(name).expect(name)).expect("words");
        for (name, was) in kept.iter().filter(|(name, _)| !name.ends_with("log.jsonl")) {
            assert_eq!(text(name), *was, "{name}");
        }
        assert!(text("ai/swarm/c1/log.jsonl").starts_with(&format!("{log}\n")), "nothing of its log is lost");
        for (id, lines, n) in [("c1", 2, 8), ("c2", 1, 1)] {
            let all = campaign_log::read(Some(&text(&format!("ai/swarm/{id}/log.jsonl"))));
            let last = all.last().expect("a line");
            assert_eq!(
                (all.len(), last.n, last.at, last.why.as_str()),
                (lines, n, 900, campaign_log::RESTORED),
                "{id}"
            );
            assert_eq!(campaign_log::fold(&all, &|_| String::new()).state, campaign::PAUSED, "{id}");
        }
        assert!(to_root.read("ai/swarm/c1/drafts/d.json").is_err() && to_root.read("ai/swarm/desk-id").is_err());
        for none in ["gates-d1", "hand-d1"] {
            assert!(
                to_root.read(&format!("ai/swarm/{none}/log.jsonl")).is_err(),
                "{none} is no campaign, and has no log"
            );
        }
    }

    #[test]
    fn a_log_here_is_kept_when_the_backup_has_the_campaign_without_one() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let here = campaign_log::paused("", 5, "the person's own").expect("a line");
        put(&root, "ai/swarm/c1/log.jsonl", here.as_bytes()).expect("written");
        let bytes = zipped(&[("ai/swarm/c1/campaign.json", b"{}"), ("manifest.json", br#"{"format":1}"#)]);
        restore(&connection, &root, &read(&bytes).expect("one"), 900).expect("restored");
        assert_eq!(root.read("ai/swarm/c1/log.jsonl").expect("its log"), here.as_bytes());
    }

    /// A backup made on a Mac may hold a file of a name that Windows has none of: the rest comes back all the same (B572).
    #[test]
    fn a_file_windows_has_no_name_for_stops_nothing_there() {
        let odd = ["ai/con.md", "world/w1/files/lpt1/x.js", "world/w1/files/a dot at its end."];
        let mut entries: Vec<(&str, &[u8])> = odd.iter().map(|name| (*name, &b"made up"[..])).collect();
        entries.extend([("ai/MEMORY.md", &b"- kept"[..]), ("manifest.json", br#"{"format":1}"#)]);
        let backup = read(&zipped(&entries)).expect("one");
        for windows in [true, false] {
            // A computer with Windows writes none of them, whatever this one is asked to be.
            if cfg!(windows) && !windows {
                continue;
            }
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (connection, root) = store(dir.path());
            let done = work_on(&connection, &root, &backup, 900, windows, &Names::default()).expect("restored");
            assert_eq!(root.read("ai/MEMORY.md").expect("the rest"), b"- kept");
            let left: Vec<(&str, &str)> = done.left.iter().map(|(name, why)| (name.as_str(), why.as_str())).collect();
            assert_eq!(left, if windows { odd.map(|name| (name, UNNAMED)).to_vec() } else { Vec::new() });
            assert_eq!(done.files, if windows { 1 } else { 4 });
        }
    }

    /// Of two whose names differ only in capitals a PC holds one: the second is left out by name, and none here is written over.
    #[test]
    fn a_file_that_differs_in_capitals_alone_is_left_out() {
        let at = "world/w1/files";
        let all =
            ["Notes.md", "notes.md", "here.md", "after.md"].map(|name| (format!("{at}/{name}"), format!("of {name}")));
        let mut entries: Vec<(&str, &[u8])> = all.iter().map(|(name, text)| (name.as_str(), text.as_bytes())).collect();
        entries.push(("manifest.json", br#"{"format":1}"#));
        let backup = read(&zipped(&entries)).expect("one");
        for folds in [true, false] {
            // A disk that has one file for both has one, whatever it is taken for.
            if cfg!(any(windows, target_os = "macos")) && !folds {
                continue;
            }
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (connection, root) = store(dir.path());
            put(&root, &format!("{at}/Here.md"), b"written since").expect("written");
            let done = work_on(&connection, &root, &backup, 900, false, &Names::new(folds)).expect("restored");
            let left: Vec<(&str, &str)> = done.left.iter().map(|(name, why)| (name.as_str(), why.as_str())).collect();
            let second = [("world/w1/files/notes.md", FOLDED), ("world/w1/files/here.md", FOLDED)];
            assert_eq!(left, if folds { second.to_vec() } else { Vec::new() });
            for (name, text) in &all {
                let held = root.list(at).expect("listed").contains(&name[at.len() + 1..].to_string());
                assert_eq!(held, !left.iter().any(|(out, _)| out == name), "{name}");
                assert!(!held || root.read(name).expect("read") == text.as_bytes(), "{name}");
            }
            assert_eq!(root.read(&format!("{at}/Here.md")).expect("still here"), b"written since");
        }
    }

    /// B1085: a file here that cannot be replaced stopped the restore: nothing after it came back, nor the settings.
    #[test]
    fn a_file_that_is_held_is_left_out_and_said() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (_connection, root) = store(dir.path());
        // What no system puts a file over.
        root.create_dir("ai/a.md/in it").expect("made");
        let mut done = Restored::default();
        assert!(!put_or_leave(&root, "ai/a.md", b"from the backup", &mut done).expect("it goes on"));
        assert_eq!(done.left, [("ai/a.md".to_string(), HELD.to_string())]);
        assert!(put_or_leave(&root, "ai/b.md", b"from the backup", &mut done).expect("written"));
        assert_eq!((root.read("ai/b.md").expect("read"), done.left.len()), (b"from the backup".to_vec(), 1));
    }

    /// The whole of it, as Windows refuses a file another program has open.
    #[cfg(windows)]
    #[test]
    fn a_file_another_program_has_open_stays_and_the_rest_comes_back() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        put(&root, "world/w1/files/a.js", b"here").expect("written");
        let at = root.file_path("world/w1/files/a.js").expect("its place");
        let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(at).expect("held");
        let entries: [(&str, &[u8]); 3] = [
            ("world/w1/files/a.js", b"from the backup"),
            ("world/w1/files/b.js", b"from the backup"),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let done = restore(&connection, &root, &read(&zipped(&entries)).expect("one"), 900).expect("restored");
        drop(held);
        assert_eq!(done.left, [("world/w1/files/a.js".to_string(), HELD.to_string())]);
        assert_eq!(root.read("world/w1/files/a.js").expect("read"), b"here");
        assert_eq!(root.read("world/w1/files/b.js").expect("read"), b"from the backup");
    }

    /// A restore that stops half-way leaves no campaign that runs: its log is down, and paused, before anything else of it.
    #[test]
    fn a_campaign_waits_already_when_the_restore_stops_at_its_first_file() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let begun = campaign_log::line(&campaign_log::entry(1, 5, campaign_log::kinds::RESUMED, "")).expect("a line");
        // No system takes a name this long, so the disk refuses the first file that is put back.
        let first = format!("ai/decks/{}.md", "d".repeat(300));
        let entries: [(&str, &[u8]); 4] = [
            (&first, b"what Ai kept"),
            ("ai/swarm/c1/campaign.json", b"{}"),
            ("ai/swarm/c1/log.jsonl", begun.as_bytes()),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let stopped = restore(&connection, &root, &read(&zipped(&entries)).expect("one"), 900);
        assert!(matches!(stopped, Err(RestoreError::Wall(_))), "the restore stops there");
        assert!(root.read("ai/swarm/c1/campaign.json").is_err(), "nothing after it was put back");
        let log = root.read("ai/swarm/c1/log.jsonl").expect("its log is down");
        let all = campaign_log::read(Some(&String::from_utf8_lossy(&log)));
        assert_eq!(campaign_log::fold(&all, &|_| String::new()).state, campaign::PAUSED);
    }

    /// Every file under `dir`, by its path from there.
    fn under(dir: &std::path::Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut folders = vec![dir.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).expect("listed") {
                let path = entry.expect("one").path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    found.push(path.strip_prefix(dir).expect("under it").to_string_lossy().into_owned());
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn nothing_a_backup_names_is_written_but_where_its_kind_is_kept() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(&dir.path().join("data"));
        let before = under(dir.path());
        let outside = dir.path().join("abs.json").to_string_lossy().into_owned();
        let names = [
            outside.as_str(),
            "../escape.json",
            "duel/../../escape.json",
            "duel/replays/../../../escape.json",
            "duel\\..\\..\\escape.json",
            "C:/escape.json",
            "C:escape.json",
            "duel/C:/escape.json",
            "duel//escape.json",
            "duel/./escape.json",
            "duel/escape.json/",
            "/duel/escape.json",
            "duel/nul\0.json",
            "neue_master_tool.db",
            "kai_master_tool.db",
            "secrets/key.bin",
            "browser/cookies",
            "ai/credentials.json",
            "ai/../secrets/key.bin",
            "logs/neue.log",
            "backups/x.nmtbackup",
            "loose.json",
        ];
        for name in names {
            let bytes = zipped(&[(name, b"{}"), ("manifest.json", br#"{"format":1}"#)]);
            // One the archive itself refuses is no backup; one it holds puts nothing down.
            let Ok(backup) = read(&bytes) else { continue };
            let done = restore(&connection, &root, &backup, 5).expect("restored");
            assert_eq!((done.files, done.decks), (0, 0), "{name:?}");
            assert_eq!(under(dir.path()), before, "{name:?}");
        }
        // A folder's own kind is still put back.
        let bytes = zipped(&[("duel/replays/r1.json", b"{}"), ("manifest.json", br#"{"format":1}"#)]);
        assert_eq!(restore(&connection, &root, &read(&bytes).expect("one"), 5).expect("restored").files, 1);
    }

    #[test]
    fn a_zip_without_a_manifest_is_not_a_backup() {
        assert!(matches!(read(b"not a zip"), Err(ReadError::Zip(_))));
        assert!(matches!(read(&zipped(&[("decks/d1.json", b"{}")])), Err(ReadError::NotABackup)));
        assert!(matches!(read(&zipped(&[("manifest.json", b"[]")])), Err(ReadError::NotABackup)));
    }

    #[test]
    fn a_backup_out_of_all_proportion_is_refused_before_it_fills_the_memory() {
        let manifest = br#"{"format":1,"app":"Neue Master Tool","version":"1","at":1,"reason":"","device":""}"#;
        let nothing = vec![0_u8; 1024 * 1024];
        let bytes = zipped(&[("duel/a.json", &nothing), ("duel/b.json", &nothing), ("manifest.json", manifest)]);
        let all = 2 * nothing.len() as u64 + manifest.len() as u64;
        let room = Room { left: all, entry: nothing.len() as u64, entries: 3 };
        assert_eq!(read_within(&bytes, room).expect("it fits to the byte").entries().count(), 3);
        let refused =
            |room: Room| matches!(read_within(&bytes, room), Err(ReadError::Zip(why)) if why == Room::TOO_MUCH);
        for left in [0, 100, nothing.len() as u64, all - 1] {
            assert!(refused(Room { left, ..room }), "{left}");
        }
        assert!(refused(Room { entry: room.entry - 1, ..room }) && refused(Room { entries: 2, ..room }));
        assert_eq!(Room::of(100).left, 100 * Room::GROWS + Room::SPARE);
        assert_eq!(Room::of(usize::MAX).left, Room::WHOLE);
        // Ordinary contents, packed as small as they go, have room to spare.
        assert!(read(&bytes).is_ok());
    }

    /// Two gigabytes agreed to on one device are not agreed to on another, and none under way is stopped by a file.
    #[test]
    fn the_card_pictures_are_asked_about_on_each_device() {
        let settings = |on: bool| NeuePreferences { hd_art: on, ..kotlinx::constant("{}") };
        for (here, there) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(kept_on_this_device(settings(there), &settings(here)).hd_art, here);
        }
    }

    #[test]
    fn a_restore_keeps_what_is_this_device_s_of_ai() {
        use neue_core::sync::synced_prefs::{AI_DEVICE, AI_SYNCED};
        let settings = |text: &str| kotlinx::decode::<NeuePreferences>(text, &backup::CONFIG).expect("settings");
        let fields = |ai: &AiPrefs| match json::parse_strict(&kotlinx::encode(ai, &backup::CONFIG).expect("text")) {
            Ok(Element::Object(fields)) => fields,
            other => panic!("{other:?}"),
        };
        let here = settings(
            r#"{"ai":{"name":"Here","connections":[{"id":"a","provider":"p"}],"active":"a",
                "tiers":{"write":"ask","outward":"off","destructive":"ask"}}}"#,
        );
        let words = r#"{"scale":1.25,"foil":"backed","renderer":"software","restGiveBack":false,"ai":{"enabled":false,"name":"Backed",
            "connections":[{"id":"b","provider":"q","baseUrl":"https://example.org","program":"/x"}],"active":"b","effort":"high",
            "alwaysAllow":true,"panelOpen":true,"panelWidth":500.0,"introSeen":true,"voiceModel":"small","uses":4,"takeover":"seen",
            "courseBrowser":"/y","sleepConnection":"b","routeConnections":{"scout":"b"},"heavySwarm":true,"swarmKeepAwake":true,
            "swarmLoginStart":true,"tiers":{"write":"allow","outward":"allow","destructive":"allow"}},
            "lab":{"allowed":true,"runCents":9000}}"#;
        let from = settings(words);
        let back = kept_on_this_device(from.clone(), &here);
        assert_eq!((back.foil.as_str(), back.ai.name.as_str()), ("backed", "Backed"), "the rest is the backup's");
        assert!(back.lab == here.lab && from.lab != here.lab);
        assert!(back.renderer == here.renderer && from.renderer != here.renderer && back.rest_give_back);
        let (was, now, theirs) = (fields(&here.ai), fields(&back.ai), fields(&from.ai));
        let guards = ["alwaysAllow", "tiers"];
        // Sync's own list, so a field added there is kept by a restore too. A null is left out of the text.
        for field in AI_DEVICE.iter().copied().chain(guards) {
            assert_ne!(theirs.get(field), was.get(field), "{field}: the backup's is another, or this proves nothing");
            assert_eq!(now.get(field), was.get(field), "{field}");
        }
        for field in AI_SYNCED.iter().filter(|field| !guards.contains(field)) {
            assert_eq!(now.get(field), theirs.get(field), "{field}");
        }
        // Where Ai was never set up it still is not, and the person is told.
        let new = kept_on_this_device(from, &settings("{}"));
        assert!(new.ai.connections.is_empty() && new.ai.active.is_none() && !new.ai.always_allow);
        let manifest: &[u8] = br#"{"version":"1"}"#;
        let made =
            read(&zipped(&[(backup::NEUE_UI, words.as_bytes()), (backup::MANIFEST, manifest)])).expect("a backup");
        assert!(to_connect(&made, &settings("{}")) && !to_connect(&made, &here));
        let bare = read(&zipped(&[(backup::MANIFEST, manifest)])).expect("a backup");
        assert!(!to_connect(&bare, &settings("{}")));
    }

    #[test]
    fn what_ai_may_do_is_the_stricter_of_both() {
        let may = |tiers: &str, always: bool| {
            let text = format!(r#"{{"ai":{{"alwaysAllow":{always},"tiers":{tiers}}}}}"#);
            kotlinx::decode::<NeuePreferences>(&text, &backup::CONFIG).expect("settings")
        };
        let strict = may(r#"{"write":"ask","outward":"off","destructive":"off"}"#, false);
        let loose = may(r#"{"write":"allow","outward":"allow","destructive":"ask"}"#, true);
        // A new computer keeps what the person turned off before, and a file never loosens this one.
        for back in [kept_on_this_device(strict.clone(), &loose), kept_on_this_device(loose.clone(), &strict)] {
            assert!(back.ai.tiers == strict.ai.tiers && !back.ai.always_allow);
        }
        assert!(kept_on_this_device(loose.clone(), &loose).ai.always_allow, "said on both");
        let one = may(r#"{"write":"off","outward":"allow"}"#, false);
        let each = kept_on_this_device(one, &may(r#"{"write":"allow","outward":"ask"}"#, false)).ai.tiers;
        assert_eq!((each.write.as_str(), each.outward.as_str()), ("off", "ask"), "each by itself");
    }

    #[test]
    fn a_course_being_studied_waits() {
        let text = |state: &str| {
            format!(r#"{{"id":"c","start":"https://example.org/course","title":"Made up","state":"{state}"}}"#)
        };
        let path = "ai/courses/c/course.json";
        let state = |words: &str| {
            let back = as_put_back(path, words.as_bytes()).into_owned();
            course::read(Some(std::str::from_utf8(&back).expect("text"))).expect("a course")
        };
        let waits = state(&text("STUDYING"));
        assert!(waits.state == course::CourseState::Paused && waits.title == "Made up");
        assert_eq!(state(&text("DONE")).state, course::CourseState::Done);
        for name in [path, "ai/MEMORY.md", "duel/replays/r.json"] {
            assert_eq!(&*as_put_back(name, b"not a course"), b"not a course", "{name}");
        }
        assert_eq!(&*as_put_back("ai/other.json", text("STUDYING").as_bytes()), text("STUDYING").as_bytes());
    }

    #[test]
    fn webs_from_a_backup_take_the_place_of_their_own_and_the_rest_stay() {
        let lib = |text: &str| kotlinx::decode::<WebLibrary>(text, &backup::CONFIG).expect("a library");
        let here = lib(
            r#"{"webs":[{"id":"w1","name":"Here","entries":[{"deckId":"d1"},{"deckId":"d2"}]},{"id":"w2","name":"Kept","entries":[{"deckId":"d3"}]}]}"#,
        );
        let from =
            lib(r#"{"webs":[{"id":"w2","name":"Backed","entries":[{"deckId":"d2"}]},{"id":"w3","name":"New"}]}"#);
        let restored = webs_restored(here, from);
        let names: Vec<&str> = restored.webs.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Here", "Backed", "New"]);
        let decks: Vec<&str> = restored.webs[0].entries.iter().map(|e| e.deck_id.as_str()).collect();
        assert_eq!(decks, ["d1"], "a deck the backup's web holds leaves the others");
    }
}
