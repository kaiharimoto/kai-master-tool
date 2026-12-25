//! Devices whose clocks do not agree: `tools/sync-clocks/README.md`. The Kotlin half, `SyncClocksPlay.kt`, makes the same plays.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use neue_core::sync::sha256;
use neue_core::sync::sync::{LocalItem, SyncError, SyncLocal, SyncState, SyncStore};
use neue_core::sync::sync_engine::SyncEngine;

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
    state: RefCell<SyncState>,
    time: Cell<i64>,
    skew: Cell<i64>,
}

impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(self.store.borrow().keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        self.put.borrow_mut().push(name.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.store.borrow_mut().remove(name);
        Ok(())
    }
}

impl SyncLocal for Device {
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
        self.apply(&format!("{path}.{}", &sha256::hex(bytes)[..8]), Some(bytes))?;
        Ok(true)
    }
    fn keep_aside(&self, _: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        self.aside.borrow_mut().insert(String::from_utf8_lossy(bytes).into());
        Ok(true)
    }
}

impl Device {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            items: RefCell::default(),
            store: RefCell::default(),
            wrote: RefCell::default(),
            put: RefCell::default(),
            aside: RefCell::default(),
            state: RefCell::new(SyncState::new(&name.to_lowercase())),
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
    // Put back to an older copy of itself: what it holds alone, or with what it had agreed then.
    for back in ["items", "state"] {
        for (name, by) in [("", 0), (" year ahead", 8760 * HOUR), (" year behind", -8760 * HOUR)] {
            all.push(plan(&format!("put back {back}{name}"), [by, 0, 0], 0, back));
        }
    }
    all
}

const KINDS: [&str; 7] = ["numbers", "switches", "theres", "memory", "games", "decks", "voice"];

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
}

impl Play {
    fn keyed(&self) -> bool {
        ["numbers", "switches", "theres"].contains(&self.kind)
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
        d.time.set(d.time.get() + 10);
        let clock = || d.now();
        let device = d.name.to_lowercase();
        let engine = SyncEngine { store: d, local: d, device: &device, device_name: d.name, clock: &clock };
        let state = d.state.borrow().clone();
        let (next, _) = engine.run(&state, None).expect("a sync");
        d.state.replace(next);
        let mut put = d.put.take();
        put.sort();
        put.dedup();
        for name in put {
            self.writes += 1;
            d.wrote.borrow_mut().insert(name, self.writes);
        }
        if i == 0 {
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
        held.split("\"id\":\"").skip(1).map(|r| r.split('"').next().expect("an id").to_string()).collect()
    }

    fn list(&self, of: &[String]) -> String {
        if self.kind == "memory" {
            return of.iter().map(|l| format!("{l}\n")).collect();
        }
        let games: Vec<String> = of.iter().map(|id| format!("{{\"id\":\"{id}\"}}")).collect();
        format!("{{\"games\":[{}]}}", games.join(","))
    }

    /// Each device sets two keys of its own, and no other's.
    fn set(&mut self, i: usize, k: usize, value: usize) {
        self.set[k] = value;
        let mut now = self.keys(i);
        now.remove(&format!("k{k}"));
        if let Some(word) = self.word(k) {
            now.insert(format!("k{k}"), word);
        }
        self.put(i, Self::document(&now));
    }

    fn edit(&mut self, i: usize, n: usize) {
        if self.keyed() {
            let k = i * 2 + self.dice.roll(2);
            let value = if self.kind == "numbers" { n } else { 1 - self.set[k] };
            self.set(i, k, value);
        } else if ["memory", "games"].contains(&self.kind) {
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

    fn put_back(&mut self, plan: &Plan, kept: (Items, SyncState)) {
        // What it never sent goes with the putting back, whatever sync does.
        match self.kind {
            "memory" => {
                let sent: Vec<&str> = self.published.lines().collect();
                let never: Vec<String> = self.things(0).into_iter().filter(|l| !sent.contains(&l.as_str())).collect();
                self.gone.extend(never);
            }
            "games" => {
                let never = |id: &String| !self.published.contains(&format!("\"{id}\""));
                let never: Vec<String> = self.things(0).into_iter().filter(never).collect();
                self.gone.extend(never);
            }
            "decks" | "voice" => _ = self.gone.insert(self.held(0)),
            _ => {}
        }
        self.all[0].items.replace(kept.0);
        if plan.back == "state" {
            self.all[0].state.replace(kept.1);
        }
        if self.keyed() {
            for k in 0..2 {
                let held = self.keys(0).get(&format!("k{k}")).copied().unwrap_or(0);
                self.set(0, k, if self.kind == "numbers" { 1000 + k } else { 1 - held });
            }
        } else {
            self.edit(0, 1000);
        }
    }

    fn lost(&self) -> Vec<String> {
        if self.keyed() {
            let keys = self.keys(0);
            let stands = |k: &usize| keys.get(&format!("k{k}")).copied() == self.word(*k);
            return (0..self.set.len()).filter(|k| !stands(k)).map(|k| format!("k{k}")).collect();
        }
        let listed = ["memory", "games"].contains(&self.kind);
        let mut there: BTreeSet<String> = if listed { self.things(0).into_iter().collect() } else { BTreeSet::new() };
        if !listed {
            there.extend(self.all[0].texts().into_values());
            self.all.iter().for_each(|d| there.extend(d.aside.borrow().iter().cloned()));
        }
        self.written.iter().filter(|w| !self.gone.contains(*w) && !there.contains(*w)).cloned().collect()
    }
}

/// What was written, taken out by nobody, and is nowhere: a line of the play's outcome.
fn play(seed: u64, kind: &'static str, count: usize, plan: &Plan) -> String {
    let mut p = Play {
        kind,
        path: match kind {
            "memory" => "ai/MEMORY.md",
            "games" => "prefs/prep.json",
            "decks" => "decks/a.json",
            "voice" => "ai/SOUL.md",
            _ => "prefs/neue.json",
        },
        dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        all: ["Desk", "Tablet", "Phone"].into_iter().take(count).map(Device::new).collect(),
        writes: 0,
        published: String::new(),
        set: vec![0; count * 2],
        written: Vec::new(),
        gone: BTreeSet::new(),
    };
    for (d, skew) in p.all.iter().zip(plan.skews) {
        d.skew.set(skew);
    }
    let first = match kind {
        "memory" => "- first\n".to_string(),
        "games" => p.list(&["first".to_string()]),
        "decks" | "voice" => "first".to_string(),
        _ => Play::document(&(0..count * 2).filter_map(|k| Some((format!("k{k}"), p.word(k)?))).collect()),
    };
    p.put(0, first);
    p.settled();
    let copy = |p: &Play| (p.all[0].items.borrow().clone(), p.all[0].state.borrow().clone());
    let mut kept = copy(&p);
    let ops = 20 + p.dice.roll(40);
    for n in 1..=ops {
        let gap = p.dice.roll(1_200_000) as i64;
        p.all.iter().for_each(|d| d.time.set(d.time.get() + gap));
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
            2 => p.sync(i),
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
    format!("lost [{}] held {}", p.lost().join(", "), held.join(" "))
}

#[test]
fn clocks() {
    let Ok(file) = std::env::var("OUT") else { return };
    let plays: u64 = std::env::var("PLAYS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let mut out = String::new();
    for count in 2..=3 {
        for kind in KINDS {
            for plan in plans() {
                for seed in 1..=plays {
                    let line = play(seed, kind, count, &plan);
                    let _ = writeln!(out, "{count} devices, {kind}, {}, seed {seed}: {line}", plan.name);
                }
            }
        }
    }
    std::fs::write(file, out).expect("written");
}
