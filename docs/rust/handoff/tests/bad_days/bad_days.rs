//! The services' bad days, played against `server.py` (see `README.md`). Copied into `rust/crates/neue-net/tests/` to run:
//! `BAD_DAYS=http://127.0.0.1:PORT PLAN=…/plan.txt OUT=…/rust.txt cargo test -p neue-net --test bad_days`.
#![allow(clippy::pedantic)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use neue_core::sync::cloud_sign_in::{self as sign_in, CloudClient, CloudTokens, DRIVE};
use neue_core::sync::cloud_stores::GoogleDriveStore;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{LocalItem, SyncError, SyncLocal, SyncReport, SyncState, SyncStore, Version, decode};
use neue_core::sync::sync_engine::{ManifestCache, SyncEngine};
use neue_core::sync::web_dav_store::WebDavStore;
use neue_net::places::Carrier;

/// The app's own carrier, with Google's two hosts at the made-up one.
struct Way {
    base: String,
    carrier: Carrier,
}

impl Http for Way {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let mut request = request.clone();
        for of in ["https://www.googleapis.com", "https://oauth2.googleapis.com"] {
            if let Some(rest) = request.url.strip_prefix(of) {
                request.url = format!("{}{rest}", self.base);
            }
        }
        self.carrier.send(&request)
    }
}

struct Device {
    id: &'static str,
    items: RefCell<BTreeMap<String, (Vec<u8>, i64)>>,
    copies: Cell<u32>,
    aside: Cell<u32>,
    state: RefCell<SyncState>,
    taken: RefCell<Vec<(String, Version)>>,
    sent: RefCell<Vec<i64>>,
    known: RefCell<ManifestCache>,
}

impl SyncLocal for Device {
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        Ok(self.items.borrow().iter().map(|(k, (b, at))| (k.clone(), LocalItem::of(b.clone(), *at))).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        match bytes {
            Some(b) => _ = self.items.borrow_mut().insert(path.into(), (b.to_vec(), 0)),
            None => _ = self.items.borrow_mut().remove(path),
        }
        Ok(())
    }
    fn keep_copy(&self, _: &str, _: &[u8], _: &str) -> Result<bool, SyncError> {
        self.copies.set(self.copies.get() + 1);
        Ok(true)
    }
    fn keep_aside(&self, _: &str, _: &[u8], _: &str) -> Result<bool, SyncError> {
        self.aside.set(self.aside.get() + 1);
        Ok(true)
    }
    fn publishes(&self, at: i64) -> Result<(), SyncError> {
        self.sent.borrow_mut().push(at);
        Ok(())
    }
    fn published(&self, at: i64) -> bool {
        self.sent.borrow().contains(&at)
    }
    fn took(&self, path: &str, version: &Version) {
        self.taken.borrow_mut().push((path.into(), version.clone()));
    }
}

impl Device {
    fn new(id: &'static str) -> Self {
        Self {
            id,
            items: RefCell::default(),
            copies: Cell::default(),
            aside: Cell::default(),
            state: RefCell::new(SyncState::new(id)),
            taken: RefCell::default(),
            sent: RefCell::default(),
            known: RefCell::default(),
        }
    }
    fn put(&self, path: &str, text: &str, now: i64) {
        self.items.borrow_mut().insert(path.into(), (text.into(), now));
    }
    fn holds(&self) -> BTreeMap<String, String> {
        self.items.borrow().iter().map(|(k, (b, _))| (k.clone(), String::from_utf8_lossy(b).into_owned())).collect()
    }
    fn run(&self, store: &dyn SyncStore, now: i64) -> Result<SyncReport, SyncError> {
        let clock = || now;
        let engine = SyncEngine { store, local: self, device: self.id, device_name: self.id, clock: &clock };
        let mut state = self.state.borrow().clone();
        for (path, version) in self.taken.borrow().iter() {
            state.items.0.retain(|(p, _)| p != path);
            state.items.0.push((path.clone(), version.clone()));
        }
        let (next, report) = engine.run(&state, Some(&mut self.known.borrow_mut()))?;
        self.state.replace(next);
        self.taken.borrow_mut().clear();
        self.sent.borrow_mut().clear();
        Ok(report)
    }
}

struct Play<'a> {
    way: &'a Way,
    service: &'a str,
    now: Cell<i64>,
    desk: Device,
    phone: Device,
}

impl Play<'_> {
    fn ctl(&self, what: &str) -> String {
        let r = self.way.carrier.send(&Request::new("GET", format!("{}/ctl/{what}", self.way.base))).expect("the server");
        r.text()
    }

    fn sync(&self, d: &Device) -> Result<SyncReport, SyncError> {
        self.now.set(self.now.get() + 1_000);
        let now = self.now.get();
        if self.service == "dav" {
            let store = WebDavStore::new(self.way, &format!("{}/dav", self.way.base), "rowan", "made up", "WebDAV");
            return d.run(&store, now);
        }
        let client = CloudClient { id: "an-id", secret: "" };
        let held: RefCell<Option<String>> = RefCell::default();
        let token = || {
            if let Some(t) = &*held.borrow() {
                return Ok(t.clone());
            }
            let old: CloudTokens = decode(r#"{"refresh":"r"}"#).expect("tokens");
            let t = sign_in::refresh(self.way, &DRIVE, &client, &old, now)?.access;
            held.replace(Some(t.clone()));
            Ok(t)
        };
        d.run(&GoogleDriveStore::new(self.way, &token, ""), now)
    }

    fn begin(way: &Way, service: &'static str) -> Play<'static>
    where
        Self: Sized,
    {
        let way: &'static Way = unsafe_free(way);
        let p = Play { way, service, now: Cell::new(1_000_000), desk: Device::new("d1desk00000"), phone: Device::new("d2phone0000") };
        p.ctl("reset");
        let t = p.now.get();
        for deck in ["a", "b", "c", "d"] {
            p.desk.put(&format!("decks/{deck}.json"), &format!("{{\"name\":\"{deck}1\"}}"), t);
        }
        p.desk.put("webs/w.json", r#"{"k":1}"#, t);
        p.desk.put("prefs/neue.json", r#"{"k":1}"#, t);
        p.desk.put("ai/MEMORY.md", "- One.\n", t);
        p.desk.put("ai/SOUL.md", "Kind.", t);
        for d in [&p.desk, &p.phone, &p.desk] {
            p.sync(d).expect("a good day");
        }
        assert_eq!(p.desk.holds(), p.phone.holds());
        p.now.set(p.now.get() + 1_000);
        let t = p.now.get();
        p.desk.put("decks/a.json", r#"{"name":"a2"}"#, t);
        p.desk.items.borrow_mut().remove("decks/b.json");
        p.desk.put("decks/e.json", r#"{"name":"e1"}"#, t);
        p.desk.put("prefs/neue.json", r#"{"k":1,"x":2}"#, t);
        p.desk.put("ai/SOUL.md", "Kinder.", t);
        p.phone.put("decks/c.json", r#"{"name":"c2"}"#, t);
        p.phone.items.borrow_mut().remove("decks/d.json");
        p.phone.put("decks/f.json", r#"{"name":"f1"}"#, t);
        p.phone.put("prefs/neue.json", r#"{"k":1,"y":3}"#, t);
        p.phone.put("ai/MEMORY.md", "- One.\n- Two.\n", t);
        p
    }

    /// Four syncs while things go wrong, each with what it said and how much it asked.
    fn bad(&self) -> String {
        let mut out = String::new();
        let mut was = 0;
        for d in [&self.desk, &self.phone, &self.desk, &self.phone] {
            let said = match self.sync(d) {
                Ok(_) => "ok".to_string(),
                Err(SyncError::Said(why)) => format!("said: {why}"),
                Err(SyncError::Fault(why)) => format!("FAULT: {why}"),
            };
            let asked = self.ctl("trace").len() - 1;
            let _ = write!(out, " | {} {said}", asked - was);
            was = asked;
        }
        out
    }

    /// Whether all is well once the service is: what is lost, brought back, or made anew.
    fn after(&self) -> String {
        self.ctl("heal");
        let want: BTreeMap<String, &str> = [
            ("decks/a.json", r#"{"name":"a2"}"#),
            ("decks/c.json", r#"{"name":"c2"}"#),
            ("decks/e.json", r#"{"name":"e1"}"#),
            ("decks/f.json", r#"{"name":"f1"}"#),
            ("webs/w.json", r#"{"k":1}"#),
            ("ai/MEMORY.md", "- One.\n- Two.\n"),
            ("ai/SOUL.md", "Kinder."),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let mut wrong = String::new();
        for _ in 0..3 {
            for d in [&self.desk, &self.phone] {
                if let Err(why) = self.sync(d) {
                    wrong = format!("{} stands: {why}", d.id);
                }
            }
        }
        for d in [&self.desk, &self.phone] {
            let mut has = d.holds();
            let prefs = has.remove("prefs/neue.json").unwrap_or_default();
            if !["\"k\":1", "\"x\":2", "\"y\":3"].iter().all(|k| prefs.contains(k)) {
                let _ = write!(wrong, " {} prefs {prefs}", d.id);
            }
            for (path, text) in &want {
                match has.remove(path) {
                    None => _ = write!(wrong, " {} LOST {path}", d.id),
                    Some(t) if t.trim_ascii_end() != text.trim_ascii_end() => _ = write!(wrong, " {} {path} is {t:?}", d.id),
                    Some(_) => {}
                }
            }
            for path in has.keys() {
                let _ = write!(wrong, " {} BACK {path}", d.id);
            }
            if d.copies.get() + d.aside.get() > 0 {
                let _ = write!(wrong, " {} copies {} aside {}", d.id, d.copies.get(), d.aside.get());
            }
        }
        if wrong.is_empty() { "well".into() } else { format!("WRONG {}", wrong.trim_ascii()) }
    }
}

/// The way lives as long as the test.
fn unsafe_free(way: &Way) -> &'static Way {
    Box::leak(Box::new(Way { base: way.base.clone(), carrier: Carrier::web_dav(&way.base).expect("here") }))
}

#[test]
fn the_services_bad_days() {
    let Ok(base) = std::env::var("BAD_DAYS") else { return };
    let plan = std::fs::read_to_string(std::env::var("PLAN").expect("PLAN")).expect("a plan");
    let way = Way { carrier: Carrier::web_dav(&base).expect("here"), base };
    let mut out = String::new();
    for service in ["drive", "dav"] {
        let clean = Play::begin(&way, service);
        clean.ctl("arm?kind=none&type=Z&k=0&persist=0");
        let said = clean.bad();
        let trace = clean.ctl("trace");
        let _ = writeln!(out, "{service} clean {trace}{said} | {}", clean.after());
        for line in plan.lines().filter(|l| l.starts_with(&format!("{service} "))) {
            let part: Vec<&str> = line.split(' ').collect();
            for of in part[2].chars() {
                for k in 0..trace.matches(of).count() {
                    for mode in part[3].chars() {
                        let p = Play::begin(&way, service);
                        p.ctl(&format!("arm?kind={}&type={of}&k={k}&persist={}", part[1], i32::from(mode == '+')));
                        let said = p.bad();
                        let hit = p.ctl("trace").starts_with('+');
                        let _ = writeln!(out, "{service} {} {of}{k}{mode} {}{said} | {}", part[1], if hit { "hit" } else { "miss" }, p.after());
                    }
                }
            }
        }
    }
    std::fs::write(std::env::var("OUT").expect("OUT"), out).expect("written");
}
