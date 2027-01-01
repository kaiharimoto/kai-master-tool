//! One device of the fortnight in which it is switched to this app and the other is not (`docs/rust/R8.md`): this app on a made-up
//! folder the Kotlin app may have written, told what to do a line at a time by `tools/rewrite/fortnight.py` and answering a line each,
//! which begins `@@`. Its twin is Kotlin's `FortnightDevice`. Without `NEUE_FORTNIGHT` there is nothing to do.

use std::io::BufRead as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use neue_core::stored::documents;
use neue_core::sync::sync::SyncLocal as _;
use neue_core::sync::synced_prefs;
use serde_json::{Map, Value, json};

use super::*;
use crate::backups;
use crate::prep::Prep;

/// The same clock, for what asks a function.
static NOW: AtomicI64 = AtomicI64::new(0);

/// The device: its window's half of a sync by one clock, which moves only as it is told.
struct Switched {
    root: DataRoot,
    app: RefCell<App>,
    name: String,
    place: PathBuf,
    now: Rc<Cell<i64>>,
    _held: neue_profile::lock::Hold,
}

impl Window for Switched {
    fn here(&self) -> Result<Here, SyncError> {
        window::here(&mut self.app.borrow_mut())
    }
    fn put(&self, came: Came, was: Option<&str>) -> Result<Put, SyncError> {
        window::put(&mut self.app.borrow_mut(), came, was, self.now.get())
    }
    fn put_decks(&self, decks: Vec<DeckCame>) -> Result<Vec<Option<Put>>, SyncError> {
        Ok(window::put_decks(&mut self.app.borrow_mut(), &decks, self.now.get()))
    }
    fn copy(&self, deck: SyncedDeck, from: &str) -> Result<(), SyncError> {
        window::copy(&self.app.borrow(), &deck, from, self.now.get())
    }
    fn open_here(&self, path: &str, text: &str) -> Result<bool, SyncError> {
        Ok(window::open_here(&mut self.app.borrow_mut(), path, text))
    }
    fn arrive(&self, _: &[String]) -> Result<(), SyncError> {
        Ok(())
    }
    fn mark(&self) -> Result<String, SyncError> {
        window::mark(&self.app.borrow())
    }
    fn mark_again(&self, was: &str, next: &str) -> Result<bool, SyncError> {
        window::mark_again(&self.app.borrow(), was, next)
    }
}

impl Switched {
    /// The start of the app itself on the folder: its data kept or put back, and Kotlin's agreement taken over.
    fn open(folder: &Path, said: &Value, now: &Rc<Cell<i64>>) -> Self {
        let root = DataRoot::open_taken_at(folder).expect("a folder of its own");
        neue_store::start::opens(&root).expect("a library that opens");
        let held = root.hold(Duration::from_secs(5)).expect("a lock").expect("nobody else has it");
        let asked = neue_store::start::is_asked(&root);
        let began = neue_store::start::begin(&root, "2.0.0").expect("a start");
        assert_eq!(asked, matches!(began, neue_store::start::Began::PutBack(_)), "{began:?}");
        let mut app = app(&root);
        // As the app loads its builder (`neue-host`'s `builder`).
        let classic = prefs::classic_ui(app.library.as_deref().expect("a library")).expect("read").value;
        (app.builder.format, app.builder.prefs.search_effects) = (classic.format, classic.search_effects);
        super::super::take_over(&root, app.library.as_deref().expect("a library")).expect("taken over");
        root.create_dir("backups").and_then(|()| root.write("backups/last-version.txt", b"2.0.0")).expect("written");
        let device = Switched {
            root,
            app: RefCell::new(app),
            name: word(said, "name"),
            place: PathBuf::from(word(said, "place")),
            now: Rc::clone(now),
            _held: held,
        };
        backups::timed(&mut device.app.borrow_mut(), by_now);
        device.settings(|settings| {
            settings.sync.service = "folder".into();
            settings.sync.folder = Some(word(said, "place"));
            settings.sync.device_name = word(said, "name");
            settings.sync.auto = false;
        });
        device
    }

    fn clock(&self) -> seen::Clock {
        let now = Rc::clone(&self.now);
        Rc::new(move || now.get())
    }

    fn settings(&self, change: impl FnOnce(&mut neue_core::stored::generated::NeuePreferences)) {
        let mut app = self.app.borrow_mut();
        app.update_settings(change);
        prefs::save_neue_ui(app.library.as_deref().expect("a library"), app.settings()).expect("kept");
    }

    fn sync(&self) -> Value {
        let clock = self.clock();
        let who = Who {
            switched: true,
            name: &self.name,
            root: &self.root,
            version: "2.0.0",
            clock,
            books: &BookLock::default(),
        };
        let at = format!("folder:{}", self.place.display());
        match run_once(&FolderPlace::new(&self.place), &at, &who, self, None).0 {
            Ok(r) => json!({"problem": null, "counts": [r.sent, r.received, r.merged, r.conflicts, r.copies]}),
            Err(why) => json!({"problem": why.to_string()}),
        }
    }

    fn holds(&self) -> Value {
        let items = Items::new(self, &self.root, "2.0.0", self.clock(), &BookLock::default()).expect("read");
        let mut out = Map::new();
        for (path, item) in items.snapshot().expect("read") {
            let whole = ["decks/", "webs/", "prefs/"].iter().any(|top| path.starts_with(top));
            let said = if whole {
                String::from_utf8((item.bytes)().expect("there")).expect("words")
            } else {
                format!("#{}", item.hash)
            };
            out.insert(path, Value::String(said));
        }
        Value::Object(out)
    }

    /// What the window does of the backups while one is made or put back, for at most `most`. Whether it came to its end.
    fn waits_for_backups(app: &mut App, most: Duration) -> bool {
        let until = Instant::now() + most;
        loop {
            backups::follow(app);
            if backups::working(app).is_none() {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The last backup made by hand put back, to its end, or for `closes` and then the app is closed, whatever it has come to.
    fn restores(&self, closes: Option<u64>) -> Value {
        let mut app = self.app.borrow_mut();
        backups::reread(&mut app);
        let kept = app.held::<backups::Backups>().expect("backups").kept();
        let file = kept.iter().find(|entry| entry.manifest.reason == "By hand").expect("one").file.clone();
        let bytes = self.root.read(&format!("backups/{file}")).expect("read");
        backups::restore(&mut app, file, bytes);
        let ended = Self::waits_for_backups(&mut app, closes.map_or(Duration::from_mins(1), Duration::from_millis));
        assert!(ended || closes.is_some(), "it takes too long");
        // The settings go in by the library's own thread, and are waited for as `Host::asks_to_keep` does before the app closes.
        if closes.is_some() {
            backups::follow(&mut app);
            while backups::settling(&app)
                && app.library.as_ref().is_some_and(|library| library.settled_within(library.left()))
            {
                backups::follow(&mut app);
            }
        }
        json!({ "ended": ended })
    }

    fn does(&self, said: &Value) -> Value {
        let mut app = self.app.borrow_mut();
        let library = || app.library.as_deref().expect("a library");
        match word(said, "do").as_str() {
            "deck" => {
                let was = decks::by_id(library(), &word(said, "id")).expect("read");
                let cards = |key: &str| -> Option<Vec<CardId>> {
                    let one = |card: &Value| CardId(i32::try_from(card.as_i64().expect("a number")).expect("a card"));
                    Some(said.get(key)?.as_array().expect("cards").iter().map(one).collect())
                };
                let held = was.as_ref().map(|was| was.entry.deck.clone()).unwrap_or_default();
                let deck = Deck {
                    main: cards("cards").unwrap_or_default(),
                    extra: cards("extra").unwrap_or(held.extra),
                    side: cards("side").unwrap_or(held.side),
                };
                let (extended, notes) = was.map(|was| (was.extended, was.entry.notes)).unwrap_or_default();
                // Its groups and its siding plans, where they are what is changed.
                let extended = match said.get("extended") {
                    Some(given) => {
                        neue_core::json::parse_strict(&given.to_string()).expect("read").as_object().cloned()
                    }
                    None => extended,
                };
                let (id, name) = (word(said, "id"), word(said, "name"));
                decks::save(library(), &id, &name, &deck, extended.as_ref(), &notes, self.now.get()).expect("saved");
            }
            "dropdeck" => decks::delete(library(), &word(said, "id")).expect("deleted"),
            "web" => {
                let web = window::web_of(word(said, "text").as_bytes()).expect("a web");
                app.with(|webs: &mut Webs, app| webs.adopt(app, web));
            }
            "dropweb" => app.with(|webs: &mut Webs, app| webs.forget(app, &word(said, "id"))),
            "settings" => {
                drop(app);
                let next =
                    synced_prefs::apply(self.app.borrow().settings(), word(said, "text").as_bytes()).expect("read");
                self.settings(|settings| *settings = next);
            }
            "format" => {
                drop(app);
                let was = Window::here(self).expect("read").format;
                let was = neue_core::sync::sha256::hex(was.as_bytes());
                self.put(Came::Format(word(said, "text").into_bytes()), Some(&was)).expect("put");
            }
            "prep" => {
                let doc = documents::prep(Some(&word(said, "text")));
                assert!(doc.readable);
                app.with(|prep: &mut Prep, app| prep.commit(app, doc.value, false));
            }
            "sync" => {
                drop(app);
                return self.sync();
            }
            "holds" => {
                drop(app);
                return self.holds();
            }
            "reads" => {
                let folder = PathBuf::from(self.root.describe());
                let read = neue_store::files::read_all(&folder, &["secrets", "cli-run", "browser", "backups", "sync"]);
                let unread = read.kinds.iter().filter(|(_, tally)| tally.unread > 0);
                return unread
                    .map(|(kind, _)| ((*kind).to_string(), json!("does not read")))
                    .collect::<Map<_, _>>()
                    .into();
            }
            "askback" => {
                let kept = neue_store::start::kept(&self.root);
                neue_store::start::ask_back(&self.root, kept.last().expect("a kept copy")).expect("asked");
            }
            "backup" => {
                backups::back_up(&mut app);
                assert!(Self::waits_for_backups(&mut app, Duration::from_mins(1)), "it takes too long");
            }
            "restore" => {
                if said["name"].is_string() {
                    // For a power cut in a restore (`tools/rewrite/power-cut-batch.sh`).
                    let name = word(said, "name");
                    let bytes = self.root.read(&format!("backups/{name}")).expect("the backup");
                    backups::at_once(&mut app, by_now);
                    backups::restore(&mut app, name, bytes);
                    while backups::follow(&mut app) {}
                    let said = app.notes.said().map(|note| note.words().to_string());
                    return json!({ "said": said });
                }
                drop(app);
                return self.restores(said["after"].as_u64());
            }
            "close" => {}
            what => panic!("no such thing to do: {what}"),
        }
        json!({})
    }
}

/// The time a backup goes by, which its thread asks for.
fn by_now() -> i64 {
    NOW.load(Ordering::Relaxed)
}

fn word(said: &Value, key: &str) -> String {
    said[key].as_str().expect(key).to_string()
}

#[test]
fn a_device_does_as_it_is_told() {
    let Some(folder) = std::env::var_os("NEUE_FORTNIGHT").filter(|at| !at.is_empty()).map(PathBuf::from) else {
        return;
    };
    let now = Rc::new(Cell::new(0));
    let mut device: Option<Switched> = None;
    println!("@@{{}}");
    for line in std::io::stdin().lock().lines() {
        let said: Value = serde_json::from_str(&line.expect("a line")).expect("what to do");
        now.set(said["now"].as_i64().expect("a time"));
        NOW.store(now.get(), Ordering::Relaxed);
        // What cannot be done, as on a full disk, is said, as its twin says it; the device goes on.
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &device {
            None => {
                device = Some(Switched::open(&folder, &said, &now));
                json!({})
            }
            Some(device) => device.does(&said),
        }));
        let answer = done.unwrap_or_else(|why| {
            let words = why.downcast_ref::<String>().cloned();
            json!({ "fault": words.or_else(|| why.downcast_ref::<&str>().map(ToString::to_string)).unwrap_or_default() })
        });
        println!("@@{answer}");
        if said["do"] == "close" || said["after"].is_u64() {
            // With whatever is under way, as the app itself ends.
            std::process::exit(0);
        }
    }
}
