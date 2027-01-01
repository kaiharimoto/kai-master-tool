//! A `.nmtbackup` read, restored and written as the Kotlin app does it (`BackupCenter`, `docs/formats/NMTBACKUP.md`).
//!
//! A restore puts each entry back by its name ([`paths::route`]): a deck through the library, a file at its place in the
//! data folder through the wall's doors, and the four settings documents decoded and saved, Neue's keeping this
//! device's own parts. Two differences from Kotlin, both on the side of keeping what is there: a settings document is
//! not saved over one the preview cannot read whole ([`prefs::SaveError`]), and a Heavy Swarm campaign's log is written with
//! the line that pauses it already in it, and first of its files, so that a restore cut off anywhere never leaves one that runs.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read as _, Write as _};

use neue_core::ai::course::course;
use neue_core::ai::crew::schedules;
use neue_core::ai::lint::rule;
use neue_core::ai::swarm::{campaign_log, day_stop, swarm_paths};
use neue_core::ai::tool_tiers::stricter;
use neue_core::backup::paths::OfTable;
use neue_core::backup::{self, BackupDeck, BackupManifest, paths};
use neue_core::duel::net::net_replay;
use neue_core::kotlinx::{self, Failure};
use neue_core::model::card::{CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::stored::documents;
use neue_core::stored::generated::{AiPrefs, NeuePreferences, PrepDoc, TierPrefs, UiPreferences, WebLibrary};
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::sync_merges;
use neue_profile::names::Names;
use neue_profile::together::{self, Together};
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
    /// What is in it does not read: it is damaged.
    Zip(String),
    /// It holds far more than a file of its size should (`BackupRoom.TOO_MUCH`).
    TooMuch,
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
        self.entries = self.entries.checked_sub(1).ok_or(ReadError::TooMuch)?;
        if bytes as u64 > self.next() {
            return Err(ReadError::TooMuch);
        }
        self.left -= bytes as u64;
        Ok(())
    }
}

/// The entries of a backup as they are met: a key given twice keeps its first place and its last bytes.
#[derive(Default)]
struct Entries {
    all: Vec<(String, Vec<u8>)>,
    places: HashMap<String, usize>,
}

impl Entries {
    fn met(&mut self, name: String, data: Vec<u8>) {
        if let Some(place) = self.places.get(&name) {
            self.all[*place].1 = data;
        } else {
            self.places.insert(name.clone(), self.all.len());
            self.all.push((name, data));
        }
    }
}

/// `BackupCenter.unzip` and its manifest. A file whose contents are out of all proportion to it is refused as they are read.
///
/// The zip's own list of its entries is what is read by; where it does not read, as in a file cut short at its end, the entries
/// themselves are walked from the first, each held to what is said of it as ever ([`walked`]).
///
/// # Errors
///
/// An entry that does not read, contents out of proportion, or no manifest that reads.
pub fn read(bytes: &[u8]) -> Result<Backup, ReadError> {
    read_within(bytes, Room::of(bytes.len()))
}

/// [`read`], with `room` for all that is in it together.
fn read_within(bytes: &[u8], mut room: Room) -> Result<Backup, ReadError> {
    let zip_error = |e: zip::result::ZipError| ReadError::Zip(e.to_string());
    let mut entries = Entries::default();
    if let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) {
        for i in 0..archive.len() {
            let file = archive.by_index(i).map_err(zip_error)?;
            let (folder, name) = (file.is_dir(), file.name().map_err(zip_error)?.into_owned());
            let mut data = Vec::new();
            file.take(room.next() + 1).read_to_end(&mut data).map_err(|e| ReadError::Zip(e.to_string()))?;
            room.take(data.len())?;
            if !folder {
                entries.met(name, data);
            }
        }
    } else {
        walked(bytes, &mut room, &mut |name, data| entries.met(name, data))?;
    }
    let entries = entries.all;
    let manifest = entries
        .iter()
        .find(|(n, _)| n == backup::MANIFEST)
        .and_then(|(_, data)| std::str::from_utf8(data).ok())
        .and_then(backup::manifest)
        .ok_or(ReadError::NotABackup)?;
    Ok(Backup { manifest, entries })
}

/// What still reads of a damaged backup.
#[derive(Debug, Clone)]
pub struct Rest {
    /// All that reads of it. What it says of itself is empty where that is lost: it was made at no time.
    pub backup: Backup,
    /// The entries that do not read, by name, but for those of what is left out whole.
    pub damaged: Vec<String>,
    /// How many Heavy Swarm campaigns are left out whole, and how many course studies: each is safe only with all of its files.
    pub campaigns: usize,
    /// The course studies.
    pub courses: usize,
    /// Whether the file ends before it should, so that nobody can say what else was in it.
    pub cut: bool,
}

impl Rest {
    /// How many decks still read as decks.
    #[must_use]
    pub fn decks(&self) -> usize {
        let decks = self.backup.entries().filter(|(name, _)| paths::route(name) == paths::Route::Deck);
        decks.filter(|(_, data)| text(data).and_then(backup::deck).is_some()).count()
    }
}

/// Where the course studies are, each in a folder of its own.
const COURSES: &str = "ai/courses/";

/// The folder of the campaign or the course study the entry `name` is of.
fn whole_of(name: &str) -> Option<&str> {
    let rest = |within: usize| name.get(within..)?.find('/').and_then(|ends| name.get(..within + ends));
    if name.starts_with(COURSES) {
        return rest(COURSES.len());
    }
    campaign_of(name).and_then(|_| rest("ai//".len() + swarm_paths::ROOT.len()))
}

/// The folders of `entries` that are safe only as a whole and are not whole: a campaign whose log is lost would run again and spend, and a
/// course study goes by its `course.json`, which counts chapters as noted whose notes are files of their own. One is broken by any of
/// its files that is `damaged`, a campaign by a log that is not there, and in a file that was `cut` the one it was cut in, whose files stand together.
fn broken_wholes(entries: &[(String, Vec<u8>)], damaged: &[String], cut: bool) -> HashSet<String> {
    let named = |of: &str, file: &str| entries.iter().any(|(name, _)| name.strip_prefix(of) == Some(file));
    let mut broken: HashSet<String> = damaged.iter().filter_map(|name| whole_of(name)).map(str::to_string).collect();
    let campaigns = entries.iter().filter_map(|(name, _)| name.strip_suffix("/campaign.json"));
    broken.extend(campaigns.filter(|of| !named(of, "/log.jsonl")).map(str::to_string));
    let last = entries.last().filter(|_| cut).and_then(|(name, _)| whole_of(name));
    broken.extend(last.map(str::to_string));
    broken
}

/// [`read`] of a backup that is damaged: all of it that reads, each entry held to its length and its sum as ever, and what does not
/// by name. By the zip's own list one entry that does not read costs that entry alone. Without the list, as in a file cut short,
/// nothing after the first that does not read can be found.
///
/// # Errors
///
/// Contents out of proportion, nothing in it that reads, or nothing that shows it is a backup.
pub fn read_rest(bytes: &[u8]) -> Result<Rest, ReadError> {
    rest_within(bytes, Room::of(bytes.len()))
}

/// [`read_rest`], with `room` for all that is in it together.
fn rest_within(bytes: &[u8], mut room: Room) -> Result<Rest, ReadError> {
    let (mut entries, mut damaged, mut cut) = (Entries::default(), Vec::new(), false);
    if let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) {
        for i in 0..archive.len() {
            let called = archive.name_for_index(i).and_then(Result::ok).map(Cow::into_owned);
            let mut data = Vec::new();
            let read = archive.by_index(i).ok().and_then(|file| {
                let folder = file.is_dir();
                file.take(room.next() + 1).read_to_end(&mut data).ok().map(|_| folder)
            });
            // What a damaged one unpacked to counts too.
            room.take(data.len())?;
            match (read, called) {
                (Some(true), _) => {}
                (Some(false), Some(name)) => entries.met(name, data),
                (_, name) => damaged.push(name.unwrap_or_default()),
            }
        }
    } else {
        match walked(bytes, &mut room, &mut |name, data| entries.met(name, data)) {
            Err(ReadError::Zip(_)) => cut = true,
            other => other?,
        }
    }
    let mut entries = entries.all;
    let said_whole = entries.iter().any(|(name, _)| name == backup::MANIFEST) || !damaged.is_empty();
    // It is written last, so a file with none and nothing damaged was cut off between two entries.
    cut |= !said_whole;
    let broken = broken_wholes(&entries, &damaged, cut);
    let stays = |name: &str| whole_of(name).is_none_or(|of| !broken.contains(of));
    entries.retain(|(name, _)| stays(name));
    damaged.retain(|name| stays(name));
    let campaigns = broken.iter().filter(|of| !of.starts_with(COURSES)).count();
    let said = entries.iter().find(|(name, _)| name == backup::MANIFEST).and_then(|(_, data)| text(data));
    let manifest = said.and_then(backup::manifest);
    let says_itself = manifest.is_some();
    let manifest = manifest.or_else(|| backup::manifest("{}")).ok_or(ReadError::NotABackup)?;
    let rest =
        Rest { backup: Backup { manifest, entries }, damaged, cut, campaigns, courses: broken.len() - campaigns };
    if rest.backup.entries().all(|(name, _)| name == backup::MANIFEST) {
        return Err(ReadError::Zip("nothing in it reads".to_string()));
    }
    // Any zip may be cut short: a backup shows itself by a deck or by settings that read.
    let settings = || rest.backup.get(backup::NEUE_UI).and_then(text);
    let settings = || settings().is_some_and(|t| kotlinx::decode::<NeuePreferences>(t, &backup::CONFIG).is_ok());
    if says_itself || rest.decks() > 0 || settings() { Ok(rest) } else { Err(ReadError::NotABackup) }
}

/// Every entry of a zip handed to `met` from the first on, by what stands before and after each and not by the list at the end, as
/// Kotlin's `ZipInputStream` reads one: until something else than an entry stands there. A folder is passed over.
///
/// # Errors
///
/// An entry that is cut off, is packed in a way no backup is, or is not of the length and sum that are said of it; or contents
/// out of proportion.
fn walked(bytes: &[u8], room: &mut Room, met: &mut dyn FnMut(String, Vec<u8>)) -> Result<(), ReadError> {
    let damaged = |what: &str| ReadError::Zip(what.to_string());
    let cut = || damaged("an entry is cut off");
    let number = |at: usize| -> Option<u32> {
        bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).map(u32::from_le_bytes)
    };
    let short = |at: usize| -> Option<usize> {
        bytes.get(at..at + 2).and_then(|two| two.try_into().ok()).map(u16::from_le_bytes).map(usize::from)
    };
    let mut at = 0;
    while number(at) == Some(ENTRY) && bytes.len() >= at + HEAD {
        let field = |by: usize| short(at + by).ok_or_else(cut);
        let whole = |by: usize| number(at + by).ok_or_else(cut);
        let (flags, method) = (field(6)?, field(8)?);
        let mut said = [whole(14)?, whole(18)?, whole(22)?];
        let name_ends = at + HEAD + field(26)?;
        let name = std::str::from_utf8(bytes.get(at + HEAD..name_ends).ok_or_else(cut)?);
        let name = name.map_err(|_| damaged("an entry's name does not read"))?.to_string();
        let start = name_ends + field(28)?;
        let rest = bytes.get(start..).ok_or_else(cut)?;
        let after = flags & SAID_AFTER != 0;
        if flags & LOCKED != 0 || method != STORED && method != DEFLATED || method == STORED && after {
            return Err(damaged("an entry is packed in a way no backup is"));
        }
        let mut data = Vec::new();
        let packed = if method == STORED {
            let kept = rest.get(..said[1] as usize).ok_or_else(cut)?;
            kept.take(room.next() + 1).read_to_end(&mut data).map_err(|e| ReadError::Zip(e.to_string()))?;
            kept.len()
        } else {
            let mut unpacked = flate2::bufread::DeflateDecoder::new(rest);
            let read = unpacked.by_ref().take(room.next() + 1).read_to_end(&mut data);
            read.map_err(|e| ReadError::Zip(e.to_string()))?;
            usize::try_from(unpacked.total_in()).map_err(|_| cut())?
        };
        room.take(data.len())?;
        at = start + packed;
        if after {
            // Its own mark may stand before the three, or not.
            at += if number(at) == Some(AFTER) { 4 } else { 0 };
            for (i, one) in said.iter_mut().enumerate() {
                *one = number(at + 4 * i).ok_or_else(cut)?;
            }
            at += 12;
        }
        let mut sum = flate2::Crc::new();
        sum.update(&data);
        let is = [Some(sum.sum()), u32::try_from(packed).ok(), u32::try_from(data.len()).ok()];
        if is != said.map(Some) {
            return Err(damaged("an entry is not what is said of it"));
        }
        if !name.ends_with('/') {
            met(name, data);
        }
    }
    Ok(())
}

/// What an entry of a zip begins with, how long what is said before its name is, and what may stand before what is said after it.
const ENTRY: u32 = 0x0403_4b50;
const HEAD: usize = 30;
const AFTER: u32 = 0x0807_4b50;
/// An entry's flags: it asks for a password; its length and sum are said after it, as Kotlin's `ZipOutputStream` does.
const LOCKED: usize = 1;
const SAID_AFTER: usize = 1 << 3;
/// The two ways an entry of a backup is packed.
const STORED: usize = 0;
const DEFLATED: usize = 8;

/// `MANIFEST_MOST`: a manifest is a few lines.
const MANIFEST_MOST: u64 = 1024 * 1024;

/// The manifest of the backup in `file`, found by the zip's own list of its entries, so nothing else of it is read
/// (`BackupCenter.readManifest`), and by walking them where that does not read; none for a file that is not one.
#[must_use]
pub fn manifest_in(mut file: impl std::io::Read + std::io::Seek) -> Option<BackupManifest> {
    if let Ok(mut archive) = zip::ZipArchive::new(&mut file) {
        let mut text = String::new();
        archive.by_name(backup::MANIFEST).ok()?.take(MANIFEST_MOST).read_to_string(&mut text).ok()?;
        return backup::manifest(&text);
    }
    file.rewind().ok()?;
    let mut bytes = Vec::new();
    // Not all of a file that is no zip at all.
    file.by_ref().take(4).read_to_end(&mut bytes).ok()?;
    if bytes != ENTRY.to_le_bytes() {
        return None;
    }
    file.read_to_end(&mut bytes).ok()?;
    let mut found = None;
    walked(&bytes, &mut Room::of(bytes.len()), &mut |name, data| {
        if name == backup::MANIFEST {
            found = Some(data);
        }
    })
    .ok()?;
    backup::manifest(text(&found?)?)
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
    /// Whether it stopped before its end, there being no room on the disk for more.
    pub full: bool,
}

impl Restored {
    /// How many decks of the backup were left since they, or the ones here, do not read.
    #[must_use]
    pub fn decks_left(&self) -> usize {
        self.left.iter().filter(|(name, why)| paths::route(name) == paths::Route::Deck && why != UNWRITTEN).count()
    }

    /// The files left since this system has none of their names.
    #[must_use]
    pub fn unnamed(&self) -> Vec<&str> {
        self.left.iter().filter(|(_, why)| why == UNNAMED).map(|(name, _)| name.as_str()).collect()
    }

    /// The files left since the disk has one file for each and another here.
    #[must_use]
    pub fn folded(&self) -> Vec<&str> {
        self.left.iter().filter(|(_, why)| why == FOLDED).map(|(name, _)| name.as_str()).collect()
    }

    /// What could not be written: what else is here in its place, or what the system said.
    #[must_use]
    pub fn unwritten(&self) -> Vec<&str> {
        let not = |why: &str| why == UNWRITTEN || why == TAKEN;
        self.left.iter().filter(|(_, why)| not(why)).map(|(name, _)| name.as_str()).collect()
    }

    /// `name` could not be written: it is left out and the rest comes back, but with no room for it there is none for the rest either.
    fn refused(&mut self, name: &str, full: bool) {
        if full {
            self.full = true;
        } else {
            self.left.push((name.to_string(), UNWRITTEN.to_string()));
        }
    }
}

/// Why a restore stopped.
#[derive(Debug)]
pub enum RestoreError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
}

impl RestoreError {
    /// Whether the disk had no room.
    #[must_use]
    pub fn is_full(&self) -> bool {
        let Self::Sqlite(why) = self;
        no_room(why)
    }
}

/// Whether SQLite says the disk has no room.
fn no_room(why: &rusqlite::Error) -> bool {
    why.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull)
}

impl From<rusqlite::Error> for RestoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// `Restores.settings(restored, here)`: a backup's settings with this device's own parts kept: sync, the steps seen, the
/// window, what opens this computer or runs programs on it, recording, the lab's budget, and of Ai's what sync calls this
/// device's. What Ai may do by itself is the stricter of the two: a file never loosens it, and what the person turned off
/// before is off on a new computer too. Ai itself is such a thing: turned off since, it stays off, or its schedules would begin again.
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
        enabled: here.ai.enabled && restored.ai.enabled,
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
fn put(root: &DataRoot, together: &mut Together, name: &str, data: &[u8]) -> Result<(), Refusal> {
    if let Some((folder, _)) = name.rsplit_once('/') {
        root.create_dir(folder)?;
    }
    together.write(name, data)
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
    taken.then_some(TAKEN)
}

/// Why a file was left out ([`Restored::left`]) that this system has none of the name of.
pub const UNNAMED: &str = "this system has no files of its name";
/// Why one was that something else stands in the place of.
const TAKEN: &str = "something else of its name is here";
/// Why one was that the system did not write.
const UNWRITTEN: &str = "it could not be written";

/// Why one was that would have been written over another, whose name this disk takes for its own.
pub const FOLDED: &str = "a file here differs from it only in capitals";

/// `BackupCenter.restore`, after the "Before restoring" backup the caller makes with [`write`]: every entry put back
/// by its name at `now`, nothing made since deleted. For a folder nobody has open: an app that holds the settings documents
/// itself puts back [`restore_work`] away from its window, and [`restore_settings`] on it.
///
/// # Errors
///
/// SQLite fails as a settings document is saved.
pub fn restore(connection: &Connection, root: &DataRoot, backup: &Backup, now: i64) -> Result<Restored, RestoreError> {
    let mut done = restore_work(connection, root, backup, now);
    if !done.full {
        restore_settings(connection, backup, &mut done)?;
    }
    Ok(done)
}

/// The first half of [`restore`]: the decks and the files, which nothing but the library and the folder holds. What cannot be
/// written is left and said; where the disk is full it stops there ([`Restored::full`]).
#[must_use]
pub fn restore_work(connection: &Connection, root: &DataRoot, backup: &Backup, now: i64) -> Restored {
    restore_work_but(connection, root, backup, now, &[])
}

/// [`restore_work`] of all but the files `out`, by their entries' names: each stays as it is here, and is left out as one that
/// could not be written.
pub fn restore_work_but(
    connection: &Connection,
    root: &DataRoot,
    backup: &Backup,
    now: i64,
    out: &[String],
) -> Restored {
    let puts: Puts<'_> = &mut |together, name, data| put(root, together, name, data);
    work_on(connection, root, backup, now, System { windows: cfg!(windows), names: &Names::default(), puts, out })
}

/// What writes a file of a restore: a test's disk is full when it says so.
type Puts<'a> = &'a mut dyn FnMut(&mut Together, &str, &[u8]) -> Result<(), Refusal>;

/// What a restore goes by of the system it is on, which a test makes up: whether files are named by Windows' rules, the names
/// the disk has, and what writes one.
struct System<'a> {
    windows: bool,
    names: &'a Names,
    puts: Puts<'a>,
    /// The entries whose files are not to be put back.
    out: &'a [String],
}

/// [`restore_work`] on `system`: the decks at once, then the files, written ahead some at a time. A disk that fills has the decks back.
fn work_on(connection: &Connection, root: &DataRoot, backup: &Backup, now: i64, mut system: System<'_>) -> Restored {
    let mut done = Restored::default();
    put_decks(connection, backup, now, &mut done);
    let mut together = Together::new(root);
    let unpaused = put_logs(root, backup, now, &mut together, &mut system, &mut done);
    // Nothing else of a campaign is here before the log that says it waits is: one without runs, and spends.
    together.settle();
    let mut files = Vec::new();
    for (name, data) in backup.entries() {
        match paths::route(name) {
            // Its log went first, or is said to be left out where something stands in its way.
            paths::Route::AiCampaign if log_of(name).is_some() => {
                let why = in_the_way(root, name, system.windows, system.names);
                done.left.extend(why.map(|why| (name.to_string(), why.to_string())));
            }
            paths::Route::AiCampaign => {
                let out = campaign_of(name).is_some_and(|id| unpaused.contains(id));
                files.push((name, data, out));
            }
            paths::Route::Ai | paths::Route::File => files.push((name, data, system.out.iter().any(|out| out == name))),
            paths::Route::Deck | paths::Route::None => {}
        }
    }
    let mut left = files.as_slice();
    while !left.is_empty() && !done.full {
        let (some, rest) = left.split_at(together::next(left.iter().map(|(_, data, _)| data.len())));
        left = rest;
        let written =
            some.iter().filter(|(name, _, out)| !out && in_the_way(root, name, system.windows, system.names).is_none());
        let written: Vec<_> =
            written.map(|(name, data, _)| (*name, as_restored(root, name, data).into_owned())).collect();
        together.ahead(written);
        for (name, data, out) in some {
            if done.full {
                break;
            }
            // Asked again: one before it may be what stands in its way.
            if let Some(why) = in_the_way(root, name, system.windows, system.names) {
                done.left.push(((*name).to_string(), why.to_string()));
            } else if *out {
                done.refused(name, false);
            } else {
                match (system.puts)(&mut together, name, &as_restored(root, name, data)) {
                    Ok(()) => {
                        system.names.made(name);
                        done.files += 1;
                    }
                    Err(why) => done.refused(name, why.is_full()),
                }
            }
        }
    }
    // Before anything is said of them.
    together.settle();
    done
}

/// The bytes the entry `name` of a backup is put back with: a campaign's as they are, but for the amount a day at which it stops.
fn as_restored<'a>(root: &DataRoot, name: &str, data: &'a [u8]) -> Cow<'a, [u8]> {
    if paths::route(name) == paths::Route::AiCampaign {
        return stops_sooner(root, name, data).map_or(Cow::Borrowed(data), Cow::Owned);
    }
    with_now(root, name, data).map_or_else(|| as_put_back(name, data), Cow::Owned)
}

/// Where the entry `name` is the amount a day at which a campaign stops, and the one here is less, that: the person set it since.
fn stops_sooner(root: &DataRoot, name: &str, data: &[u8]) -> Option<Vec<u8>> {
    if name.rsplit('/').next() != Some(day_stop::FILE) {
        return None;
    }
    let now = root.read(name).ok()?;
    let here = day_stop::read(text(&now)).ok()??;
    let sooner = day_stop::read(text(data)).is_ok_and(|was| was.is_none_or(|was| here.cents < was.cents));
    sooner.then_some(now)
}

/// A file that holds the person's own word on what Ai may do, with what is there now: what they have said no to, put aside, turned off
/// (B1676) or paused since the backup stays so, and what was tried and found since is not forgotten. None for every other file, and where
/// one of the two does not read.
///
/// What Ai remembered by itself is none: its marks go back with the words they are of, which are Ai's own again there.
fn with_now(root: &DataRoot, name: &str, data: &[u8]) -> Option<Vec<u8>> {
    let rule = sync::rule(name);
    if !matches!(rule, ConflictRule::Questions | ConflictRule::Goals | ConflictRule::Rules | ConflictRule::Schedules) {
        return None;
    }
    let now = root.read(name).ok()?;
    let (now, was) = (text(&now)?, text(data)?);
    let both = match rule {
        ConflictRule::Goals => sync_merges::goals(now, was).ok()?,
        ConflictRule::Rules => rule::merge(None, now, was),
        ConflictRule::Schedules => schedules_restored(now, was),
        _ => sync_merges::questions(now, was),
    };
    both.map(String::into_bytes)
}

/// Ai's standing schedules as the backup `was` has them, and after them those made since. One that is paused `now` stays paused, and one that
/// ran since is not due again for it: each run is paid for.
fn schedules_restored(now: &str, was: &str) -> Option<String> {
    let (mut now, mut all) = (schedules::read_or_none(Some(now))?, schedules::read_or_none(Some(was))?);
    for schedule in &mut all {
        if let Some(here) = now.iter().find(|here| here.id == schedule.id) {
            schedule.paused |= here.paused;
            if here.last_run > schedule.last_run {
                (schedule.last_run, schedule.last_conversation) = (here.last_run, here.last_conversation.clone());
            }
        }
    }
    now.retain(|here| all.iter().all(|schedule| schedule.id != here.id));
    all.append(&mut now);
    schedules::write(&all).ok()
}

/// The decks of a backup put back in one step of the library, which a slow disk is waited for once. One that does not read is left out by
/// name. Where the step itself fails they go one at a time, so that one of them does not keep the others from coming back.
fn put_decks(connection: &Connection, backup: &Backup, now: i64, done: &mut Restored) {
    let entries: Vec<(&str, Option<BackupDeck>)> = backup
        .entries()
        .filter(|(name, _)| paths::route(name) == paths::Route::Deck)
        .map(|(name, data)| (name, text(data).and_then(backup::deck)))
        .collect();
    let at_once = || -> Result<Vec<bool>, rusqlite::Error> {
        let step = connection.unchecked_transaction()?;
        let saved = entries.iter().map(|(_, deck)| deck.as_ref().map_or(Ok(false), |deck| save_deck(&step, deck, now)));
        let saved = saved.collect::<Result<Vec<_>, _>>()?;
        step.commit()?;
        Ok(saved)
    };
    let mut at_once = at_once().ok().map(Vec::into_iter);
    for (name, deck) in &entries {
        if done.full {
            break;
        }
        let saved = at_once.as_mut().and_then(Iterator::next).map(Ok);
        let left = match deck {
            None => "not a deck",
            Some(deck) => match saved.unwrap_or_else(|| save_deck(connection, deck, now)) {
                Ok(true) => {
                    done.decks += 1;
                    continue;
                }
                Ok(false) => "its groups, or those of the deck here, do not read",
                Err(why) => {
                    done.refused(name, no_room(&why));
                    continue;
                }
            },
        };
        done.left.push(((*name).to_string(), left.to_string()));
    }
}

/// The campaign's folder the entry `name` of a backup is in.
fn campaign_of(name: &str) -> Option<&str> {
    name.strip_prefix("ai/")?.strip_prefix(swarm_paths::ROOT)?.strip_prefix('/')?.split('/').next()
}

/// The campaign whose log the entry `name` of a backup is.
fn log_of(name: &str) -> Option<&str> {
    swarm_paths::campaign_of_log(name.strip_prefix("ai/")?)
}

/// The logs of a backup's Heavy Swarm campaigns put back, each waiting, paused, for the person's Go on
/// (`SwarmFiles.paused`). One that came without its log, and has none here, is given one that says no more than that. Those whose
/// log was not put back are told: nothing else of them may be either, for one with no pause in its log runs, and spends.
fn put_logs<'a>(
    root: &DataRoot,
    backup: &'a Backup,
    now: i64,
    together: &mut Together,
    system: &mut System<'_>,
    done: &mut Restored,
) -> HashSet<&'a str> {
    let mut unpaused = HashSet::new();
    let campaigns = |name: &str| paths::route(name) == paths::Route::AiCampaign;
    for (name, data) in backup.entries().filter(|(name, _)| campaigns(name)) {
        let own = log_of(name).is_some();
        // A folder beside the campaigns, as a deck's gates have, is none.
        if !own && !name.ends_with("/campaign.json") {
            continue;
        }
        let Some(id) = campaign_of(name) else { continue };
        let log = format!("ai/{}/{id}/log.jsonl", swarm_paths::ROOT);
        if !own && (backup.get(&log).is_some() || root.read(&log).is_ok()) {
            continue;
        }
        // It is said where the rest are put back.
        if in_the_way(root, &log, system.windows, system.names).is_some() {
            unpaused.insert(id);
            continue;
        }
        if done.full {
            break;
        }
        let was = if own { String::from_utf8_lossy(data) } else { Cow::Borrowed("") };
        let text = campaign_log::paused(&was, now, campaign_log::RESTORED).map_err(|_| false);
        // Whether for want of room, where it was not.
        let written = text.and_then(|text| (system.puts)(together, &log, text.as_bytes()).map_err(|why| why.is_full()));
        match written {
            Ok(()) => {
                system.names.made(&log);
                done.files += usize::from(own);
            }
            Err(full) => {
                unpaused.insert(id);
                done.refused(&log, full);
            }
        }
    }
    unpaused
}

/// Whether it was saved: not over a deck here whose groups do not read, which would be lost, nor where its own cannot be kept.
fn save_deck(connection: &Connection, deck: &BackupDeck, now: i64) -> Result<bool, rusqlite::Error> {
    let ids = |v: &[i32]| v.iter().copied().map(CardId).collect::<Vec<_>>();
    let cards = Deck { main: ids(&deck.main), extra: ids(&deck.extra), side: ids(&deck.side) };
    match decks::save(connection, &deck.id, &deck.name, &cards, deck.extended.as_ref(), &deck.notes, now) {
        Ok(_) => Ok(true),
        Err(decks::SaveError::Payload(_) | decks::SaveError::Unreadable) => Ok(false),
        Err(decks::SaveError::Sqlite(e)) => Err(e),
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
    // One step of the library, which a slow disk is waited for once: all of them, or none.
    let step = connection.unchecked_transaction()?;
    let connection = &step;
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
    step.commit()?;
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

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(why) => write!(f, "{}", crate::said(why)),
            Self::Wall(why) => write!(f, "{why}"),
            Self::Encoding(why) => write!(f, "{}", why.what),
            Self::Zip(why) => write!(f, "{why}"),
        }
    }
}

impl WriteError {
    /// Whether the disk had no room.
    #[must_use]
    pub fn is_full(&self) -> bool {
        match self {
            Self::Sqlite(why) => no_room(why),
            Self::Wall(why) => why.is_full(),
            Self::Encoding(_) | Self::Zip(_) => false,
        }
    }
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

/// How much of a duel's file its header's id is looked for in: it is the first thing written there.
const BEGINNING: usize = 512;

/// Whether a duel's file is of a duel between two devices, by the id at its head.
fn of_two_devices(data: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&data[..data.len().min(BEGINNING)]).into_owned();
    let id = head.split_once("\"header\"").and_then(|(_, rest)| rest.split_once("\"id\""));
    id.and_then(|(_, rest)| rest.split('"').nth(1)).is_some_and(net_replay::named)
}

/// The folders, in the order a backup writes them.
const FOLDERS: &[&str] = &["ai", "custom-art", "present", "duel", "world", "shootout", "deckversions", "effects"];

/// What the window has newer than the library, where the disk refused it or has not answered: none where the library has it.
#[derive(Debug, Default)]
pub struct Newer {
    /// The webs of the page Format.
    pub webs: Option<WebLibrary>,
    /// Prep's events, games and drills.
    pub prep: Option<PrepDoc>,
    /// The settings.
    pub settings: Option<NeuePreferences>,
    /// The format, and whether the search reads effects.
    pub choices: Option<(Format, bool)>,
}

/// The text a backup has of the row `key`: what the window has `newer` laid `over` the row as a save lays it, so that what a newer
/// version keeps there stays beside it (B1675). Where there is none, or the row does not read, it is as it is stored if this version cannot
/// read all of it, or else `written` anew.
fn document<T>(
    connection: &Connection,
    key: &str,
    newer: Option<&T>,
    over: impl Fn(&str, &T) -> Result<String, prefs::SaveError>,
    written: impl FnOnce(Option<&T>) -> Result<String, WriteError>,
) -> Result<String, WriteError> {
    let Some(stored) = prefs::get(connection, key)? else { return written(newer) };
    let whole = prefs::kept_as_it_is(key, &stored).is_none();
    match newer {
        None if !whole => Ok(stored),
        Some(newer) if !whole => match over(&stored, newer) {
            Ok(text) => Ok(text),
            Err(prefs::SaveError::Unreadable) => Ok(stored),
            Err(prefs::SaveError::Encoding(why)) => Err(why.into()),
            Err(prefs::SaveError::Sqlite(why)) => Err(why.into()),
        },
        newer => written(newer),
    }
}

/// The classic settings of a backup, with the two choices Neue keeps there as the window has them where it has them `newer`.
fn classic_document(connection: &Connection, newer: Option<(Format, bool)>) -> Result<String, WriteError> {
    let stored = prefs::get(connection, documents::CLASSIC_UI)?;
    if let Some((format, search_effects)) = newer
        && let Ok(text) = prefs::classic_over(stored.as_deref(), format, search_effects)
    {
        return Ok(text);
    }
    match stored.filter(|text| !prefs::classic_is_whole(text)) {
        Some(text) => Ok(text),
        None => Ok(kotlinx::encode(&prefs::classic_ui(connection)?.value, &backup::CONFIG)?),
    }
}

/// `BackupCenter.write`'s zip: every deck, the four settings documents, the folders that travel, and the manifest
/// last.
///
/// # Errors
///
/// SQLite fails, the wall refuses a file, a document does not write, or the zip does not.
pub fn write(connection: &Connection, root: &DataRoot, made: &Made<'_>) -> Result<Vec<u8>, WriteError> {
    write_with(connection, root, made, &Newer::default())
}

/// [`write`], with each settings document as the window has it where it has it `newer` (B1256).
///
/// # Errors
///
/// As [`write`]'s.
pub fn write_with(
    connection: &Connection,
    root: &DataRoot,
    made: &Made<'_>,
    newer: &Newer,
) -> Result<Vec<u8>, WriteError> {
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
    let neue = document(connection, documents::NEUE_UI, newer.settings.as_ref(), prefs::neue_ui_over, |newer| {
        Ok(match newer {
            Some(settings) => kotlinx::encode(settings, &backup::CONFIG)?,
            None => kotlinx::encode(&prefs::neue_ui(connection)?.value, &backup::CONFIG)?,
        })
    })?;
    add(&mut zip, backup::NEUE_UI, neue.as_bytes())?;
    add(&mut zip, backup::CLASSIC_UI, classic_document(connection, newer.choices)?.as_bytes())?;
    let webs = document(connection, documents::WEBS, newer.webs.as_ref(), prefs::webs_over, |newer| {
        Ok(match newer {
            Some(webs) => kotlinx::encode(webs, &backup::CONFIG)?,
            None => kotlinx::encode(&prefs::webs(connection)?.value, &backup::CONFIG)?,
        })
    })?;
    add(&mut zip, backup::WEBS, webs.as_bytes())?;
    let prep = document(connection, documents::PREP, newer.prep.as_ref(), prefs::prep_over, |newer| {
        Ok(match newer {
            Some(prep) => documents::prep_text(prep)?,
            None => documents::prep_text(&prefs::prep(connection)?.value)?,
        })
    })?;
    add(&mut zip, backup::PREP, prep.as_bytes())?;
    let mut file_count: usize = 0;
    for folder in FOLDERS {
        for name in root.files(folder).map_err(WriteError::Wall)? {
            let rel = name.strip_prefix(&format!("{folder}/")).unwrap_or(&name);
            let of = paths::of_a_table(&name);
            if travels(folder, rel) && of != Some(OfTable::Seats) {
                let data = root.read(&name).map_err(WriteError::Wall)?;
                if of == Some(OfTable::Duel) && of_two_devices(&data) {
                    continue;
                }
                add(&mut zip, &name, &data)?;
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
    use neue_core::model::card::Format;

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

    fn written(root: &DataRoot, name: &str, data: &[u8]) -> Result<(), Refusal> {
        put(root, &mut Together::new(root), name, data)
    }

    /// What a sync, a restore or a save of either app leaves beside a file's place where the app is ended is nobody's.
    #[test]
    fn what_an_ended_app_left_half_written_is_not_backed_up() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (from, root) = store(&dir.path().join("a"));
        let whole = [
            "ai/decks/a.md",
            "ai/guides/a.book.json",
            "ai/sessions/a.json",
            "deckversions/a/a.json",
            "duel/replays/a.json",
            "effects/goldfish/a.json",
            "present/a/a.json",
            "shootout/a/alone.json",
            "world/a/files/a.js",
        ];
        for at in whole {
            let (folder, name) = at.rsplit_once('/').expect("a folder");
            root.create_dir(folder).expect("a folder");
            root.write(at, b"{}").expect("written");
            let place = root.file_path(at).expect("inside");
            for half in [
                format!(".{name}.0a1b2c3d.ahead.tmp"),
                format!(".{name}.tmp"),
                format!("{name}.tmp"),
                format!("{name}.writing-1-2.tmp"),
                format!("{name}.writing-{}-9.tmp", std::process::id()),
            ] {
                std::fs::write(place.with_file_name(half), b"half of it").expect("left");
            }
        }
        let backup = read(&write(&from, &root, &made("By hand")).expect("written")).expect("read");
        let names: Vec<&str> = backup.entries().map(|(name, _)| name).filter(|name| name.contains("/a")).collect();
        assert_eq!(names.iter().filter(|name| whole.contains(*name)).count(), whole.len(), "{names:?}");
        assert_eq!(names.len(), whole.len(), "{names:?}");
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

    /// Every kind a backup holds, there and back: what stays behind is what its folder's own rule says stays.
    #[test]
    fn every_kind_a_backup_holds_is_in_it_and_comes_back() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (from, from_root) = store(&dir.path().join("a"));
        let ids = |ids: &[i32]| ids.iter().copied().map(CardId).collect::<Vec<_>>();
        let deck = Deck { main: ids(&[1, 1]), extra: ids(&[2]), side: ids(&[3, 4]) };
        decks::save(&from, "d1", "Made-up", &deck, None, "", 50).expect("a deck");
        decks::save(&from, "d1", "Made-up", &deck, None, "", 70).expect("saved again");
        let stored = [
            (documents::CLASSIC_UI, r#"{"format":"OCG","searchEffects":false}"#),
            (documents::WEBS, r#"{"webs":[{"id":"w1","name":"Lake","entries":[]}]}"#),
            (documents::PREP, r#"{"events":[],"active":"e1"}"#),
        ];
        for (key, text) in stored {
            prefs::upsert(&from, key, text).expect("stored");
        }
        let travel = ["present/p1.json", "world/w1/files/a.js", "effects/asked.json", "effects/goldfish/d1.json"];
        let stay = ["present/p1/takes/t1/take.json", "world/w1/.py/a.py", "effects/mapper/d1/train/loop.json"];
        for name in travel.iter().chain(&stay) {
            written(&from_root, name, b"{}").expect("written");
        }
        let backup = read(&write(&from, &from_root, &made("Before it")).expect("written")).expect("read");
        let is = &backup.manifest;
        assert_eq!((is.format, is.app.as_str(), is.version.as_str(), is.at), (1, "Neue Master Tool", "0.0.1", 1000));
        assert_eq!((is.reason.as_str(), is.device.as_str(), is.decks, is.files), ("Before it", "made-up", 1, 4));
        let kept = backup.get("decks/d1.json").and_then(text).and_then(backup::deck).expect("the deck");
        assert_eq!((kept.created_at, kept.updated_at), (50, 70), "a person reading it is told when");
        for name in stay {
            assert!(backup.get(name).is_none(), "{name} stays");
        }

        let (to, to_root) = store(&dir.path().join("b"));
        let done = restore(&to, &to_root, &backup, 900).expect("restored");
        assert_eq!((done.decks, done.files, done.left.len()), (1, 4, 0));
        let mut settings = done.settings.clone();
        settings.sort_unstable();
        let mut all = [backup::NEUE_UI, backup::CLASSIC_UI, backup::WEBS, backup::PREP];
        all.sort_unstable();
        assert_eq!(settings, all);
        assert_eq!(decks::by_id(&to, "d1").expect("asked").expect("the deck").entry.deck, deck);
        let classic = prefs::classic_ui(&to).expect("read").value;
        assert_eq!((classic.format.serial_name(), classic.search_effects), ("OCG", false));
        assert_eq!(prefs::webs(&to).expect("read").value, prefs::webs(&from).expect("read").value);
        assert_eq!(prefs::webs(&to).expect("read").value.webs.len(), 1);
        assert_eq!(prefs::prep(&to).expect("read").value.active.as_deref(), Some("e1"));
        for name in travel {
            assert_eq!(to_root.read(name).expect(name), b"{}");
        }
    }

    /// B1256: what the window has newer than the library is what a backup holds.
    #[test]
    fn what_the_window_has_newer_is_what_is_backed_up() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        prefs::upsert(&connection, documents::WEBS, r#"{"webs":[{"id":"w1","name":"Old","entries":[]}]}"#).expect("ok");
        prefs::upsert(&connection, documents::PREP, r#"{"active":"old"}"#).expect("stored");
        let newer = Newer {
            webs: kotlinx::decode(r#"{"webs":[{"id":"w1","name":"New","entries":[]}]}"#, &backup::CONFIG).ok(),
            prep: Some(documents::prep(Some(r#"{"active":"new"}"#)).value),
            ..Newer::default()
        };
        let held = |newer: &Newer| {
            let backup = read(&write_with(&connection, &root, &made(""), newer).expect("written")).expect("read");
            [backup::WEBS, backup::PREP].map(|entry| backup.get(entry).and_then(text).expect("words").to_string())
        };
        let [webs, prep] = held(&newer);
        assert!(webs.contains("\"New\"") && !webs.contains("\"Old\"") && prep.contains("\"new\""), "{webs} {prep}");
        let [webs, prep] = held(&Newer::default());
        assert!(webs.contains("\"Old\"") && prep.contains("\"old\""), "{webs} {prep}");
    }

    /// What the window holds and the disk refused goes into the backup, over a row that a newer app wrote a word more into too, and that
    /// word with it: only a row that does not read stands as it is stored.
    #[test]
    fn what_the_window_has_newer_is_backed_up_over_a_row_with_a_newer_apps_words() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let webs = r#"{"webs":[{"id":"w1","name":"Old","entries":[]}],"fromLater":1}"#;
        prefs::upsert(&connection, documents::WEBS, webs).expect("stored");
        prefs::upsert(&connection, documents::PREP, r#"{"active":"old","fromLater":1}"#).expect("stored");
        let mut newer = Newer {
            webs: Some(prefs::webs(&connection).expect("read").value),
            prep: Some(prefs::prep(&connection).expect("read").value),
            ..Newer::default()
        };
        newer.webs.as_mut().expect("webs").webs[0].name = "New".into();
        newer.prep.as_mut().expect("Prep").active = Some("new".into());
        let backup = read(&write_with(&connection, &root, &made("By hand"), &newer).expect("written")).expect("read");
        for (entry, new) in [(backup::WEBS, r#""name":"New""#), (backup::PREP, r#""active":"new""#)] {
            let text = String::from_utf8_lossy(backup.get(entry).expect("there")).into_owned();
            assert!(text.contains(new), "{entry} holds what the window had: {text}");
            assert!(text.contains(r#""fromLater":1"#), "{entry} keeps the newer app's: {text}");
        }
    }

    /// The settings the disk refused go into the backup as the window has them, over a row that a newer app wrote into too, and where there
    /// is none; a row that does not read goes in as it is stored.
    #[test]
    fn the_settings_the_window_has_newer_are_backed_up() {
        let (settings, classic) = (documents::NEUE_UI, documents::CLASSIC_UI);
        for (stored, reads, later) in [
            (None, true, false),
            (Some((r#"{"scale":1.5}"#, r#"{"format":"OCG"}"#)), true, false),
            (Some((r#"{"scale":1.5,"fromLater":1}"#, r#"{"format":"OCG","fromLater":1}"#)), true, true),
            (Some((r#"{"scale":"big"}"#, r#"{"format":7}"#)), false, false),
        ] {
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (connection, root) = store(dir.path());
            if let Some((ui, classic_ui)) = stored {
                prefs::upsert(&connection, settings, ui).expect("stored");
                prefs::upsert(&connection, classic, classic_ui).expect("stored");
            }
            let mut window = documents::neue_ui(None).value;
            window.scale = 1.25;
            let newer = Newer { settings: Some(window), choices: Some((Format::Tcg, true)), ..Newer::default() };
            let bytes = write_with(&connection, &root, &made("By hand"), &newer).expect("written");
            let backup = read(&bytes).expect("read");
            let words = |entry: &str| String::from_utf8_lossy(backup.get(entry).expect("there")).into_owned();
            let (ui, classic_ui) = (words(backup::NEUE_UI), words(backup::CLASSIC_UI));
            if reads {
                assert!((documents::neue_ui(Some(&ui)).value.scale - 1.25).abs() < f32::EPSILON, "{ui}");
                let read = documents::classic_ui(Some(&classic_ui)).value;
                assert_eq!((read.format, read.search_effects), (Format::Tcg, true), "{classic_ui}");
            } else {
                assert_eq!((ui.as_str(), classic_ui.as_str()), stored.expect("there"));
            }
            assert_eq!((ui.contains("fromLater"), classic_ui.contains("fromLater")), (later, later));
        }
    }

    /// A schedule the person paused since the backup stays paused, one that ran since is not due again for it, and one made since is there
    /// still: each run is paid for.
    #[test]
    fn a_restore_begins_no_schedule_that_was_paused_and_drops_none() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let place = format!("ai/{}", schedules::PATH);
        let one = |id: &str, paused: bool, last_run: i64| {
            let text = format!(
                r#"[{{"id":"{id}","brief":"Count the lanterns","everyMinutes":60,"desk":"d","paused":{paused},
                "lastRun":{last_run},"lastConversation":"c{last_run}","profile":{{"name":"p"}}}}]"#
            );
            schedules::read(Some(&text)).pop().expect("a schedule")
        };
        let keeps = |all: &[schedules::Schedule]| {
            root.create_dir("ai").expect("made");
            root.write(&place, schedules::write(all).expect("words").as_bytes()).expect("kept");
        };
        keeps(&[one("off", false, 5), one("ran", false, 5), one("gone", false, 5), one("was off", true, 9)]);
        let backup = read(&write(&connection, &root, &made("By hand")).expect("written")).expect("a backup");
        keeps(&[one("off", true, 5), one("ran", false, 70), one("was off", false, 5), one("new", false, 0)]);
        restore(&connection, &root, &backup, 100).expect("restored");
        let now = schedules::read(Some(&String::from_utf8(root.read(&place).expect("there")).expect("words")));
        let now: Vec<_> =
            now.iter().map(|s| (s.id.as_str(), s.paused, s.last_run, s.last_conversation.as_str())).collect();
        let (off, ran) = (("off", true, 5, "c5"), ("ran", false, 70, "c70"));
        assert_eq!(now, [off, ran, ("gone", false, 5, "c5"), ("was off", true, 9, "c9"), ("new", false, 0, "c0")]);
        // Where what is here does not read, the backup's stands.
        root.write(&place, b"cut o").expect("kept");
        restore(&connection, &root, &backup, 100).expect("restored");
        assert_eq!(root.read(&place).expect("there"), backup.get(&place).expect("in it"));
    }

    /// The amount a day at which a campaign stops is the lesser of the backup's and the one here: a restore never lets it spend more.
    #[test]
    fn a_restore_raises_no_amount_a_day_at_which_a_campaign_stops() {
        let place = format!("ai/{}", day_stop::path("c"));
        let cents = |cents: i64| day_stop::write(&day_stop::DayStop { cents }).expect("words");
        for (was, here, stands) in [
            (cents(5_000), Some(cents(200)), cents(200)),
            (cents(200), Some(cents(5_000)), cents(200)),
            (cents(200), None, cents(200)),
            (cents(200), Some("cut o".into()), cents(200)),
        ] {
            let dir = tempfile::tempdir().expect("a temporary folder");
            let (connection, root) = store(dir.path());
            let log = format!("ai/{}", swarm_paths::log("c"));
            let bytes = zipped(&[(&log, b""), (&place, was.as_bytes()), (backup::MANIFEST, b"{}")]);
            if let Some(here) = &here {
                root.create_dir(place.rsplit_once('/').expect("a folder").0).expect("made");
                root.write(&place, here.as_bytes()).expect("kept");
            }
            let done = restore(&connection, &root, &read(&bytes).expect("a backup"), 9).expect("restored");
            assert!(done.left.is_empty(), "{:?}", done.left);
            assert_eq!(String::from_utf8(root.read(&place).expect("there")).expect("words"), stands, "{was} {here:?}");
        }
    }

    /// Ai turned off since the backup stays off, or its schedules would begin again; off in the backup it is off on a new computer.
    #[test]
    fn a_restore_turns_ai_on_nowhere() {
        let with = |enabled: bool| {
            let mut settings = documents::neue_ui(None).value;
            settings.ai.enabled = enabled;
            settings
        };
        for (was, here) in [(true, false), (false, true), (true, true), (false, false)] {
            assert_eq!(kept_on_this_device(with(was), &with(here)).ai.enabled, was && here);
        }
    }

    /// A rule of Ai's that the person turned off since the backup stays off, as their no to a question does.
    #[test]
    fn a_rule_turned_off_since_the_backup_stays_off() {
        use neue_core::ai::lint::rule::{self, OFF, Rule, Rules};
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let place = format!("ai/{}", rule::path("d1"));
        root.create_dir("ai/rules").expect("made");
        let on = Rule { made: 1, yes: 1, ..Rule::default() };
        let mut rules = Rules::default();
        rules.rules.push(("r1".into(), on));
        root.write(&place, rule::write(&rules).expect("words").as_bytes()).expect("kept");
        let backup = read(&write(&connection, &root, &made("By hand")).expect("written")).expect("a backup");
        (rules.rules[0].1.hand, rules.rules[0].1.hand_at) = (OFF.into(), 9);
        root.write(&place, rule::write(&rules).expect("words").as_bytes()).expect("kept");
        restore(&connection, &root, &backup, 20).expect("restored");
        let text = String::from_utf8(root.read(&place).expect("there")).expect("words");
        let now = rule::read(Some(&text)).expect("read");
        assert_eq!((now.rules[0].1.hand.as_str(), now.rules[0].1.hand_at), (OFF, 9));
    }

    #[test]
    fn a_document_this_build_cannot_read_whole_is_backed_up_as_it_is_stored() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let kept = [
            (documents::NEUE_UI, backup::NEUE_UI, r#"{"scale":1.25,"fromLater":[1]}"#),
            (documents::WEBS, backup::WEBS, r#"{"webs":"in another shape"}"#),
            (documents::PREP, backup::PREP, r#"{"events": cut off"#),
            (documents::CLASSIC_UI, backup::CLASSIC_UI, r#"{"format":"OF_LATER","searchEffects":false}"#),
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
        prefs::upsert(&to, documents::CLASSIC_UI, r#"{"format":"OCG"}"#).expect("stored");
        restore(&to, &to_root, &backup, 5).expect("restored");
        assert_eq!(prefs::prep(&to).expect("read").value.active.as_deref(), Some("e1"));
        assert_eq!(prefs::classic_ui(&to).expect("read").value.format, Format::Ocg);
        // The classic settings of the tablet's app of August read, and go in with the key that no later version has.
        let of_august = r#"{"format":"OCG","cardBack":"OVAL"}"#;
        prefs::upsert(&connection, documents::CLASSIC_UI, of_august).expect("stored");
        let backup = read(&write(&connection, &root, &made("By hand")).expect("written")).expect("a backup");
        assert_eq!(backup.get(backup::CLASSIC_UI), Some(of_august.as_bytes()));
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

    /// What a table of two devices has is this device's alone, whichever way a backup goes; a duel on this screen is carried as ever.
    #[test]
    fn a_table_of_two_devices_is_in_no_backup() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (from, root) = store(&dir.path().join("a"));
        root.create_dir("duel/net").expect("a folder");
        let duel = |id: &str| format!("{{\n  \"header\": {{\n    \"id\": \"{id}\",\n    \"seed\": 7 }} }}");
        let put = |name: &str, text: &str| root.write(name, text.as_bytes()).expect("written");
        put("duel/net/current.json", "{\"token\":\"t\"}");
        put("duel/net/seat-7.txt", "t");
        put("duel/rulings.json", "{}");
        let names = || {
            let backup = read(&write(&from, &root, &made("By hand")).expect("written")).expect("read");
            backup.entries().map(|(name, _)| name.to_string()).filter(|n| n.starts_with("duel/")).collect::<Vec<_>>()
        };
        put("duel/current.json", &duel("n1800000000000"));
        assert_eq!(names(), ["duel/rulings.json"]);
        put("duel/current.json", &duel("d1800000000000"));
        assert_eq!(names(), ["duel/current.json", "duel/rulings.json"]);
        // Nor does one written elsewhere put a table here, however its name is spelt.
        let (to, there) = store(&dir.path().join("b"));
        let bytes = zipped(&[
            ("duel/net/current.json", b"{}"),
            ("duel/NET/seat-7.txt", b"t"),
            ("Duel/net/seat-8.txt", b"t"),
            ("duel/net./seat-9.txt", b"t"),
            ("duel/rulings.json", b"{}"),
            ("manifest.json", br#"{"format":1,"version":"1.0.69"}"#),
        ]);
        assert_eq!(restore(&to, &there, &read(&bytes).expect("a backup"), 5).expect("restored").files, 1);
        assert_eq!(there.files("duel").expect("listed"), ["duel/rulings.json"]);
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
            // Which chapters of its guide the study wrote: without it each would pass for the person's own.
            ("ai/swarm/gates-d1/taught.json", "[]"),
            ("ai/swarm/hand-d1/journal.jsonl", "{\"n\":4}\n"),
        ];
        for (name, text) in kept.iter().chain(&[("ai/swarm/c1/drafts/d.json", "{}"), ("ai/swarm/desk-id", "desk-1")]) {
            written(&from_root, name, text.as_bytes()).expect("written");
        }
        let backup = read(&write(&from, &from_root, &made("By hand")).expect("written")).expect("read");
        let (to, to_root) = store(&dir.path().join("b"));
        // The same campaign at work here: what the backup holds takes its place, and that waits too.
        written(&to_root, "ai/swarm/c1/log.jsonl", begun.as_bytes()).expect("written");
        let done = restore(&to, &to_root, &backup, 900).expect("restored");
        assert_eq!((done.files, done.left.len()), (kept.len(), 0));
        let text = |name: &str| String::from_utf8(to_root.read(name).expect(name)).expect("words");
        for (name, was) in kept.iter().filter(|(name, _)| !name.ends_with("log.jsonl")) {
            assert_eq!(text(name), *was, "{name}");
        }
        assert!(text("ai/swarm/c1/log.jsonl").starts_with(&format!("{log}\n")), "nothing of its log is lost");
        assert_eq!(text("ai/swarm/c2/log.jsonl").lines().count(), 1, "the line that pauses it, and nothing else");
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
        written(&root, "ai/swarm/c1/log.jsonl", here.as_bytes()).expect("written");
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
            let puts: Puts<'_> = &mut |together, name, data| put(&root, together, name, data);
            let done =
                work_on(&connection, &root, &backup, 900, System { windows, names: &Names::default(), puts, out: &[] });
            assert_eq!(root.read("ai/MEMORY.md").expect("the rest"), b"- kept");
            let left: Vec<(&str, &str)> = done.left.iter().map(|(name, why)| (name.as_str(), why.as_str())).collect();
            assert_eq!(left, if windows { odd.map(|name| (name, UNNAMED)).to_vec() } else { Vec::new() });
            assert_eq!(done.unnamed(), if windows { odd.to_vec() } else { Vec::new() });
            assert_eq!((done.folded().len(), done.unwritten().len(), done.decks_left()), (0, 0, 0));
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
            written(&root, &format!("{at}/Here.md"), b"written since").expect("written");
            let puts: Puts<'_> = &mut |together, name, data| put(&root, together, name, data);
            let done = work_on(
                &connection,
                &root,
                &backup,
                900,
                System { windows: false, names: &Names::new(folds), puts, out: &[] },
            );
            let left: Vec<(&str, &str)> = done.left.iter().map(|(name, why)| (name.as_str(), why.as_str())).collect();
            let second = [("world/w1/files/notes.md", FOLDED), ("world/w1/files/here.md", FOLDED)];
            assert_eq!(left, if folds { second.to_vec() } else { Vec::new() });
            assert_eq!(done.folded(), if folds { second.map(|(name, _)| name).to_vec() } else { Vec::new() });
            assert!(done.unnamed().is_empty());
            for (name, text) in &all {
                let held = root.list(at).expect("listed").contains(&name[at.len() + 1..].to_string());
                assert_eq!(held, !left.iter().any(|(out, _)| out == name), "{name}");
                assert!(!held || root.read(name).expect("read") == text.as_bytes(), "{name}");
            }
            assert_eq!(root.read(&format!("{at}/Here.md")).expect("still here"), b"written since");
        }
    }

    /// A slow disk is waited for once for all the decks (the library's own count of its steps), and one that cannot be saved is left out
    /// alone.
    #[test]
    fn the_decks_of_a_restore_are_one_step_of_the_library() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let decks: Vec<(String, String)> = (0..30)
            .map(|n| (format!("decks/d{n}.json"), format!(r#"{{"id":"d{n}","name":"Made-up {n}"}}"#)))
            .chain([("decks/odd.json".to_string(), "no deck".to_string())])
            .collect();
        let mut entries: Vec<(&str, &[u8])> = decks.iter().map(|(n, d)| (n.as_str(), d.as_bytes())).collect();
        entries.push(("manifest.json", br#"{"format":1}"#));
        let backup = read(&zipped(&entries)).expect("one");
        let steps = || {
            let file = std::fs::read(root.file_path(crate::file(&root)).expect("inside")).expect("the library");
            u32::from_be_bytes(file[24..28].try_into().expect("four bytes"))
        };
        let before = steps();
        let done = restore_work(&connection, &root, &backup, 900);
        assert_eq!((steps() - before, done.decks), (1, 30));
        assert_eq!(done.left, [("decks/odd.json".to_string(), "not a deck".to_string())]);
        assert_eq!(done.decks_left(), 1);
        // The library refuses one of them.
        let refuses = "CREATE TRIGGER refuses BEFORE INSERT ON deckEntity WHEN NEW.id = 'd7' BEGIN SELECT RAISE(ABORT, 'no'); END";
        connection.execute_batch(refuses).expect("a trigger");
        let done = restore_work(&connection, &root, &backup, 901);
        assert_eq!((done.decks, done.unwritten()), (29, vec!["decks/d7.json"]));
        assert_eq!(done.decks_left(), 1, "one that could not be written is not one that does not read");
        assert_eq!(decks::by_id(&connection, "d8").expect("asked").map(|deck| deck.entry.updated_at), Some(901));
    }

    /// The library with no room for one deck: nothing after it is tried, the settings among it, and it is said.
    #[test]
    fn a_library_with_no_room_stops_a_restore() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let big = format!(r#"{{"id":"d2","name":"Big","notes":"{}"}}"#, "x".repeat(400_000));
        let begun = campaign_log::line(&campaign_log::entry(1, 5, campaign_log::kinds::RESUMED, "")).expect("a line");
        let entries: [(&str, &[u8]); 7] = [
            ("decks/d1.json", br#"{"id":"d1","name":"Before it"}"#),
            ("decks/d2.json", big.as_bytes()),
            ("decks/d3.json", br#"{"id":"d3","name":"After it"}"#),
            ("ai/swarm/c1/log.jsonl", begun.as_bytes()),
            ("ai/MEMORY.md", b"- kept"),
            ("prefs/neue.ui.json", br#"{"scale":1.25}"#),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let backup = read(&zipped(&entries)).expect("one");
        let pages: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0)).expect("counted");
        connection.query_row(&format!("PRAGMA max_page_count = {}", pages + 8), [], |_| Ok(())).expect("said");
        let done = restore(&connection, &root, &backup, 900).expect("it stops, and says so");
        assert_eq!((done.full, done.decks, done.files), (true, 1, 0));
        assert!(done.settings.is_empty() && done.left.is_empty(), "{done:?}");
        assert!(root.files("ai").expect("listed").is_empty());
        // The library said it of the settings: the same is said.
        connection.execute_batch("CREATE TABLE fills (x BLOB)").expect("room for one more");
        let why = connection.execute("INSERT INTO fills VALUES (zeroblob(400000))", []).expect_err("no room");
        assert!(RestoreError::from(why).is_full());
        let other = connection.execute("INSERT INTO nowhere VALUES (1)", []).expect_err("no table");
        assert!(!RestoreError::from(other).is_full());
    }

    /// A restore that stops half-way leaves no campaign that runs: its log is down, and paused, before anything else of it.
    #[test]
    fn a_full_disk_stops_a_restore_and_its_campaigns_wait_already() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let begun = campaign_log::line(&campaign_log::entry(1, 5, campaign_log::kinds::RESUMED, "")).expect("a line");
        let entries: [(&str, &[u8]); 6] = [
            ("decks/d1.json", br#"{"id":"d1","name":"Before it"}"#),
            ("ai/decks/d1.md", b"what Ai kept"),
            ("decks/d2.json", br#"{"id":"d2","name":"After it"}"#),
            ("ai/swarm/c1/campaign.json", b"{}"),
            ("ai/swarm/c1/log.jsonl", begun.as_bytes()),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let backup = read(&zipped(&entries)).expect("one");
        let number = if cfg!(windows) { 112 } else { 28 };
        let full = std::io::Error::from_raw_os_error(number).to_string();
        let mut tried = Vec::new();
        let puts: Puts<'_> = &mut |together, name, data| {
            tried.push(name.to_string());
            let refused = || Refusal::Io { path: name.to_string(), error: full.clone() };
            if name == "ai/decks/d1.md" { Err(refused()) } else { put(&root, together, name, data) }
        };
        let done = work_on(
            &connection,
            &root,
            &backup,
            900,
            System { windows: false, names: &Names::default(), puts, out: &[] },
        );
        // With no room for one there is none for the next: nothing after it is tried (B1001).
        assert_eq!(tried, ["ai/swarm/c1/log.jsonl", "ai/decks/d1.md"]);
        assert_eq!((done.full, done.decks, done.left.len()), (true, 2, 0), "the decks go first, and are all back");
        assert!(root.read("ai/swarm/c1/campaign.json").is_err(), "nothing after it was put back");
        let log = root.read("ai/swarm/c1/log.jsonl").expect("its log is down");
        let all = campaign_log::read(Some(&String::from_utf8_lossy(&log)));
        assert_eq!(campaign_log::fold(&all, &|_| String::new()).state, campaign::PAUSED);
    }

    /// B1004: an entry read by itself is held to its length and its sum, and what is no entry ends them.
    #[test]
    fn entries_walked_are_the_same_and_held_to_what_is_said_of_them() {
        let names: [(&str, &[u8]); 3] = [
            ("ai/MEMORY.md", b"kept kept kept kept"),
            ("ai/empty.md", b""),
            ("manifest.json", br#"{"format":1,"decks":2}"#),
        ];
        // As Kotlin writes one, what is said of an entry after it; and with nothing packed.
        let mut after = zip::ZipWriter::new_stream(Vec::new());
        let mut stored = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        stored.add_directory("ai/", plain).expect("a folder");
        for (name, data) in names {
            after.start_file(name, zip::write::SimpleFileOptions::default()).expect("an entry");
            after.write_all(data).expect("its bytes");
            stored.start_file(name, plain).expect("an entry");
            stored.write_all(data).expect("its bytes");
        }
        let after = after.finish().expect("a zip").into_inner();
        assert_eq!(after[6] & 8, 8, "said after it");
        for whole in [zipped(&names), after, stored.finish().expect("a zip").into_inner()] {
            let by_list = read(&whole).expect("a backup");
            let list = whole.windows(4).position(|at| at == b"PK\x01\x02").expect("its list");
            for cut in [&whole[..list], &whole[..list + 20], &whole[..whole.len() - 1]] {
                let walked = read(cut).expect("the same without its list");
                assert!(walked.entries().eq(by_list.entries()), "in the same order");
                assert_eq!(manifest_in(Cursor::new(cut)).as_ref(), Some(&by_list.manifest));
            }
            // Cut in an entry, or a byte of one changed: refused whole, never the entries before it.
            for at in [list - 1, list - 20, 50] {
                let refused = read(&whole[..at]);
                // Cut in what is said before an entry it ends there, as Kotlin has it, and has no manifest.
                assert!(matches!(refused, Err(ReadError::Zip(_))) || at == 50 && refused.is_err(), "cut at {at}");
                assert_eq!(manifest_in(Cursor::new(&whole[..at])), None);
            }
            let first = whole.windows(4).position(|at| at == b"kept").unwrap_or(30 + names[0].0.len() + 2);
            let mut hurt = whole[..list].to_vec();
            hurt[first] ^= 0x10;
            assert!(matches!(read(&hurt), Err(ReadError::Zip(_))));
            // One that asks for a password.
            let mut locked = whole[..list].to_vec();
            locked[6] |= 1;
            assert!(matches!(read(&locked), Err(ReadError::Zip(_))));
            // Out of proportion, as by the list.
            let room = Room { left: 30, entry: 10, entries: 9 };
            assert!(matches!(read_within(&whole[..list], room), Err(ReadError::TooMuch)));
        }
    }

    /// IMPROVEMENTS 113: what still reads of a damaged one, and what does not, by name.
    #[test]
    fn what_reads_of_a_damaged_backup_is_all_but_what_does_not() {
        let log = "ai/swarm/night/log.jsonl";
        let names: [(&str, &[u8]); 6] = [
            ("decks/a.json", br#"{"id":"a","name":"Lanterns lanterns"}"#),
            ("decks/b.json", br#"{"id":"b","name":"Herons and herons"}"#),
            ("ai/MEMORY.md", b"kept kept kept"),
            ("ai/swarm/night/campaign.json", b"{}"),
            (log, b"one line one line"),
            ("manifest.json", br#"{"format":1,"decks":2,"at":7}"#),
        ];
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in names {
            zip.start_file(name, plain).expect("an entry");
            zip.write_all(data).expect("its bytes");
        }
        let whole = zip.finish().expect("a zip").into_inner();
        let place = |of: &[u8]| whole.windows(of.len()).position(|at| at == of).expect("it is there");
        let hurt = |at: usize| {
            let mut hurt = whole.clone();
            hurt[at] ^= 0x10;
            assert!(matches!(read(&hurt), Err(ReadError::Zip(_))), "read as whole");
            read_rest(&hurt).expect("the rest of it")
        };
        let said = |rest: &Rest| rest.backup.entries().map(|(name, _)| name.to_string()).collect::<Vec<_>>();
        let all: Vec<String> = names.iter().map(|(name, _)| (*name).to_string()).collect();

        let whole_again = read_rest(&whole).expect("all of it");
        assert_eq!((said(&whole_again), whole_again.damaged.len(), whole_again.cut), (all.clone(), 0, false));

        let one = hurt(place(b"Lanterns"));
        assert_eq!((one.damaged.clone(), one.cut, one.decks()), (vec!["decks/a.json".to_string()], false, 1));
        assert_eq!((said(&one), one.backup.manifest.at), (all[1..].to_vec(), 7));
        // Its own head hurt, and not its bytes.
        assert_eq!(hurt(place(b"decks/b.json") - 30).damaged, ["decks/b.json"]);
        // A campaign without its log would run again: none of it comes back.
        let night = hurt(place(b"one line"));
        assert_eq!((night.damaged.len(), night.campaigns, night.courses), (0, 1, 0));
        assert!(said(&night).iter().all(|name| !name.contains("swarm")));
        // What it says of itself hurt: its decks show what it is.
        let nameless = hurt(place(br#"{"format""#) + 2);
        assert_eq!(
            (nameless.damaged.as_slice(), nameless.backup.manifest.at),
            (["manifest.json".to_string()].as_slice(), 0)
        );

        // Cut short: what stands before the cut, which nobody can name the rest after, in an entry and between two.
        for at in [place(b"kept kept") + 3, place(b"ai/MEMORY.md") - 30] {
            assert!(read(&whole[..at]).is_err());
            let rest = read_rest(&whole[..at]).expect("what stands before the cut");
            assert_eq!((said(&rest), rest.damaged.len(), rest.cut, rest.decks()), (all[..2].to_vec(), 0, true, 2));
        }
        // Cut between a campaign and its log, or right after its log: it is not known to be whole.
        for at in [place(log.as_bytes()) - 30, place(b"manifest.json") - 30] {
            let rest = read_rest(&whole[..at]).expect("what stands before the cut");
            assert_eq!((said(&rest), rest.cut, rest.campaigns), (all[..3].to_vec(), true, 1));
        }
        // Any other zip is none, cut or hurt; nor is one with nothing left that shows it.
        assert!(matches!(read_rest(&whole[..place(b"Lanterns")]), Err(ReadError::Zip(_))));
        assert!(matches!(read_rest(&zipped(&[("a.txt", b"made up")])), Err(ReadError::NotABackup)));
        assert!(matches!(read_rest(b"not a zip"), Err(ReadError::Zip(_))));
    }

    /// A damaged one is held to the room it has as a whole one is, by its list and walked; what an entry that does not read unpacked to counts.
    #[test]
    fn the_rest_of_a_damaged_backup_is_held_to_its_room() {
        let deck = br#"{"id":"a","name":"Lanterns"}"#;
        let note = b"a made-up line of notes ".repeat(40);
        let whole = zipped(&[("decks/a.json", deck), ("ai/MEMORY.md", &note), ("manifest.json", br#"{"format":1}"#)]);
        let place = |of: &[u8]| whole.windows(of.len()).position(|at| at == of).expect("it is there");
        // Its sum is hurt and not its bytes, so that it unpacks to its end.
        let mut hurt = whole.clone();
        let listed =
            whole.windows(4).enumerate().filter(|(_, four)| *four == [0x50, 0x4b, 1, 2]).nth(1).expect("listed").0;
        hurt[listed + 16] ^= 0x10;
        assert_eq!(read_rest(&hurt).expect("the rest").damaged, ["ai/MEMORY.md"]);
        let cut = &whole[..place(b"manifest.json") - 30];
        for (bytes, all) in [(hurt.as_slice(), deck.len() + note.len() + 12), (cut, deck.len() + note.len())] {
            let room = |left: usize, entries: usize| Room { left: left as u64, entry: Room::ENTRY, entries };
            assert_eq!(rest_within(bytes, room(all, 3)).expect("it fits to the byte").decks(), 1);
            assert!(matches!(rest_within(bytes, room(all - 1, 3)), Err(ReadError::TooMuch)));
            assert!(matches!(rest_within(bytes, room(all, 1)), Err(ReadError::TooMuch)));
        }
    }

    /// A zip cut short shows that it is a backup by settings alone too; a deck that is none is not counted among those that come back; and a
    /// campaign with no log at all, or a study that nothing is missing of, is known for what it is where another entry is damaged.
    #[test]
    fn what_a_damaged_backup_is_known_by() {
        let cut = |entries: &[(&str, &[u8])]| {
            let whole = zipped(entries);
            let list = whole.windows(4).position(|four| four == [0x50, 0x4b, 1, 2]).expect("its list");
            read_rest(&whole[..list])
        };
        assert!(cut(&[("prefs/neue.ui.json", br#"{"scale":1.25}"#)]).is_ok_and(|rest| rest.cut && rest.decks() == 0));
        assert!(matches!(cut(&[("prefs/neue.ui.json", b"[7]")]), Err(ReadError::NotABackup)));
        let decks: [(&str, &[u8]); 3] =
            [("decks/a.json", br#"{"id":"a","name":"Lanterns"}"#), ("decks/b.json", b"[7]"), ("ai/a.json", b"{}")];
        assert_eq!(cut(&decks).expect("a backup").decks(), 1);

        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let names: [(&str, &[u8]); 5] = [
            ("manifest.json", br#"{"format":1,"at":7}"#),
            ("decks/a.json", br#"{"id":"a","name":"Lanterns"}"#),
            ("ai/swarm/night/campaign.json", b"{}"),
            ("ai/courses/one/course.json", b"{}"),
            ("ai/courses/one/notes/1.md", b"its last note"),
        ];
        for (name, data) in names {
            zip.start_file(name, plain).expect("an entry");
            zip.write_all(data).expect("its bytes");
        }
        let mut hurt = zip.finish().expect("a zip").into_inner();
        let at = hurt.windows(8).position(|at| at == b"Lanterns").expect("it is there");
        hurt[at] ^= 0x10;
        let rest = read_rest(&hurt).expect("the rest");
        assert_eq!((rest.damaged.as_slice(), rest.cut), (["decks/a.json".to_string()].as_slice(), false));
        assert_eq!((rest.campaigns, rest.courses), (1, 0));
        let said: Vec<&str> = rest.backup.entries().map(|(name, _)| name).collect();
        assert_eq!(said, [names[0].0, names[3].0, names[4].0]);
    }

    /// A course study counts on notes that are files of their own: one of them lost, none of it comes back, and its neighbour does.
    #[test]
    fn a_course_that_lost_a_note_is_left_out_whole() {
        let names: [(&str, &[u8]); 6] = [
            ("decks/a.json", br#"{"id":"a","name":"Lanterns"}"#),
            ("ai/courses/one/course.json", b"{}"),
            ("ai/courses/one/notes/1.md", b"first note"),
            ("ai/courses/two/course.json", b"{}"),
            ("ai/courses/two/notes/1.md", b"other note"),
            ("manifest.json", br#"{"format":1,"decks":1,"at":7}"#),
        ];
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in names {
            zip.start_file(name, plain).expect("an entry");
            zip.write_all(data).expect("its bytes");
        }
        let whole = zip.finish().expect("a zip").into_inner();
        let place = |of: &[u8]| whole.windows(of.len()).position(|at| at == of).expect("it is there");
        let said = |rest: &Rest| rest.backup.entries().map(|(name, _)| name.to_string()).collect::<Vec<_>>();
        let mut hurt = whole.clone();
        hurt[place(b"first note")] ^= 0x10;
        let rest = read_rest(&hurt).expect("the rest");
        assert_eq!((rest.courses, rest.campaigns, rest.damaged.len()), (1, 0, 0));
        assert_eq!(said(&rest), [names[0].0, names[3].0, names[4].0, names[5].0]);
        let rest = read_rest(&whole[..place(b"other note")]).expect("what stands before the cut");
        assert_eq!(
            (said(&rest), rest.courses, rest.cut),
            (names[..3].iter().map(|n| n.0.to_string()).collect(), 1, true)
        );
    }

    /// An entry by itself, as zip lays one down: `extra` bytes after its name, and what is said of it before it or after.
    fn entry(name: &str, data: &[u8], extra: &[u8], after: Option<bool>) -> Vec<u8> {
        let mut sum = flate2::Crc::new();
        sum.update(data);
        let mut packed = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(data).expect("packed");
        let packed = packed.finish().expect("packed");
        let is = [sum.sum(), u32::try_from(packed.len()).expect("small"), u32::try_from(data.len()).expect("small")];
        let said = |is: [u32; 3]| is.map(u32::to_le_bytes).concat();
        let two = |n: usize| u16::try_from(n).expect("small").to_le_bytes();
        let mut out = ENTRY.to_le_bytes().to_vec();
        for one in [20, if after.is_some() { SAID_AFTER } else { 0 }, DEFLATED, 0, 0] {
            out.extend(two(one));
        }
        out.extend(said(if after.is_some() { [0; 3] } else { is }));
        out.extend([two(name.len()), two(extra.len())].concat());
        out.extend([name.as_bytes(), extra, &packed].concat());
        if let Some(marked) = after {
            out.extend(if marked { AFTER.to_le_bytes().to_vec() } else { Vec::new() });
            out.extend(said(is));
        }
        out
    }

    /// Walked: bytes after a name are passed by, what is said after an entry has its mark or not, and of a name met twice the
    /// later is kept in the first one's place, the manifest wherever it is.
    #[test]
    fn entries_walked_are_read_however_they_are_laid_down() {
        for after in [None, Some(true), Some(false)] {
            let walks = |odd: &[u8]| {
                let all = [
                    entry("ai/MEMORY.md", b"the first", odd, after),
                    entry("manifest.json", br#"{"format":1,"decks":2}"#, b"", after),
                    entry("ai/USER.md", b"another", b"", after),
                    entry("ai/MEMORY.md", b"the later", odd, after),
                ];
                all.concat()
            };
            for odd in [&b""[..], b"\x01\x02\x03", &[7; 300]] {
                let bytes = walks(odd);
                let held = read(&bytes).expect("a backup");
                let held: Vec<(&str, &[u8])> = held.entries().filter(|(name, _)| name.starts_with("ai/")).collect();
                assert_eq!(held, [("ai/MEMORY.md", &b"the later"[..]), ("ai/USER.md", b"another")], "{after:?}");
                assert_eq!(manifest_in(Cursor::new(&bytes)).map(|is| is.decks), Some(2));
            }
            // Under a password.
            let mut bytes = walks(b"");
            bytes[6] |= 1;
            assert!(matches!(read(&bytes), Err(ReadError::Zip(_))), "{after:?}");
            // Packed in another way, or not packed and with its length said only after it: where it ends is anybody's guess.
            for (at, way) in [(8, 12), (8, 0)] {
                let mut bytes = walks(b"");
                bytes[at] = way;
                if way == 12 || after.is_some() {
                    assert!(matches!(read(&bytes), Err(ReadError::Zip(_))), "{way} {after:?}");
                }
            }
        }
    }

    /// A folder where a file of the backup would be, and a file where a folder of it would: each is left by name, as taken.
    #[test]
    fn what_stands_in_the_way_of_a_file_is_left_there() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        root.create_dir("world/w1/files/a.js").expect("a folder");
        written(&root, "world/w2/files", b"a file").expect("written");
        let entries: [(&str, &[u8]); 4] = [
            ("world/w1/files/a.js", b"x"),
            ("world/w2/files/b.js", b"x"),
            ("world/w3/files/c.js", b"x"),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let done = restore(&connection, &root, &read(&zipped(&entries)).expect("one"), 5).expect("restored");
        let taken = ["world/w1/files/a.js", "world/w2/files/b.js"];
        assert_eq!(done.left, taken.map(|name| (name.to_string(), TAKEN.to_string())));
        assert_eq!((done.files, done.unwritten()), (1, taken.to_vec()));
        assert_eq!(root.read("world/w2/files").expect("read"), b"a file");
    }

    /// As Windows refuses a file another program has open: it stays, and the rest comes back (B1085).
    #[cfg(windows)]
    #[test]
    fn a_file_another_program_has_open_stays_and_the_rest_comes_back() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        written(&root, "world/w1/files/a.js", b"here").expect("written");
        let at = root.file_path("world/w1/files/a.js").expect("its place");
        let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(at).expect("held");
        let entries: [(&str, &[u8]); 3] = [
            ("world/w1/files/a.js", b"from the backup"),
            ("world/w1/files/b.js", b"from the backup"),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let done = restore(&connection, &root, &read(&zipped(&entries)).expect("one"), 900).expect("restored");
        drop(held);
        assert_eq!(done.unwritten(), ["world/w1/files/a.js"]);
        assert_eq!(root.read("world/w1/files/a.js").expect("read"), b"here");
        assert_eq!(root.read("world/w1/files/b.js").expect("read"), b"from the backup");
    }

    /// A campaign with no log runs, and spends: one whose log could not be put back is left out whole.
    #[test]
    fn a_campaign_whose_log_is_not_put_back_is_left_out_whole() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        root.create_dir("ai/swarm/c3/log.jsonl").expect("in the way");
        let entries: [(&str, &[u8]); 9] = [
            ("ai/swarm/c1/campaign.json", b"{}"),
            ("ai/swarm/c1/journal.jsonl", b"{}"),
            ("ai/swarm/c1/log.jsonl", b""),
            ("ai/swarm/c2/campaign.json", b"{}"),
            ("ai/swarm/c3/campaign.json", b"{}"),
            ("ai/swarm/c3/log.jsonl", b""),
            ("ai/swarm/c4/campaign.json", b"{}"),
            ("ai/swarm/gates-d1/gates.jsonl", b"{}"),
            ("manifest.json", br#"{"format":1}"#),
        ];
        let backup = read(&zipped(&entries)).expect("one");
        let puts: Puts<'_> = &mut |together, name, data| {
            let refused = Refusal::Io { path: name.to_string(), error: "Access is denied. (os error 5)".into() };
            if ["ai/swarm/c1/log.jsonl", "ai/swarm/c4/log.jsonl"].contains(&name) {
                Err(refused)
            } else {
                put(&root, together, name, data)
            }
        };
        let done = work_on(
            &connection,
            &root,
            &backup,
            900,
            System { windows: false, names: &Names::default(), puts, out: &[] },
        );
        assert_eq!(
            under(&dir.path().join("data/ai")),
            ["swarm/c2/campaign.json", "swarm/c2/log.jsonl", "swarm/gates-d1/gates.jsonl"]
        );
        let mut left = done.unwritten();
        left.sort_unstable();
        let all = ["c1/campaign.json", "c1/journal.jsonl", "c1/log.jsonl", "c3/campaign.json", "c3/log.jsonl"];
        let all = all.into_iter().chain(["c4/campaign.json", "c4/log.jsonl"]).map(|name| format!("ai/swarm/{name}"));
        assert_eq!(left, all.collect::<Vec<_>>());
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
                    found.push(path.strip_prefix(dir).expect("under it").to_string_lossy().replace('\\', "/"));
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
        assert!(matches!(read(b"not a zip"), Err(ReadError::NotABackup)));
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
        let refused = |room: Room| matches!(read_within(&bytes, room), Err(ReadError::TooMuch));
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
        // The other way round too: what is set here stays over a backup that says nothing of it.
        let bounds = |mut settings: NeuePreferences, x: f32| {
            settings.window =
                kotlinx::decode(&format!(r#"{{"x":{x},"y":1,"width":2,"height":3}}"#), &backup::CONFIG).ok();
            settings
        };
        let turned = kept_on_this_device(bounds(here.clone(), 5.0), &bounds(from.clone(), 7.0));
        assert_eq!(turned.window.as_ref().map(|at| at.x), Some(7.0), "the window is this screen's");
        for field in AI_DEVICE {
            assert_eq!(fields(&turned.ai).get(field), theirs.get(field), "{field}");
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
        for other in
            ["ai/other.json", "ai/courses/c/notes.json", "ai/coursesold/course.json", "world/w1/files/course.json"]
        {
            assert_eq!(&*as_put_back(other, text("STUDYING").as_bytes()), text("STUDYING").as_bytes(), "{other}");
        }
        // And so through a restore itself.
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (connection, root) = store(dir.path());
        let studying = text("STUDYING");
        let bytes = zipped(&[(path, studying.as_bytes()), ("manifest.json", br#"{"format":1}"#)]);
        restore(&connection, &root, &read(&bytes).expect("one"), 5).expect("restored");
        let put = String::from_utf8(root.read(path).expect("read")).expect("words");
        assert_eq!(course::read(Some(&put)).expect("a course").state, course::CourseState::Paused);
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
