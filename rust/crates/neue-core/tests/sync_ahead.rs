//! A sync with a folder on a slow disk: what is about to be written is given to the store and to this device some at a time, to wait for
//! together, and nothing is told of before it is there (`FlushedTogetherTest`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

use neue_core::sync::hash_order::HashOrdered;
use neue_core::sync::sha256;
use neue_core::sync::sync::{LocalItem, SyncError, SyncLocal, SyncReport, SyncState, SyncStore, Version};
use neue_core::sync::sync_engine::SyncEngine;

#[derive(Default)]
struct Scene {
    near: bool,
    store: RefCell<BTreeMap<String, Vec<u8>>>,
    here: RefCell<BTreeMap<String, Vec<u8>>>,
    did: RefCell<Vec<String>>,
    /// What was read of the place, and how much was about to come at once.
    read: RefCell<Vec<String>>,
    most: Cell<usize>,
    /// The content whose reading fails.
    gone: Cell<Option<usize>>,
}

impl Scene {
    fn does(&self, what: impl Into<String>) {
        self.did.borrow_mut().push(what.into());
    }
    fn sync(&self, device: &str) -> Result<SyncReport, SyncError> {
        let clock = || 1_000;
        let engine = SyncEngine { store: self, local: self, device, device_name: device, clock: &clock };
        engine.run(&SyncState::new(device), None).map(|(_, report)| report)
    }
}

impl SyncStore for Scene {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(self.store.borrow().keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.read.borrow_mut().push(name.into());
        let gone = self.gone.get().map(|n| format!("blobs/{}", sha256::hex(&text(n))));
        if gone.as_deref() == Some(name) {
            Err(SyncError::said("cut off"))
        } else {
            Ok(self.store.borrow().get(name).cloned())
        }
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.does(if name.starts_with("devices/") { "list" } else { "sent" });
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn near(&self) -> bool {
        self.near
    }
    fn ahead(&self, files: Vec<(String, Vec<u8>)>) {
        assert!(files.iter().all(|(name, bytes)| *name == format!("blobs/{}", sha256::hex(bytes))));
        self.does(format!("{} ahead", files.len()));
    }
    fn settle(&self) {
        self.does("place settled");
    }
    fn delete(&self, _: &str) -> Result<(), SyncError> {
        Ok(())
    }
}

impl SyncLocal for Scene {
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        Ok(self.here.borrow().iter().map(|(k, b)| (k.clone(), LocalItem::of(b.clone(), 500))).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        self.does("put");
        self.here.borrow_mut().insert(path.into(), bytes.expect("nothing is deleted").to_vec());
        Ok(())
    }
    fn keep_copy(&self, _: &str, _: &[u8], _: &str) -> Result<bool, SyncError> {
        Ok(false)
    }
    fn took(&self, _: &str, _: &Version) {
        self.does("took");
    }
    fn coming(&self, files: Vec<(String, Vec<u8>)>) -> Vec<String> {
        let here = self.here.borrow();
        assert!(files.iter().all(|(path, _)| !here.contains_key(path)), "none is in its place yet");
        self.most.set(self.most.get().max(files.iter().map(|(_, bytes)| bytes.len()).sum()));
        self.does(format!("{} coming", files.len()));
        Vec::new()
    }
    fn settle(&self) {
        self.does("settled");
    }
    fn sync_guide_art(
        &self,
        _: &dyn SyncStore,
        _: &HashOrdered<Version>,
        _: Option<&HashSet<String>>,
    ) -> Result<(), SyncError> {
        self.does("art");
        Ok(())
    }
}

const MANY: usize = 70;

fn text(n: usize) -> Vec<u8> {
    format!("- made-up note {n}\n").into_bytes()
}

/// A store that another device filled, and this one with nothing in it.
fn filled(near: bool) -> Scene {
    let other = Scene { near, ..Scene::default() };
    other.here.borrow_mut().extend((0..MANY).map(|n| (format!("ai/decks/d{n:02}.md"), text(n))));
    other.sync("d1").expect("sent");
    if near {
        let did = other.did.take();
        let ahead: Vec<&String> = did.iter().filter(|what| what.ends_with(" ahead")).collect();
        assert_eq!(ahead, ["32 ahead", "32 ahead", "6 ahead"]);
        let sent = did.iter().rposition(|what| what == "sent").expect("sent");
        let settled = did.iter().rposition(|what| what == "place settled").expect("settled");
        let list = did.iter().position(|what| what == "list").expect("a list");
        assert!(sent < settled && settled < list, "the list speaks only of what is there");
    }
    Scene { near, store: RefCell::new(other.store.take()), ..Scene::default() }
}

/// Whether each thing put is on the disk before the list that tells of it, and before anything else ends.
fn settled_after_the_last(did: &[String]) -> bool {
    let last = |of: &str| did.iter().rposition(|what| what == of);
    last("settled") > last("put")
        && did.iter().position(|what| what == "list").is_none_or(|list| last("put") < Some(list))
}

#[test]
fn what_comes_is_waited_for_some_at_a_time_and_told_of_after() {
    let scene = filled(true);
    let report = scene.sync("d2").expect("received");
    assert_eq!((report.received, scene.here.borrow().len()), (70, MANY));
    let did = scene.did.take();
    let coming: Vec<&String> = did.iter().filter(|what| what.ends_with(" coming")).collect();
    assert_eq!(coming, ["32 coming", "32 coming", "6 coming"]);
    assert!(settled_after_the_last(&did), "{did:?}");
    // So is what a book's artwork, and what mends another's, puts here after the steps.
    let art = did.iter().position(|what| what == "art").expect("the artwork is looked at");
    assert_eq!(did[art + 1], "settled", "{did:?}");
    // Each part is settled before the next is looked at.
    let next = did.iter().enumerate().filter(|(_, what)| what.ends_with(" coming")).skip(1);
    assert!(next.clone().count() == 2 && next.into_iter().all(|(at, _)| did[at - 1] == "settled"), "{did:?}");
}

/// Ended half-way, what is in its place is on the disk and written down, and the next sync takes the rest.
#[test]
fn a_sync_cut_off_settles_what_came() {
    let scene = filled(true);
    scene.gone.set(Some(40));
    assert!(scene.sync("d2").is_err());
    let (came, did) = (scene.here.borrow().len(), scene.did.take());
    assert!((1..MANY).contains(&came), "{came}");
    assert_eq!(did.iter().filter(|what| *what == "took").count(), came);
    assert!(settled_after_the_last(&did) && !did.contains(&"list".to_string()), "{did:?}");
    scene.gone.set(None);
    let report = scene.sync("d2").expect("the rest");
    assert_eq!(
        (usize::try_from(report.received), report.conflicts, scene.here.borrow().len()),
        (Ok(MANY - came), 0, MANY)
    );
}

/// A place far away has its time taken by the way there: each thing that came is settled before the next is asked for.
#[test]
fn nothing_is_asked_for_ahead_of_a_place_far_away() {
    let scene = filled(false);
    scene.sync("d2").expect("received");
    let did = scene.did.take();
    assert!(!did.iter().any(|what| what.ends_with(" coming") || what.ends_with(" ahead")));
    let puts = did.iter().enumerate().filter(|(_, what)| *what == "put");
    assert!(puts.clone().count() == MANY && puts.into_iter().all(|(at, _)| did[at + 2] == "settled"), "{did:?}");
}

/// Pictures of a presentation: no more of them are held at once than a restore holds, and none is asked for twice, large or not.
#[test]
fn no_more_is_held_ahead_than_there_is_room_for() {
    const MB: usize = 1024 * 1024;
    let sizes = [5, 5, 5, 5, 1, 20, 1, 5, 5, 5, 5, 5];
    let other = Scene { near: true, ..Scene::default() };
    let pictures = sizes
        .iter()
        .enumerate()
        .map(|(n, mb)| (format!("present/p/pictures/{n:02}.png"), format!("{n}").repeat(mb * MB).into_bytes()));
    other.here.borrow_mut().extend(pictures);
    other.sync("d1").expect("sent");
    let scene = Scene { near: true, store: RefCell::new(other.store.take()), ..Scene::default() };
    scene.sync("d2").expect("received");
    assert_eq!(*scene.here.borrow(), other.here.take());
    assert!((1..=16 * MB).contains(&scene.most.get()), "{}", scene.most.get());
    let mut read = scene.read.take();
    read.retain(|name| name.starts_with("blobs/"));
    read.sort();
    let all = read.len();
    read.dedup();
    assert_eq!((read.len(), all), (sizes.len(), sizes.len()), "each once");
}

/// Two books for one deck: what each was is kept beside, and is on the disk before the book that takes their place.
#[test]
fn a_guides_original_is_on_the_disk_before_the_guide_is_replaced() {
    let book = |title: &str| format!(r#"{{"deckId":"d","title":"{title}","chapters":[]}}"#).into_bytes();
    let path = "ai/guides/d.book.json";
    let other = Scene { near: true, ..Scene::default() };
    other.here.borrow_mut().insert(path.into(), book("Lanterns"));
    other.sync("d1").expect("sent");
    let scene = Scene { near: true, store: RefCell::new(other.store.take()), ..Scene::default() };
    scene.here.borrow_mut().insert(path.into(), book("Kites"));
    assert_eq!(scene.sync("d2").expect("both kept").recoveries.len(), 2);
    let did = scene.did.take();
    let puts: Vec<usize> = did.iter().enumerate().filter(|(_, what)| *what == "put").map(|(at, _)| at).collect();
    // The two that are kept beside, and then the book itself.
    assert!(puts.len() == 3 && puts[..2].iter().all(|at| did[at + 1] == "settled"), "{did:?}");
}
