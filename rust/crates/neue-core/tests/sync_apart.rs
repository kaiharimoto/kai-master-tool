//! B900 (`docs/rust/BUGS.md`): two devices that each send a change to the same thing before either sees the other's. Each has a
//! copy of the store of its own here, as a synced folder's program keeps one, and what one wrote reaches the others when it is
//! carried.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use neue_core::json::parse_strict;
use neue_core::kotlinx::Map;
use neue_core::sync::guide_history::GuideHistory;
use neue_core::sync::sha256;
use neue_core::sync::sync::{
    LocalItem, Manifest, SyncError, SyncLocal, SyncReport, SyncState, SyncStore, Version, decode, encode,
};
use neue_core::sync::sync_engine::SyncEngine;
use neue_core::sync::sync_plan::{LocalMeta, Step, plan};
use neue_core::sync::taken::{self, Taken, Undone, Was};

type Files = BTreeMap<String, Vec<u8>>;

const MEMORY: &str = "ai/MEMORY.md";
const DECK: &str = "decks/lanterns.json";
const PREP: &str = "prefs/prep.json";
const VOICE: &str = "ai/SOUL.md";
const SETTINGS: &str = "prefs/neue.json";

struct Device {
    name: &'static str,
    items: RefCell<BTreeMap<String, (Vec<u8>, i64)>>,
    store: RefCell<Files>,
    state: RefCell<SyncState>,
    aside: RefCell<Vec<String>>,
    /// What came in a sync that ended early, which the app writes down as it comes.
    taken: RefCell<Vec<Taken>>,
    undone: RefCell<Vec<Undone>>,
    /// The lists it put into its store since its state was last saved.
    sent: RefCell<Vec<i64>>,
    /// How many of the store's requests are answered before it goes away.
    left: Cell<u32>,
    /// How many are answered before one is not, and then all of them again.
    blip: Cell<Option<u32>>,
    now: Cell<i64>,
    /// The app ends as the next thing is deleted here: before it is, or after.
    falls: Cell<Option<bool>>,
    /// The copy it has just made.
    copied: RefCell<Option<(String, Vec<u8>)>>,
    /// The same as the next thing is written here.
    ends: Cell<Option<bool>>,
    /// What the person writes here as the next content is fetched.
    meanwhile: RefCell<Option<(&'static str, &'static str)>>,
    /// It is an app of before, from now on.
    before: Cell<bool>,
}

impl SyncStore for Device {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.asked()?;
        let store = self.store.borrow();
        let within = |k: &String| Some(k.strip_prefix(folder)?.strip_prefix('/')?.to_string());
        Ok(store.keys().filter_map(within).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.asked()?;
        if let Some((path, text)) = self.meanwhile.borrow_mut().take_if(|_| name.starts_with("blobs/")) {
            self.put(path, Some(text));
        }
        Ok(self.store.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.asked()?;
        self.store.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.store.borrow_mut().remove(name);
        Ok(())
    }
}

impl SyncLocal for Device {
    fn app(&self) -> Option<&str> {
        (!self.before.get()).then_some("1")
    }
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        Ok(self.items.borrow().iter().map(|(k, (b, at))| (k.clone(), LocalItem::of(b.clone(), *at))).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        if let Some(after) = self.falls.get().filter(|_| bytes.is_none()) {
            self.falls.set(None);
            if after {
                self.put(path, None);
            }
            return Err(SyncError::said("The app was ended."));
        }
        if let Some(after) = self.ends.take() {
            if after {
                self.put(path, bytes.map(|b| std::str::from_utf8(b).expect("words")));
            }
            return Err(SyncError::said("The app was ended."));
        }
        self.put(path, bytes.map(|b| std::str::from_utf8(b).expect("words")));
        Ok(())
    }
    fn keep_copy(&self, path: &str, bytes: &[u8], _: &str) -> Result<bool, SyncError> {
        let copy = format!("{path}.{}", &sha256::hex(bytes)[..8]);
        self.put(&copy, Some(std::str::from_utf8(bytes).expect("words")));
        self.copied.replace(Some((copy, bytes.to_vec())));
        Ok(true)
    }
    fn copied(&self) -> Option<(String, Vec<u8>)> {
        self.copied.take()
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
            before: Cell::new(false),
            name,
            items,
            store,
            state,
            aside: RefCell::default(),
            taken: RefCell::default(),
            undone: RefCell::default(),
            sent: RefCell::default(),
            left: Cell::new(u32::MAX),
            blip: Cell::default(),
            now: Cell::new(1_000),
            falls: Cell::default(),
            copied: RefCell::default(),
            ends: Cell::default(),
            meanwhile: RefCell::default(),
        }
    }

    fn says(&self, path: &str, version: &Version, was: Option<Was>) {
        self.taken.borrow_mut().push(Taken {
            device: String::new(),
            items: Map(vec![(path.into(), version.clone())]),
            last_sync: self.state.borrow().last_sync,
            was: Map(was.into_iter().map(|was| (path.into(), was)).collect()),
        });
    }

    fn asked(&self) -> Result<(), SyncError> {
        if let Some(before) = self.blip.take() {
            let Some(before) = before.checked_sub(1) else { return Err(SyncError::said("The store did not answer.")) };
            self.blip.set(Some(before));
        }
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 0 { Err(SyncError::said("The store went away.")) } else { Ok(()) }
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
        let mut state = self.state.borrow().clone();
        self.undone.replace(taken::lay_over(&mut state, self.taken.borrow().iter().cloned()));
        let (next, report) = engine.run(&state, None)?;
        self.state.replace(next);
        self.taken.borrow_mut().clear();
        self.sent.borrow_mut().clear();
        Ok(report)
    }

    fn list(&self, of: &str) -> Manifest {
        let bytes = self.store.borrow()[&format!("devices/{}.json", of.to_lowercase())].clone();
        decode(&String::from_utf8(bytes).expect("words")).expect("a list")
    }

    /// What an app of before B900 made of this: its own versions of what is no guide say nothing of what they came from.
    fn as_before(&self) {
        let device = self.name.to_lowercase();
        let (mut list, mut state) = (self.list(self.name), self.state.borrow().clone());
        for (_, v) in list.items.0.iter_mut().chain(&mut state.items.0).filter(|(_, v)| v.device == device) {
            v.guide = None;
        }
        self.before.set(true);
        list.lines = None;
        self.state.replace(state);
        let text = encode(&list).expect("written");
        self.store.borrow_mut().insert(format!("devices/{device}.json"), text.into_bytes());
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
            let all: Vec<_> = devices
                .iter()
                .map(|d| {
                    held(d)
                        .into_iter()
                        .map(|(p, b)| format!("{p}: {}", String::from_utf8_lossy(&b)))
                        .collect::<Vec<_>>()
                })
                .collect();
            assert!(devices.iter().all(|d| held(d) == held(devices[0])), "they hold the same: {all:#?}");
            return;
        }
    }
    panic!("there is always more to say");
}

/// Two devices that hold `path` as `was`, agreed.
fn two(path: &str, was: &str) -> (Device, Device) {
    let (desk, tablet) = (Device::new("Desk"), Device::new("Tablet"));
    desk.put(path, Some(was));
    settled(&[&desk, &tablet]);
    (desk, tablet)
}

/// Each changes `path` and sends it, neither having seen the other's.
fn both(desk: &Device, tablet: &Device, path: &str, one: Option<&str>, other: Option<&str>) {
    desk.now.set(5_000);
    tablet.now.set(6_000);
    desk.put(path, one);
    tablet.put(path, other);
    desk.sync().expect("a sync");
    tablet.sync().expect("a sync");
}

#[test]
fn what_two_devices_each_sent_unseen_is_all_there() {
    let (desk, tablet) = two(MEMORY, "- one\n- two\n- three\n");
    both(&desk, &tablet, MEMORY, Some("- one\n- two\n- three\n- desk\n"), Some("- two\n- three\n- tablet\n"));
    settled(&[&desk, &tablet]);
    let held = desk.holds(MEMORY).expect("the file");
    let held: BTreeSet<&str> = held.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(held, BTreeSet::from(["- two", "- three", "- desk", "- tablet"]), "what one took out stays out");
}

#[test]
fn one_that_went_back_to_what_stood_before_is_heard() {
    // Both hold Y, made over X. The desk makes W of it, and the tablet goes back to X.
    for tablet_first in [true, false] {
        for (path, x, y, w) in [
            (MEMORY, "- x\n", "- x\n- y\n", "- x\n- y\n- w\n"),
            (DECK, "x", "y", "w"),
            (VOICE, "x", "y", "w"),
            (SETTINGS, r#"{"theme":"dark","n":1}"#, r#"{"theme":"light","n":1}"#, r#"{"theme":"light","n":2}"#),
            (
                PREP,
                r#"{"games":[{"id":"x"}]}"#,
                r#"{"games":[{"id":"x"},{"id":"y"}]}"#,
                r#"{"games":[{"id":"x"},{"id":"y"},{"id":"w"}]}"#,
            ),
        ] {
            let (desk, tablet) = two(path, x);
            desk.put(path, Some(y));
            settled(&[&desk, &tablet]);
            both(&desk, &tablet, path, Some(w), Some(x));
            carried(&[&desk, &tablet]);
            if tablet_first {
                tablet.sync().expect("a sync");
            }
            settled(&[&desk, &tablet]);
            let held = desk.holds(path).expect("there");
            match path {
                MEMORY => assert_eq!(held.lines().filter(|l| !l.is_empty()).collect::<Vec<_>>(), ["- x", "- w"]),
                PREP => assert_eq!(held, r#"{"games":[{"id":"x"},{"id":"w"}]}"#),
                SETTINGS => assert_eq!(held, r#"{"theme":"dark","n":2}"#),
                DECK => assert_eq!(desk.items.borrow().len(), 2, "both versions"),
                _ => {
                    assert!(!desk.aside.borrow().is_empty() || !tablet.aside.borrow().is_empty(), "the other is aside");
                }
            }
        }
    }
}

/// A device put back to an older copy of itself (Before this Neue) that writes one more thing before it syncs again: what stands in
/// the newer list of its own was never taken out (B902).
#[test]
fn a_device_put_back_takes_nothing_out() {
    let prep = |ids: &[&str]| {
        let games: Vec<String> = ids.iter().map(|id| format!(r#"{{"id":"{id}"}}"#)).collect();
        format!(r#"{{"games":[{}]}}"#, games.join(","))
    };
    let lines = |ids: &[&str]| format!("- {}\n", ids.join("\n- "));
    for (path, words) in [(MEMORY, &lines as &dyn Fn(&[&str]) -> String), (PREP, &prep)] {
        let (desk, tablet) = (Device::new("Desk"), Device::new("Tablet"));
        desk.put(path, Some(&words(&["one"])));
        settled(&[&desk, &tablet]);
        let kept = (desk.items.borrow().clone(), desk.state.borrow().clone());
        desk.put(path, Some(&words(&["one", "since"])));
        settled(&[&desk, &tablet]);
        desk.items.replace(kept.0);
        desk.state.replace(kept.1);
        desk.put(path, Some(&words(&["one", "back"])));
        settled(&[&desk, &tablet]);
        for device in [&desk, &tablet] {
            let held = device.holds(path).expect("there");
            assert!(held.contains("since") && held.contains("back"), "{path} on {}: {held}", device.name);
        }
    }
}

/// A list is written down before it goes up: a place that goes away as it is put there never holds one that is not known.
#[test]
fn a_list_is_written_down_before_it_goes_up() {
    for left in 0..20 {
        let desk = Device::new("Desk");
        desk.put(MEMORY, Some("- One\n"));
        desk.left.set(left);
        let ended = desk.sync().is_err();
        let up = desk.store.borrow().contains_key("devices/desk.json");
        assert!(ended && !up, "the list went up, and had not been written down");
        if !desk.sent.borrow().is_empty() {
            return;
        }
    }
    panic!("the place never went away");
}

/// A guide's original is kept because it does not read, and every device has it.
#[test]
fn a_guides_damaged_original_reaches_every_device() {
    let (desk, tablet) = (Device::new("Desk"), Device::new("Tablet"));
    let (original, talk) = ("ai/guide-recovery/fox.book.json/one.json", "present/p.json");
    desk.put(original, Some("{\"title\""));
    settled(&[&desk, &tablet]);
    assert_eq!(tablet.holds(original).as_deref(), Some("{\"title\""));
    desk.put(talk, Some("{\"title\""));
    assert_eq!(desk.sync().expect("synced").unread, [talk]);
    carried(&[&desk, &tablet]);
    assert!(tablet.sync().expect("synced").unread.is_empty());
    assert_eq!(tablet.holds(talk), None, "a presentation that is not whole waits");
}

#[test]
fn two_versions_of_a_deck_are_both_kept_and_once() {
    let (desk, tablet) = two(DECK, "a");
    both(&desk, &tablet, DECK, Some("b"), Some("c"));
    settled(&[&desk, &tablet]);
    let held: Vec<String> = desk.items.borrow().keys().map(|k| desk.holds(k).expect("there")).collect();
    assert_eq!(held, ["c", "b"], "the newer in its place, and one copy of the other");
}

/// What each of `all` holds, a device a line.
fn holdings(all: &[&Device]) -> Vec<String> {
    let of = |d: &&Device| {
        let items = d.items.borrow();
        let held = items.values().map(|(bytes, _)| std::str::from_utf8(bytes).expect("words").to_string());
        held.collect::<Vec<_>>().join(",")
    };
    all.iter().map(of).collect()
}

/// Synced one after another, in `order`, until nothing more can be on its way.
fn rounds(all: &[&Device], order: [usize; 3]) {
    for _ in 0..10 {
        carried(all);
        for at in order {
            all[at].sync().expect("a sync");
            carried(all);
        }
    }
}

const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// Two settle one clash in the same moment, so each makes the same copy, and a third looks on. One changed before the others are heard of again is
/// one deck, as the person made it; one deleted may come back, once and everywhere, for no device may hold a deck that another does not (B1236).
#[test]
fn a_copy_that_two_made_is_the_same_on_every_device_whatever_the_person_does_with_it() {
    for (does, mine, order) in [None, Some("d")]
        .into_iter()
        .flat_map(|does| (0..3).flat_map(move |mine| ORDERS.map(|order| (does, mine, order))))
    {
        let ((desk, tablet), phone) = (two(DECK, "a"), Device::new("Phone"));
        let all = [&desk, &tablet, &phone];
        settled(&all);
        both(&desk, &tablet, DECK, Some("b"), Some("c"));
        carried(&all);
        for d in all {
            d.sync().expect("a sync");
        }
        let Some(at) = all[mine].items.borrow().keys().find(|k| *k != DECK).cloned() else { continue };
        all[mine].now.set(9_000);
        all[mine].put(&at, does);
        rounds(&all, order);
        let held = holdings(&all);
        assert!(held.iter().all(|h| *h == held[0]), "{does:?} on {mine}, {order:?}: {held:?}");
        if does.is_some() {
            assert_eq!(held[0], "c,d", "on {mine}, {order:?}");
        } else {
            assert!(held[0] == "c" || held[0] == "c,b", "on {mine}, {order:?}: {held:?}");
        }
    }
}

/// One settles, and its copy is changed or deleted there before the other settles the same clash. Whatever the third had seen by then, all three
/// end with the same (critic A's probe).
#[test]
fn a_clash_settled_late_leaves_no_device_with_a_deck_of_its_own() {
    for does in [None, Some("d")] {
        for (seen, late, order) in (0..4)
            .flat_map(|seen| [6_100, 90_000].into_iter().flat_map(move |late| ORDERS.map(|order| (seen, late, order))))
        {
            let ((desk, tablet), phone) = (two(DECK, "a"), Device::new("Phone"));
            let all = [&desk, &tablet, &phone];
            settled(&all);
            both(&desk, &tablet, DECK, Some("b"), Some("c"));
            carried(&all);
            desk.sync().expect("a sync");
            let looks = |bit: i32| {
                if seen & bit != 0 {
                    carry(&desk, &phone, |_| true);
                    phone.sync().expect("a sync");
                }
            };
            looks(1);
            let at = desk.items.borrow().keys().find(|k| *k != DECK).cloned().expect("a copy");
            desk.now.set(desk.now.get().max(7_000));
            desk.put(&at, does);
            desk.sync().expect("a sync");
            looks(2);
            tablet.now.set(late);
            tablet.sync().expect("a sync");
            rounds(&all, order);
            let held = holdings(&all);
            assert!(held.iter().all(|h| *h == held[0]), "{does:?}, seen {seen}, at {late}, {order:?}: {held:?}");
        }
    }
}

/// A backup put on a new phone, whose folder has not caught up with a desk that deleted the same long before: what the person put back stays, and is
/// on every device (critic A's probe).
#[test]
fn what_a_backup_put_back_is_not_taken_by_an_older_deletion() {
    for (path, order) in [DECK, MEMORY].into_iter().flat_map(|path| ORDERS.map(|order| (path, order))) {
        let (desk, tablet) = two(path, "a");
        desk.now.set(5_000);
        desk.put(path, None);
        settled(&[&desk, &tablet]);
        let phone = Device::new("Phone");
        phone.now.set(90_000);
        phone.put(path, Some("a"));
        phone.sync().expect("a sync");
        let all = [&desk, &tablet, &phone];
        rounds(&all, order);
        assert_eq!(all.map(|d| d.holds(path)), [(); 3].map(|()| Some("a".to_string())), "{path}, {order:?}");
    }
}

#[test]
fn prep_games_logged_on_both_are_all_there() {
    let game = |ids: &str| {
        format!(
            r#"{{"games":[{}],"active":"e"}}"#,
            ids.split(' ').map(|id| format!(r#"{{"id":"{id}"}}"#)).collect::<Vec<_>>().join(",")
        )
    };
    let (desk, tablet) = two(PREP, &game("a b c"));
    // Once unseen, and once seen before it was sent.
    both(&desk, &tablet, PREP, Some(&game("a b c desk")), Some(&game("a c tablet")));
    settled(&[&desk, &tablet]);
    assert_eq!(desk.holds(PREP).as_deref(), Some(game("a c desk tablet").as_str()));
    desk.put(PREP, Some(&game("a c desk tablet one")));
    tablet.put(PREP, Some(&game("two a c desk tablet")));
    settled(&[&desk, &tablet]);
    assert_eq!(desk.holds(PREP).as_deref(), Some(game("two a c desk tablet one").as_str()));
}

#[test]
fn of_a_file_that_is_one_thing_the_other_version_is_put_aside() {
    let (desk, tablet) = two(VOICE, "a");
    both(&desk, &tablet, VOICE, Some("b"), Some("c"));
    settled(&[&desk, &tablet]);
    assert_eq!(desk.holds(VOICE).as_deref(), Some("c"));
    for d in [&desk, &tablet] {
        let aside = d.aside.borrow();
        assert!(aside.iter().all(|a| a == "Desk: b") && aside.len() <= 1, "{}: {aside:?}", d.name);
    }
    assert_eq!(desk.aside.borrow().len(), 1, "whose version it was has it");
    // A device that meets the store for the first time has nothing to put aside.
    let phone = Device::new("Phone");
    phone.put(VOICE, Some("as it comes"));
    settled(&[&desk, &tablet, &phone]);
    assert!(phone.aside.borrow().is_empty() && phone.holds(VOICE).as_deref() == Some("c"));
}

#[test]
fn an_edit_beats_a_deletion_that_did_not_know_of_it() {
    for (one, other) in [(None, Some("c")), (Some("c"), None)] {
        let (desk, tablet) = two(DECK, "a");
        both(&desk, &tablet, DECK, one, other);
        settled(&[&desk, &tablet]);
        assert_eq!(tablet.holds(DECK).as_deref(), Some("c"));
        assert_eq!(tablet.items.borrow().len(), 1);
    }
}

#[test]
fn one_that_was_away_for_long_gets_the_newest_and_no_copy() {
    let (desk, tablet) = two(DECK, "a");
    let phone = Device::new("Phone");
    settled(&[&desk, &tablet, &phone]);
    // The phone made the version that the others went on from, and then nothing for a long time.
    phone.put(DECK, Some("the phone's"));
    settled(&[&desk, &tablet, &phone]);
    for n in 0..40 {
        let d = [&desk, &tablet][n % 2];
        d.now.set(10_000 + 1_000 * i64::try_from(n).expect("few"));
        d.put(DECK, Some(&format!("version {n}")));
        settled(&[&desk, &tablet]);
    }
    let history =
        desk.list("desk").items.0.iter().find(|(p, _)| p == DECK).and_then(|(_, v)| v.guide.clone()).expect("one");
    assert!(history.bases.len() == 16 && history.seen.0.len() == 3, "{history:?}");
    settled(&[&desk, &tablet, &phone]);
    assert_eq!((phone.items.borrow().len(), phone.holds(DECK).as_deref()), (1, Some("version 39")));
}

#[test]
fn beside_an_app_of_before_nothing_is_taken_for_a_conflict_that_may_be_none() {
    let (desk, tablet) = two(DECK, "a");
    tablet.as_before();
    // The desk's own version, which the tablet's app goes on from without a word of it, and the desk's next after that.
    desk.put(DECK, Some("b"));
    settled(&[&desk, &tablet]);
    tablet.now.set(20_000);
    tablet.put(DECK, Some("c"));
    tablet.sync().expect("a sync");
    tablet.as_before();
    carried(&[&desk, &tablet]);
    desk.sync().expect("a sync");
    assert_eq!((desk.items.borrow().len(), desk.holds(DECK).as_deref()), (1, Some("c")));
    // The same where a third, of now, went on from the old app's: what was before that is not known, and is not guessed.
    let phone = Device::new("Phone");
    let was = Device::new("Was");
    desk.put(DECK, Some("d"));
    settled(&[&desk, &tablet, &phone, &was]);
    was.now.set(30_000);
    was.put(DECK, Some("e"));
    was.sync().expect("a sync");
    was.as_before();
    carry(&was, &phone, |_| true);
    phone.now.set(40_000);
    phone.sync().expect("a sync");
    phone.put(DECK, Some("f"));
    phone.sync().expect("a sync");
    carry(&phone, &desk, |_| true);
    desk.store.borrow_mut().remove("devices/was.json");
    desk.sync().expect("a sync");
    assert_eq!((desk.items.borrow().len(), desk.holds(DECK).as_deref()), (1, Some("f")));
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

#[test]
fn whatever_the_order_nothing_that_was_written_is_gone() {
    let mut back = 0;
    for seed in 1..=240 {
        // In every other play the contents arrive before the lists that name them, as the apps send them. Where they do not, what
        // two edits both began from may not be there, and a line taken out is then rather kept.
        let whole = seed % 2 == 0;
        let mut dice = Dice(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15));
        let devices = [Device::new("Desk"), Device::new("Tablet"), Device::new("Phone")];
        let all: Vec<&Device> = devices.iter().collect();
        devices[0].put(MEMORY, Some("- first\n"));
        devices[0].put(DECK, Some("first"));
        settled(&all);
        let (mut decks, mut lines, mut out) =
            (Made::default(), BTreeSet::from(["- first".to_string()]), BTreeSet::new());
        // What each did last, which it may take back.
        let mut last: [Option<(&str, String, String)>; 3] = Default::default();
        // The decks gone back to: as good as new to one who saw what came after, and no change at all to one who did not.
        let mut taken_up = BTreeSet::new();
        for n in 0..dice.roll(60) {
            let i = usize::try_from(dice.roll(3)).expect("one of three");
            let d = &devices[i];
            d.now.set(d.now.get() + i64::try_from(dice.roll(500)).expect("small"));
            match dice.roll(11) {
                0..=1 => {
                    let line = format!("- line {n}");
                    let was = d.holds(MEMORY).expect("there");
                    let now = format!("{was}{line}\n");
                    d.put(MEMORY, Some(&now));
                    lines.insert(line);
                    last[i] = Some((MEMORY, was, now));
                }
                2 => {
                    let held = d.holds(MEMORY).expect("there");
                    let gone = held.lines().find(|_| dice.roll(3) == 0).unwrap_or("- first").to_string();
                    d.put(MEMORY, Some(&held.replace(&format!("{gone}\n"), "")));
                    out.insert(gone);
                }
                3..=4 => {
                    let (was, made) = (d.holds(DECK).expect("there"), format!("deck {n}"));
                    decks.over.insert(was.clone());
                    d.put(DECK, Some(&made));
                    decks.all.insert(made.clone());
                    last[i] = Some((DECK, was, made));
                }
                5 => {
                    // Undone, where nothing came to it since.
                    let Some((path, was, now)) =
                        last[i].take().filter(|(path, _, now)| d.holds(path).as_ref() == Some(now))
                    else {
                        continue;
                    };
                    d.put(path, Some(&was));
                    if path == DECK {
                        taken_up.insert(was.clone());
                        decks.over.insert(now);
                    } else {
                        out.extend(now.strip_prefix(&was).map(|line| line.trim_end_matches('\n').to_string()));
                    }
                }
                6..=8 => {
                    // Now and then the store goes away in the middle.
                    if dice.roll(3) == 0 {
                        d.left.set(u32::try_from(dice.roll(12)).expect("small"));
                    }
                    _ = d.sync();
                    d.left.set(u32::MAX);
                }
                _ => {
                    let to = &devices[(i + 1 + usize::try_from(dice.roll(2)).expect("small")) % 3];
                    carry(d, to, |name| whole && name.starts_with("blobs/") || dice.roll(4) > 0);
                }
            }
        }
        settled(&all);
        let held = devices[0].holds(MEMORY).expect("there");
        let held: BTreeSet<String> = held.lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
        assert!((&lines - &out).is_subset(&held), "seed {seed}: gone");
        back += usize::from(whole && !held.is_disjoint(&out));
        let there: BTreeSet<String> = devices[0]
            .items
            .borrow()
            .iter()
            .filter(|(k, _)| k.starts_with(DECK))
            .map(|(_, (b, _))| String::from_utf8(b.clone()).expect("words"))
            .collect();
        let last = &(&decks.all - &decks.over) - &taken_up;
        assert!(last.is_subset(&there), "seed {seed}: {last:?} in {there:?}");
        let stands = devices[0].holds(DECK).expect("there");
        assert!(!decks.over.contains(&stands) || taken_up.contains(&stands), "seed {seed}: an older one is back");
    }
    // In 6,000 of these plays nothing was gone, and a line came back in 1.6 of a hundred: the safe way to be wrong.
    assert!(back <= 5, "a line taken out is back in {back} of 120");
}

/// The theme there and back, seen everywhere; then, unseen by each other, one device changes `n`, and the other `m` and the theme once
/// more: that one stands (reviewer B's play).
#[test]
fn a_setting_put_back_and_turned_again_is_turned() {
    let of = |theme: &str, m: u8, n: u8| format!(r#"{{"theme":"{theme}","m":{m},"n":{n}}}"#);
    for ways in 0..8 {
        let (desk, tablet) = (Device::new("Desk"), Device::new("Tablet"));
        let phone = (ways & 4 != 0).then(|| Device::new("Phone"));
        let all: Vec<&Device> = [&desk, &tablet].into_iter().chain(&phone).collect();
        let (turned, darkened) = (all[ways & 1], all[(ways >> 1) & 1]);
        turned.put(SETTINGS, Some(&of("light", 0, 0)));
        settled(&all);
        for theme in ["dark", "light"] {
            turned.put(SETTINGS, Some(&of(theme, 0, 0)));
            settled(&all);
        }
        let (dark, other) = (of("dark", 1, 0), of("light", 0, 1));
        let desks = std::ptr::eq(darkened, all[0]);
        let (one, two) = if desks { (&dark, &other) } else { (&other, &dark) };
        both(&desk, &tablet, SETTINGS, Some(one), Some(two));
        settled(&all);
        assert_eq!(desk.holds(SETTINGS), Some(of("dark", 1, 1)), "way {ways}");
    }
}

/// A setting on, then off with something else changed, both seen by both; then one turns it on as the other changes a third thing:
/// it is on (r62-book's play). So it is one level down, and in a list of things with ids.
#[test]
fn a_switch_turned_on_again_is_on() {
    let flat = |k: u8, n: u8, own: u8| format!(r#"{{"k":{k},"n":{n},"own":{own}}}"#);
    let deep = |k: u8, n: u8, own: u8| format!(r#"{{"duel":{{"k":{k},"n":{n},"own":{own}}}}}"#);
    let listed =
        |k: u8, n: u8, own: u8| format!(r#"{{"games":[{{"id":"a","k":{k},"n":{n}}},{{"id":"b","own":{own}}}]}}"#);
    for of in [&flat as &dyn Fn(u8, u8, u8) -> String, &deep, &listed] {
        turned_on_again(of);
    }
}

#[test]
fn a_setting_that_is_not_there_put_back_is_there() {
    // A key that is there or not, as a setting that says nothing of what it is by itself.
    let there = |k: u8, n: u8, own: u8| {
        let k = if k == 0 { "" } else { r#","k":1"# };
        format!(r#"{{"n":{n},"own":{own}{k}}}"#)
    };
    turned_on_again(&there);
}

/// A switch on, then off with something else changed, both seen by both; then the desk turns it on, and the tablet, unseen, changes a
/// third thing.
fn turned_on_again(of: &dyn Fn(u8, u8, u8) -> String) {
    for desk_first in [true, false] {
        let (desk, tablet) = two(SETTINGS, &of(0, 0, 0));
        for was in [of(1, 1, 0), of(0, 2, 0)] {
            desk.put(SETTINGS, Some(&was));
            settled(&[&desk, &tablet]);
        }
        both(&desk, &tablet, SETTINGS, Some(&of(1, 2, 0)), Some(&of(0, 2, 7)));
        carried(&[&desk, &tablet]);
        if !desk_first {
            tablet.sync().expect("a sync");
        }
        settled(&[&desk, &tablet]);
        let held = desk.holds(SETTINGS).and_then(|held| parse_strict(&held).ok());
        assert_eq!(held, parse_strict(&of(1, 2, 7)).ok(), "the desk first {desk_first}");
    }
}

/// A document that holds one value.
type Told<'a> = &'a dyn Fn(u8) -> String;

/// A value goes 0, 1, 2, each seen by both; then, unseen by each other, one device makes it 3 or takes the thing out, and the other, the
/// later, puts it back to 1 on purpose: that one stands. Seven plays of r62-book's that a mend of B901 lost, since a side that has what an
/// older version had was taken for one that never touched it. Whoever takes B901 up again begins here.
#[test]
fn one_put_back_on_purpose_stands() {
    let setting = |k: u8| format!(r#"{{"k":{k}}}"#);
    let nested = |k: u8| format!(r#"{{"duel":{{"k":{k}}}}}"#);
    // A list with no ids is one value.
    let list = |k: u8| match k {
        3 => r#"{"k":[4]}"#.to_string(),
        k => format!(r#"{{"k":[{}]}}"#, (1..=k + 1).map(|n| n.to_string()).collect::<Vec<_>>().join(",")),
    };
    let game = |k: u8| format!(r#"{{"games":[{{"id":"a","k":{k}}},{{"id":"b"}}]}}"#);
    let share = |k: u8| format!(r#"{{"webs":[{{"id":"w","shares":{{"d":{k}}}}}]}}"#);
    let within = |k: u8| format!(r#"{{"webs":[{{"id":"w","decks":[{{"id":"d","share":{k}}}]}}]}}"#);
    let without = r#"{"games":[{"id":"b"}]}"#;
    let plays: [(&str, Told, bool); 6] = [
        (SETTINGS, &setting, false),
        (SETTINGS, &nested, false),
        (SETTINGS, &list, false),
        (PREP, &game, true),
        (PREP, &share, false),
        (PREP, &within, false),
    ];
    for (path, of, is_game) in plays {
        // The third: the thing taken out by one, and put back by the other, whichever of the two is which.
        for way in 0..if is_game { 3 } else { 1 } {
            for desk_first in [true, false] {
                let (desk, tablet) = two(path, &of(0));
                for k in [1, 2] {
                    desk.put(path, Some(&of(k)));
                    settled(&[&desk, &tablet]);
                }
                let (one, other) = match way {
                    0 => (of(3), of(1)),
                    1 => (without.to_string(), of(1)),
                    _ => (of(1), without.to_string()),
                };
                both(&desk, &tablet, path, Some(&one), Some(&other));
                carried(&[&desk, &tablet]);
                if !desk_first {
                    tablet.sync().expect("a sync");
                }
                settled(&[&desk, &tablet]);
                let held = desk.holds(path).and_then(|held| parse_strict(&held).ok()).expect("a document");
                assert!(held == parse_strict(&of(1)).expect("a document"), "{} way {way}, {desk_first}", of(1));
            }
        }
    }
}

/// What each device does to the one key of the settings that is its own.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// A number that never comes again.
    Numbers,
    /// On or off.
    Switches,
    /// There or not there.
    Theres,
}

/// Two or three devices, each of which sets one key of the settings and no other: whatever the order, what each said last stands.
/// Answers how many plays lose the later of two values of one key.
fn keys_lost(plays: u64, way: Way, count: usize) -> u64 {
    let word = |i: usize, value: u64| match (way, value) {
        (Way::Theres, 0) => String::new(),
        _ => format!(r#","k{i}":{value}"#),
    };
    let mut lost = 0;
    for seed in 1..=plays {
        let mut dice = Dice(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15));
        let all_three = [Device::new("Desk"), Device::new("Tablet"), Device::new("Phone")];
        let all: Vec<&Device> = all_three.iter().take(count).collect();
        let sides = u64::try_from(count).expect("small");
        let mut set = [0_u64; 3];
        // What it holds is told by its own keys, in whatever order.
        let first: String = (0..3).map(|i| word(i, 0)).collect();
        all[0].put(SETTINGS, Some(&format!(r#"{{"n":0{first}}}"#)));
        settled(&all);
        for n in 1..=dice.roll(40) + 2 {
            let i = usize::try_from(dice.roll(sides)).expect("one of them");
            let d = all[i];
            d.now.set(d.now.get() + i64::try_from(dice.roll(500)).expect("small"));
            match dice.roll(4) {
                0..=1 => {
                    let value = if matches!(way, Way::Numbers) { n } else { 1 - set[i] };
                    let held = d.holds(SETTINGS).expect("there");
                    let without = held.replace(&word(i, set[i]), "");
                    let now = without.strip_suffix('}').expect("a document").to_string() + &word(i, value) + "}";
                    d.put(SETTINGS, Some(&now));
                    set[i] = value;
                }
                2 => {
                    d.sync().expect("a sync");
                }
                _ => {
                    let to = all[usize::try_from(dice.roll(sides)).expect("one of them")];
                    let part = dice.roll(3) == 0;
                    carry(d, to, |name| !part || name.starts_with("blobs/") || dice.roll(2) == 0);
                }
            }
        }
        settled(&all);
        let held = all[0].holds(SETTINGS).expect("there").replace('}', ",");
        let stands = |i: usize| match (way, set[i]) {
            (Way::Theres, 0) => !held.contains(&format!(r#""k{i}""#)),
            (_, value) => held.contains(&(word(i, value) + ",")),
        };
        lost += u64::from(!(0..count).all(stands));
    }
    lost
}

#[test]
fn what_each_device_set_last_stands() {
    let plays = std::env::var("KEYS").ok().and_then(|n| n.parse().ok()).unwrap_or(300);
    for (count, most) in [(2, [0; 3]), (3, [0; 3])] {
        let lost = [Way::Numbers, Way::Switches, Way::Theres].map(|way| keys_lost(plays, way, count));
        println!("{count} devices, {plays} plays: numbers {}, switches {}, there or not {}", lost[0], lost[1], lost[2]);
        assert!(
            std::env::var("KEYS").is_ok() || (0..3).all(|n| lost[n] <= most[n]),
            "{count} devices: {lost:?} of {plays} plays lost what was set last"
        );
    }
}

/// The games of Prep, by their ids.
fn games(ids: &str) -> String {
    let games: Vec<String> = ids.split_whitespace().map(|id| format!(r#"{{"id":"{id}"}}"#)).collect();
    format!(r#"{{"games":[{}]}}"#, games.join(","))
}

/// A list of things with ids: one emptied on purpose, and one that a device which joined between never had.
#[test]
fn a_list_emptied_or_never_had_loses_nothing() {
    for tablet_first in [false, true] {
        let settle = |desk: &Device, tablet: &Device| {
            carried(&[desk, tablet]);
            if tablet_first {
                tablet.sync().expect("a sync");
            }
            settled(&[desk, tablet]);
        };
        let (desk, tablet) = two(PREP, &games("a b"));
        both(&desk, &tablet, PREP, Some(&games("")), Some(&games("a b here")));
        settle(&desk, &tablet);
        assert_eq!(desk.holds(PREP), Some(games("here")), "emptied");

        // The phone comes with games of its own, and has never had the others'.
        let (desk, tablet) = two(PREP, &games("a b"));
        let phone = Device::new("Phone");
        phone.put(PREP, Some(&games("own")));
        desk.put(PREP, Some(&games("b new")));
        desk.sync().expect("a sync");
        tablet.put(PREP, Some(&games("a b too")));
        tablet.sync().expect("a sync");
        if tablet_first {
            carry(&tablet, &phone, |_| true);
        } else {
            carry(&desk, &phone, |_| true);
        }
        phone.sync().expect("a sync");
        phone.put(PREP, Some(&phone.holds(PREP).expect("there").replace(']', r#",{"id":"later"}]"#)));
        phone.sync().expect("a sync");
        settled(&[&desk, &tablet, &phone]);
        let held = desk.holds(PREP).expect("there");
        let wrote = ["b", "new", "too", "own", "later"];
        assert!(wrote.iter().all(|id| held.contains(&format!("\"{id}\""))), "joined between: {held}");
        assert!(!held.contains("\"a\""), "what the desk took out: {held}");
    }
}

/// One of a list of things with ids taken out, and put back as it was, is there.
#[test]
fn one_of_a_list_put_back_is_there() {
    for tablet_first in [false, true] {
        let settle = |desk: &Device, tablet: &Device| {
            carried(&[desk, tablet]);
            if tablet_first {
                tablet.sync().expect("a sync");
            }
            settled(&[desk, tablet]);
        };
        let (desk, tablet) = two(PREP, &games("a b"));
        desk.put(PREP, Some(&games("b")));
        settled(&[&desk, &tablet]);
        both(&desk, &tablet, PREP, Some(&games("a b")), Some(&games("b here")));
        settle(&desk, &tablet);
        let held = desk.holds(PREP).expect("there");
        assert!(["a", "b", "here"].iter().all(|id| held.contains(&format!("\"{id}\""))), "put back: {held}");
    }
}

/// Two or three devices log games, take out their own and put back what they took out; the last of them joins somewhere between. How
/// many plays lose a game that was there last, and how many have one back that was taken out last.
fn games_gone_and_back(plays: u64, count: usize) -> (u64, u64) {
    let doc = |games: &[String]| {
        let games: Vec<String> = games.iter().map(|id| format!(r#"{{"id":"{id}"}}"#)).collect();
        format!(r#"{{"games":[{}]}}"#, games.join(","))
    };
    let read = |text: &str| -> Vec<String> {
        text.split(r#""id":""#).skip(1).map(|part| part.split('"').next().expect("an id").to_string()).collect()
    };
    let (mut gone, mut back) = (0, 0);
    for seed in 1..=plays {
        let mut dice = Dice(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15));
        let all_three = [Device::new("Desk"), Device::new("Tablet"), Device::new("Phone")];
        let all: Vec<&Device> = all_three.iter().take(count).collect();
        let sides = u64::try_from(count).expect("small");
        all[0].put(PREP, Some(&doc(&["0-0".to_string()])));
        settled(&all[..count - 1]);
        // What each said last of each of its own.
        let mut said = std::collections::BTreeMap::from([("0-0".to_string(), true)]);
        for n in 1..=dice.roll(40) + 2 {
            let i = usize::try_from(dice.roll(sides)).expect("one of them");
            let d = all[i];
            d.now.set(d.now.get() + i64::try_from(dice.roll(500)).expect("small"));
            match dice.roll(5) {
                what @ 0..=2 => {
                    let Some(held) = d.holds(PREP) else { continue };
                    let mut games = read(&held);
                    let own: Vec<(String, bool)> = said
                        .iter()
                        .filter(|(id, _)| id.starts_with(&format!("{i}-")))
                        .map(|(id, there)| (id.clone(), *there))
                        .collect();
                    if what == 0 || own.is_empty() {
                        games.push(format!("{i}-{n}"));
                        said.insert(format!("{i}-{n}"), true);
                    } else {
                        let at =
                            usize::try_from(dice.roll(u64::try_from(own.len()).expect("few"))).expect("one of them");
                        let (id, there) = &own[at];
                        games.retain(|held| held != id);
                        if !there {
                            games.push(id.clone());
                        }
                        said.insert(id.clone(), !there);
                    }
                    d.put(PREP, Some(&doc(&games)));
                }
                3 => {
                    d.sync().expect("a sync");
                }
                _ => {
                    let to = all[usize::try_from(dice.roll(sides)).expect("one of them")];
                    let part = dice.roll(3) == 0;
                    carry(d, to, |name| !part || name.starts_with("blobs/") || dice.roll(2) == 0);
                }
            }
        }
        settled(&all);
        let held = read(&all[0].holds(PREP).expect("there"));
        gone += u64::from(said.iter().any(|(id, there)| *there && !held.contains(id)));
        back += u64::from(said.iter().any(|(id, there)| !there && held.contains(id)));
    }
    (gone, back)
}

#[test]
fn a_game_put_back_is_there() {
    let plays = std::env::var("KEYS").ok().and_then(|n| n.parse().ok()).unwrap_or(300);
    for count in [2, 3] {
        let (gone, back) = games_gone_and_back(plays, count);
        println!("{count} devices, {plays} plays: games gone {gone}, back {back}");
        assert!(gone == 0 && back == 0, "{count} devices: {gone} gone, {back} back");
    }
}

/// B1161: its own list says less than it agreed, and what it deleted is told by no history, as an app of before wrote it.
#[test]
fn what_a_device_agreed_and_its_list_lacks_is_not_brought_back() {
    let (desk, tablet) = two(DECK, "x");
    desk.put(DECK, None);
    desk.sync().expect("a sync");
    desk.as_before();
    let mut list = desk.list("Desk");
    list.items.0.clear();
    desk.store.borrow_mut().insert("devices/desk.json".into(), encode(&list).expect("written").into_bytes());
    desk.sync().expect("a sync");
    assert_eq!(desk.holds(DECK), None);
    settled(&[&desk, &tablet]);
    assert_eq!(tablet.holds(DECK), None);
}

/// B906: two edits made one by a sync that then ends early. The other device takes its line out again: it is gone everywhere.
#[test]
fn what_a_sync_that_ended_early_joined_is_not_taken_for_this_devices_own() {
    let mut back = Vec::new();
    for asked in 0..40 {
        let (desk, tablet) = two(MEMORY, "- a\n");
        desk.put(MEMORY, Some("- a\n- b\n- c\n"));
        desk.sync().expect("sent");
        tablet.put(MEMORY, Some("- a\n- t\n"));
        carried(&[&desk, &tablet]);
        tablet.left.set(asked);
        let ended = tablet.sync().is_err();
        tablet.left.set(u32::MAX);
        desk.put(MEMORY, Some("- a\n- c\n"));
        desk.sync().expect("sent");
        settled(&[&desk, &tablet]);
        let held = desk.holds(MEMORY).expect("there");
        assert!(held.contains("- t") && held.contains("- a"), "{asked}: {held}");
        if held.contains("- b") {
            back.push((asked, ended));
        }
    }
    assert!(back.is_empty(), "back, by how many requests were answered: {back:?}");
}

/// A place that goes away just as what two edits began from is asked for says nothing of that: the sync ends there, and the next makes one of
/// the two. Taken for gone, what one had taken out was in the other's still, and came back everywhere.
#[test]
fn a_place_that_goes_away_as_two_edits_are_made_one_loses_neither() {
    let of = |a: u8, b: u8, c: u8| format!(r#"{{"a":{a},"b":{b},"c":{c}}}"#);
    for (path, was, one, other, whole) in [
        (SETTINGS, of(0, 0, 0), of(1, 0, 0), of(0, 2, 0), of(1, 2, 0)),
        (MEMORY, "- a\n- b\n".into(), "- a\n- b\n- c\n".into(), "- b\n".into(), "- b\n- c\n".into()),
    ] {
        for (sent, later) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut cut = 0;
            for answers in 0..40 {
                let (desk, tablet) = two(path, &was);
                desk.now.set(5_000);
                tablet.now.set(if later { 6_000 } else { 4_000 });
                desk.put(path, Some(&one));
                tablet.put(path, Some(&other));
                desk.sync().expect("a sync");
                if sent {
                    tablet.sync().expect("a sync");
                }
                carried(&[&desk, &tablet]);
                tablet.left.set(answers);
                cut += usize::from(tablet.sync().is_err());
                tablet.left.set(u32::MAX);
                settled(&[&desk, &tablet]);
                let held = tablet.holds(path).expect("there").replace("\n\n", "\n");
                assert_eq!(held, whole, "{path}, sent {sent}, later {later}, after {answers} answers");
            }
            assert!(cut > 4, "{path}: {cut}");
        }
    }
}

/// B907: one device changes a file while another deletes it, and a third hears of the two in either order, its syncs ending early: the change is
/// there on all of them, as where nothing ends early.
#[test]
fn a_change_beats_a_deletion_on_a_device_whose_syncs_end_early() {
    let mut gone = Vec::new();
    let book = |words: &str| {
        format!(
            r#"{{"title":"T","chapters":[{{"title":"One","id":"c1","summary":"{words}","sections":[{{"title":"S","id":"s1","blocks":[]}}]}}]}}"#
        )
    };
    let kinds = [
        (MEMORY, "- a\n".to_string(), "- a\n- b\n".to_string()),
        (
            DECK,
            r#"{"name":"Lanterns","main":[900000001]}"#.into(),
            r#"{"name":"Lanterns b","main":[900000001]}"#.into(),
        ),
        ("ai/guides/d1.book.json", book("as it was"), book("changed b")),
    ];
    for (path, was, is) in &kinds {
        for first in 0..3 {
            for second in 0..3 {
                for (one, two_) in (4..7).flat_map(|one| (4..7).map(move |two_| (one, two_))) {
                    for edit_later in [false, true] {
                        let (desk, tablet, phone) = (Device::new("Desk"), Device::new("Tablet"), Device::new("Phone"));
                        let all = [&desk, &tablet, &phone];
                        desk.put(path, Some(was));
                        desk.put(VOICE, Some("a voice"));
                        settled(&all);
                        if edit_later {
                            desk.now.set(desk.now.get() + 500);
                        } else {
                            phone.now.set(phone.now.get() + 500);
                        }
                        desk.put(path, Some(is));
                        phone.put(path, None);
                        desk.sync().expect("sent");
                        phone.sync().expect("sent");
                        for (from, left) in [(first, one), (second, two_)] {
                            if from != 1 {
                                carry(&desk, &tablet, |_| true);
                            }
                            if from != 0 {
                                carry(&phone, &tablet, |_| true);
                            }
                            tablet.left.set(left);
                            let _ = tablet.sync();
                            tablet.left.set(u32::MAX);
                        }
                        settled(&all);
                        if desk.holds(path).is_none_or(|held| !held.contains(" b")) {
                            gone.push((*path, first, second, one, two_, edit_later));
                        }
                    }
                }
            }
        }
    }
    assert!(gone.is_empty(), "{} times gone: {:?}", gone.len(), &gone[..gone.len().min(12)]);
}

/// B907: ended between the deletion here and what says that it came, on either side of it: a change that did not know of it stands.
#[test]
fn an_app_ended_as_it_deletes_what_came_deleted_takes_nobodys_change_with_it() {
    for (path, was, is) in [(MEMORY, "- a\n", "- a\n- b\n"), (DECK, r#"{"name":"a"}"#, r#"{"name":"b"}"#)] {
        for after in [false, true] {
            let (desk, tablet, phone) = (Device::new("Desk"), Device::new("Tablet"), Device::new("Phone"));
            let all = [&desk, &tablet, &phone];
            desk.put(path, Some(was));
            settled(&all);
            phone.now.set(phone.now.get() + 500);
            desk.put(path, Some(is));
            phone.put(path, None);
            desk.sync().expect("sent");
            phone.sync().expect("sent");
            carry(&desk, &tablet, |_| true);
            tablet.sync().expect("taken");
            carry(&phone, &tablet, |_| true);
            tablet.falls.set(Some(after));
            assert!(tablet.sync().is_err());
            settled(&all);
            assert_eq!(phone.holds(path).as_deref(), Some(is), "{path}, ended after it: {after}");
        }
    }
}

/// B1285: ended before the deletion was done, it is done by the next sync, however often that ends there; and the other one, whose turn had
/// not come, with it. What the person changed here since stays, and so does what another device made of it meanwhile.
#[test]
fn a_deletion_that_was_said_and_not_done_is_done_by_the_next_sync() {
    let other = "ai/USER.md";
    for (path, was, is) in [(MEMORY, "- a\n", "- a\n- b\n"), (DECK, r#"{"name":"a"}"#, r#"{"name":"b"}"#)] {
        for (times, since) in (1..4).flat_map(|times| [(times, "nothing"), (times, "here"), (times, "there")]) {
            let (desk, tablet) = two(path, was);
            desk.put(other, Some("- other\n"));
            settled(&[&desk, &tablet]);
            desk.put(path, None);
            desk.put(other, None);
            desk.sync().expect("sent");
            carry(&desk, &tablet, |_| true);
            for _ in 0..times {
                tablet.falls.set(Some(false));
                assert!(tablet.sync().is_err());
            }
            assert_eq!((tablet.holds(path).as_deref(), tablet.holds(other).is_some()), (Some(was), true));
            tablet.now.set(tablet.now.get() + 500);
            desk.now.set(tablet.now.get());
            match since {
                "here" => tablet.put(path, Some(is)),
                "there" => desk.put(path, Some(is)),
                _ => {}
            }
            settled(&[&desk, &tablet]);
            let left = (since != "nothing").then_some(is);
            assert_eq!((desk.holds(path).as_deref(), desk.holds(other)), (left, None), "{path}, {times}: {since}");
        }
    }
}

/// B1285: what was deleted, and is here just as it was because the person put it back before the next sync, stays.
#[test]
fn what_was_deleted_and_put_back_as_it_was_stays() {
    for (path, was) in [(MEMORY, "- a\n"), (DECK, r#"{"name":"a"}"#)] {
        let (desk, tablet) = two(path, was);
        desk.put(path, None);
        desk.sync().expect("sent");
        carry(&desk, &tablet, |_| true);
        tablet.falls.set(Some(true));
        assert!(tablet.sync().is_err());
        assert_eq!(tablet.holds(path), None);
        tablet.now.set(tablet.now.get() + 500);
        tablet.put(path, Some(was));
        settled(&[&desk, &tablet]);
        assert_eq!(desk.holds(path).as_deref(), Some(was));
    }
}

/// B1285: the same put back with the time it had, as a web of a backup is, after the sync went on from the deletion and then ended early.
#[test]
fn what_was_deleted_and_put_back_with_its_own_time_stays() {
    for (path, was) in [("webs/w.json", r#"{"name":"a"}"#), (MEMORY, "- a\n")] {
        let mut cut = 0;
        for answers in 0..12 {
            let (desk, tablet) = two(path, was);
            desk.put(path, None);
            desk.sync().expect("sent");
            carry(&desk, &tablet, |_| true);
            let before = tablet.items.borrow()[path].clone();
            tablet.left.set(answers);
            let early = tablet.sync().is_err();
            tablet.left.set(u32::MAX);
            if !early || tablet.holds(path).is_some() {
                continue;
            }
            cut += 1;
            tablet.items.borrow_mut().insert(path.into(), before);
            settled(&[&desk, &tablet]);
            assert_eq!(desk.holds(path).as_deref(), Some(was), "{path}, after {answers}");
        }
        assert!(cut > 0, "{path}");
    }
}

/// B907: the same where the deletion is the older, and the list of who made the change is away for that one sync. The change came in a sync
/// that ended early, before this device's own list said so.
#[test]
fn an_older_deletion_met_while_the_list_with_the_change_is_away_takes_it_nowhere() {
    for (path, was, is) in [(MEMORY, "- a\n", "- a\n- b\n"), (DECK, r#"{"name":"a"}"#, r#"{"name":"b"}"#)] {
        for ends in [None, Some(false), Some(true)] {
            let (desk, tablet, phone) = (Device::new("Desk"), Device::new("Tablet"), Device::new("Phone"));
            let all = [&desk, &tablet, &phone];
            desk.put(path, Some(was));
            settled(&all);
            desk.now.set(desk.now.get() + 500);
            desk.put(path, Some(is));
            phone.put(path, None);
            desk.sync().expect("sent");
            phone.sync().expect("sent");
            carry(&desk, &tablet, |_| true);
            // Ended as soon as the change is here.
            let cut = (1..12).any(|answers| {
                tablet.left.set(answers);
                tablet.sync().is_err() && tablet.holds(path).as_deref() == Some(is)
            });
            assert!(cut);
            tablet.left.set(u32::MAX);
            carry(&phone, &tablet, |_| true);
            tablet.store.borrow_mut().remove("devices/desk.json");
            tablet.falls.set(ends);
            assert_eq!(tablet.sync().is_err(), ends.is_some());
            assert_eq!(tablet.holds(path).is_none(), ends != Some(false), "the older is taken");
            settled(&all);
            assert_eq!(desk.holds(path).as_deref(), Some(is), "{path}, ended after it: {ends:?}");
        }
    }
}

/// B1007: what is made of two edits is just later than the later of them, and never as new as the moment it was made: it would pass for newer than
/// what somebody changed in between.
#[test]
fn what_is_made_of_two_edits_is_no_newer_than_they_are() {
    for (path, was, one, other) in [
        (SETTINGS, r#"{"k":1,"n":0}"#, r#"{"k":2,"n":0}"#, r#"{"k":1,"n":5}"#),
        (MEMORY, "- a\n", "- a\n- b\n", "- a\n- c\n"),
    ] {
        let (desk, tablet) = two(path, was);
        both(&desk, &tablet, path, Some(one), Some(other));
        desk.now.set(90_000);
        carried(&[&desk, &tablet]);
        desk.sync().expect("a sync");
        let list = desk.list("Desk");
        let made = list.items.0.iter().find(|(p, _)| p == path).map(|(_, v)| (v.device.as_str(), v.at));
        assert_eq!(made, Some(("desk", 6_001)), "{path}");
        settled(&[&desk, &tablet]);
    }
}

/// B1009: an edit is later than what it was made over, whatever the clock it was made by says, and so never gives way to one older than that.
#[test]
fn an_edit_is_later_than_what_it_was_made_over() {
    let of = |hash: &str, at: i64, device: &str, seen: &[(&str, i64)]| Version {
        hash: hash.into(),
        at,
        device: device.into(),
        deleted: false,
        guide: Some(GuideHistory {
            seen: Map(seen.iter().map(|(d, at)| ((*d).to_string(), *at)).collect()),
            ..GuideHistory::default()
        }),
    };
    let one = |v: Version| HashMap::from([(DECK.to_string(), v)]);
    let (base, theirs) = (of("b", 1_000, "desk", &[]), of("p", 500, "phone", &[]));
    let local = HashMap::from([(DECK.to_string(), LocalMeta { hash: "l".into(), at: 5 })]);
    let stands = |lines: bool| match &plan(&one(base.clone()), &local, &one(theirs.clone()), "tablet", lines)[..] {
        [Step::Conflict { local, local_wins, .. }] => (local.at, *local_wins),
        other => panic!("{other:?}"),
    };
    assert_eq!((stands(true), stands(false)), ((1_001, true), (5, false)));
}

/// `desk` as it was `kept`, by a backup of its own.
fn put_back(desk: &Device, kept: &(Files, SyncState), now: i64) {
    desk.items.replace(kept.0.iter().map(|(path, bytes)| (path.clone(), (bytes.clone(), 1_000))).collect());
    desk.state.replace(kept.1.clone());
    desk.now.set(now);
}

fn copy_of(desk: &Device) -> (Files, SyncState) {
    let items = desk.items.borrow().iter().map(|(path, (bytes, _))| (path.clone(), bytes.clone())).collect();
    (items, desk.state.borrow().clone())
}

/// A device put back to an older copy of itself had said something before that nobody else has seen, and another has said something newer
/// since: its next list takes that one's place, and holds it too.
#[test]
fn what_a_device_said_before_it_was_put_back_and_nobody_saw_is_kept() {
    let (desk, tablet) = two(MEMORY, "- a\n");
    let kept = copy_of(&desk);
    desk.now.set(5_000);
    desk.put(MEMORY, Some("- a\n- b\n"));
    desk.sync().expect("a sync");
    tablet.now.set(6_000);
    tablet.put(MEMORY, Some("- a\n- t\n"));
    tablet.sync().expect("a sync");
    carry(&tablet, &desk, |_| true);
    put_back(&desk, &kept, 7_000);
    desk.put(MEMORY, Some("- a\n- c\n"));
    desk.sync().expect("a sync");
    settled(&[&desk, &tablet]);
    let held = tablet.holds(MEMORY).expect("there");
    assert!(["- a", "- b", "- c", "- t"].iter().all(|line| held.contains(line)), "{held}");
}

/// B906: the app ends just as what it made of two edits is put here, before or after. What the other device's lines are is known still, and one
/// that it takes out then is gone everywhere.
#[test]
fn an_app_ended_as_it_puts_two_edits_made_one_knows_whose_they_are() {
    for after in [false, true] {
        let (desk, tablet) = two(MEMORY, "- a\n");
        desk.put(MEMORY, Some("- a\n- b\n- c\n"));
        desk.sync().expect("sent");
        tablet.put(MEMORY, Some("- a\n- t\n"));
        carried(&[&desk, &tablet]);
        tablet.ends.set(Some(after));
        assert!(tablet.sync().is_err() && tablet.ends.get().is_none(), "it ended");
        assert_eq!(tablet.holds(MEMORY).expect("there").contains("- b"), after);
        desk.put(MEMORY, Some("- a\n- c\n"));
        desk.sync().expect("sent");
        settled(&[&desk, &tablet]);
        let held = tablet.holds(MEMORY).expect("there");
        let has = ["- a", "- b", "- c", "- t"].map(|line| held.contains(line));
        assert_eq!(has, [true, false, true, true], "after {after}: {held}");
    }
}

/// A guide's marks that were taken out here, changed there, and written here again just as those came: they wait for the next sync, and what was
/// agreed of them stays what it was, or that sync would meet them as if for the first time and bring back what the other took out.
#[test]
fn what_is_written_again_while_its_newer_version_comes_is_two_edits_of_one() {
    const NOTES: &str = "ai/guides/fox.notes.json";
    let of = |ids: &str| {
        let marks: Vec<String> = ids.chars().map(|id| format!(r#"{{"block":"{id}"}}"#)).collect();
        format!(r#"{{"marks":[{}]}}"#, marks.join(","))
    };
    let (desk, tablet) = two(NOTES, &of("ab"));
    tablet.put(NOTES, None);
    desk.now.set(5_000);
    desk.put(NOTES, Some(&of("bd")));
    desk.sync().expect("a sync");
    carried(&[&desk, &tablet]);
    tablet.now.set(6_000);
    tablet.meanwhile.replace(Some((NOTES, r#"{"marks":[{"block":"a"},{"block":"b"},{"block":"c"}]}"#)));
    let report = tablet.sync().expect("a sync");
    assert_eq!(report.moved, [NOTES]);
    settled(&[&desk, &tablet]);
    let held = tablet.holds(NOTES).expect("there");
    let has = ["a", "b", "c", "d"].map(|id| held.contains(&format!(r#""{id}""#)));
    assert_eq!(has, [false, true, true, true], "{held}");
}

/// A folder's program may leave a copy of a device's list from before its update beside the good one: the newest is asked whether that device goes
/// by lines, and one that does not is named.
#[test]
fn an_old_copy_of_a_list_keeps_no_device_from_going_by_lines() {
    let (desk, tablet) = two(MEMORY, "- a\n");
    let mut old = desk.list("Desk");
    (old.lines, old.at) = (None, old.at - 1);
    let left = |device: &Device, list: &Manifest| {
        let text = encode(list).expect("written").into_bytes();
        device.store.borrow_mut().insert("devices/desk 2.json".into(), text);
    };
    left(&tablet, &old);
    let goes = |device: &Device| {
        device.put(MEMORY, Some(&format!("{}- n{}\n", device.holds(MEMORY).expect("there"), device.now.get())));
        device.sync().expect("a sync").older
    };
    assert_eq!(goes(&tablet), Vec::<String>::new());
    old.at += 1_000_000;
    left(&tablet, &old);
    assert_eq!(goes(&tablet), ["Desk"]);
}

/// B1007: of two values of one setting the one set later stands, by the time it was set at and not by that of what was made with it since: at the top
/// of the settings, and in a thing of a list; the later one sent already, or not yet; and whichever device makes the two one.
#[test]
fn the_value_set_later_stands_whatever_was_made_with_the_other_since() {
    let flat = |k: u8, n: u8| format!(r#"{{"k":{k},"n":{n}}}"#);
    let deep = |k: u8, n: u8| format!(r#"{{"games":[{{"id":"g0","k":7}},{{"id":"g1","k":{k},"n":{n}}}]}}"#);
    for path in [SETTINGS, PREP] {
        let of = |k: u8, n: u8| if path == SETTINGS { flat(k, n) } else { deep(k, n) };
        for (sent, desk_first) in [(false, false), (false, true), (true, false), (true, true)] {
            let (desk, tablet) = two(path, &of(1, 0));
            both(&desk, &tablet, path, Some(&of(2, 0)), Some(&of(1, 5)));
            carried(&[&desk, &tablet]);
            // The desk makes the two one, and then sets the other of them.
            desk.sync().expect("a sync");
            desk.now.set(9_000);
            desk.put(path, Some(&of(2, 9)));
            desk.sync().expect("a sync");
            // Between those, unseen, the tablet sets the first: later than the desk did.
            tablet.now.set(7_500);
            tablet.store.borrow_mut().remove("devices/desk.json");
            tablet.put(path, Some(&of(3, 5)));
            if sent {
                tablet.sync().expect("a sync");
            }
            let order = if desk_first { [&desk, &tablet] } else { [&tablet, &desk] };
            settled(&order);
            assert_eq!(tablet.holds(path), Some(of(3, 9)), "{path}, sent {sent}, the desk first {desk_first}");
        }
    }
}

/// A place that does not answer once, as it is asked when each value was set, says nothing of that: the sync ends there, and the next asks again.
#[test]
fn a_place_that_does_not_answer_once_as_two_values_are_weighed_weighs_neither() {
    let of = |k: u8, n: u8| format!(r#"{{"k":{k},"n":{n}}}"#);
    let mut cut = 0;
    for answers in 0..40 {
        let (desk, tablet) = two(SETTINGS, &of(1, 0));
        both(&desk, &tablet, SETTINGS, Some(&of(2, 0)), Some(&of(1, 5)));
        carried(&[&desk, &tablet]);
        desk.sync().expect("a sync");
        desk.now.set(9_000);
        desk.put(SETTINGS, Some(&of(2, 9)));
        desk.sync().expect("a sync");
        tablet.now.set(7_500);
        tablet.put(SETTINGS, Some(&of(3, 5)));
        carried(&[&desk, &tablet]);
        tablet.blip.set(Some(answers));
        cut += usize::from(tablet.sync().is_err());
        tablet.blip.set(None);
        settled(&[&desk, &tablet]);
        assert_eq!(tablet.holds(SETTINGS), Some(of(3, 9)), "after {answers} answers");
    }
    assert!(cut > 6, "{cut}");
}

/// What is made of a change not sent yet and of what came is as late as that change: another device that changed the same thing before it, unseen,
/// was the earlier.
#[test]
fn a_change_first_sent_with_anothers_keeps_its_own_time() {
    let of = |k: u8, n: u8| format!(r#"{{"k":{k},"n":{n}}}"#);
    let all = [Device::new("Desk"), Device::new("Tablet"), Device::new("Phone")];
    let [desk, tablet, phone] = &all;
    desk.put(SETTINGS, Some(&of(1, 0)));
    settled(&[desk, tablet, phone]);
    tablet.now.set(5_000);
    tablet.put(SETTINGS, Some(&of(1, 5)));
    tablet.sync().expect("a sync");
    phone.now.set(7_000);
    phone.put(SETTINGS, Some(&of(4, 0)));
    phone.sync().expect("a sync");
    carry(tablet, desk, |_| true);
    desk.now.set(9_000);
    desk.put(SETTINGS, Some(&of(3, 0)));
    desk.sync().expect("a sync");
    settled(&[desk, tablet, phone]);
    assert_eq!(phone.holds(SETTINGS), Some(of(3, 5)));
}

/// What a version was made of is told as far as it is asked for, and no list grows with every edit there ever was.
#[test]
fn a_line_is_no_longer_than_it_has_to_be() {
    let (desk, tablet) = two(MEMORY, "- a\n");
    for n in 1..60 {
        desk.now.set(1_000 + n * 1_000);
        desk.put(MEMORY, Some(&format!("- a{n}\n")));
        desk.sync().expect("a sync");
    }
    let long = |of: &Device| {
        let list = desk.list(of.name);
        let version = &list.items.0.iter().find(|(p, _)| p == MEMORY).expect("there").1;
        version.guide.as_ref().and_then(|g| g.line.as_ref()).map_or(0, Vec::len)
    };
    // The newest, and what the tablet still stands on.
    assert_eq!(long(&desk), 17);
    settled(&[&desk, &tablet]);
    let own = tablet.list("Tablet");
    assert!(own.items.0[0].1.guide.as_ref().is_some_and(|g| g.line.as_ref().is_some_and(|line| line.len() <= 17)));
}
