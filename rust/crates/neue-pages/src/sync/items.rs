//! This device's side of a sync (`NeueSyncLocal.kt`): everything that is the person's, as items, and what comes put where it
//! lives. The files are read and written here, on the sync's own thread, through the preview's folder and its wall; what the
//! window holds is asked of it ([`Window`]).
//!
//! What cannot be put anywhere here (a kind of file this app does not know, a deck it does not read) is kept on the
//! [`Shelf`] and never taken for deleted.
#![allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin's `endsWith`: case for case.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use neue_core::ai::chat::is_seat_text;
use neue_core::backup::paths;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::Map;
use neue_core::sync::gave_way::{self, GaveWay, SaidOf};
use neue_core::sync::hash_order::HashOrdered;
use neue_core::sync::sha256;
use neue_core::sync::sync::{self, Ancestors, ConflictRule, LocalItem, SyncError, SyncLocal, SyncStore, Version};
use neue_core::sync::taken::{self, Undone, Was};
use neue_core::sync::{json_merge, kinds, sync_engine, synced_deck, synced_prefs};
use neue_profile::DataRoot;
use neue_profile::names::Names;
use neue_profile::together::Together;

use super::art::{self, Art};
use super::memory;
use super::seen::{self, Clock, SeenTimes};
use super::shelf::{Shelf, Shelved};
use super::stores::Stores;
use super::window::{self, Came, DeckCame, FORMAT, Here, PREP, Put, SETTINGS, WEBS};
use crate::ai::crews::talk_of;
use crate::shell::BookLock;

/// What the sync's thread asks of the window. Each waits for its answer.
pub(super) trait Window {
    fn here(&self) -> Result<Here, SyncError>;
    fn put(&self, came: Came, was: Option<&str>) -> Result<Put, SyncError>;
    /// Decks that came put in the library in one step, each over what the sync found there. None for one that is left to
    /// [`Window::put`]: the one on the builder, one that changed since, and every one where the step fails.
    fn put_decks(&self, decks: Vec<DeckCame>) -> Result<Vec<Option<Put>>, SyncError> {
        Ok(decks.iter().map(|_| None).collect())
    }
    /// The deck kept beside another: its id, and it as it is synced; none where it was there already.
    fn copy(&self, deck: synced_deck::SyncedDeck, from: &str, of: &str) -> Result<Option<(String, String)>, SyncError>;
    /// Whether what stands open of `path` may be written over with this, and is on screen from now on ([`window::open_here`]).
    fn open_here(&self, path: &str, text: &str) -> Result<bool, SyncError>;
    /// These conversations are about to come from another device, and are marked so before their files are here ([`Engine::arrived`]).
    ///
    /// [`Engine::arrived`]: crate::ai::crews::Engine::arrived
    fn arrive(&self, talks: &[String]) -> Result<(), SyncError>;
    /// The library's mark (`memory.rs`).
    fn mark(&self) -> Result<String, SyncError>;
    /// The library marked anew: whether it is still the one marked `was`.
    fn mark_again(&self, was: &str, next: &str) -> Result<bool, SyncError>;
    /// Whether files go here by the names Windows has: this system's own, but in a test.
    fn windows(&self) -> bool {
        cfg!(windows)
    }
    /// The names the disk has: as they are, but in a test.
    fn names(&self) -> Names {
        Names::default()
    }
}

/// How deep two documents are compared where one is of a newer app: as deep as they go.
const DEEP: i32 = 16;

/// Where the older of two versions of a file is put when both were changed and it can be only one of them: on this device alone.
pub(crate) const ASIDE: &str = "sync/kept";

/// The folders that travel: each one's own, and the name its files go by.
pub(super) const FOLDERS: [(&str, &str); 8] = [
    ("ai", "ai/"),
    ("custom-art", "art/"),
    ("present", "present/"),
    ("duel", "duel/"),
    ("world", "world/"),
    ("shootout", "shootout/"),
    ("deckversions", "deckversions/"),
    ("effects", "effects/"),
];

/// Whether `rel`, below `folder`, travels at all, by its name (`snapshot`'s filters).
pub(super) fn travels(folder: &str, rel: &str) -> bool {
    match folder {
        "ai" => !paths::ai_private(rel) && !rel.starts_with("courses/"),
        "present" => paths::take_syncs(rel),
        "duel" => paths::duel_syncs(rel),
        "world" => paths::world_syncs(rel),
        "deckversions" => rel.ends_with(".json"),
        "effects" => paths::fx_syncs(rel),
        _ => true,
    }
}

/// Where the item `path` is kept in this device's folder; none for one that is not a file here, or that this device does not
/// take, by its folder or by its name: Windows has no files of some that a Mac has ([`paths::named`]).
fn place(path: &str, windows: bool) -> Option<String> {
    paths::safe(path).filter(|path| paths::named(path, windows))?;
    let (folder, name) = FOLDERS.iter().find(|(_, name)| path.starts_with(name))?;
    let rel = &path[name.len()..];
    (travels(folder, rel) && !rel.ends_with(".tmp")).then(|| format!("{folder}/{rel}"))
}

/// Whether the file at `file` in the data folder goes to the person's other devices.
pub(super) fn goes(file: &str) -> bool {
    FOLDERS.iter().any(|(folder, name)| {
        let rel = file.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/'));
        rel.is_some_and(|rel| place(&format!("{name}{rel}"), false).is_some())
    })
}

/// Whether `path` is a file by a name that does not travel. One that did, by an earlier version of the app, and stands here still is not
/// gone: it is no longer spoken of.
fn stays(path: &str) -> bool {
    FOLDERS
        .iter()
        .find_map(|(folder, name)| Some((folder, path.strip_prefix(name)?)))
        .is_some_and(|(folder, rel)| paths::safe(path).is_none() || !travels(folder, rel))
}

/// Whether there is anything at `path` on this device.
pub(super) fn is_here(root: &DataRoot, library: &neue_store::Database, path: &str) -> bool {
    if let Some(id) = synced_deck::id_of(path) {
        return !matches!(neue_store::decks::by_id(library, id), Ok(None));
    }
    if let Some(id) = path.strip_prefix(WEBS).and_then(|name| name.strip_suffix(".json")) {
        return neue_store::prefs::webs(library).map_or(true, |webs| webs.value.by_id(Some(id)).is_some());
    }
    place(path, cfg!(windows)).is_none_or(|at| !root.is_none(&at))
}

/// What came in this sync, by the word its screens go by (`changed`).
pub(super) type Changed = BTreeSet<String>;

/// This device's side.
pub(super) struct Items<'a> {
    pub window: &'a dyn Window,
    pub root: DataRoot,
    pub seen: RefCell<SeenTimes>,
    pub shelf: RefCell<Shelf>,
    /// The app's version, which could not read what is on the shelf.
    pub version: String,
    pub changed: RefCell<Changed>,
    /// How many things changed here stay here, a newer version of each waiting on the shelf to be read.
    pub waiting: Cell<usize>,
    /// What waited on the shelf and was put aside, for its place was changed here meanwhile.
    pub aside: RefCell<Vec<String>>,
    /// What gave way in a document and was kept ([`SyncReport::gave_way`](neue_core::sync::sync::SyncReport)).
    pub gave_way: RefCell<Vec<SaidOf>>,
    /// The settings and Prep as they were before this device met the others, where that was kept, and the fields of them that gave way.
    pub before: RefCell<(Vec<String>, Vec<String>)>,
    /// What went and came of the guides' artwork.
    pub art: Cell<Art>,
    /// The library's mark, where what comes may be written down as agreed before the sync ends.
    pub agrees: RefCell<Option<memory::Over>>,
    /// The deletions that a sync that ended early wrote down, and may not have done.
    pub undone: RefCell<Vec<Undone>>,
    /// The times of this device's lists that earlier syncs put into the store and may not have ended after ([`memory::lists`]).
    pub lists: RefCell<String>,
    /// What was deleted from the shelf, where it waited unread: nothing is written down of it.
    passed: RefCell<HashSet<String>>,
    /// The copy of a deck just made, until it is sent.
    copied: RefCell<Option<(String, Vec<u8>)>>,
    /// The folders as the sync began with them.
    pub stores: RefCell<Option<Stores>>,
    names: Names,
    /// What writes the files that come, some of them ahead.
    together: RefCell<Together>,
    /// Decks put in the library as they were on their way, by their paths, each with the hash of what it was made of.
    decks: RefCell<HashMap<String, (String, Put)>>,
    /// The conversations marked as come from another device, in this sync.
    marked: RefCell<HashSet<String>>,
    /// What came whole and is in its place: written down as agreed once that is on the disk.
    told: RefCell<Vec<(String, Version)>>,
    /// Each item's hash as the sync found it.
    found: RefCell<HashMap<String, String>>,
    clock: Clock,
    /// Held while a guide or a file beside it is looked at and written: the person may be saving one.
    books: BookLock,
}

impl<'a> Items<'a> {
    /// This device's side, its files in `root`.
    pub fn new(
        window: &'a dyn Window,
        root: &DataRoot,
        version: &str,
        clock: Clock,
        books: &BookLock,
    ) -> Result<Self, SyncError> {
        Ok(Self {
            window,
            root: root.clone(),
            seen: RefCell::new(SeenTimes::read(root, Rc::clone(&clock))?),
            shelf: RefCell::new(Shelf::read(root)?),
            version: version.to_string(),
            changed: RefCell::default(),
            waiting: Cell::default(),
            aside: RefCell::default(),
            gave_way: RefCell::default(),
            before: RefCell::default(),
            art: Cell::default(),
            agrees: RefCell::default(),
            undone: RefCell::default(),
            lists: RefCell::default(),
            passed: RefCell::default(),
            copied: RefCell::default(),
            stores: RefCell::default(),
            names: window.names(),
            together: RefCell::new(Together::new(root)),
            decks: RefCell::default(),
            marked: RefCell::default(),
            told: RefCell::default(),
            found: RefCell::default(),
            clock,
            books: books.clone(),
        })
    }

    fn change(&self, of: impl Into<String>) {
        self.changed.borrow_mut().insert(of.into());
    }

    /// The hash of what is at `path` here, as the sync found it or left it.
    fn was(&self, path: &str) -> Option<String> {
        self.found.borrow().get(path).cloned()
    }

    /// Everything here but what the shelf stands for.
    fn everything(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let here = self.window.here()?;
        let mut out = HashMap::new();
        for d in &here.decks {
            let item = LocalItem::of(window::deck_text(d)?.into_bytes(), d.entry.updated_at);
            out.insert(synced_deck::path(&d.entry.id), item);
        }
        for (id, text, at) in here.webs {
            out.insert(format!("{WEBS}{id}.json"), LocalItem::of(text.into_bytes(), at));
        }
        let mut seen = self.seen.borrow_mut();
        for (path, text) in [(SETTINGS, here.settings), (FORMAT, here.format), (PREP, here.prep)] {
            let mut item = LocalItem::of(text.into_bytes(), 0);
            item.at = seen.at(path, &item.hash);
            out.insert(path.to_string(), item);
        }
        for (folder, name) in FOLDERS {
            let said = |why: neue_profile::Refusal| SyncError::Said(why.to_string());
            // What lies behind a link, or where a file stands in a folder's place, is not looked at: it would be told as deleted.
            let there = std::fs::symlink_metadata(self.root.file_path(folder).map_err(said)?);
            let (files, links) = self.root.files_seen(folder).map_err(said)?;
            let odd = links.into_iter().find(|link| {
                let rel = &link[folder.len() + 1..];
                // A folder's link goes by what may be in it.
                travels(folder, rel) || travels(folder, &format!("{rel}/x.json"))
            });
            if let Some(odd) = odd.or_else(|| there.is_ok_and(|t| !t.is_dir()).then(|| folder.to_string())) {
                return Err(SyncError::Said(format!(
                    "Put the folder \u{201c}{odd}\u{201d} back in the data folder. A link or a file stands in its place, \
                     so sync has stopped: going on would delete what it holds on your other devices."
                )));
            }
            for (at, meta) in files {
                let Some(rel) = at.strip_prefix(folder).and_then(|rel| rel.strip_prefix('/')) else { continue };
                if !travels(folder, rel) {
                    continue;
                }
                let path = format!("{name}{rel}");
                let item = if folder == "ai" && rel.starts_with("sessions/") && rel.ends_with(".json") {
                    let Some(item) = self.conversation(&mut seen, &path, &at, &meta)? else { continue };
                    item
                } else if paths::guide_deck(&path).is_some() {
                    // Neither its time nor its size says a guide was edited: these are the very bytes that go.
                    LocalItem::of(seen::read(&self.root, &at)?, seen::changed(&meta))
                } else {
                    seen.file(&path, &at, &meta)?
                };
                out.insert(path, item);
            }
        }
        let stand = self.stores.borrow().as_ref().map_or(Ok(true), |stores| stores.stand(&self.root));
        if !stand.map_err(SyncError::Said)? {
            return Err(SyncError::said("A folder on this device changed while it was read. Sync again."));
        }
        Ok(out)
    }

    /// A conversation as an item; none for a seat's at an Ai duel, by its mode whatever its name: it never leaves the device that
    /// played it. What is asked whose it is are the bytes that are hashed, read once, and one that cannot be read ends the sync:
    /// it may be a seat's, and left out it would be told as deleted.
    pub(super) fn conversation(
        &self,
        seen: &mut SeenTimes,
        path: &str,
        at: &str,
        meta: &std::fs::Metadata,
    ) -> Result<Option<LocalItem>, SyncError> {
        if !seen.open(path, meta) {
            let name = at.rsplit('/').next().unwrap_or(at);
            let unread =
                |_| SyncError::Said(format!("A conversation on this device could not be read: {name}. Sync again."));
            let bytes = seen::read(&self.root, at).map_err(unread)?;
            if is_seat_text(&String::from_utf8_lossy(&bytes)) {
                return Ok(None);
            }
            seen.opened(path, &bytes, meta);
        }
        seen.file(path, at, meta).map(Some)
    }

    /// What this device holds as `mine` where another's, newer in kind, came and was not kept whole: with it goes all of `item`
    /// that this device never knew, or could not hold as it was, but where that was changed or taken out here (B117). None where
    /// there is nothing to tell those apart by. Where both have a thing and neither is what was made of it, `mine_newer` says which.
    fn carried(&self, path: &str, item: &Shelved, mine: &[u8], mine_newer: bool) -> Result<Option<Vec<u8>>, SyncError> {
        let read = |bytes: &[u8]| match json::parse_strict(&neue_core::kotlin::decode_to_string(bytes)) {
            Ok(Element::Object(o)) => Some(o),
            _ => None,
        };
        let kept = self.shelf.borrow();
        let came = kept.bytes(item)?;
        let made = kept.made(item).as_deref().and_then(read);
        let (Some(made), Some(mine), Some(theirs)) = (made, read(mine), read(&came)) else { return Ok(None) };
        let sent = theirs.clone();
        let theirs =
            window::made_alone(path, &came)?.map_or(theirs, |whole| known_of(path, &whole, &mine, sent.clone()));
        let both = json_merge::three_way(Some(&made), &mine, &theirs, mine_newer, DEEP);
        if both == sent {
            return Ok(Some(came));
        }
        let text = json::write(&Element::Object(both)).map_err(|why| SyncError::Fault(why.to_string()))?;
        Ok(Some(text.into_bytes()))
    }

    /// What an app brought up to date knows now of the documents it could not keep whole: what was this version's own word for a
    /// thing the last one never knew is no edit of the person's, and what came stands (B117).
    fn known_now(&self, here: &HashMap<String, LocalItem>) -> Result<(), SyncError> {
        let kept: Vec<(String, Shelved)> = self.shelf.borrow().items().to_vec();
        for (path, item) in kept.into_iter().filter(|(_, item)| !item.unread && item.by != self.version) {
            if let Some(mine) = here.get(&path)
                && let Some(bytes) = self.carried(&path, &item, &(mine.bytes)()?, false)?
            {
                self.set(&path, Some(&bytes))?;
            }
            self.shelf.borrow_mut().looked_at(&path, &self.version);
        }
        Ok(())
    }

    /// What is on the shelf that this version of the app can put in its place, put there. What was changed here since it came
    /// is settled with it as any two edits are, this device's the later: a deck is kept beside it, what merges is merged, and
    /// anything else stands and goes out.
    fn unshelve(&self, here: &HashMap<String, LocalItem>) -> Result<(), SyncError> {
        self.known_now(here)?;
        let waiting: Vec<(String, Shelved)> = self.shelf.borrow().items().to_vec();
        for (path, item) in waiting {
            if !self.may_now(&path, &item)? {
                continue;
            }
            let bytes = self.shelf.borrow().bytes(&item)?;
            let mine = here.get(&path).filter(|mine| mine.hash != item.held);
            let mine = mine.map(|mine| (mine.bytes)()).transpose()?;
            let stands = match (sync::rule(&path), &mine) {
                (_, None) => Some(bytes),
                (ConflictRule::KeepBoth, Some(mine)) => {
                    if let Some(mine) = window::deck_of(mine) {
                        self.window.copy(mine, "this device", synced_deck::id_of(&path).unwrap_or_default())?;
                    }
                    Some(bytes)
                }
                (ConflictRule::Merge, Some(mine)) => {
                    sync_engine::joined(ConflictRule::Merge, None, mine, &bytes, true)?
                }
                // This device's stands, and the other is kept to be read.
                (ConflictRule::Newer, Some(_)) => {
                    if self.keep_aside(&path, &bytes, "another device")? {
                        self.aside.borrow_mut().push(path.clone());
                    }
                    None
                }
                _ => None,
            };
            self.shelf.borrow_mut().take_off(&path);
            if let Some(bytes) = stands {
                self.set(&path, Some(&bytes))?;
            }
        }
        self.shelf.borrow_mut().save()
    }

    /// `bytes` put where `path` lives, or `path` taken away; and on the shelf what cannot be, or not whole.
    fn set(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        self.set_as(path, bytes, None)
    }

    /// [`Self::set`] of `bytes`, where what they were made from says more of the item than they do: `whole`.
    fn set_as(&self, path: &str, bytes: Option<&[u8]>, whole: Option<&[u8]>) -> Result<(), SyncError> {
        let was = self.was(path);
        let whole = whole.or(bytes);
        let ours = whole.map(|bytes| self.known(path, bytes)).transpose()?.flatten();
        let (held, made) = match self.route(path, ours.as_deref().or(whole), was.as_deref())? {
            Routed::Put(put) => {
                if put.beside {
                    return Ok(());
                }
                (put.held, put.text)
            }
            Routed::Unread => {
                let bytes = bytes.unwrap_or_default();
                return self.keep(path, bytes, None, was.unwrap_or_default(), true);
            }
        };
        match (bytes, &held) {
            (Some(bytes), Some(held)) if *held != sha256::hex(bytes) => {
                self.keep(path, bytes, made.as_deref(), held.clone(), false)?;
            }
            _ => self.shelf.borrow_mut().take_off(path),
        }
        let mut found = self.found.borrow_mut();
        match held {
            Some(held) => found.insert(path.to_string(), held),
            None => found.remove(path),
        };
        Ok(())
    }

    /// The document at `path` as this device writes it. Of anything else the window is not asked: it reads the whole library to
    /// answer, and a first sync asks here for every deck and file that comes.
    fn ours(&self, path: &str) -> Result<Option<String>, SyncError> {
        if !self.has_fields(path) {
            return Ok(None);
        }
        let here = self.window.here()?;
        Ok(match path {
            SETTINGS => Some(here.settings),
            PREP => Some(here.prep),
            _ => here.webs.into_iter().find(|(id, ..)| path == format!("{WEBS}{id}.json")).map(|(_, text, _)| text),
        })
    }

    /// `came` with the fields its sender does not know as this device has them.
    fn known(&self, path: &str, came: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        let mut ours = self.ours(path)?;
        completed(path, came, &mut || Ok(ours.take().map(String::into_bytes)))
    }

    fn keep(&self, path: &str, bytes: &[u8], made: Option<&str>, held: String, unread: bool) -> Result<(), SyncError> {
        let hash = sha256::hex(bytes);
        let item = Shelved { hash, held, at: (self.clock)(), unread, by: self.version.clone() };
        self.shelf.borrow_mut().put(path, bytes, made, item)
    }

    fn route(&self, path: &str, bytes: Option<&[u8]>, was: Option<&str>) -> Result<Routed, SyncError> {
        let put = |came: Option<Came>| match came {
            Some(came) => self.window.put(came, was).map(Routed::Put),
            None => Ok(Routed::Unread),
        };
        // A path that is not one, or a folder of this device's own, is nobody's to write here.
        if paths::safe(path).is_none() {
            return Ok(if bytes.is_some() { Routed::Unread } else { Routed::Put(Put::default()) });
        }
        if path.starts_with(synced_deck::FOLDER) {
            let Some(id) = synced_deck::id_of(path) else { return Ok(Routed::unless(bytes)) };
            let deck = bytes.map(window::deck_of);
            let placed = self.decks.borrow_mut().remove(path);
            if let Some((_, put)) = placed.filter(|(of, _)| bytes.is_some_and(|bytes| *of == sha256::hex(bytes))) {
                return Ok(Routed::Put(put));
            }
            let out = match deck {
                Some(None) => return Ok(Routed::Unread),
                Some(Some(deck)) => put(Some(Came::Deck(id.to_string(), Some(Box::new(deck))))),
                None => put(Some(Came::Deck(id.to_string(), None))),
            };
            self.change("decks");
            return out;
        }
        if let Some(id) = path.strip_prefix(WEBS) {
            let Some(id) = id.strip_suffix(".json").filter(|id| !id.contains('/')) else {
                return Ok(Routed::unless(bytes));
            };
            let web = bytes.map(window::web_of);
            let out = match web {
                Some(None) => return Ok(Routed::Unread),
                // Its place is its own id's, whatever the web says of itself.
                Some(Some(web)) if web.id != id => return Ok(Routed::Unread),
                Some(Some(web)) => put(Some(Came::Web(id.to_string(), Some(Box::new(web))))),
                None => put(Some(Came::Web(id.to_string(), None))),
            };
            self.change("webs");
            return out;
        }
        if [SETTINGS, FORMAT, PREP].contains(&path) {
            // These are never away: one another device took out is still here.
            let Some(bytes) = bytes else {
                return Ok(Routed::Put(Put { held: was.map(str::to_string), ..Put::default() }));
            };
            let came = match path {
                SETTINGS => window::settings_read(bytes)?.then(|| Came::Settings(bytes.to_vec())),
                FORMAT => window::format_reads(bytes)?.then(|| Came::Format(bytes.to_vec())),
                _ => window::prep_of(bytes).map(|doc| Came::Prep(Box::new(doc))),
            };
            let out = put(came)?;
            if let Routed::Put(Put { held: Some(held), .. }) = &out {
                self.seen.borrow_mut().agree(path, held);
            }
            self.change(path);
            return Ok(out);
        }
        match place(path, self.window.windows()) {
            // One whose name differs only in capitals from a file here, on a disk that has one file for both, or is a folder's with
            // files in it, is kept aside: what is here is neither written over nor taken away.
            Some(at) if self.other(&at, bytes.is_some())? => Ok(Routed::unless(bytes)),
            // What is changed here and not written yet waits on the shelf, and is looked at again by the next sync.
            Some(at) if !self.may_take(path, &at, bytes, was)? => Ok(Routed::Unread),
            Some(at) => self.file(path, &at, bytes, was, window::MOVED).map(Routed::Put),
            None => Ok(Routed::unless(bytes)),
        }
    }

    /// Those of `files` that are decks put in the library in one step: each is looked at as its turn comes, and is there then.
    /// The paths of those that are there.
    fn place_decks(&self, files: &[(String, Vec<u8>)]) -> Vec<String> {
        let decks = files.iter().filter_map(|(path, bytes)| {
            let id = paths::safe(path).and_then(synced_deck::id_of)?;
            Some((
                path,
                sha256::hex(bytes),
                DeckCame { id: id.to_string(), deck: window::deck_of(bytes)?, was: self.was(path) },
            ))
        });
        let (came, decks): (Vec<_>, Vec<_>) = decks.map(|(path, hash, deck)| ((path, hash), deck)).unzip();
        let mut here = Vec::new();
        if decks.is_empty() {
            return here;
        }
        // What went wrong is met as each has its turn.
        for ((path, hash), put) in came.into_iter().zip(self.window.put_decks(decks).unwrap_or_default()) {
            if let Some(put) = put {
                self.change("decks");
                // One held otherwise than it came waits for its turn, which keeps it whole on the shelf: said to be here before that, it
                // would go back as this app holds it, over a newer app's.
                if put.held.as_ref() == Some(&hash) {
                    here.push(path.clone());
                }
                self.decks.borrow_mut().insert(path.clone(), (hash, put));
            }
        }
        here
    }

    /// Whether what came may take the place of the file `at`: what may stand open is asked for, but where its file is not the one the
    /// sync found, which [`Self::file`] says.
    fn may_take(&self, path: &str, at: &str, bytes: Option<&[u8]>, was: Option<&str>) -> Result<bool, SyncError> {
        // Before it is on the screen or in its place.
        let talk = bytes.and_then(|_| talk_of(path)).filter(|talk| !self.marked.borrow().contains(*talk));
        if let Some(talk) = talk {
            self.arrive(&[talk.to_string()])?;
        }
        // A picture or a sound is nothing anybody writes in.
        let text = bytes.and_then(|bytes| std::str::from_utf8(bytes).ok());
        let Some(text) = text.filter(|_| window::stands_open(path)) else { return Ok(true) };
        let now = self.root.read(at).ok().map(|now| sha256::hex(&now));
        if now.as_deref() != was {
            return Ok(true);
        }
        self.window.open_here(path, text)
    }

    fn other(&self, at: &str, clear: bool) -> Result<bool, SyncError> {
        let no_place = self.root.no_place(at, clear);
        let other = no_place.and_then(|no_place| Ok(no_place || self.names.other(&self.root, at, clear)?));
        other.map_err(|why| SyncError::Fault(why.to_string()))
    }

    /// The conversations `talks` marked as come from another device. One that cannot be is not put in its place: it would pass for
    /// one that this device knows all of.
    fn arrive(&self, talks: &[String]) -> Result<(), SyncError> {
        self.window.arrive(talks)?;
        self.marked.borrow_mut().extend(talks.iter().cloned());
        Ok(())
    }

    /// Whether what came for `path` waits on the shelf, since this app cannot read it.
    fn unread(&self, path: &str) -> bool {
        self.shelf.borrow().items().iter().any(|(at, item)| at == path && item.unread)
    }

    /// Whether `item`, which could not be put at `path`, may be now: another version of the app may read it, and what had its name
    /// or its place may be gone.
    fn may_now(&self, path: &str, item: &Shelved) -> Result<bool, SyncError> {
        if !item.unread || item.by != self.version {
            return Ok(item.unread);
        }
        let at = place(path, self.window.windows());
        at.map_or(Ok(false), |at| Ok(!self.other(&at, false)?))
    }

    /// The file at `at` written or taken away, over what the sync found there and nothing newer.
    fn file(
        &self,
        path: &str,
        at: &str,
        bytes: Option<&[u8]>,
        was: Option<&str>,
        moved: &str,
    ) -> Result<Put, SyncError> {
        let unwritten = |why: neue_profile::Refusal| SyncError::Said(format!("A file could not be saved here: {why}"));
        // One that is there and cannot be looked at now is read, which says so.
        let there = !self.root.is_none(at);
        let now = if there { Some(sha256::hex(&seen::read(&self.root, at)?)) } else { None };
        let gone_on = || {
            // One rewritten with the length and the time it had is read again by the next, or it would stop each.
            let mut seen = self.seen.borrow_mut();
            seen.forget(path);
            seen.save();
            SyncError::said(moved)
        };
        if now.as_deref() != was {
            return Err(gone_on());
        }
        if let Some(bytes) = bytes {
            if let Some((folder, _)) = at.rsplit_once('/') {
                self.root.create_dir(folder).map_err(unwritten)?;
            }
            // Asked again once the new one is on the disk, which takes a moment: what is written here meanwhile stays.
            let same = || {
                let now = self.root.read(at).ok().map(|now| sha256::hex(&now));
                now.as_deref() == was && (now.is_some() || self.root.is_none(at))
            };
            if !self.together.borrow_mut().write_if(at, bytes, same).map_err(unwritten)? {
                return Err(gone_on());
            }
            self.names.made(at);
        } else if there {
            self.root.remove_file(at).map_err(unwritten)?;
            self.names.gone(at);
        }
        self.seen.borrow_mut().forget(path);
        self.change(path.split('/').next().unwrap_or(path));
        Ok(Put { held: bytes.map(sha256::hex), ..Put::default() })
    }
}

/// `came` with the fields its sender does not know as the first of `from` that has them has each: a field this app writes for the
/// document, whatever it holds, and that is not in it. None where there is no such field, or none has it. An empty
/// field of the settings or a web is not written: the settings' three are told from one cleared by what is beside them
/// (`synced_prefs::MAY_BE_EMPTY`), and a new field of either has a value always.
fn completed(path: &str, came: &[u8], from: Ancestors<'_>) -> Result<Option<Vec<u8>>, SyncError> {
    let read = |bytes: &[u8]| {
        let read = json::parse_strict(&neue_core::kotlin::decode_to_string(bytes));
        read.ok().and_then(|e| e.as_object().cloned())
    };
    let (Some(whole), Some(sent)) = (window::made_alone(path, came)?, read(came)) else { return Ok(None) };
    let mut next = sent.clone();
    while filled(&whole, &whole, next.clone()) != next
        && let Some(was) = from()?
    {
        if let Some(was) = read(&was) {
            next = known_of(path, &whole, &was, next);
        }
    }
    if next == sent {
        return Ok(None);
    }
    let text = json::write(&Element::Object(next)).map_err(|why| SyncError::Fault(why.to_string()))?;
    Ok(Some(text.into_bytes()))
}

/// `sent` with those of `ours` that may be empty and that its sender never knew.
fn with_unknown(mut sent: Object, ours: &Object) -> Object {
    for (key, beside) in synced_prefs::MAY_BE_EMPTY {
        if sent.get(key).is_none()
            && sent.get(beside).is_none()
            && let Some(mine) = ours.get(key)
        {
            sent.put(*key, mine.clone());
        }
    }
    sent
}

/// `sent` with what its sender does not know as `ours` has it. A setting that may be empty is looked at first, while it can still be
/// told from one cleared.
fn known_of(path: &str, whole: &Object, ours: &Object, sent: Object) -> Object {
    let sent = if path == SETTINGS { with_unknown(sent, ours) } else { sent };
    filled(whole, ours, sent)
}

/// `sent`, and in it from `ours` each field that is in `whole`, what this app writes of `sent` alone, and not in `sent`. One taken
/// out of a list or a map by the person is in neither.
fn filled(whole: &Object, ours: &Object, mut sent: Object) -> Object {
    for (key, value) in whole.entries() {
        let Some(mine) = ours.get(key) else { continue };
        let next = match sent.get(key) {
            None => mine.clone(),
            Some(there) => within(value, mine, there.clone()),
        };
        sent.put(key, next);
    }
    sent
}

fn within(whole: &Element, ours: &Element, sent: Element) -> Element {
    match (whole, ours, sent) {
        (Element::Object(whole), Element::Object(ours), Element::Object(sent)) => {
            Element::Object(filled(whole, ours, sent))
        }
        (Element::Array(whole), Element::Array(ours), Element::Array(sent)) if whole.len() == sent.len() => {
            let id = |e: &Element| e.as_object().and_then(|o| o.get("id").or_else(|| o.get("deckId"))).cloned();
            let one = |(whole, sent): (&Element, Element)| {
                let mine = id(&sent).and_then(|was| ours.iter().find(|e| id(e).as_ref() == Some(&was)));
                mine.map_or(sent.clone(), |mine| within(whole, mine, sent))
            };
            Element::Array(whole.iter().zip(sent).map(one).collect())
        }
        (_, _, sent) => sent,
    }
}

/// What became of an item.
enum Routed {
    Put(Put),
    /// This device has no place for it, or does not read it.
    Unread,
}

impl Routed {
    /// An item of no kind known here: kept aside, and nothing to take away.
    fn unless(bytes: Option<&[u8]>) -> Self {
        if bytes.is_some() { Routed::Unread } else { Routed::Put(Put::default()) }
    }
}

const GUIDE_MOVED: &str = "A guide changed while syncing. Your edits are safe. Sync again to include them.";

impl SyncLocal for Items<'_> {
    fn app(&self) -> Option<&str> {
        Some(&self.version)
    }

    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let hashes = |all: &HashMap<String, LocalItem>| all.iter().map(|(p, i)| (p.clone(), i.hash.clone())).collect();
        let mut all = self.everything()?;
        *self.found.borrow_mut() = hashes(&all);
        let ready = self
            .shelf
            .borrow()
            .items()
            .iter()
            .map(|(path, item)| self.may_now(path, item))
            .collect::<Result<Vec<_>, _>>()?;
        // Or this app was brought up to date since: what it knows now of a document it keeps is looked for (B117).
        let newer = self.shelf.borrow().items().iter().any(|(_, item)| !item.unread && item.by != self.version);
        if newer || ready.contains(&true) {
            self.unshelve(&all)?;
            all = self.everything()?;
            *self.found.borrow_mut() = hashes(&all);
        }
        // What came whole stands for what this device made of it, until that is changed here, and goes on with the change; and what it could make nothing of
        // stands until it can.
        let aside = self.shelf.borrow();
        let mut waiting = 0;
        for (path, item) in aside.items() {
            waiting += usize::from(item.unread && all.get(path).is_some_and(|here| here.hash != item.held));
            if item.unread || all.get(path).is_some_and(|here| here.hash == item.held) {
                all.insert(path.clone(), aside.item(item));
            } else if let Some(here) = all.get_mut(path)
                && let Some(bytes) = self.carried(path, item, &(here.bytes)()?, true)?
            {
                *here = LocalItem::of(bytes, here.at);
            }
        }
        self.waiting.set(waiting);
        Ok(all)
    }

    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        self.set(path, bytes)
    }

    fn is(&self, path: &str, bytes: &[u8]) -> Option<bool> {
        kinds::is(path, bytes)
    }

    fn has_fields(&self, path: &str) -> bool {
        [SETTINGS, PREP].contains(&path) || path.starts_with(WEBS)
    }

    fn sent(&self, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let on = self.shelf.borrow().items().iter().any(|(at, item)| at == path && !item.unread);
        let Some(ours) = self.ours(path)?.filter(|_| on) else { return Ok(()) };
        let held = sha256::hex(ours.as_bytes());
        if held == sha256::hex(bytes) {
            self.shelf.borrow_mut().take_off(path);
            return Ok(());
        }
        self.keep(path, bytes, Some(&ours), held, false)
    }

    fn own(&self, path: &str, bytes: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        // What this app cannot read waits as it came: nothing is said over it.
        if self.unread(path) { Ok(None) } else { self.known(path, bytes) }
    }

    fn completed(&self, path: &str, bytes: &[u8], ancestors: Ancestors<'_>) -> Result<Option<Vec<u8>>, SyncError> {
        completed(path, bytes, ancestors)
    }

    fn apply_whole(&self, path: &str, bytes: &[u8], whole: &[u8]) -> Result<(), SyncError> {
        self.set_as(path, Some(bytes), Some(whole))
    }

    fn apply_guide(&self, path: &str, bytes: Option<&[u8]>, expected: Option<&str>) -> Result<(), SyncError> {
        let at = place(path, self.window.windows()).ok_or_else(|| SyncError::Fault(format!("{path} is no guide's")))?;
        self.books.with(|| self.file(path, &at, bytes, expected, GUIDE_MOVED))?;
        self.change("guides");
        Ok(())
    }

    fn sync_guide_art(
        &self,
        store: &dyn SyncStore,
        agreed: &HashOrdered<Version>,
        known: Option<&HashSet<String>>,
    ) -> Result<(), SyncError> {
        let art = art::carry(&self.root, store, agreed, known, |path| {
            paths::guide_deck(path).and_then(|_| place(path, self.window.windows()))
        });
        if art.received > 0 {
            self.change("ai");
            self.change("guides");
        }
        self.art.set(art);
        Ok(())
    }

    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        memory::publishes(&self.root, at)
    }

    fn published(&self, at: i64) -> bool {
        memory::published(&self.lists.borrow(), at)
    }

    fn took(&self, path: &str, version: &Version) {
        // What this device made something else of is not here as it came, and only the shelf, written at the end, knows of it.
        let whole = !self.shelf.borrow().items().iter().any(|(on, _)| on == path);
        let whole = whole && !(version.deleted && self.passed.borrow().contains(path));
        if whole && self.agrees.borrow().is_some() {
            self.told.borrow_mut().push((path.to_string(), version.clone()));
        }
    }

    fn coming(&self, files: Vec<(String, Vec<u8>)>) -> Vec<String> {
        let here = self.place_decks(&files);
        // Only what has a place here, with nothing in its way; the rest is looked at as its turn comes.
        let files = files.into_iter().filter_map(|(path, bytes)| {
            let at = place(&path, self.window.windows())?;
            let free = matches!(self.root.no_place(&at, false), Ok(false));
            let free = free && matches!(self.names.other(&self.root, &at, false), Ok(false));
            free.then(|| (talk_of(&path).map(str::to_string), at, bytes))
        });
        let (talks, mut files): (Vec<_>, Vec<(String, Vec<u8>)>) =
            files.map(|(talk, at, bytes)| (talk, (at, bytes))).unzip();
        let talks: Vec<String> = talks.into_iter().flatten().collect();
        if !talks.is_empty() {
            // One that could not be marked is asked for again as its turn comes, which says why.
            let _ = self.arrive(&talks);
        }
        let files = files.iter_mut().map(|(at, bytes)| (at.as_str(), std::mem::take(bytes)));
        self.together.borrow_mut().ahead(files);
        here
    }

    fn settle(&self) {
        self.together.borrow_mut().settle();
        let told = self.told.take();
        if let Some(over) = self.agrees.borrow().as_ref().filter(|_| !told.is_empty()) {
            // Every test of a sync asks it: a power cut in between would have it said here, and gone.
            debug_assert!(!self.together.borrow().owes(), "written down before its folder was waited for");
            memory::took(&self.root, over, told);
        }
    }

    fn undone(&self, items: &Map<String, Version>, snapshot: &HashMap<String, LocalItem>) -> Map<String, Version> {
        let mut stands = taken::stands(items, &self.undone.borrow(), snapshot);
        // Told as deleted, it would go on every device that takes the name.
        stands.0.retain(|(path, version)| version.deleted || snapshot.contains_key(path) || !stays(path));
        stands
    }

    fn deletes(&self, path: &str, version: &Version, was: Option<Was>) -> Result<(), SyncError> {
        // One that waits unread is on the shelf until the sync ends: said to be gone, it would go out again as made here.
        if self.unread(path) {
            self.passed.borrow_mut().insert(path.to_string());
            return Ok(());
        }
        // The last line on a thing is what stands: one that came before it is written down first.
        let came = self.told.borrow().iter().any(|(on, _)| on == path);
        if came {
            self.settle();
        }
        self.agrees.borrow().as_ref().map_or(Ok(()), |over| memory::deletes(&self.root, over, (path, version), was))
    }

    fn keep_copy(&self, path: &str, bytes: &[u8], from: &str) -> Result<bool, SyncError> {
        let Some(of) = synced_deck::id_of(path) else { return Ok(false) };
        let Some(deck) = window::deck_of(bytes) else { return Ok(false) };
        let made = self.window.copy(deck, from, of)?;
        self.copied.replace(made.map(|(id, text)| (synced_deck::path(&id), text.into_bytes())));
        self.change("decks");
        Ok(true)
    }

    fn copied(&self) -> Option<(String, Vec<u8>)> {
        self.copied.take()
    }

    fn gave_way(
        &self,
        path: &str,
        base: Option<&[u8]>,
        [mine, theirs]: [&[u8]; 2],
        made: &[u8],
        [here, there]: [&str; 2],
    ) -> Result<(), SyncError> {
        if path != SETTINGS && path != PREP {
            return Ok(());
        }
        let read = |bytes: &[u8]| {
            let read = json::parse_strict(&neue_core::kotlin::decode_to_string(bytes));
            read.ok().and_then(|e| e.as_object().cloned())
        };
        let (Some(own), Some(theirs), Some(made)) = (read(mine), read(theirs), read(made)) else { return Ok(()) };
        let Some(base) = base else {
            let fresh = window::made_alone(path, b"{}")?.unwrap_or_default();
            let fields = gave_way::at_first(&fresh, &own, &made);
            if !fields.is_empty() && self.keep_aside(path, mine, here)? {
                let mut before = self.before.borrow_mut();
                before.0.push(path.to_string());
                before.1.extend(fields);
            }
            return Ok(());
        };
        let Some(base) = read(base) else { return Ok(()) };
        for one in gave_way::found(&base, &own, &theirs, &made) {
            let of = if one.mine { here } else { there };
            // No day in it: a sync that ended early and comes here again writes the same file.
            let mut whole = Object::default();
            whole.put("from", Element::string(of));
            whole.put(&one.field, one.value.clone());
            let plain: String =
                one.name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(40).collect();
            let at = format!("prefs/{} {}.json", one.field, plain.trim_ascii());
            if self.keep_aside(&at, json::to_text(&Element::Object(whole)).as_bytes(), of)? {
                let GaveWay { field, name, mine, also, without, .. } = one;
                self.gave_way.borrow_mut().push(SaidOf { field, name, device: there.to_string(), mine, also, without });
            }
        }
        Ok(())
    }

    fn keep_aside(&self, path: &str, bytes: &[u8], from: &str) -> Result<bool, SyncError> {
        // A letter to one device, a picture or a sound is nothing to read beside another.
        let text = std::str::from_utf8(bytes).is_ok_and(|text| !text.contains('\0'));
        if !text || path.starts_with("ai/mail/") || paths::safe(path).is_none() {
            return Ok(false);
        }
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let (stem, end) = name.rsplit_once('.').unwrap_or((name, "txt"));
        let from: String =
            from.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
        let unwritten = |why: neue_profile::Refusal| SyncError::Said(format!("A file could not be saved here: {why}"));
        let folder = format!("{ASIDE}/{folder}");
        self.root.create_dir(&folder).map_err(unwritten)?;
        let at = format!("{folder}/{stem} (from {from}) {}.{end}", &sha256::hex(bytes)[..8]);
        self.root.write(&at, bytes).map_err(unwritten)?;
        Ok(true)
    }
}
