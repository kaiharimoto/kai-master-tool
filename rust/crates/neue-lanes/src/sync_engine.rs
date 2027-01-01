//! `sync-engine`, in the shapes `ParitySyncEngine.kt` wrote Kotlin's answers: its scripts played again, over a store and
//! devices in memory that begin with nothing, and what each step changed.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::sums as sha256;
use neue_core::sync::hash_order::HashOrdered;
use neue_core::sync::sync::{self, LocalItem, SyncError, SyncLocal, SyncReport, SyncState, SyncStore, Version};
use neue_core::sync::sync_engine::{ManifestCache, SyncEngine};
use neue_parity::{from_hex, to_hex};
use serde_json::{Map, Value, json};

use crate::learn::{asked, field, flag, text};

/// A `LinkedHashMap`: a key held keeps its place, one put back comes last.
#[derive(Clone)]
struct Linked<V>(Vec<(String, V)>);

impl<V: Clone> Linked<V> {
    fn get(&self, key: &str) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn put(&mut self, key: &str, value: V) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(held) => held.1 = value,
            None => self.0.push((key.to_string(), value)),
        }
    }

    fn remove(&mut self, key: &str) {
        self.0.retain(|(k, _)| k != key);
    }

    /// What changed since `before`, and what is gone.
    fn moved(&self, before: &Self, same: impl Fn(&V, &V) -> bool, show: impl Fn(&V) -> Value) -> Value {
        let mut out = Map::new();
        for (k, _) in before.0.iter().filter(|(k, _)| self.get(k).is_none()) {
            out.insert(k.clone(), Value::Null);
        }
        for (k, v) in self.0.iter().filter(|(k, v)| before.get(k).is_none_or(|was| !same(was, v))) {
            out.insert(k.clone(), show(v));
        }
        Value::Object(out)
    }
}

type Files = Rc<RefCell<Linked<Vec<u8>>>>;
type Items = Rc<RefCell<Linked<(Vec<u8>, i64)>>>;

fn bytes(text: &str) -> Vec<u8> {
    text.strip_prefix("hex:")
        .map_or_else(|| text.as_bytes().to_vec(), |digits| from_hex(digits).expect("the script's own digits"))
}

fn shown(brief: bool, bytes: &[u8]) -> Value {
    if brief {
        return json!(sha256::hex(bytes)[..12]);
    }
    json!(std::str::from_utf8(bytes).map_or_else(|_| format!("hex:{}", to_hex(bytes)), str::to_string))
}

/// What a device calls the others.
fn name(id: &str) -> &'static str {
    match id {
        "desk" => "Desk",
        "phone" => "Phone é",
        "tab" => " ",
        other => panic!("no such device: {other}"),
    }
}

/// What goes wrong in one sync.
struct Fault<'a>(&'a Value);

impl Fault<'_> {
    fn number(&self, key: &str) -> usize {
        self.0.get(key).and_then(Value::as_u64).map_or(0, |n| usize::try_from(n).expect("a request's number"))
    }

    fn is(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|v| v == true)
    }
}

struct Memory<'a> {
    files: Files,
    items: Items,
    fault: Fault<'a>,
    asked: &'a RefCell<Vec<String>>,
    now: &'a dyn Fn() -> i64,
}

impl Memory<'_> {
    fn request<T>(&self, what: &str, name: &str, done: impl FnOnce() -> T) -> Result<T, SyncError> {
        let short = name.strip_prefix("blobs/").map(|hash| format!("blobs/{}", hash.get(..8).unwrap_or(hash)));
        self.asked.borrow_mut().push(format!("{what} {}", short.as_deref().unwrap_or(name)));
        let at = self.asked.borrow().len();
        if at == self.fault.number("edit") {
            let edited = (bytes(text(self.fault.0, "text")), (self.now)());
            self.items.borrow_mut().put(text(self.fault.0, "path"), edited);
        }
        let gone = || Err(SyncError::said("The store went away."));
        let cut = at == self.fault.number("cut");
        if cut && !self.fault.is("late") {
            return gone();
        }
        let out = done();
        if cut { gone() } else { Ok(out) }
    }
}

impl SyncStore for Memory<'_> {
    fn label(&self) -> String {
        "memory".to_string()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.request("list", folder, || {
            let files = self.files.borrow();
            let within = |(k, _): &(String, Vec<u8>)| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
            let names: Vec<String> = files.0.iter().filter_map(within).collect();
            if self.fault.is("twice") { [names.clone(), names].concat() } else { names }
        })
    }

    fn stamps(&self, folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        self.request("stamps", folder, || {
            let files = self.files.borrow();
            let stamp = |(k, v): &(String, Vec<u8>)| {
                let name = k.strip_prefix(folder)?.strip_prefix('/')?;
                (!k.ends_with("nostamp.json")).then(|| (name.to_string(), sha256::hex(v)[..6].to_string()))
            };
            Some(files.0.iter().filter_map(stamp).collect())
        })
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.request("read", name, || {
            let short = self.fault.is("short") && name.starts_with("blobs/");
            self.files.borrow().get(name).map(|b| if short { b[..b.len() / 2].to_vec() } else { b.clone() })
        })
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        if self.fault.is("half") && self.asked.borrow().len() + 1 == self.fault.number("cut") {
            self.files.borrow_mut().put(name, bytes[..bytes.len() / 2].to_vec());
        }
        self.request("write", name, || self.files.borrow_mut().put(name, bytes.to_vec()))
    }

    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        let files = self.files.borrow();
        let long = |(k, v): &(String, Vec<u8>)| {
            let name = k.strip_prefix(folder)?.strip_prefix('/')?;
            Some((name.to_string(), i64::try_from(v.len()).expect("a length")))
        };
        Some(files.0.iter().filter_map(long).collect())
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.request("delete", name, || self.files.borrow_mut().remove(name))
    }
}

struct Own<'a> {
    brief: bool,
    items: Items,
    lists: &'a RefCell<Vec<i64>>,
    asked: &'a RefCell<Vec<String>>,
    now: &'a dyn Fn() -> i64,
}

impl SyncLocal for Own<'_> {
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.lists.borrow_mut().push(at);
        Ok(())
    }

    fn published(&self, at: i64) -> bool {
        self.lists.borrow().contains(&at)
    }

    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let of = |(path, (was, at)): &(String, (Vec<u8>, i64))| {
            let (items, key, was, hash) = (self.items.clone(), path.clone(), was.clone(), sha256::hex(was));
            // Its bytes are those it holds when they are asked for.
            let bytes = move || Ok(items.borrow().get(&key).map_or_else(|| was.clone(), |(b, _)| b.clone()));
            (path.clone(), LocalItem { hash, at: *at, bytes: Rc::new(bytes) })
        };
        Ok(self.items.borrow().0.iter().map(of).collect())
    }

    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        match bytes {
            None => self.items.borrow_mut().remove(path),
            Some(bytes) => {
                let now = (self.now)();
                self.items.borrow_mut().put(path, (bytes.to_vec(), now));
            }
        }
        Ok(())
    }

    fn sync_guide_art(
        &self,
        _: &dyn SyncStore,
        agreed: &HashOrdered<Version>,
        known: Option<&HashSet<String>>,
    ) -> Result<(), SyncError> {
        let known = known.map_or_else(|| "null".to_string(), |k| k.len().to_string());
        self.asked.borrow_mut().push(format!("art {} {known}", agreed.entries().len()));
        Ok(())
    }

    fn keep_aside(&self, path: &str, bytes: &[u8], from: &str) -> Result<bool, SyncError> {
        let content = shown(self.brief, bytes);
        self.asked.borrow_mut().push(format!("aside {path} from {from}: {}", content.as_str().unwrap_or_default()));
        Ok(!path.starts_with("ai/mail/"))
    }

    fn keep_copy(&self, path: &str, bytes: &[u8], from: &str) -> Result<bool, SyncError> {
        if !path.starts_with("decks/") {
            return Ok(false);
        }
        self.asked.borrow_mut().push(format!("copy {path} from {from}"));
        let copy = format!("{}-copy.json", path.strip_suffix(".json").unwrap_or(path));
        let now = (self.now)();
        self.items.borrow_mut().put(&copy, (bytes.to_vec(), now));
        Ok(true)
    }
}

/// A copy of a device: its items, its state and the lists it had put into the store since.
type Kept = (Linked<(Vec<u8>, i64)>, SyncState, Vec<i64>);

struct Device {
    skew: i64,
    items: Items,
    state: SyncState,
    /// The lists it put into the store since its state was last saved.
    lists: RefCell<Vec<i64>>,
    cache: Option<ManifestCache>,
    /// The copy of itself it can be put back to.
    kept: Option<Kept>,
}

struct World {
    brief: bool,
    tick: Cell<i64>,
    stores: HashMap<String, Files>,
    devices: HashMap<String, Device>,
}

fn empty<V>() -> Rc<RefCell<Linked<V>>> {
    Rc::new(RefCell::new(Linked(Vec::new())))
}

impl World {
    fn new(brief: bool, tick: i64) -> Self {
        Self { brief, tick: Cell::new(tick), stores: HashMap::new(), devices: HashMap::new() }
    }

    fn store(&mut self, name: &str) -> Files {
        self.stores.entry(name.to_string()).or_insert_with(empty).clone()
    }

    fn device(&mut self, id: &str) -> &mut Device {
        let new = || Device {
            skew: 0,
            items: empty(),
            state: SyncState::new(id),
            lists: RefCell::default(),
            cache: None,
            kept: None,
        };
        self.devices.entry(id.to_string()).or_insert_with(new)
    }

    fn step(&mut self, step: &Value) -> Value {
        let at = |i: usize| step[i].as_str().unwrap_or_else(|| panic!("no text at {i}: {step}"));
        match at(0) {
            "put" => {
                let device = self.device(at(1));
                let (items, skew) = (device.items.clone(), device.skew);
                self.tick.set(self.tick.get() + 1);
                items.borrow_mut().put(at(2), (bytes(at(3)), self.tick.get().wrapping_add(skew)));
            }
            "del" => self.device(at(1)).items.borrow_mut().remove(at(2)),
            "skew" => self.device(at(1)).skew = step[2].as_i64().expect("a time"),
            "cache" => self.device(at(1)).cache = Some(ManifestCache::default()),
            "forget" => self.device(at(1)).state = SyncState::new(at(1)),
            "keep" => {
                let device = self.device(at(1));
                device.kept =
                    Some((device.items.borrow().clone(), device.state.clone(), device.lists.borrow().clone()));
            }
            "back" => {
                let device = self.device(at(1));
                let (items, state, lists) = device.kept.clone().expect("a copy was kept");
                *device.items.borrow_mut() = items;
                device.state = state;
                device.lists.replace(lists);
            }
            "plant" => self.store(at(1)).borrow_mut().put(at(2), bytes(at(3))),
            "drop" => self.store(at(1)).borrow_mut().remove(at(2)),
            "copy" => {
                let from = self.store(at(1)).borrow().clone();
                let to = self.store(at(2));
                for (k, v) in from.0.iter().filter(|(k, _)| k != at(3)) {
                    to.borrow_mut().put(k, v.clone());
                }
            }
            "sync" => return self.sync(at(1), at(2), Fault(&step[3])),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }

    fn sync(&mut self, id: &str, store: &str, fault: Fault) -> Value {
        let brief = self.brief;
        let files = self.store(store);
        let forgets = fault.is("forgets");
        let mut device = self.devices.remove(id).unwrap_or_else(|| {
            self.device(id);
            self.devices.remove(id).expect("just made")
        });
        let (before, had) = (files.borrow().clone(), device.items.borrow().clone());
        let asked = RefCell::new(Vec::new());
        let (tick, skew) = (&self.tick, device.skew);
        let now = || {
            tick.set(tick.get() + 1);
            tick.get().wrapping_add(skew)
        };
        let memory = Memory { files: files.clone(), items: device.items.clone(), fault, asked: &asked, now: &now };
        let own = Own { brief, items: device.items.clone(), lists: &device.lists, asked: &asked, now: &now };
        let engine = SyncEngine { store: &memory, local: &own, device: id, device_name: name(id), clock: &now };
        let end = outcome(engine.run(&device.state, device.cache.as_mut()).map(|(state, done)| {
            let text = sync::encode(&state).expect("a state is written");
            if !forgets {
                device.state = state;
                device.lists.borrow_mut().clear();
            }
            json!([shown(brief, text.as_bytes()), report(&done)])
        }));
        let same = |a: &(Vec<u8>, i64), b: &(Vec<u8>, i64)| a == b;
        let here = device.items.borrow().moved(&had, same, |(b, at)| json!([shown(brief, b), at]));
        let store = files.borrow().moved(&before, |a, b| a == b, |b| shown(brief, b));
        self.devices.insert(id.to_string(), device);
        json!({ "end": end, "asked": asked.into_inner(), "here": here, "store": store })
    }
}

/// `ParitySync.outcome`.
pub fn outcome(of: Result<Value, SyncError>) -> Value {
    match of {
        Ok(value) => json!({ "ok": value }),
        Err(SyncError::Said(words) | SyncError::Busy(words, _) | SyncError::SignIn(words)) => json!({ "said": words }),
        Err(SyncError::Fault(_)) => json!({ "fault": true }),
    }
}

fn report(r: &SyncReport) -> Value {
    json!([
        r.sent,
        r.received,
        r.merged,
        r.conflicts,
        r.copies,
        r.at,
        r.devices,
        r.recoveries,
        r.guide_peers,
        r.presentation_peers,
        r.peer_names,
        r.nothing(),
        r.aside,
        r.unread
    ])
}

/// `sync-engine`.
pub fn sync_engine(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "script" => {
            let mut world = World::new(flag(input, "brief"), 0);
            let steps = field(input, "steps").as_array().expect("steps");
            Value::Array(steps.iter().map(|s| world.step(s)).collect())
        }
        "next" => {
            let long = |key: &str| field(input, key).as_i64().expect("a time");
            let mut world = World::new(false, long("tick"));
            let files = world.store("s");
            for (k, v) in crate::learn::pairs(input, "store") {
                files.borrow_mut().put(&k, bytes(&v));
            }
            let id = text(input, "device");
            let device = world.device(id);
            device.skew = long("skew");
            device.state = sync::decode(text(input, "state")).expect("Kotlin's own state");
            for (k, v) in field(input, "here").as_object().expect("items") {
                let item = (bytes(v[0].as_str().expect("a file")), v[1].as_i64().expect("a time"));
                device.items.borrow_mut().put(k, item);
            }
            world.step(&json!(["sync", id, "s", {}]))
        }
        other => panic!("no such question: {other}"),
    })
}
