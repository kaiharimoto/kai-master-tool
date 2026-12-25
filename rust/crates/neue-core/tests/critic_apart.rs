//! Critic A's tangle for B900 (`docs/rust/BUGS.md`), beside `sync_apart.rs`: three devices, each with a copy of the store of its own,
//! Prep's games and a file that is one thing whole among what they change, and as many plays as it is asked for:
//!
//!     COUNT=12000 cargo test --release -p neue-core --test critic_apart -- --nocapture
//!
//! CUTS=1 has writes fail and syncs end before their state is saved, SKEW=1 sets the clocks apart, and NOTOOK=1 leaves out what a
//! cut-off sync remembers. A few plays alone where nothing is asked.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use neue_core::sync::sha256;
use neue_core::sync::sync::{LocalItem, Manifest, SyncError, SyncLocal, SyncReport, SyncState, SyncStore, decode};
use neue_core::sync::sync_engine::SyncEngine;

type Files = BTreeMap<String, Vec<u8>>;

const MEMORY: &str = "ai/MEMORY.md";
const DECK: &str = "decks/lanterns.json";
const PREP: &str = "prefs/prep.json";
const VOICE: &str = "ai/SOUL.md";

struct Device {
    name: &'static str,
    items: RefCell<BTreeMap<String, (Vec<u8>, i64)>>,
    store: RefCell<Files>,
    state: RefCell<SyncState>,
    aside: RefCell<Vec<String>>,
    now: Cell<i64>,
    left: Cell<u32>,
    had: RefCell<Vec<(String, neue_core::sync::sync::Version)>>,
    sent: RefCell<Vec<i64>>,
}

impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let store = self.store.borrow();
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(store.keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        if self.left.get() == 0 {
            return Err(SyncError::Said("cut".into()));
        }
        self.left.set(self.left.get() - 1);
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.store.borrow_mut().remove(name);
        Ok(())
    }
}

impl SyncLocal for Device {
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        Ok(self.items.borrow().iter().map(|(k, (b, at))| (k.clone(), LocalItem::of(b.clone(), *at))).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        self.put(path, bytes.map(|b| std::str::from_utf8(b).expect("words")));
        Ok(())
    }
    fn keep_copy(&self, path: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        let copy = format!("{path}.{}", &sha256::hex(bytes)[..8]);
        self.put(&copy, Some(std::str::from_utf8(bytes).expect("words")));
        Ok(true)
    }
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.sent.borrow_mut().push(at);
        Ok(())
    }
    fn published(&self, at: i64) -> bool {
        self.sent.borrow().contains(&at)
    }
    fn took(&self, path: &str, v: &neue_core::sync::sync::Version) {
        self.had.borrow_mut().push((path.into(), v.clone()));
    }
    fn keep_aside(&self, _: &str, bytes: &[u8], from: &str) -> Result<bool, SyncError> {
        self.aside.borrow_mut().push(format!("{from}: {}", String::from_utf8_lossy(bytes)));
        Ok(true)
    }
}

impl Device {
    fn new(name: &'static str) -> Self {
        let (items, store) = Default::default();
        let state = RefCell::new(SyncState::new(&name.to_lowercase()));
        Self {
            name,
            items,
            store,
            state,
            aside: RefCell::default(),
            now: Cell::new(1_000),
            left: Cell::new(u32::MAX),
            had: RefCell::default(),
            sent: RefCell::default(),
        }
    }

    fn put(&self, path: &str, text: Option<&str>) {
        let mut items = self.items.borrow_mut();
        match text {
            Some(text) => _ = items.insert(path.into(), (text.into(), self.now.get())),
            None => _ = items.remove(path),
        }
    }

    fn holds(&self, path: &str) -> Option<String> {
        self.items.borrow().get(path).map(|(b, _)| String::from_utf8(b.clone()).expect("words"))
    }

    fn sync(&self) -> Result<SyncReport, SyncError> {
        self.now.set(self.now.get() + 10);
        let clock = || self.now.get();
        let device = self.name.to_lowercase();
        let engine = SyncEngine { store: self, local: self, device: &device, device_name: self.name, clock: &clock };
        self.had.borrow_mut().clear();
        let ran = engine.run(&self.state.borrow(), None);
        if ran.is_err() {
            self.took_all();
        }
        let (next, report) = ran?;
        self.state.replace(next);
        self.sent.borrow_mut().clear();
        Ok(report)
    }

    fn took_all(&self) {
        if std::env::var("NOTOOK").is_ok() {
            return;
        }
        let mut s = self.state.borrow_mut();
        for (p, v) in self.had.borrow_mut().drain(..) {
            match s.items.0.iter_mut().find(|(q, _)| *q == p) {
                Some(h) => h.1 = v,
                None => s.items.0.push((p, v)),
            }
        }
    }
}

/// Every device's store with everything in it.
fn carried(devices: &[&Device]) {
    for from in devices {
        for to in devices {
            carry(from, to, |_| true);
        }
    }
}

/// What `from` wrote, or was brought, in `to`'s store: a device's list the newer of the two.
fn carry(from: &Device, to: &Device, mut whether: impl FnMut(&str) -> bool) {
    if std::ptr::eq(from, to) {
        return;
    }
    let at = |bytes: &[u8]| decode::<Manifest>(std::str::from_utf8(bytes).expect("words")).expect("a list").at;
    let sent: Vec<(String, Vec<u8>)> = from.store.borrow().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (name, bytes) in sent {
        let held = to.store.borrow().get(&name).cloned();
        let newer = held.is_none_or(|held| name.starts_with("devices/") && at(&held) < at(&bytes));
        if newer && whether(&name) {
            to.store.borrow_mut().insert(name, bytes);
        }
    }
}

/// Everything carried and synced until nobody has more to say.
fn settled(devices: &[&Device]) {
    for _ in 0..12 {
        carried(devices);
        let mut said = 0;
        for d in devices {
            let r = d.sync().expect("a sync");
            said += r.sent + r.received + r.merged + r.conflicts;
            carried(devices);
        }
        if said == 0 {
            let held =
                |d: &Device| d.items.borrow().iter().map(|(k, (b, _))| (k.clone(), b.clone())).collect::<Vec<_>>();
            assert!(devices.iter().all(|d| held(d) == held(devices[0])), "they hold the same");
            return;
        }
    }
    panic!("there is always more to say");
}

/// Numbers from a seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }
}

/// What is known of a thing by everyone together: each version made, and those another was made over.
#[derive(Default)]
struct Made {
    all: BTreeSet<String>,
    over: BTreeSet<String>,
}

fn games(text: &str) -> BTreeSet<String> {
    text.split("\"id\":\"").skip(1).map(|s| s.split('"').next().unwrap().to_string()).collect()
}
#[test]
#[allow(clippy::too_many_lines)] // One play, from its first edit to what is asked of its end.
fn stress() {
    let from: u64 = std::env::var("FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let count: u64 = std::env::var("COUNT").ok().and_then(|s| s.parse().ok()).unwrap_or(100);
    let cuts = std::env::var("CUTS").is_ok();
    let skew = std::env::var("SKEW").is_ok();
    let (mut lost_l, mut lost_d, mut lost_g, mut lost_v, mut back, mut more) = (0, 0, 0, 0, 0, 0);
    let mut eg: Vec<String> = Vec::new();
    for seed in from..from + count {
        let mut dice = Dice(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15));
        let devices = [Device::new("Desk"), Device::new("Tablet"), Device::new("Phone")];
        let all: Vec<&Device> = devices.iter().collect();
        if skew {
            devices[1].now.set(90_000);
            devices[2].now.set(400);
        }
        devices[0].put(MEMORY, Some("- first\n"));
        devices[0].put(DECK, Some("first"));
        devices[0].put(PREP, Some(r#"{"games":[{"id":"g"}],"active":"e"}"#));
        devices[0].put(VOICE, Some("first"));
        settled(&all);
        let (mut decks, mut voices, mut lines, mut out) =
            (Made::default(), Made::default(), BTreeSet::from(["- first".to_string()]), BTreeSet::new());
        let mut logged = BTreeSet::from(["g".to_string()]);
        for n in 0..dice.roll(70) {
            let i = usize::try_from(dice.roll(3)).unwrap();
            let d = &devices[i];
            d.now.set(d.now.get() + i64::try_from(dice.roll(500)).unwrap());
            match dice.roll(13) {
                0..=1 => {
                    let line = format!("- line {n}");
                    d.put(MEMORY, Some(&format!("{}{line}\n", d.holds(MEMORY).unwrap())));
                    lines.insert(line);
                }
                2 => {
                    let held = d.holds(MEMORY).unwrap();
                    let gone = held.lines().find(|_| dice.roll(3) == 0).unwrap_or("- first").to_string();
                    d.put(MEMORY, Some(&held.replace(&format!("{gone}\n"), "")));
                    out.insert(gone);
                }
                3..=4 => {
                    let made = format!("deck {n}");
                    decks.over.insert(d.holds(DECK).unwrap());
                    d.put(DECK, Some(&made));
                    decks.all.insert(made);
                }
                10..=11 => {
                    let id = format!("g{n}");
                    let mut g: Vec<String> = games(&d.holds(PREP).unwrap()).into_iter().collect();
                    g.push(id.clone());
                    logged.insert(id);
                    d.put(
                        PREP,
                        Some(&format!(
                            r#"{{"games":[{}],"active":"e"}}"#,
                            g.iter().map(|g| format!(r#"{{"id":"{g}"}}"#)).collect::<Vec<_>>().join(",")
                        )),
                    );
                }
                12 => {
                    let made = format!("voice {n}.");
                    voices.over.insert(d.holds(VOICE).unwrap());
                    d.put(VOICE, Some(&made));
                    voices.all.insert(made);
                }
                5..=7 => {
                    if cuts && dice.roll(3) == 0 {
                        d.left.set(u32::try_from(dice.roll(4)).unwrap());
                        let was = d.state.borrow().clone();
                        let r = d.sync();
                        d.left.set(u32::MAX);
                        if r.is_ok() && dice.roll(2) == 0 && std::env::var("NOLOST").is_err() {
                            d.state.replace(was);
                            d.took_all();
                        } // ended before its state was saved
                    } else {
                        _ = d.sync();
                    }
                }
                _ => {
                    let to = &devices[(i + 1 + usize::try_from(dice.roll(2)).unwrap()) % 3];
                    carry(d, to, |name| name.starts_with("blobs/") || dice.roll(4) > 0);
                }
            }
        }
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| settled(&all)));
        if ok.is_err() {
            more += 1;
            if eg.len() < 6 {
                eg.push(format!("{seed} never ends"));
            }
            continue;
        }
        let held: BTreeSet<String> =
            devices[0].holds(MEMORY).unwrap().lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
        let miss: Vec<_> = (&lines - &out).difference(&held).cloned().collect();
        if !miss.is_empty() {
            lost_l += 1;
            if eg.len() < 6 {
                eg.push(format!("{seed} lines {miss:?}"));
            }
        }
        back += u32::from(!held.is_disjoint(&out));
        let g = games(&devices[0].holds(PREP).unwrap());
        if !logged.is_subset(&g) {
            lost_g += 1;
            if eg.len() < 6 {
                eg.push(format!("{seed} games {:?}", logged.difference(&g).collect::<Vec<_>>()));
            }
        }
        let there: BTreeSet<String> = devices[0]
            .items
            .borrow()
            .iter()
            .filter(|(k, _)| k.starts_with(DECK))
            .map(|(_, (b, _))| String::from_utf8(b.clone()).unwrap())
            .collect();
        if !(&decks.all - &decks.over).is_subset(&there) {
            lost_d += 1;
            if eg.len() < 6 {
                eg.push(format!(
                    "{seed} decks {:?}",
                    (&decks.all - &decks.over).difference(&there).collect::<Vec<_>>()
                ));
            }
        }
        let kept: String = devices.iter().flat_map(|d| d.aside.borrow().clone()).collect::<Vec<_>>().join("|")
            + "|"
            + &devices[0].holds(VOICE).unwrap();
        if (&voices.all - &voices.over).iter().any(|v| !kept.contains(v.as_str())) {
            lost_v += 1;
            if eg.len() < 6 {
                eg.push(format!("{seed} voice"));
            }
        }
    }
    println!(
        "CRITIC of {count}: lines gone {lost_l}, games gone {lost_g}, decks gone {lost_d}, voice gone {lost_v}, taken-out lines back {back}, never ends {more}; {eg:?}"
    );
}
