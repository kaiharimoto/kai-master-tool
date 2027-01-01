//! Devices whose clocks do not agree: `tools/sync-clocks/README.md`. The Kotlin half, `SyncClocksPlay.kt`, makes the same plays.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use new::sync::sha256;

/// The same rolls in both languages.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % sides as u64) as usize
    }
}

type Items = BTreeMap<String, (String, i64)>;

struct Device {
    name: &'static str,
    items: RefCell<Items>,
    store: RefCell<BTreeMap<String, Vec<u8>>>,
    /// When each file of the store was written, in whatever store: a folder's program carries the newer one.
    wrote: RefCell<HashMap<String, u32>>,
    /// The files written in this sync.
    put: RefCell<Vec<String>>,
    aside: RefCell<BTreeSet<String>>,
    /// The copy just made of a deck, which goes out in the same sync as it does from the app's library.
    copy: RefCell<Option<(String, Vec<u8>)>>,
    state: RefCell<new::sync::sync::SyncState>,
    was: RefCell<old::sync::sync::SyncState>,
    /// It runs the engine of before.
    before: Cell<bool>,
    /// The engine of before is the Kotlin app's own ([`by_kotlin`]).
    kotlin: bool,
    /// It is put on, or put back to, the other one at this step.
    turns: Cell<usize>,
    /// How many of the store's requests are answered before it goes away.
    left: Cell<u32>,
    sent: RefCell<Vec<i64>>,
    taken_new: RefCell<Vec<new::sync::taken::Taken>>,
    undone_new: RefCell<Vec<new::sync::taken::Undone>>,
    taken_old: RefCell<Vec<old::sync::taken::Taken>>,
    undone_old: RefCell<Vec<old::sync::taken::Undone>>,
    time: Cell<i64>,
    skew: Cell<i64>,
}

mod with_new { use std::collections::HashMap; use super::{Device, sha256}; use new::sync::sync::{LocalItem, SyncError, SyncLocal, SyncStore, Version}; use new::kotlinx::Map; use new::sync::taken::{self, Taken, Was};
impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.asked_new()?;
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(self.store.borrow().keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.asked_new()?;
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.asked_new()?;
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        self.put.borrow_mut().push(name.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.store.borrow_mut().remove(name);
        Ok(())
    }
}

impl Device {
    fn asked_new(&self) -> Result<(), SyncError> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 0 { Err(SyncError::said("The store went away.")) } else { Ok(()) }
    }
    fn says_new(&self, path: &str, version: &Version, was: Option<Was>) {
        self.taken_new.borrow_mut().push(Taken {
            device: String::new(),
            items: Map(vec![(path.into(), version.clone())]),
            last_sync: self.state.borrow().last_sync,
            was: Map(was.into_iter().map(|was| (path.into(), was)).collect()),
        });
    }
}
impl SyncLocal for Device {
    fn app(&self) -> Option<&str> { Some("1") }
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.sent.borrow_mut().push(at);
        Ok(())
    }
    fn published(&self, at: i64) -> bool {
        self.sent.borrow().contains(&at)
    }
    fn took(&self, path: &str, version: &Version) {
        self.says_new(path, version, None);
    }
    fn deletes(&self, path: &str, version: &Version, was: Option<Was>) -> Result<(), SyncError> {
        self.says_new(path, version, was);
        Ok(())
    }
    fn undone(&self, items: &Map<String, Version>, snapshot: &HashMap<String, LocalItem>) -> Map<String, Version> {
        taken::stands(items, &self.undone_new.borrow(), snapshot)
    }
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let item = |(k, (t, at)): (&String, &(String, i64))| (k.clone(), LocalItem::of(t.clone().into_bytes(), *at));
        Ok(self.items.borrow().iter().map(item).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        match bytes {
            Some(bytes) => {
                let text = String::from_utf8(bytes.to_vec()).expect("words");
                self.items.borrow_mut().insert(path.into(), (text, self.now()));
            }
            None => _ = self.items.borrow_mut().remove(path),
        }
        Ok(())
    }
    fn keep_copy(&self, path: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        let copy = format!("{path}.{}", &sha256::hex(bytes)[..8]);
        let there = self.items.borrow().contains_key(&copy);
        self.apply(&copy, Some(bytes))?;
        self.copy.replace((!there).then(|| (copy, bytes.to_vec())));
        Ok(true)
    }
    fn copied(&self) -> Option<(String, Vec<u8>)> {
        self.copy.take()
    }
    fn keep_aside(&self, _: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        self.aside.borrow_mut().insert(String::from_utf8_lossy(bytes).into());
        Ok(true)
    }
}

}
mod with_old { use std::collections::HashMap; use super::{Device, sha256}; use old::sync::sync::{LocalItem, SyncError, SyncLocal, SyncStore, Version}; use old::kotlinx::Map; use old::sync::taken::{self, Taken, Was};
impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.asked_old()?;
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(self.store.borrow().keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.asked_old()?;
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.asked_old()?;
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        self.put.borrow_mut().push(name.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.store.borrow_mut().remove(name);
        Ok(())
    }
}

impl Device {
    fn asked_old(&self) -> Result<(), SyncError> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 0 { Err(SyncError::said("The store went away.")) } else { Ok(()) }
    }
    fn says_old(&self, path: &str, version: &Version, was: Option<Was>) {
        self.taken_old.borrow_mut().push(Taken {
            device: String::new(),
            items: Map(vec![(path.into(), version.clone())]),
            last_sync: self.was.borrow().last_sync,
            was: Map(was.into_iter().map(|was| (path.into(), was)).collect()),
        });
    }
}
impl SyncLocal for Device {
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.sent.borrow_mut().push(at);
        Ok(())
    }
    fn published(&self, at: i64) -> bool {
        self.sent.borrow().contains(&at)
    }
    fn took(&self, path: &str, version: &Version) {
        self.says_old(path, version, None);
    }
    fn deletes(&self, path: &str, version: &Version, was: Option<Was>) -> Result<(), SyncError> {
        self.says_old(path, version, was);
        Ok(())
    }
    fn undone(&self, items: &Map<String, Version>, snapshot: &HashMap<String, LocalItem>) -> Map<String, Version> {
        taken::stands(items, &self.undone_old.borrow(), snapshot)
    }
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let item = |(k, (t, at)): (&String, &(String, i64))| (k.clone(), LocalItem::of(t.clone().into_bytes(), *at));
        Ok(self.items.borrow().iter().map(item).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        match bytes {
            Some(bytes) => {
                let text = String::from_utf8(bytes.to_vec()).expect("words");
                self.items.borrow_mut().insert(path.into(), (text, self.now()));
            }
            None => _ = self.items.borrow_mut().remove(path),
        }
        Ok(())
    }
    fn keep_copy(&self, path: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        let copy = format!("{path}.{}", &sha256::hex(bytes)[..8]);
        let there = self.items.borrow().contains_key(&copy);
        self.apply(&copy, Some(bytes))?;
        self.copy.replace((!there).then(|| (copy, bytes.to_vec())));
        Ok(true)
    }
    fn copied(&self) -> Option<(String, Vec<u8>)> { self.copy.take() } // mixed.sh takes this line out for an engine that does not ask
    fn keep_aside(&self, _: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        self.aside.borrow_mut().insert(String::from_utf8_lossy(bytes).into());
        Ok(true)
    }
}

}
impl Device {
    fn new(name: &'static str, before: u8) -> Self {
        Self {
            before: Cell::new([b'1', b'2', b'4', b'5'].contains(&before)),
            kotlin: before >= b'4' && before != b'7',
            turns: Cell::new(if before >= b'7' { 2 } else { usize::from([b'2', b'3', b'5', b'6'].contains(&before)) }),
            left: Cell::new(u32::MAX),
            sent: RefCell::default(),
            taken_new: RefCell::default(),
            undone_new: RefCell::default(),
            taken_old: RefCell::default(),
            undone_old: RefCell::default(),
            was: RefCell::new(old::sync::sync::SyncState::new(&name.to_lowercase())),
            name,
            items: RefCell::default(),
            store: RefCell::default(),
            wrote: RefCell::default(),
            put: RefCell::default(),
            aside: RefCell::default(),
            copy: RefCell::default(),
            state: RefCell::new(new::sync::sync::SyncState::new(&name.to_lowercase())),
            time: Cell::new(1_000_000_000_000),
            skew: Cell::new(0),
        }
    }

    fn now(&self) -> i64 {
        self.time.get() + self.skew.get()
    }

    fn texts(&self) -> BTreeMap<String, String> {
        self.items.borrow().iter().map(|(k, (t, _))| (k.clone(), t.clone())).collect()
    }
}

struct Plan {
    name: String,
    skews: [i64; 3],
    jump: i64,
    back: &'static str,
}

fn plans() -> Vec<Plan> {
    const HOUR: i64 = 3_600_000;
    let plan = |name: &str, skews, jump, back| Plan { name: name.into(), skews, jump, back };
    let mut all = vec![plan("agree", [0; 3], 0, "")];
    for (name, by) in [("hour", HOUR), ("day", 24 * HOUR), ("year", 8760 * HOUR)] {
        all.push(plan(&format!("{name} ahead"), [by, 0, 0], 0, ""));
        all.push(plan(&format!("{name} behind"), [-by, 0, 0], 0, ""));
        all.push(plan(&format!("{name} jumps back"), [by, 0, 0], -by, ""));
        all.push(plan(&format!("{name} falls behind"), [0; 3], -by, ""));
        all.push(plan(&format!("{name} jumps ahead"), [0; 3], by, ""));
    }
    all.push(plan("all differ", [8760 * HOUR, -24 * HOUR, HOUR], 0, ""));
    // Put back to an older copy of itself: what it holds alone, or with what it had agreed then; or, as the app does where its library
    // is put back alone, with nothing agreed (`neue-pages/src/sync/memory.rs`).
    for back in ["items", "state", "afresh"] {
        for (name, by) in [("", 0), (" year ahead", 8760 * HOUR), (" year behind", -8760 * HOUR)] {
            all.push(plan(&format!("put back {back}{name}"), [by, 0, 0], 0, back));
        }
    }
    all
}

fn cuts() -> bool {
    static CUTS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("CUTS").is_ok());
    *CUTS
}

const KINDS: [&str; 9] = ["marks", "shared", "numbers", "switches", "theres", "memory", "games", "decks", "voice"];

/// One play as it goes.
struct Play {
    kind: &'static str,
    path: &'static str,
    dice: Dice,
    all: Vec<Device>,
    writes: u32,
    published: String,
    set: Vec<usize>,
    written: Vec<String>,
    gone: BTreeSet<String>,
    /// Each word of a setting, with the one it was set over.
    over: Vec<((usize, usize), usize)>,
}

impl Play {
    fn keyed(&self) -> bool {
        ["shared", "numbers", "switches", "theres"].contains(&self.kind)
    }

    fn carry(&mut self, from: usize, to: usize, part: bool) {
        if from == to {
            return;
        }
        let sent = self.all[from].store.borrow().clone();
        for (name, bytes) in sent {
            let at = self.all[from].wrote.borrow()[&name];
            let newer = self.all[to].wrote.borrow().get(&name).is_none_or(|held| *held < at);
            if newer && (!part || name.starts_with("blobs/") || self.dice.roll(2) == 0) {
                self.all[to].store.borrow_mut().insert(name.clone(), bytes);
                self.all[to].wrote.borrow_mut().insert(name, at);
            }
        }
    }

    fn sync(&mut self, i: usize) {
        let d = &self.all[i];
        if std::env::var("SHOW").is_ok() { eprintln!("{} at {} syncs", d.name, d.now()); }
        d.time.set(d.time.get() + 10);
        let clock = || d.now();
        let device = d.name.to_lowercase();
        if d.before.get() && d.kotlin {
            by_kotlin(d).expect("the Kotlin app answers");
        } else if d.before.get() {
            let engine = old::sync::sync_engine::SyncEngine { store: d, local: d, device: &device, device_name: d.name, clock: &clock };
            let mut state = d.was.borrow().clone();
            d.undone_old.replace(old::sync::taken::lay_over(&mut state, d.taken_old.borrow().iter().cloned()));
            match engine.run(&state, None) {
                Ok((next, _)) => {
                    d.was.replace(next);
                    d.taken_old.borrow_mut().clear();
                    d.sent.borrow_mut().clear();
                }
                Err(why) => assert!(d.left.get() == 0, "{why}"),
            }
        } else {
            let engine = new::sync::sync_engine::SyncEngine { store: d, local: d, device: &device, device_name: d.name, clock: &clock };
            let mut state = d.state.borrow().clone();
            d.undone_new.replace(new::sync::taken::lay_over(&mut state, d.taken_new.borrow().iter().cloned()));
            match engine.run(&state, None) {
                Ok((next, _)) => {
                    d.state.replace(next);
                    d.taken_new.borrow_mut().clear();
                    d.sent.borrow_mut().clear();
                }
                Err(why) => assert!(d.left.get() == 0, "{why}"),
            }
        }
        if std::env::var("SHOW").is_ok() {
            let held = self.path;
            let of = |items: &new::kotlinx::Map<String, new::sync::sync::Version>| items.0.iter().find(|(p, _)| p == held).map(|(_, v)| v.clone());
            let list = d.store.borrow().get(&format!("devices/{device}.json")).and_then(|b| new::sync::sync::decode::<new::sync::sync::Manifest>(std::str::from_utf8(b).unwrap()).ok());
            eprintln!("   {} answered: {} holds {} agreed {:?} listed same {}", d.name, d.left.get(), self.held(i), of(&d.state.borrow().items), list.and_then(|l| of(&l.items)) == of(&d.state.borrow().items));
        }
        let mut put = d.put.take();
        put.sort();
        put.dedup();
        for name in put {
            self.writes += 1;
            d.wrote.borrow_mut().insert(name, self.writes);
        }
        if i == 0 && self.all[0].left.get() > 0 {
            self.published = self.held(0);
        }
    }

    fn settled(&mut self) -> bool {
        for _ in 0..20 {
            let mut quiet = true;
            for d in 0..self.all.len() {
                for a in 0..self.all.len() {
                    for b in 0..self.all.len() {
                        self.carry(a, b, false);
                    }
                }
                let (was, at) = (self.all[d].texts(), self.writes);
                self.sync(d);
                quiet &= self.writes == at && self.all[d].texts() == was;
            }
            if quiet {
                return true;
            }
        }
        false
    }

    fn put(&self, i: usize, text: String) {
        let d = &self.all[i];
        if std::env::var("SHOW").is_ok() { eprintln!("{} at {} puts {text}", d.name, d.now()); }
        d.items.borrow_mut().insert(self.path.into(), (text, d.now()));
    }

    fn held(&self, i: usize) -> String {
        self.all[i].items.borrow().get(self.path).map(|(t, _)| t.clone()).unwrap_or_default()
    }

    /// The settings, which are flat and hold whole numbers alone.
    fn keys(&self, i: usize) -> BTreeMap<String, usize> {
        let held = self.held(i);
        let inner = held.strip_prefix('{').and_then(|h| h.strip_suffix('}')).expect("a document");
        let one = |pair: &str| {
            let (key, value) = pair.split_once(':').expect("a key");
            (key.trim_matches('"').to_string(), value.parse().expect("a number"))
        };
        inner.split(',').filter(|p| !p.is_empty()).map(one).collect()
    }

    fn word(&self, k: usize) -> Option<usize> {
        (self.kind != "theres" || self.set[k] != 0).then_some(self.set[k])
    }

    fn document(keys: &BTreeMap<String, usize>) -> String {
        let pairs: Vec<String> = keys.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        format!("{{{}}}", pairs.join(","))
    }

    /// The things of a list: memory's lines, or Prep's games by their ids.
    fn things(&self, i: usize) -> Vec<String> {
        let held = self.held(i);
        if self.kind == "memory" {
            return held.lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
        }
        if self.kind == "marks" {
            return held.split("\"block\":\"").skip(1).map(|r| r.split('"').next().expect("an id").to_string()).collect();
        }
        held.split("\"id\":\"").skip(1).map(|r| r.split('"').next().expect("an id").to_string()).collect()
    }

    fn list(&self, of: &[String]) -> String {
        if self.kind == "memory" {
            return of.iter().map(|l| format!("{l}\n")).collect();
        }
        if self.kind == "marks" {
            let marks: Vec<String> = of.iter().map(|id| format!("{{\"block\":\"{id}\"}}")).collect();
            return format!("{{\"marks\":[{}]}}", marks.join(","));
        }
        let games: Vec<String> = of.iter().map(|id| format!("{{\"id\":\"{id}\"}}")).collect();
        format!("{{\"games\":[{}]}}", games.join(","))
    }

    /// Each device sets two keys of its own, and no other's.
    fn set(&mut self, i: usize, k: usize, value: usize) {
        self.set[k] = value;
        let mut now = self.keys(i);
        self.over.push(((k, value), now.get(&format!("k{k}")).copied().unwrap_or(0)));
        now.remove(&format!("k{k}"));
        if let Some(word) = self.word(k) {
            now.insert(format!("k{k}"), word);
        }
        self.put(i, Self::document(&now));
    }

    fn edit(&mut self, i: usize, n: usize) {
        if self.keyed() {
            let k = if self.kind == "shared" { self.dice.roll(2) } else { i * 2 + self.dice.roll(2) };
            let value = if ["shared", "numbers"].contains(&self.kind) { n } else { 1 - self.set[k] };
            self.set(i, k, value);
        } else if ["memory", "games", "marks"].contains(&self.kind) {
            let mut has = self.things(i);
            if self.dice.roll(3) == 0 && !has.is_empty() {
                let out = has.remove(self.dice.roll(has.len()));
                self.gone.insert(out);
            } else {
                let one = if self.kind == "memory" { format!("- l{n}") } else { format!("l{n}") };
                has.push(one.clone());
                self.written.push(one);
            }
            self.put(i, self.list(&has));
        } else {
            self.gone.insert(self.held(i));
            self.written.push(format!("v{n}"));
            self.put(i, format!("v{n}"));
        }
    }

    fn put_back(&mut self, plan: &Plan, kept: (Items, new::sync::sync::SyncState, old::sync::sync::SyncState)) {
        // What it never sent goes with the putting back, whatever sync does.
        match self.kind {
            "memory" => {
                let sent: Vec<&str> = self.published.lines().collect();
                let never: Vec<String> = self.things(0).into_iter().filter(|l| !sent.contains(&l.as_str())).collect();
                self.gone.extend(never);
            }
            "games" | "marks" => {
                let never = |id: &String| !self.published.contains(&format!("\"{id}\""));
                let never: Vec<String> = self.things(0).into_iter().filter(never).collect();
                self.gone.extend(never);
            }
            "decks" | "voice" => _ = self.gone.insert(self.held(0)),
            _ => {}
        }
        self.all[0].items.replace(kept.0);
        if std::env::var("SHOW").is_ok() { eprintln!("PUT BACK to {} {:?}", self.held(0), kept.1); }
        if plan.back == "state" {
            self.all[0].state.replace(kept.1);
            self.all[0].was.replace(kept.2);
        } else if plan.back == "afresh" {
            let device = self.all[0].name.to_lowercase();
            self.all[0].state.replace(new::sync::sync::SyncState::new(&device));
            self.all[0].was.replace(old::sync::sync::SyncState::new(&device));
        }
        if plan.back != "items" {
            // What the last sync had said lay beside it, and went with it.
            self.all[0].taken_new.take();
            self.all[0].taken_old.take();
            self.all[0].sent.take();
        }
        if self.keyed() {
            for k in 0..2 {
                let held = self.keys(0).get(&format!("k{k}")).copied().unwrap_or(0);
                self.set(0, k, if ["shared", "numbers"].contains(&self.kind) { 1000 + k } else { 1 - held });
            }
        } else {
            self.edit(0, 1000);
        }
    }

    /// Whether the word of setting `k` that stands was there for whoever set the last: then sync went back behind a person's own word. Else
    /// the two were set unseen of each other, and only a clock tells which was later.
    fn known(&self, k: usize) -> bool {
        let stands = self.keys(0).get(&format!("k{k}")).copied().unwrap_or(0);
        let mut at = self.set[k];
        for ((of, word), over) in self.over.iter().rev() {
            if *of == k && *word == at {
                at = *over;
                if at == stands {
                    return true;
                }
            }
        }
        false
    }

    fn lost(&self) -> Vec<String> {
        if self.keyed() {
            let keys = self.keys(0);
            let stands = |k: &usize| keys.get(&format!("k{k}")).copied() == self.word(*k);
            return (0..self.set.len()).filter(|k| !stands(k)).map(|k| format!("k{k}")).collect();
        }
        let listed = ["memory", "games", "marks"].contains(&self.kind);
        let mut there: BTreeSet<String> = if listed { self.things(0).into_iter().collect() } else { BTreeSet::new() };
        if !listed {
            there.extend(self.all[0].texts().into_values());
            self.all.iter().for_each(|d| there.extend(d.aside.borrow().iter().cloned()));
        }
        self.written.iter().filter(|w| !self.gone.contains(*w) && !there.contains(*w)).cloned().collect()
    }
}

/// One sync by the Kotlin app's own engine (`SyncClocksServe.kt`): all the device holds goes there and comes back, as numbers of
/// four or eight bytes and texts behind their lengths. A thread of the play has a connection of its own.
fn by_kotlin(d: &Device) -> std::io::Result<()> {
    use std::io::{BufReader, BufWriter, Read, Write};
    use std::net::TcpStream;
    thread_local! {
        static TALK: RefCell<Option<(BufReader<TcpStream>, BufWriter<TcpStream>)>> = const { RefCell::new(None) };
    }
    fn count(to: &mut Vec<u8>, n: usize) {
        to.extend(u32::try_from(n).expect("few").to_be_bytes());
    }
    fn bytes(to: &mut Vec<u8>, of: &[u8]) {
        count(to, of.len());
        to.extend(of);
    }
    fn long(from: &mut impl Read) -> std::io::Result<i64> {
        let mut n = [0; 8];
        from.read_exact(&mut n)?;
        Ok(i64::from_be_bytes(n))
    }
    fn number(from: &mut impl Read) -> std::io::Result<usize> {
        let mut n = [0; 4];
        from.read_exact(&mut n)?;
        Ok(u32::from_be_bytes(n) as usize)
    }
    fn taken(from: &mut impl Read) -> std::io::Result<Vec<u8>> {
        let mut all = vec![0; number(from)?];
        from.read_exact(&mut all)?;
        Ok(all)
    }
    fn text(from: &mut impl Read) -> std::io::Result<String> {
        Ok(String::from_utf8(taken(from)?).expect("words"))
    }
    fn all<T, R: Read>(from: &mut R, one: fn(&mut R) -> std::io::Result<T>) -> std::io::Result<Vec<T>> {
        (0..number(from)?).map(|_| one(from)).collect()
    }
    let mut to = Vec::new();
    bytes(&mut to, d.name.as_bytes());
    to.extend(d.now().to_be_bytes());
    to.extend(i64::from(d.left.get()).to_be_bytes());
    bytes(&mut to, old::sync::sync::encode(&*d.was.borrow()).expect("written").as_bytes());
    count(&mut to, d.sent.borrow().len());
    d.sent.borrow().iter().for_each(|at| to.extend(at.to_be_bytes()));
    count(&mut to, d.taken_old.borrow().len());
    d.taken_old.borrow().iter().for_each(|t| bytes(&mut to, old::sync::sync::encode(t).expect("written").as_bytes()));
    count(&mut to, d.items.borrow().len());
    for (path, (words, at)) in d.items.borrow().iter() {
        bytes(&mut to, path.as_bytes());
        bytes(&mut to, words.as_bytes());
        to.extend(at.to_be_bytes());
    }
    count(&mut to, d.store.borrow().len());
    for (name, of) in d.store.borrow().iter() {
        bytes(&mut to, name.as_bytes());
        bytes(&mut to, of);
    }
    TALK.with_borrow_mut(|talk| {
        if talk.is_none() {
            let port: u16 = std::env::var("KOTLIN").expect("the Kotlin app starts this play").parse().expect("a port");
            let socket = TcpStream::connect(("127.0.0.1", port))?;
            socket.set_nodelay(true)?;
            *talk = Some((BufReader::new(socket.try_clone()?), BufWriter::new(socket)));
        }
        let (from, out) = talk.as_mut().expect("made");
        out.write_all(&to)?;
        out.flush()?;
        d.left.set(u32::try_from(long(from)?).expect("no more than was let"));
        d.was.replace(old::sync::sync::decode(&text(from)?).expect("read"));
        d.sent.replace(all(from, long)?);
        d.taken_old.replace(all(from, text)?.iter().map(|t| old::sync::sync::decode(t).expect("read")).collect());
        d.items.replace(all(from, |from| Ok((text(from)?, (text(from)?, long(from)?))))?.into_iter().collect());
        d.store.replace(all(from, |from| Ok((text(from)?, taken(from)?)))?.into_iter().collect());
        d.put.borrow_mut().extend(all(from, text)?);
        d.aside.borrow_mut().extend(all(from, text)?);
        Ok(())
    })
}

/// What it holds of a sync, read by the other app.
fn turn(d: &Device) {
    if d.before.get() {
        let text = old::sync::sync::encode(&*d.was.borrow()).expect("written");
        d.state.replace(new::sync::sync::decode(&text).expect("read"));
        let all = d.taken_old.take().iter().map(|t| new::sync::sync::decode(&old::sync::sync::encode(t).unwrap()).unwrap()).collect();
        d.taken_new.replace(all);
    } else {
        let text = new::sync::sync::encode(&*d.state.borrow()).expect("written");
        d.was.replace(old::sync::sync::decode(&text).expect("read"));
        let all = d.taken_new.take().iter().map(|t| old::sync::sync::decode(&new::sync::sync::encode(t).unwrap()).unwrap()).collect();
        d.taken_old.replace(all);
    }
    d.before.set(!d.before.get());
}

/// What was written, taken out by nobody, and is nowhere: a line of the play's outcome.
fn play(seed: u64, kind: &'static str, count: usize, plan: &Plan, before: [u8; 3]) -> String {
    let mut p = Play {
        kind,
        path: match kind {
            "memory" => "ai/MEMORY.md",
            "marks" => "ai/guides/d.notes.json",
            "games" => "prefs/prep.json",
            "decks" => "decks/a.json",
            "voice" => "ai/SOUL.md",
            _ => "prefs/neue.json",
        },
        dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        all: ["Desk", "Tablet", "Phone"].into_iter().take(count).zip(before).map(|(n, b)| Device::new(n, b)).collect(),
        writes: 0,
        published: String::new(),
        set: vec![0; count * 2],
        written: Vec::new(),
        gone: BTreeSet::new(),
        over: Vec::new(),
    };
    for (d, skew) in p.all.iter().zip(plan.skews) {
        d.skew.set(skew);
    }
    let first = match kind {
        "memory" => "- first\n".to_string(),
        "games" | "marks" => p.list(&["first".to_string()]),
        "decks" | "voice" => "first".to_string(),
        _ => Play::document(&(0..count * 2).filter_map(|k| Some((format!("k{k}"), p.word(k)?))).collect()),
    };
    p.put(0, first);
    p.settled();
    let copy = |p: &Play| {
        let d = &p.all[0];
        let text = if d.before.get() { old::sync::sync::encode(&*d.was.borrow()) .unwrap() } else { new::sync::sync::encode(&*d.state.borrow()).unwrap() };
        (d.items.borrow().clone(), new::sync::sync::decode(&text).unwrap(), old::sync::sync::decode(&text).unwrap())
    };
    let mut kept = copy(&p);
    let ops = 20 + p.dice.roll(40);
    for n in 1..=ops {
        let gap = p.dice.roll(1_200_000) as i64;
        p.all.iter().for_each(|d| d.time.set(d.time.get() + gap));
        for (i, d) in p.all.iter().enumerate().filter(|(_, d)| d.turns.get() > 0) {
            let of = if d.turns.get() == 2 { ops / 2 } else { ops };
            let first = (seed as usize * 7 + i * 13) % of + 1;
            // Gone back to the older app, and come forward again a third of the play later.
            if n == first || d.turns.get() == 2 && n == first + ops / 3 {
                turn(d);
            }
        }
        if n == ops / 4 {
            kept = copy(&p);
        }
        if n == ops / 2 {
            p.all[0].skew.set(p.all[0].skew.get() + plan.jump);
            if !plan.back.is_empty() {
                p.put_back(plan, kept.clone());
            }
        }
        let i = p.dice.roll(count);
        match p.dice.roll(4) {
            0 | 1 => p.edit(i, n),
            2 => {
                // Now and then the store goes away in the middle.
                if cuts() && p.dice.roll(2) == 0 {
                    let left = p.dice.roll(12) as u32;
                    p.all[i].left.set(left);
                }
                p.sync(i);
                p.all[i].left.set(u32::MAX);
            }
            _ => {
                let to = p.dice.roll(count);
                let part = p.dice.roll(3) == 0;
                p.carry(i, to, part);
            }
        }
    }
    if !p.settled() {
        return "never settles".into();
    }
    if p.all.iter().any(|d| d.texts() != p.all[0].texts()) {
        return "they differ".into();
    }
    let held: Vec<String> = p.all[0].texts().iter().map(|(k, v)| format!("{k}={}", v.replace('\n', "|"))).collect();
    let back: Vec<&String> = if ["memory", "games", "marks"].contains(&p.kind) { let there = p.things(0); p.gone.iter().filter(|g| there.contains(g)).collect() } else { Vec::new() };
    let why = if std::env::var("WHY").is_ok() && p.keyed() {
        let of = |k: &String| if p.known(k[1..].parse().expect("a number")) { "went back" } else { "set unseen of each other" };
        format!(" why [{}]", p.lost().iter().map(of).collect::<Vec<_>>().join(", "))
    } else {
        String::new()
    };
    format!("lost [{}]{why} back {back:?} held {}", p.lost().join(", "), held.join(" "))
}

/// plays <file> <plays> <who runs the engine of before, as 010> [kind] [plan]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let plays: u64 = args[2].parse().expect("a number");
    let mut before = [b'0'; 3];
    args[3].bytes().enumerate().for_each(|(i, b)| before[i] = b);
    let is = |at: usize, one: &str| args.get(at).is_none_or(|a| a == "-" || a == one);
    let mut works = Vec::new();
    for count in std::env::var("COUNT").ok().map_or(2..=3, |c| { let c = c.parse().unwrap(); c..=c }) {
        for kind in KINDS.into_iter().filter(|k| is(4, k)) {
            for plan in plans().into_iter().filter(|p| is(5, &p.name)) {
                works.push((count, kind, plan));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let outs = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((count, kind, plan)) = works.get(at) else { break };
                    let mut out = String::new();
                    for seed in std::env::var("SEED").ok().map_or(1..=plays, |s| { let s = s.parse().unwrap(); s..=s }) {
                        let line = std::panic::catch_unwind(|| play(seed, kind, *count, plan, before)).unwrap_or("panicked".into());
                        let _ = writeln!(out, "{count} devices, {kind}, {}, seed {seed}: {line}", plan.name);
                    }
                    outs.lock().unwrap().insert(at, out);
                }
            });
        }
    });
    let outs = outs.into_inner().unwrap();
    std::fs::write(&args[1], outs.into_values().collect::<String>()).expect("written");
}
