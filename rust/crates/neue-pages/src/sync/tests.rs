//! Two devices and one folder between them, each with a library and a folder of its own: every order of edits, a deletion
//! against an edit, a sync cut off, a clock an hour out, a device an older version, and a device that lost its library. Once
//! both have synced twice they hold the same, and nothing either wrote is gone but by a rule of `docs/SYNC.md`.

mod fortnight;
mod gone;
mod lost_file;
mod nights;
mod open;
mod over_the_switch;
mod own_list;
mod questions;
mod stripped;
mod talk;
mod three_versions;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use neue_core::ai::crew::crew_clearing;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::model::unknown_card;
use neue_core::stored::generated::NeueTheme;
use neue_core::sync::gave_way::SaidOf;
use neue_core::sync::http::Http;
use neue_core::sync::sync::{self, BLOBS, SyncError, SyncReport, SyncState, SyncStore, Version};
use neue_core::sync::synced_deck::SyncedDeck;
use neue_profile::DataRoot;
use neue_profile::names::Names;
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;
use neue_store::{decks, prefs};

use super::items::{Items, Window};
use super::window::{self, Came, DeckCame, Here, Put};
use super::{Drive, Ways, Who, memory, reached_by, run_once, seen};
use crate::builder::BuilderState;
use crate::faces::Faces;
use crate::shell::{App, BookLock};
use crate::webs::Webs;

/// The time, which every device's clock reads and a test moves.
const START: i64 = 1_797_893_759_000;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(START) };
}

fn now() -> i64 {
    NOW.with(|now| now.replace(now.get() + 1))
}

type Doing = Box<dyn FnOnce(&Device)>;
/// A conversation, and what its file here said.
type Talk = (String, Option<String>);

struct Device {
    name: &'static str,
    dir: tempfile::TempDir,
    root: DataRoot,
    app: RefCell<App>,
    version: String,
    /// Whether it is the app itself, after the switch.
    switched: bool,
    /// Whether it names files as Windows does.
    windows: bool,
    /// Whether its disk is taken for one that does not tell capitals apart.
    folds: bool,
    /// How often its window was asked for all it holds.
    looks: Cell<usize>,
    /// What happens here once the sync has looked at what is here.
    meanwhile: RefCell<Option<Doing>>,
    /// Its library cannot be marked, or the app is ended before it is.
    unmarkable: std::cell::Cell<bool>,
    /// The app is ended once its library is marked, before what was agreed is written.
    marked_alone: std::cell::Cell<bool>,
    /// The conversations marked as come from another device, as they were asked for, each with what was in its place then.
    talks: RefCell<Vec<Vec<Talk>>>,
    /// The app is ended once they are marked, before any is in its place.
    marked_talks_alone: std::cell::Cell<bool>,
}

impl Window for Device {
    fn windows(&self) -> bool {
        self.windows
    }
    fn names(&self) -> Names {
        Names::new(self.folds)
    }
    fn here(&self) -> Result<Here, SyncError> {
        self.looks.set(self.looks.get() + 1);
        let here = window::here(&mut self.app.borrow_mut());
        if let Some(meanwhile) = self.meanwhile.borrow_mut().take() {
            meanwhile(self);
        }
        here
    }
    fn put(&self, came: Came, was: Option<&str>) -> Result<Put, SyncError> {
        if DIES.get() && matches!(came, Came::Deck(_, None)) {
            return Err(SyncError::said("ended by force"));
        }
        window::put(&mut self.app.borrow_mut(), came, was, now())
    }
    fn put_decks(&self, decks: Vec<DeckCame>) -> Result<Vec<Option<Put>>, SyncError> {
        Ok(window::put_decks(&mut self.app.borrow_mut(), &decks, now()))
    }
    fn copy(&self, deck: SyncedDeck, from: &str, of: &str) -> Result<Option<(String, String)>, SyncError> {
        window::copy(&mut self.app.borrow_mut(), &deck, (from, of), now())
    }
    fn open_here(&self, path: &str, text: &str) -> Result<bool, SyncError> {
        Ok(window::open_here(&mut self.app.borrow_mut(), path, text))
    }
    fn arrive(&self, talks: &[String]) -> Result<(), SyncError> {
        let there = |talk: &String| (talk.clone(), self.read(&format!("ai/sessions/{talk}.json")));
        self.talks.borrow_mut().push(talks.iter().map(there).collect());
        if self.marked_talks_alone.get() { Err(SyncError::said("ended here")) } else { Ok(()) }
    }
    fn mark(&self) -> Result<String, SyncError> {
        window::mark(&self.app.borrow())
    }
    fn mark_again(&self, was: &str, next: &str) -> Result<bool, SyncError> {
        if self.unmarkable.get() {
            return Err(SyncError::said("ended here"));
        }
        let marked = window::mark_again(&self.app.borrow(), was, next)?;
        if self.marked_alone.get() { Err(SyncError::said("ended here")) } else { Ok(marked) }
    }
}

fn builder() -> BuilderState {
    BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15")
}

pub(crate) fn app(root: &DataRoot) -> App {
    let library = neue_store::open(root).expect("a library");
    let settings = prefs::neue_ui(&library).expect("settings").value;
    let mut app = App::new(builder(), Faces::new()).with_settings(settings);
    (app.library, app.folder) = (Some(neue_store::shelf::Shelf::new(library)), Some(root.clone()));
    crate::library::set_aside(&mut app);
    app
}

impl Device {
    fn new(name: &'static str) -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let app = RefCell::new(app(&root));
        Device {
            name,
            dir,
            root,
            app,
            version: "1".into(),
            switched: false,
            folds: false,
            looks: Cell::default(),
            meanwhile: RefCell::default(),
            unmarkable: std::cell::Cell::new(false),
            marked_alone: std::cell::Cell::new(false),
            talks: RefCell::default(),
            marked_talks_alone: std::cell::Cell::new(false),
            windows: false,
        }
    }

    /// Closed and opened again, as it is on the disk.
    fn restart(&self) {
        let _ = self.app.replace(App::new(builder(), Faces::new()));
        *self.app.borrow_mut() = app(&self.root);
    }

    /// Its library gone and its other files left.
    fn lose_the_library(&self) {
        self.app.borrow_mut().library = None;
        for name in std::fs::read_dir(self.dir.path().join("data")).expect("its folder").flatten() {
            if name.file_name().to_string_lossy().starts_with(neue_store::FILE) {
                std::fs::remove_file(name.path()).expect("gone");
            }
        }
        self.restart();
    }

    fn sync(&self, place: &dyn SyncStore) -> Result<SyncReport, SyncError> {
        let who = Who {
            switched: self.switched,
            name: self.name,
            root: &self.root,
            version: &self.version,
            clock: Rc::new(now),
            books: &self.app.borrow().books.clone(),
        };
        run_once(place, "here", &who, self, None).0
    }

    fn deck(&self, id: &str, name: &str, cards: &[i32]) {
        let deck = Deck { main: cards.iter().copied().map(CardId).collect(), ..Deck::default() };
        let app = self.app.borrow();
        decks::save(app.library.as_deref().expect("a library"), id, name, &deck, None, "", now()).expect("saved");
    }

    /// Its library takes no write of the document `key` from now on.
    fn takes_no(&self, key: &str) {
        let refuses = format!(
            "CREATE TRIGGER full BEFORE INSERT ON preferenceEntity WHEN NEW.prefKey = '{key}' \
             BEGIN SELECT RAISE(ABORT, 'no room'); END"
        );
        self.app.borrow().library.as_ref().expect("a library").execute_batch(&refuses).expect("made so");
    }

    fn drop_deck(&self, id: &str) {
        decks::delete(self.app.borrow().library.as_ref().expect("a library"), id).expect("deleted");
    }

    fn write(&self, at: &str, text: &str) {
        self.root.create_dir(at.rsplit_once('/').expect("a folder").0).expect("a folder");
        self.root.write(at, text.as_bytes()).expect("written");
        // Its time says when it changed, by this test's clock.
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(now().unsigned_abs());
        let file =
            std::fs::File::options().write(true).open(self.root.file_path(at).expect("its place")).expect("open");
        file.set_modified(time).expect("its time");
    }

    fn read(&self, at: &str) -> Option<String> {
        self.root.read(at).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
    }

    /// The names of its decks, in order.
    fn decks(&self) -> Vec<String> {
        let app = self.app.borrow();
        let all = decks::all(app.library.as_deref().expect("a library")).expect("read");
        let mut names: Vec<String> = all.into_iter().map(|d| d.entry.name).collect();
        names.sort();
        names
    }

    /// Everything that travels, by path.
    fn holds(&self) -> BTreeMap<String, String> {
        self.here().into_iter().map(|(path, item)| (path, item.hash)).collect()
    }

    fn here(&self) -> HashMap<String, neue_core::sync::sync::LocalItem> {
        use neue_core::sync::sync::SyncLocal;
        let items = Items::new(self, &self.root, &self.version, Rc::new(now), &BookLock::default()).expect("read");
        items.snapshot().expect("read")
    }
}

impl Device {
    /// This device looks at what it holds and writes down when it did: of a setting that is when it changed.
    fn looks(&self) {
        use neue_core::sync::sync::SyncLocal;
        let items = Items::new(self, &self.root, &self.version, Rc::new(now), &BookLock::default()).expect("read");
        items.snapshot().expect("read");
        items.seen.borrow_mut().save();
    }
}

/// Two devices, and the folder between them.
struct Pair {
    desk: Device,
    phone: Device,
    folder: tempfile::TempDir,
}

impl Pair {
    fn new() -> Self {
        NOW.with(|now| now.set(START));
        Pair { desk: Device::new("Desk"), phone: Device::new("Phone"), folder: tempfile::tempdir().expect("a folder") }
    }

    fn place(&self) -> FolderPlace {
        FolderPlace::new(self.folder.path())
    }

    fn sync(&self, device: &Device) -> SyncReport {
        device.sync(&self.place()).unwrap_or_else(|why| panic!("{}: {why}", device.name))
    }

    /// Both twice, and then they hold the same; a copy one of them kept meanwhile goes out with its next.
    fn settle(&self) {
        let copies: i32 = (0..2).map(|_| self.sync(&self.desk).copies + self.sync(&self.phone).copies).sum();
        if copies > 0 {
            self.sync(&self.desk);
            self.sync(&self.phone);
        }
        self.same();
    }

    fn same(&self) {
        let (desk, phone) = (self.desk.holds(), self.phone.holds());
        assert_eq!(desk.keys().collect::<Vec<_>>(), phone.keys().collect::<Vec<_>>());
        assert_eq!(desk, phone);
        for device in [&self.desk, &self.phone] {
            assert!(self.sync(device).nothing(), "{} has more to say", device.name);
        }
    }

    /// Every byte in the place, for what must never be there.
    fn everything(&self) -> Vec<u8> {
        fn walk(folder: &Path, out: &mut Vec<u8>) {
            for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
                out.extend_from_slice(entry.file_name().to_string_lossy().as_bytes());
                if entry.path().is_dir() {
                    walk(&entry.path(), out);
                } else {
                    out.extend(std::fs::read(entry.path()).expect("read"));
                }
            }
        }
        let mut out = Vec::new();
        walk(self.folder.path(), &mut out);
        out
    }
}

#[test]
fn what_one_device_has_the_other_gets() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1, 2, 2]);
    pair.phone.deck("b", "Reed", &[3]);
    for at in [
        "ai/MEMORY.md",
        "custom-art/1/own.png",
        "present/p.json",
        "duel/replays/r.json",
        "world/w/world.json",
        "shootout/a/x.priors.json",
        "deckversions/a/v.json",
    ] {
        // One that is a document has to be whole.
        pair.desk.write(at, &if at.contains(".json") { format!("{at:?}") } else { at.to_string() });
    }
    let auto_save = {
        let app = &mut *pair.desk.app.borrow_mut();
        app.with(|webs: &mut Webs, app| webs.create(app, "A field"));
        app.update_settings(|settings| settings.auto_save_on = !settings.auto_save_on);
        // The builder's two choices, which the classic app's row keeps.
        app.builder.format = Format::Ocg;
        app.builder.prefs.search_effects = !app.builder.prefs.search_effects;
        app.follow_rules();
        app.settings().auto_save_on
    };
    let effects = pair.desk.app.borrow().builder.prefs.search_effects;
    pair.settle();
    assert_eq!((pair.desk.decks(), pair.phone.decks()), (vec!["Moss".to_string(), "Reed".into()], pair.desk.decks()));
    assert_eq!(pair.phone.read("custom-art/1/own.png").as_deref(), Some("custom-art/1/own.png"));
    let phone = &mut *pair.phone.app.borrow_mut();
    assert_eq!(phone.settings().auto_save_on, auto_save);
    assert_eq!((phone.builder.format, phone.builder.prefs.search_effects), (Format::Ocg, effects));
    assert!(!phone.follow_rules(), "the rules are the new format's already");
    assert_eq!(phone.with(|webs: &mut Webs, _| webs.library().webs[0].name.clone()), "A field");
}

/// The row the tablet app of August left, with a key that no later version has: a sync that brings another format keeps it here for good,
/// and the key beside it.
#[test]
fn a_format_that_comes_is_kept_beside_a_key_no_later_version_has() {
    use neue_core::stored::documents::CLASSIC_UI;
    let mut pair = Pair::new();
    let row = r#"{"themeMode":"SYSTEM","cardBack":"OVAL","format":"TCG"}"#;
    prefs::upsert(pair.phone.app.borrow().library.as_deref().expect("a library"), CLASSIC_UI, row).expect("written");
    // The app itself, as after the switch: both choices go between devices.
    (pair.desk.switched, pair.phone.switched) = (true, true);
    pair.phone.restart();
    pair.settle();
    pair.desk.app.borrow_mut().builder.format = Format::Ocg;
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    pair.phone.restart();
    assert_eq!(pair.phone.decks(), ["Moss"], "the rest came too");
    let phone = pair.phone.app.borrow();
    let library = phone.library.as_deref().expect("a library");
    assert_eq!(prefs::classic_ui(library).expect("read").value.format, Format::Ocg);
    let kept = prefs::get(library, CLASSIC_UI).expect("read").expect("kept");
    assert!(kept.contains(r#""cardBack":"OVAL""#), "{kept}");
}

/// The window reads the whole library each time, so a first sync of two hundred decks and their versions took ten times as long as
/// it had to, and the window stood for each.
#[test]
fn the_window_is_not_asked_for_all_it_holds_for_each_deck_and_file_that_comes() {
    let looks = |many: i32| {
        let pair = Pair::new();
        for n in 0..many {
            pair.desk.deck(&format!("d{n}"), &format!("Moss {n}"), &[n + 1]);
            pair.desk.write(&format!("deckversions/d{n}/v.json"), &format!("[{n}]"));
        }
        pair.sync(&pair.desk);
        let sends = pair.desk.looks.get();
        pair.sync(&pair.phone);
        assert_eq!(pair.phone.decks().len(), pair.desk.decks().len());
        (sends, pair.phone.looks.get())
    };
    assert_eq!(looks(20), looks(1));
}

/// B1531: an app put back to the version before it finds what the newer one kept. What another device changes comes all the same, and
/// what this version does not know of its own documents is in them still.
#[test]
fn what_a_newer_app_left_here_stops_no_sync_and_stays() {
    use neue_core::stored::documents;
    let mut pair = Pair::new();
    // As the app itself after the switch.
    (pair.desk.switched, pair.phone.switched) = (true, true);
    let web = pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.create(app, "A field"));
    pair.desk.app.borrow_mut().update_settings(|settings| settings.zen_labels = !settings.zen_labels);
    pair.settle();
    let kept = [documents::NEUE_UI, documents::WEBS, documents::CLASSIC_UI];
    {
        let app = pair.phone.app.borrow();
        let library = app.library.as_deref().expect("a library");
        for key in kept {
            let text = prefs::get(library, key).expect("read").unwrap_or_else(|| r#"{"format":"TCG"}"#.into());
            prefs::upsert(library, key, &text.replacen('{', r#"{"fromLater":1,"#, 1)).expect("written");
        }
    }
    pair.phone.restart();
    let auto_save = {
        let app = &mut *pair.desk.app.borrow_mut();
        app.update_settings(|settings| settings.auto_save_on = !settings.auto_save_on);
        app.with(|webs: &mut Webs, app| webs.set_notes(app, &web, "bog"));
        app.builder.format = Format::Ocg;
        app.settings().auto_save_on
    };
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    pair.phone.restart();
    let phone = &mut *pair.phone.app.borrow_mut();
    let format = prefs::classic_ui(phone.library.as_deref().expect("a library")).expect("read").value.format;
    assert_eq!((phone.settings().auto_save_on, format), (auto_save, Format::Ocg));
    assert_eq!(phone.with(|webs: &mut Webs, _| webs.library().webs[0].notes.clone()), "bog");
    for key in kept {
        let text = prefs::get(phone.library.as_deref().expect("a library"), key).expect("read").expect("kept");
        assert!(text.contains(r#""fromLater":1"#), "{key}: {text}");
    }
}

#[test]
fn what_is_this_devices_own_never_leaves_it() {
    let pair = Pair::new();
    let planted = "planted-7Qx";
    for at in [
        "secrets/credentials.json",
        "ai/credentials.json",
        "ai/run/x",
        "ai/cache/x",
        "ai/traces/x.jsonl",
        "ai/crews/c/log.jsonl",
        "ai/courses/c/course.json",
        "ai/swarm/s/journal.jsonl",
        "ai/remote/phones.json",
        "ai/sessions/seat-1.json",
        "cli-run/x",
        "browser/login",
        "site/site.json",
        "operator/log.jsonl",
        "crashes/x.json",
        "duel/current.json",
        "duel/logged.txt",
        "duel/net/seat-7.txt",
        "present/p/takes/t.json",
        "world/w/.py/ygo.py",
        "fxcache/x",
        "seminar-audio/x",
        "logs/neue.log",
        "backups/x.nmtbackup",
    ] {
        pair.desk.write(at, planted);
    }
    pair.desk.write("ai/sessions/one.json", &format!(r#"{{"mode" : "ai-vs-ai","x":"{planted}"}}"#));
    pair.desk.app.borrow_mut().update_settings(|settings| {
        settings.sync.webdav_user = planted.into();
        settings.lounge.address = planted.into();
    });
    // What a person says to Ai is theirs on every device, whatever is in it.
    pair.desk.write("ai/sessions/two.json", r#"{"mode":"chat","x":"ai-vs-ai"}"#);
    pair.desk.write("ai/guides/a.md", r#"{"mode":"ai-vs-ai"}"#);
    pair.settle();
    assert!(["ai/sessions/two.json", "ai/guides/a.md"].iter().all(|at| pair.phone.read(at).is_some()));
    let everything = pair.everything();
    assert!(!everything.windows(planted.len()).any(|part| part == planted.as_bytes()), "it left the device");
}

/// Nor does it come from one, by the name the app gives it or by another that a disk may take for it.
#[test]
fn what_is_this_devices_own_never_comes_to_it() {
    let own = ["ai/run/x", "ai/remote/x", "ai/crews/c/x", "ai/swarm/s/x", "ai/courses/c/x", "duel/current.json"];
    let spelt = ["ai/Run/x", "ai/Remote/x", "ai/Crews/c/x", "ai/Swarm/s/x", "ai/Courses/c/x", "duel/Current.json"];
    // A file in the place of a folder of the device's own, or a folder in a file's.
    let instead = ["ai/crews", "ai/Remote", "ai/swarm", "ai/run", "ai/courses", "duel/logged.txt/x"];
    let pair = Pair::new();
    let items: Vec<(&str, &str)> = own.iter().chain(&spelt).chain(&instead).map(|path| (*path, "made up")).collect();
    newer(&pair, &[&items[..], &[("ai/MEMORY.md", "- kept")]].concat());
    for _ in 0..3 {
        pair.sync(&pair.desk);
    }
    for (path, _) in items {
        assert_eq!(pair.desk.read(path), None, "{path}");
    }
    assert_eq!(pair.desk.read("ai/MEMORY.md").as_deref(), Some("- kept"));
}

/// A file by a name that travelled once and does not now, which both have, is told as deleted by neither, and stands where it is.
#[test]
fn what_no_longer_travels_is_not_told_as_deleted() {
    let (then, now) = ("ai/notes/a.md", "ai/my_notes/a.md");
    let pair = Pair::new();
    pair.desk.write(then, "- mine");
    pair.settle();
    // As the version before left it: agreed by a name it took.
    for device in [&pair.desk, &pair.phone] {
        let folder = |path: &str| device.root.file_path(path.rsplit_once('/').expect("a folder").0).expect("its place");
        std::fs::rename(folder(then), folder(now)).expect("named so");
        let state = device.read("sync/state.json").expect("agreed");
        assert!(state.contains(then), "{state}");
        device.root.write("sync/state.json", state.replace(then, now).as_bytes()).expect("written");
    }
    let place = pair.place();
    for name in place.list("devices").expect("listed") {
        let at = format!("devices/{name}");
        let list = String::from_utf8(place.read(&at).expect("read").expect("there")).expect("words");
        place.write(&at, list.replace(then, now).as_bytes()).expect("written");
    }
    for device in [&pair.desk, &pair.phone, &pair.desk, &pair.phone] {
        pair.sync(device);
        assert!(!said(&pair, now).values().any(Option::is_none), "{:?}", said(&pair, now));
    }
    for device in [&pair.desk, &pair.phone] {
        assert_eq!(device.read(now).as_deref(), Some("- mine"), "{}", device.name);
    }
}

/// What was read in a conversation on another device is not known here: it is marked before its file is in its place, all of a sync's
/// at once, and none that did not come.
#[test]
fn a_conversation_from_another_device_is_marked_before_it_is_here() {
    let pair = Pair::new();
    let talk = |words: &str| format!(r#"{{"id":"x","title":"{words}"}}"#);
    pair.desk.write("ai/sessions/both.json", &talk("begun"));
    pair.desk.write("ai/sessions/own.json", &talk("own"));
    pair.settle();
    assert!(pair.desk.talks.take().is_empty(), "what is its own did not come");
    assert_eq!(pair.phone.talks.take().len(), 1);
    pair.phone.write("ai/sessions/both.json", &talk("gone on with"));
    pair.phone.write("ai/sessions/new.json", &talk("new"));
    pair.phone.write("ai/MEMORY.md", "- a word");
    // The app ends in between: neither is here unmarked, and each comes again.
    pair.sync(&pair.phone);
    pair.desk.marked_talks_alone.set(true);
    assert!(pair.desk.sync(&pair.place()).is_err());
    assert_eq!(pair.desk.read("ai/sessions/new.json"), None);
    assert_eq!(pair.desk.read("ai/sessions/both.json"), Some(talk("begun")));
    pair.desk.marked_talks_alone.set(false);
    pair.desk.talks.take();
    pair.desk.restart();
    pair.sync(&pair.desk);
    let mut marked = pair.desk.talks.take();
    for at_once in &mut marked {
        at_once.sort();
    }
    let found = [("both".to_string(), Some(talk("begun"))), ("new".to_string(), None)];
    assert_eq!(marked, [found.to_vec()], "once, together, and before");
    assert_eq!(pair.desk.read("ai/sessions/both.json"), Some(talk("gone on with")));
    assert_eq!(pair.desk.read("ai/sessions/new.json"), Some(talk("new")));
    // One deleted elsewhere brings nothing.
    pair.phone.root.remove_file("ai/sessions/new.json").expect("gone");
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read("ai/sessions/new.json"), None);
    assert!(pair.desk.talks.take().is_empty());
}

/// What one device does before it syncs.
type Deed = fn(&Device);

const DEEDS: [(&str, Deed); 7] = [
    ("nothing", |_| {}),
    ("renames the deck", |d| d.deck("a", if d.name == "Desk" { "Desk's" } else { "Phone's" }, &[1])),
    ("changes its cards", |d| d.deck("a", "Moss", if d.name == "Desk" { &[7] } else { &[8] })),
    ("deletes the deck", |d| d.drop_deck("a")),
    ("adds a deck", |d| d.deck(d.name, d.name, &[9])),
    ("writes a memory", |d| {
        d.write(
            "ai/MEMORY.md",
            if d.name == "Desk" { "- One.\n- From the desk.\n" } else { "- One.\n- From the phone.\n" },
        );
    }),
    ("changes a file", |d| d.write("shootout/a/x.priors.json", &format!("{:?}", d.name))),
];

/// Every pair of deeds, the desk's sync first and the phone's first, by a clock that is right and by one an hour behind.
#[test]
fn every_order_of_edits_settles_and_loses_nothing() {
    for (mine, desk) in DEEDS {
        for (theirs, phone) in DEEDS {
            for (phone_first, behind) in [(false, false), (true, false), (false, true), (true, true)] {
                let what =
                    format!("the desk {mine}, the phone {theirs}, phone first {phone_first}, an hour behind {behind}");
                let pair = Pair::new();
                pair.desk.deck("a", "Moss", &[1]);
                pair.desk.write("ai/MEMORY.md", "- One.\n");
                pair.desk.write("shootout/a/x.priors.json", "\"before\"");
                pair.settle();
                desk(&pair.desk);
                let hour = if behind { 3_600_000 } else { 0 };
                NOW.with(|now| now.set(now.get() - hour));
                phone(&pair.phone);
                if phone_first {
                    pair.sync(&pair.phone);
                }
                NOW.with(|now| now.set(now.get() + hour));
                pair.settle();
                let decks = pair.desk.decks();
                let has = |cards: &[i32]| {
                    let app = pair.desk.app.borrow();
                    let all = decks::all(app.library.as_deref().expect("a library")).expect("read");
                    all.iter().any(|d| d.entry.deck.main.iter().map(|c| c.0).eq(cards.iter().copied()))
                };
                for (of, name, cards) in [(mine, "Desk", 7), (theirs, "Phone", 8)] {
                    match of {
                        "renames the deck" => {
                            assert!(decks.iter().any(|d| d.starts_with(&format!("{name}'s"))), "{what}: {decks:?}");
                        }
                        "changes its cards" => assert!(has(&[cards]), "{what}: {decks:?}"),
                        "adds a deck" => assert!(decks.contains(&name.to_string()), "{what}: {decks:?}"),
                        "writes a memory" => {
                            let memory = pair.phone.read("ai/MEMORY.md").expect("there");
                            assert!(memory.contains(&format!("From the {}", name.to_lowercase())), "{what}: {memory}");
                        }
                        _ => {}
                    }
                }
                // A deletion holds against nothing done, and an edit beats it.
                let edits = |of: &str| ["renames the deck", "changes its cards"].contains(&of);
                let gone = [mine, theirs].contains(&"deletes the deck") && !edits(mine) && !edits(theirs);
                assert_eq!(has(&[1]) || edits(mine) || edits(theirs), !gone, "{what}: {decks:?}");
            }
        }
    }
}

/// A place that fails at its nth call, before it is done or after.
struct Fails<'a> {
    place: &'a dyn SyncStore,
    left: Cell<u32>,
    after: bool,
}

impl Fails<'_> {
    fn through<T>(&self, does: impl FnOnce() -> Result<T, SyncError>) -> Result<T, SyncError> {
        let left = self.left.get();
        self.left.set(left.wrapping_sub(1));
        let cut = || Err(SyncError::said("cut"));
        if left == 0 && !self.after {
            return cut();
        }
        let done = does();
        if left == 0 { cut() } else { done }
    }
}

impl SyncStore for Fails<'_> {
    fn label(&self) -> String {
        self.place.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.through(|| self.place.list(folder))
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.through(|| self.place.read(name))
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.through(|| self.place.write(name, bytes))
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.place.delete(name)
    }
}

/// A place on which something happens as the first content is fetched from it.
struct Meanwhile<'a> {
    place: &'a dyn SyncStore,
    happens: Cell<Option<Box<dyn FnOnce() + 'a>>>,
}

impl SyncStore for Meanwhile<'_> {
    fn label(&self) -> String {
        self.place.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.place.list(folder)
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        if name.starts_with(BLOBS)
            && let Some(happens) = self.happens.take()
        {
            happens();
        }
        self.place.read(name)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.place.write(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.place.delete(name)
    }
}

/// What a cloud's folder leaves beside a device's list, empty or cut short for good (B809).
#[test]
fn a_broken_copy_of_a_list_stops_three_syncs_and_no_more() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    let devices = pair.folder.path().join("NeueMasterTool/devices");
    let lists = |own: bool| {
        let all = std::fs::read_dir(&devices)
            .expect("the lists")
            .map(|f| f.expect("one").file_name().into_string().expect("a name"));
        let mut all: Vec<String> = all.filter(|name| name.contains(' ') != own).collect();
        all.sort();
        all
    };
    let (list, held) = (lists(true)[0].clone(), std::fs::read(devices.join(&lists(true)[0])).expect("read"));
    let copy = devices.join(list.replace(".json", " (conflicted copy).json"));
    for broken in [&b""[..], &held[..held.len() / 2]] {
        std::fs::write(&copy, broken).expect("left");
        pair.desk.deck("b", "Reed", &[i32::try_from(broken.len()).expect("small")]);
        for _ in 0..3 {
            assert!(
                pair.desk.sync(&pair.place()).is_err_and(|why| why.to_string().contains("Could not read devices/"))
            );
        }
        let first = |device: &Device| {
            let clock = Rc::new(now);
            let who = Who {
                switched: false,
                name: device.name,
                root: &device.root,
                version: "1",
                clock,
                books: &BookLock::default(),
            };
            run_once(&pair.place(), "here", &who, device, None)
        };
        let (done, .., passed) = first(&pair.desk);
        assert_eq!((done.expect("it goes on").sent, passed), (1, lists(false)));
        assert_eq!(first(&pair.desk).4, Vec::<String>::new(), "it is said once");
        // An hour is enough too, for a device that seldom syncs.
        assert!(pair.phone.sync(&pair.place()).is_err());
        NOW.with(|now| now.set(now.get() + 3_600_000));
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Moss", "Reed"]);
        assert_eq!(std::fs::read(&copy).expect("never deleted"), broken);
    }

    // Whole at last, it is read as any copy is. With the list itself cut off beside it nothing vouches for what that held, and the other
    // device waits, until the one it is of writes it anew (B1161): then the copy is passed by as ever.
    std::fs::write(&copy, &held).expect("whole");
    pair.settle();
    std::fs::write(&copy, b"{").expect("broken");
    std::fs::write(devices.join(&list), b"").expect("broken");
    let of = |device: &Device| memory::on_disk(&device.root).expect("agreed").device + ".json";
    let (own, other) = if of(&pair.desk) == list { (&pair.desk, &pair.phone) } else { (&pair.phone, &pair.desk) };
    for _ in 0..4 {
        NOW.with(|now| now.set(now.get() + 3_600_000));
        assert!(other.sync(&pair.place()).is_err(), "nothing vouches for what the list held");
    }
    pair.desk.drop_deck("a");
    assert!(own.sync(&pair.place()).is_err(), "the copy still stops this one");
    NOW.with(|now| now.set(now.get() + 3_600_000));
    for _ in 0..3 {
        let _ = (pair.desk.sync(&pair.place()), pair.phone.sync(&pair.place()));
    }
    pair.settle();
    assert_eq!(pair.phone.decks(), ["Reed"], "and what was deleted meanwhile stays deleted");
}

/// The Kotlin app names a device in letters and figures of any kind, and fewer of them now and then.
#[test]
fn a_broken_copy_of_a_kotlin_devices_list_is_passed_by_too() {
    use neue_core::kotlinx::Map;
    use neue_core::sync::sync::{FORMAT, Manifest, encode};
    for (id, passed) in [("d7pvlys5lxtkm", true), ("dx0y4k9qz", true), ("rowan", false)] {
        let mut pair = Pair::new();
        // As the app itself after the switch: a preview touches no place of Kotlin's.
        pair.desk.switched = true;
        let list = Manifest {
            device: id.into(),
            name: "Tablet".into(),
            at: now(),
            items: Map::default(),
            format: FORMAT,
            app: None,
        };
        let place = pair.place();
        let whole = encode(&list).expect("words");
        place.write(&format!("devices/{id}.json"), whole.as_bytes()).expect("sent");
        place.write(&format!("devices/{id} 2.json"), b"").expect("left");
        for _ in 0..3 {
            assert!(pair.desk.sync(&place).is_err_and(|why| why.to_string().contains("Could not read devices/")));
        }
        let done = pair.desk.sync(&place);
        assert_eq!(done.is_ok(), passed, "{id}: {done:?}");
        // One that is not of the device it is named after vouches for nothing.
        place.write(&format!("devices/{id}.json"), whole.replace(id, "another-one").as_bytes()).expect("sent");
        assert!(pair.desk.sync(&place).is_err(), "{id}");
    }
}

/// B814: old crews cleared on one device are cleared on the other, each device's lines a file of its own that only it writes.
#[test]
fn what_one_device_cleared_of_its_crews_goes_on_the_other_and_both_keep_every_line() {
    let pair = Pair::new();
    let history = |of: &str| format!("ai/{}/{of}/log-5.json", crew_clearing::FOLDER);
    let line = |of: &str| format!("ai/{}/ended-{of}-600.jsonl", crew_clearing::FOLDER);
    pair.desk.write(&history("s-1"), "{}");
    pair.phone.write(&history("s-2"), "{}");
    pair.settle();
    // Each clears its own, before either has heard of the other's.
    for (device, conversation, of) in [(&pair.desk, "s-1", "abc"), (&pair.phone, "s-2", "def")] {
        NOW.with(|now| now.set(now.get() + 1_000));
        device.write(&line(of), &format!("{{\"id\":\"{conversation}/log-5\"}}\n"));
        device.root.remove_file(&history(conversation)).expect("cleared");
    }
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        assert!(device.read(&history("s-1")).is_none() && device.read(&history("s-2")).is_none(), "{}", device.name);
        for of in ["abc", "def"] {
            assert!(device.read(&line(of)).is_some_and(|text| text.contains("log-5")), "{} {of}", device.name);
        }
    }
}

#[test]
fn a_sync_cut_off_anywhere_leaves_the_place_readable_and_is_made_good() {
    for after in [false, true] {
        for at in 0..60 {
            let pair = Pair::new();
            pair.desk.deck("a", "Moss", &[1]);
            pair.settle();
            pair.phone.deck("a", "Phone's", &[2]);
            pair.sync(&pair.phone);
            pair.desk.deck("a", "Desk's", &[3]);
            pair.desk.deck("b", "New", &[4]);
            pair.desk.write("ai/MEMORY.md", "- One.\n");
            let place = pair.place();
            let fails = Fails { place: &place, left: Cell::new(at), after };
            let cut = pair.desk.sync(&fails).is_err();
            // The app was closed in the middle of it. The other device syncs with what is there.
            pair.desk.restart();
            pair.sync(&pair.phone);
            pair.settle();
            let decks = pair.phone.decks();
            for name in ["Desk's", "Phone's", "New"] {
                assert!(decks.iter().any(|d| d.starts_with(name)), "cut at {at}, {after}: {decks:?}");
            }
            if !cut {
                assert!(at > 5, "it has more to ask of the place than {at}");
                break;
            }
        }
    }
}

/// What came before the line broke, or the system closed the app, is no edit of this device's: changed again where it came from,
/// it is the newer one that stands, with no copy of the older kept beside it.
#[test]
fn what_came_in_a_sync_that_was_cut_off_is_not_taken_for_an_edit_made_here() {
    let mut came = 0;
    for at in 0..60 {
        let pair = Pair::new();
        for id in ["a", "b", "c"] {
            pair.desk.deck(id, id, &[1]);
        }
        pair.desk.write("ai/MEMORY.md", "- One.\n");
        pair.settle();
        for id in ["a", "b", "c"] {
            pair.desk.deck(id, &format!("{id} two"), &[2]);
        }
        pair.desk.write("ai/MEMORY.md", "- Two.\n");
        pair.sync(&pair.desk);
        let place = pair.place();
        let cut = pair.phone.sync(&Fails { place: &place, left: Cell::new(at), after: false }).is_err();
        pair.phone.restart();
        let decks = pair.phone.decks();
        came += usize::from(cut && decks.iter().any(|d| d.ends_with("two")));
        for id in ["a", "b", "c"] {
            pair.desk.deck(id, &format!("{id} three"), &[3]);
        }
        // An edit of the phone's own over what came is still one, and both are kept.
        let own = cut && decks.contains(&"a two".to_string()) && at % 2 == 0;
        if own {
            pair.phone.deck("a", "a, the phone's", &[4]);
        }
        pair.sync(&pair.desk);
        let copies = pair.sync(&pair.phone).copies;
        assert_eq!(copies, i32::from(own), "cut at {at}: {decks:?}, then {:?}", pair.phone.decks());
        pair.settle();
        assert!(pair.phone.root.read("sync/taken.jsonl").is_err(), "a sync that ends leaves no journal");
        if !cut {
            assert!(came > 2, "a deck came before the cut in {came}");
            return;
        }
    }
    panic!("it never ends");
}

/// The same in a folder of this computer, where decks are put in the library before their turn: a sync that ends at a file the place
/// has lost, before the turn of any deck, has them here all the same.
#[test]
fn decks_put_in_place_before_their_turn_are_not_taken_for_edits_made_here() {
    let pair = Pair::new();
    let place = pair.place();
    assert!(place.near());
    let edit = |to: &str| {
        for id in ["a", "b", "c"] {
            pair.desk.deck(id, &format!("{id} {to}"), &[i32::try_from(to.len()).expect("few")]);
        }
    };
    edit("one");
    pair.desk.write("ai/MEMORY.md", "- One.\n");
    pair.settle();
    edit("second");
    pair.desk.write("ai/MEMORY.md", "- Two.\n");
    pair.sync(&pair.desk);
    let blob = pair.folder.path().join(format!("NeueMasterTool/{BLOBS}/{}", neue_core::sync::sha256::hex(b"- Two.\n")));
    std::fs::remove_file(&blob).unwrap_or_else(|why| panic!("{}: {why}", blob.display()));
    assert!(pair.phone.sync(&place).is_err(), "it stops at the file that is gone");
    pair.phone.restart();
    assert_eq!(pair.phone.decks(), ["a second", "b second", "c second"], "and has the decks");
    edit("third time");
    pair.sync(&pair.desk);
    // The desk sends again what the place lost.
    pair.desk.write("ai/MEMORY.md", "- Three.\n");
    pair.sync(&pair.desk);
    assert_eq!(pair.sync(&pair.phone).copies, 0, "{:?}", pair.phone.decks());
}

/// A newer app's deck with a field this one does not know, put in the library before its turn in a sync that then ended, is not said to
/// be here as it came: the next sync sent what this app holds of it over the newer app's.
#[test]
fn a_newer_apps_deck_put_in_place_before_its_turn_is_never_sent_back_poorer() {
    use neue_core::sync::sha256;
    let pair = Pair::new();
    pair.desk.deck("a", "First", &[1]);
    pair.desk.write("ai/MEMORY.md", "- One.\n");
    pair.settle();
    let whole = r#"{"name":"Newer","main":[1,2],"extra":[],"side":[],"notes":"","future":{"made":"up"}}"#;
    newer(&pair, &[("ai/MEMORY.md", "- Two.\n"), ("decks/d.json", whole)]);
    let lost = format!("{BLOBS}/{}", sha256::hex(b"- Two.\n"));
    let blob = pair.folder.path().join(format!("NeueMasterTool/{lost}"));
    std::fs::remove_file(&blob).unwrap_or_else(|why| panic!("{}: {why}", blob.display()));
    assert!(pair.phone.sync(&pair.place()).is_err(), "it stops at the file that is gone");
    pair.phone.restart();
    assert!(pair.phone.decks().contains(&"Newer".to_string()), "and has the deck: {:?}", pair.phone.decks());
    pair.place().write(&lost, b"- Two.\n").expect("sent again");
    pair.sync(&pair.phone);
    let said = said(&pair, "decks/d.json");
    assert!(said.contains_key("rs-newer") && said.len() > 1, "the phone tells of it too: {said:?}");
    let sent = sha256::hex(whole.as_bytes());
    assert!(said.values().all(|hash| hash.as_deref() == Some(sent.as_str())), "{sent}: {said:?}");
}

/// So it is where the next sync ends with the library marked and nothing written down yet, and the one after it.
#[test]
fn what_came_before_a_cut_is_known_though_the_library_was_marked_anew() {
    let pair = Pair::new();
    let desk_has = |name: &str| ["a", "b"].iter().for_each(|id| pair.desk.deck(id, &format!("{id} {name}"), &[1]));
    desk_has("one");
    pair.settle();
    pair.phone.marked_alone.set(true);
    for name in ["two", "three", "four"] {
        desk_has(name);
        pair.sync(&pair.desk);
        if name == "four" {
            pair.phone.marked_alone.set(false);
            assert_eq!(pair.sync(&pair.phone).copies, 0, "{:?}", pair.phone.decks());
        } else {
            assert!(pair.phone.sync(&pair.place()).is_err());
            assert!(pair.phone.decks().contains(&format!("a {name}")), "it came");
        }
    }
    pair.settle();
    assert_eq!(pair.phone.decks().len(), 2);
}

/// A device put back to a copy of its folder (Before this Neue) that writes one more thing before it syncs again: what stands in the
/// newer list of its own was never taken out (`docs/rust/BUGS.md`, B902).
#[test]
fn a_device_put_back_to_an_older_copy_takes_nothing_out() {
    let mut pair = Pair::new();
    pair.desk.write("ai/MEMORY.md", "- One.\n");
    pair.desk.deck("a", "one", &[1]);
    pair.settle();
    let (data, kept) = (pair.desk.dir.path().join("data"), pair.desk.dir.path().join("kept"));
    pair.desk.app.borrow_mut().library = None;
    over_the_switch::copy(&data, &kept, ("", ""));
    pair.desk.restart();
    pair.desk.write("ai/MEMORY.md", "- One.\n- Since.\n");
    pair.desk.deck("b", "since", &[2]);
    pair.settle();
    pair.desk.app.borrow_mut().library = None;
    std::fs::remove_dir_all(&data).expect("set aside");
    over_the_switch::copy(&kept, &data, ("", ""));
    pair.desk.root = DataRoot::open_at(&data).expect("a data folder");
    pair.desk.restart();
    pair.desk.write("ai/MEMORY.md", "- One.\n- Back.\n");
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        let memory = device.read("ai/MEMORY.md").expect("there");
        assert!(["One", "Since", "Back"].iter().all(|word| memory.contains(word)), "{}: {memory}", device.name);
        assert_eq!(device.decks(), ["one", "since"], "{}", device.name);
        assert!(device.read("sync/lists.txt").is_none(), "a sync that ends leaves no list to be known by");
    }
}

/// A line is a word on the library whose mark it says, and on no other; and on the state it was laid over it is the last word, though it be
/// the older. Of another state's it says only what is newer.
#[test]
fn a_line_under_another_librarys_mark_is_passed_over() {
    let pair = Pair::new();
    pair.desk.deck("a", "one", &[1]);
    pair.settle();
    let (root, mark) = (&pair.phone.root, pair.phone.read("sync/library.txt").expect("a mark"));
    let kept = memory::on_disk(root).expect("a state");
    let was = kept.items.0.iter().find(|(path, _)| path == "decks/a.json").expect("agreed").1.clone();
    let version = |at: i64| Version { hash: "f".repeat(64), at, ..was.clone() };
    let (now, before) = ((mark.clone(), kept.last_sync), (mark.clone(), kept.last_sync - 1));
    memory::took(root, &("another".into(), kept.last_sync), vec![("decks/a.json".to_string(), version(was.at + 9))]);
    memory::took(root, &before, vec![("decks/a.json".to_string(), version(was.at - 1))]);
    let resumed = |state: &SyncState| {
        let mut state = state.clone();
        assert!(memory::resume(root, &mut state, "here", &mark).expect("read").is_some());
        state.items.0
    };
    assert_eq!(resumed(&kept), kept.items.0);
    let holds = |version: Version| resumed(&kept).contains(&("decks/a.json".to_string(), version));
    memory::took(root, &before, vec![("decks/a.json".to_string(), version(was.at + 1))]);
    assert!(holds(version(was.at + 1)));
    for (over, at) in [(&now, was.at + 20), (&now, was.at + 10), (&now, was.at - 5)] {
        let gone = Version { hash: String::new(), at, deleted: true, ..was.clone() };
        memory::deletes(root, over, ("decks/a.json", &gone), None).expect("written");
        assert!(holds(gone), "the last word, at {at}");
    }
}

/// B1285: a deck, a note and a script are deleted elsewhere, and the app ended between the word of it here and the deed. The next sync does it,
/// and both are without them; one edited here since stays.
#[test]
fn what_was_about_to_be_deleted_as_the_app_ended_is_deleted_by_the_next_sync() {
    let (note, script) = ("ai/decks/a.md", "effects/900000101.js");
    for edited in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1]);
        pair.desk.write(note, "- Lead with it.");
        pair.desk.write(script, "// made up");
        pair.settle();
        pair.desk.drop_deck("a");
        for path in [note, script] {
            std::fs::remove_file(pair.desk.dir.path().join("data").join(path)).expect("deleted");
        }
        pair.sync(&pair.desk);
        let phone = &pair.phone;
        let kept = memory::on_disk(&phone.root).expect("a state");
        let over = (phone.read("sync/library.txt").expect("a mark"), kept.last_sync);
        let here = phone.here();
        for path in ["decks/a.json", note, script] {
            let was = neue_core::sync::taken::Was::of(&here[path]);
            let gone = Version { at: kept.last_sync + 1, device: "desk".into(), deleted: true, ..Version::default() };
            memory::deletes(&phone.root, &over, (path, &gone), Some(was)).expect("written");
        }
        if edited {
            phone.write(note, "- Lead with it. Always.");
        }
        pair.settle();
        for device in [&pair.desk, phone] {
            assert_eq!(device.decks(), Vec::<String>::new(), "{}", device.name);
            assert_eq!((device.read(note).is_some(), device.read(script)), (edited, None), "{}", device.name);
        }
    }
}

/// A journal says nothing to a library it was not written for, nor to one that meets its place afresh.
#[test]
fn a_journal_of_another_library_is_passed_over() {
    let pair = Pair::new();
    pair.desk.deck("a", "one", &[1]);
    pair.settle();
    let older = std::fs::read(pair.phone.dir.path().join("data").join(neue_store::FILE)).expect("a copy of it");
    pair.phone.deck("b", "b", &[1]);
    pair.settle();
    pair.desk.deck("a", "two", &[2]);
    pair.desk.deck("z", "z", &[2]);
    pair.sync(&pair.desk);
    let place = pair.place();
    let taken = (0..60).any(|at| {
        let _ = pair.phone.sync(&Fails { place: &place, left: Cell::new(at), after: false });
        pair.phone.root.read("sync/taken.jsonl").is_ok()
    });
    assert!(taken && pair.phone.decks().contains(&"two".to_string()));
    pair.phone.app.borrow_mut().library = None;
    std::fs::write(pair.phone.dir.path().join("data").join(neue_store::FILE), older).expect("put back");
    pair.phone.restart();
    pair.settle();
    assert!(
        pair.desk.decks().contains(&"two".to_string()),
        "the older deck never goes over the newer: {:?}",
        pair.desk.decks()
    );
}

#[test]
fn a_device_that_lost_its_library_deletes_nothing_anywhere() {
    for restored in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1]);
        pair.phone.deck("b", "Reed", &[2]);
        pair.settle();
        let library = pair.desk.dir.path().join("data").join(neue_store::FILE);
        let older = std::fs::read(&library).expect("a copy of it");
        pair.desk.deck("c", "Later", &[3]);
        pair.settle();
        pair.desk.lose_the_library();
        if restored {
            // An older copy put back in its place, which has a mark of its own time.
            pair.desk.app.borrow_mut().library = None;
            std::fs::write(&library, &older).expect("put back");
            pair.desk.restart();
        }
        assert_ne!(pair.desk.decks(), pair.phone.decks());
        assert!(pair.desk.root.read("sync/state.json").is_ok(), "what was agreed is still there");
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Later", "Moss", "Reed"], "restored {restored}");
        // And from then on a deletion is one again.
        pair.desk.drop_deck("a");
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Later", "Reed"]);
    }
}

#[test]
fn a_library_that_goes_in_the_middle_of_a_sync_is_met_afresh_by_the_next() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    pair.desk.deck("b", "Reed", &[2]);
    pair.desk.meanwhile.replace(Some(Box::new(Device::lose_the_library)));
    let _ = pair.desk.sync(&pair.place());
    pair.settle();
    assert_eq!(pair.phone.decks(), pair.desk.decks());
    assert!(pair.phone.decks().contains(&"Moss".to_string()), "{:?}", pair.phone.decks());
}

#[test]
fn a_sync_folder_emptied_here_or_there_loses_nothing() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    std::fs::remove_dir_all(pair.desk.dir.path().join("data/sync")).expect("emptied");
    pair.settle();
    std::fs::remove_dir_all(pair.folder.path().join("NeueMasterTool")).expect("emptied");
    pair.settle();
    assert_eq!((pair.desk.decks(), pair.phone.decks()), (vec!["Moss".to_string()], vec!["Moss".to_string()]));
}

/// Each device's own copy of the place, and what each wrote carried to the other: a folder that some program keeps in sync.
fn unseen(pair: &Pair, one: impl FnOnce(&Device), other: impl FnOnce(&Device)) {
    let copy = tempfile::tempdir().expect("a folder");
    let carried = |from: &Path, to: &Path, but: &str| {
        for folder in ["blobs", "devices"] {
            let (from, to) = (from.join("NeueMasterTool").join(folder), to.join("NeueMasterTool").join(folder));
            std::fs::create_dir_all(&to).expect("a folder");
            for file in std::fs::read_dir(from).expect("a folder").flatten() {
                if !file.file_name().to_string_lossy().contains(but) {
                    std::fs::copy(file.path(), to.join(file.file_name())).expect("carried");
                }
            }
        }
    };
    carried(pair.folder.path(), copy.path(), "nothing");
    one(&pair.desk);
    other(&pair.phone);
    pair.sync(&pair.desk);
    let phones = pair.phone.sync(&FolderPlace::new(copy.path())).expect("a sync");
    assert!(phones.sent > 0);
    let desks = super::memory::on_disk(&pair.desk.root).expect("a state").device;
    carried(copy.path(), pair.folder.path(), &desks);
}

/// The copy a sync keeps of a clash is sent with it: deleted before the other device settles the same clash, it does not come back from there,
/// and changed it is one deck (B1236).
#[test]
fn a_copy_deleted_or_changed_at_once_stays_so() {
    for change in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1]);
        pair.settle();
        unseen(&pair, |desk| desk.deck("a", "Moss", &[1, 2]), |phone| phone.deck("a", "Moss", &[1, 3]));
        assert_eq!(pair.sync(&pair.desk).copies, 1);
        let holds = pair.desk.holds();
        let copy = holds.keys().find_map(|path| path.strip_prefix("decks/copy-")?.strip_suffix(".json"));
        let copy = format!("copy-{}", copy.expect("a copy"));
        if change {
            pair.desk.deck(&copy, "Moss (from Desk)", &[1, 9]);
        } else {
            pair.desk.drop_deck(&copy);
        }
        pair.settle();
        let wanted: &[&str] = if change { &["Moss", "Moss (from Desk)"] } else { &["Moss"] };
        assert_eq!((pair.desk.decks(), pair.phone.decks()), (strings(wanted), strings(wanted)), "changed: {change}");
    }
}

fn strings(of: &[&str]) -> Vec<String> {
    of.iter().map(ToString::to_string).collect()
}

#[test]
fn two_versions_neither_had_seen_are_both_kept() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.write("ai/SOUL.md", "a voice");
    pair.settle();
    unseen(
        &pair,
        |desk| {
            desk.deck("a", "Moss", &[1, 2]);
            desk.write("ai/SOUL.md", "the desk's");
        },
        |phone| {
            phone.deck("a", "Moss", &[1, 3]);
            phone.write("ai/SOUL.md", "the phone's");
        },
    );
    let report = pair.sync(&pair.desk);
    assert_eq!((report.copies, report.aside), (1, vec!["ai/SOUL.md".to_string()]));
    pair.settle();
    assert_eq!(pair.phone.decks(), ["Moss", "Moss (from Desk)"], "one copy, though both settled it");
    assert_eq!(pair.desk.read("ai/SOUL.md").as_deref(), Some("the phone's"));
    let kept = pair.desk.root.files("sync/kept").expect("a folder");
    let [kept] = kept.as_slice() else { panic!("{kept:?}") };
    assert!(kept.starts_with("sync/kept/ai/SOUL (from Desk) "), "{kept}");
    assert_eq!(pair.desk.read(kept).as_deref(), Some("the desk's"));
    assert!(!pair.phone.holds().keys().any(|path| path.contains("kept")), "it stays on the device it was put aside on");
}

#[test]
fn what_was_put_aside_is_said_by_its_name() {
    let desk = Device::new("Desk");
    desk.deck("a.1", "Moss", &[1]);
    let web = desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.create(app, "Spring"));
    let said = |path: &str, count: usize| super::centre::aside(&desk.app.borrow(), path, count);
    assert_eq!(
        said("ai/SOUL.md", 1),
        "Ai's voice was changed on two devices. The newer is in use. The other is kept in the data folder, under sync/kept."
    );
    assert!(
        said("ai/skills/made-up/SKILL.md", 2)
            .starts_with("Ai's skill \u{201c}made-up\u{201d} and one other thing were")
    );
    assert!(said("present/p1.json", 4).starts_with("A presentation and 3 other things were changed on two devices."));
    let id = neue_core::ai::memory::ai_memory::safe_id("a.1");
    for (path, what) in [
        (format!("webs/{web}.json"), "The web \u{201c}Spring\u{201d}"),
        ("webs/gone.json".into(), "A web"),
        (format!("duel/combos/{id}.json"), "The book of combos of \u{201c}Moss\u{201d}"),
        (format!("effects/mapper/{id}/presets.json"), "What the Gameplay Mapper holds of \u{201c}Moss\u{201d}"),
        (format!("ai/proposals/{id}.json"), "What Ai proposes for the cards of \u{201c}Moss\u{201d}"),
        ("ai/proposals/gone.json".into(), "What Ai proposes for the cards of a deck"),
        ("duel/rulings.json".into(), "The table's list of house rulings"),
        ("duel/puzzles/p.json".into(), "A puzzle"),
        ("effects/900000777.js".into(), "A card's effect"),
        ("effects/played.json".into(), "Your marks on card effects"),
        ("art/900000001/a.png".into(), "Your own picture of a card"),
    ] {
        assert!(said(&path, 1).starts_with(&format!("{what} was changed on two devices.")), "{}", said(&path, 1));
    }
}

/// A card added to one list on each device, or one event's notes written on both, was gone from one of them with nobody told (B1751). The later
/// stands still; the other is kept whole, and said by its name.
#[test]
fn what_gives_way_in_a_document_is_kept_and_said() {
    for phone_is_later in [true, false] {
        let pair = Pair::new();
        let list = |ids: &[i32]| neue_core::stored::generated::CardList {
            id: "l".into(),
            name: "Handtraps".into(),
            ids: ids.to_vec(),
        };
        pair.desk.app.borrow_mut().update_settings(|s| s.card_lists = vec![list(&[1])]);
        pair.settle();
        let (one, two) = if phone_is_later { (&pair.desk, &pair.phone) } else { (&pair.phone, &pair.desk) };
        for (n, device) in [(2, one), (3, two)] {
            NOW.set(NOW.get() + 1_000);
            device.app.borrow_mut().update_settings(|s| {
                s.card_lists = vec![list(&[1, n])];
                s.foil = format!("made up {n}");
            });
            device.looks();
        }
        let quiet = pair.sync(&pair.desk);
        let report = pair.sync(&pair.phone);
        pair.settle();
        assert!(quiet.gave_way.is_empty());
        let loser = if phone_is_later { "Desk" } else { "Phone" };
        let gone = SaidOf {
            field: "cardLists".into(),
            name: "Handtraps".into(),
            device: "Desk".into(),
            mine: !phone_is_later,
            also: vec![2],
            without: Vec::new(),
        };
        assert_eq!(report.gave_way, [gone], "and the foil is nothing to tell of");
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(device.app.borrow().settings().card_lists, [list(&[1, 3])]);
        }
        let kept = pair.phone.root.files("sync/kept").expect("a folder");
        let [kept] = kept.as_slice() else { panic!("{kept:?}") };
        assert!(kept.starts_with(&format!("sync/kept/prefs/cardLists Handtraps (from {loser}) ")), "{kept}");
        let words = pair.phone.read(kept).expect("words");
        assert!(words.contains(r#""ids":[1,2]"#) && words.contains(loser), "{words}");
        let said = super::centre::gave_way(&pair.phone.app.borrow(), &report.gave_way).expect("said");
        let whose = if phone_is_later {
            "Yours is newer, and in use. The one from Desk"
        } else {
            "The one from Desk is newer, and in use. Yours"
        };
        let wanted =
            format!("Your list \u{201c}Handtraps\u{201d} was changed on two devices. {whose} also had one card.");
        assert_eq!(said, wanted);
    }
}

/// A sync that ends early after it kept what gave way keeps it once, when it is done again.
#[test]
fn what_gives_way_is_kept_once_wherever_a_sync_ends() {
    let mut ended = 0;
    for left in 0..12 {
        let pair = Pair::new();
        let list = |ids: &[i32]| {
            vec![neue_core::stored::generated::CardList { id: "l".into(), name: "Moss".into(), ids: ids.to_vec() }]
        };
        pair.desk.app.borrow_mut().update_settings(|s| s.card_lists = list(&[1]));
        pair.settle();
        for (n, device) in [(2, &pair.desk), (3, &pair.phone)] {
            NOW.set(NOW.get() + 1_000);
            device.app.borrow_mut().update_settings(|s| s.card_lists = list(&[1, n]));
            device.looks();
        }
        pair.sync(&pair.desk);
        let place = pair.place();
        ended += u32::from(pair.phone.sync(&Fails { place: &place, left: Cell::new(left), after: false }).is_err());
        NOW.set(NOW.get() + 1_000);
        pair.settle();
        assert_eq!(pair.phone.root.files("sync/kept").expect("a folder").len(), 1, "cut at {left}");
    }
    assert!(ended > 3, "{ended}");
}

/// Each says what kind of thing it is before its name, and a phone, which has no folder to open, says what can be done.
#[test]
fn what_gave_way_is_said_by_its_kind() {
    let app = Device::new("Phone").app;
    let app = app.borrow();
    let of = |field: &str, name: &str| SaidOf {
        field: field.into(),
        name: name.into(),
        device: "Desk".into(),
        mine: true,
        ..SaidOf::default()
    };
    let says = |all: &[SaidOf]| super::centre::gave_way(&app, all);
    for (field, name, what) in [
        ("cardLists", "Moss", "Your list \u{201c}Moss\u{201d} was"),
        ("events", "Lake Cup", "The event \u{201c}Lake Cup\u{201d} was"),
        ("games", "Ash", "The game against \u{201c}Ash\u{201d} was"),
        ("games", "", "A game in Prep was"),
        ("material", "", "The look Material was"),
        ("profile", "", "Your profile in Prep was"),
    ] {
        let said = says(&[of(field, name)]).expect("said");
        assert!(said.starts_with(&format!("{what} changed on two devices.")), "{said}");
        assert!(said.ends_with("Yours is kept in the data folder, under sync/kept."), "{said}");
    }
    let all: Vec<_> = (0..20).map(|_| of("cardLists", "Moss")).collect();
    assert_eq!(
        says(&all).as_deref(),
        Some(
            "Your list \u{201c}Moss\u{201d} and 19 other things were changed on two devices. The newer of each is in use. \
             The others are kept in the data folder, under sync/kept."
        )
    );
    assert_eq!(says(&[]), None);
    // All that one sync put aside is one note, or the last would stand alone: until it is put away, and with its folder.
    let report = SyncReport {
        aside: strings(&["ai/SOUL.md"]),
        replaced: strings(&["duel/rulings.json"]),
        gave_way: all,
        ..SyncReport::default()
    };
    let note = super::centre::put_by(&app, &report).expect("said");
    for part in ["Ai's voice was changed", "The table's list of house rulings was not the same", "Your list"] {
        assert!(note.words().contains(part), "{}", note.words());
    }
    assert!(note.acts() && note.lasts() > 3_600_000);
    assert!(super::centre::put_by(&app, &SyncReport::default()).is_none());
    // A list says what was on it, and no folder.
    let list = SaidOf { also: vec![1, 2], ..of("cardLists", "Moss") };
    let note =
        super::centre::put_by(&app, &SyncReport { gave_way: vec![list], ..SyncReport::default() }).expect("said");
    assert!(note.words().ends_with("Yours also had 2 cards.") && !note.acts(), "{}", note.words());
    let kept = super::centre::kept;
    assert_eq!(kept("Yours is", false, true), "Yours is kept on this device. To have it back, change it here again.");
    assert!(kept("The others are", true, true).ends_with("To have one back, change it here again."));
}

/// A list of cards says what was on it by the cards' names: three at most, and then how many more.
#[test]
fn what_was_on_a_list_is_said_by_name() {
    let mut app = Device::new("Phone").app.into_inner();
    let ids: Vec<i32> = (900_000_001..=900_000_005).collect();
    let names = ["Glass Bells", "Paper Lanterns", "Salt Road", "Reed Boat", "Lamp Oil"];
    let card =
        |(id, name): (&i32, &str)| Card { name: name.into(), ..unknown_card::of(CardId(*id), DeckSection::Main) };
    let cards = ids.iter().zip(names).map(card).collect();
    app.builder = BuilderState::new(cards, Deck::default(), "", StoredGroups::default(), "2026-12-15");
    let says = |also: &[i32], without: &[i32]| {
        let one = SaidOf {
            field: "cardLists".into(),
            name: "Moss".into(),
            device: "Desk".into(),
            mine: true,
            also: also.to_vec(),
            without: without.to_vec(),
        };
        let said = super::centre::gave_way(&app, &[one]).expect("said");
        said.split_once("in use. ").expect("two parts").1.to_string()
    };
    assert_eq!(says(&ids[..1], &[]), format!("Yours also had {}.", names[0]));
    assert_eq!(says(&ids[..2], &[]), format!("Yours also had {} and {}.", names[0], names[1]));
    assert_eq!(says(&ids, &[]), format!("Yours also had {}, {}, {} and 2 more.", names[0], names[1], names[2]));
    assert_eq!(says(&[], &ids[..1]), format!("Yours no longer had {}.", names[0]));
    assert_eq!(says(&ids[..1], &ids[1..2]), format!("Yours also had {}, and no longer {}.", names[0], names[1]));
    assert_eq!(says(&[1, ids[0]], &[]), format!("Yours also had {} and 1 more.", names[0]));
}

/// Of the settings and of Prep too, what stood here before the first meeting is kept whole and named; what every new device begins with, and what
/// the app writes by itself, is nothing anybody had (B1856).
#[test]
fn settings_and_prep_of_before_the_first_meeting_are_kept() {
    let pair = Pair::new();
    pair.desk.app.borrow_mut().update_settings(|s| s.foil = "made up".into());
    pair.sync(&pair.desk);
    pair.phone.app.borrow_mut().update_settings(|s| s.active_list = Some("gone".into()));
    let report = pair.sync(&pair.phone);
    assert_eq!((report.replaced, report.replaced_fields), (Vec::new(), Vec::new()), "a new device had nothing");

    let pair = Pair::new();
    for (device, name) in [(&pair.desk, "Rowan"), (&pair.phone, "Ash")] {
        let mut app = device.app.borrow_mut();
        app.update_settings(|s| s.theme = if name == "Ash" { NeueTheme::Ink } else { NeueTheme::Paper });
        app.with(|prep: &mut crate::prep::Prep, app| {
            let mut doc = prep.doc().clone();
            doc.profile.name = name.into();
            prep.commit(app, doc, false);
        });
    }
    let first = pair.sync(&pair.desk);
    assert!(first.replaced.is_empty());
    let report = pair.sync(&pair.phone);
    assert_eq!(report.replaced, ["prefs/neue.json", "prefs/prep.json"]);
    assert_eq!(report.replaced_fields, ["theme", "profile"]);
    assert_eq!(pair.phone.app.borrow().settings().theme, NeueTheme::Paper, "what wins is as it was");
    let kept = pair.phone.root.files("sync/kept").expect("a folder");
    let words: Vec<_> = kept.iter().filter_map(|file| pair.phone.read(file)).collect();
    assert!(words.len() == 2 && words.iter().any(|w| w.contains("INK")) && words.iter().any(|w| w.contains("Ash")));
    let app = pair.phone.app.borrow();
    let says = |paths: &[&str], fields: &[&str]| super::centre::replaced(&app, paths[0], paths.len(), &strings(fields));
    assert_eq!(
        says(&["prefs/neue.json"], &["theme"]),
        "Some of your settings were not the same here as on your other devices. Theirs are in use, the look among them. \
         Yours are kept in the data folder, under sync/kept."
    );
    assert!(says(&["prefs/prep.json"], &["profile"]).starts_with("Your profile in Prep was not the same"));
    assert!(
        says(&["ai/SOUL.md", "prefs/neue.json"], &["material"]).contains("are in use, the look Material among them.")
    );
}

/// A device that had files of its own before it met the others takes theirs, and puts its own aside, each said (B1751): they were written over
/// without a word. What is the same on both, and what it alone has, is nothing to say.
#[test]
fn what_a_device_had_before_it_met_the_others_is_put_aside() {
    let pair = Pair::new();
    for (device, whose) in [(&pair.desk, "the desk's"), (&pair.phone, "the phone's")] {
        device.write("ai/SOUL.md", whose);
        device.write("world/w/files/a.js", whose);
        device.write("effects/900000777.js", "the same");
    }
    pair.phone.write("ai/skills/mine/SKILL.md", "the phone's alone");
    // What a power cut left empty is nothing anybody had.
    pair.desk.write("world/w/files/b.js", "the desk's");
    pair.phone.write("world/w/files/b.js", "");
    pair.sync(&pair.desk);
    let report = pair.sync(&pair.phone);
    let mut replaced = report.replaced.clone();
    replaced.sort();
    assert_eq!((replaced, report.aside), (strings(&["ai/SOUL.md", "world/w/files/a.js"]), Vec::new()));
    assert_eq!(pair.phone.read("ai/SOUL.md").as_deref(), Some("the desk's"));
    let mut kept = pair.phone.root.files("sync/kept").expect("a folder");
    kept.sort();
    assert_eq!(kept.len(), 2, "{kept:?}");
    for file in &kept {
        assert_eq!(pair.phone.read(file).as_deref(), Some("the phone's"), "{file}");
    }
    assert_eq!(
        super::centre::replaced(&pair.phone.app.borrow(), "ai/SOUL.md", 1, &[]),
        "Ai's voice was not the same here as on your other devices. Theirs is in use. \
         Yours is kept in the data folder, under sync/kept."
    );
    pair.settle();
    assert_eq!(pair.desk.read("ai/skills/mine/SKILL.md").as_deref(), Some("the phone's alone"));
    assert!(pair.desk.root.files("sync/kept").unwrap_or_default().is_empty());
}

/// Nothing that travels is said by where it lies: a folder that is new among them has to have a word of its own.
#[test]
fn what_travels_is_never_said_by_its_path() {
    let desk = Device::new("Desk");
    let list = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-store/tests/stores.txt");
    let list = std::fs::read_to_string(list).expect("the list of stores");
    let rows = list.lines().filter(|line| !line.starts_with([' ', '#', '-'])).filter_map(|line| line.split_once(" | "));
    let places =
        rows.flat_map(|(places, _)| places.split(", ")).filter(|place| place.contains('/') && !place.contains(' '));
    for place in places.map(|place| place.replace('*', "xyz")) {
        let said = super::called::called(&desk.app.borrow(), &place);
        assert!(!said.contains('/') && !said.contains(".json"), "{place}: {said}");
    }
}

#[test]
fn what_does_not_read_waits_and_the_rest_goes_on() {
    let pair = Pair::new();
    pair.desk.write("ai/reports/a.json", "[]");
    pair.desk.write("ai/guides/a.book.json", r#"{"title":"Moss","chapters":[]}"#);
    pair.settle();
    // Cut off on the desk, by a disk that was full.
    pair.desk.write("ai/reports/a.json", "[{\"at\"");
    pair.desk.write("ai/guides/a.book.json", "{\"title\"");
    pair.desk.deck("a", "Moss", &[1]);
    let report = pair.sync(&pair.desk);
    assert_eq!(report.unread, ["ai/guides/a.book.json", "ai/reports/a.json"]);
    pair.sync(&pair.phone);
    assert_eq!(pair.phone.decks(), ["Moss"], "the deck went all the same");
    assert_eq!(pair.phone.read("ai/reports/a.json").as_deref(), Some("[]"));
    // Mended by hand, it goes on.
    pair.desk.write("ai/reports/a.json", "[ ]");
    pair.desk.write("ai/guides/a.book.json", r#"{"title":"Reed","chapters":[]}"#);
    pair.settle();
    assert_eq!(pair.phone.read("ai/reports/a.json").as_deref(), Some("[ ]"));
}

/// A deck's version that a power cut left short, empty or as noughts is not sent, whose good one another device has: cut short it waits
/// until the app has made it again, and one with nothing in it comes back (B1265).
#[test]
fn a_version_cut_short_is_not_sent_over_a_good_one() {
    let pair = Pair::new();
    let whole = r#"{"deckId":"a","print":"p1","name":"Moss","at":7,"main":[1,2,2],"extra":[],"side":[]}"#;
    let (at, only_here) = ("deckversions/a/p1.json", "deckversions/a/p2.json");
    pair.desk.write(at, whole);
    pair.settle();
    assert_eq!(pair.phone.read(at).as_deref(), Some(whole));
    for left in [&whole[..whole.len() / 2], "", &"\0".repeat(whole.len())] {
        pair.desk.write(at, left);
        pair.desk.write(only_here, left);
        let nothing = left.chars().all(|c| c == '\0');
        let waits = if nothing { vec![only_here] } else { vec![at, only_here] };
        assert_eq!(pair.sync(&pair.desk).unread, waits);
        assert_eq!(pair.desk.read(at).as_deref(), Some(if nothing { whole } else { left }));
        pair.sync(&pair.phone);
        assert_eq!((pair.phone.read(at).as_deref(), pair.phone.read(only_here)), (Some(whole), None), "{left:?}");
    }
    pair.desk.write(at, whole);
    pair.desk.write(only_here, whole);
    pair.settle();
    assert_eq!((pair.phone.read(at).as_deref(), pair.phone.read(only_here).as_deref()), (Some(whole), Some(whole)));
}

/// What a person wrote on a guide, and Ai's notes: a file that a power cut left with nothing in it is damaged, and never one whose
/// every entry was taken out (B1265). Whichever device has it, both have the good one after.
#[test]
fn a_file_left_empty_takes_nothing_away() {
    let marks = r#"{"version":1,"passes":[{"id":"p","name":"First","at":1}],"items":[{"id":"s","pass":"p","kind":"note","text":"Made up","at":2}]}"#;
    let held = [
        ("ai/guides/a.suggestions.json", marks),
        ("ai/MEMORY.md", "# Notes\n\n- Made up\n"),
        ("ai/other.txt", "made up"),
    ];
    for left in [String::new(), "\0".repeat(20)] {
        let pair = Pair::new();
        for (at, text) in held {
            pair.desk.write(at, text);
        }
        pair.settle();
        for (at, _) in held {
            pair.desk.write(at, &left);
        }
        // The other device writes something of its own meanwhile, or does not.
        let (memory, more) = (held[1].0, "# Notes\n\n- Made up\n- And more\n");
        pair.phone.write(memory, more);
        pair.sync(&pair.phone);
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(device.read(held[0].0).as_deref(), Some(marks), "{left:?}");
            assert_eq!(device.read(memory).as_deref(), Some(more), "{left:?}");
            assert_eq!(device.read(held[2].0).as_deref(), Some("made up"), "{left:?}");
        }
    }
    // One that an older app sent so already: the good one here goes over it.
    let pair = Pair::new();
    let at = held[0].0;
    pair.desk.write(at, marks);
    pair.settle();
    newer(&pair, &[(at, "")]);
    pair.settle();
    assert_eq!((pair.desk.read(at).as_deref(), pair.phone.read(at).as_deref()), (Some(marks), Some(marks)));
}

/// Noughts alone that an older app has sent already: as if they were not there, for what is merged and for what is one thing whole, and
/// whether it was changed here meanwhile or not (B1265).
#[test]
fn noughts_another_device_sent_are_not_taken() {
    let noughts = "\0".repeat(20);
    let of = [
        ("ai/MEMORY.md", "# Notes\n\n- One\n", "# Notes\n\n- One\n- Two\n"),
        ("ai/SOUL.md", "calm\n", "calmer\n"),
        ("duel/lines.txt", "s h1\n", "s h1\ns h2\n"),
    ];
    for (at, good, changed) in of {
        for stands in [good, changed] {
            let pair = Pair::new();
            pair.desk.write(at, good);
            pair.settle();
            newer(&pair, &[(at, &noughts)]);
            if stands != good {
                pair.desk.write(at, stands);
            }
            pair.settle();
            for device in [&pair.desk, &pair.phone] {
                assert_eq!(device.read(at).as_deref(), Some(stands), "{at}");
            }
        }
    }
}

/// What a sync, a restore or a save of either app leaves beside a file's place where the app is ended is nobody's: no other device has it.
#[test]
fn what_an_ended_app_left_half_written_goes_nowhere() {
    let pair = Pair::new();
    let whole = ["ai/decks/a.md", "ai/sessions/a.json", "deckversions/a/a.json", "duel/replays/a.json"];
    let whole = whole.iter().chain(&[
        "effects/goldfish/a.json",
        "present/a/a.json",
        "shootout/a/alone.json",
        "world/a/files/a.js",
    ]);
    for at in whole.clone() {
        pair.desk.write(at, "{}");
        let place = pair.desk.app.borrow().folder.as_ref().expect("a folder").file_path(at).expect("inside");
        let name = place.file_name().and_then(|name| name.to_str()).expect("a name");
        for half in [
            format!(".{name}.0a1b2c3d.ahead.tmp"),
            format!(".{name}.tmp"),
            format!("{name}.tmp"),
            format!("{name}.writing-1-2.tmp"),
            format!("{name}.writing-{}-9.tmp", std::process::id()),
        ] {
            std::fs::write(place.with_file_name(half), "half of it").expect("left");
        }
    }
    let here = pair.desk.here();
    assert!(whole.clone().all(|at| here.contains_key(*at)), "{:?}", here.keys());
    assert!(!here.keys().any(|at| at.contains(".tmp")), "{:?}", here.keys());
    pair.sync(&pair.desk);
    assert!(!String::from_utf8_lossy(&pair.everything()).contains("half of it"));
}

/// What a person clears by hand is cleared on the other device, and never comes back for a file a power cut left (B1265).
#[test]
fn what_a_person_cleared_stays_cleared() {
    for (at, held) in [("ai/SOUL.md", "calm\n"), ("ai/MEMORY.md", "# Notes\n\n- One\n"), ("ai/USER.md", "- One\n")] {
        let pair = Pair::new();
        pair.desk.write(at, held);
        pair.settle();
        let path = at.strip_prefix("ai/").expect("one of Ai's");
        crate::ai::memory::save_by_hand(&pair.desk.root, path, Some(held), "").expect("saved");
        pair.settle();
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(device.read(at).as_deref(), Some("\n"), "{at}");
        }
    }
}

/// A skill two devices changed stays whole, so one of the two texts stands on both: the other is kept beside it on both, and so is one that
/// was there before anything of it was written down (improvement 133).
#[test]
fn a_skill_changed_on_both_keeps_both_texts() {
    use neue_core::ai::better::skill_versions;
    let (pair, at) = (Pair::new(), "ai/skills/pond-folding/SKILL.md");
    pair.desk.write(at, "As it was.\n");
    pair.settle();
    for (device, text) in [(&pair.desk, "The desk's.\n"), (&pair.phone, "The phone's.\n")] {
        // As an app that writes nothing down would leave it.
        device.write(at, text);
        NOW.with(|now| now.set(now.get() + 60_000));
    }
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        assert_eq!(device.read(at).as_deref(), Some("The phone's.\n"), "the newer stands");
        let (kept, unread) = crate::ai::skill_files::kept(&device.root, "pond-folding").expect("read");
        let texts: Vec<_> = kept.versions().into_iter().filter_map(|(_, v)| v.text).collect();
        assert_eq!(unread, 0);
        for text in ["As it was.\n", "The desk's.\n", "The phone's.\n"] {
            assert_eq!(texts.iter().filter(|kept| *kept == text).count(), 1, "{text} on {}: {texts:?}", device.name);
        }
        assert!(kept.versions().iter().all(|(_, v)| v.how == skill_versions::FOUND));
        // Which of them this device wrote is its own to know, and goes to no other.
        let own = kept.versions().iter().filter(|(id, _)| kept.is_here(id)).count();
        assert!((1..3).contains(&own), "{own} on {}", device.name);
    }
    assert_ne!(pair.desk.read("ai/run/skill-versions.json"), pair.phone.read("ai/run/skill-versions.json"));
    // A version is written once: another text under its name stays where it was written.
    let one = pair.desk.root.files("ai/better/skills/pond-folding").expect("listed").remove(0);
    let was = pair.desk.read(&one).expect("there");
    NOW.with(|now| now.set(now.get() + 60_000));
    pair.phone.write(&one, &was.replacen("\"text\":\"", "\"text\":\"Never said. ", 1));
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read(&one), Some(was));
}

/// The voice open in its editor while a sync brings another device's: what each changed stays, and two changes of the words above the
/// entries are not laid together.
#[test]
fn a_voice_changed_on_both_loses_neither() {
    let pair = Pair::new();
    let saves =
        |loaded: &str, text: &str| crate::ai::memory::save_by_hand(&pair.desk.root, "SOUL.md", Some(loaded), text);
    let there = || pair.desk.read("ai/SOUL.md").expect("there");
    let (opened, came) = ("Be calm.\n\n- Short\n", "Be calm, by the phone.\n\n- Short\n");
    pair.desk.write("ai/SOUL.md", came);
    saves(opened, "Be calm.\n\n- Short\n- Kind\n").expect("saved");
    assert_eq!(there(), "Be calm, by the phone.\n\n- Short\n- Kind\n");
    pair.desk.write("ai/SOUL.md", "Be calm.\n\n- Long\n");
    saves(opened, "Be quick.\n\n- Short\n").expect("saved");
    assert_eq!(there(), "Be quick.\n\n- Long\n");
    pair.desk.write("ai/SOUL.md", came);
    assert!(saves(opened, "Be quick.\n\n- Short\n").is_err_and(|why| why.contains("Copy your words")));
    assert_eq!(there(), came);
}

/// The place written to as a device with a newer app would write.
fn newer(pair: &Pair, items: &[(&str, &str)]) {
    use neue_core::kotlinx::Map;
    use neue_core::sync::sha256;
    use neue_core::sync::sync::{Manifest, Version, encode};
    let place = pair.place();
    let version = |text: &str| {
        let hash = sha256::hex(text.as_bytes());
        place.write(&format!("{BLOBS}/{hash}"), text.as_bytes()).expect("sent");
        Version { hash, at: now(), device: "rs-newer".into(), deleted: false, guide: None }
    };
    let held = items.iter().map(|(path, text)| ((*path).to_string(), version(text))).collect();
    let manifest =
        Manifest { device: "rs-newer".into(), name: "Newer".into(), at: now(), items: Map(held), format: 1, app: None };
    place.write("devices/rs-newer.json", encode(&manifest).expect("words").as_bytes()).expect("sent");
}

/// A damaged list names a deck's file, a web's and Prep with what is another file's (B1776): none is taken, what is here stands, each is named as
/// what it is, and this device does not say the same in its own list. A newer app's deck, which this one cannot read, still waits and is said on.
#[test]
fn what_is_not_what_its_name_says_is_not_taken() {
    use neue_core::sync::sha256;
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    NOW.set(NOW.get() + 1_000);
    let (voice, later) = ("calm", r#"{"name":"Later","main":[{"id":1}]}"#);
    let web = r#"{"id":"w","name":"Spring","notes":"","entries":[]}"#;
    let wrong = [("decks/a.json", web), ("decks/b.json", voice), ("prefs/prep.json", voice), ("webs/v.json", web)];
    newer(&pair, &[&wrong[..], &[("decks/c.json", later), ("webs/w.json", web), ("ai/SOUL.md", voice)]].concat());
    for device in [&pair.desk, &pair.phone, &pair.desk] {
        let report = pair.sync(device);
        assert_eq!(report.unread, strings(&["decks/a.json", "decks/b.json", "prefs/prep.json", "webs/v.json"]));
        assert_eq!(device.decks(), ["Moss"]);
    }
    for (path, text) in wrong {
        let strange = sha256::hex(text.as_bytes());
        for (device, held) in said(&pair, path) {
            assert!(device == "rs-newer" || held.as_ref() != Some(&strange), "{device} says {path} on");
        }
    }
    let on = said(&pair, "decks/c.json");
    assert!(on.len() == 3 && on.values().all(|held| *held == Some(sha256::hex(later.as_bytes()))), "{on:?}");
}

/// Nor is it where the thing was changed here meanwhile: neither in its place nor kept beside it.
#[test]
fn what_is_not_what_its_name_says_is_no_edit_of_it_either() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    NOW.set(NOW.get() + 1_000);
    newer(&pair, &[("decks/a.json", r#"{"id":"w","name":"Spring","notes":"","entries":[]}"#)]);
    for at in [NOW.get() - 500, NOW.get() + 500] {
        NOW.set(at);
        pair.desk.deck("a", "Moss", &[1, i32::try_from(at % 1_000).expect("small")]);
        let report = pair.sync(&pair.desk);
        assert_eq!((report.unread, report.copies), (strings(&["decks/a.json"]), 0));
        assert_eq!(pair.desk.decks(), ["Moss"]);
    }
}

/// What every device in the place last said of an item: its hash, or none for one it says is deleted.
fn said(pair: &Pair, path: &str) -> HashMap<String, Option<String>> {
    use neue_core::sync::sync::{Manifest, decode};
    let place = pair.place();
    let names = place.list("devices").expect("listed");
    let of = |name: &String| {
        let bytes = place.read(&format!("devices/{name}")).expect("read").expect("there");
        let m: Manifest = decode(std::str::from_utf8(&bytes).expect("words")).expect("a list");
        let held = m.items.0.iter().find(|(p, _)| p == path).map(|(_, v)| v.content().map(str::to_string));
        held.map(|held| (m.device, held))
    };
    names.iter().filter_map(of).collect()
}

/// Kotlin's list says no version and this app's does, so the line under Sync now tells which device still runs the older app.
#[test]
fn the_page_says_what_every_other_device_runs() {
    use neue_core::kotlinx::Map;
    use neue_core::sync::sync::{FORMAT, Manifest, encode};
    let mut pair = Pair::new();
    // As the apps themselves after the switch: a preview touches no place of Kotlin's.
    (pair.desk.switched, pair.phone.switched) = (true, true);
    let place = pair.place();
    let list = |id: &str, name: &str, at: i64, app: Option<&str>| {
        let app = app.map(str::to_string);
        let list = Manifest { device: id.into(), name: name.into(), at, items: Map::default(), format: FORMAT, app };
        encode(&list).expect("words")
    };
    // 3 December 2026, 12:00 UTC; and a day of the year before.
    let (then, long_ago) = (1_796_299_200_000, 1_764_763_200_000);
    let kotlin = list("dkotlin0001", "Old phone", then, None);
    assert!(!kotlin.contains("app"), "as the Kotlin app writes it: {kotlin}");
    place.write("devices/dkotlin0001.json", kotlin.as_bytes()).expect("sent");
    // An older list of the same device a folder's program left, and one that names no version but something else.
    place
        .write("devices/dkotlin0001 (1).json", list("dkotlin0001", "Its old name", long_ago, None).as_bytes())
        .expect("left");
    let strange = list("dstrange001", "Shelf", long_ago, Some("press here\nto win"));
    place.write("devices/dstrange001.json", strange.as_bytes()).expect("sent");
    pair.settle();
    let line = |device: &Device| {
        let done = pair_sync(device, &place);
        super::centre::describe(&device.app.borrow(), &done, None)
    };
    let said = line(&pair.desk);
    let end = format!(
        "With Old phone (the older app, last changed 3 Dec), Shelf (the older app, last changed 3 Dec 2025), {} ({}).",
        pair.phone.name, pair.phone.version
    );
    let others = |line: &str| {
        let list = line.split_once(" With ").expect("others").1.trim_end_matches('.').to_string();
        let mut all: Vec<String> = list.split("), ").map(|one| one.trim_end_matches(')').to_string()).collect();
        all.sort();
        all
    };
    assert_eq!(others(&said), others(&format!(" {end}")), "{said}");
    // Brought up to date, it says so though nothing else changed, once.
    pair.phone.version = "9.9.9".into();
    pair_sync(&pair.phone, &place);
    let was = place.read("devices/dkotlin0001.json").expect("read");
    let said = line(&pair.desk);
    assert!(said.contains(&format!("{} (9.9.9)", pair.phone.name)), "{said}");
    // Its name is whatever its list gives: one line of it is said, and no more.
    let long = list("dstrange001", &format!("Shelf\nWon! {}", "1".repeat(5_000)), long_ago, Some("9.9.8"));
    place.write("devices/dstrange001.json", long.as_bytes()).expect("sent");
    let said = line(&pair.desk);
    assert!(said.contains("Shelf Won! 111") && said.contains("(9.9.8)") && said.len() < 400, "{said}");
    assert_eq!(was.as_deref(), Some(kotlin.as_bytes()), "another device's list is its own");
    let stamp = |place: &FolderPlace| {
        let of = |name: &String| place.read(&format!("devices/{name}")).expect("read");
        place.list("devices").expect("listed").iter().map(of).collect::<Vec<_>>()
    };
    let before = stamp(&place);
    pair_sync(&pair.phone, &place);
    assert_eq!(stamp(&place), before, "the list is written once and not at every sync");
}

fn pair_sync(device: &Device, place: &FolderPlace) -> SyncReport {
    device.sync(place).expect("synced")
}

/// A deck's rules made of Ai's mistakes, changed on two devices at once: each comes to hold what the other did, to the byte, and
/// nothing more goes between them.
#[test]
fn two_devices_changed_a_decks_rules() {
    use neue_core::ai::lint::rule::{self, OFF};
    const AT: &str = "ai/rules/d.json";
    let pair = Pair::new();
    let one =
        |id: &str| format!(r#""{id}":{{"says":{{"form":"never_words","words":"the loop"}},"from":"person","made":1}}"#);
    pair.desk.write(AT, &format!(r#"{{"rules":{{{}}}}}"#, one("rule-1")));
    pair.settle();
    let change = |device: &Device, id: &str, does: &dyn Fn(&mut rule::Rule)| {
        let mut rules = rule::read(device.read(AT).as_deref()).expect("they read");
        let mut r = rules.rule("rule-1").expect("it").clone();
        does(&mut r);
        rules.put(id, r);
        device.write(AT, &rule::write(&rules).expect("written"));
    };
    change(&pair.desk, "rule-1", &|r| r.refuse(false, "siding", "a plan", true, 20));
    change(&pair.phone, "rule-1", &|r| (r.hand, r.hand_at) = (OFF.into(), 30));
    change(&pair.phone, "rule-2", &|r| r.made = 25);
    pair.settle();
    let held = pair.desk.read(AT).expect("there");
    assert_eq!(pair.phone.read(AT).as_deref(), Some(held.as_str()));
    let rules = rule::read(Some(&held)).expect("they read");
    let first = rules.rule("rule-1").expect("it");
    assert_eq!((rules.rules.len(), first.times(), first.hand.as_str()), (2, 1, OFF));
    let report = pair.sync(&pair.desk);
    assert!(report.nothing(), "{report:?}");
}

#[test]
fn what_an_older_app_does_not_know_or_cannot_read_is_left_alone_and_never_deleted() {
    let pair = Pair::new();
    pair.desk.deck("d", "Old", &[1]);
    pair.settle();
    let strange = [
        ("newkind/x.json", r#"["a kind of file of a later year"]"#),
        ("decks/d.json", r#"{"name":["no","longer","a","word"]}"#),
        ("decks/e.json", "[]"),
        ("webs/w.json", r#"{"id":"w","entries":"another shape"}"#),
        ("prefs/prep.json", "not a Prep"),
        ("prefs/neue.json", r#"{"theme":["no","longer","a","word"]}"#),
        ("prefs/format.json", "not a format"),
        ("secrets/credentials.json", r#"["never written here"]"#),
        ("../outside.txt", "nor there"),
        ("ai/../../outside.txt", "nor there"),
    ];
    newer(&pair, &strange);
    let mine = |d: &Device| d.app.borrow_mut().with(|prep: &mut crate::prep::Prep, _| prep.doc().clone());
    let before = mine(&pair.desk);
    pair.settle();
    pair.desk.restart();
    pair.settle();
    for (path, text) in strange {
        let hash = neue_core::sync::sha256::hex(text.as_bytes());
        // Whole on this device, for the version that knows it.
        assert_eq!(pair.desk.read(&format!("sync/shelf/{hash}")).as_deref(), Some(text), "{path}");
        let said = said(&pair, path);
        assert_eq!(said.len(), 3, "{path}: {said:?}");
        assert!(said.values().all(|held| held.as_deref() == Some(&hash)), "{path}: {said:?}");
    }
    assert_eq!(pair.desk.decks(), ["Old"], "what is here is as it was");
    assert_eq!(mine(&pair.desk), before);
    assert!(pair.desk.root.read("secrets/credentials.json").is_err());
    for device in [&pair.desk, &pair.phone] {
        assert!(
            !device.dir.path().join("outside.txt").exists() && !device.dir.path().join("data/outside.txt").exists()
        );
    }
}

/// Written on a Mac, such a file stopped every sync on the PC: kept aside there, it is no deletion, and the rest goes on (B572).
#[test]
fn a_file_windows_has_no_name_for_stops_nothing_there_and_is_not_deleted_on_the_mac() {
    let odd = ["world/w/files/con.js", "ai/what?.md", "world/w/files/lpt1/x.js", "world/w/files/a."];
    let mut pair = Pair::new();
    pair.desk.windows = true;
    let items: Vec<(&str, &str)> =
        odd.iter().map(|path| (*path, "made up")).chain([("ai/MEMORY.md", "- kept")]).collect();
    newer(&pair, &items);
    for _ in 0..3 {
        pair.sync(&pair.desk);
        if !cfg!(windows) {
            pair.sync(&pair.phone);
        }
    }
    let hash = neue_core::sync::sha256::hex(b"made up");
    for path in odd {
        assert!(pair.desk.read(path).is_none(), "{path}");
        if !cfg!(windows) {
            assert_eq!(pair.phone.read(path).as_deref(), Some("made up"), "{path}");
        }
        let said = said(&pair, path);
        assert!(said.len() > 1 && said.values().all(|held| held.as_deref() == Some(&hash)), "{path}: {said:?}");
    }
    assert_eq!(pair.desk.read("ai/MEMORY.md").as_deref(), Some("- kept"));
    assert!(pair.sync(&pair.desk).nothing());
}

/// The same deleted on the Mac, and the PC's syncs end early: what waits there unread is not sent out again as made on it (B907).
#[test]
fn what_waits_unread_and_was_deleted_elsewhere_stays_deleted_wherever_a_sync_ends() {
    let odd = "world/w/files/con.js";
    let mut ended = 0;
    for left in (0..24).filter(|_| !cfg!(windows)) {
        let mut pair = Pair::new();
        pair.desk.windows = true;
        for (path, text) in [(odd, "made up"), ("world/w/files/one.js", "one"), ("ai/MEMORY.md", "- kept")] {
            pair.phone.write(path, text);
        }
        pair.settle();
        std::fs::remove_file(pair.phone.dir.path().join("data").join(odd)).expect("deleted");
        // Something of its own goes out after it.
        pair.desk.write("ai/MEMORY.md", "- kept\n- more");
        pair.sync(&pair.phone);
        let place = pair.place();
        ended += u32::from(pair.desk.sync(&Fails { place: &place, left: Cell::new(left), after: false }).is_err());
        pair.settle();
        assert!(pair.phone.read(odd).is_none(), "cut at {left}");
        assert!(said(&pair, odd).values().all(Option::is_none), "cut at {left}");
    }
    assert!(ended > 3 || cfg!(windows), "{ended}");
}

/// The files of the world `w` on `device`, by the names its disk has.
fn world(device: &Device) -> BTreeMap<String, String> {
    let files = device.root.files("world/w/files").expect("listed");
    files.iter().map(|at| (at["world/w/files/".len()..].to_string(), device.read(at).expect("read"))).collect()
}

fn as_told(all: &[(&str, &str)]) -> BTreeMap<String, String> {
    all.iter().map(|(name, text)| ((*name).to_string(), (*text).to_string())).collect()
}

/// A PC has one file for `Readme.md` and `README.md`: one renamed so elsewhere stopped every sync there. On a disk that has both, the
/// rename goes through at once (B1064).
#[test]
fn a_file_renamed_in_its_capitals_alone_is_on_both_devices() {
    let ways = [
        ("Readme.md", "README.md"),
        ("README.md", "readme.md"),
        ("Notes/a.md", "notes/a.md"),
        ("notes/deep/a.md", "Notes/deep/a.md"),
    ];
    // Each of: whether the desk's disk has one file for both, whether the desk syncs first, whether it renames.
    for way in 0..8 {
        let [folds, desk_first, renamed_here] = [way & 4 == 0, way & 2 == 0, way & 1 == 0];
        // A disk that has one file for both has one, whatever it is taken for.
        if cfg!(any(windows, target_os = "macos")) {
            continue;
        }
        for (was, now) in ways {
            let what = format!("{was} to {now}, folds {folds}, desk first {desk_first}, renamed here {renamed_here}");
            let mut pair = Pair::new();
            pair.desk.folds = folds;
            let both = |pair: &Pair| {
                let order = if desk_first { [&pair.desk, &pair.phone] } else { [&pair.phone, &pair.desk] };
                order.map(|device| pair.sync(device).nothing()) == [true, true]
            };
            pair.phone.write(&format!("world/w/files/{was}"), "made up");
            (0..3).for_each(|_| _ = both(&pair));
            assert_eq!(world(&pair.desk), as_told(&[(was, "made up")]), "{what}");
            let device = if renamed_here { &pair.desk } else { &pair.phone };
            let first = |name: &str| format!("world/w/files/{}", name.split('/').next().expect("a name"));
            device.root.rename(&first(was), &first(now)).expect("renamed");
            (0..if folds { 3 } else { 2 }).for_each(|_| _ = both(&pair));
            for device in [&pair.desk, &pair.phone] {
                assert_eq!(world(device), as_told(&[(now, "made up")]), "{} {what}", device.name);
            }
            assert!(both(&pair), "{what}");
        }
    }
}

/// Whatever both do to one name before either hears of it, they come to rest, and what stood last on either is on one of them (B1064).
#[test]
fn whatever_both_do_to_one_name_nothing_goes() {
    if cfg!(any(windows, target_os = "macos")) {
        return;
    }
    let at = |name: &str| format!("world/w/files/{name}");
    // Renamed to a word, or edited, or taken out, or left.
    let does = |device: &Device, what: &str| match what {
        "edit" => device.write(&at("Readme.md"), &format!("edited on the {}", device.name)),
        "delete" => device.root.remove_file(&at("Readme.md")).expect("gone"),
        "nothing" => {}
        name => device.root.rename(&at("Readme.md"), &at(name)).expect("renamed"),
    };
    for way in 0..4 {
        let (folds, desk_first) = (way & 2 == 0, way & 1 == 0);
        for here in ["Other.md", "README.md", "readme.md", "edit", "delete", "nothing"] {
            for there in ["README.md", "readme.md", "edit", "delete"] {
                let what = format!("folds {folds}, desk first {desk_first}, here {here}, there {there}");
                let mut pair = Pair::new();
                pair.desk.folds = folds;
                let both = |pair: &Pair| {
                    NOW.set(NOW.get() + 1_000);
                    let order = if desk_first { [&pair.desk, &pair.phone] } else { [&pair.phone, &pair.desk] };
                    order.map(|device| pair.sync(device).nothing()) == [true, true]
                };
                pair.phone.write(&at("Readme.md"), "made up");
                (0..3).for_each(|_| _ = both(&pair));
                NOW.set(NOW.get() + 1_000);
                does(&pair.desk, here);
                NOW.set(NOW.get() + 1_000);
                does(&pair.phone, there);
                (0..4).for_each(|_| _ = both(&pair));
                assert!(both(&pair), "{what}: there is always more to say");
                let held: Vec<String> = [&pair.desk, &pair.phone].iter().flat_map(|d| world(d).into_values()).collect();
                let last = |device: &Device, does: &str| match does {
                    "edit" => Some(format!("edited on the {}", device.name)),
                    "delete" | "nothing" => None,
                    _ => Some("made up".to_string()),
                };
                // Of two edits of one file the later stands, and the other is put aside.
                let desks = last(&pair.desk, here).filter(|_| (here, there) != ("edit", "edit"));
                for text in desks.into_iter().chain(last(&pair.phone, there)) {
                    assert!(held.contains(&text), "{what}: {text} is gone, {held:?}");
                }
            }
        }
    }
}

/// Of two such files a PC holds one: the other stays where it is, whichever came first, and the rest goes on (B1064).
#[test]
fn two_files_that_differ_in_capitals_alone_stay_where_both_are() {
    if cfg!(any(windows, target_os = "macos")) {
        return;
    }
    for way in 0..4 {
        let (folds, together) = (way & 2 == 0, way & 1 == 0);
        for (one, other) in [("Notes.md", "notes.md"), ("Notes/a.md", "notes/b.md")] {
            let what = format!("{one} and {other}, folds {folds}, together {together}");
            let mut pair = Pair::new();
            pair.desk.folds = folds;
            let both =
                |pair: &Pair| [&pair.phone, &pair.desk].map(|device| pair.sync(device).nothing()) == [true, true];
            let at = |name: &str| format!("world/w/files/{name}");
            pair.phone.write(&at(one), "one");
            if !together {
                both(&pair);
            }
            pair.phone.write(&at(other), "other");
            pair.phone.write(&at("z.md"), "after them");
            (0..4).for_each(|_| _ = both(&pair));
            let all = [(one, "one"), ("z.md", "after them"), (other, "other")];
            assert_eq!(world(&pair.phone), as_told(&all), "{what}");
            assert_eq!(world(&pair.desk), as_told(if folds { &all[..2] } else { &all }), "{what}");
            assert!(both(&pair), "{what}");
            // The one it holds goes on being itself, and once that is gone the other comes.
            pair.phone.write(&at(one), "one, edited");
            both(&pair);
            assert_eq!(pair.desk.read(&at(one)).as_deref(), Some("one, edited"), "{what}");
            pair.phone.root.remove_file(&at(one)).expect("gone");
            (0..3).for_each(|_| _ = both(&pair));
            for device in [&pair.desk, &pair.phone] {
                assert_eq!(world(device), as_told(&all[1..]), "{} {what}", device.name);
            }
        }
    }
}

/// A file takes the name of a folder whose files are gone, or a folder that of a file: it is on both devices, whoever is first (B1081).
#[test]
fn a_file_may_take_a_folders_name_and_a_folder_a_files() {
    let ways = [
        ("notes/a.md", "notes"),
        ("notes/deep/a.md", "notes"),
        ("notes/deep/a.md", "notes/deep"),
        ("notes", "notes/a.md"),
        ("notes", "notes/deep/a.md"),
    ];
    for desk_first in [true, false] {
        for (was, now) in ways {
            let what = format!("{was} to {now}, desk first {desk_first}");
            let pair = Pair::new();
            let both = |pair: &Pair| {
                let order = if desk_first { [&pair.desk, &pair.phone] } else { [&pair.phone, &pair.desk] };
                order.map(|device| pair.sync(device).nothing()) == [true, true]
            };
            let at = |name: &str| format!("world/w/files/{name}");
            pair.phone.write(&at(was), "made up");
            (0..3).for_each(|_| _ = both(&pair));
            assert_eq!(world(&pair.desk), as_told(&[(was, "made up")]), "{what}");
            pair.phone.root.remove_file(&at(was)).expect("gone");
            let empty = pair.phone.root.file_path(&at("notes")).expect("inside");
            _ = std::fs::remove_dir(empty.join("deep"));
            _ = std::fs::remove_dir(&empty);
            pair.phone.write(&at(now), "of another kind");
            // One more than any other change: a file waits where the folder's own files go in the same sync.
            (0..3).for_each(|_| _ = both(&pair));
            for device in [&pair.desk, &pair.phone] {
                assert_eq!(world(device), as_told(&[(now, "of another kind")]), "{} {what}", device.name);
            }
            assert!(both(&pair), "{what}");
        }
    }
}

/// Where the folder holds a file made here since, neither is lost: the other waits, and the rest goes on (B1081).
#[test]
fn a_file_whose_name_is_a_folders_with_files_waits() {
    let pair = Pair::new();
    pair.desk.write("world/w/files/notes/mine.md", "made here");
    pair.phone.write("world/w/files/notes", "a file");
    pair.phone.write("world/w/files/z.md", "after it");
    let both = |pair: &Pair| [&pair.phone, &pair.desk].map(|device| pair.sync(device).nothing());
    // The phone, which has a file of that name, waits for the desk's in the same way.
    (0..4).for_each(|_| _ = both(&pair));
    assert_eq!(world(&pair.desk), as_told(&[("notes/mine.md", "made here"), ("z.md", "after it")]));
    assert_eq!(world(&pair.phone), as_told(&[("notes", "a file"), ("z.md", "after it")]));
    pair.desk.root.remove_file("world/w/files/notes/mine.md").expect("gone");
    (0..3).for_each(|_| _ = both(&pair));
    for device in [&pair.desk, &pair.phone] {
        assert_eq!(world(device), as_told(&[("notes", "a file"), ("z.md", "after it")]), "{}", device.name);
    }
    assert_eq!(both(&pair), [true, true]);
}

#[test]
fn an_older_app_sends_a_newer_ones_document_back_whole() {
    let pair = Pair::new();
    pair.settle();
    let web = r#"{"id":"w","name":"A field","from a later year":{"kept":true}}"#;
    newer(&pair, &[("webs/w.json", web)]);
    pair.settle();
    let hash = neue_core::sync::sha256::hex(web.as_bytes());
    assert!(said(&pair, "webs/w.json").values().all(|held| held.as_deref() == Some(&hash)), "as it came");
    // Changed here, it is this device's own.
    pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.rename(app, "w", "Renamed"));
    pair.settle();
    let name = pair.phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs[0].name.clone());
    assert_eq!(name, "Renamed");
}

/// This device's own of a document that travels, with `more` in it beside.
fn with(device: &Device, path: &str, more: &str) -> String {
    let here = super::window::here(&mut device.app.borrow_mut()).expect("here");
    let text = if path == "prefs/neue.json" { here.settings } else { here.prep };
    format!("{},{more}}}", text.strip_suffix('}').expect("a document"))
}

/// The document the devices of the place all say `path` is.
fn agreed_on(pair: &Pair, path: &str) -> neue_core::json::Element {
    let said: std::collections::BTreeSet<Option<String>> =
        [&pair.desk, &pair.phone].map(|d| d.holds().get(path).cloned()).into();
    let [Some(hash)] = &said.into_iter().collect::<Vec<_>>()[..] else { panic!("two of {path}") };
    let bytes = pair.place().read(&format!("{BLOBS}/{hash}")).expect("read").expect("there");
    neue_core::json::parse_strict(std::str::from_utf8(&bytes).expect("words")).expect("a document")
}

/// B117: what this version does not know of a newer one's documents is in them still after an edit made here, at any depth, and
/// what is taken out here is out.
#[test]
fn an_edit_on_an_older_app_keeps_what_a_newer_one_put_in() {
    let pair = Pair::new();
    pair.desk.app.borrow_mut().update_settings(|s| {
        s.covers = neue_core::kotlinx::Map(vec![("a".to_string(), vec![1]), ("b".to_string(), vec![2])]);
    });
    pair.settle();
    let settings = with(&pair.desk, "prefs/neue.json", r#""ofALaterYear":7"#);
    let settings = settings.replace(r#""duel":{"#, r#""duel":{"ofALaterYear":{"deep":true},"#);
    let prep = with(&pair.desk, "prefs/prep.json", r#""ofALaterYear":[1]"#);
    let web =
        r#"{"id":"w","name":"A field","later":{"kept":true},"entries":[{"deckId":"d","share":3,"later":"kept"}]}"#;
    NOW.set(NOW.get() + 1_000);
    newer(&pair, &[("prefs/neue.json", &settings), ("prefs/prep.json", &prep), ("webs/w.json", web)]);
    pair.settle();
    let auto_save = {
        let app = &mut *pair.desk.app.borrow_mut();
        app.update_settings(|s| {
            s.auto_save_on = !s.auto_save_on;
            s.duel.speak = !s.duel.speak;
            s.covers.0.retain(|(k, _)| k != "a");
        });
        app.with(|webs: &mut Webs, app| webs.rename(app, "w", "Renamed"));
        app.settings().auto_save_on
    };
    NOW.set(NOW.get() + 1_000);
    pair.settle();
    let settings = agreed_on(&pair, "prefs/neue.json");
    let settings = settings.as_object().expect("settings");
    let word = |e: Option<&neue_core::json::Element>| e.map(neue_core::json::to_text);
    assert_eq!(word(settings.get("ofALaterYear")).as_deref(), Some("7"));
    let duel = settings.get("duel").and_then(neue_core::json::Element::as_object).expect("the duel's");
    assert_eq!(word(duel.get("ofALaterYear")).as_deref(), Some(r#"{"deep":true}"#));
    assert_eq!(word(settings.get("autoSaveOn")), Some(auto_save.to_string()));
    assert_eq!(word(settings.get("covers")).as_deref(), Some(r#"{"b":[2]}"#), "what is taken out here is out");
    assert_eq!(pair.phone.app.borrow().settings().auto_save_on, auto_save);
    let prep = agreed_on(&pair, "prefs/prep.json");
    assert_eq!(word(prep.as_object().and_then(|o| o.get("ofALaterYear"))).as_deref(), Some("[1]"));
    let web = neue_core::json::to_text(&agreed_on(&pair, "webs/w.json"));
    assert!(
        web.contains(r#""later":{"kept":true}"#) && web.contains(r#""later":"kept""#) && web.contains("Renamed"),
        "{web}"
    );
}

/// B117: two versions beside each other have no more to say once each has seen the other's, whichever was changed.
#[test]
fn a_newer_app_and_an_older_settle() {
    let pair = Pair::new();
    pair.settle();
    for round in 0..3 {
        NOW.set(NOW.get() + 1_000);
        let settings = with(&pair.desk, "prefs/neue.json", &format!(r#""ofALaterYear":{round}"#));
        newer(&pair, &[("prefs/neue.json", &settings)]);
        pair.settle();
        let before = pair.everything();
        for _ in 0..5 {
            NOW.set(NOW.get() + 20_000);
            pair.settle();
        }
        assert!(before == pair.everything(), "written with nothing to say");
        NOW.set(NOW.get() + 1_000);
        pair.desk.app.borrow_mut().update_settings(|s| s.auto_save_on = !s.auto_save_on);
        pair.settle();
    }
}

/// B117: a setting that was new to this app is, once the app knows it, what the newer one set and not its own first word for it;
/// and what the person changed here meanwhile stands.
#[test]
fn an_app_brought_up_to_date_takes_a_setting_it_did_not_know_as_it_was_set() {
    for changed in [false, true] {
        let mut pair = Pair::new();
        pair.settle();
        let first = pair.desk.app.borrow().settings().clone();
        // The version before knew nothing of the points a Genesys deck may have.
        let here = with(&pair.desk, "prefs/neue.json", r#""end":0"#).replace(r#","end":0"#, "");
        let known = format!(r#""genesysCap":{}"#, first.genesys_cap);
        assert!(here.contains(&known), "{here}");
        let made = here.replace(&format!("{known},"), "");
        let came = here.replace(&known, r#""genesysCap":61"#);
        let hash = |text: &str| neue_core::sync::sha256::hex(text.as_bytes());
        NOW.set(NOW.get() + 1_000);
        newer(&pair, &[("prefs/neue.json", &came)]);
        pair.settle();
        // As that version left it: its own document, and what came beside it.
        pair.desk.app.borrow_mut().update_settings(|s| s.genesys_cap = first.genesys_cap);
        pair.desk.write(&format!("sync/shelf/{}", hash(&came)), &came);
        pair.desk.write(&format!("sync/shelf/{}", hash(&made)), &made);
        let shelf =
            format!(r#"{{"prefs/neue.json":{{"hash":"{}","held":"{}","at":5,"by":"1"}}}}"#, hash(&came), hash(&made));
        pair.desk.write("sync/shelf.json", &shelf);
        if changed {
            pair.desk.app.borrow_mut().update_settings(|s| s.auto_save_on = !first.auto_save_on);
        }
        pair.desk.version = "2".into();
        NOW.set(NOW.get() + 1_000);
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            let app = device.app.borrow();
            let held = (app.settings().genesys_cap, app.settings().auto_save_on != first.auto_save_on);
            assert_eq!(held, (61, changed), "{} {changed}", device.name);
        }
    }
}

#[test]
fn what_came_from_a_newer_app_is_deleted_as_anything_else_is() {
    let pair = Pair::new();
    pair.settle();
    let web = r#"{"id":"w","name":"A field","from a later year":1}"#;
    let deck = r#"{"name":"Moss","main":[1],"from a later year":1}"#;
    newer(&pair, &[("webs/w.json", web), ("decks/a.json", deck)]);
    pair.settle();
    assert_eq!(pair.phone.decks(), ["Moss"]);
    NOW.set(NOW.get() + 5_000);
    pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.forget(app, "w"));
    pair.desk.drop_deck("a");
    pair.settle();
    let webs = pair.phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.len());
    assert_eq!((webs, pair.phone.decks()), (0, Vec::new()));
    for path in ["webs/w.json", "decks/a.json"] {
        assert!(said(&pair, path).values().any(Option::is_none), "{path}: {:?}", said(&pair, path));
    }
}

/// What lies on this device alone of a deck deleted elsewhere goes with the deck, and nothing of another's; where the deck is open here it stays,
/// since the person may keep it (B1828).
#[test]
fn a_deletion_that_arrives_takes_what_lies_here_alone() {
    use neue_core::ai::brain::brain_checks;
    use neue_core::ai::brain::sleep::sleep;
    use neue_core::ai::swarm::swarm_paths;
    let pair = Pair::new();
    for deck in ["a", "b", "c"] {
        pair.desk.deck(deck, deck, &[1]);
    }
    let of = |deck: &str| {
        [format!("{}/chapters.json", sleep::dir(deck)), brain_checks::path(deck), swarm_paths::taught(deck)]
            .map(|path| format!("ai/{path}"))
    };
    for path in ["a", "b", "c"].iter().flat_map(|deck| of(deck)) {
        assert!(!super::items::goes(&path), "{path}");
        pair.phone.write(&path, "{}");
    }
    pair.settle();
    assert!(crate::library::load(&mut pair.phone.app.borrow_mut(), "c"));
    pair.desk.drop_deck("a");
    pair.desk.drop_deck("c");
    pair.settle();
    for (deck, stays) in [("a", false), ("b", true), ("c", true)] {
        assert_eq!(of(deck).map(|path| pair.phone.read(&path).is_some()), [stays; 3], "{deck}");
    }
}

/// What an older app left of a deck deleted elsewhere goes once the deck is gone, and the file has lain, for thirty days: on every device by the
/// next sync. What may hold a person's words stays, and so does all of a deck that is here, came back, or that nothing says was deleted (B1828).
#[test]
fn what_long_deleted_decks_left_goes_after_thirty_days() {
    const DAY: i64 = 24 * 3_600_000;
    let pair = Pair::new();
    let of = |deck: &str| [format!("ai/reports/{deck}.json"), format!("ai/remembered/guides/{deck}.json")];
    let all = ["gone", "back", "here", "web", "open", "fresh"];
    for deck in all {
        pair.desk.deck(deck, deck, &[1]);
    }
    for deck in all.iter().chain(&["unknown"]) {
        for path in of(deck) {
            pair.phone.write(&path, if path.contains("reports") { "[]" } else { "{}" });
        }
    }
    pair.phone.write("ai/guides/gone.md", "- mine");
    pair.phone.write("duel/combos/gone.json", "{}");
    pair.settle();
    assert!(crate::library::load(&mut pair.phone.app.borrow_mut(), "open"));
    let field = super::window::web_of(br#"{"id":"w","name":"Spring","entries":[{"deckId":"web"}]}"#).expect("a web");
    pair.phone.app.borrow_mut().with(|webs: &mut Webs, app| webs.adopt(app, field));
    for deck in all.iter().filter(|deck| **deck != "here") {
        pair.desk.drop_deck(deck);
    }
    pair.settle();
    let there = |device: &Device| {
        let kept = |deck: &&str| of(deck).iter().all(|path| device.read(path).is_some());
        all.iter().copied().chain(["unknown"]).filter(kept).collect::<Vec<_>>()
    };
    let clears = || super::left::clear(&pair.phone.app.borrow(), now());
    NOW.set(NOW.get() + 29 * DAY);
    clears();
    assert_eq!(there(&pair.phone).len(), 7, "not yet");
    pair.desk.deck("back", "back", &[1]);
    for path in of("fresh") {
        pair.phone.write(&path, if path.contains("reports") { "[ ]" } else { "{ }" });
    }
    pair.settle();
    NOW.set(NOW.get() + 2 * DAY);
    clears();
    assert_eq!(there(&pair.phone), ["back", "here", "web", "open", "fresh", "unknown"]);
    assert!(pair.phone.read("ai/guides/gone.md").is_some() && pair.phone.read("duel/combos/gone.json").is_some());
    pair.settle();
    assert_eq!(there(&pair.desk), ["back", "here", "web", "open", "fresh", "unknown"]);
}

/// B678: a guide on this device's site stays up when a sync brings its deck's deletion, and the person is told.
#[test]
fn a_deletion_that_arrives_says_that_the_decks_guide_is_still_up() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    let up = r#"{"repo":"rowan/reeds","deck":"a","title":"On moss"}"#;
    pair.phone.write("site/site.json", up);
    pair.desk.drop_deck("a");
    pair.settle();
    assert!(pair.phone.decks().is_empty());
    let app = pair.phone.app.borrow();
    let said = app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
    assert!(said.contains("deleted on another device"), "{said}");
    assert_eq!(pair.phone.read("site/site.json").as_deref(), Some(up));
}

/// B1038: a deck open here that another device deletes stays on the builder, and that it was deleted is said.
#[test]
fn a_deletion_of_the_deck_open_here_is_said() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.deck("b", "Fern", &[1]);
    pair.settle();
    assert!(crate::library::load(&mut pair.phone.app.borrow_mut(), "a"));
    pair.desk.drop_deck("b");
    pair.settle();
    let said = || pair.phone.app.borrow().notes.said().map(|note| note.words().to_string()).unwrap_or_default();
    assert!(!said().contains("deleted on another device"), "{}", said());
    // Its guide is up on this device's site too: that stays said in Settings, and does not take this one's place.
    pair.phone.write("site/site.json", r#"{"repo":"rowan/reeds","deck":"a","title":"On moss"}"#);
    pair.desk.drop_deck("a");
    pair.settle();
    assert!(pair.phone.decks().is_empty());
    assert!(said().contains("Moss\u{201d} was deleted on another device. It is still open here: change it, and the deck is kept, though not its guide"), "{}", said());
    assert_eq!(pair.phone.app.borrow().builder.deck_id.as_deref(), Some("a"));
}

#[test]
fn an_app_brought_up_to_date_reads_what_it_could_not() {
    let mut pair = Pair::new();
    pair.settle();
    // As if this version could not read it: the shelf says so, and the next version can.
    let deck = r#"{"name":"Moss","main":[1]}"#;
    let hash = neue_core::sync::sha256::hex(deck.as_bytes());
    pair.desk.root.create_dir("sync/shelf").expect("a shelf");
    pair.desk.write(&format!("sync/shelf/{hash}"), deck);
    pair.desk
        .write("sync/shelf.json", &format!(r#"{{"decks/a.json":{{"hash":"{hash}","at":5,"unread":true,"by":"1"}}}}"#));
    pair.sync(&pair.desk);
    assert!(pair.desk.decks().is_empty());
    pair.desk.version = "2".into();
    pair.settle();
    assert_eq!((pair.desk.decks(), pair.phone.decks()), (vec!["Moss".to_string()], vec!["Moss".to_string()]));
    // It is read now; what came is kept as it came, for whatever this version leaves out of it.
    assert!(pair.desk.read("sync/shelf.json").expect("a shelf").contains(r#""unread":false"#));
    // One whose deck was changed here since is put in its place, and the person's own kept beside it.
    let mut other = Pair::new();
    other.settle();
    other.desk.root.create_dir("sync/shelf").expect("a shelf");
    other.desk.write(&format!("sync/shelf/{hash}"), deck);
    other
        .desk
        .write("sync/shelf.json", &format!(r#"{{"decks/a.json":{{"hash":"{hash}","at":5,"unread":true,"by":"1"}}}}"#));
    other.desk.deck("a", "Mine", &[3]);
    other.desk.version = "2".into();
    other.settle();
    for device in [&other.desk, &other.phone] {
        let decks = device.decks();
        assert!(decks.len() == 2 && decks.iter().any(|d| d == "Moss"), "{decks:?}");
        assert!(decks.iter().any(|d| d.starts_with("Mine")), "{decks:?}");
    }
    // A shelf that does not read is not taken for an empty one.
    pair.desk.write("sync/shelf.json", "{");
    assert!(pair.desk.sync(&pair.place()).expect_err("stopped").to_string().contains("sync/shelf.json"));
}

/// What came from a newer app is put on the desk's shelf by a sync, `edit` is made here, and the desk is brought up to date to
/// a version that reads it. How many edits were said to wait before that.
fn read_later(pair: &mut Pair, path: &str, theirs: &str, edit: impl FnOnce(&Device)) -> usize {
    let hash = neue_core::sync::sha256::hex(theirs.as_bytes());
    let held = pair.desk.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.first().cloned());
    let held = match path {
        "webs/w.json" => neue_core::sync::sync::encode(&held.expect("a web")).expect("words"),
        _ => pair.desk.app.borrow_mut().with(|prep: &mut crate::prep::Prep, _| {
            neue_core::stored::documents::prep_text(prep.doc()).expect("words")
        }),
    };
    let held = neue_core::sync::sha256::hex(held.as_bytes());
    pair.desk.root.create_dir("sync/shelf").expect("a shelf");
    pair.desk.write(&format!("sync/shelf/{hash}"), theirs);
    let item = format!(r#"{{"{path}":{{"hash":"{hash}","held":"{held}","at":5,"unread":true,"by":"1"}}}}"#);
    pair.desk.write("sync/shelf.json", &item);
    let waiting = |desk: &Device, place: &dyn SyncStore| {
        let who = Who {
            switched: false,
            name: desk.name,
            root: &desk.root,
            version: &desk.version,
            clock: Rc::new(now),
            books: &BookLock::default(),
        };
        let (done, _, waiting, ..) = run_once(place, "here", &who, desk, None);
        done.expect("synced");
        waiting
    };
    assert_eq!(waiting(&pair.desk, &pair.place()), 0, "nothing was changed here yet");
    NOW.set(NOW.get() + 5_000);
    edit(&pair.desk);
    let waits = waiting(&pair.desk, &pair.place());
    pair.desk.version = "2".into();
    pair.settle();
    waits
}

#[test]
fn an_edit_made_while_a_newer_version_waited_is_not_written_under() {
    use neue_core::stored::generated::PrepDoc;
    let mut pair = Pair::new();
    let web = window::web_of(br#"{"id":"w","name":"A field"}"#).map(Box::new);
    pair.desk.put(Came::Web("w".into(), web), None).expect("kept");
    pair.settle();
    let theirs = r#"{"id":"w","name":"Theirs"}"#;
    let rename =
        |desk: &Device| desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.rename(app, "w", "Mine, later"));
    assert_eq!(read_later(&mut pair, "webs/w.json", theirs, rename), 1);
    for device in [&pair.desk, &pair.phone] {
        let name = device.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs[0].name.clone());
        assert_eq!(name, "Mine, later", "{}", device.name);
    }
    // Two edits of a Prep are merged: what each side wrote stands.
    let mut pair = Pair::new();
    pair.settle();
    let theirs = r#"{"sources":["AI"],"drills":{}}"#;
    let mine = |desk: &Device| {
        desk.app.borrow_mut().with(|prep: &mut crate::prep::Prep, app| {
            let doc = PrepDoc { active: Some("mine".into()), ..prep.doc().clone() };
            prep.commit(app, doc, false);
        });
    };
    assert_eq!(read_later(&mut pair, "prefs/prep.json", theirs, mine), 1);
    for device in [&pair.desk, &pair.phone] {
        let active = device.app.borrow_mut().with(|prep: &mut crate::prep::Prep, _| prep.doc().active.clone());
        assert_eq!(active.as_deref(), Some("mine"), "{}", device.name);
    }
}

#[test]
fn settings_that_do_not_read_stand_whatever_is_changed_here_meanwhile() {
    use neue_core::stored::generated::NeueTheme;
    let pair = Pair::new();
    pair.settle();
    let theirs = r#"{"theme":["no","longer","a","word"]}"#;
    newer(&pair, &[("prefs/neue.json", theirs)]);
    pair.settle();
    pair.desk.app.borrow_mut().update_settings(|settings| settings.theme = NeueTheme::Ink);
    pair.sync(&pair.desk);
    pair.sync(&pair.phone);
    let hash = neue_core::sync::sha256::hex(theirs.as_bytes());
    let said = said(&pair, "prefs/neue.json");
    assert!(said.values().all(|held| held.as_deref() == Some(&hash)), "{said:?}");
}

#[test]
fn settings_that_cannot_be_kept_here_are_said_and_nothing_older_goes_out_over_them() {
    use neue_core::stored::generated::NeueTheme;
    let pair = Pair::new();
    pair.settle();
    pair.phone.app.borrow_mut().update_settings(|settings| settings.theme = NeueTheme::Ink);
    pair.sync(&pair.phone);
    pair.desk.takes_no("neue.ui");
    pair.desk.restart();
    let was = pair.desk.app.borrow().settings().clone();
    let phone = memory::on_disk(&pair.phone.root).expect("it has synced").device;
    let theirs = said(&pair, "prefs/neue.json").remove(&phone);
    for _ in 0..3 {
        let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
        assert!(why.starts_with("What came could not be saved on this device"), "{why}");
        assert_eq!(*pair.desk.app.borrow().settings(), was, "nor in force until the next start");
        pair.sync(&pair.phone);
        assert_eq!(said(&pair, "prefs/neue.json").remove(&phone), theirs);
    }
}

#[test]
fn what_changes_here_while_its_newer_version_is_on_its_way_is_kept() {
    let pair = Pair::new();
    pair.desk.write("shootout/a/x.priors.json", "\"one\"");
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    for (theirs, mine) in [
        (Box::new(|d: &Device| d.write("shootout/a/x.priors.json", "\"theirs\"")) as Box<dyn Fn(&Device)>, "file"),
        (Box::new(|d: &Device| d.deck("a", "Theirs", &[2])), "deck"),
    ] {
        theirs(&pair.phone);
        pair.sync(&pair.phone);
        let deed: Deed = if mine == "file" {
            |d| d.write("shootout/a/x.priors.json", "\"mine\"")
        } else {
            |d| d.deck("a", "Mine", &[3])
        };
        let place = pair.place();
        let place = Meanwhile { place: &place, happens: Cell::new(Some(Box::new(|| deed(&pair.desk)))) };
        assert_eq!(pair.desk.sync(&place).expect_err("stopped").to_string(), window::MOVED);
        pair.settle();
    }
    // The file's newer stands, and the decks are both there.
    assert_eq!(pair.phone.read("shootout/a/x.priors.json").as_deref(), Some("\"mine\""));
    let decks = pair.phone.decks();
    assert!(decks.contains(&"Mine".to_string()) && decks.iter().any(|d| d.starts_with("Theirs (from")), "{decks:?}");
}

#[test]
fn the_deck_open_with_edits_is_never_written_under() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    pair.phone.deck("a", "Theirs", &[2]);
    pair.sync(&pair.phone);
    {
        let builder = &mut pair.desk.app.borrow_mut().builder;
        (builder.deck_id, builder.dirty) = (Some("a".into()), true);
    }
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.decks(), ["Moss", "Theirs (from another device)"]);
}

#[test]
fn a_settings_document_that_does_not_read_is_not_sent_for_the_persons() {
    let pair = Pair::new();
    pair.settle();
    let before = pair.everything();
    for (key, what) in [
        ("neue.ui", "The settings on"),
        ("neue.webs", "The webs on"),
        ("neue.prep", "Prep on"),
        ("deckbuilder.ui", "The format on"),
    ] {
        let kept = {
            let app = pair.desk.app.borrow();
            let library = app.library.as_deref().expect("a library");
            let kept = prefs::get(library, key).expect("read");
            prefs::upsert(library, key, "{").expect("written");
            kept
        };
        let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
        assert!(why.starts_with(&format!("{what} this device cannot be read")), "{why}");
        let app = pair.desk.app.borrow();
        let library = app.library.as_deref().expect("a library");
        assert_eq!(prefs::get(library, key).expect("read").as_deref(), Some("{"), "nor written over");
        prefs::upsert(library, key, kept.as_deref().unwrap_or("{}")).expect("put back");
    }
    // What a deck carries beside its cards.
    pair.desk.deck("a", "Moss", &[1]);
    let sql = "UPDATE deckEntity SET extendedJson = '{\"groups\":'";
    pair.desk.app.borrow().library.as_ref().expect("a library").execute(sql, []).expect("written");
    let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
    assert!(why.starts_with("The groups and siding of \u{201c}Moss\u{201d}"), "{why}");
    assert_eq!(pair.everything(), before, "nothing went out");
}

/// B643: groups that do not read as the app is opened are kept in a file, the deck is saved again as any other, and the next
/// sync brings the groups back from the other device and takes them from none.
#[test]
fn groups_that_do_not_read_are_kept_and_brought_back() {
    let broken = |pair: &Pair| {
        let sql = "UPDATE deckEntity SET extendedJson = '{\"groups\":'";
        pair.desk.app.borrow().library.as_ref().expect("a library").execute(sql, []).expect("written");
        pair.desk.restart();
    };
    let kept = |pair: &Pair| -> Vec<String> {
        let names = pair.desk.root.list("backups/unread").unwrap_or_default();
        names.iter().map(|name| pair.desk.read(&format!("backups/unread/{name}")).expect("kept")).collect()
    };
    let groups = |device: &Device| {
        let app = device.app.borrow();
        let all = decks::all(app.library.as_deref().expect("a library")).expect("the decks");
        all.iter().filter(|d| d.extended.as_ref().is_some_and(|x| x.get("notes").is_some())).count()
    };
    let pair = Pair::new();
    let whole = r#"{"name":"Moss","main":[1],"extended":{"notes":"made up"}}"#;
    pair.desk.put(Came::Deck("a".into(), window::deck_of(whole.as_bytes()).map(Box::new)), None).expect("kept");
    pair.settle();
    broken(&pair);
    assert_eq!((kept(&pair), groups(&pair.desk)), (vec!["{\"groups\":".to_string()], 0));
    // Said this once, so it stands long enough to be read (B1525).
    let stands = |device: &Device| {
        let app = device.app.borrow();
        let note = app.notes.said().expect("said");
        (note.words().split(" could not be read").next().unwrap_or_default().to_string(), note.lasts())
    };
    let said = ("The groups and siding of \u{201c}Moss\u{201d}".to_string(), 30_000);
    assert_eq!(stands(&pair.desk), said);
    pair.settle();
    assert_eq!((groups(&pair.desk), groups(&pair.phone)), (1, 1), "back here, and never gone there");
    // With no other device it is a deck like any other: an edit of it is saved.
    let alone = Pair::new();
    alone.desk.deck("a", "Moss", &[1]);
    broken(&alone);
    alone.desk.deck("a", "Moss, edited", &[1, 2]);
    assert_eq!((alone.desk.decks(), kept(&alone).len()), (vec!["Moss, edited".to_string()], 1));
    // Where the file cannot be, nothing is let go of.
    let full = Pair::new();
    full.desk.deck("a", "Moss", &[1]);
    full.desk.root.write("backups", b"in the way").expect("written");
    broken(&full);
    assert_eq!(stands(&full.desk), said);
    let app = full.desk.app.borrow();
    assert_eq!(decks::unread(app.library.as_deref().expect("a library")).expect("read").len(), 1);
}

#[test]
fn a_kotlin_apps_place_is_left_as_it_was() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    let theirs = pair.folder.path().join("NeueMasterTool/devices");
    std::fs::create_dir_all(&theirs).expect("made");
    std::fs::write(theirs.join("d12345678.json"), "{}").expect("theirs");
    let before = pair.everything();
    assert!(pair.desk.sync(&pair.place()).expect_err("refused").to_string().starts_with("Neue already syncs here"));
    assert_eq!(pair.everything(), before);
}

/// What its folder says of a file.
fn listed(root: &DataRoot, at: &str) -> std::fs::Metadata {
    let (files, _) = root.files_seen(at.rsplit_once('/').expect("a folder").0).expect("listed");
    files.into_iter().find(|(name, _)| name == at).expect("there").1
}

/// One that was read once is not again until it changes, and one that is a seat's by then leaves with it.
#[test]
fn a_conversation_is_asked_whose_it_is_once_while_it_stands() {
    const AT: &str = "ai/sessions/one.json";
    let (chat, seat) = (r#"{"mode":"chat","x":"y"}"#, r#"{"mode":"ai-vs-ai","x":1}"#);
    let pair = Pair::new();
    let seen = || seen::SeenTimes::read(&pair.desk.root, Rc::new(now)).expect("read");
    pair.desk.write(AT, chat);
    assert!(!seen().open(AT, &listed(&pair.desk.root, AT)));
    pair.settle();
    assert!(seen().open(AT, &listed(&pair.desk.root, AT)), "read and kept");
    // As Kotlin keeps it, without a word of that: it is read again.
    let kept = pair.desk.read("sync/seen.json").expect("kept");
    pair.desk
        .root
        .write("sync/seen.json", kept.replace("\"open\":true", "\"open\":false").as_bytes())
        .expect("written");
    assert!(!seen().open(AT, &listed(&pair.desk.root, AT)));
    pair.settle();
    assert!(seen().open(AT, &listed(&pair.desk.root, AT)));
    NOW.set(NOW.get() + 60_000);
    pair.desk.write(AT, seat);
    assert!(!seen().open(AT, &listed(&pair.desk.root, AT)), "it changed");
    pair.sync(&pair.desk);
    assert!(!pair.desk.holds().contains_key(AT), "a seat's own stays here");
}

/// One that cannot be read is not taken for nobody's seat, nor for gone, and is asked again.
#[test]
fn a_conversation_that_does_not_read_ends_the_sync_and_is_asked_again() {
    const AT: &str = "ai/sessions/one.json";
    let pair = Pair::new();
    let root = &pair.desk.root;
    let seat = r#"{"mode":"ai-vs-ai","x":1}"#;
    pair.desk.write(AT, seat);
    let meta = listed(root, AT);
    let items = Items::new(&pair.desk, root, "1", Rc::new(now), &BookLock::default()).expect("read");
    let mut seen = seen::SeenTimes::read(root, Rc::new(now)).expect("read");
    root.remove_file(AT).expect("away for a moment");
    let said = items.conversation(&mut seen, AT, AT, &meta).err().expect("refused").to_string();
    assert_eq!(said, "A conversation on this device could not be read: one.json. Sync again.");
    assert!(!seen.open(AT, &meta), "nothing is remembered of it");
    pair.desk.write(AT, seat);
    let meta = listed(root, AT);
    assert!(items.conversation(&mut seen, AT, AT, &meta).expect("read").is_none(), "a seat's");
    assert!(!seen.open(AT, &meta));
}

#[test]
fn a_time_seen_is_kept_and_a_file_that_did_not_change_is_not_read_again() {
    let pair = Pair::new();
    let root = &pair.desk.root;
    pair.desk.write("ai/a.txt", "one");
    let mut times = seen::SeenTimes::read(root, Rc::new(now)).expect("read");
    let first = times.at("prefs/x", "h");
    assert_eq!(times.at("prefs/x", "h"), first);
    let item = times.file("ai/a.txt", "ai/a.txt", &listed(root, "ai/a.txt")).expect("read");
    times.save();
    let taken = times.agree("prefs/y", "h");
    times.save();
    let mut times = seen::SeenTimes::read(root, Rc::new(now)).expect("read");
    assert_eq!(times.at("prefs/x", "h"), first, "as it was kept");
    assert_eq!(times.at("prefs/y", "h"), taken, "and what was taken from another device");
    assert!(times.at("prefs/x", "other") > first);
    let again = times.file("ai/a.txt", "ai/a.txt", &listed(root, "ai/a.txt")).expect("read");
    assert_eq!((again.hash, again.at), (item.hash.clone(), item.at));
    pair.desk.write("ai/a.txt", "two");
    assert_ne!(times.file("ai/a.txt", "ai/a.txt", &listed(root, "ai/a.txt")).expect("read").hash, item.hash);
}

#[test]
fn what_was_agreed_is_one_places_and_one_librarys() {
    let pair = Pair::new();
    let root = &pair.desk.root;
    let fresh = memory::read(root, "folder:/a", "m1", false).expect("read");
    assert!(fresh.items.0.is_empty() && fresh.device.starts_with("rs-"));
    let state = neue_core::sync::sync::SyncState { last_sync: 5, ..fresh };
    memory::write(root, &state, "folder:/a", ("m0", "m1"), &[], || Ok(true)).expect("written");
    assert_eq!(memory::read(root, "folder:/a", "m1", false).as_ref(), Ok(&state));
    for (place, mark) in [("folder:/b", "m1"), ("folder:/a", "m2")] {
        let other = memory::read(root, place, mark, false).expect("read");
        assert_eq!((other.device, other.last_sync), (state.device.clone(), 0), "its name is kept");
    }
}

/// Where a folder should be there is a file, or a link to it elsewhere: it is no empty folder, and nothing is told as deleted.
#[test]
fn a_folder_that_is_not_there_itself_deletes_nothing() {
    let moved = |of: &str, says: &str, make: fn(&Path)| {
        let pair = Pair::new();
        pair.desk.write("duel/replays/r.json", "[1]");
        pair.desk.write("deckversions/a/v.json", "[2]");
        pair.settle();
        let at = pair.desk.dir.path().join("data").join(of);
        std::fs::rename(&at, pair.desk.dir.path().join("elsewhere")).expect("moved");
        make(&at);
        let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
        assert!(why.contains(says), "{why}");
        pair.sync(&pair.phone);
        assert_eq!(pair.phone.read("duel/replays/r.json").as_deref(), Some("[1]"));
        assert_eq!(pair.phone.read("deckversions/a/v.json").as_deref(), Some("[2]"));
    };
    moved("duel", "\u{201c}duel\u{201d}", |at| std::fs::write(at, "in the way").expect("written"));
    #[cfg(unix)]
    {
        let link: fn(&Path) = |at| std::os::unix::fs::symlink("../elsewhere", at).expect("linked");
        moved("duel", "duel", link);
        moved("duel/replays", "\u{201c}duel/replays\u{201d}", link);
        moved("duel/replays/r.json", "\u{201c}duel/replays/r.json\u{201d}", link);
        moved("deckversions/a", "\u{201c}deckversions/a\u{201d}", link);
    }
}

/// A web's place is its own id's: one that says another's is set aside, and never put over that other.
#[test]
fn a_web_that_says_it_is_another_is_not_put_over_it() {
    let pair = Pair::new();
    let web = window::web_of(br#"{"id":"w","name":"A field"}"#).map(Box::new);
    pair.desk.put(Came::Web("w".into(), web), None).expect("kept");
    pair.settle();
    newer(&pair, &[("webs/x.json", r#"{"id":"w","name":"Not this one"}"#)]);
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        let names: Vec<String> = device
            .app
            .borrow_mut()
            .with(|webs: &mut Webs, _| webs.library().webs.iter().map(|w| w.name.clone()).collect());
        assert_eq!(names, ["A field"], "{}", device.name);
    }
}

/// Webs in force here and not kept would be gone at the next start, and be told as deleted.
#[test]
fn webs_that_cannot_be_kept_here_are_said_and_never_told_as_deleted() {
    let pair = Pair::new();
    pair.settle();
    let web = window::web_of(br#"{"id":"w","name":"A field"}"#).map(Box::new);
    pair.phone.put(Came::Web("w".into(), web), None).expect("kept");
    pair.sync(&pair.phone);
    pair.desk.takes_no("neue.webs");
    pair.desk.restart();
    for _ in 0..3 {
        let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
        assert!(why.starts_with("What came could not be saved on this device"), "{why}");
        pair.desk.restart();
        pair.sync(&pair.phone);
        let name = pair.phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs[0].name.clone());
        assert_eq!(name, "A field");
    }
}

/// What is on the shelf stands for what the others have: with its list unread, or its text not what came, nothing goes out.
#[test]
fn a_shelf_that_cannot_be_read_stops_a_sync() {
    let path = "webs/w.json";
    let theirs = r#"{"id":"w","name":["of","a","later","year"]}"#;
    let hash = neue_core::sync::sha256::hex(theirs.as_bytes());
    let set_aside = || {
        let pair = Pair::new();
        pair.settle();
        newer(&pair, &[(path, theirs)]);
        pair.settle();
        assert!(pair.desk.read(&format!("sync/shelf/{hash}")).is_some(), "it waits here");
        pair
    };
    let still = |pair: &Pair| {
        pair.sync(&pair.phone);
        let said = said(pair, path);
        assert!(!said.is_empty() && said.values().all(|held| held.as_deref() == Some(&hash)), "{said:?}");
    };
    for link in [false, true] {
        let pair = set_aside();
        let list = pair.desk.dir.path().join("data/sync/shelf.json");
        std::fs::remove_file(&list).expect("away");
        #[cfg(unix)]
        if link {
            std::os::unix::fs::symlink("nowhere", &list).expect("a link");
        }
        if !link || cfg!(not(unix)) {
            std::fs::create_dir(&list).expect("in the way");
        }
        let why = pair.desk.sync(&pair.place()).expect_err("stopped").to_string();
        assert!(why.contains("sync/shelf.json"), "{why}");
        still(&pair);
    }
    // Its text spoilt on this device's disk, it is not put in the library by an app that would read it.
    let mut pair = set_aside();
    pair.desk.root.write(&format!("sync/shelf/{hash}"), br#"{"id":"w","name":"Spoilt"}"#).expect("written");
    pair.desk.version = "2".into();
    let _ = pair.desk.sync(&pair.place()).expect_err("stopped");
    assert!(pair.desk.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.is_empty()));
    still(&pair);
}

/// No way to any place.
struct Nowhere;

impl Ways for Nowhere {
    fn folder(&self, _: &str, _: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        panic!("nothing is to be synced here")
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("There is none.".into())
    }
    fn drive(&self) -> Option<Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        panic!("nobody signs in here")
    }
    fn random(&self, _: usize) -> Result<String, SyncError> {
        panic!("nobody signs in here")
    }
}

/// Every start opens sync through [`reached_by`], and nothing syncs before it: what the Kotlin app agreed is taken over there, once, and
/// only in the app that took its data over.
#[test]
fn what_the_kotlin_app_agreed_is_taken_over_as_sync_is_opened() {
    let dir = tempfile::tempdir().expect("a folder");
    for (taken, folder) in [(true, "taken"), (false, "own")] {
        let own = dir.path().join(folder);
        std::fs::create_dir(&own).expect("made");
        let root = if taken { DataRoot::open_taken_at(&own) } else { DataRoot::open_at(&own) }.expect("a data folder");
        root.create_dir("sync").expect("made");
        let agreed = sync::encode(&SyncState::new("dmadeup")).expect("written");
        root.write("sync/state.json", agreed.as_bytes()).expect("written");
        root.write("sync/place.txt", b"folder:made-up").expect("written");
        let mut app = app(&root);
        let mut opened = || reached_by(&mut app, std::sync::Arc::new(Nowhere), Secrets::new(root.clone(), None));
        assert_eq!(opened().is_some(), taken, "said once, where it was taken over");
        assert_eq!(opened(), None);
        assert_eq!(root.read("sync/library.txt").is_ok(), taken, "marked as this library's");
    }
}

/// B1285: the app's own start looks at what it was about to delete as it ended, whether or not anything syncs.
#[test]
fn as_sync_is_opened_what_was_deleted_is_said() {
    use neue_core::kotlinx::Map;
    use neue_core::sync::taken::{Taken, Was};
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(dir.path()).expect("a data folder");
    let paths = ["webs/gone.json", "decks/gone.json", "effects/900000778.js", "effects/900000777.js"];
    let goes = Version { at: 9, device: "phone".into(), deleted: true, ..Version::default() };
    let all = |each: &Version| Map(paths.iter().map(|path| ((*path).to_string(), each.clone())).collect());
    for folder in ["sync", "effects"] {
        root.create_dir(folder).expect("made");
    }
    root.write("effects/900000777.js", b"// made up").expect("written");
    let mut app = app(&root);
    prefs::upsert(app.library.as_ref().expect("a library"), memory::ROW, "made-up").expect("marked");
    let agreed = Version { hash: "a".into(), at: 1, device: "d".into(), ..Version::default() };
    let state = SyncState { device: "rs-d".into(), items: all(&agreed), last_sync: 5 };
    root.write("sync/state.json", sync::encode(&state).expect("words").as_bytes()).expect("written");
    let was = Map(paths.iter().map(|path| ((*path).to_string(), Was { hash: "a".into(), at: 1 })).collect());
    let line = Taken { device: "made-up".into(), items: all(&goes), last_sync: 5, was };
    let lines = format!("{}\n", sync::encode(&line).expect("words"));
    root.write("sync/taken.jsonl", lines.as_bytes()).expect("written");
    reached_by(&mut app, std::sync::Arc::new(Nowhere), Secrets::new(root.clone(), None));
    let now = String::from_utf8(root.read("sync/taken.jsonl").expect("there")).expect("words");
    let said: Taken =
        sync::decode(neue_core::kotlin::trim(now.strip_prefix(&lines).expect("after what was there"))).expect("a line");
    let gone = paths[..3].iter().map(|path| ((*path).to_string(), goes.clone())).collect();
    assert_eq!(said, Taken { device: "made-up".into(), items: Map(gone), last_sync: 5, was: Map::default() });

    // Held by another program as the app opens, the journal is looked at once it is free: by what was here as it opened, for what is
    // there since was put back (B1425).
    root.write("sync/taken.jsonl", lines.as_bytes()).expect("as it was");
    let (at, aside) = (root.file_path("sync/taken.jsonl").expect("it"), root.file_path("sync/aside").expect("beside"));
    std::fs::rename(&at, &aside).expect("aside");
    std::fs::create_dir(&at).expect("held");
    reached_by(&mut app, std::sync::Arc::new(Nowhere), Secrets::new(root.clone(), None));
    root.write("effects/900000778.js", b"// put back").expect("written");
    super::follow(&mut app);
    std::fs::remove_dir(&at).expect("free");
    std::fs::rename(&aside, &at).expect("back");
    super::follow(&mut app);
    super::follow(&mut app);
    assert_eq!(String::from_utf8(root.read("sync/taken.jsonl").expect("there")).expect("words"), now);
}

/// Rewritten with the length and the time it had, a file reads as unchanged until what came is refused; then it is read again.
#[test]
fn a_file_rewritten_with_its_length_and_time_stops_one_sync_alone() {
    let pair = Pair::new();
    let at = "duel/replays/r.json";
    pair.desk.write(at, r#"{"by":"one"}"#);
    pair.settle();
    let path = pair.desk.root.file_path(at).expect("its place");
    let time = std::fs::metadata(&path).and_then(|of| of.modified()).expect("a time");
    pair.desk.write(at, r#"{"by":"two"}"#);
    std::fs::File::options().write(true).open(&path).and_then(|file| file.set_modified(time)).expect("the same time");
    pair.phone.write(at, r#"{"by":"theirs"}"#);
    pair.sync(&pair.phone);
    assert_eq!(pair.desk.sync(&pair.place()).expect_err("stopped").to_string(), window::MOVED);
    assert_eq!(pair.desk.read(at).as_deref(), Some(r#"{"by":"two"}"#));
    pair.settle();
}

/// Writes and deletions in no order over names that differ in capitals alone, on a disk that has one file for both and one that
/// has two: nothing that nobody deleted is gone from the phone, no sync stops, and it comes to rest. Among them are
/// files and folders that take each other's names (B1081).
#[test]
fn names_that_fold_shaken() {
    if cfg!(any(windows, target_os = "macos")) {
        return;
    }
    let names = [
        "Notes.md",
        "notes.md",
        "NOTES.md",
        "Dir/a.md",
        "dir/a.md",
        "dir/B.md",
        "DIR/b.md",
        "k.md",
        "dir",
        "Dir/z",
        "dir/B.md/q",
        "k.md/x",
    ];
    for seed in 0..150u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut dice = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) as usize % n
        };
        let mut pair = Pair::new();
        pair.desk.folds = true;
        // What the phone holds, as it was written there; its disk has a file for every name.
        let mut held = BTreeMap::new();
        for step in 0..14 {
            let name = names[dice(names.len())];
            let at = format!("world/w/files/{name}");
            let clash =
                held.keys().any(|k: &String| k.starts_with(&format!("{name}/")) || name.starts_with(&format!("{k}/")));
            match dice(4) {
                0 | 1 if !clash => {
                    let text = format!("{name} {seed} {step}");
                    pair.phone.write(&at, &text);
                    held.insert(name.to_string(), text);
                }
                2 if held.remove(name).is_some() => {
                    pair.phone.root.remove_file(&at).expect("removed");
                    // An empty folder is no file's: taken away with those it was alone in, so that a file may have its name.
                    let mut inside = at.as_str();
                    while let Some((folder, _)) = inside.rsplit_once('/')
                        && folder != "world/w/files"
                        && pair.phone.root.list(folder).expect("listed").is_empty()
                    {
                        std::fs::remove_dir(pair.phone.root.file_path(folder).expect("inside")).expect("empty");
                        inside = folder;
                    }
                }
                _ => {}
            }
            if dice(2) == 0 {
                pair.sync(&pair.phone);
            }
            if dice(2) == 0 {
                pair.sync(&pair.desk);
            }
            assert_eq!(world(&pair.phone), held, "{seed} {step}");
        }
        for _ in 0..5 {
            pair.sync(&pair.phone);
            pair.sync(&pair.desk);
        }
        assert_eq!(world(&pair.phone), held, "{seed}");
        let desk = world(&pair.desk);
        assert!(desk.iter().all(|(name, text)| held.get(name) == Some(text)), "{seed}: {desk:?} of {held:?}");
        assert!(pair.sync(&pair.phone).nothing() && pair.sync(&pair.desk).nothing(), "{seed} rests");
    }
}

/// The guide's one writer has it, and the person's save is under way as another device's guide comes: it was looked at, then written
/// over once the new one was on the disk, and the save between the two was gone with no word.
#[test]
fn a_guide_saved_here_as_another_devices_comes_is_not_written_over() {
    use neue_core::sync::sync::SyncLocal;
    let pair = Pair::new();
    let desk = &pair.desk;
    for file in ["book.json", "notes.json", "suggestions.json"] {
        let at = format!("ai/guides/a.{file}");
        desk.write(&at, "as it was");
        let was = neue_core::sync::sha256::hex(b"as it was");
        let books = BookLock::default();
        let items = Items::new(desk, &desk.root, &desk.version, Rc::new(now), &books).expect("read");
        let (root, writer, path) = (desk.root.clone(), books.clone(), at.clone());
        let (began, begins) = std::sync::mpsc::channel();
        let saves = move || {
            writer.with(|| {
                began.send(()).expect("told");
                std::thread::sleep(std::time::Duration::from_millis(60));
                root.write(&path, b"the person's own").expect("saved");
            });
        };
        let person = std::thread::Builder::new().name("the person's".into()).spawn(saves).expect("a thread");
        begins.recv().expect("under way");
        let came = items.apply_guide(&at, Some(b"another device's"), Some(&was));
        person.join().expect("saved");
        assert!(came.is_err_and(|why| why.to_string().contains("Your edits are safe")), "{file}");
        assert_eq!(desk.read(&at).as_deref(), Some("the person's own"), "{file}");
    }
}

/// The library's own count of the steps written to it, which a slow disk is waited for one by one.
fn steps(device: &Device) -> u32 {
    let library = std::fs::read(device.dir.path().join("data").join(neue_store::FILE)).expect("a library");
    u32::from_be_bytes(library[24..28].try_into().expect("four bytes"))
}

#[test]
fn decks_that_come_together_are_one_step_of_the_library_and_the_persons_own_is_never_under_them() {
    let pair = Pair::new();
    let ids: Vec<String> = (0..40).map(|n| format!("d{n:02}")).collect();
    for id in &ids {
        pair.desk.deck(id, &format!("Lantern {id}"), &[1]);
    }
    pair.sync(&pair.desk);
    let before = steps(&pair.phone);
    assert_eq!(pair.sync(&pair.phone).received, 40);
    let took = steps(&pair.phone) - before;
    assert!(took < 10, "{took} steps for forty decks");
    pair.settle();
    // Each is changed there, and one here too, after the sync has looked at it.
    for id in &ids {
        pair.desk.deck(id, &format!("Kite {id}"), &[2]);
    }
    pair.sync(&pair.desk);
    pair.phone.meanwhile.replace(Some(Box::new(|phone: &Device| phone.deck("d03", "Mine", &[3]))));
    let why = pair.phone.sync(&pair.place()).expect_err("it changed as it was synced");
    assert!(why.to_string().contains("Sync again"), "{why}");
    let held = pair.phone.decks();
    assert!(held.contains(&"Mine".to_string()) && !held.contains(&"Kite d03".to_string()), "{held:?}");
    pair.settle();
    let held = pair.phone.decks();
    assert_eq!((held.len(), held.iter().filter(|name| name.starts_with("Kite")).count()), (41, 40), "{held:?}");
    assert!(held.iter().any(|name| name.starts_with("Mine")), "{held:?}");
}

/// B907: what another device deleted goes from here only once it is written down that it was another that did.
#[test]
fn what_cannot_be_written_down_as_deleted_is_not_deleted() {
    let pair = Pair::new();
    for (id, name) in [("a", "Moss"), ("b", "Fern")] {
        pair.desk.deck(id, name, &[1]);
    }
    pair.settle();
    pair.desk.drop_deck("a");
    pair.sync(&pair.desk);
    // As on a disk that filled up once the sync had begun, where a file can go and no word be written.
    let taken = pair.phone.dir.path().join("data/sync/taken.jsonl");
    let at = taken.clone();
    pair.phone.meanwhile.replace(Some(Box::new(move |_: &Device| std::fs::create_dir(&at).expect("in the way"))));
    let why = pair.phone.sync(&pair.place()).expect_err("not written down").to_string();
    assert!(why.starts_with("What was synced could not be written down"), "{why}");
    assert_eq!(pair.phone.decks(), ["Fern", "Moss"]);
    std::fs::remove_dir(&taken).expect("away");
    pair.settle();
    assert_eq!((pair.phone.decks(), pair.desk.decks()), (vec!["Fern".to_string()], vec!["Fern".to_string()]));
}

/// A deck left for a new one, changed on the other device meanwhile, and brought back by Undo: it comes as it is now, or the next
/// save would write the older one over the other device's work (B1331).
#[test]
fn undo_brings_back_a_deck_that_came_meanwhile_as_it_came() {
    for at_once in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1, 2]);
        pair.settle();
        {
            let app = &mut *pair.phone.app.borrow_mut();
            assert!(crate::library::load(app, "a"));
            let next = Deck { main: vec![CardId(2)], ..Deck::default() };
            app.builder.set_cards(next, "One out.");
            app.builder.take_back();
            app.builder.dirty = false;
            app.builder.new_deck();
        }
        pair.desk.deck("a", "Moss, longer", &[1, 2, 3]);
        if at_once {
            // More than one comes, in one step of the library.
            pair.desk.deck("b", "Reed", &[4]);
        }
        pair.sync(&pair.desk);
        pair.sync(&pair.phone);
        let app = &mut *pair.phone.app.borrow_mut();
        app.builder.undo();
        assert_eq!((app.builder.name.as_str(), app.builder.deck.main.len()), ("Moss, longer", 3));
        crate::library::save_builder(app).expect("saved");
        let kept = decks::by_id(app.library.as_deref().expect("a library"), "a").expect("read").expect("there");
        assert_eq!((kept.entry.name.as_str(), kept.entry.deck.main.len()), ("Moss, longer", 3));
        // Its steps of before are of a deck that is no more, and Redo still goes to the new one.
        assert!(!app.builder.history.can_undo());
        app.builder.redo();
        assert_eq!(app.builder.deck_id, None);
    }
}

/// A deck left for a new one and deleted meanwhile, here or on the other device, comes back by Undo as a deck of its own, never
/// saved: under its old id the next save would bring it back on every device (B1348).
#[test]
fn undo_does_not_bring_back_a_deleted_deck_under_its_id() {
    for elsewhere in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1, 2]);
        pair.desk.deck("b", "Reed", &[3]);
        pair.settle();
        {
            let app = &mut *pair.phone.app.borrow_mut();
            assert!(crate::library::load(app, "a"));
            app.builder.new_deck();
            if !elsewhere {
                crate::library::delete(app, "a").expect("deleted");
            }
        }
        if elsewhere {
            pair.desk.drop_deck("a");
            pair.sync(&pair.desk);
        }
        pair.sync(&pair.phone);
        {
            let app = &mut *pair.phone.app.borrow_mut();
            app.builder.undo();
            assert_eq!((app.builder.deck_id.as_deref(), app.builder.name.as_str()), (None, "Moss"));
            assert_eq!((app.builder.deck.main.len(), app.builder.dirty), (2, true));
            crate::library::save_builder(app).expect("saved");
            assert_ne!(app.builder.deck_id.as_deref(), Some("a"));
        }
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            let app = device.app.borrow();
            assert!(decks::by_id(app.library.as_deref().expect("a library"), "a").expect("read").is_none());
        }
    }
}

/// The last deck deleted leaves a new one on the builder, and its Undo is no other.
#[test]
fn the_last_deck_deleted_comes_back_by_undo_as_one_never_saved() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1, 2]);
    let app = &mut *pair.desk.app.borrow_mut();
    assert!(crate::library::load(app, "a"));
    crate::library::delete(app, "a").expect("deleted");
    assert!(app.builder.deck.main.is_empty());
    app.builder.take_back();
    assert_eq!((app.builder.deck_id.as_deref(), app.builder.deck.main.len()), (None, 2));
}

/// B1285: the app ended as it was deleting, with a web and a note gone and a script not. It opens, and the person puts both back, each with the
/// time it had: they stay, and the script goes.
#[test]
fn what_was_put_back_after_the_app_opened_stays_whatever_its_time() {
    let (note, script) = ("ai/decks/a.md", "effects/900000101.js");
    for opened in [true, false] {
        let pair = Pair::new();
        let id = {
            let app = &mut *pair.desk.app.borrow_mut();
            app.with(|webs: &mut Webs, app| webs.create(app, "A field"))
        };
        pair.desk.write(note, "- Lead with it.");
        pair.desk.write(script, "// made up");
        pair.settle();
        let phone = &pair.phone;
        let kept = phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs[0].clone());
        let place = phone.root.file_path(note).expect("its place");
        let time = std::fs::metadata(&place).expect("there").modified().expect("a time");
        pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.forget(app, &id));
        for path in [note, script] {
            std::fs::remove_file(pair.desk.dir.path().join("data").join(path)).expect("deleted");
        }
        pair.sync(&pair.desk);
        let agreed = memory::on_disk(&phone.root).expect("a state");
        let over = (phone.read("sync/library.txt").expect("a mark"), agreed.last_sync);
        let (here, web) = (phone.here(), format!("webs/{id}.json"));
        for path in [web.as_str(), note, script] {
            let gone = Version { at: agreed.last_sync + 1, device: "desk".into(), deleted: true, ..Version::default() };
            let was = neue_core::sync::taken::Was::of(&here[path]);
            memory::deletes(&phone.root, &over, (path, &gone), Some(was)).expect("written");
        }
        phone.app.borrow_mut().with(|webs: &mut Webs, app| webs.forget(app, &id));
        std::fs::remove_file(&place).expect("gone");
        if opened {
            super::take_over(&phone.root, phone.app.borrow().library.as_ref().expect("a library")).expect("looked at");
        }
        NOW.with(|now| now.set(now.get() + 60_000));
        phone.app.borrow_mut().with(|webs: &mut Webs, app| webs.adopt(app, kept));
        phone.write(note, "- Lead with it.");
        std::fs::File::options().write(true).open(&place).expect("open").set_modified(time).expect("its time");
        pair.settle();
        for device in [&pair.desk, phone] {
            let webs = device.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.len());
            // Put back before the app is opened, it cannot be told from what never went.
            let stays = (usize::from(opened), opened, None);
            assert_eq!((webs, device.read(note).is_some(), device.read(script)), stays, "{}, {opened}", device.name);
        }
    }
}

/// Deleted elsewhere and here too, the sync ending early after that; and then put back by the person as it was, its own time with it: a web
/// from a backup, and a note from a copy of the folder (B1285).
#[test]
fn what_was_put_back_with_its_own_time_stays() {
    let note = "ai/decks/a.md";
    let (mut gone, mut cut_there) = (Vec::new(), 0);
    for calls in 0..14 {
        let pair = Pair::new();
        let id = {
            let app = &mut *pair.desk.app.borrow_mut();
            app.with(|webs: &mut Webs, app| webs.create(app, "A field"))
        };
        pair.desk.write(note, "- Lead with it.");
        pair.settle();
        let phone = &pair.phone;
        let kept = phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs[0].clone());
        let place = phone.root.file_path(note).expect("its place");
        let time = std::fs::metadata(&place).expect("there").modified().expect("a time");
        pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.forget(app, &id));
        std::fs::remove_file(pair.desk.dir.path().join("data").join(note)).expect("deleted");
        pair.sync(&pair.desk);
        let cut = Fails { place: &pair.place(), left: Cell::new(calls), after: false };
        if phone.sync(&cut).is_ok() || phone.read(note).is_some() {
            continue;
        }
        cut_there += 1;
        NOW.with(|now| now.set(now.get() + 60_000));
        phone.app.borrow_mut().with(|webs: &mut Webs, app| webs.adopt(app, kept));
        phone.write(note, "- Lead with it.");
        std::fs::File::options().write(true).open(&place).expect("open").set_modified(time).expect("its time");
        pair.settle();
        let webs = phone.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.len());
        if webs == 0 || phone.read(note).is_none() {
            gone.push((calls, webs, phone.read(note).is_some()));
        }
    }
    assert!(gone.is_empty() && cut_there > 0, "{cut_there}, {gone:?}");
}

thread_local! {
    /// Whether the app ends as a deck is about to be deleted.
    static DIES: Cell<bool> = const { Cell::new(false) };
}

/// A folder of this computer that is gone from its nth asking on.
struct Goes<'a> {
    place: &'a dyn SyncStore,
    left: Cell<u32>,
}

impl Goes<'_> {
    fn there(&self) -> Result<(), SyncError> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        if left == 0 { Err(SyncError::said("gone")) } else { Ok(()) }
    }
}

impl SyncStore for Goes<'_> {
    fn label(&self) -> String {
        self.place.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.there()?;
        self.place.list(folder)
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.there()?;
        self.place.read(name)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.there()?;
        self.place.write(name, bytes)
    }
    fn near(&self) -> bool {
        self.place.near()
    }
    fn ahead(&self, files: Vec<(String, Vec<u8>)>) {
        self.place.ahead(files);
    }
    fn settle(&self) {
        self.place.settle();
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.place.delete(name)
    }
}

/// Decks and notes changed, made and deleted by one device at a time, over syncs that end anywhere, in a folder of this computer: what a
/// person did last is what both have, and nobody has a copy, since nobody edited the same twice unseen (B1239, B1281 and B1285 together).
/// `NEUE_PLAYS` plays more of them.
#[test]
fn a_sync_that_ends_anywhere_in_a_folder_here_keeps_the_last_word_and_makes_no_copies() {
    let rounds: u64 = std::env::var("NEUE_PLAYS").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
    let (mut early, mut ahead_deleted, mut undone) = (0, 0, 0);
    for seed in 0..rounds {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut roll = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let pair = Pair::new();
        let ids = ["a", "b", "c", "d", "e"];
        // What each deck and note is by the last word on it; none once it is deleted.
        let mut last: BTreeMap<String, Option<String>> = BTreeMap::new();
        for id in ids {
            pair.desk.deck(id, &format!("{id} first"), &[1]);
            last.insert(id.into(), Some(format!("{id} first")));
        }
        pair.desk.write("duel/replays/n.json", "\"first\"");
        pair.settle();
        let names = |device: &Device| -> BTreeMap<String, String> {
            let app = device.app.borrow();
            decks::all(app.library.as_ref().expect("a library"))
                .expect("read")
                .into_iter()
                .map(|d| (d.entry.id, d.entry.name))
                .collect()
        };
        for step in 0..12 {
            let (one, other) = if roll(2) == 0 { (&pair.desk, &pair.phone) } else { (&pair.phone, &pair.desk) };
            // Whoever has the last word of a thing in hand may go on with it.
            for id in ids {
                let held = names(one).get(id).cloned();
                if held != last[id] || roll(3) == 0 {
                    continue;
                }
                if held.is_some() && roll(3) == 0 {
                    one.drop_deck(id);
                    last.insert(id.into(), None);
                } else {
                    let name = format!("{id} {seed} {step}");
                    one.deck(id, &name, &[step + 2]);
                    last.insert(id.into(), Some(name));
                }
            }
            // It goes out whole, or it would be edited unseen; the other's take of it ends anywhere.
            for _ in 0..2 {
                pair.sync(one);
            }
            let before = names(other);
            for _ in 0..roll(3) {
                let place = pair.place();
                // Ended by force between the word of a deletion and the deed: what was to go is here still (B1285).
                let dies = roll(3) == 0;
                DIES.set(dies);
                let n = if dies { 1_000 } else { roll(14) };
                let cut = other.sync(&Goes { place: &place, left: Cell::new(u32::try_from(n).expect("few")) });
                DIES.set(false);
                early += u32::from(cut.is_err());
                undone += u32::from(dies && cut.is_err());
                if cut.is_err() && names(other) != before {
                    ahead_deleted += 1;
                    // One that came, and was deleted here before the sync had come to an end.
                    for id in ids {
                        if names(other).get(id) == last[id].as_ref()
                            && before.get(id) != last[id].as_ref()
                            && last[id].is_some()
                            && roll(2) == 0
                        {
                            other.drop_deck(id);
                            last.insert(id.into(), None);
                        }
                    }
                }
                if roll(2) == 0 {
                    other.restart();
                }
            }
            for _ in 0..2 {
                assert_eq!(pair.sync(other).copies, 0, "seed {seed} step {step}: {:?}", names(other));
                assert_eq!(pair.sync(one).copies, 0, "seed {seed} step {step}: {:?}", names(one));
            }
            let whole: BTreeMap<String, String> =
                last.iter().filter_map(|(id, name)| Some((id.clone(), name.clone()?))).collect();
            assert_eq!(names(one), whole, "seed {seed} step {step}: the one");
            assert_eq!(names(other), whole, "seed {seed} step {step}: the other");
        }
    }
    assert!(early > 0 && ahead_deleted > 0 && undone > 0);
}

/// What this device was to work on for a deck is let go of where the deck was deleted elsewhere, and another deck's stays.
#[test]
fn the_goals_set_here_for_a_deck_deleted_there_are_let_go() {
    use neue_core::ai::goal::asked::{self, AskedHere};
    let pair = Pair::new();
    for id in ["one", "two"] {
        pair.desk.deck(id, id, &[1]);
    }
    pair.settle();
    let at = format!("ai/{}", asked::PATH);
    let two = AskedHere::default().with("two", "g1", "Ring the bell");
    pair.phone.write(&at, &asked::write(&two.with("one", "g1", "Mend the net")));
    pair.desk.drop_deck("one");
    pair.settle();
    assert_eq!(pair.phone.decks(), ["two"]);
    assert_eq!(pair.phone.read(&at).and_then(|text| asked::read(&text)), Some(two));
}
