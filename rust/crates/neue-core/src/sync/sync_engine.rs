//! `core/sync/SyncEngine.kt`: one sync. Every device's manifest is read, each item decided ([`sync_plan`]), contents sent
//! before the manifest that names them, what others changed taken in, this device's manifest written, and what was agreed
//! handed back to be remembered. One that ends early agrees nothing: the next does it again, and finds the contents
//! already sent.
//!
//! Parity lane: `sync-engine`.
#![allow(clippy::case_sensitive_file_extension_comparisons)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::guide_history;
use super::guide_merge;
use super::hash_order::HashOrdered;
use super::json_merge;
use super::lineage::{self, Judge, Key, Lines, Side};
use super::sha256;
use super::sync::{
    BLOBS, ConflictRule, DEVICES, FORMAT, GUIDE_CHANGED, GUIDE_RECOVERY, LocalItem, Manifest, Runs, SyncError,
    SyncLocal, SyncReport, SyncState, SyncStore, Version, decode, encode,
};
use super::sync_merges;
use super::sync_plan::{self, LocalMeta, Step};
use super::taken::Was;
use crate::ai::lint;
use crate::ai::memory::{ai_memory, remembered};
use crate::ai::web::one_line;
use crate::backup::paths::guide_deck;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::Map;

/// `ManifestCache`: the manifests read in earlier syncs with one store, each with the stamp it was read under. One with no
/// stamp is never kept.
#[derive(Debug, Clone, Default)]
pub struct ManifestCache {
    known: HashMap<String, (String, Manifest)>,
    /// When a sync last looked whether the place still has every file it should.
    looked: Option<i64>,
    /// What this device's own list held when it did not read.
    cut: Option<String>,
}

/// How long a sync goes by the last look.
const LOOKS_MS: i64 = 3_600_000;

impl ManifestCache {
    /// `get(name, stamp)`: the manifest `name` held when its stamp was `stamp`.
    #[must_use]
    pub fn get(&self, name: &str, stamp: Option<&str>) -> Option<&Manifest> {
        let stamp = stamp?;
        self.known.get(name).filter(|(s, _)| s == stamp).map(|(_, m)| m)
    }

    /// `looksNow(now)`: a list of thousands of files is not asked for at every look, but as the app starts and once an hour.
    fn looks_now(&self, now: i64) -> bool {
        self.looked.is_none_or(|at| !(0..LOOKS_MS).contains(&now.wrapping_sub(at)))
    }

    /// `cutBefore(bytes)`: whether this device's own list, which holds `bytes` and does not read, was found so by the sync before.
    fn cut_before(&mut self, bytes: &[u8]) -> bool {
        let sum = sha256::hex(bytes);
        self.cut.replace(sum.clone()) == Some(sum)
    }

    /// `lookAgain()`: the next sync looks, since the person asked for it.
    pub fn look_again(&mut self) {
        self.looked = None;
    }

    /// `tookElsewhere(device, path, content)`: whether another device had `path` as `content` when its list was last read.
    #[must_use]
    pub fn took_elsewhere(&self, device: &str, path: &str, content: &str) -> bool {
        let own = format!("{device}.json");
        let has = |m: &Manifest| m.items.0.iter().any(|(at, v)| at == path && v.content() == Some(content));
        self.known.iter().any(|(name, (_, m))| *name != own && has(m))
    }

    /// `put(name, stamp, manifest)`. The very list held under another stamp is an older copy, handed out just after the new one was
    /// named: it is asked for again (B1163).
    pub fn put(&mut self, name: &str, stamp: Option<&str>, manifest: Manifest) {
        if self.known.get(name).is_some_and(|(was, held)| stamp.is_some_and(|s| s != was) && *held == manifest) {
            return;
        }
        match stamp {
            Some(stamp) => self.known.insert(name.to_string(), (stamp.to_string(), manifest)),
            None => self.known.remove(name),
        };
    }
}

/// `SyncEngine`: a store, this device's side, and who it is.
pub struct SyncEngine<'a> {
    /// Where the devices meet.
    pub store: &'a dyn SyncStore,
    /// This device's side.
    pub local: &'a dyn SyncLocal,
    /// This device's id.
    pub device: &'a str,
    /// What the person calls it.
    pub device_name: &'a str,
    /// The time, in milliseconds.
    pub clock: &'a dyn Fn() -> i64,
}

/// The hash of no bytes at all.
const NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// Which side's file has nothing in it, where the other's has something.
enum Hollow {
    Here,
    There,
}

/// Whether `notes` have words above their entries.
fn headed(notes: &[u8]) -> bool {
    ai_memory::parse(&String::from_utf8_lossy(notes)).preamble.iter().any(|line| !kotlin::is_blank(line))
}

impl SyncEngine<'_> {
    /// A file with nothing in it where the other side has something was cut off as it was written, and is no word that all of it was
    /// taken out (B1265). But the app leaves a heading above Ai's notes: a file that had none is empty once its last line is taken out.
    fn hollow(&self, path: &str, item: &LocalItem, there: Option<&Version>) -> Option<Hollow> {
        let there = there.and_then(Version::content).filter(|hash| *hash != item.hash && sync_plan::judged(path))?;
        let mine = (item.bytes)().ok()?;
        let empty = mine.iter().all(|byte| *byte == 0);
        if !empty && there != NOTHING {
            return None;
        }
        let noughts = empty && !mine.is_empty();
        let whole = noughts
            || self.local.rule(path) != ConflictRule::Entries
            || if empty {
                self.store.read(&format!("{BLOBS}/{there}")).ok().flatten().is_some_and(|notes| headed(&notes))
            } else {
                headed(&mine)
            };
        whole.then_some(if empty { Hollow::Here } else { Hollow::There })
    }

    /// `run(state)`: one sync from what was last agreed, `known` the manifests read before; what is agreed now, and what
    /// was done.
    ///
    /// # Errors
    ///
    /// The store or this device's files failed, or hold something that cannot be trusted. Nothing is agreed.
    pub fn run(
        &self,
        state: &SyncState,
        mut known: Option<&mut ManifestCache>,
    ) -> Result<(SyncState, SyncReport), SyncError> {
        let (manifests, rewritten) = self.manifests(state, known.as_deref_mut())?;
        // A folder's own program may leave an older copy of a list beside it.
        let mine = manifests.iter().rev().filter(|m| m.device == self.device).max_by_key(|m| m.at);
        let snapshot = self.local.snapshot()?;
        let mut metas: HashMap<String, LocalMeta> =
            snapshot.iter().map(|(p, i)| (p.clone(), LocalMeta { hash: i.hash.clone(), at: i.at })).collect();
        let agreed = self.local.undone(&state.items, &snapshot);
        let base = guide_history::resume(&agreed, mine.filter(|m| self.local.published(m.at)), &metas);
        // What this device agreed and its own list lacks was cut off it: it is what it was, not gone from the place, nor new.
        let mut remote = match mine.map(|mine| lacks(mine, &base)).filter(|lacks| !lacks.0.is_empty()) {
            Some(lacks) => {
                let mut all = manifests.clone();
                let device = self.device.to_string();
                all.push(Manifest {
                    device,
                    name: String::new(),
                    at: 0,
                    items: lacks,
                    format: FORMAT,
                    app: None,
                    lines: None,
                });
                guide_history::peers(&all, &base, self.device)
            }
            None => guide_history::peers(&manifests, &base, self.device),
        };
        let app = self.local.app();
        // An app of before would be told by one that goes by lines what it cannot know, and undo it.
        let older = if app.is_some() { without_lines(&manifests, self.device) } else { Vec::new() };
        let lines = app.is_some() && older.is_empty() && manifests.iter().any(|m| m.device != self.device);
        if lines {
            guide_history::own_first(&manifests, &base, self.device, &mut remote);
        }
        let base_by: HashMap<String, Version> = base.0.iter().cloned().collect();
        // One here is as if it were not, and the other's comes; one there is as if it were not, and this one goes.
        let (mut planned, mut others) = (base_by.clone(), remote.clone());
        for (path, item) in &snapshot {
            match self.hollow(path, item, remote.get(path)) {
                Some(Hollow::Here) => {
                    metas.remove(path);
                    planned.remove(path);
                }
                Some(Hollow::There) => drop(others.remove(path)),
                None => {}
            }
        }
        let steps = sync_plan::plan(&planned, &metas, &others, self.device, lines);
        let told = if app.is_some() { told(&manifests) } else { HashMap::new() };
        let mut pass = Pass {
            engine: self,
            names: manifests.iter().map(|m| (m.device.as_str(), m.called())).collect(),
            manifests: &manifests,
            lines,
            told,
            snapshot,
            base: base_by,
            remote,
            listed: None,
            lengths: HashMap::new(),
            read: RefCell::default(),
            agreed: HashOrdered::of(base.0),
            report: SyncReport { older, ..SyncReport::default() },
        };
        // Where its own list is not what it left there, the place may be an older one of itself, and hold less than that names.
        let rolled_back = rewritten || mine.is_some_and(|m| !same(&m.items, &pass.agreed));
        if rolled_back || known.as_ref().is_none_or(|known| known.looks_now((self.clock)())) {
            pass.send_missing()?;
            if let Some(known) = known {
                known.looked = Some((self.clock)());
            }
        }
        pass.all(steps)?;
        pass.mend()?;
        self.local.sync_guide_art(self.store, &pass.agreed, pass.listed.as_ref())?;
        self.local.settle();
        let now = (self.clock)();
        let agreed: Vec<(&str, &Version)> = pass.agreed.entries();
        let items = Map(agreed.iter().map(|(p, v)| ((*p).to_string(), (*v).clone())).collect());
        let said = |m: &Manifest| m.name == self.device_name && m.app.as_deref() == app && m.lines == app.map(|_| true);
        if mine.is_none_or(|m| !said(m) || !same(&m.items, &pass.agreed)) {
            let manifest = Manifest {
                device: self.device.to_string(),
                name: self.device_name.to_string(),
                at: now,
                items: items.clone(),
                format: FORMAT,
                app: app.map(str::to_string),
                lines: app.map(|_| true),
            };
            pass.report.sent += pass.late(mine);
            let list = encode(&manifest)?;
            self.store.settle();
            self.local.publishes(manifest.at)?;
            self.store.write(&format!("{DEVICES}/{}.json", self.device), list.as_bytes())?;
        }
        let others: Vec<&Manifest> = manifests.iter().filter(|m| m.device != self.device).collect();
        let mut report = std::mem::take(&mut pass.report);
        report.at = now;
        report.devices = others.iter().map(|m| m.called().to_string()).collect();
        report.runs = runs(&others);
        report.guide_peers = guide_peers(&pass.agreed, &others);
        report.presentation_peers = presentation_peers(&pass.agreed, &others);
        report.peer_names = peer_names(&others);
        Ok((SyncState { device: self.device.to_string(), items, last_sync: now }, report))
    }

    /// Every device's manifest, those whose stamp has not moved from what was read before; and whether this device's own was cut off,
    /// and so is what it agreed last.
    fn manifests(
        &self,
        state: &SyncState,
        mut known: Option<&mut ManifestCache>,
    ) -> Result<(Vec<Manifest>, bool), SyncError> {
        let stamps = if known.is_some() { self.store.stamps(DEVICES)? } else { None };
        let mut out = Vec::new();
        let mut rewritten = false;
        let mut names = self.store.list(DEVICES)?;
        names.retain(|n| n.ends_with(".json"));
        // This device's own first: another's that stops the sync may wait for it.
        let own = |name: &str| name.strip_suffix(".json") == Some(self.device);
        names.sort_by_key(|name| !own(name));
        for name in names {
            if name.contains(['/', '\\']) {
                return Err(SyncError::said("Invalid device filename. Check the sync folder."));
            }
            let stamp = stamps.as_ref().and_then(|s| s.get(&name)).map(String::as_str);
            if let Some(held) = known.as_deref().and_then(|k| k.get(&name, stamp)) {
                out.push(held.clone());
                continue;
            }
            let bytes = self.store.read(&format!("{DEVICES}/{name}"))?;
            let read =
                bytes.as_ref().and_then(|b| std::str::from_utf8(b).ok()).and_then(|t| decode::<Manifest>(t).ok());
            // Cut off as it was written: nobody else writes it, so what it said last is written anew (B1161).
            if own(&name) && !read.as_ref().is_some_and(whole) && !bytes.as_deref().is_some_and(newer) {
                // Not at the first look, which an answer cut short on its way may have spoiled: the list may name what nobody else does.
                if known.as_deref_mut().is_some_and(|known| !known.cut_before(bytes.as_deref().unwrap_or_default())) {
                    return Err(SyncError::said(OWN_CUT));
                }
                out.push(self.list_again(state)?);
                rewritten = true;
                continue;
            }
            let bytes = bytes.ok_or_else(|| SyncError::said("A device list changed during sync. Try again."))?;
            // Before anything else is asked of it: a later version may write what this one cannot even read.
            if let Some(said) = later(&bytes, own(&name)) {
                return Err(SyncError::Said(said));
            }
            let m = read.ok_or_else(|| SyncError::Said(unread(&name, &bytes)))?;
            if !whole(&m) {
                return Err(SyncError::said(format!(
                    "Invalid or unsupported device list in devices/{name}. Check the other device and sync again."
                )));
            }
            if let Some(known) = known.as_deref_mut() {
                known.put(&name, stamp, m.clone());
            }
            out.push(m);
        }
        Ok((out, rewritten))
    }

    /// This device's list as it agreed it last, put into the store again; where it agreed nothing, what is left of the list stays
    /// till the end.
    fn list_again(&self, state: &SyncState) -> Result<Manifest, SyncError> {
        let list = Manifest {
            device: self.device.to_string(),
            name: self.device_name.to_string(),
            at: state.last_sync,
            items: state.items.clone(),
            format: FORMAT,
            app: self.local.app().map(str::to_string),
            lines: self.local.app().map(|_| true),
        };
        if !state.items.0.is_empty() {
            self.store.write(&format!("{DEVICES}/{}.json", self.device), encode(&list)?.as_bytes())?;
        }
        Ok(list)
    }
}

/// Said of this device's own list the first time it does not read.
const OWN_CUT: &str = "This device's own list did not arrive whole from where you sync, so nothing was synced. It is read again at the next sync.";

/// What of `agreed` a list does not name.
fn lacks(list: &Manifest, agreed: &Map<String, Version>) -> Map<String, Version> {
    let named: HashSet<&str> = list.items.0.iter().map(|(path, _)| path.as_str()).collect();
    Map(agreed.0.iter().filter(|(path, _)| !named.contains(path.as_str())).cloned().collect())
}

/// Whether a list is one this app understands, with nothing in it that no device writes.
fn whole(m: &Manifest) -> bool {
    let bad = |v: &Version| v.at == i64::MAX || if v.deleted { !v.hash.is_empty() } else { !valid_hash(&v.hash) };
    m.format == FORMAT && !kotlin::is_blank(&m.device) && !m.items.0.iter().any(|(_, v)| bad(v))
}

/// The list in a later version's format that `bytes` are, which only that version may write over; none where they are no list, or one of ours.
fn of_later(bytes: &[u8]) -> Option<Object> {
    let Ok(Element::Object(list)) = json::parse_strict(std::str::from_utf8(bytes).ok()?) else { return None };
    let format = list.get("format").and_then(Element::content)?.parse::<i64>().ok()?;
    (format > i64::from(FORMAT)).then_some(list)
}

/// The same, asked alone.
fn newer(bytes: &[u8]) -> bool {
    of_later(bytes).is_some()
}

/// What is said where a list is in a later version's format: this device is the one to bring up to date, and not the one it names (B1835).
/// `own`, it is this device's, whose app was newer before.
fn later(bytes: &[u8], own: bool) -> Option<String> {
    let whose = |list: &Object| list.get("device").and_then(Element::content).is_some_and(|d| !kotlin::is_blank(d));
    let list = of_later(bytes).filter(whose)?;
    if own {
        return Some(
            "This device has synced with a newer Neue before. Update Neue here, then sync again. Nothing was changed."
                .to_string(),
        );
    }
    let name = list.get("name").and_then(Element::content).and_then(called);
    let whose = name.unwrap_or_else(|| "Another device".to_string());
    Some(format!("{whose} has a newer Neue than this device. Update this one, then sync again. Nothing was changed."))
}

/// The most of a device's name that is said.
const NAME_MOST: usize = 60;

/// What a list says its device is called, on one line and quoted; none where that is nothing.
fn called(name: &str) -> Option<String> {
    let name: String =
        one_line::flat(name, NAME_MOST).chars().filter(|c| !matches!(c, '\u{201c}' | '\u{201d}')).collect();
    (!kotlin::is_blank(&name)).then(|| format!("\u{201c}{}\u{201d}", kotlin::trim(&name)))
}

/// What is said of another device's list that does not read: whose it is, where its beginning still says so, and what cures it.
fn unread(name: &str, bytes: &[u8]) -> String {
    let text = kotlin::decode_to_string(bytes);
    let found = Regex::new(r#""name":("(?:[^"\\]|\\.)*")"#, false).find(&text);
    let found = found.and_then(|m| json::parse_strict(m.group(1)).ok());
    let found = found.as_ref().and_then(Element::content).and_then(called);
    let whose = found.map_or_else(|| "a device's list".to_string(), |name| format!("the list of {name}"));
    format!(
        "Could not read devices/{name}, {whose}, so nothing was synced. It may still be on its way: try again in a moment. If it \
         stays so, bring Neue up to date on that device and sync there once more, and the list is written anew. If you no longer \
         have that device, delete that file where you sync."
    )
}

/// Whether a manifest lists what is agreed, in whatever order.
fn same(items: &Map<String, Version>, agreed: &HashOrdered<Version>) -> bool {
    items.0.len() == agreed.entries().len() && items.0.iter().all(|(p, v)| agreed.get(p) == Some(v))
}

/// Which others hold each agreed book with its marks and suggestions.
fn guide_peers(agreed: &HashOrdered<Version>, others: &[&Manifest]) -> Vec<(String, Vec<String>)> {
    let content = |m: &Manifest, path: &str| {
        m.items.0.iter().find(|(p, _)| p == path).and_then(|(_, v)| v.content()).map(str::to_string)
    };
    let mut out = Vec::new();
    for (path, v) in agreed.entries() {
        let Some(prefix) = path.strip_suffix("book.json").filter(|p| p.ends_with('.')) else { continue };
        if v.content().is_none() || guide_deck(path).is_none() {
            continue;
        }
        let files = [path.to_string(), format!("{prefix}notes.json"), format!("{prefix}suggestions.json")];
        let holds =
            |m: &&&Manifest| files.iter().all(|f| content(m, f).as_deref() == agreed.get(f).and_then(Version::content));
        out.push((path.to_string(), others.iter().filter(holds).map(|m| m.called().to_string()).collect()));
    }
    out
}

/// Which others hold each agreed file of a presentation, a device named once.
fn presentation_peers(agreed: &HashOrdered<Version>, others: &[&Manifest]) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for (path, v) in agreed.entries() {
        if v.content().is_none() || !path.starts_with("present/") {
            continue;
        }
        let mut held: Vec<String> = Vec::new();
        for m in others {
            let same = m.items.0.iter().any(|(p, theirs)| p == path && theirs.content() == v.content());
            if same && !held.contains(&m.device) {
                held.push(m.device.clone());
            }
        }
        out.push((path.to_string(), held));
    }
    out
}

/// What each other device runs, by its newest list where a folder's own program left an older one beside it.
fn runs(others: &[&Manifest]) -> Vec<Runs> {
    let newest = |m: &&&Manifest| {
        let all = others.iter().enumerate().filter(|(_, o)| o.device == m.device);
        all.max_by_key(|(i, o)| (o.at, *i)).is_some_and(|(_, o)| std::ptr::eq(*o, **m))
    };
    let named = |m: &&Manifest| Runs { name: m.called().to_string(), app: m.app.clone(), at: m.at };
    others.iter().filter(newest).map(named).collect()
}

/// The names of the devices but `me` whose newest list says nothing of lines. An older copy of one may lie beside it, left there by a
/// folder's own program.
fn without_lines(manifests: &[Manifest], me: &str) -> Vec<String> {
    let mut newest: Vec<&Manifest> = Vec::new();
    for m in manifests.iter().filter(|m| m.device != me) {
        match newest.iter_mut().find(|held| held.device == m.device) {
            Some(held) if held.at < m.at => *held = m,
            Some(_) => {}
            None => newest.push(m),
        }
    }
    newest.iter().filter(|m| m.lines != Some(true)).map(|m| m.called().to_string()).collect()
}

/// Each other device's name by its id, the last of two that say they are one.
fn peer_names(others: &[&Manifest]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for m in others {
        match out.iter_mut().find(|(id, _)| *id == m.device) {
            Some(held) => held.1 = m.called().to_string(),
            None => out.push((m.device.clone(), m.called().to_string())),
        }
    }
    out
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'a'..=b'f' | b'0'..=b'9'))
}

/// What a version was made of, the newest first.
fn line(v: &Version) -> Vec<String> {
    v.guide.iter().flat_map(|g| g.bases.clone()).collect()
}

/// One side of two edits: its bytes, the versions they are made of, and when they were changed here since.
type Edit<'a> = (&'a [u8], Vec<Key>, Option<i64>);

/// What the lists say of each file.
fn told(manifests: &[Manifest]) -> HashMap<&str, Vec<&Version>> {
    let mut out: HashMap<&str, Vec<&Version>> = HashMap::new();
    for (path, v) in manifests.iter().flat_map(|m| &m.items.0) {
        out.entry(path.as_str()).or_default().push(v);
    }
    out
}

/// So many steps are looked at ahead: their files are held in memory.
const AHEAD: usize = 32;

/// And no more bytes of them, each way: what is larger goes by itself, as its step comes.
const AHEAD_BYTES: usize = 16 * 1024 * 1024;

/// One sync under way.
struct Pass<'a> {
    engine: &'a SyncEngine<'a>,
    /// Each device's name, by its id.
    names: HashMap<&'a str, &'a str>,
    /// Whether every device goes by the lines of versions. Where one does not, everything is done as that one does it.
    lines: bool,
    /// What each device said it has, as this sync found it.
    manifests: &'a [Manifest],
    /// Each file's version in every list, where this app writes lines.
    told: HashMap<&'a str, Vec<&'a Version>>,
    snapshot: HashMap<String, LocalItem>,
    base: HashMap<String, Version>,
    remote: HashMap<String, Version>,
    /// The contents the store holds, listed once and only when one is about to be sent.
    listed: Option<HashSet<String>>,
    /// How long each of them is, where the store says.
    lengths: HashMap<String, i64>,
    /// What was read ahead of its step, by its hash: a folder here may be a share, which is not asked twice.
    read: RefCell<HashMap<String, Vec<u8>>>,
    agreed: HashOrdered<Version>,
    report: SyncReport,
}

impl Pass<'_> {
    fn now(&self) -> i64 {
        (self.engine.clock)()
    }

    fn holds(&mut self, hash: &str) -> Result<bool, SyncError> {
        if self.listed.is_none() {
            self.listed = Some(self.engine.store.list(BLOBS)?.into_iter().collect());
            self.lengths = self.engine.store.lengths(BLOBS).unwrap_or_default();
        }
        Ok(self.listed.as_ref().is_some_and(|l| l.contains(hash)))
    }

    /// This device's version of an item. A clock behind another writer's must not undo an edit, or bring back what was
    /// deleted, on the next sync: it is always later than what it follows, and so than any time this device has said before that a list knows of.
    fn version(&self, path: &str, hash: &str, at: i64, deleted: bool) -> Result<Version, SyncError> {
        let (previous, peer) = (self.base.get(path), self.remote.get(path));
        let parent = previous.map_or(0, |v| v.at).max(peer.map_or(0, |v| v.at));
        if parent >= i64::MAX - 1 || at == i64::MAX {
            return Err(SyncError::said("A sync timestamp is invalid. Check the device clocks."));
        }
        let mut guide = guide_history::of(path, &[previous, peer]);
        let device = self.engine.device.to_string();
        let at = at.max(parent + 1);
        let mut version = Version { hash: hash.to_string(), at, device, deleted, guide: None };
        // Beside an app of before too, which passes over it: all of it is there on the day the last device can read it.
        if self.engine.local.app().is_some() && lineage::keeps(path) {
            let mut lines = Lines::of(self.known(path));
            let own = lineage::key(&version);
            let made = previous.into_iter().chain(peer).map(lineage::key).collect();
            lines.put(own.clone(), guide_history::name(path, &version).unwrap_or_default(), made);
            let stood = self.known(path).map(lineage::key).collect();
            guide.line = Some(lines.line(&own, &stood));
        }
        version.guide = Some(guide);
        Ok(version)
    }

    /// Every version of `path` that is told of: what this device agreed, what comes, and what each list says.
    fn known(&self, path: &str) -> impl Iterator<Item = &Version> {
        let listed = self.told.get(path).into_iter().flatten().copied();
        self.base.get(path).into_iter().chain(self.remote.get(path)).chain(listed)
    }

    /// An item's bytes here, which for a guide must still be those the sync began with.
    fn current(&self, path: &str) -> Result<Vec<u8>, SyncError> {
        let here = self.snapshot.get(path).ok_or_else(|| SyncError::Fault(format!("{path} is not here")))?;
        let bytes = (here.bytes)()?;
        if guide_deck(path).is_some() && sha256::hex(&bytes) != here.hash {
            return Err(SyncError::Moved(GUIDE_CHANGED.into()));
        }
        Ok(bytes)
    }

    /// `bytes`, which stand here for `path`, with the rest this device has of it; none where that is nothing.
    fn whole(&self, path: &str, bytes: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        if self.engine.local.has_fields(path) { self.engine.local.own(path, bytes) } else { Ok(None) }
    }

    /// [`Self::current`] of what is about to go out, or be joined, as this device's word: held whole from here on.
    fn own(&self, path: &str) -> Result<Vec<u8>, SyncError> {
        let bytes = self.current(path)?;
        let Some(whole) = self.whole(path, &bytes)? else { return Ok(bytes) };
        self.install(path, Some(&whole))?;
        Ok(whole)
    }

    fn install(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        if guide_deck(path).is_some() {
            self.engine.local.apply_guide(path, bytes, self.snapshot.get(path).map(|i| i.hash.as_str()))
        } else {
            self.engine.local.apply(path, bytes)
        }
    }

    /// Sends an item's content, unless the store has it, and agrees it as this device's.
    fn send(&mut self, path: &str, bytes: &[u8], at: i64) -> Result<(), SyncError> {
        let hash = sha256::hex(bytes);
        self.put_blob(&hash, bytes)?;
        if self.engine.local.has_fields(path) {
            self.engine.local.sent(path, bytes)?;
        }
        self.report.sent += 1;
        let version = self.version(path, &hash, at, false)?;
        self.agreed.put(path.to_string(), version);
        Ok(())
    }

    /// `bytes`, made of what is here and what came, put here and sent as this device's. They are in the store, and said to be here, before they
    /// are: a sync that ends in between is not taken by the next for one in which this device wrote the other's part itself (B906). `at`, or now.
    fn join(&mut self, path: &str, bytes: &[u8], at: Option<i64>) -> Result<(), SyncError> {
        if !self.lines {
            self.install(path, Some(bytes))?;
            let now = self.now();
            return self.send(path, bytes, now);
        }
        let at = at.unwrap_or_else(|| self.now());
        let hash = sha256::hex(bytes);
        self.put_blob(&hash, bytes)?;
        let version = self.version(path, &hash, at, false)?;
        // What is here as it is to be already has nothing to be undone.
        let was = self.snapshot.get(path).filter(|here| here.hash != hash);
        self.engine.local.deletes(path, &version, was.map(Was::of))?;
        if was.is_some() || !self.snapshot.contains_key(path) {
            self.install(path, Some(bytes))?;
        }
        self.engine.local.took(path, &version);
        self.send(path, bytes, at)
    }

    /// One of its sides does not read here: nothing is made of it, and it is looked at again at every sync. What this device does
    /// not hold is not agreed, or its absence would go out as a deletion.
    fn waits(&mut self, path: &str) {
        self.report.unread.push(path.to_string());
        if !self.snapshot.contains_key(path) {
            self.agreed.remove(path);
        }
    }

    fn put_blob(&mut self, hash: &str, bytes: &[u8]) -> Result<(), SyncError> {
        // One that stands there short was cut off as it was sent: it is sent again.
        let length = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        if !self.holds(hash)? || self.lengths.get(hash).is_some_and(|l| *l != length) {
            self.engine.store.write(&format!("{BLOBS}/{hash}"), bytes)?;
            self.lengths.insert(hash.to_string(), length);
            self.listed.get_or_insert_default().insert(hash.to_string());
        }
        Ok(())
    }

    fn fetch(&self, v: &Version) -> Result<Vec<u8>, SyncError> {
        if !valid_hash(&v.hash) {
            return Err(SyncError::said("A file has an invalid sync identifier. Check the other device."));
        }
        if let Some(bytes) = self.read.borrow_mut().remove(&v.hash) {
            return Ok(bytes);
        }
        let bytes = self.engine.store.read(&format!("{BLOBS}/{}", v.hash))?.ok_or_else(|| {
            SyncError::said(
                "A file another device sent is missing from the store. Sync that device again, then this one.",
            )
        })?;
        if sha256::hex(&bytes) != v.hash {
            return Err(SyncError::said("A file in the store did not arrive whole. Try again in a moment."));
        }
        Ok(bytes)
    }

    /// Keeps a guide's original beside it, here and in the store.
    fn recover(&mut self, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let hash = sha256::hex(bytes);
        let name = path.rsplit('/').next().unwrap_or(path);
        let copy = format!("{GUIDE_RECOVERY}/{name}/{hash}.json");
        if self.report.recoveries.contains(&copy) {
            return Ok(());
        }
        if self.snapshot.get(&copy).is_none_or(|i| i.hash != hash) {
            self.engine.local.apply(&copy, Some(bytes))?;
            // On the disk before what it is a copy of goes: not every disk keeps the order of two files.
            self.engine.local.settle();
        }
        if self.agreed.get(&copy).and_then(Version::content) != Some(&hash) || !self.holds(&hash)? {
            let now = self.now();
            self.send(&copy, bytes, now)?;
        }
        self.report.recoveries.push(copy);
        Ok(())
    }

    /// Whether `theirs` is noughts alone, which some disks leave of a file cut off as it was written, where this device has a good one:
    /// it is as if it were not there, and this one's went.
    fn noughts(&mut self, path: &str, theirs: &[u8]) -> Result<bool, SyncError> {
        let rule = self.engine.local.rule(path);
        let none = |bytes: &[u8]| bytes.iter().all(|byte| *byte == 0);
        if theirs.is_empty() || !sync_plan::judged(path) || rule == ConflictRule::Merge || !none(theirs) {
            return Ok(false);
        }
        let at = self.snapshot.get(path).map(|item| item.at);
        let mine = at.map(|at| self.current(path).map(|mine| (at, mine))).transpose()?;
        let good = mine.filter(|(_, mine)| !none(mine) && sync_merges::reads(path, rule, mine));
        good.map_or(Ok(false), |(at, mine)| self.send(path, &mine, at).map(|()| true))
    }

    fn take(&mut self, path: &str, v: &Version, republish: bool) -> Result<(), SyncError> {
        let bytes = if v.content().is_some() { Some(self.fetch(v)?) } else { None };
        if let Some(theirs) = bytes.as_deref()
            && self.noughts(path, theirs)?
        {
            return Ok(());
        }
        let rule = self.engine.local.rule(path);
        if let Some(theirs) = bytes.as_deref().filter(|b| rule.is_guide() && guide_merge::read(rule, b).is_none()) {
            // A guide that does not read never takes the place of one that does.
            let keep = if self.snapshot.contains_key(path) { Some(self.current(path)?) } else { None };
            let Some(keep) = keep.filter(|k| guide_merge::read(rule, k).is_some()) else {
                self.waits(path);
                return Ok(());
            };
            self.recover(path, theirs)?;
            self.report.conflicts += 1;
            let now = self.now();
            return self.send(path, &keep, now);
        }
        // Decks, webs, settings and Prep are looked at by who holds them.
        let read = |b: &[u8]| {
            let merges = rule == ConflictRule::Merge || sync_merges::reads(path, rule, b);
            if merges { self.engine.local.takes(path, b) } else { Ok(false) }
        };
        if !bytes.as_deref().map_or(Ok(true), read)? {
            self.waits(path);
            return Ok(());
        }
        if bytes.is_none() && guide_deck(path).is_none() {
            // Said before it is done, where what comes is said after: ended in between, it comes back (B907).
            self.engine.local.deletes(path, v, self.snapshot.get(path).map(Was::of))?;
        }
        match bytes.as_deref().map(|came| self.told(path, came, v)).transpose()?.flatten() {
            Some(whole) if self.misread(path, bytes.as_deref().unwrap_or_default(), v, &whole)? => {
                self.report.received += 1;
                return self.say(path, &whole);
            }
            Some(whole) => self.engine.local.apply_whole(path, bytes.as_deref().unwrap_or_default(), &whole)?,
            None => self.install(path, bytes.as_deref())?,
        }
        if bytes.is_some()
            && path.strip_prefix(GUIDE_RECOVERY).is_some_and(|p| p.starts_with('/'))
            && path.ends_with(&format!("/{}.json", v.hash))
        {
            self.report.recoveries.push(path.to_string());
        }
        self.report.received += 1;
        match bytes {
            Some(bytes) if republish => {
                if let Some(whole) = self.whole(path, &bytes)? {
                    return self.say(path, &whole);
                }
                let now = self.now();
                self.send(path, &bytes, now)
            }
            _ => {
                self.agreed.put(path.to_string(), v.clone());
                // A deletion too, now that it is done: what is here again after this was put back (B1285).
                if guide_deck(path).is_none() {
                    self.engine.local.took(path, v);
                }
                Ok(())
            }
        }
    }

    /// What came as `v`, whole: with what its app does not know as its newest ancestor has it; none where nothing is missing (B117).
    fn told(&mut self, path: &str, came: &[u8], v: &Version) -> Result<Option<Vec<u8>>, SyncError> {
        if !self.engine.local.has_fields(path) {
            return Ok(None);
        }
        let ancestors = self.ordered(path, v);
        self.completed(path, came, ancestors)
    }

    /// Whether who knows no more than `v` says of itself would make another thing of what came than `whole`.
    fn misread(&mut self, path: &str, came: &[u8], v: &Version, whole: &[u8]) -> Result<bool, SyncError> {
        let line = line(v);
        Ok(self.ordered(path, v) != line && self.completed(path, came, line)?.is_none_or(|read| read != whole))
    }

    /// `whole` held here, and sent for the others to have it as it is.
    fn say(&mut self, path: &str, whole: &[u8]) -> Result<(), SyncError> {
        self.install(path, Some(whole))?;
        let now = self.now();
        self.send(path, whole, now)
    }

    /// What `v` was made of, the newest first. An app that made one of two names its own before the other's, though that was made of
    /// it: where this device agreed that other one, or a list still has it, it says so itself.
    fn ordered(&self, path: &str, v: &Version) -> Vec<String> {
        let mut out = line(v);
        let Some(history) = &v.guide else { return out };
        let listed = self.manifests.iter().filter_map(|m| m.items.0.iter().find(|(p, _)| p == path).map(|(_, v)| v));
        let mut known: Vec<&Version> =
            self.base.get(path).into_iter().chain(listed).filter(|k| history.includes(k)).collect();
        known.sort_by_key(|k| k.at);
        for k in known {
            let own = guide_history::name(path, k);
            let Some(at) = own.and_then(|own| out.iter().position(|hash| *hash == own)) else { continue };
            let older = line(k);
            if let Some(first) = out[..at].iter().position(|hash| older.contains(hash)) {
                let own = out.remove(at);
                out.insert(first, own);
            }
        }
        out
    }

    /// `came`, with what the app that made it does not know as the first of `ancestors` that has it does (B117).
    fn completed(&mut self, path: &str, came: &[u8], ancestors: Vec<String>) -> Result<Option<Vec<u8>>, SyncError> {
        let local = self.engine.local;
        if !local.has_fields(path) {
            return Ok(None);
        }
        let mut hashes = ancestors.into_iter();
        local.completed(path, came, &mut || {
            for hash in hashes.by_ref() {
                if let Some(was) = self.began(Some(&Version { hash, ..Version::default() }))? {
                    return Ok(Some(was));
                }
            }
            Ok(None)
        })
    }

    /// The version of `path` this device would send its own over, where that has the content agreed and was yet made of what says more:
    /// an app that does not know a thing sends the same before and after another changes it.
    fn untold(&mut self, path: &str) -> Result<Option<Version>, SyncError> {
        let remote =
            self.remote.get(path).filter(|v| v.content().is_some() && self.base.get(path).is_some_and(|b| b != *v));
        let Some(remote) = remote.filter(|_| self.engine.local.has_fields(path)).cloned() else { return Ok(None) };
        let sent = self.fetch(&remote)?;
        Ok(self.told(path, &sent, &remote)?.map(|_| remote))
    }

    /// Every step in its order, some at a time where the store is a folder here. However they end, what came is on the disk and
    /// written down.
    fn all(&mut self, steps: Vec<Step>) -> Result<(), SyncError> {
        let at_once = if self.engine.store.near() { AHEAD } else { 1 };
        let mut steps = steps.into_iter().peekable();
        while steps.peek().is_some() {
            let some: Vec<Step> = steps.by_ref().take(at_once).collect();
            if at_once > 1 {
                self.ahead(&some);
            }
            let done = some.into_iter().try_for_each(|step| self.tried(step));
            self.engine.local.settle();
            self.read.borrow_mut().clear();
            done?;
        }
        Ok(())
    }

    /// How many files go out only now that a sync that ended early had made one: what this device said last, `mine`, does not have them so.
    fn late(&self, mine: Option<&Manifest>) -> i32 {
        if !self.lines {
            return 0;
        }
        let listed: HashMap<&str, &Version> =
            mine.into_iter().flat_map(|m| &m.items.0).map(|(p, v)| (p.as_str(), v)).collect();
        let agreed = self.agreed.entries();
        let late = agreed.iter().filter(|(p, v)| {
            let kept = v.device == self.engine.device && v.content().is_some() && self.base.get(*p) == Some(*v);
            kept && listed.get(p).is_some_and(|said| said != v)
        });
        i32::try_from(late.count()).unwrap_or(i32::MAX)
    }

    /// The files of the next `steps` written ahead, those that only go out and those that only come in. What does not read, or has changed
    /// by the time its step comes, is that step's to meet.
    fn ahead(&mut self, steps: &[Step]) {
        let (mut out, mut into) = (Vec::new(), Vec::new());
        let (mut sent, mut came) = (0, 0);
        let fits = |all: &mut usize, bytes: &[u8]| {
            *all += bytes.len();
            *all <= AHEAD_BYTES
        };
        for step in steps {
            if sent > AHEAD_BYTES || came > AHEAD_BYTES {
                break;
            }
            match step {
                Step::Send { path, .. } if guide_deck(path).is_none() && !self.engine.local.has_fields(path) => {
                    let Some(hash) = self.snapshot.get(path).map(|item| item.hash.clone()) else { continue };
                    if self.holds(&hash).is_ok_and(|held| !held)
                        && let Ok(bytes) = self.current(path)
                        && fits(&mut sent, &bytes)
                    {
                        out.push((format!("{BLOBS}/{}", sha256::hex(&bytes)), bytes));
                    }
                }
                Step::Take { path, version, .. }
                    if guide_deck(path).is_none()
                        && !self.engine.local.has_fields(path)
                        && version.content().is_some() =>
                {
                    let Ok(bytes) = self.fetch(version) else { continue };
                    let rule = self.engine.local.rule(path);
                    if fits(&mut came, &bytes)
                        && (rule == ConflictRule::Merge || sync_merges::reads(path, rule, &bytes))
                    {
                        into.push((path.clone(), bytes.clone()));
                    }
                    self.read.borrow_mut().insert(version.hash.clone(), bytes);
                }
                _ => {}
            }
        }
        if !out.is_empty() {
            self.engine.store.ahead(out);
        }
        if !into.is_empty() {
            let here = self.engine.local.coming(into);
            // Said now, for this sync may end before their turn: changed again where they came from, each would be taken for an edit made
            // here, and a copy of it kept beside the newer one.
            for step in steps {
                if let Step::Take { path, version, republish: false } = step
                    && here.contains(path)
                {
                    self.engine.local.took(path, version);
                }
            }
        }
    }

    /// One step; what changed here meanwhile waits for the next sync, with what was agreed of it as it was, and no other thing with it. The Kotlin app's whole sync ends there, and
    /// so does one of no app's, which the lanes hold to it.
    fn tried(&mut self, step: Step) -> Result<(), SyncError> {
        let path = step.path().to_string();
        match self.step(step) {
            Err(SyncError::Moved(_)) if self.engine.local.app().is_some() => {
                self.report.moved.push(path);
                Ok(())
            }
            done => done,
        }
    }

    fn step(&mut self, step: Step) -> Result<(), SyncError> {
        match step {
            Step::Agree { path, version } => {
                // Made anew with the same content, it may have been made from what says more than its content does.
                if version.content().is_some()
                    && self.engine.local.has_fields(&path)
                    && self.base.get(&path).is_some_and(|b| *b != version)
                {
                    let here = self.current(&path)?;
                    if let Some(whole) = self.told(&path, &here, &version)? {
                        if self.misread(&path, &here, &version, &whole)? {
                            return self.say(&path, &whole);
                        }
                        self.engine.local.apply_whole(&path, &here, &whole)?;
                    }
                }
                self.agreed.put(path, version);
                Ok(())
            }
            Step::Send { path, at, .. } => {
                if let Some(remote) = self.untold(&path)? {
                    let local = LocalMeta { hash: self.snapshot[&path].hash.clone(), at };
                    let base = self.base.get(&path).cloned();
                    return self.conflict(&path, &local, &remote, base.as_ref(), at >= remote.at, false);
                }
                let bytes = self.own(&path)?;
                let rule = self.engine.local.rule(&path);
                if !sync_merges::reads(&path, rule, &bytes) {
                    self.waits(&path);
                    return Ok(());
                }
                self.send(&path, &bytes, at)
            }
            Step::Tombstone { path } => {
                let version = self.version(&path, "", self.now(), true)?;
                self.agreed.put(path, version);
                self.report.sent += 1;
                Ok(())
            }
            Step::Take { path, version, republish } => self.take(&path, &version, republish),
            Step::Conflict { path, local, remote, base, local_wins, apart } => {
                self.conflict(&path, &local, &remote, base.as_ref(), local_wins, apart)
            }
        }
    }

    /// Whether `theirs` of a path changed on both sides reads here. Where the app itself cannot hold it, the change made here is held back
    /// with it, which is said.
    fn reads_there(&mut self, path: &str, rule: ConflictRule, here: bool, theirs: &[u8]) -> Result<bool, SyncError> {
        if !sync_merges::reads(path, rule, theirs) {
            return Ok(false);
        }
        let taken = self.engine.local.takes(path, theirs)?;
        if here && !taken {
            self.report.held.push(path.to_string());
        }
        Ok(taken)
    }

    fn conflict(
        &mut self,
        path: &str,
        local: &LocalMeta,
        remote: &Version,
        base: Option<&Version>,
        local_wins: bool,
        apart: bool,
    ) -> Result<(), SyncError> {
        let mine = self.own(path)?;
        let theirs = self.fetch(remote)?;
        if self.noughts(path, &theirs)? {
            return Ok(());
        }
        let rule = self.engine.local.rule(path);
        let here = sync_merges::reads(path, rule, &mine);
        let there = self.reads_there(path, rule, here, &theirs)?;
        // A guide's other copy is kept beside the one that reads. Of anything else nothing is made.
        if if rule.is_guide() { !here && !there } else { !here || !there } {
            self.waits(path);
            return Ok(());
        }
        self.report.conflicts += 1;
        match rule {
            ConflictRule::GuideBook | ConflictRule::GuideNotes => {
                let ours = self.base.get(path).filter(|_| apart && self.lines).cloned();
                let met = ours.map(|ours| self.met(path, rule, &ours, remote)).transpose()?.flatten();
                let began = match base.filter(|b| b.content().is_some()) {
                    _ if met.is_some() => met,
                    Some(b) if self.holds(&b.hash)? => Some(self.fetch(b)?),
                    _ => None,
                };
                let result = guide_merge::merge(rule, began.as_deref(), &mine, &theirs, local_wins)?;
                if result.recover || (base.and_then(Version::content).is_some() && began.is_none()) {
                    self.recover(path, &mine)?;
                    self.recover(path, &theirs)?;
                }
                if self.lines || result.bytes != mine {
                    self.join(path, &result.bytes, None)?;
                } else {
                    let now = self.now();
                    self.send(path, &mine, now)?;
                }
                self.report.merged += 1;
                Ok(())
            }
            ConflictRule::KeepBoth => {
                if local_wins {
                    let from = self.names.get(remote.device.as_str()).copied().unwrap_or("another device");
                    self.keep(path, &theirs, from)?;
                    self.send(path, &mine, local.at)
                } else {
                    self.keep(path, &mine, self.engine.device_name)?;
                    self.take(path, remote, false)
                }
            }
            ConflictRule::Newer => {
                self.newer(path, (&mine, &theirs), local, remote, local_wins, base.is_some() || apart)
            }
            _ => {
                let began = if apart { self.beginning(path, rule, remote)? } else { self.began(base)? };
                // Where both devices settle the same two, each makes the same of them, whichever side it stands on.
                let turned = apart && !local_wins;
                let whole = self.told(path, &theirs, remote)?.unwrap_or_else(|| theirs.clone());
                // Who does not know a thing did not change it: what both began from has it as the newest they share does, and what
                // was said of it on one side alone since is a change.
                let shared = match self.base.get(path) {
                    Some(ours) => {
                        let ours: Vec<String> = guide_history::name(path, ours).into_iter().chain(line(ours)).collect();
                        let theirs = guide_history::name(path, remote).into_iter().chain(self.ordered(path, remote));
                        theirs.filter(|hash| ours.contains(hash)).collect()
                    }
                    None => Vec::new(),
                };
                let began = match began {
                    Some(began) => Some(self.completed(path, &began, shared)?.unwrap_or(began)),
                    None => None,
                };
                let changed = self.base.get(path).and_then(Version::content) != Some(local.hash.as_str());
                let ours = (
                    mine.as_slice(),
                    self.base.get(path).map(lineage::key).into_iter().collect(),
                    changed.then_some(local.at),
                );
                let other = (whole.as_slice(), vec![lineage::key(remote)], None);
                let (one, other) = if turned { (other, ours) } else { (ours, other) };
                // One that meets the store for the first time takes what is there, whenever it set its own.
                let made = if self.lines && self.base.contains_key(path) {
                    let lines = Lines::of(self.known(path));
                    self.both(rule, &lines, began.as_deref(), &one, &other, local_wins || turned)?
                } else {
                    joined(rule, began.as_deref(), one.0, other.0, local_wins || turned)?
                };
                match made {
                    // One side does not read: the newer stands whole.
                    None => self.newer(path, (&mine, &theirs), local, remote, local_wins, true),
                    // All of what is here is in what came: it is taken, but where that was made without what this device agreed, which says then
                    // that both are in it.
                    Some(result)
                        if (result == theirs || result == whole) && (!self.lines || base == self.base.get(path)) =>
                    {
                        let republish = base != self.base.get(path);
                        self.take(path, remote, republish)
                    }
                    Some(result) => {
                        // As old as the newer of what it is made of, or it would pass for newer than what somebody changed since (B1007).
                        let ours = if changed { local.at } else { self.base.get(path).map_or(0, |v| v.at) };
                        let at = ours.max(remote.at);
                        self.join(path, &result, Some(at))?;
                        self.report.merged += 1;
                        Ok(())
                    }
                }
            }
        }
    }

    fn keep(&mut self, path: &str, bytes: &[u8], from: &str) -> Result<(), SyncError> {
        if self.engine.local.keep_copy(path, bytes, from)? {
            self.report.copies += 1;
            if let Some((copy, bytes)) = self.engine.local.copied() {
                let now = self.now();
                self.send(&copy, &bytes, now)?;
            }
        }
        Ok(())
    }

    /// The newer stands whole, and the other is put aside where both were `made` of the same thing: a device that meets the
    /// store for the first time has nothing to keep.
    fn newer(
        &mut self,
        path: &str,
        (mine, theirs): (&[u8], &[u8]),
        local: &LocalMeta,
        remote: &Version,
        local_wins: bool,
        made: bool,
    ) -> Result<(), SyncError> {
        let (other, from) = if local_wins {
            (theirs, self.names.get(remote.device.as_str()).copied().unwrap_or("another device"))
        } else {
            (mine, self.engine.device_name)
        };
        if made && self.engine.local.keep_aside(path, other, from)? {
            self.report.aside.push(path.to_string());
        }
        if local_wins { self.send(path, mine, local.at) } else { self.take(path, remote, false) }
    }

    /// What two edits that each device published unseen both began from. They may have several ancestors in common, neither of
    /// which holds the other's: what any of them held was in both, so all of them made one is what tells what was taken out.
    fn beginning(&mut self, path: &str, rule: ConflictRule, remote: &Version) -> Result<Option<Vec<u8>>, SyncError> {
        let Some(ours) = self.base.get(path).cloned() else { return Ok(None) };
        let ours = &ours;
        if let Some(both) = self.met(path, rule, ours, remote)? {
            return Ok(Some(both));
        }
        let mut out: Option<Vec<u8>> = None;
        for hash in guide_history::common(path, ours, remote) {
            let Some(older) = self.began(Some(&Version { hash, ..Version::default() }))? else { continue };
            out = Some(match out {
                None => older,
                Some(newer) => joined(rule, None, &newer, &older, true)?.unwrap_or(newer),
            });
        }
        Ok(out)
    }

    /// What two edits truly both began from, by the line of each: the newest both were made of, and where those are several, that no one of
    /// them was made of another, all of them made one as two edits are. None where it is not known, or no longer there.
    fn met(
        &mut self,
        path: &str,
        rule: ConflictRule,
        ours: &Version,
        theirs: &Version,
    ) -> Result<Option<Vec<u8>>, SyncError> {
        if !self.lines || !lineage::keeps(path) {
            return Ok(None);
        }
        let lines = Lines::of(self.known(path));
        let meet = lines.meet(&lines.past(&[lineage::key(ours)]), &lines.past(&[lineage::key(theirs)]));
        self.made_one(rule, &lines, &meet)
    }

    fn made_one(&mut self, rule: ConflictRule, lines: &Lines, of: &[Key]) -> Result<Option<Vec<u8>>, SyncError> {
        let mut out: Option<(Vec<u8>, Vec<Key>)> = None;
        for one in of {
            let hash = lines.content(one).unwrap_or_default().to_string();
            let version = Version { hash, ..Version::default() };
            let Some(bytes) = self.began(Some(&version))? else { return Ok(None) };
            out = Some(match out {
                None => (bytes, vec![one.clone()]),
                Some((before, mut held)) => {
                    // Older than both, so it ends.
                    let meet = lines.meet(&lines.past(&held), &lines.past(std::slice::from_ref(one)));
                    let base = self.made_one(rule, lines, &meet)?;
                    let (ours, theirs) =
                        ((before.as_slice(), held.clone(), None), (bytes.as_slice(), vec![one.clone()], None));
                    let Some(both) = self.both(rule, lines, base.as_deref(), &ours, &theirs, false)? else {
                        return Ok(None);
                    };
                    held.push(one.clone());
                    (both, held)
                }
            });
        }
        Ok(out.map(|(bytes, _)| bytes))
    }

    /// [`joined`], where of a document of settings each value that both changed is held against the other by when it was set.
    fn both(
        &mut self,
        rule: ConflictRule,
        lines: &Lines,
        base: Option<&[u8]>,
        one: &Edit<'_>,
        other: &Edit<'_>,
        one_newer: bool,
    ) -> Result<Option<Vec<u8>>, SyncError> {
        if rule.is_guide() {
            return guide_merge::merge(rule, base, one.0, other.0, one_newer).map(|made| Some(made.bytes));
        }
        if rule != ConflictRule::Merge {
            return joined(rule, base, one.0, other.0, one_newer);
        }
        let read = |bytes: &[u8]| {
            json::parse_strict(&kotlin::decode_to_string(bytes)).ok().filter(|e| e.as_object().is_some())
        };
        let (Some(l), Some(r)) = (read(one.0), read(other.0)) else { return Ok(None) };
        let base = base.and_then(read);
        let side = |holds: &Element, edit: &Edit<'_>| Side { holds: holds.clone(), of: edit.1.clone(), since: edit.2 };
        let (ours, theirs) = (side(&l, one), side(&r, other));
        let device = self.engine.device;
        let (known, failed) = (RefCell::new(HashMap::new()), RefCell::new(None));
        let pass = RefCell::new(self);
        let contents = |hash: &str| -> Option<Rc<Element>> {
            if let Some(held) = known.borrow().get(hash) {
                return Option::clone(held);
            }
            let version = Version { hash: hash.to_string(), ..Version::default() };
            let bytes = pass.borrow_mut().began(Some(&version)).unwrap_or_else(|why| {
                failed.replace(Some(why));
                None
            });
            let held = bytes.as_deref().and_then(read).map(Rc::new);
            known.borrow_mut().insert(hash.to_string(), held.clone());
            held
        };
        let judge = Judge { lines, contents: &contents, me: device };
        let merged = json_merge::three_way_by(
            base.as_ref().and_then(Element::as_object),
            l.as_object().unwrap_or(&Object::default()),
            r.as_object().unwrap_or(&Object::default()),
            one_newer,
            &mut |way| judge.later(&ours, &theirs, way),
            json_merge::DEPTH,
        );
        if let Some(why) = failed.take() {
            return Err(why);
        }
        json::write(&Element::Object(merged))
            .map(|text| Some(text.into_bytes()))
            .map_err(|e| SyncError::Fault(e.to_string()))
    }

    /// What two edits both began from, where the store still has it. An ancestor of what is no guide is told by the first part
    /// of its hash alone.
    fn began(&mut self, base: Option<&Version>) -> Result<Option<Vec<u8>>, SyncError> {
        let Some(hash) = base.and_then(Version::content) else { return Ok(None) };
        if self.holds(hash)? {
            return self.older(hash);
        }
        let whole =
            self.listed.iter().flatten().find(|held| held.starts_with(hash) && hash.len() < held.len()).cloned();
        whole.map_or(Ok(None), |hash| self.older(&hash))
    }

    /// An older content, where the store still has it whole. A store that went away is no word that it is gone: with nothing to begin from, of
    /// two edits the whole of one would be taken for newer.
    fn older(&self, hash: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let bytes = match self.engine.store.read(&format!("{BLOBS}/{hash}")) {
            // Kotlin's takes it for gone (B1475), and the lanes hold one of no app's to that.
            Err(_) if self.engine.local.app().is_none() => None,
            read => read?,
        };
        Ok(bytes.filter(|bytes| sha256::hex(bytes) == hash))
    }

    /// What this device holds as it was agreed, and the place has no longer, put there again under the version it has (B1162): every other
    /// device stops at it, and nobody else may have it. Before anything is taken in, or two devices that each lack one of the
    /// other's would both stop first. What another device deleted or changed since is not sent.
    fn send_missing(&mut self) -> Result<(), SyncError> {
        let stands = |path: &str, v: &Version| {
            let here = self.snapshot.get(path).map(|i| i.hash.as_str());
            v.content().is_some()
                && here == v.content()
                && self.remote.get(path).and_then(Version::content) == v.content()
        };
        let agreed = self.agreed.entries();
        let agreed = agreed.into_iter().filter(|(path, v)| stands(path, v));
        let agreed: Vec<(String, String)> = agreed.map(|(path, v)| (path.to_string(), v.hash.clone())).collect();
        for (path, hash) in agreed {
            if self.holds(&hash)? {
                continue;
            }
            // Changed or gone since it was looked at, it is the next sync's.
            let Some(bytes) = (self.snapshot[&path].bytes)().ok().filter(|b| sha256::hex(b) == hash) else { continue };
            self.put_blob(&hash, &bytes)?;
            self.report.sent += 1;
        }
        Ok(())
    }

    /// A store put back in part can hold a right manifest that names a content it has lost: this device's guides go up again.
    fn mend(&mut self) -> Result<(), SyncError> {
        let agreed: Vec<(String, String)> = self
            .agreed
            .entries()
            .into_iter()
            .filter(|(path, v)| {
                guide_deck(path).is_some()
                    && v.content().is_some()
                    && self.snapshot.get(*path).map(|i| i.hash.as_str()) == v.content()
            })
            .map(|(path, v)| (path.to_string(), v.hash.clone()))
            .collect();
        for (path, hash) in agreed {
            if !self.holds(&hash)? {
                let bytes = match self.current(&path) {
                    Err(SyncError::Moved(_)) if self.engine.local.app().is_some() => continue,
                    here => here?,
                };
                self.put_blob(&hash, &bytes)?;
                self.report.sent += 1;
            }
        }
        Ok(())
    }
}

/// Two copies made one by the item's rule; none when one side does not read, which is never merged into.
///
/// # Errors
///
/// A document that cannot be written.
pub fn joined(
    rule: ConflictRule,
    base: Option<&[u8]>,
    mine: &[u8],
    theirs: &[u8],
    mine_newer: bool,
) -> Result<Option<Vec<u8>>, SyncError> {
    let text = |b: &[u8]| kotlin::decode_to_string(b);
    if rule == ConflictRule::Suggestions {
        return Ok(sync_merges::suggestions(base, mine, theirs)?);
    }
    let (b, m, t) = (base.map(text), text(mine), text(theirs));
    let b = b.as_deref();
    let out = match rule {
        ConflictRule::Entries => Some(sync_merges::entries(b, &m, &t, mine_newer)),
        ConflictRule::Reports => Some(sync_merges::reports(&m, &t)?),
        ConflictRule::Predictions => Some(sync_merges::predictions(b, &m, &t)?),
        ConflictRule::Playbook => sync_merges::playbook(b, &m, &t),
        ConflictRule::Ledger => sync_merges::ledger(b, &m, &t),
        ConflictRule::Rules => lint::rule::merge(b, &m, &t),
        ConflictRule::Schedules => sync_merges::schedules(b, &m, &t)?,
        ConflictRule::BrainMarks => sync_merges::brain_marks(b, &m, &t),
        ConflictRule::BrainArchive => sync_merges::brain_archive(b, &m, &t),
        ConflictRule::Shootout => sync_merges::shootout(b, &m, &t),
        ConflictRule::Questions => sync_merges::questions(&m, &t),
        ConflictRule::Remembered => remembered::joined(&m, &t),
        ConflictRule::Feedback => Some(sync_merges::feedback(&m, &t)),
        ConflictRule::Goals => sync_merges::goals(&m, &t)?,
        _ => settings(b, &m, &t, mine_newer)?,
    };
    Ok(out.map(String::into_bytes))
}

/// `SyncEngine.merge`: a document of settings, key by key.
fn settings(base: Option<&str>, mine: &str, theirs: &str, mine_newer: bool) -> Result<Option<String>, SyncError> {
    let object = |text: &str| -> Option<Object> {
        match json::parse_strict(text) {
            Ok(Element::Object(o)) => Some(o),
            _ => None,
        }
    };
    let (Some(l), Some(r)) = (object(mine), object(theirs)) else { return Ok(None) };
    let merged = json_merge::three_way(base.and_then(object).as_ref(), &l, &r, mine_newer, json_merge::DEPTH);
    json::write(&Element::Object(merged)).map(Some).map_err(|e| SyncError::Fault(e.to_string()))
}
