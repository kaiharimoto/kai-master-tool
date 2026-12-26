//! A disk that waits, a drive asleep or one that takes its time (B1189): the window goes on, nothing is said to be saved before it
//! is, and whoever reads after a save finds it. The disk waits here as another program holds the library's file.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::{Input, Outcome};
use neue_pages::library::{self, Library};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use neue_store::{Database, decks, prefs};

const LONG: Duration = Duration::from_secs(20);
/// No frame of a window takes this long, on whatever machine: a disk is what does.
const FRAME: Duration = Duration::from_secs(2);

struct Desk {
    root: DataRoot,
    host: Host,
    _dir: tempfile::TempDir,
}

/// The library's file held, until it is let go of.
struct Asleep {
    _held: Database,
}

impl Asleep {
    fn wakes_in(self, long: Duration) -> std::thread::JoinHandle<()> {
        std::thread::Builder::new()
            .spawn(move || {
                std::thread::sleep(long);
                drop(self);
            })
            .expect("begun")
    }
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("one");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let other = Deck { main: vec![CardId(900_000_002); 3], ..Deck::default() };
        decks::save(&neue_store::open(&root).expect("one"), "other", "Other", &other, None, "", 1).expect("kept");
        let mut host =
            Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_: &str| {}));
        hold_still(&mut host.app, true);
        host.set_window(1600, 900, 1.0);
        host.app.library.as_deref().expect("one").busy_timeout(Duration::from_mins(5)).expect("set");
        host.lay_out().expect("a page");
        let mut desk = Desk { root, host, _dir: dir };
        desk.settles();
        desk
    }

    fn falls_asleep(&self) -> Asleep {
        let other = neue_store::open(&self.root).expect("opened");
        other.busy_timeout(LONG).expect("set");
        other.execute_batch("BEGIN EXCLUSIVE").expect("held");
        Asleep { _held: other }
    }

    /// The window's own loop, once: how long it was held by it.
    fn turn(&mut self) -> Duration {
        let began = Instant::now();
        self.host.tick();
        self.host.lay_out();
        began.elapsed()
    }

    fn turns(&mut self, long: Duration) {
        let until = Instant::now() + long;
        while Instant::now() < until {
            let held = self.turn();
            assert!(held < FRAME, "the window stood still for {held:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn until(&mut self, what: &str, is: impl Fn(&mut Host) -> bool) {
        let until = Instant::now() + LONG;
        while !is(&mut self.host) {
            assert!(Instant::now() < until, "never: {what}");
            self.turn();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn settles(&mut self) {
        self.turns(Duration::from_millis(600));
        self.host.app.library.as_ref().expect("one").settle();
        self.turn();
    }

    fn adds(&mut self, card: i32) {
        self.host.app.builder.deck.main.push(CardId(card));
        self.host.app.builder.dirty = true;
        self.host.edited(Outcome { edited: true, ..Outcome::default() });
    }

    fn asks_to_save(&mut self) {
        self.host.edited(Outcome { save: true, ..Outcome::default() });
    }

    fn stored(&self, id: &str) -> Deck {
        let library = neue_store::open(&self.root).expect("opened");
        decks::by_id(&library, id).expect("read").expect("there").entry.deck
    }

    fn says(&mut self, words: &str) -> bool {
        let laid = self.host.lay_out().expect("a page");
        laid.placed.readings().iter().any(|r| r.value.contains(words))
    }
}

/// Auto save and the person's own: the window goes on, both are written once and with the last card, and only then is it said.
#[test]
fn a_deck_is_saved_away_from_the_window_and_said_to_be_only_then() {
    let mut desk = Desk::new();
    let before = desk.host.app.builder.deck.main.len();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.turns(neue_host::AUTO_SAVE + Duration::from_millis(200));
    assert!(library::being_saved(&desk.host.app), "Auto save asked");
    desk.adds(900_000_003);
    desk.asks_to_save();
    desk.adds(900_000_004);
    desk.asks_to_save();
    desk.turns(Duration::from_millis(300));
    assert!(desk.host.app.builder.dirty && !desk.says("Saved \"deck\""), "nothing is saved yet");
    drop(asleep);
    desk.until("it is saved", |host| !host.app.builder.dirty);
    assert!(desk.says("Saved \"deck\""));
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
    assert_eq!(desk.stored(&id).main.len(), before + 3);
    // The one that waited behind the first was never written: the last had all of it.
    let kept = library::versions(&desk.root, &id);
    let lengths: Vec<usize> = kept.iter().map(|v| v.main.len()).collect();
    assert!(!lengths.contains(&(before + 2)), "{lengths:?}");
}

/// What is done while a save is on its way is not said to be saved with it, and is saved after.
#[test]
fn an_edit_made_meanwhile_is_still_owed() {
    let mut desk = Desk::new();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    desk.turns(Duration::from_millis(100));
    desk.adds(900_000_003);
    drop(asleep);
    desk.until("the first is heard of", |host| host.app.saving.is_none());
    assert!(desk.host.app.builder.dirty, "the second card is not in it");
    desk.until("Auto save comes to it", |host| !host.app.builder.dirty);
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
}

/// Sync, a backup, Export: whoever reads the library straight after a save finds it, however long the disk takes.
#[test]
fn whoever_reads_after_a_save_finds_it() {
    let mut desk = Desk::new();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    let wakes = asleep.wakes_in(Duration::from_millis(300));
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    let read = decks::by_id(desk.host.app.library.as_deref().expect("one"), &id).expect("read").expect("there");
    assert_eq!(read.entry.deck, desk.host.app.builder.deck);
    wakes.join().expect("over");
}

#[test]
fn a_deck_opened_meanwhile_never_gets_the_others_cards() {
    let mut desk = Desk::new();
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    let first = desk.host.app.builder.deck.clone();
    let wakes = asleep.wakes_in(Duration::from_millis(300));
    library::open_kept(&mut desk.host.app, "other");
    wakes.join().expect("over");
    desk.settles();
    assert_eq!(desk.host.app.builder.deck_id.as_deref(), Some("other"));
    assert_eq!(desk.host.app.builder.deck.main, [CardId(900_000_002); 3]);
    assert!(!desk.host.app.builder.dirty);
    assert_eq!((desk.stored(&id), desk.stored("other").main.len()), (first, 3));
}

/// One never saved has an id from the moment it is, and none where it could not be.
#[test]
fn a_new_deck_that_could_not_be_saved_has_no_id() {
    let mut desk = Desk::new();
    desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(50)).expect("set");
    desk.host.app.builder.new_deck();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    desk.until("it is refused", |host| host.app.saving.is_none());
    assert!(desk.host.app.builder.deck_id.is_none() && desk.host.app.builder.dirty);
    assert!(desk.says("not saved"));
    drop(asleep);
    desk.asks_to_save();
    desk.until("it is saved", |host| !host.app.builder.dirty);
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
}

#[test]
fn settings_are_kept_away_from_the_window_and_the_last_of_them() {
    let mut desk = Desk::new();
    let asleep = desk.falls_asleep();
    for scale in [1.1, 1.25] {
        desk.host.app.update_settings(|s| s.scale = scale);
        desk.host.dispatch(Input::Tick);
        desk.turns(neue_host::KEEP_SETTINGS + Duration::from_millis(100));
    }
    // Asked for by whoever is about to say that they are kept: that one waits.
    let wakes = asleep.wakes_in(Duration::from_millis(200));
    desk.host.keep_settings();
    wakes.join().expect("over");
    let kept = prefs::neue_ui(&neue_store::open(&desk.root).expect("opened")).expect("read").value;
    assert_eq!(kept.scale.to_string(), "1.25");
}

/// The Decks page opens on what is known, and shows what the disk had once it says so.
#[test]
fn decks_opens_at_once_and_reads_when_it_can() {
    let mut desk = Desk::new();
    let turns_to = |desk: &mut Desk, page: PageId| {
        let Host { shell, app, .. } = &mut desk.host;
        shell.go(app, page, None);
        desk.host.invalidate();
        assert!(desk.turn() < FRAME, "to {page:?}");
    };
    let shown = |host: &mut Host| host.app.held::<Library>().and_then(|l| l.decks().map(<[_]>::len));
    let asleep = desk.falls_asleep();
    turns_to(&mut desk, PageId::Decks);
    desk.turns(Duration::from_millis(200));
    assert_eq!(shown(&mut desk.host), None, "nobody is told that there are none");
    drop(asleep);
    desk.until("both decks", |host| shown(host) == Some(2));
    turns_to(&mut desk, PageId::Builder);
    desk.settles();
    let extra = neue_store::open(&desk.root).expect("opened");
    decks::save(&extra, "third", "Third", &Deck::default(), None, "", 2).expect("kept");
    drop(extra);
    let asleep = desk.falls_asleep();
    turns_to(&mut desk, PageId::Decks);
    assert_eq!(shown(&mut desk.host), Some(2), "what was read before stands");
    drop(asleep);
    desk.until("the third", |host| shown(host) == Some(3));
}

/// B1181. The close waits for the drive, and whoever looks on meanwhile can say what it still has to write.
#[test]
fn a_close_waits_for_the_disk_and_says_what_it_owes() {
    let mut desk = Desk::new();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.host.app.update_settings(|s| s.scale = 1.25);
    let last = desk.host.last.clone();
    let looks = std::thread::Builder::new()
        .spawn(move || {
            let until = Instant::now() + LONG;
            while last.words().is_empty() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let owed = last.words();
            drop(asleep);
            owed
        })
        .expect("begun");
    desk.host.closing();
    assert_eq!(looks.join().expect("over"), " \u{b7} not kept in time: the deck, the settings");
    assert_eq!(desk.host.last.words(), "", "it woke, and all of it is there");
    let library = neue_store::open(&desk.root).expect("opened");
    assert_eq!(prefs::neue_ui(&library).expect("read").value.scale.to_string(), "1.25");
}

/// B576. What another program keeps from being written is named, and holds up nothing that comes after it.
#[test]
fn a_close_names_what_was_refused_and_goes_on() {
    let mut desk = Desk::new();
    desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(20)).expect("set");
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.host.closing();
    assert_eq!(desk.host.last.words(), " \u{b7} not kept: the deck");
    drop(asleep);
    desk.host.closing();
    assert_eq!(desk.host.last.words(), "");
}

/// A save the person asked for, with Auto save off, is waited for as the app closes; what was not asked for is not written.
#[test]
fn a_save_asked_for_before_the_close_is_waited_for() {
    let mut desk = Desk::new();
    desk.host.app.builder.prefs.auto_save = false;
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    let asked = desk.host.app.builder.deck.clone();
    let wakes = asleep.wakes_in(Duration::from_millis(300));
    desk.host.closing();
    wakes.join().expect("over");
    assert_eq!(desk.host.last.words(), "");
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), asked);
}

/// What is asked of a slow drive as the app closes is asked at once, and the window can say that it waits.
#[test]
fn a_close_that_takes_its_time_says_so() {
    let mut desk = Desk::new();
    assert!(!desk.host.keeps_slowly(FRAME) && !desk.says(neue_host::last::SLOW));
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    assert!(desk.host.keeps_slowly(Duration::from_millis(50)));
    assert!(desk.says(neue_host::last::SLOW), "drawn with no word from the drive");
    let wakes = asleep.wakes_in(Duration::from_millis(200));
    desk.host.keeps_first();
    wakes.join().expect("over");
    assert_eq!(desk.host.last.words(), "");
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
}

/// Each of the other things that wait is named where its file is refused: a folder stands in the place of each here.
#[test]
fn what_a_page_could_not_write_is_named_too() {
    let mut desk = Desk::new();
    desk.host.app.with(|_: &mut neue_pages::ai::AiState, _| ());
    let connection =
        r#"{"id":"m","provider":"custom","label":"Made up","model":"made-up","baseUrl":"http://127.0.0.1:9/v1"}"#;
    let connection = neue_core::kotlinx::constant(connection);
    desk.host.app.update_settings(|s| {
        s.ai.connections = vec![connection];
        s.ai.active = Some("m".into());
        s.ai.enabled = true;
    });
    neue_pages::ai::hands::set_open(&mut desk.host.app, true);
    neue_pages::ai::hands::drafts(&mut desk.host.app, "half a question");
    std::fs::create_dir_all(desk.root.file_path("ai").expect("its path")).expect("made");
    std::fs::write(desk.root.file_path("ai/run").expect("its path"), "in the way").expect("written");
    desk.host.closing();
    assert_eq!(desk.host.last.words(), " \u{b7} not kept: the words typed to Ai");
}
