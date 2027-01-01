//! B1601: a data folder on a share while the app is open: the line to it is cut and comes back, with nobody there or while something is
//! owed, and another computer was there meanwhile or has it still. The share is a made-up one.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_core::files::open_there::OpenThere;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_host::share::Every;
use neue_host::{Host, Leaves, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Input, Outcome};
use neue_profile::{DataRoot, line};
use neue_store::start;

const VERSION: &str = "2.0.0";
/// A beat that never comes by itself, where a test wants to see what comes without one.
const NEVER: Duration = Duration::from_hours(1);
const SOON: Duration = Duration::from_millis(20);

/// As the opening writes it.
fn mine() -> OpenThere {
    OpenThere { id: "here1234".into(), name: "Here".into(), run: "r1".into(), opened: 1, renewed: 1, closed: false }
}

struct Desk {
    dir: tempfile::TempDir,
    root: DataRoot,
    host: Host,
    said: Rc<RefCell<Vec<String>>>,
}

fn deck(cards: usize) -> Deck {
    Deck { main: vec![CardId(900_000_001); cards], ..Deck::default() }
}

fn opened(root: &DataRoot) -> (Host, Rc<RefCell<Vec<String>>>) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&said);
    let say = Box::new(move |words: &str| heard.borrow_mut().push(words.to_string()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, say);
    host.app.version = VERSION.into();
    host.set_window(1600, 900, 1.0);
    (host, said)
}

impl Desk {
    fn new(every: Every) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let data = dir.path().join("data");
        fs::create_dir_all(data.join("backups")).expect("made");
        fs::write(data.join("backups/last-version.txt"), "1.3.9").expect("written");
        let root = DataRoot::open_shared_at(&data).expect("a share");
        let hold = root.hold(Duration::ZERO).expect("locked").expect("free");
        let library = neue_store::open(&root).expect("a library");
        neue_store::decks::save(&library, "made-up", "Made up", &deck(40), None, "", 1).expect("saved");
        drop(library);
        start::begin(&root, VERSION).expect("the first start");
        root.write("backups/last-version.txt", VERSION.as_bytes()).expect("written");
        neue_store::share::opens(&root, &mine(), &[]).expect("said there");
        let (mut host, said) = opened(&root);
        host.sits_on_a_share(hold, mine(), every).expect("looked after");
        Desk { dir, root, host, said }
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    /// The window turns until `done`.
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < end, "{what}: {:?}", self.said.borrow());
            self.host.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn heard(&self, words: &str) -> bool {
        self.said.borrow().iter().any(|said| said.contains(words))
    }

    fn changes(&mut self) {
        self.host.app.builder.deck.main.push(CardId(900_000_001));
        self.host.app.builder.dirty = true;
        self.host.edited(Outcome { edited: true, ..Outcome::default() });
        self.host.save();
    }

    /// Another computer opens the folder, does this, and closes it.
    fn another(&self, does: impl FnOnce(&DataRoot)) {
        does(&DataRoot::open_taken_at(&self.data()).expect("the folder"));
    }

    /// The decks that stand, by their names and how many cards each has.
    fn decks(&self) -> Vec<(String, usize)> {
        let library = neue_store::open(&DataRoot::open_taken_at(&self.data()).expect("there")).expect("a library");
        let all = neue_store::decks::all(&library).expect("read");
        let mut all: Vec<_> = all.into_iter().map(|d| (d.entry.name, d.entry.deck.main.len())).collect();
        all.sort();
        all
    }
}

/// With nobody there: the beat finds the line cut, and the folder is held again before anybody asks for it.
#[test]
fn a_cut_is_found_and_mended_with_nobody_there() {
    let mut desk = Desk::new(Every { beat: SOON, back: SOON });
    desk.root.share_goes(true);
    desk.until("the cut", |desk| desk.root.line_is_cut());
    std::thread::sleep(SOON * 5);
    assert!(desk.root.line_is_cut(), "not before the share is back");
    desk.root.share_goes(false);
    desk.until("the way back", |desk| desk.heard("back as it was"));
    desk.root.write("a.json", b"a").expect("what began before the cut goes on");
    assert!(desk.host.leaves.is_none());
}

/// What was changed while it was cut is owed, and written once it is back: a save that fails has the thread look at once.
#[test]
fn what_is_owed_is_written_once_the_share_is_back() {
    let mut desk = Desk::new(Every { beat: NEVER, back: SOON });
    let cards = desk.host.app.builder.deck.main.len();
    desk.root.share_goes(true);
    desk.changes();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    assert!(desk.host.app.builder.dirty, "it is owed");
    desk.root.share_goes(false);
    desk.until("the save", |desk| !desk.host.app.builder.dirty);
    desk.host.keep_settings();
    assert!(desk.decks().iter().any(|(_, held)| *held == cards + 1), "{:?}", desk.decks());
    assert!(desk.host.leaves.is_none());
}

/// Another computer wrote to the library: its deck stands, the open one is kept beside it, and Neue opens again and says why.
#[test]
fn another_computers_work_stands_and_neue_opens_again() {
    for kotlin in [false, true] {
        let mut desk = Desk::new(Every { beat: NEVER, back: SOON });
        let before = desk.root.clone();
        desk.root.share_goes(true);
        desk.changes();
        desk.another(|root| {
            if kotlin {
                root.write("backups/last-version.txt", b"1.3.9").expect("written");
            } else {
                let library = neue_store::open(root).expect("a library");
                neue_store::decks::save(&library, "made-up", "Made up", &deck(51), None, "", 2).expect("saved");
            }
        });
        desk.root.share_goes(false);
        desk.until("the way back", |desk| desk.host.leaves.is_some());
        assert_eq!(desk.host.leaves, Some(Leaves::Again));
        assert!(before.write("a.json", b"old").is_err(), "what ran before the cut writes no more");
        desk.host.app.folder.as_ref().expect("the folder").write("a.json", b"new").expect("the window does");
        let decks = desk.decks();
        assert!(decks.contains(&("Made up".into(), if kotlin { 40 } else { 51 })), "{decks:?}");
        assert!(decks.iter().any(|(name, _)| name.contains("from this window")), "{decks:?}");
        let word = fs::read_to_string(desk.data().join("operator/guard-restart.txt")).expect("left for the next start");
        assert!(word.contains("somewhere else meanwhile") && word.contains("opened again"), "{word}");
    }
}

/// Critic A's: what ran before the cut and tries without rest lays nothing over the other app's work, not even in the moment between the
/// folder held anew and the look at who was there.
#[test]
fn what_ran_before_the_cut_finds_no_moment_to_write_in() {
    for _ in 0..10 {
        let mut desk = Desk::new(Every { beat: NEVER, back: SOON });
        desk.root.write("a.json", b"before").expect("written");
        let (old, over) = (desk.root.clone(), Arc::new(AtomicBool::new(false)));
        desk.root.share_goes(true);
        desk.changes();
        let (tries, ends) = (old.clone(), Arc::clone(&over));
        let at_work = std::thread::spawn(move || {
            let mut wrote = 0;
            while !ends.load(Ordering::SeqCst) {
                wrote += u32::from(tries.write("a.json", b"old").is_ok());
            }
            wrote
        });
        desk.another(|root| {
            root.write("a.json", b"anothers").expect("written");
            root.write("backups/last-version.txt", b"1.3.9").expect("written");
        });
        desk.root.share_goes(false);
        desk.until("the way back", |desk| desk.host.leaves.is_some());
        over.store(true, Ordering::SeqCst);
        assert_eq!(at_work.join().expect("it ended"), 0);
        assert_eq!(old.read("a.json").expect("read"), b"anothers");
    }
}

/// Cut once more before the window has gone: nobody is found then, and who was shut out before stays so.
#[test]
fn a_second_cut_lets_nobody_in_whom_the_first_shut_out() {
    let mut desk = Desk::new(Every { beat: SOON, back: SOON });
    let old = desk.root.clone();
    desk.root.share_goes(true);
    desk.until("the cut", |desk| desk.root.line_is_cut());
    desk.another(|root| root.write("backups/last-version.txt", b"1.3.9").expect("written"));
    desk.root.share_goes(false);
    desk.until("the way back", |desk| desk.host.leaves.is_some());
    let now = desk.host.app.folder.clone().expect("the folder");
    now.share_goes(true);
    desk.until("the second cut", |_| now.line_is_cut());
    now.share_goes(false);
    desk.until("the second way back", |desk| desk.heard("back as it was"));
    now.write("a.json", b"new").expect("the window goes on");
    assert!(old.write("a.json", b"old").is_err());
}

/// A computer that opened and closed the folder and changed no deck was there all the same: a file of Ai's may be another.
#[test]
fn another_that_changed_no_deck_was_there_too() {
    let mut desk = Desk::new(Every { beat: NEVER, back: SOON });
    desk.root.share_goes(true);
    desk.changes();
    fs::create_dir_all(desk.data().join(line::OPEN)).expect("made");
    fs::write(desk.data().join(line::OPEN).join("desk.json"), "closed").expect("written");
    desk.root.share_goes(false);
    desk.until("the way back", |desk| desk.host.leaves.is_some());
}

/// A laptop that wakes while another has the folder: nothing is written, that is said once, and it goes on once the other has closed.
#[test]
fn while_another_has_the_folder_nothing_is_written_and_that_is_said_once() {
    let mut desk = Desk::new(Every { beat: NEVER, back: SOON });
    desk.root.share_goes(true);
    desk.changes();
    desk.root.share_is_anothers(true);
    desk.root.share_goes(false);
    desk.until("the word", |desk| desk.heard("another computer has the folder"));
    std::thread::sleep(SOON * 5);
    desk.host.tick();
    let times = desk.said.borrow().iter().filter(|said| said.contains("another computer has the folder")).count();
    assert_eq!(times, 1);
    assert!(desk.root.write("a.json", b"a").is_err() && desk.host.leaves.is_none());
    assert!(desk.host.app.notes.said().expect("said").words().contains("open on another computer"));
    desk.root.share_is_anothers(false);
    desk.until("the way back", |desk| desk.heard("back as it was"));
}

/// The window let go, its thread ends, and with it the hold.
#[test]
fn the_folder_is_let_go_with_the_window() {
    let desk = Desk::new(Every { beat: SOON, back: SOON });
    let root = desk.root.clone();
    drop(desk.host);
    let end = Instant::now() + Duration::from_secs(10);
    while root.write("a.json", b"a").is_ok() {
        assert!(Instant::now() < end, "it is held still");
        std::thread::sleep(SOON);
    }
}

/// While it is open the folder says so at each beat, a way back begins a new opening, and a close is said.
#[test]
fn the_folder_says_that_it_is_open_here() {
    let mut desk = Desk::new(Every { beat: SOON, back: SOON });
    let says = |desk: &Desk| {
        let file = desk.data().join(line::OPEN).join("here1234.json");
        // It is renewed while this reads.
        (0..100).find_map(|_| OpenThere::read(&fs::read_to_string(&file).ok()?)).expect("there")
    };
    let open = |one: &OpenThere| !one.closed && one.opened == 1;
    desk.until("the first beat", |desk| says(desk).renewed > 1);
    let before = says(&desk);
    assert!(open(&before), "{before:?}");
    desk.until("the next", |desk| says(desk).renewed > before.renewed);
    desk.root.share_goes(true);
    desk.until("the cut", |desk| desk.root.line_is_cut());
    let cut = says(&desk);
    std::thread::sleep(SOON * 3);
    assert_eq!(says(&desk), cut, "nothing is written while it is cut");
    desk.root.share_goes(false);
    desk.until("the way back", |desk| desk.heard("back as it was"));
    let back = says(&desk);
    assert!(back.opened >= cut.renewed && back.run == "r1", "{back:?}");
    desk.host.leaves_the_share();
    let closed = says(&desk);
    assert!(closed.closed && closed.opened == back.opened, "{closed:?}");
    std::thread::sleep(SOON * 3);
    assert_eq!(says(&desk), closed, "and it says nothing after that");
}
