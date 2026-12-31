//! `core/sync/Sync.kt`: the files two devices meet through and what is in them. `blobs/<sha-256>` is one item's content at
//! one moment, named by its hash and never rewritten; `devices/<device>.json` is one device's [`Manifest`], written by it
//! alone. The newest version of an item is the newest over every manifest.
//!
//! A store and a device's own side are interfaces the app fills ([`SyncStore`], [`SyncLocal`]). Kotlin suspends in them;
//! here a sync holds the thread it is run on, which is never the window's.
//!
//! Parity lanes: `sync-plan`, `sync-merges`, `sync-engine`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

use super::guide_history::GuideHistory;
use super::hash_order::HashOrdered;
use super::sha256;
use super::taken::Was;
use crate::ai::crew::schedules;
use crate::ai::feedback;
use crate::ai::predict::predictions;
use crate::backup::paths::guide_deck;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::shootout::store::shootout_paths;

/// `Sync.json`.
pub(crate) const JSON: Config =
    Config { ignore_unknown_keys: true, encode_defaults: true, explicit_nulls: false, ..Config::DEFAULT };

/// `Sync.DEVICES`: the folder of the devices' manifests.
pub const DEVICES: &str = "devices";
/// `Sync.BLOBS`: the folder of the items' contents.
pub const BLOBS: &str = "blobs";
/// `Sync.GUIDE_RECOVERY`: where the originals of a guide two edits met in are kept.
pub const GUIDE_RECOVERY: &str = "ai/guide-recovery";
/// `Manifest.FORMAT`.
pub const FORMAT: i32 = 1;

kotlinx_class! {
    /// `Version`: one item as one device published it.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Version {
        /// The content's SHA-256; empty for a deletion.
        "hash" => pub hash: String = String::new(),
        /// When it was made, by its device's clock.
        "at" => pub at: i64 = 0,
        /// Who made it.
        "device" => pub device: String = String::new(),
        /// Taken out.
        "deleted" => pub deleted: bool = false,
        /// On a guide's edit only: what it already holds of the others'.
        "guide" => pub guide: Option<GuideHistory> = None,
    }
}

impl Version {
    /// `newerThan(o)`: later by time, then by device, so every device picks the same newest.
    #[must_use]
    pub fn newer_than(&self, o: &Self) -> bool {
        self.at > o.at || (self.at == o.at && kotlin::compare(&self.device, &o.device).is_gt())
    }

    /// `content`: its hash, or none when the item is gone.
    #[must_use]
    pub fn content(&self) -> Option<&str> {
        (!self.deleted && !self.hash.is_empty()).then_some(self.hash.as_str())
    }
}

kotlinx_class! {
    /// `Manifest`: which version of every item a device holds.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Manifest {
        /// The device.
        "device" => pub device: String,
        /// What the person calls it.
        "name" => pub name: String = String::new(),
        /// When it was written.
        "at" => pub at: i64 = 0,
        /// Its items, by path.
        "items" => pub items: Map<String, Version> = Map::default(),
        /// The shape's version.
        "format" => pub format: i32 = FORMAT,
        /// Which version of the app wrote it. Rust's own: the Kotlin app passes over it and writes none, so a list without one is
        /// that app's.
        "app" => pub app: Option<String> = None,
        /// Whether that app reads the lines of versions and writes them ([`super::lineage`]). They are made use of only once every
        /// device's list says so: beside one of before, everything is done as that one does it.
        "lines" => pub lines: Option<bool> = None,
    }
}

impl Manifest {
    /// Its name, or what stands for one that has none.
    #[must_use]
    pub fn called(&self) -> &str {
        if kotlin::is_blank(&self.name) { "another device" } else { &self.name }
    }
}

kotlinx_class! {
    /// `SyncState`: what this device last agreed with the store, kept here and never synced.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SyncState {
        /// This device.
        "device" => pub device: String,
        /// Its items as last agreed.
        "items" => pub items: Map<String, Version> = Map::default(),
        /// When.
        "lastSync" => pub last_sync: i64 = 0,
    }
}

impl SyncState {
    /// `SyncState(device)`: nothing agreed yet.
    #[must_use]
    pub fn new(device: &str) -> Self {
        Self { device: device.to_string(), items: Map::default(), last_sync: 0 }
    }
}

/// A manifest or a state as `Sync.json` reads it.
///
/// # Errors
///
/// It is not one.
pub fn decode<T: kotlinx::Typed>(text: &str) -> Result<T, Failure> {
    kotlinx::decode(text, &JSON)
}

/// A manifest or a state as `Sync.json` writes it.
///
/// # Errors
///
/// Never for these: neither holds a decimal.
pub fn encode<T: kotlinx::Typed>(of: &T) -> Result<String, Failure> {
    kotlinx::encode(of, &JSON)
}

/// Why a sync ended early. Nothing it had done is remembered as agreed, and the next one does it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    /// `SyncException`: worded for the person.
    Said(String),
    /// `SyncException(message, waitMs = …)`: the same, of a server that is busy, and how long it asked to be left alone.
    Busy(String, Option<i64>),
    /// What was to be put here, or read, is another by now: the person, or Ai, wrote it meanwhile. Nothing is written over it, it is offered again
    /// at the next sync, and the rest goes on.
    Moved(String),
    /// Anything else Kotlin would have thrown there.
    Fault(String),
}

impl SyncError {
    /// `SyncException(message)`.
    pub fn said(message: impl Into<String>) -> Self {
        Self::Said(message.into())
    }
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Said(what) | Self::Busy(what, _) | Self::Moved(what) | Self::Fault(what)) = self;
        f.write_str(what)
    }
}

impl std::error::Error for SyncError {}

impl From<Failure> for SyncError {
    fn from(failure: Failure) -> Self {
        Self::Fault(failure.what)
    }
}

/// What gives an item's bytes when they are asked for.
pub type Bytes = Rc<dyn Fn() -> Result<Vec<u8>, SyncError>>;

/// `LocalItem`: an item as it is on this device: its hash, when it last changed, and its bytes when asked.
#[derive(Clone)]
pub struct LocalItem {
    /// Its content's hash.
    pub hash: String,
    /// When it changed.
    pub at: i64,
    /// Its bytes.
    pub bytes: Bytes,
}

impl LocalItem {
    /// `LocalItem.of(bytes, at)`.
    #[must_use]
    pub fn of(bytes: Vec<u8>, at: i64) -> Self {
        Self { hash: sha256::hex(&bytes), at, bytes: Rc::new(move || Ok(bytes.clone())) }
    }
}

/// `SyncStore`: where the files meet. Names are relative (`devices/x.json`, `blobs/<hash>`).
pub trait SyncStore {
    /// `label`: shown to the person.
    fn label(&self) -> String;

    /// `list(folder)`: the names directly in a folder, without its own.
    ///
    /// # Errors
    ///
    /// The store could not be read.
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError>;

    /// `stamps(folder)`: a stamp for each file that moves whenever its content does, or none when the store can promise
    /// none.
    ///
    /// # Errors
    ///
    /// The store could not be read.
    fn stamps(&self, _folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        Ok(None)
    }

    /// `lengths(folder)`: how long each file was as [`SyncStore::list`] last found it, or none when the store does not say.
    /// It asks nothing of the store. A write that was cut off can leave a file short, under the name of a whole one.
    fn lengths(&self, _folder: &str) -> Option<HashMap<String, i64>> {
        None
    }

    /// `read(name)`: a file, or none when it is not there.
    ///
    /// # Errors
    ///
    /// The store could not be read.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError>;

    /// `write(name, bytes)`.
    ///
    /// # Errors
    ///
    /// The file could not be written.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError>;

    /// `near`: whether [`SyncStore::ahead`] is any help, and a file is read here at no cost: a folder on this computer.
    fn near(&self) -> bool {
        false
    }

    /// `ahead(files)`: what is about to be written, by name, for a store on this computer to write beside its places and wait for
    /// together. Only a help: each is still [`SyncStore::write`]'s to put in its place, and to say what went wrong.
    fn ahead(&self, _files: Vec<(String, Vec<u8>)>) {}

    /// Whether a second set of the app's files lies in the one that is used here, or around it, whose devices are not met here: which of the
    /// two this is, `inner` or `outer`. Nothing is moved from one to the other.
    fn beside(&self) -> Option<&'static str> {
        None
    }

    /// Everything written has its name on the disk, before a list says it is there: a folder's to wait for.
    fn settle(&self) {}

    /// `delete(name)`.
    ///
    /// # Errors
    ///
    /// The file could not be deleted.
    fn delete(&self, name: &str) -> Result<(), SyncError>;
}

/// What an item was before what came, the newest first; none once there is no more of it in the store.
pub type Ancestors<'a> = &'a mut dyn FnMut() -> Result<Option<Vec<u8>>, SyncError>;

/// `SyncLocal`: this device's side of a sync.
pub trait SyncLocal {
    /// Which version of the app this is, for the other devices to show; none where nobody is told.
    fn app(&self) -> Option<&str> {
        None
    }

    /// `snapshot()`: every item this device holds, by path.
    ///
    /// # Errors
    ///
    /// The device's own files could not be read.
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError>;

    /// `apply(path, bytes)`: writes the item, or deletes it for none.
    ///
    /// # Errors
    ///
    /// It could not be written.
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError>;

    /// `takes(path, bytes)`: whether `bytes`, which came for `path`, are the item in a shape this device can hold. What does not read
    /// is not here: this device keeps what it had, says to nobody that it has the other, and looks at it again at every sync (B1586).
    ///
    /// # Errors
    ///
    /// The bytes hold what no document can.
    fn takes(&self, _path: &str, _bytes: &[u8]) -> Result<bool, SyncError> {
        Ok(true)
    }

    /// Whether `path` is a document of which an app writes the fields it knows, and leaves out those of a newer one: only of these is
    /// [`Self::completed`] asked.
    fn has_fields(&self, _path: &str) -> bool {
        false
    }

    /// `bytes`, which stand here for `path` as an app that knows less sent them, with what this device has of the rest; none where that
    /// is nothing. What this device sends for its own says all it knows of the item.
    ///
    /// # Errors
    ///
    /// The item could not be read.
    fn own(&self, _path: &str, _bytes: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(None)
    }

    /// `bytes` were sent as this device's word for `path`: they stand for it now, and nothing that came before them.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn sent(&self, _path: &str, _bytes: &[u8]) -> Result<(), SyncError> {
        Ok(())
    }

    /// `bytes`, which came for `path`, with what its sender does not know of the item as the newest of its `ancestors` has it; none
    /// where there is no such thing. Not Kotlin's, which knows no more than what came (`docs/rust/BUGS.md`, B117).
    ///
    /// # Errors
    ///
    /// The item, or an ancestor, could not be read.
    fn completed(&self, _path: &str, _bytes: &[u8], _ancestors: Ancestors<'_>) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(None)
    }

    /// [`Self::apply`] of `bytes`, which came, where [`Self::completed`] made `whole` of them.
    ///
    /// # Errors
    ///
    /// It could not be written.
    fn apply_whole(&self, path: &str, _bytes: &[u8], whole: &[u8]) -> Result<(), SyncError> {
        self.apply(path, Some(whole))
    }

    /// `applyGuide(path, bytes, expectedHash)`: [`SyncLocal::apply`], unless the person edited the guide since the sync
    /// began. Who owns the files looks again under its own lock.
    ///
    /// # Errors
    ///
    /// The guide changed, or could not be written.
    fn apply_guide(&self, path: &str, bytes: Option<&[u8]>, expected: Option<&str>) -> Result<(), SyncError> {
        if self.snapshot()?.get(path).map(|i| i.hash.as_str()) != expected {
            return Err(SyncError::Moved(GUIDE_CHANGED.into()));
        }
        self.apply(path, bytes)
    }

    /// `syncGuideArt(store, agreed, knownBlobs)`: the agreed books' art made ready before the manifest names them.
    ///
    /// # Errors
    ///
    /// The art could not be sent or kept.
    fn sync_guide_art(
        &self,
        _store: &dyn SyncStore,
        _agreed: &HashOrdered<Version>,
        _known: Option<&HashSet<String>>,
    ) -> Result<(), SyncError> {
        Ok(())
    }

    /// `keepCopy(path, bytes, from)`: the losing side kept beside the winner; false where there is no such thing.
    ///
    /// # Errors
    ///
    /// The copy could not be written.
    fn keep_copy(&self, _path: &str, _bytes: &[u8], _from: &str) -> Result<bool, SyncError> {
        Ok(false)
    }

    /// The copy that [`Self::keep_copy`] has just made, by its path and as the next snapshot will hold it; none where one was there already. It is
    /// sent at once: not agreed until the next sync, one that the person deletes or changes before that comes back from the other device, which
    /// made the same (`docs/rust/BUGS.md`, B1236). Not Kotlin's.
    fn copied(&self) -> Option<(String, Vec<u8>)> {
        None
    }

    /// The losing side of a file that is one thing whole, put where the person can find it; false where it is nothing a person
    /// reads. Not Kotlin's, where it is gone (`docs/rust/BUGS.md`, B900).
    ///
    /// # Errors
    ///
    /// It could not be written.
    fn keep_aside(&self, _path: &str, _bytes: &[u8], _from: &str) -> Result<bool, SyncError> {
        Ok(false)
    }

    /// `path` is here as `version`, or gone, which another device published: agreed, whatever becomes of the rest of this sync. Not
    /// Kotlin's, which agrees nothing of a sync that ends early (`docs/rust/BUGS.md`, B551). A guide is not told of.
    fn took(&self, _path: &str, _version: &Version) {}

    /// `coming(files)`: what is about to be [`SyncLocal::apply`]'d, by path: a help as [`SyncStore::ahead`] is. Answers those that are
    /// in their place already, before their turn: they came, whatever becomes of the rest of this sync ([`SyncLocal::took`]).
    fn coming(&self, _files: Vec<(String, Vec<u8>)>) -> Vec<String> {
        Vec::new()
    }

    /// Everything applied so far has its name on the disk, and only then is what [`SyncLocal::took`] said written down.
    fn settle(&self) {}

    /// `path` is about to be deleted here, as `version` says, which another device published: [`Self::took`], but on the disk before the
    /// file goes. Gone with nothing said, it would be taken for deleted by this device, and what another made of it before with it (B907).
    /// The same before the two edits a sync made one are put here as `version`, this device's own: what the other wrote would else be taken
    /// for written here (B906). `was` is what is about to go. Once it is done [`Self::took`] is told too.
    ///
    /// # Errors
    ///
    /// It could not be written down: it is not deleted.
    fn deletes(&self, path: &str, version: &Version, _was: Option<Was>) -> Result<(), SyncError> {
        self.took(path, version);
        Ok(())
    }

    /// `undone(items, snapshot)`: what was agreed, `items`, but for the deletions that [`Self::deletes`] was told of and that a sync that
    /// ended there did not do: what was to go is in `snapshot` as it was ([`super::taken::stands`], B1285).
    fn undone(&self, items: &Map<String, Version>, _snapshot: &HashMap<String, LocalItem>) -> Map<String, Version> {
        items.clone()
    }

    /// This device's list is about to be put into the store, saying `at`. Written down, and let go once what was agreed is saved, it
    /// tells a sync that ended in between from a device put back to an older copy of itself: [`Self::published`] knows only the
    /// first.
    ///
    /// # Errors
    ///
    /// It cannot be written down: the list is not put into the store.
    fn publishes(&self, _at: i64) -> Result<(), SyncError> {
        Ok(())
    }

    /// Whether this device's list that says `at` was put into the store by a sync that ended before it could save what it agreed.
    fn published(&self, _at: i64) -> bool {
        false
    }

    /// `rule(path)`.
    fn rule(&self, path: &str) -> ConflictRule {
        rule(path)
    }
}

pub(super) const GUIDE_CHANGED: &str = "The guide changed during sync. Sync again to include the edit.";

/// `ConflictRule`: how a disagreement over one item is settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictRule {
    /// `KEEP_BOTH`: the newer wins and the other is kept as a copy beside it (a deck).
    KeepBoth,
    /// `MERGE`: a JSON document, key by key.
    Merge,
    /// `NEWER`: the newer wins.
    Newer,
    /// `ENTRIES`: a memory file of Ai's, entry by entry.
    Entries,
    /// `REPORTS`: a deck's session reports, both sides'.
    Reports,
    /// `PREDICTIONS`.
    Predictions,
    /// `PLAYBOOK`.
    Playbook,
    /// `LEDGER`: a deck's evidence.
    Ledger,
    /// `SCHEDULES`.
    Schedules,
    /// A deck's rules for what Ai writes, rule by rule. No Kotlin app knows it: there the newer file stands.
    Rules,
    /// `BRAIN_MARKS`.
    BrainMarks,
    /// `BRAIN_ARCHIVE`.
    BrainArchive,
    /// `FEEDBACK`.
    Feedback,
    /// `SUGGESTIONS`: a guide's Editor Suggestions.
    Suggestions,
    /// `SHOOTOUT`: a deck's judged hands.
    Shootout,
    /// `GUIDE_BOOK`.
    GuideBook,
    /// `GUIDE_NOTES`: the reader's marks in a guide.
    GuideNotes,
    /// A deck's questions, and what became of each.
    Questions,
    /// A deck's goals, which no Kotlin app knows: there the newer file stands.
    Goals,
    /// What Ai wrote into a memory file by itself: every mark of either side.
    Remembered,
}

impl ConflictRule {
    /// A guide's own file, whose originals are kept when two edits meet.
    #[must_use]
    pub fn is_guide(self) -> bool {
        matches!(self, Self::GuideBook | Self::GuideNotes)
    }
}

/// `Sync.rule(path)`.
#[must_use]
pub fn rule(path: &str) -> ConflictRule {
    let within = |dir: &str, end: &str| path.starts_with(dir) && path.ends_with(end);
    let ai = path.strip_prefix("ai/");
    if path.starts_with("decks/") {
        ConflictRule::KeepBoth
    } else if path.starts_with("prefs/") {
        ConflictRule::Merge
    } else if within("ai/", ".md") && !path.starts_with("ai/skills/") && path != "ai/SOUL.md" {
        // Ai's memory. Its voice and its skills stay whole.
        ConflictRule::Entries
    } else if within("ai/reports/", ".json") {
        ConflictRule::Reports
    } else if ai == Some(predictions::PATH) {
        ConflictRule::Predictions
    } else if within("ai/playbooks/", ".json") {
        ConflictRule::Playbook
    } else if within("ai/evidence/", ".json") {
        ConflictRule::Ledger
    } else if within("ai/questions/", ".json") {
        ConflictRule::Questions
    } else if within("ai/rules/", ".json") {
        ConflictRule::Rules
    } else if within("ai/remembered/", ".json") {
        ConflictRule::Remembered
    } else if ai == Some(schedules::PATH) {
        ConflictRule::Schedules
    } else if ai == Some(feedback::FILE) {
        ConflictRule::Feedback
    } else if path.ends_with(".book.json") && guide_deck(path).is_some() {
        ConflictRule::GuideBook
    } else if path.ends_with(".notes.json") && guide_deck(path).is_some() {
        ConflictRule::GuideNotes
    } else if within("ai/guides/", ".suggestions.json") {
        ConflictRule::Suggestions
    } else if path.strip_prefix(shootout_paths::FOLDER).is_some_and(|p| p.starts_with('/'))
        && shootout_paths::is_log(path)
    {
        ConflictRule::Shootout
    } else if within("ai/brain/", "/items.json") {
        ConflictRule::BrainMarks
    } else if within("ai/brain/", "/archive.json") {
        ConflictRule::BrainArchive
    } else if within("ai/goals/", ".json") {
        ConflictRule::Goals
    } else {
        // The remote's letters too: each is one device's alone, so the newer is the one.
        ConflictRule::Newer
    }
}

/// `Sync.latest(manifests)`: the newest version of every item.
#[must_use]
pub fn latest(manifests: &[Manifest]) -> HashMap<String, Version> {
    let mut out: HashMap<String, Version> = HashMap::new();
    for (path, v) in manifests.iter().flat_map(|m| &m.items.0) {
        if out.get(path).is_none_or(|held| v.newer_than(held)) {
            out.insert(path.clone(), v.clone());
        }
    }
    out
}

/// Another device, as its own list tells of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runs {
    /// Its name.
    pub name: String,
    /// Which version of the app wrote the list; none for the Kotlin app, which does not say.
    pub app: Option<String>,
    /// When the list last changed.
    pub at: i64,
}

/// `SyncReport`: what one sync did, for the line under Sync now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncReport {
    /// Items sent.
    pub sent: i32,
    /// Items taken in.
    pub received: i32,
    /// Items made of both sides.
    pub merged: i32,
    /// Items both sides changed.
    pub conflicts: i32,
    /// Of those, how many were kept beside the winner.
    pub copies: i32,
    /// The files whose other version was put aside.
    pub aside: Vec<String>,
    /// What waits, for one of its sides does not read here.
    pub unread: Vec<String>,
    /// Of those, a deck, a web, settings or Prep that was changed here too: the change goes nowhere until the other side's reads.
    pub held: Vec<String>,
    /// What changed here while its newer version was on its way, and is the next sync's.
    pub moved: Vec<String>,
    /// When.
    pub at: i64,
    /// The other devices that have synced, by name.
    pub devices: Vec<String>,
    /// What each of them runs, a device named once.
    pub runs: Vec<Runs>,
    /// The originals kept of a guide two edits met in.
    pub recoveries: Vec<String>,
    /// The other devices that hold the agreed book, marks and suggestions, by the book's path.
    pub guide_peers: Vec<(String, Vec<String>)>,
    /// The other devices, by id, that hold each file of a presentation as agreed, by the file's path.
    pub presentation_peers: Vec<(String, Vec<String>)>,
    /// Every other device's name, by its id.
    pub peer_names: Vec<(String, String)>,
    /// The other devices, by name, whose app does not go by the lines of versions yet: while there is one, no device does.
    pub older: Vec<String>,
}

impl SyncReport {
    /// `nothing`: whether nothing moved.
    #[must_use]
    pub fn nothing(&self) -> bool {
        [self.received, self.merged, self.conflicts].into_iter().fold(self.sent, i32::wrapping_add) == 0
    }
}
