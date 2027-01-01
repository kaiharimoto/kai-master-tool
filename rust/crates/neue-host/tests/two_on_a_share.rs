//! Two computers with one data folder on a share (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`): each is a program of its own that opens
//! the folder as the app does, keeps a deck in it, and lives through a cut. The start, the beat, the way back and the library are the app's;
//! only the window is not there, and what a person would say is given beforehand.
//!
//! `tools/rewrite/two-on-a-share.py` makes the share and cuts the line, runs [`a_part`] in as many programs as it needs, and holds what they say.

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::files::open_there::Here;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_host::share::EVERY;
use neue_host::share_opens::{self, No, Opener};
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Input, Outcome};
use neue_profile::{DataRoot, line, lock};
use neue_store::adopt::Stops;
use neue_store::watch::Watch;
use neue_store::{share, start};

const VERSION: &str = "2.0.0";
/// What is done: `opens`, `decks`, `seeds` or `listed <name>`.
const PART: &str = "NEUE_TRIAL_PART";
/// Where the folder is, as this computer has it.
const AT: &str = "NEUE_TRIAL_AT";
/// What this computer is called.
const NAME: &str = "NEUE_TRIAL_NAME";
/// What its person answers: `yes` or `no`.
const ANSWER: &str = "NEUE_TRIAL_ANSWER";
/// How long the lock is waited for, in seconds.
const WAITS: &str = "NEUE_TRIAL_WAITS";

/// A fault put in on purpose: `early` says that a deck is saved before it is, `over` writes the library as this computer had it over what
/// another did meanwhile.
const PLANTED: &str = "NEUE_TRIAL_PLANTED";

fn say(words: &str) {
    println!("share: {}", words.replace('\n', " "));
    let _ = io::stdout().flush();
}

fn told(what: &str) -> String {
    std::env::var(what).unwrap_or_else(|_| panic!("{what} says nothing"))
}

fn folder() -> DataRoot {
    DataRoot::open_trials_at(&PathBuf::from(std::env::var_os(AT).expect("a folder"))).expect("the trial's folder")
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock");
    i64::try_from(since.as_millis()).expect("a time")
}

fn cards(many: usize) -> Deck {
    Deck { main: vec![CardId(900_000_001); many], ..Deck::default() }
}

/// The person at this computer.
struct Person;

impl share_opens::Desk for Person {
    fn waits<T: Send + 'static>(
        &mut self,
        says: [String; 3],
        does: impl FnOnce(&Watch) -> Result<T, Stops> + Clone + Send + 'static,
    ) -> Result<T, Stops> {
        say(&format!("window {}", says[0]));
        does(&Watch::default())
    }

    fn asks(&mut self, title: &str, words: &str) -> bool {
        say(&format!("asked {title} {words}"));
        told(ANSWER) == "yes"
    }

    fn word(&mut self) -> Result<String, String> {
        use std::hash::{BuildHasher, RandomState};
        Ok(format!("{:016x}", RandomState::new().hash_one(std::process::id())))
    }

    fn here(&self) -> Here {
        Here { now: now(), ahead: 0 }
    }
}

/// The folder with a deck in it, as an app before this left it.
fn seeds() {
    let root = folder();
    let _hold = root.hold(Duration::ZERO).expect("it can be locked").expect("nobody has it");
    root.create_dir("backups").expect("made");
    root.write("backups/last-version.txt", b"1.3.9").expect("written");
    let library = neue_store::open(&root).expect("a library");
    neue_store::decks::save(&library, "made-up", "Made up", &cards(40), None, "", 1).expect("saved");
    drop(library);
    start::begin(&root, VERSION).expect("the first start");
    root.write("backups/last-version.txt", VERSION.as_bytes()).expect("written");
    say("seeded");
}

/// The decks that stand, by how many cards each has.
fn decks() {
    let root = folder();
    let _hold = root.hold(lock::WAIT).expect("it can be locked").expect("nobody has it");
    let library = neue_store::open(&root).expect("a library");
    let sound: String = library.query_row("PRAGMA integrity_check", [], |row| row.get(0)).expect("asked");
    assert_eq!(sound, "ok");
    let mut all: Vec<usize> =
        neue_store::decks::all(&library).expect("read").into_iter().map(|d| d.entry.deck.main.len()).collect();
    all.sort_unstable();
    let recovered = root.files("recovered").unwrap_or_default().len();
    let all: Vec<String> = all.iter().map(ToString::to_string).collect();
    say(&format!("decks {} beside {recovered}", all.join(" ")));
}

/// How long it takes until this computer sees a file called `name` in `open/`: by its listing, and by asking for it by its name.
fn listed(name: &str) {
    let root = folder();
    // The listing is known to this computer before there is such a file.
    let lists = || root.files(line::OPEN).is_ok_and(|all| all.iter().any(|one| one.ends_with(name)));
    assert!(!lists(), "it is there already");
    say("looks");
    let (since, mut by_name, mut by_list) = (Instant::now(), None, None);
    while by_name.is_none() || by_list.is_none() {
        assert!(since.elapsed() < Duration::from_mins(1), "by its name {by_name:?}, by the listing {by_list:?}");
        if by_list.is_none() && lists() {
            by_list = Some(since.elapsed().as_millis());
        }
        if by_name.is_none() && root.read(&format!("{}/{name}", line::OPEN)).is_ok() {
            by_name = Some(since.elapsed().as_millis());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    say(&format!("seen by its name {} by the listing {}", by_name.unwrap_or_default(), by_list.unwrap_or_default()));
}

/// The app on the folder, until it is told to close or opens again by itself.
struct Opened {
    root: DataRoot,
    host: Host,
    asked: Receiver<String>,
    /// How many cards the deck had as it was last said to be saved.
    saved: usize,
    /// One more card after each save.
    goes_on: bool,
    /// The library as it was opened, for the fault `over`.
    before: Vec<u8>,
}

impl Opened {
    fn new() -> Option<Self> {
        let root = folder();
        let wait = Duration::from_secs(told(WAITS).parse().expect("seconds"));
        let Ok(found) = root.hold(wait) else {
            say("no lock");
            return None;
        };
        let Some(hold) = found else {
            say(&format!("taken {}", share_opens::taken(&root, share_opens::Desk::here(&Person))));
            return None;
        };
        let name = told(NAME);
        let by = Opener { version: VERSION, device: &name, by_itself: false, every: share::every() };
        let mine = match share_opens::opens(&root, by, &mut Person) {
            Ok(mine) => mine,
            Err(No::Known) => {
                say("not opened");
                return None;
            }
            Err(No::Said(why)) => {
                say(&format!("told {why}"));
                return None;
            }
            Err(No::Library(why)) => panic!("{why}"),
        };
        start::begin(&root, VERSION).expect("a start");
        let heard = Box::new(|words: &str| say(&format!("log {words}")));
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, heard);
        host.app.version = VERSION.into();
        host.set_window(1600, 900, 1.0);
        host.sits_on_a_share(hold, mine, EVERY).expect("looked after");
        let (to, asked) = channel();
        std::thread::spawn(move || {
            for line in io::stdin().lines().map_while(Result::ok) {
                let _ = to.send(line);
            }
        });
        let saved = host.app.builder.deck.main.len();
        say(&format!("open {saved}"));
        let before = root.read(neue_store::check::DATABASE).expect("the library");
        Some(Opened { root, host, asked, saved, goes_on: false, before })
    }

    fn changes(&mut self, many: usize) {
        self.host.app.builder.deck = cards(many);
        self.host.app.builder.dirty = true;
        self.host.edited(Outcome { edited: true, ..Outcome::default() });
        self.host.save();
    }

    fn does(&mut self, asked: &str) -> bool {
        match asked.split_once(' ').unwrap_or((asked, "")) {
            ("deck", many) => self.changes(many.parse().expect("how many")),
            ("goes-on", _) => self.goes_on = true,
            ("stays", _) => self.goes_on = false,
            // A line that is cut where there is no share to cut: the system lets a lock go with any handle of this program's on its file.
            ("cut", _) => {
                self.root.share_goes(true);
                drop(std::fs::File::open(self.root.file_path(lock::KOTLINS).expect("its place")));
            }
            ("mended", _) => self.root.share_goes(false),
            ("how", _) => {
                let owes = if self.host.app.builder.dirty { "owes" } else { "owes nothing" };
                let line = if self.root.line_is_cut() { "cut" } else { "stands" };
                say(&format!("so {owes} line {line} deck {}", self.host.app.builder.deck.main.len()));
            }
            ("close", _) => return false,
            (what, _) => panic!("nothing is called {what}"),
        }
        true
    }

    fn goes(mut self) {
        loop {
            match self.asked.try_recv() {
                Ok(asked) => {
                    if !self.does(&asked) {
                        break;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => break,
            }
            self.host.dispatch(Input::Tick);
            self.host.tick();
            if self.host.leaves.is_some() {
                if told(PLANTED) == "over" {
                    std::fs::write(self.root.file_path(neue_store::check::DATABASE).expect("its place"), &self.before)
                        .expect("over it");
                }
                say("again");
                break;
            }
            let many = self.host.app.builder.deck.main.len();
            if (!self.host.app.builder.dirty || told(PLANTED) == "early") && many != self.saved {
                self.saved = many;
                say(&format!("saved {many}"));
            }
            if self.goes_on && (!self.host.app.builder.dirty || told(PLANTED) == "early") {
                self.changes(self.saved % 2_000 + 1);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.host.closing();
        self.host.leaves_the_share();
        say("closed");
    }
}

#[test]
#[ignore = "tools/rewrite/two-on-a-share.py asks for it"]
fn a_part() {
    let part = told(PART);
    match part.split_once(' ').unwrap_or((&part, "")) {
        ("seeds", _) => seeds(),
        ("decks", _) => decks(),
        ("listed", name) => listed(name),
        ("opens", _) => {
            if let Some(opened) = Opened::new() {
                opened.goes();
            }
        }
        (part, _) => panic!("no part is called {part}"),
    }
}
