//! Two or three devices that change the same things late, unseen of each other and in part, whatever their clocks say and wherever a sync
//! ends (`docs/rust/BUGS.md`, B901, B1005 to B1009, B904 and B906): what was written and taken out by nobody is there, and what was taken
//! out last is not back. The plays are made to tangle; how often one goes wrong says nothing of how often it would in use.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use neue_core::kotlinx::Map;
use neue_core::sync::sha256;
use neue_core::sync::sync::{LocalItem, SyncError, SyncLocal, SyncState, SyncStore, Version};
use neue_core::sync::sync_engine::SyncEngine;
use neue_core::sync::taken::{self, Taken, Undone, Was};

/// Numbers from a seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let sides = u64::try_from(sides).expect("few");
        usize::try_from((self.0 >> 33) % sides).expect("few")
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
    /// How many of the store's requests are answered before it goes away.
    left: Cell<u32>,
    /// The lists it put into its store since its state was last saved.
    sent: RefCell<Vec<i64>>,
    /// What a sync that ended early had said of what it did here.
    taken: RefCell<Vec<Taken>>,
    undone: RefCell<Vec<Undone>>,
    time: Cell<i64>,
    skew: Cell<i64>,
    /// It is an app of before, which knows nothing of lines: what the engine does then is held to Kotlin's by the lanes.
    before: Cell<bool>,
}

impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.asked()?;
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(self.store.borrow().keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.asked()?;
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.asked()?;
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
    fn asked(&self) -> Result<(), SyncError> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 0 { Err(SyncError::said("The store went away.")) } else { Ok(()) }
    }
    fn says(&self, path: &str, version: &Version, was: Option<Was>) {
        self.taken.borrow_mut().push(Taken {
            device: String::new(),
            items: Map(vec![(path.into(), version.clone())]),
            last_sync: self.state.borrow().last_sync,
            was: Map(was.into_iter().map(|was| (path.into(), was)).collect()),
        });
    }
}
impl SyncLocal for Device {
    fn app(&self) -> Option<&str> {
        (!self.before.get()).then_some("1")
    }
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.sent.borrow_mut().push(at);
        Ok(())
    }
    fn published(&self, at: i64) -> bool {
        self.sent.borrow().contains(&at)
    }
    fn took(&self, path: &str, version: &Version) {
        self.says(path, version, None);
    }
    fn deletes(&self, path: &str, version: &Version, was: Option<Was>) -> Result<(), SyncError> {
        self.says(path, version, was);
        Ok(())
    }
    fn undone(&self, items: &Map<String, Version>, snapshot: &HashMap<String, LocalItem>) -> Map<String, Version> {
        taken::stands(items, &self.undone.borrow(), snapshot)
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
            left: Cell::new(u32::MAX),
            sent: RefCell::default(),
            taken: RefCell::default(),
            undone: RefCell::default(),
            name,
            items: RefCell::default(),
            store: RefCell::default(),
            wrote: RefCell::default(),
            put: RefCell::default(),
            aside: RefCell::default(),
            state: RefCell::new(SyncState::new(&name.to_lowercase())),
            time: Cell::new(1_000_000_000_000),
            skew: Cell::new(0),
            before: Cell::new(false),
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

const KINDS: [&str; 8] = ["marks", "numbers", "switches", "theres", "memory", "games", "decks", "voice"];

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
        let mut state = d.state.borrow().clone();
        d.undone.replace(taken::lay_over(&mut state, d.taken.borrow().iter().cloned()));
        match engine.run(&state, None) {
            Ok((next, _)) => {
                d.state.replace(next);
                d.taken.borrow_mut().clear();
                d.sent.borrow_mut().clear();
            }
            Err(why) => assert_eq!(d.left.get(), 0, "{why}"),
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
            return held
                .split("\"block\":\"")
                .skip(1)
                .map(|r| r.split('"').next().expect("an id").to_string())
                .collect();
        }
        held.split("\"id\":\"").skip(1).map(|r| r.split('"').next().expect("an id").to_string()).collect()
    }

    fn list(&self, of: &[String]) -> String {
        if self.kind == "memory" {
            return of.iter().flat_map(|line| [line.as_str(), "\n"]).collect();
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

    fn put_back(&mut self, plan: &Plan, kept: (Items, SyncState)) {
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
        if plan.back == "state" {
            self.all[0].state.replace(kept.1);
            // What the last sync had said lay beside it, and went with it.
            self.all[0].taken.take();
            self.all[0].sent.take();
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
        let listed = ["memory", "games", "marks"].contains(&self.kind);
        let mut there: BTreeSet<String> = if listed { self.things(0).into_iter().collect() } else { BTreeSet::new() };
        if !listed {
            there.extend(self.all[0].texts().into_values());
            self.all.iter().for_each(|d| there.extend(d.aside.borrow().iter().cloned()));
        }
        self.written.iter().filter(|w| !self.gone.contains(*w) && !there.contains(*w)).cloned().collect()
    }
}

/// Which app each device runs in a play.
#[derive(Clone, Copy)]
enum Apps {
    /// This one, all of them.
    Now,
    /// One of before, where it is so.
    Before([bool; 3]),
    /// One of before, and this one from a step of its own on.
    Updated,
}

/// One play from its seed.
fn play(seed: u64, kind: &'static str, count: usize, plan: &Plan, cuts: bool, apps: Apps) -> Ended {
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
        all: ["Desk", "Tablet", "Phone"].into_iter().take(count).map(Device::new).collect(),
        writes: 0,
        published: String::new(),
        set: vec![0; count * 2],
        written: Vec::new(),
        gone: BTreeSet::new(),
    };
    for (i, (d, skew)) in p.all.iter().zip(plan.skews).enumerate() {
        d.skew.set(skew);
        d.before.set(match apps {
            Apps::Now => false,
            Apps::Before(whether) => whether[i],
            Apps::Updated => true,
        });
    }
    let first = match kind {
        "memory" => "- first\n".to_string(),
        "games" | "marks" => p.list(&["first".to_string()]),
        "decks" | "voice" => "first".to_string(),
        _ => Play::document(&(0..count * 2).filter_map(|k| Some((format!("k{k}"), p.word(k)?))).collect()),
    };
    p.put(0, first);
    p.settled();
    let copy = |p: &Play| (p.all[0].items.borrow().clone(), p.all[0].state.borrow().clone());
    let mut kept = copy(&p);
    let ops = 20 + p.dice.roll(40);
    for n in 1..=ops {
        let gap = i64::try_from(p.dice.roll(1_200_000)).expect("a time");
        for d in &p.all {
            d.time.set(d.time.get() + gap);
        }
        if matches!(apps, Apps::Updated) {
            // Each at another, and all of them by the end.
            let step = |i: usize| (usize::try_from(seed).expect("few") * 7 + i * 13) % ops + 1;
            p.all.iter().enumerate().filter(|(i, _)| step(*i) == n).for_each(|(_, d)| d.before.set(false));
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
                if cuts && p.dice.roll(2) == 0 {
                    let left = u32::try_from(p.dice.roll(12)).expect("few");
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
    assert!(p.settled(), "there is always more to say");
    let all = p.all[0].texts();
    assert!(p.all.iter().all(|d| d.texts() == all), "they differ");
    let listed = ["memory", "games", "marks"].contains(&p.kind);
    let there = if listed { p.things(0) } else { Vec::new() };
    Ended { lost: p.lost(), back: p.gone.iter().filter(|gone| there.contains(gone)).cloned().collect(), all }
}

/// What of a play was written, taken out by nobody, and is nowhere; what was taken out and is there; and all that every device holds.
struct Ended {
    lost: Vec<String>,
    back: Vec<String>,
    all: BTreeMap<String, String>,
}

/// Every kind with every clock. `PLAYS` asks for more of each.
fn plays(few: u64, apps: Apps, whether: impl Fn(&str, &Plan) -> bool, right: impl Fn(&Ended) -> bool) {
    let plays = std::env::var("PLAYS").ok().and_then(|n| n.parse().ok()).unwrap_or(few);
    let mut wrong = Vec::new();
    for (count, kind) in [2, 3].into_iter().flat_map(|count| KINDS.map(|kind| (count, kind))) {
        for plan in plans().iter().filter(|plan| whether(kind, plan)) {
            for (seed, cuts) in (1..=plays).flat_map(|seed| [(seed, false), (seed, true)]) {
                let ended = play(seed, kind, count, plan, cuts, apps);
                if !right(&ended) {
                    let (name, lost, back) = (&plan.name, ended.lost, ended.back);
                    wrong.push(format!(
                        "{count} devices, {kind}, {name}, seed {seed}, cut {cuts}: lost {lost:?}, back {back:?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} plays: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
}

#[test]
fn whatever_the_clocks_say_nothing_is_lost_and_nothing_comes_back() {
    plays(6, Apps::Now, |_, plan| plan.back.is_empty(), |ended| ended.lost.is_empty() && ended.back.is_empty());
}

/// Put back with what it had agreed then. A switch put back and turned again cannot be told from one nobody touched, nor a deck kept as a
/// copy and never sent from one that never was; and what was taken out since may come back, which is the safe way to be wrong.
#[test]
fn a_device_put_back_to_an_older_copy_of_itself_loses_nothing() {
    let told = ["marks", "numbers", "memory", "games", "voice"];
    plays(6, Apps::Now, |kind, plan| plan.back == "state" && told.contains(&kind), |ended| ended.lost.is_empty());
}

/// With one device that still runs an app of before, whichever it is, all goes as it does where every device runs it: nothing is lost that would
/// not have been lost then.
#[test]
fn beside_an_app_of_before_nothing_goes_another_way() {
    let mut met = 0;
    for (count, kind) in [2, 3].into_iter().flat_map(|count| KINDS.map(|kind| (count, kind))) {
        for (seed, plan) in (1..).zip(plans()) {
            for cuts in [false, true] {
                let as_before = play(seed, kind, count, &plan, cuts, Apps::Before([true; 3])).all;
                for one in 0..count {
                    let before = [0, 1, 2].map(|i| i == one);
                    let ended = play(seed, kind, count, &plan, cuts, Apps::Before(before)).all;
                    assert_eq!(ended, as_before, "{count} devices, {kind}, {}, cut {cuts}, {before:?}", plan.name);
                }
                met += usize::from(play(seed, kind, count, &plan, cuts, Apps::Now).all != as_before);
            }
        }
    }
    assert!(met > 20, "with lines only {met} plays go another way, so these say nothing");
}

/// Each device is updated at a moment of its own, and one goes by what they were made of while another does not yet: a setting may then be back at
/// its old value once, but no game, no line of Ai's and no mark is lost.
#[test]
fn while_the_devices_are_updated_nothing_of_a_list_is_lost() {
    let lists = ["marks", "memory", "games"];
    let whether = |kind: &str, plan: &Plan| plan.back.is_empty() && lists.contains(&kind);
    plays(6, Apps::Updated, whether, |ended| ended.lost.is_empty());
}
