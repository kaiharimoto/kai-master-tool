//! Backups (`backup/BackupCenter.kt`): made by themselves the first time a new version opens over somebody's work, before it
//! changes anything, and once a week; by hand; and before a restore. The newest ten are kept in the preview's own folder,
//! `backups/`, each a `.nmtbackup` the Kotlin app reads too (`docs/formats/NMTBACKUP.md`), written out as one file and
//! restored from one.
//!
//! What a backup holds and how one is put back is [`neue_store::backup`]'s, which checks every member's place before it is
//! written. Here is when one is made, the list of them, and what is said. Each is made and put back on a thread of its own,
//! one at a time, on a connection of its own; what it ended with waits for the window's next tick ([`follow`]).

#[cfg(test)]
mod small;
mod whose;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::UNIX_EPOCH;

use neue_core::ai::seminar::seminar;
use neue_core::backup::paths::{self, Route};
use neue_core::backup::{self as rules, BackupManifest};
use neue_core::kotlin;
use neue_core::library::deck_library::starting_deck;
use neue_core::model::card::Format;
use neue_core::prep::dates;
use neue_core::stored::documents;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::{DataRoot, Refusal};
use neue_store::adopt::Stops;
use neue_store::backup::{self as store, Backup, Made, Newer, Rest, Restored};
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use neue_store::start::{self, Began};

use crate::ai::crews::{self, Arrivals};
use crate::builder::Form;
use crate::kept_pages;
use crate::library::{self, civil};
use crate::menus::Ask;
use crate::own_art;
use crate::pages::duel::duels::Duels;
use crate::shell::{After, App, Dialog, Held, Menu, Note, Row, Waker};
use crate::webs::{self, Webs};
use crate::world::Worlds;
use crate::{prep, present, world};

/// The folder in the preview's own, and the file in it that says which version last opened it.
const DIR: &str = "backups";
const MARKER: &str = "backups/last-version.txt";
/// The version a backup is owed from, for as long as one is: a first that could not be made, or was cut off (B116).
const OWED: &str = "backups/owed.txt";
/// Says which backup was last put back, by its name.
const LAST: &str = "backups/last-restored.txt";
/// Names the backup being put back, from before the first of it is written until the last is (LATER 53): there as the app opens, it
/// ended in the middle.
const HALF: &str = "backups/restoring.txt";
/// How many are kept (`Backups.toDelete`'s `keep`).
const KEPT: usize = 10;
/// Its kind to the system (`deliverFile`).
const BACKING_UP: &str = "Backing up";
const RESTORING: &str = "Restoring";
const LEAVE_FIRST: &str = "Leave the table first: a backup is not put back while a duel is open to another device";
const NOT_MADE: &str = "The backup could not be made";

/// Where what was kept of the Kotlin app's data is put back, as a note says it.
const KEPT_IN: &str = "Settings \u{203a} Data & offline \u{203a} Backups & restore";
/// How long a note of a few lines stays.
const READ_IN: i64 = 30_000;

/// The dialog's own names.
const CANCEL: &str = "restore:cancel";
const FROM_FILE: &str = "restore:file";
const ONE: &str = "restore:";

/// One in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its file's name.
    pub file: String,
    /// What it says of itself.
    pub manifest: BackupManifest,
}

/// The settings documents of a backup that did not read, in words; or why none could be put in place.
type Put = Result<Vec<&'static str>, store::RestoreError>;

/// What the window holds of what a restore's settings go over.
#[derive(PartialEq)]
struct Stood(NeuePreferences, Format, bool);

/// What a thread did.
enum Told {
    /// What it is doing now, or nothing.
    Working(Option<&'static str>),
    /// A restore is over that stopped before its end, or never began.
    NotRestored,
    /// The folder holds others than it did.
    Changed,
    /// Said.
    Note(String),
    /// Said for long enough to be read twice.
    Lasting(String),
    /// What of the Kotlin app's could not be read, and where all of it is kept: said again only where the start's own words are gone.
    Unread(String, String),
    /// One made to be kept elsewhere, and what was recorded here, which is in none.
    Exported(String, Vec<u8>, Recorded),
    /// A backup is read whole, how things are is kept, and its files are put in the place of these from now on.
    PutsBack,
    /// A backup's decks and files put back: its settings documents go over what the window holds now, once that is written, and what to
    /// say then.
    Restored(Box<Backup>, String),
    /// Those put in place too, or why not, with what the window held as they were begun, and how much was written to the library once
    /// they were.
    Settled(Box<Backup>, String, Put, Box<Stood>, u64),
    /// A backup is damaged, and what still reads of it can be put back, once the person says so.
    Hurt(String, Box<Rest>),
    /// It stopped before its end for want of room, with so many decks back: what did change is read again all the same.
    Full(Box<Backup>, usize),
}

/// The recordings on this device: too large for a backup, and in none (kai's own rule).
#[derive(Debug, Default, PartialEq, Eq)]
struct Recorded {
    talks: usize,
    seminars: usize,
    bytes: u64,
}

impl Recorded {
    fn of(root: &DataRoot) -> Self {
        let (mut talks, mut out) = (HashSet::new(), Self::default());
        for file in root.files("present").unwrap_or_default() {
            let parts: Vec<&str> = file.split('/').collect();
            if parts.len() > 3 && parts[2] == "takes" {
                talks.insert(parts[1].to_string());
                out.bytes += root.size(&file).unwrap_or_default();
            }
        }
        for file in
            root.files(seminar::AUDIO).unwrap_or_default().iter().filter(|file| file.strip_suffix(".wav").is_some())
        {
            out.seminars += 1;
            out.bytes += root.size(file).unwrap_or_default();
        }
        out.talks = talks.len();
        out
    }

    /// What a backup made here lacks, in words; `connected` where Ai is. None where it lacks nothing.
    fn lacks(&self, connected: bool) -> Option<String> {
        let some = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
        let of: Vec<String> =
            [some(self.talks, "talk"), some(self.seminars, "seminar")].into_iter().flatten().collect();
        let size = match self.bytes / 1_000_000 {
            0 => "under 1 MB".to_string(),
            size => format!("{size} MB"),
        };
        let recordings = (!of.is_empty()).then(|| format!("the recordings of {} ({size})", of.join(" and ")));
        match (connected, recordings) {
            (true, Some(recordings)) => Some(format!("Ai's connection and its key, and {recordings}")),
            (true, None) => Some("Ai's connection and its key".to_string()),
            (false, recordings) => recordings,
        }
    }
}

/// The backup that was made to be kept elsewhere goes there, and what it lacks is said: whoever gives the old device away is told now, as nothing says
/// it later (B1893). A phone hands the file on and hears no more of it.
fn handed_out(app: &mut App, name: String, bytes: Vec<u8>, recorded: &Recorded) {
    let lacks = recorded.lacks(!app.settings().ai.connections.is_empty());
    app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 });
    if app.android {
        if let Some(lacks) = lacks {
            app.note_lasting(format!("Not in that backup: {lacks}."), READ_IN);
        }
    } else {
        app.with(|backups: &mut Backups, _| backups.lacks = lacks);
    }
}

/// So many decks, in words.
fn of_decks(n: usize) -> String {
    match n {
        1 => "1 deck".to_string(),
        n => format!("{n} decks"),
    }
}

/// How many decks a backup says it holds.
fn said_of(manifest: &BackupManifest) -> usize {
    usize::try_from(manifest.decks).unwrap_or_default()
}

/// What the backup that was just saved does not hold, for whoever says that it was: once.
pub fn lacks(app: &mut App) -> Option<String> {
    app.with(|backups: &mut Backups, _| backups.lacks.take())
}

/// `BackupCenter`.
pub struct Backups {
    /// What the one handed out does not hold, until it is saved.
    lacks: Option<String>,
    /// The backups, newest first.
    kept: Vec<Entry>,
    /// What each file said of itself while its size and its time are what they were.
    known: HashMap<String, (u64, u128, Option<BackupManifest>)>,
    working: Option<&'static str>,
    told: (Sender<Told>, Receiver<Told>),
    /// One at a time.
    turn: Arc<Mutex<()>>,
    /// `cameFrom`: the backup last put back, by its name, which the next one made does not let go of (B1000).
    came_from: Arc<Mutex<Option<String>>>,
    clock: fn() -> i64,
    /// Whether a restore's settings are on their way into the library.
    settling: bool,
    /// Whether a backup is being put back: Auto save waits (B1357).
    restoring: bool,
    /// The open deck as the library had it before.
    stood: Option<StoredDeck>,
    /// Whether what is asked for is done before it returns: a test's.
    at_once: bool,
}

impl Held for Backups {
    fn make(app: &App) -> Self {
        let mut made = Backups {
            lacks: None,
            kept: Vec::new(),
            known: HashMap::new(),
            working: None,
            told: channel(),
            turn: Arc::default(),
            came_from: Arc::default(),
            clock: library::now,
            settling: false,
            restoring: false,
            stood: None,
            at_once: false,
        };
        made.read(app);
        made
    }
}

/// What a thread needs of the app.
struct Work {
    newer: Newer,
    root: DataRoot,
    version: String,
    device: String,
    /// Told of the conversations another device's backup brings, where anybody keeps what is known of them.
    arrivals: Option<Arrivals>,
    zone: fn(i64) -> i64,
    clock: fn() -> i64,
    came_from: Arc<Mutex<Option<String>>>,
    tell: Sender<Told>,
    waker: Waker,
}

impl Backups {
    /// The folder read again.
    fn read(&mut self, app: &App) {
        let Some(root) = &app.folder else { return };
        self.kept = files(root).into_iter().map(|file| self.entry(root, file)).collect();
    }

    /// One, read only when its file is another than it was; one that does not read is known by its name and its time.
    fn entry(&mut self, root: &DataRoot, file: String) -> Entry {
        let opened = root.file_path(&format!("{DIR}/{file}")).ok().and_then(|path| File::open(path).ok());
        let stat = opened.as_ref().and_then(|file| file.metadata().ok());
        let modified = stat.as_ref().and_then(|stat| stat.modified().ok());
        let modified = modified.and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_millis());
        let length = stat.map_or(0, |stat| stat.len());
        let known = self.known.get(&file).filter(|(l, m, _)| (*l, *m) == (length, modified));
        let manifest = if let Some((_, _, manifest)) = known {
            manifest.clone()
        } else {
            let read = opened.and_then(store::manifest_in);
            self.known.insert(file.clone(), (length, modified, read.clone()));
            read
        };
        let manifest = manifest.unwrap_or_else(|| named(&file, i64::try_from(modified).unwrap_or(0)));
        Entry { file, manifest }
    }

    /// The backups, newest first.
    pub fn kept(&self) -> &[Entry] {
        &self.kept
    }

    /// `does`, on a thread of its own, once whatever is being done is done.
    fn start(&mut self, app: &mut App, does: impl FnOnce(&Work) + Send + 'static) {
        let Some(root) = app.folder.clone() else { return };
        let work = Work {
            newer: newer(app),
            root,
            version: app.version.clone(),
            device: app.device.clone(),
            arrivals: crews::arrivals(app),
            zone: app.zone,
            clock: self.clock,
            came_from: Arc::clone(&self.came_from),
            tell: self.told.0.clone(),
            waker: app.waker.clone(),
        };
        let turn = Arc::clone(&self.turn);
        let run = move || {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            does(&work);
            work.waker.wake();
        };
        if self.at_once {
            run();
        } else if let Err(why) = thread::Builder::new().name("backups".into()).spawn(run) {
            (self.working, self.restoring) = (None, false);
            present::holder::holds(app, false);
            let _ = self.told.0.send(Told::Note(format!("{NOT_MADE}: {why}")));
        }
    }
}

/// The backups in `root`, by name, the newest first.
fn files(root: &DataRoot) -> Vec<String> {
    let mut files: Vec<String> = root.list(DIR).unwrap_or_default().into_iter().filter(|name| is_one(name)).collect();
    files.sort_by(|a, b| kotlin::compare(b, a));
    files
}

/// Whether a file of this name is a backup (`extension == Backups.EXTENSION`).
fn is_one(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, kind)| kind == rules::EXTENSION)
}

/// What a backup that does not read is taken for: made when its file was, for the reason in its name.
fn named(file: &str, at: i64) -> BackupManifest {
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let reason = name.split_once(' ').map_or(name, |(_, reason)| reason);
    BackupManifest { reason: reason.to_string(), ..BackupManifest { at, ..bare() } }
}

/// A manifest that says nothing (`BackupManifest()`).
fn bare() -> BackupManifest {
    neue_core::kotlinx::constant("{}")
}

/// `yyyy-MM-dd HHmm`, `ahead` milliseconds ahead of UTC.
fn stamp(at: i64, ahead: i64) -> String {
    let here = at + ahead;
    let (year, month, day) = civil(here.div_euclid(86_400_000));
    let minutes = here.rem_euclid(86_400_000) / 60_000;
    format!("{year:04}-{month:02}-{day:02} {:02}{:02}", minutes / 60, minutes % 60)
}

/// When a backup was made, as the app writes a moment (`BackupCenter.date`).
fn date(at: i64, zone: fn(i64) -> i64, now: i64) -> String {
    dates::short(at, i32::try_from(zone(at) / 60_000).unwrap_or(0), Some(now))
}

/// Why a restore stopped, as it is said.
fn failed(why: impl std::fmt::Display) -> String {
    format!("The backup could not be restored: {why}")
}

/// What is said of the decks of a backup that were not put back (`BackupCenter.without`).
fn without(decks: usize) -> String {
    match decks {
        0 => String::new(),
        1 => ". One of its decks could not be read, and was left out".to_string(),
        many => format!(". {many} of its decks could not be read, and were left out"),
    }
}

impl Work {
    fn say(&self, told: Told) {
        // The app may have closed; then there is no one to tell.
        let _ = self.tell.send(told);
    }

    /// `write(reason)`: one made and put in the folder, the oldest let go past ten. Its name.
    fn write(&self, reason: &str) -> Result<String, String> {
        self.write_and(reason, true).map_err(|unmade| unmade.why)
    }

    /// `write(reason, trims)`: one made and put in the folder, and where it `trims` the oldest let go past ten. Its name.
    fn write_and(&self, reason: &str, trims: bool) -> Result<String, Unmade> {
        self.say(Told::Working(Some(BACKING_UP)));
        let made = self.made(reason, trims);
        self.say(Told::Working(None));
        self.say(Told::Changed);
        made
    }

    /// The backup last put back, by its name: since the app opened, or before.
    fn came_from(&self) -> Option<String> {
        let here = self.came_from.lock().unwrap_or_else(PoisonError::into_inner).clone();
        here.or_else(|| Some(kotlin::trim(&String::from_utf8(self.root.read(LAST).ok()?).ok()?).to_string()))
    }

    fn made(&self, reason: &str, trims: bool) -> Result<String, Unmade> {
        let at = (self.clock)();
        let connection = neue_store::open(&self.root).map_err(|why| Unmade::from(why.to_string()))?;
        let made = Made { version: &self.version, reason, device: &self.device, at };
        let bytes = store::write_with(&connection, &self.root, &made, &self.newer)
            .map_err(|why| Unmade { why: why.to_string(), full: why.is_full() })?;
        // Files alone: a folder in the way is no backup, and stops this one as it did.
        let there = self.root.files(DIR).unwrap_or_default();
        let taken: Vec<String> =
            there.iter().filter_map(|path| path.strip_prefix(DIR)?.strip_prefix('/')).map(str::to_string).collect();
        let name = rules::free_name(&rules::file_name(&stamp(at, (self.zone)(at)), reason), &taken);
        let wrote = self.root.create_dir(DIR).and_then(|()| self.root.write(&format!("{DIR}/{name}"), &bytes));
        // Why, without the long name of the file it was being written to.
        wrote.map_err(|why| Unmade {
            full: why.is_full(),
            why: match why {
                Refusal::Io { error, .. } | Refusal::Held { error, .. } => {
                    neue_profile::system_words(&error).to_string()
                }
                other => other.to_string(),
            },
        })?;
        if trims {
            let came_from = self.came_from();
            // Neither the one just made, which goes by a name before the others' where a clock was ahead, nor the last put back.
            let (stay, others): (Vec<String>, Vec<String>) =
                files(&self.root).into_iter().partition(|file| *file == name || Some(file) == came_from.as_ref());
            for old in rules::to_delete(&others, KEPT - stay.len()) {
                let _ = self.root.remove_file(&format!("{DIR}/{old}"));
            }
        }
        Ok(name)
    }

    /// `onOpen()`: which version is here, and then a backup, when this is a new version over somebody's work or a week has passed.
    ///
    /// The version is written first and whatever comes of the backup: [`start`] tells by it whose data the folder holds, so one left
    /// at the version before had the next start take this app's own data for another's. What is owed is kept beside it.
    fn opened(&self) {
        let said = |name: &str| {
            let text = self.root.read(name).ok().and_then(|bytes| String::from_utf8(bytes).ok())?;
            Some(kotlin::trim(&text).to_string())
        };
        let from = said(OWED).or_else(|| said(MARKER)).filter(|from| !kotlin::is_blank(from));
        let _ = self.root.create_dir(DIR);
        let owes = || {
            if from.as_deref() != Some(self.version.as_str()) {
                let _ = self.root.write(OWED, from.as_deref().unwrap_or_default().as_bytes());
            }
        };
        owes();
        if self.root.write(MARKER, self.version.as_bytes()).is_err() {
            // The last room there was went to what is owed, and who is here matters more: a start is refused without it.
            let _ = self.root.remove_file(OWED);
            let _ = self.root.write(MARKER, self.version.as_bytes());
            owes();
        }
        match self.first(from.as_deref()) {
            // None is owed where none was.
            Ok(()) => drop(self.root.remove_file(OWED)),
            Err(why) => {
                let words = format!("A backup could not be made: {why}. Neue tries again when it next opens");
                self.say(Told::Lasting(words));
            }
        }
        neue_store::start::clear_halves(&self.root);
    }

    /// The backup that is due where `from` was here last, if one is. A library that cannot be read is no library with nothing in it.
    fn first(&self, from: Option<&str>) -> Result<(), String> {
        let library = neue_store::open(&self.root).map_err(|why| why.to_string())?;
        let decks = neue_store::decks::has_any(&library).map_err(|why| why.to_string())?;
        drop(library);
        let has_data = decks || self.root.read("ai/MEMORY.md").is_ok();
        // Only the newest is read, but where a clock was ahead of this one (B1070).
        let now = (self.clock)();
        // Before a backup is made, so that it holds them: a skill Ai wrote before its texts were kept is held to the app's own of today.
        crate::ai::skill_files::settle(&self.root, now);
        let mut made_at = files(&self.root).into_iter().map(|file| Backups::bare_entry(&self.root, file).manifest.at);
        let last_at = made_at.find(|at| *at <= now);
        match rules::due(from, &self.version, last_at, now, has_data) {
            Some(reason) => self.write(&reason).map(drop),
            None => Ok(()),
        }
    }

    /// `restore(name, bytes)`: everything `bytes` hold put back, after a backup of how things are now, which lets go of none, so
    /// that whoever looks for the good one still has them all. The settings documents are left to the window, which holds them
    /// and may change them meanwhile (Kotlin's `withContext(Dispatchers.Main)`).
    ///
    /// Of one that is damaged nothing is put back yet: the person is asked first about what still reads of it.
    fn restore(&self, name: &str, bytes: &[u8]) {
        self.say(Told::Working(Some(RESTORING)));
        let refused = |why| match why {
            store::ReadError::NotABackup => "That file is not a Neue Master Tool backup".to_string(),
            store::ReadError::TooMuch => failed(TOO_MUCH),
            store::ReadError::Zip(_) => failed(DAMAGED),
        };
        // One cut off between two entries reads to its end, and says nothing of itself.
        let hurt = |why| match store::read_rest(bytes) {
            Ok(rest) => Told::Hurt(name.to_string(), Box::new(rest)),
            Err(_) => Told::Note(refused(why)),
        };
        match store::read(bytes) {
            Ok(backup) => return self.restored(name, backup, None),
            Err(why @ store::ReadError::TooMuch) => self.say(Told::Note(refused(why))),
            Err(why) => self.say(hurt(why)),
        }
        // Nothing is put back yet, and what is changed until the person answers is saved as ever.
        self.say(Told::NotRestored);
        self.say(Told::Working(None));
    }

    /// `backup` put back, of which some was `lost`, in words, where the file was damaged.
    fn restored(&self, name: &str, backup: Backup, lost: Option<&str>) {
        self.say(Told::Working(Some(RESTORING)));
        let done = self.put_back(name, backup, lost);
        self.say(match done {
            Ok((backup, done, _)) if done.full => Told::Full(Box::new(backup), done.decks),
            // Its settings are still to come.
            Ok((backup, _, said)) => return self.say(Told::Restored(Box::new(backup), said)),
            Err(said) => Told::Note(said),
        });
        self.say(Told::NotRestored);
        self.say(Told::Working(None));
        self.say(Told::Changed);
    }

    /// The backup's work put back: what was, and what is said of it. The words of what stops it are a person's, never a program's.
    fn put_back(&self, name: &str, backup: Backup, lost: Option<&str>) -> Result<(Backup, Restored, String), String> {
        // Without one of how things are, nothing is put over them.
        *self.came_from.lock().unwrap_or_else(PoisonError::into_inner) = Some(name.to_string());
        let _ = self.root.create_dir(DIR).and_then(|()| self.root.write(LAST, name.as_bytes()));
        let kept = self.write_and("Before restoring", false);
        kept.map_err(|unmade| failed(if unmade.full { NO_ROOM } else { NOT_KEPT }))?;
        self.say(Told::Working(Some(RESTORING)));
        let connection = neue_store::open(&self.root).map_err(|_| failed(WENT_WRONG))?;
        let now = (self.clock)();
        // What the backup writes over is kept beside it, as everything else that changes a skill keeps it.
        crate::ai::skill_files::settle(&self.root, now);
        // A disk that takes no line of it takes none of the backup either, and that is said.
        let _ = self.root.write(HALF, name.as_bytes());
        self.say(Told::PutsBack);
        let unmarked = self.arrive(&backup);
        let done = store::restore_work_but(&connection, &self.root, &backup, now, &unmarked);
        // One cut short does not say when it was made.
        let made = if backup.manifest.at == 0 { "the backup".into() } else { date(backup.manifest.at, self.zone, now) };
        let out = lost.unwrap_or_default().to_string()
            + &without(done.decks_left())
            + &left_out(&done.unnamed(), &done.unwritten())
            + &same(&done.folded());
        let said = format!("Restored {} from {made}{out}", of_decks(done.decks));
        Ok((backup, done, said))
    }
}

impl Work {
    /// The conversations that come from another device by `backup` marked so, all at once, before any is in its place. Where they
    /// cannot be, they are not to be put there, for they would pass for ones this device knows all of: their entries' names.
    fn arrive(&self, backup: &Backup) -> Vec<String> {
        let Some(told) = &self.arrivals else { return Vec::new() };
        let (talks, entries): (Vec<_>, Vec<_>) = whose::arriving(backup, &self.root, &self.device).into_iter().unzip();
        if talks.is_empty() || told(&talks).is_ok() { Vec::new() } else { entries }
    }
}

/// What is said of a restore of a damaged backup, after how many decks came back.
const LOST: &str = ". What could not be read of it was left out";

/// What is damaged of `rest`, and what of it can be put back. A deck is called what the one of its id here is called (`known`), since
/// its own name went with it.
fn hurt_words(rest: &Rest, known: &HashMap<String, String>) -> String {
    let id = |entry: &str| entry.strip_prefix("decks/")?.strip_suffix(".json").map(str::to_string);
    let of = |route: Route| rest.damaged.iter().map(String::as_str).filter(move |entry| paths::route(entry) == route);
    let mut said = Vec::new();
    let decks = of(Route::Deck).count();
    let called: Vec<String> = of(Route::Deck)
        .filter_map(|entry| known.get(&id(entry)?))
        .take(3)
        .map(|name| format!("\u{201c}{}\u{201d}", crate::library::named(name)))
        .collect();
    if decks > 0 {
        let many = if decks == 1 { "One of its decks is".to_string() } else { format!("{decks} of its decks are") };
        let which = if called.is_empty() {
            String::new()
        } else if called.len() == decks {
            format!(" ({})", called.join(", "))
        } else {
            format!(" ({} among them)", called.join(", "))
        };
        said.push(format!("{many} damaged{which}."));
    }
    let mut settings: Vec<&str> = rest.damaged.iter().filter_map(|entry| in_words(entry)).collect();
    settings.sort_unstable();
    settings.dedup();
    if !settings.is_empty() {
        said.push(format!("Its {} are damaged.", settings.join(" and ")));
    }
    let files: Vec<&str> = [Route::Ai, Route::AiCampaign, Route::File].into_iter().flat_map(of).collect();
    if !files.is_empty() {
        let many = if files.len() == 1 {
            "One of its files is".to_string()
        } else {
            format!("{} of its files are", files.len())
        };
        said.push(format!("{many} damaged ({}).", names(&files)));
    }
    let whole = |many: usize, one: &str| match many {
        0 => None,
        1 => Some(format!("a {one}")),
        n => Some(format!("{n} {one}s").replace("studys", "studies")),
    };
    let wholes = [whole(rest.campaigns, "Heavy Swarm campaign"), whole(rest.courses, "course study")];
    let wholes: Vec<String> = wholes.into_iter().flatten().collect();
    if !wholes.is_empty() {
        said.push(format!("Not all of {} can be read, so none of it is put back.", wholes.join(" and ")));
    }
    if rest.cut {
        said.push("It can be read only part of the way, so nobody can say what else was in it.".to_string());
    }
    if said.is_empty() {
        said.push("Some of it is damaged.".to_string());
    }
    let (reads, all) = (rest.decks(), usize::try_from(rest.backup.manifest.decks).unwrap_or(0));
    said.push(match reads {
        0 => "What else is in it can be put back.".to_string(),
        n if all > n => format!("{n} of its {all} decks can be put back, with what else is in it."),
        1 => "One deck can be put back, with what else is in it.".to_string(),
        n => format!("Its {n} decks can be put back, with what else is in it."),
    });
    said.push(
        "That takes the place of what you have here of the same decks and files. What cannot be read is left out, and what you \
         have here of it stays. How things are now is backed up first."
            .to_string(),
    );
    said.join(" ")
}

/// Why a backup could not be made, and whether for want of room.
struct Unmade {
    why: String,
    full: bool,
}

impl From<String> for Unmade {
    fn from(why: String) -> Self {
        Self { why, full: false }
    }
}

/// `BackupRoom.TOO_MUCH`, and why else a backup was not restored (`Restores.DAMAGED`, `NO_ROOM`, `NOT_KEPT`, `WENT_WRONG`).
const TOO_MUCH: &str = "it holds far more than a file of its size should";
const DAMAGED: &str = "the file is damaged";
const NO_ROOM: &str = "the disk is full";
const NOT_KEPT: &str = "a backup of how things are now could not be made first";
const WENT_WRONG: &str = "something in it could not be put in place";

/// What is said of the files that were not put back, by name (`Restores.leftOut`): the `unnamed`, which Windows has no files
/// called, and the `unwritten`.
fn left_out(unnamed: &[&str], unwritten: &[&str]) -> String {
    let first = match unnamed.len() {
        0 => String::new(),
        1 => format!(". One file was left out: Windows has no files of its name ({})", names(unnamed)),
        n => format!(". {n} files were left out: Windows has no files of their names ({})", names(unnamed)),
    };
    first
        + &match unwritten.len() {
            0 => String::new(),
            1 => format!(". One file could not be written, and was left out ({})", names(unwritten)),
            n => format!(". {n} files could not be written, and were left out ({})", names(unwritten)),
        }
}

/// What is said of the files whose names differ only in capitals from one that is here, on a disk that has one for both.
fn same(folded: &[&str]) -> String {
    match folded {
        [] => String::new(),
        [one] => format!(". \u{201c}{one}\u{201d} was left out: a file here differs from it only in capitals"),
        all => {
            let more = if all.len() > 3 { format!(" and {} more", all.len() - 3) } else { String::new() };
            let first = all[..all.len().min(3)].join(", ");
            let many = all.len();
            format!(". {many} files were left out, each differing from one here only in capitals: {first}{more}")
        }
    }
}

/// The first three of `paths` by their own names, a long one clipped, and how many more there are.
fn names(paths: &[&str]) -> String {
    let said: Vec<String> = paths
        .iter()
        .take(3)
        .map(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            if kotlin::length(name) <= 40 {
                return name.to_string();
            }
            let mut long = 0;
            let fits = |c: &char| {
                long += c.len_utf16();
                long < 40
            };
            name.chars().take_while(fits).chain(['\u{2026}']).collect()
        })
        .collect();
    let said = said.join(", ");
    if paths.len() > 3 { format!("{said} and {} more", paths.len() - 3) } else { said }
}

/// What is said of a restore that the disk ran out of room for, `decks` of it put back (`Restores.full`).
fn full(decks: usize) -> String {
    let back = if decks == 1 { "1 deck is".to_string() } else { format!("{decks} decks are") };
    format!(
        "The disk is full, so the restore stopped before its end: {back} back, and your settings stay as they were. Make room and \
         restore it again"
    )
}

impl Backups {
    /// One read by itself.
    fn bare_entry(root: &DataRoot, file: String) -> Entry {
        let opened = root.file_path(&format!("{DIR}/{file}")).ok().and_then(|path| File::open(path).ok());
        let at = opened.as_ref().and_then(|file| file.metadata().ok()?.modified().ok());
        let at = at.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
        let at = at.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0));
        let manifest = opened.and_then(store::manifest_in).unwrap_or_else(|| named(&file, at));
        Entry { file, manifest }
    }
}

// ---- what is asked of them -------------------------------------------------------------------------------------------

/// What is being done to them, to be said in the place of what does it.
pub fn working(app: &App) -> Option<&'static str> {
    app.held::<Backups>().and_then(|backups| backups.working)
}

/// The setting's own words: the last one and why it was made, and when they are made.
pub fn help(app: &App) -> String {
    let last = app.held::<Backups>().and_then(|backups| Some((backups.kept.first()?, (backups.clock)())));
    let last = last.map_or_else(
        || "None yet. ".to_string(),
        |(last, now)| {
            let made = date(last.manifest.at, app.zone, now);
            format!("Last: {made} \u{b7} {}. ", kotlin::lowercase(&last.manifest.reason))
        },
    );
    format!(
        "{last}One is made by itself the first time a new version opens, before it changes anything, and once a week; the \
         last ten are kept. Each holds your decks, webs, Prep, settings, Ai's notes and your own pictures."
    )
}

/// The folder read again, for a page that shows it.
pub fn reread(app: &mut App) {
    app.with(|backups: &mut Backups, app| backups.read(app));
}

/// What the app holds that is not written yet, written before it is read for a backup.
fn settle(app: &mut App) {
    prep::keep(app);
    webs::keep_typed(app);
    world::keep(app);
    present::holder::flushed(app);
    // The duel's last move is in what is kept, and nothing of it is written over what is put back.
    if app.held::<Duels>().is_some() {
        app.with(|duels: &mut Duels, _| duels.close());
    }
    let Some(library) = &app.library else { return };
    // One that is not written over because this build cannot read it whole goes into the backup as it is stored.
    let _ = prefs::save_neue_ui(library, app.settings());
    let _ = prefs::save_classic_choices(library, app.builder.format, app.builder.prefs.search_effects);
}

/// The settings, the webs and Prep as the window has them, where [`settle`] did not get them into the library.
fn newer(app: &App) -> Newer {
    let webs = app.held::<Webs>().filter(|_| webs::owed(app)).map(|webs| webs.library().clone());
    let prep = app.held::<prep::Prep>().filter(|_| prep::owed(app)).map(|prep| prep.doc().clone());
    let library = app.library.as_deref();
    let kept = library.and_then(|library| prefs::neue_ui(library).ok()).filter(|kept| kept.readable);
    let settings = app.settings().clone().sanitised();
    let settings = kept.filter(|kept| kept.value != settings).map(|_| settings);
    let kept = library.and_then(|library| prefs::classic_ui(library).ok()).filter(|kept| kept.readable);
    let choices = (app.builder.format, app.builder.prefs.search_effects);
    let choices = kept.filter(|kept| (kept.value.format, kept.value.search_effects) != choices).map(|_| choices);
    Newer { webs, prep, settings, choices }
}

/// Begins `does`, said to be `doing` from now on. A scene keeps nothing, and says so.
fn begin(app: &mut App, doing: Option<&'static str>, does: impl FnOnce(&Work) + Send + 'static) {
    if app.folder.is_none() {
        app.note("This window keeps nothing, so there is nothing to back up");
        return;
    }
    settle(app);
    app.with(|backups: &mut Backups, app| {
        backups.working = doing;
        backups.start(app, does);
    });
    follow(app);
}

/// As the app opens (`onOpen`): called once its version is known, for the preview's own library.
pub fn opened(app: &mut App) {
    if app.folder.is_some() {
        begin(app, None, Work::opened);
    }
}

/// How many decks the new Neue found, and how many of them the page Decks does not show, since they are in a web.
fn decks_here(all: usize, on_format: usize) -> String {
    match (all, on_format) {
        (0, _) => "Your settings are here.".to_string(),
        (1, 0) => "Your deck is here.".to_string(),
        (1, _) => "Your deck is here, on Format.".to_string(),
        (all, 0) => format!("Your {all} decks are here."),
        (all, some) if some == all => format!("Your {all} decks are here, all of them on Format."),
        (all, some) => format!("Your {all} decks are here, {some} of them on Format."),
    }
}

/// What this start did with the Kotlin app's data before anything was read ([`neue_store::start`]), said once the window is open.
/// After a first start every file is looked at too, away from the window, and what does not read is said.
pub fn began(app: &mut App, began: &Began) {
    let newer = not_kept_words(app);
    let said = match began {
        Began::AsEver if half_restored(app, &newer) || newer.is_empty() => return,
        Began::AsEver => String::new(),
        Began::Gone => "The file with your decks is not in the data folder, though Neue was used here, so this is an empty Neue. If the \
                        file may come back, close Neue and wait for it. If not, \
                        Settings \u{203a} Data & offline \u{203a} Backups & restore can restore your decks."
            .to_string(),
        Began::Kept(kept) => {
            let links = match kept.links {
                0 => String::new(),
                1 => " What one link in the data folder leads to is not in the copy.".to_string(),
                links => format!(" What {links} links in the data folder lead to is not in the copy."),
            };
            let cut_off = cut_off_words(kept.recovered, kept.unrecovered);
            let is_kept = format!("Everything as it was is kept too, in {KEPT_IN}.{links}{cut_off}{newer}");
            // The page Decks leaves a web's decks to Format: a count of both alone looks there as if some were gone.
            let held = &kept.held.decks;
            let webs = app.library.as_ref().and_then(|library| prefs::webs(library).ok());
            let on_format = webs.map_or(0, |webs| held.iter().filter(|deck| webs.value.holds(&deck.entry.id)).count());
            let decks = decks_here(held.len(), on_format);
            app.notes.beside(Note::new(format!("This is the new Neue. {decks} {is_kept}")).lasting(READ_IN).staying());
            begin(app, None, move |work| {
                let unread = start::unread(&work.root);
                if !unread.is_empty() {
                    work.say(Told::Unread(format!("{}.", unread_words(&unread)), is_kept));
                }
            });
            return;
        }
        Began::PutBack(back) => {
            let aside =
                back.aside.as_ref().map_or(String::new(), |aside| format!(" What they replaced is kept in {aside}."));
            // The way back leaves the copy where it is, so when it was kept is still there to be read.
            let left = app.folder.as_ref().map(|root| left_by(app, root, &back.place)).unwrap_or_default();
            format!("Your decks, settings and files are as {left}.{aside}")
        }
        Began::NotPutBack(Stops::Midway(why)) => format!(
            "Not everything could be put back: {why}. What was kept is in the data folder's backups/before-\u{2026}, and what it \
             replaced in backups/replaced."
        ),
        Began::NotPutBack(why) => format!("Nothing was put back, and everything is as it was: {}", why_not(why)),
    };
    // Said this once: a note that passes, or what else the start says, does not take its place (B1525).
    app.notes.beside(Note::new(kotlin::trim_start(&format!("{said}{newer}"))).lasting(READ_IN).staying());
}

/// Said as the app opens where it ended while a backup was being put back (LATER 53): some of it is here and the rest is not. It is said
/// at every start until the person answers it. Whether it was.
fn half_restored(app: &mut App, newer: &str) -> bool {
    let read = app.folder.as_ref().and_then(|root| root.read(HALF).ok());
    let Some(name) = read.map(|bytes| kotlin::trim(&String::from_utf8_lossy(&bytes)).to_string()) else { return false };
    let words = format!(
        "Neue was closed while \u{201c}{name}\u{201d} was being restored, so some of it is back and some is not. Restore it again, or \
         the backup made before it (\u{201c}Before restoring\u{201d}) to have everything as it was.{newer}"
    );
    let ways = Note::new(words).lasting(READ_IN).with("Restore", |app| {
        whole_again(app);
        ask(app);
    });
    app.notes.say(ways.dismissed(|app| whole_again(app)));
    true
}

/// No restore is half done any more.
fn whole_again(app: &App) {
    let _ = app.folder.as_ref().map(|root| root.remove_file(HALF));
}

/// The settings, the webs and Prep where they do not read here: nothing is ever saved over them ([`prefs::does_not_read`]), so the
/// person is told as the app opens, before anything is changed. Nothing where all three read: what a newer version alone knows in them
/// stays there, beside what is changed.
fn not_kept_words(app: &App) -> String {
    let documents =
        [(documents::NEUE_UI, "settings"), (documents::WEBS, "webs"), (documents::PREP, "events and games")];
    let held = |key| {
        let text = app.library.as_ref().and_then(|library| prefs::get(library, key).ok().flatten());
        text.is_some_and(|text| prefs::does_not_read(key, &text))
    };
    let names: Vec<&str> = documents.into_iter().filter(|(key, _)| held(key)).map(|(_, name)| name).collect();
    let Some((last, before)) = names.split_last() else { return String::new() };
    let what = if before.is_empty() { (*last).to_string() } else { format!("{} and {last}", before.join(", ")) };
    format!(
        " Your {what} hold something this version cannot read, as a newer Neue writes it. They are left as they are, and what you \
         change in them is not kept once Neue closes."
    )
}

/// The files that were being saved as the Kotlin app was cut off, of which only what was to be saved is left (B1082).
fn cut_off_words(recovered: usize, unrecovered: usize) -> String {
    let at = neue_store::adopt::RECOVERED;
    let there = match recovered {
        0 => String::new(),
        1 => format!(
            " One file was cut off while it was being saved and is not in its place: what was written of it is in the {at} folder."
        ),
        many => format!(
            " {many} files were cut off while they were being saved and are not in their places: what was written of them is in the \
             {at} folder."
        ),
    };
    match unrecovered {
        0 => there,
        1 => format!(
            "{there} One file cut off while it was being saved could not be copied out, and is in the kept copy alone."
        ),
        many => format!(
            "{there} {many} files cut off while they were being saved could not be copied out, and are in the kept copy alone."
        ),
    }
}

/// Why what was kept could not be put back, as it is said.
fn why_not(why: &Stops) -> String {
    match why {
        Stops::Damaged(_) | Stops::Newer(_) => "the kept copy is damaged. A backup may hold what you need.".to_string(),
        Stops::Nothing => "the kept copy is not there.".to_string(),
        Stops::Io(why) => format!("{why}."),
        // Its own words are of the first start's copy, and this start has opened as ever.
        Stops::NoRoom(bytes) => format!(
            "it needs {} MB of free space {}. Make room, then ask for it again in {KEPT_IN}.",
            bytes.div_ceil(1_000_000),
            neue_store::ROOM_ON
        ),
        why => why.to_string(),
    }
}

/// The files that do not read, counted by the folder they lie in.
fn unread_words(unread: &[(String, usize)]) -> String {
    let files: usize = unread.iter().map(|(_, files)| files).sum();
    let folders: Vec<&str> = unread.iter().map(|(folder, _)| folder.as_str()).collect();
    let folders = folders.join(", ");
    match files {
        1 => format!("One file could not be read and was left as it is, in {folders}"),
        _ => format!("{files} files could not be read and were left as they are, in {folders}"),
    }
}

/// The Neue that left what is kept at `place`, by its number, and the moment it was kept: to the second, where another would read
/// the same.
fn kept_of(app: &App, root: &DataRoot, place: &str) -> (String, String) {
    let from = match start::version_of(place) {
        "earlier" => "an earlier Neue".to_string(),
        version => format!("Neue {version}"),
    };
    let now = app.held::<Backups>().map(|backups| (backups.clock)());
    let Some(at) = start::kept_at(root, place) else { return (from, String::new()) };
    let on = date(at, app.zone, now.unwrap_or(at));
    let same = |other: &String| {
        other != place
            && start::version_of(other) == start::version_of(place)
            && start::kept_at(root, other).is_some_and(|other| other.div_euclid(60_000) == at.div_euclid(60_000))
    };
    let alike = start::kept(root).iter().any(same);
    (from, if alike { format!("{on}:{:02}", at.rem_euclid(60_000) / 1_000) } else { on })
}

/// The same in a sentence: "Neue 1.3.7 left them, kept on 24 December, 10:15".
fn left_by(app: &App, root: &DataRoot, place: &str) -> String {
    let (from, on) = kept_of(app, root, place);
    if on.is_empty() { format!("{from} left them") } else { format!("{from} left them, kept on {on}") }
}

/// What was kept of the Kotlin app's data, for its row in Settings: its words, and whether the next start puts it back; none
/// where nothing was. Every time that app was used in between it was kept anew (B1193), and the row says which it speaks of.
pub fn before_words(app: &App) -> Option<(String, bool)> {
    let root = app.folder.as_ref()?;
    let all = start::kept(root);
    let asked = start::asked(root);
    let place = asked.clone().or_else(|| all.last().cloned())?;
    let (from, on) = kept_of(app, root, &place);
    let left = if on.is_empty() { format!("{from} left it") } else { format!("{from} left it, kept on {on},") };
    let words = if asked.is_some() {
        let first = if app.builder.form == Form::Desk { FIRST } else { "" };
        format!("Everything as {left} goes back the next time this Neue opens. Close it and open it again.{first}")
    } else {
        // Android installs an older app only once the newer is removed, and its data with it.
        let going_back = if app.builder.form == Form::Desk {
            "To go back to that Neue you need only install it: it reads the decks you have now."
        } else {
            "Do not remove this Neue to go back to that one: removing it deletes your decks."
        };
        let (kept, one) = match all.len() {
            1 => (format!("Everything as {}.", left.trim_end_matches(',')), "it"),
            many => (format!("{many} copies of everything are kept, each as an earlier Neue left it."), "one"),
        };
        format!("{kept} Put {one} back only if something is wrong with your decks. {going_back}")
    };
    Some((words, asked.is_some()))
}

/// What was kept, put back: asked of the person first, and which of them, where there are more. The menu opens at `under`.
pub fn ask_before(app: &mut App, under: (f32, f32)) {
    let Some(root) = app.folder.clone() else { return };
    let mut all = start::kept(&root);
    if all.len() < 2 {
        if let Some(place) = all.pop() {
            app.open_dialog(PuttingBack(place));
        }
        return;
    }
    // The last at the top, as the backups to restore from stand.
    let row = |place: String| {
        let (from, on) = kept_of(app, &root, &place);
        let key = place.rsplit('/').next().unwrap_or_default().to_string();
        Row::new(key, format!("{from} \u{b7} {on}"), move |app: &mut App| app.open_dialog(PuttingBack(place.clone())))
    };
    let rows = all.into_iter().rev().map(row).collect();
    app.menu = Some(Menu::new("settings-before", under, rows));
}

/// The next start leaves everything as it is after all.
pub fn not_before(app: &mut App) {
    let Some(root) = app.folder.clone() else { return };
    if let Err(why) = start::ask_no_more(&root) {
        app.note(why.to_string());
    }
}

/// `backUpNow()`.
pub fn back_up(app: &mut App) {
    begin(app, Some(BACKING_UP), |work| {
        let made = work.write("By hand");
        work.say(Told::Note(if made.is_ok() { "Backed up" } else { NOT_MADE }.to_string()));
    });
}

/// `export()`: a fresh one, handed to the person to keep elsewhere.
pub fn export(app: &mut App) {
    begin(app, Some(BACKING_UP), |work| {
        let read = |name: String| {
            let bytes = work.root.read(&format!("{DIR}/{name}")).map_err(|why| why.to_string())?;
            Ok::<_, String>((name, bytes))
        };
        work.say(match work.write("Export").and_then(read) {
            Ok((name, bytes)) => Told::Exported(name, bytes, Recorded::of(&work.root)),
            Err(_) => Told::Note(NOT_MADE.to_string()),
        });
    });
}

/// The backups to restore from, asked for.
pub fn ask(app: &mut App) {
    reread(app);
    app.open_dialog(Restoring);
}

/// Whether a duel is open to another device, which a backup would take off the table while the other plays on (B318). The
/// person is told to leave it first.
fn at_a_table(app: &mut App) -> bool {
    let open = app.held::<Duels>().is_some_and(|duels| duels.net.role.is_some());
    if open {
        app.note(LEAVE_FIRST);
    }
    open
}

/// Edits of the open deck not saved yet, saved before a restore: they would go over the restored one at the next save, and are in no
/// backup but the one made first. Whether they are; where not, that is said, and nothing is restored.
fn edits_kept(app: &mut App) -> bool {
    if app.folder.is_none() {
        return true;
    }
    if !library::keep_standing(app) {
        return false;
    }
    let open = app.builder.deck_id.clone();
    let stood = app.library.as_deref().zip(open).and_then(|(library, id)| decks::by_id(library, &id).ok().flatten());
    app.with(|backups: &mut Backups, _| (backups.restoring, backups.stood) = (true, stood));
    present::holder::holds(app, true);
    true
}

/// `stored` is opened while a backup is put back: from now on it is the one an edit is measured by, or the edit would go over the
/// restored deck at the next save (B1370).
pub(crate) fn opened_meanwhile(app: &mut App, stored: &StoredDeck) {
    if restoring(app) {
        app.with(|backups: &mut Backups, _| backups.stood = Some(stored.clone()));
    }
}

/// Whether a backup is being put back: Auto save waits, or what it saves would go over a deck just restored.
#[must_use]
pub fn restoring(app: &App) -> bool {
    app.held::<Backups>().is_some_and(|backups| backups.restoring)
}

/// The open deck shown as it was restored, where it was; what was changed here meanwhile (`saysOther`) is a step of Undo,
/// which is said.
fn over_edits(app: &mut App) -> String {
    let stood = app.with(|backups: &mut Backups, _| {
        backups.restoring = false;
        backups.stood.take()
    });
    present::holder::holds(app, false);
    let now = stood.and_then(|was| {
        let now = decks::by_id(app.library.as_deref()?, &was.entry.id).ok()??;
        let other =
            (&now.entry.name, &now.entry.deck, &now.extended) != (&was.entry.name, &was.entry.deck, &was.extended);
        other.then_some(now)
    });
    let Some(now) = now else { return String::new() };
    let name = now.entry.name.clone();
    if !app.builder.restored_over(now) {
        return String::new();
    }
    format!(". \u{201c}{name}\u{201d} was changed here meanwhile: Undo brings that back")
}

/// The backup in `bytes`, a file called `name` the person chose, put back.
pub fn restore(app: &mut App, name: String, bytes: Vec<u8>) {
    if at_a_table(app) || !edits_kept(app) {
        return;
    }
    begin(app, Some(RESTORING), move |work| work.restore(&name, &bytes));
}

/// The one in the folder called `file` put back.
fn restore_kept(app: &mut App, file: String) {
    if at_a_table(app) || !edits_kept(app) {
        return;
    }
    begin(app, Some(RESTORING), move |work| match work.root.read(&format!("{DIR}/{file}")) {
        Ok(bytes) => work.restore(&file, &bytes),
        Err(why) => {
            work.say(Told::Note(failed(why)));
            work.say(Told::NotRestored);
            work.say(Told::Working(None));
        }
    });
}

/// What the threads did since this was last asked, done to the app and said. Whether there was anything.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Backups>().is_none() {
        return false;
    }
    let mut any = false;
    while let Some(one) = app.with(|backups: &mut Backups, _| backups.told.1.try_recv().ok()) {
        any = true;
        match one {
            Told::Working(doing) => app.with(|backups: &mut Backups, _| backups.working = doing),
            Told::NotRestored => {
                whole_again(app);
                app.with(|backups: &mut Backups, _| backups.restoring = false);
                present::holder::holds(app, false);
            }
            Told::Changed => reread(app),
            Told::Note(words) => app.note(words),
            Told::Lasting(words) => app.notes.beside(Note::new(words).lasting(READ_IN)),
            Told::Unread(words, kept) => {
                let stands = app.notes.said().is_some_and(|note| note.words().contains(&kept));
                let words = if stands { words } else { format!("{words} {kept}") };
                app.notes.beside(Note::new(words).lasting(READ_IN).staying());
            }
            Told::Exported(name, bytes, recorded) => handed_out(app, name, bytes, &recorded),
            // Not before: of a file that turns out damaged nothing is put back, and what was refused is owed still.
            Told::PutsBack => world::lets_go_of_refused(app),
            Told::Hurt(name, rest) => {
                let words = hurt_words(&rest, &library::names(app));
                app.open_dialog(Hurt { name, rest: Some(rest), words });
            }
            // The settings are left: they are written after, and would not fit.
            Told::Full(backup, decks) => {
                let kept = present::holder::restored(app, &backup);
                settle(app);
                read_back(app, kept_pages::From::Backup);
                let undo = over_edits(app);
                app.note(full(decks) + &kept + &undo);
            }
            // By the library's own thread: the window waits for no slow disk here either.
            Told::Restored(backup, said) => {
                // First: what was refused as the restore began is not written over what came back.
                let said = said + &present::holder::restored(app, &backup);
                settle(app);
                let stood = Box::new(stood(app));
                let tell = app.with(|backups: &mut Backups, _| {
                    backups.settling = true;
                    backups.told.0.clone()
                });
                let folder = app.folder.clone();
                if let Some(library) = &mut app.library {
                    let _ = library.ask_each(move |library| {
                        let put = settings(library, &backup);
                        // They are in, also where the window closes before it hears.
                        if put.is_ok() {
                            let _ = folder.map(|root| root.remove_file(HALF));
                        }
                        // The window may have closed.
                        let _ = tell.send(Told::Settled(backup, said, put, stood, library.total_changes()));
                    });
                } else {
                    let _ = tell.send(Told::Settled(backup, said, Ok(Vec::new()), stood, 0));
                }
                // A test's is done before it returns.
                if app.with(|backups: &mut Backups, _| backups.at_once)
                    && let Some(library) = &app.library
                {
                    library.settle();
                }
            }
            Told::Settled(backup, said, settings, before, written) => {
                // What was changed here since is written, or would be, over them.
                prep::keep(app);
                webs::keep_typed(app);
                let stands = app.library.as_ref().is_some_and(|library| library.total_changes() == written);
                let settings = if stands && stood(app) == *before { settings } else { put_settings(app, &backup) };
                app.with(|backups: &mut Backups, _| (backups.working, backups.settling) = (None, false));
                whole_again(app);
                reread(app);
                read_back(app, kept_pages::From::Backup);
                let said = said + &over_edits(app);
                opens_a_deck(app);
                crate::start::brought(app);
                let connect = store::to_connect(&backup, app.settings());
                app.note(match settings {
                    Ok(left) => {
                        let mut said = said;
                        if !left.is_empty() {
                            let left = left.join(" and ");
                            said = format!("{said}. Its {left} could not be read, so yours stay as they were");
                        }
                        if connect { format!("{said}. {CONNECT}") } else { said }
                    }
                    Err(why) if why.is_full() => {
                        format!("{said}. The disk is full, so its settings did not all come back")
                    }
                    Err(_) => format!("{said}. Its settings could not all be put in place"),
                });
            }
        }
    }
    any
}

/// The deck the app would open with is opened now where the builder is empty: it is what one looks for first after a restore (B1893).
fn opens_a_deck(app: &mut App) {
    let builder = &app.builder;
    let deck = &builder.deck;
    let empty = deck.main.is_empty() && deck.extra.is_empty() && deck.side.is_empty();
    // A new deck begun and left empty is nothing of anybody's, unless it was given a name.
    if builder.deck_id.is_some() || builder.name != library::UNTITLED || !empty {
        return;
    }
    let all = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    let all: Vec<_> = all.into_iter().map(|deck| deck.entry).collect();
    if let Some(first) = starting_deck(&all, app.settings().default_deck_id.as_deref()) {
        library::load(app, first);
    }
}

/// Whether the file called `name` is a backup, which is asked about wherever a file is opened, dropped or handed over and nothing else would read it
/// (B1893): it is put back by the person's press alone. True where it was one, and nobody else has to look at it.
pub fn offered(app: &mut App, name: &str, bytes: &[u8]) -> bool {
    let ending = kotlin::lowercase(name).ends_with(&format!(".{}", rules::EXTENSION));
    let says = store::manifest_in(std::io::Cursor::new(bytes));
    // A phone may give a file without its name, and another zip has a list of its own by that name, which says neither.
    let says = says.filter(|says| ending || (!says.reason.is_empty() && !says.version.is_empty() && says.at > 0));
    if !ending && says.is_none() {
        return false;
    }
    let now = app.with(|backups: &mut Backups, _| (backups.clock)());
    let of = says.map_or_else(
        || "It does not say what is in it. Restore it?".to_string(),
        |says| {
            let day = date(says.at, app.zone, now);
            let day = day.split(',').next().unwrap_or_default().to_string();
            format!("It holds {}, of {day}. Restore it?", of_decks(said_of(&says)))
        },
    );
    app.open_dialog(Offered { name: name.to_string(), bytes: bytes.to_vec(), of });
    true
}

/// A backup that came where a deck was looked for.
struct Offered {
    name: String,
    bytes: Vec<u8>,
    of: String,
}

const OFFERED_CANCEL: &str = "offered:cancel";
const OFFERED_YES: &str = "offered:yes";

impl Dialog for Offered {
    fn title(&self, _app: &App) -> String {
        "That is a backup of Neue's".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!("{} {}", self.of, restores(app)))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, _kit: &Kit, _app: &App, _room: i32) -> Option<Node> {
        None
    }

    fn footer(&self, kit: &Kit, _app: &App) -> Vec<Node> {
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(OFFERED_CANCEL)),
            kit.action("Restore", ActionStyle::default()).pressing(Press::new(OFFERED_YES)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == OFFERED_YES {
            restore(app, std::mem::take(&mut self.name), std::mem::take(&mut self.bytes));
        }
        After::Closes
    }
}

/// What a restore does, for whoever is about to press it.
fn restores(app: &App) -> String {
    let does = "Your decks, settings, webs, Prep, notes and pictures as they were. Nothing made since is deleted, \
                and how things are now is backed up first.";
    // What is put back counts as changed now, so it goes to the other devices over what they have.
    let too = " Sync is on: your other devices get what is put back too, as your newest changes.";
    does.to_string() + if app.settings().sync.service == "off" { "" } else { too }
}

/// Said after a restore where Ai was connected and here it is not.
const CONNECT: &str =
    "Connect Ai again in Settings \u{203a} Assistant \u{203a} Connections: a backup does not bring that";

/// Whether the settings of a restore are on their way into the library, or there and not yet heard of: what the window holds of them is
/// the older, and an app that closes now does not write it over them.
pub fn settling(app: &App) -> bool {
    app.held::<Backups>().is_some_and(|backups| backups.settling)
}

fn stood(app: &App) -> Stood {
    Stood(app.settings().clone(), app.builder.format, app.builder.prefs.search_effects)
}

/// The settings documents of `backup` put in place through the window's own library: over what the window holds now, written
/// first, so this device's own parts are the ones in force and nothing changed meanwhile is written over them later. What of
/// them did not read, in words.
fn put_settings(app: &mut App, backup: &Backup) -> Put {
    settle(app);
    app.library.as_ref().map_or_else(|| Ok(Vec::new()), |library| settings(library, backup))
}

/// The settings documents of `backup` put in `library`: which of them did not read, in words.
fn settings(library: &neue_store::Database, backup: &Backup) -> Put {
    let mut done = Restored::default();
    store::restore_settings(library, backup, &mut done)?;
    let mut left: Vec<&str> = done.left.iter().filter_map(|(entry, _)| in_words(entry)).collect();
    left.dedup();
    Ok(left)
}

/// A settings document of a backup, as a person knows it.
fn in_words(entry: &str) -> Option<&'static str> {
    match entry {
        rules::NEUE_UI | rules::CLASSIC_UI => Some("settings"),
        rules::WEBS => Some("webs"),
        rules::PREP => Some("events and games"),
        _ => None,
    }
}

/// Everything a restore may have changed read from where it is kept. What was still owed of the settings is let go: they
/// are the ones that were kept.
fn read_back(app: &mut App, from: kept_pages::From) {
    let Some(library) = &app.library else { return };
    let (stored, classic) = (prefs::neue_ui(library), prefs::classic_ui(library));
    if let Ok(stored) = stored {
        app.adopt_settings(stored.value);
        app.take_unsaved();
    }
    if let Ok(classic) = classic {
        app.builder.prefs.search_effects = classic.value.search_effects;
        app.builder.format = classic.value.format;
    }
    let selected = app.held::<Webs>().and_then(|webs| webs.selected()).map(|web| web.id.clone());
    app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    if let Some(id) = selected {
        app.with(|webs: &mut Webs, _| webs.select(&id));
    }
    app.with(|prep: &mut prep::Prep, app| *prep = prep::Prep::make(app));
    webs::reread(app);
    own_art::reread(app);
    if app.held::<Worlds>().is_some() {
        app.with(|worlds: &mut Worlds, _| worlds.owes_nothing());
    }
    kept_pages::read_again(app, |_| true, from);
    if let Some(id) = app.builder.deck_id.clone().filter(|_| !app.builder.dirty) {
        library::load(app, &id);
    }
    // One that Undo would bring back comes as it is kept now, or the next save would put what it was over what was restored.
    for id in app.builder.decks_behind() {
        let stored = app.library.as_deref().and_then(|library| neue_store::decks::by_id(library, &id).ok().flatten());
        if let Some(stored) = stored {
            app.builder.came_elsewhere(&stored);
        }
    }
    app.follow_rules();
}

/// The library that is open now is another than the window has shown: everything read from it, and what was owed let go of. A
/// duel in play stays on its table; without one, the duel left in play there is on it.
pub fn another_library(app: &mut App) {
    let plays = app.held::<Duels>().is_some() && app.with(|duels: &mut Duels, _| duels.beside_anothers());
    read_back(app, if plays { kept_pages::From::Sync } else { kept_pages::From::Backup });
}

/// For a test: what is asked for from now on is done before it returns, by `clock`.
pub fn at_once(app: &mut App, clock: fn() -> i64) {
    app.with(|backups: &mut Backups, _| (backups.at_once, backups.clock) = (true, clock));
}

/// For a test: `clock` is the time to them, and a thread that asks for it waits for as long as `clock` does.
pub fn timed(app: &mut App, clock: fn() -> i64) {
    app.with(|backups: &mut Backups, _| backups.clock = clock);
}

/// For a test: what is held while one is made or put back, so that whoever holds it keeps it waiting.
pub fn turn(app: &mut App) -> Arc<Mutex<()>> {
    app.with(|backups: &mut Backups, _| Arc::clone(&backups.turn))
}

/// An older Neue opened first keeps the decks as they are now, and what was asked for is let go ([`start`]).
const FIRST: &str = " If you mean to install the Neue before it, open this one once more first.";

/// Whether everything is to be put back as the Kotlin app left it, from the copy at a place.
struct PuttingBack(String);

const BEFORE_CANCEL: &str = "before:cancel";
const BEFORE_YES: &str = "before:yes";

impl Dialog for PuttingBack {
    fn title(&self, _app: &App) -> String {
        "Put everything back as it was?".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let first = if app.builder.form == Form::Desk { FIRST } else { "" };
        Some(format!(
            "Your decks, settings and files go back to how {}. Decks made or changed since are set aside in the data \
                 folder. Files made since stay. It happens the next time this Neue opens.{first}",
            app.folder.as_ref().map(|root| left_by(app, root, &self.0)).unwrap_or_default()
        ))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, _kit: &Kit, _app: &App, _room: i32) -> Option<Node> {
        None
    }

    fn footer(&self, kit: &Kit, _app: &App) -> Vec<Node> {
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(BEFORE_CANCEL)),
            kit.action("Put back", ActionStyle::default()).pressing(Press::new(BEFORE_YES)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == BEFORE_YES
            && let Some(root) = app.folder.clone()
        {
            let asked = start::ask_back(&root, &self.0);
            app.note(match asked {
                Ok(()) => "Close Neue and open it again to put everything back".to_string(),
                Err(why) => format!("Nothing will be put back: {}", why_not(&why)),
            });
        }
        After::Closes
    }
}

/// A damaged backup, and whether what still reads of it is put back. The Kotlin app refuses such a one whole.
struct Hurt {
    name: String,
    rest: Option<Box<Rest>>,
    words: String,
}

const HURT_CANCEL: &str = "hurt:cancel";
const HURT_YES: &str = "hurt:yes";

impl Dialog for Hurt {
    fn title(&self, _app: &App) -> String {
        "This backup is damaged".into()
    }

    fn describes(&self, _app: &App) -> Option<String> {
        Some(self.words.clone())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, _kit: &Kit, _app: &App, _room: i32) -> Option<Node> {
        None
    }

    fn footer(&self, kit: &Kit, _app: &App) -> Vec<Node> {
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(HURT_CANCEL)),
            kit.action("Put back the rest", ActionStyle::default()).pressing(Press::new(HURT_YES)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == HURT_YES
            && !at_a_table(app)
            && edits_kept(app)
            && let Some(rest) = self.rest.take()
        {
            let name = std::mem::take(&mut self.name);
            begin(app, Some(RESTORING), move |work| work.restored(&name, rest.backup, Some(LOST)));
        }
        After::Closes
    }
}

/// The backups to restore from (`BackupsSection`'s dialog).
struct Restoring;

impl Dialog for Restoring {
    fn title(&self, _app: &App) -> String {
        "Restore a backup".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(restores(app))
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let unit = tokens().grid.unit as f32;
        let backups = app.held::<Backups>()?;
        if backups.kept.is_empty() {
            return Some(kit.words("No backups on this device yet.", false, true));
        }
        let now = (backups.clock)();
        let rows = backups.kept.iter().enumerate().map(|(at, entry)| {
            let made = &entry.manifest;
            let of = format!("{} \u{b7} {} \u{b7} v{}", made.reason, of_decks(said_of(made)), made.version);
            let said = Node::column(
                0,
                Bias::START,
                vec![kit.words(&date(made.at, app.zone, now), true, false), kit.words(kotlin::trim(&of), false, true)],
            );
            let style = ActionStyle { opens: true, ..ActionStyle::default() };
            let restore = kit.action("Restore", style).pressing(Press::new(format!("{ONE}{at}")));
            Node::row(kit.px(unit * 3.0), Bias::CENTER, vec![said.weighted(1.0, true), restore])
                .with(Modifier::Padding(0, kit.px(unit), 0, kit.px(unit)))
                .with(Modifier::FillMaxWidth)
        });
        Some(Node::column(0, Bias::START, rows.collect()).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _app: &App) -> Vec<Node> {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("From a file", opens).pressing(Press::new(FROM_FILE)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => {}
            FROM_FILE => app.asked.push(Ask::ChooseBackup),
            name => {
                let at = name.strip_prefix(ONE).and_then(|at| at.parse::<usize>().ok());
                let file = at.and_then(|at| Some(app.held::<Backups>()?.kept.get(at)?.file.clone()));
                let Some(file) = file else { return After::Stays };
                restore_kept(app, file);
            }
        }
        After::Closes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::deck::Deck;

    /// How many files were cut off in their saving, and where they are, are in the note of the first start.
    #[test]
    fn what_was_cut_off_is_said_with_its_place() {
        assert_eq!(cut_off_words(0, 0), "");
        assert_eq!(
            cut_off_words(1, 0),
            " One file was cut off while it was being saved and is not in its place: what was written of it is in the \
             recovered/cut-off folder."
        );
        let three = cut_off_words(3, 0);
        assert!(three.starts_with(" 3 files were cut off") && !three.contains("kept copy"));
        assert_eq!(
            cut_off_words(0, 1),
            " One file cut off while it was being saved could not be copied out, and is in the kept copy alone."
        );
        assert!(cut_off_words(2, 2).ends_with(" could not be copied out, and are in the kept copy alone."));
    }

    /// It said that room was needed to keep a copy before an update, which was not what was being done.
    #[test]
    fn a_way_back_with_no_room_says_what_it_needs_the_room_for() {
        let said = why_not(&Stops::NoRoom(2_000_001));
        assert!(said.starts_with("it needs 3 MB of free space") && !said.contains("update"), "{said}");
    }

    /// The settings go in away from the window. What the window writes of its own as they do is written over all the same.
    #[test]
    fn what_the_window_writes_as_the_settings_go_in_does_not_stay() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut app = crate::sync::app_in(&root);
        at_once(&mut app, || 1_000);
        let scale = |app: &App| {
            let kept = prefs::neue_ui(app.library.as_ref().expect("a library")).expect("read").value.scale;
            assert!((kept - app.settings().scale).abs() < f32::EPSILON, "shown as it is kept");
            app.settings().scale
        };
        app.update_settings(|settings| settings.scale = 1.5);
        let web = app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
        back_up(&mut app);
        let file = app.with(|backups: &mut Backups, _| backups.kept()[0].file.clone());
        let backup = store::read(&root.read(&format!("{DIR}/{file}")).expect("there")).expect("one");
        for meanwhile in ["nothing", "changed", "changed and written", "a web renamed"] {
            app.update_settings(|settings| settings.scale = 1.25);
            settle(&mut app);
            let before = Box::new(stood(&app));
            let library = app.library.as_ref().expect("a library");
            let (put, written) = (settings(library, &backup), library.total_changes());
            if meanwhile == "a web renamed" {
                app.with(|webs: &mut Webs, app| webs.rename(app, &web, "Dune"));
            } else if meanwhile != "nothing" {
                app.update_settings(|settings| settings.scale = 2.0);
            }
            if meanwhile == "changed and written" {
                settle(&mut app);
            }
            let told = Told::Settled(Box::new(backup.clone()), "Restored".into(), put, before, written);
            app.with(|backups: &mut Backups, _| backups.told.0.send(told)).expect("told");
            follow(&mut app);
            assert!((scale(&app) - 1.5).abs() < f32::EPSILON, "{meanwhile}: {}", scale(&app));
            let webs = prefs::webs(app.library.as_ref().expect("a library")).expect("read").value.webs;
            assert_eq!(webs.iter().map(|web| web.name.as_str()).collect::<Vec<_>>(), ["Lake"], "{meanwhile}");
            assert_eq!(app.notes.said().map(|note| note.words().to_string()).as_deref(), Some("Restored"));
        }
    }

    /// The disk filled as a backup was put back: what came back is shown, the settings stay, and Auto save goes on.
    #[test]
    fn a_restore_the_disk_ran_out_under_is_over() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut app = crate::sync::app_in(&root);
        at_once(&mut app, || 1_000);
        let save = |app: &App, name: &str| {
            let library = app.library.as_deref().expect("a library");
            decks::save(library, "d1", name, &Deck::default(), None, "", 5).expect("a deck");
        };
        save(&app, "Lantern Parade");
        app.update_settings(|settings| settings.scale = 1.5);
        back_up(&mut app);
        let file = app.with(|backups: &mut Backups, _| backups.kept()[0].file.clone());
        let backup = store::read(&root.read(&format!("{DIR}/{file}")).expect("there")).expect("one");
        app.update_settings(|settings| settings.scale = 1.25);
        save(&app, "Marsh Choir");
        assert!(library::load(&mut app, "d1") && edits_kept(&mut app) && restoring(&app));
        // As the thread does.
        save(&app, "Lantern Parade");
        app.with(|backups: &mut Backups, _| {
            backups.told.0.send(Told::Full(Box::new(backup), 1)).expect("told");
        });
        assert!(follow(&mut app));
        assert!(!restoring(&app));
        assert_eq!(app.builder.name, "Lantern Parade");
        assert!((app.settings().scale - 1.25).abs() < f32::EPSILON);
        let said = app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
        assert!(said.starts_with(&full(1)), "{said}");
    }

    /// The app ended while a backup was put back: the next start says so, and each after it until it is answered; one that was put back
    /// whole, or not at all, leaves nothing to say (LATER 53).
    #[test]
    fn a_restore_the_app_ended_in_is_said_at_the_next_start() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let opens = |thread: bool| {
            let mut app = crate::sync::app_in(&root);
            if !thread {
                at_once(&mut app, || 1_000);
            }
            began(&mut app, &Began::AsEver);
            app
        };
        let said = |app: &App| app.notes.said().is_some_and(|n| n.words().contains("being restored") && n.acts());
        let mut app = opens(false);
        assert!(!said(&app));
        app.update_settings(|settings| settings.scale = 1.5);
        back_up(&mut app);
        let file = app.with(|backups: &mut Backups, _| backups.kept()[0].file.clone());
        let bytes = root.read(&format!("{DIR}/{file}")).expect("there");
        restore(&mut app, file.clone(), bytes.clone());
        assert!(!said(&opens(false)), "it was put back whole");
        restore(&mut app, "torn".into(), b"no backup".to_vec());
        assert!(!said(&opens(false)), "nothing of it was");
        drop(app);
        // Its thread does its work, and the window never comes to the settings.
        let mut app = opens(true);
        assert!(edits_kept(&mut app));
        restore(&mut app, file.clone(), bytes);
        let begun = std::time::Instant::now();
        while root.read(HALF).is_err() {
            assert!(begun.elapsed() < std::time::Duration::from_mins(1), "it begins");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let turn = turn(&mut app);
        drop(turn.lock());
        drop(app);
        assert!(said(&opens(false)));
        let mut app = opens(false);
        assert!(said(&app) && app.notes.said().is_some_and(|n| n.words().contains(&file)), "until it is answered");
        let does = app.notes.answer().expect("Restore");
        does(&mut app);
        assert!(app.dialog_open() && !said(&opens(false)));
    }

    /// While a backup is put back, a refused edit waits: closing the presentation, or changing another, tried it again and it landed on
    /// the one just put in its place (B1386).
    #[test]
    fn a_refused_edit_waits_until_a_restore_is_over() {
        use neue_core::present::present_model::{Presentation, Slide};
        use present::holder::Presentations;
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut app = crate::sync::app_in(&root);
        at_once(&mut app, || 1_000);
        let talk = |id: &str| Presentation { slides: vec![Slide::new("s")], ..Presentation::new(id, "As it was") };
        let on_disk = |id: &str| {
            let read = present::files::Files::new(Some(root.clone())).read_all().library;
            read.iter().find(|p| p.id == id).map(|p| p.name.clone())
        };
        app.with(|present: &mut Presentations, _| {
            present.create(talk("p"));
            present.flush_now();
        });
        let as_it_was = root.read("present/p.json").expect("there");
        app.with(|present: &mut Presentations, _| present.rename("Changed since"));
        root.remove_file("present/p.json").expect("taken away");
        root.create_dir("present/p.json/in the way").expect("made");
        assert!(edits_kept(&mut app));
        settle(&mut app);
        std::fs::remove_dir_all(root.file_path("present/p.json").expect("inside")).expect("out of the way");
        root.write("present/p.json", &as_it_was).expect("put back");
        app.with(|present: &mut Presentations, _| {
            present.close();
            present.create(talk("q"));
            present.flush();
            present.tick(0);
            present.tick(60_000);
            assert_eq!(present.wakes(), None, "it asks for no look meanwhile");
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!((on_disk("p").as_deref(), on_disk("q")), (Some("As it was"), None));
        // Over, whatever came of it, both are written.
        root.create_dir(DIR).expect("made");
        root.write(HALF, b"one.nmtbackup").expect("written");
        app.with(|backups: &mut Backups, _| backups.told.0.send(Told::NotRestored)).expect("told");
        follow(&mut app);
        assert!(
            root.read(HALF).is_err(),
            "it did not end with the app, and the next start says nothing of it (LATER 53)"
        );
        app.with(|present: &mut Presentations, _| present.flush_now());
        assert_eq!((on_disk("p").as_deref(), on_disk("q").as_deref()), (Some("Changed since"), Some("As it was")));
    }

    /// An edit the disk refused as a restore began was written over the presentation it put back, at the next write of any (B1337). It is
    /// the step Undo goes back to where it is open, and a copy where it is not.
    #[test]
    fn an_edit_that_was_refused_is_not_written_over_what_a_restore_put_back() {
        use neue_core::present::present_model::{Presentation, Slide};
        use present::holder::Presentations;
        for open in [true, false] {
            let dir = tempfile::tempdir().expect("a scratch folder");
            let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
            let mut app = crate::sync::app_in(&root);
            at_once(&mut app, || 1_000);
            let on_disk = |id: &str| {
                let read = present::files::Files::new(Some(root.clone())).read_all().library;
                read.iter().find(|p| p.id == id).map(|p| p.name.clone())
            };
            app.with(|present: &mut Presentations, _| {
                present.create(Presentation { slides: vec![Slide::new("s")], ..Presentation::new("p", "As it was") });
                present.flush_now();
            });
            back_up(&mut app);
            let file = app.with(|backups: &mut Backups, _| backups.kept()[0].file.clone());
            let backup = store::read(&root.read(&format!("{DIR}/{file}")).expect("there")).expect("one");
            app.with(|present: &mut Presentations, _| present.rename("Changed since"));
            root.remove_file("present/p.json").expect("taken away");
            root.create_dir("present/p.json/in the way").expect("made");
            settle(&mut app);
            app.with(|present: &mut Presentations, _| {
                assert!(present.saving(), "refused");
                if !open {
                    present.close();
                    // It is tried once more as it closes, away from the window, which a restore waits for before it begins.
                    present.flush_now();
                    assert!(present.saving(), "refused again");
                }
            });
            std::fs::remove_dir_all(root.file_path("present/p.json").expect("inside")).expect("out of the way");
            let library = neue_store::open(&root).expect("a library");
            assert!(!store::restore_work(&library, &root, &backup, 2_000).full);
            assert_eq!(on_disk("p").as_deref(), Some("As it was"));
            let told = Told::Restored(Box::new(backup), "Restored".into());
            app.with(|backups: &mut Backups, _| backups.told.0.send(told)).expect("told");
            follow(&mut app);
            follow(&mut app);
            present::holder::closing(&mut app);
            assert_eq!(on_disk("p").as_deref(), Some("As it was"), "open: {open}");
            let said = app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
            app.with(|present: &mut Presentations, _| {
                assert!(!present.saving());
                if open {
                    assert!(
                        said.ends_with(
                            "\u{201c}Changed since\u{201d} had not been saved: Undo in Present brings it back"
                        ),
                        "{said}"
                    );
                    assert_eq!(present.open().map(|p| p.name.as_str()), Some("As it was"));
                    assert!(present.undo());
                    present.flush_now();
                } else {
                    assert!(said.ends_with("is kept as \u{201c}Changed since (copy)\u{201d}"), "{said}");
                    let names = present::files::Files::new(Some(root.clone())).read_all().library;
                    assert!(names.iter().any(|p| p.name == "Changed since (copy)"));
                }
            });
            assert_eq!(on_disk("p").as_deref(), Some(if open { "Changed since" } else { "As it was" }));
        }
    }

    /// As `RestoresTest.whatWasLeftOutIsSaidByName`.
    #[test]
    fn what_was_left_out_is_said_by_name() {
        assert_eq!(left_out(&[], &[]), "");
        let one = left_out(&["world/w/files/con.js"], &[]);
        assert_eq!(one, ". One file was left out: Windows has no files of its name (con.js)");
        assert_eq!(left_out(&[], &["ai/MEMORY.md"]), ". One file could not be written, and was left out (MEMORY.md)");
        assert_eq!(
            left_out(&["ai/con", "ai/nul"], &["ai/1", "ai/2", "ai/3", "ai/4", "ai/5"]),
            ". 2 files were left out: Windows has no files of their names (con, nul). 5 files could not be written, and were left \
             out (1, 2, 3 and 2 more)"
        );
        for (long, kept) in [("a".repeat(41), 39), ("a".repeat(38) + "\u{1F600}aa", 38)] {
            let said = left_out(&[], &[&format!("ai/{long}")]);
            let clipped = "a".repeat(kept);
            assert_eq!(said, format!(". One file could not be written, and was left out ({clipped}\u{2026})"));
        }
    }

    #[test]
    fn a_name_that_is_anothers_but_for_its_capitals_is_said() {
        assert_eq!(same(&[]), "");
        let one = ". \u{201c}ai/a.md\u{201d} was left out: a file here differs from it only in capitals";
        assert_eq!(same(&["ai/a.md"]), one);
        let four = ". 4 files were left out, each differing from one here only in capitals: ai/a.md, ai/b.md, ai/c.md and 1 more";
        assert_eq!(same(&["ai/a.md", "ai/b.md", "ai/c.md", "ai/d.md"]), four);
    }

    #[test]
    fn a_full_disk_is_said_with_what_came_back() {
        assert!(
            full(1).contains(": 1 deck is back, and your settings stay as they were. Make room and restore it again")
        );
        assert!(full(0).contains(": 0 decks are back, "));
    }
}
