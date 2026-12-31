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
use quick::quick;

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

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

    /// The loop for so long. A turn that held the window is looked at again, five times at most: one that waits for the disk waits again,
    /// for that sleeps until the test wakes it.
    fn turns(&mut self, long: Duration) {
        let until = Instant::now() + long;
        let mut late = Vec::new();
        while Instant::now() < until || !late.is_empty() {
            let held = self.turn();
            if held < FRAME {
                late.clear();
            } else {
                late.push(held);
            }
            assert!(late.len() < 5, "the window stood still for {late:?}");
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

/// Nor is another name, or a group put on the deck: no card changed, and they would have gone with the window.
#[test]
fn a_name_and_a_group_given_meanwhile_are_still_owed() {
    let renamed: fn(&mut neue_pages::builder::BuilderState) = |deck| deck.name = "Given meanwhile".into();
    let grouped: fn(&mut neue_pages::builder::BuilderState) = |deck| deck.groups_on = !deck.groups_on;
    for (what, change) in [("a name", renamed), ("a group", grouped)] {
        let mut desk = Desk::new();
        let asleep = desk.falls_asleep();
        desk.adds(900_000_001);
        desk.asks_to_save();
        desk.turns(Duration::from_millis(100));
        assert!(library::being_saved(&desk.host.app), "{what}");
        change(&mut desk.host.app.builder);
        assert!(!library::being_saved(&desk.host.app), "{what}");
        drop(asleep);
        desk.until("the first is heard of", |host| host.app.saving.is_none());
        assert!(desk.host.app.builder.dirty, "{what} is not in it");
    }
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
    quick(FRAME, || {
        let mut desk = Desk::new();
        let mut took = Vec::new();
        let mut turns_to = |desk: &mut Desk, page: PageId| {
            let Host { shell, app, .. } = &mut desk.host;
            shell.go(app, page, None);
            desk.host.invalidate();
            took.push(desk.turn());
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
        took.into_iter().max().expect("three")
    });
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

/// Another program holds the library for good, and a write is under way as the close begins, or none is. What lies in files of its own is
/// kept before anybody waits, the deck beside the library too, and the end comes in time and names what was not taken.
#[test]
fn a_held_library_holds_up_nothing_else_at_the_close() {
    use neue_pages::prep::Prep;
    use neue_pages::webs::Webs;
    use neue_pages::world::Worlds;
    for under_way in [true, false] {
        let mut desk = Desk::new();
        desk.host.app.with(|w: &mut Worlds, app| {
            w.create(app, "Lamps", None, "user");
            w.write(app, "lamps.js", "print(1);", "user").expect("a file");
            w.open_in_editor(app, "lamps.js");
        });
        desk.settles();
        // As it comes, and not as long as the other tests here have it wait.
        desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_secs(5)).expect("set");
        let held = desk.falls_asleep();
        desk.host.app.update_settings(|s| s.scale = 1.25);
        desk.host.app.builder.prefs.search_effects = !desk.host.app.builder.prefs.search_effects;
        if under_way {
            desk.host.dispatch(Input::Tick);
            desk.turns(neue_host::KEEP_SETTINGS + Duration::from_millis(300));
            assert!(!desk.host.app.library.as_ref().expect("one").idle(), "it waits already");
        }
        desk.adds(900_000_001);
        desk.host.app.with(|prep: &mut Prep, app| prep.new_event(app));
        desk.host.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
        desk.host.app.with(|w: &mut Worlds, _| w.person_edited("print(2);".to_string()));
        let file = |desk: &mut Desk| {
            let worlds = desk.root.files("world").expect("listed");
            let at = worlds.iter().find(|file| file.ends_with("lamps.js")).expect("the file");
            String::from_utf8(desk.root.read(at).expect("read")).expect("words")
        };
        let copies = |desk: &Desk| desk.root.files("recovered").unwrap_or_default().len();
        let (last, root) = (desk.host.last.clone(), desk.root.clone());
        let looks = std::thread::Builder::new().spawn(move || {
            // The files, for as long as the library is waited for: what is said of the deck is asked before they are looked at.
            let until = Instant::now() + LONG;
            loop {
                let over = last.words().contains("not kept: the deck") || Instant::now() > until;
                let text = |at: &String| {
                    root.read(at).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default()
                };
                let edited = root.files("world").expect("listed").iter().any(|at| text(at) == "print(2);");
                let seen = (edited, root.files("recovered").unwrap_or_default().len());
                if over || seen == (true, 1) {
                    break (seen, over);
                }
                std::thread::yield_now();
            }
        });
        let earlier = under_way.then(|| b"Your unsaved deck was kept as Lake 1.ydkx in the recovered folder.".to_vec());
        if let Some(words) = &earlier {
            desk.root.create_dir("operator").expect("a folder");
            desk.root.write("operator/guard-restart.txt", words).expect("written");
        }
        let began = Instant::now();
        desk.host.keeps_slowly(Duration::from_millis(50));
        desk.host.keeps_first();
        desk.host.closing();
        let took = began.elapsed();
        assert_eq!(looks.expect("begun").join().expect("over"), ((true, 1), false), "while the library is waited for");
        assert!(took < Duration::from_secs(9), "{took:?}");
        assert_eq!(desk.host.last.words(), " \u{b7} not kept: the deck, the settings");
        assert_eq!((file(&mut desk).as_str(), copies(&desk)), ("print(2);", 1));
        // Let go of in time after all: it is in the library, and needs no copy.
        drop(held);
        desk.host.closing();
        assert_eq!((desk.host.last.words().as_str(), copies(&desk)), ("", 0));
        // What nobody has answered of an earlier copy waits as before.
        assert_eq!(desk.root.read("operator/guard-restart.txt").ok(), earlier);
    }
}

/// With Auto save off, a deck nobody saved is copied while the library is held, and once only.
#[test]
fn a_deck_nobody_saved_is_copied_once_behind_a_held_library() {
    let mut desk = Desk::new();
    desk.host.app.update_settings(|s| s.auto_save_on = false);
    desk.host.dispatch(Input::Tick);
    desk.settles();
    desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_secs(5)).expect("set");
    let held = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.keeps_slowly(Duration::from_millis(50));
    desk.host.keeps_first();
    desk.host.closing();
    assert_eq!(desk.root.files("recovered").expect("listed").len(), 1);
    assert_eq!(desk.host.last.words(), " \u{b7} not kept: the settings");
    drop(held);
}

/// A deck's first save lands and the one behind it is refused: it is the same deck still, and not a second one with the next save.
#[test]
fn a_first_save_that_landed_is_not_made_twice() {
    for away in [true, false] {
        // The first is to be under way before the second is asked for, which takes its place else: a slow computer is given longer.
        let landed =
            [200, 1_000, 5_000].map(Duration::from_millis).into_iter().any(|patience| lands_once(away, patience));
        assert!(landed, "the first was never begun: away {away}");
    }
}

/// Whether the second was refused, `patience` after the first was asked for; and what comes of the deck then.
fn lands_once(away: bool, patience: Duration) -> bool {
    let mut desk = Desk::new();
    desk.host.app.builder.prefs.auto_save = false;
    desk.host.app.builder.new_deck();
    let library = neue_store::open(&desk.root).expect("opened");
    let decks = || decks::all(&library).expect("read").len();
    let before = decks();
    library
        .execute_batch(
            "CREATE TRIGGER refuses BEFORE INSERT ON deckEntity WHEN EXISTS (SELECT 1 FROM deckEntity WHERE id = NEW.id) \
             BEGIN SELECT RAISE(ABORT, 'made up'); END",
        )
        .expect("made");
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    desk.turns(patience);
    desk.adds(900_000_002);
    if away {
        desk.asks_to_save();
        drop(asleep);
        desk.until("it is refused", |host| host.app.saving.is_none());
    } else {
        let wakes = asleep.wakes_in(Duration::from_millis(100));
        let refused = library::save_builder(&mut desk.host.app).is_err();
        wakes.join().expect("over");
        if !refused {
            return false;
        }
    }
    if !desk.host.app.builder.dirty {
        return false;
    }
    assert!(desk.host.app.builder.deck_id.is_some());
    library.execute_batch("DROP TRIGGER refuses").expect("gone");
    desk.asks_to_save();
    desk.until("it is saved", |host| !host.app.builder.dirty);
    assert_eq!(decks(), before + 1, "away: {away}");
    true
}

/// One that waited when the save before an update came, and was refused with it, is nowhere: it has no id to be opened by.
#[test]
fn a_first_save_refused_for_whoever_waits_leaves_no_id() {
    let mut desk = Desk::new();
    desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(50)).expect("set");
    desk.host.app.builder.new_deck();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    assert!(desk.host.app.builder.deck_id.is_some(), "it has one while it is on its way");
    library::save_builder(&mut desk.host.app).expect_err("refused");
    assert!(desk.host.app.builder.deck_id.is_none());
    drop(asleep);
}

/// A folder that takes no copy: the deck is nowhere, and the last line says so.
#[test]
fn a_copy_that_was_refused_is_named() {
    let mut desk = Desk::new();
    desk.host.app.builder.prefs.auto_save = false;
    std::fs::write(desk.root.file_path("recovered").expect("its path"), "in the way").expect("written");
    desk.adds(900_000_001);
    desk.host.closing();
    assert_eq!(desk.host.last.words(), " \u{b7} not kept: the copy of a deck nobody saved");
}

impl Desk {
    fn on_decks(&mut self) {
        let Host { shell, app, .. } = &mut self.host;
        shell.go(app, PageId::Decks, None);
        self.host.invalidate();
        self.settles();
    }

    fn listed(&mut self) -> Vec<String> {
        let all = self.host.app.held::<Library>().and_then(|l| l.decks().map(<[_]>::to_vec)).expect("the decks");
        all.into_iter().map(|d| d.entry.name).collect()
    }

    /// A deck copied, and one turn of the window's loop: how long that held the window.
    fn duplicates(&mut self) -> Duration {
        let began = Instant::now();
        library::duplicates(&mut self.host.app, "other");
        self.host.invalidate();
        self.turn();
        began.elapsed()
    }

    fn kept(&self) -> Vec<String> {
        let all = decks::all(&neue_store::open(&self.root).expect("opened")).expect("read");
        all.into_iter().map(|d| d.entry.name).collect()
    }
}

/// A copy stands among the decks at once, and is said to be made when it is; the close waits for it.
#[test]
fn a_duplicate_stands_at_once_and_is_said_when_it_is_kept() {
    for closes in [false, true] {
        quick(FRAME, || {
            let mut desk = Desk::new();
            desk.on_decks();
            let asleep = desk.falls_asleep();
            let took = desk.duplicates();
            desk.turns(Duration::from_millis(200));
            assert_eq!(desk.listed().iter().filter(|name| *name == "Other copy").count(), 1);
            assert!(!desk.says("Duplicated"), "not yet");
            if closes {
                let wakes = asleep.wakes_in(Duration::from_millis(200));
                desk.host.closing();
                wakes.join().expect("over");
            } else {
                drop(asleep);
                desk.until("it is made", |host| !library::copies_wait(&host.app));
                assert!(desk.says("Duplicated \u{201c}Other\u{201d}"));
                assert_eq!(desk.listed().len(), 3, "{:?}", desk.listed());
            }
            assert_eq!(desk.host.last.words(), "");
            assert_eq!(desk.kept().iter().filter(|name| *name == "Other copy").count(), 1);
            took
        });
    }
}

/// One of its files is refused, or the library is: its row goes again, and why is said.
#[test]
fn a_duplicate_that_was_refused_goes_again_and_says_why() {
    for file in [true, false] {
        quick(FRAME, || {
            let mut desk = Desk::new();
            desk.on_decks();
            desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(300)).expect("set");
            let asleep = if file {
                let versions = desk.root.file_path("deckversions").expect("its path");
                let _ = std::fs::remove_dir_all(&versions);
                std::fs::write(&versions, "in the way").expect("written");
                None
            } else {
                Some(desk.falls_asleep())
            };
            let took = desk.duplicates();
            desk.until("it is heard of", |host| !library::copies_wait(&host.app));
            assert!(desk.says("The deck was not duplicated: "), "file: {file}");
            drop(asleep);
            desk.settles();
            assert_eq!((desk.listed().len(), desk.kept().len()), (2, 2), "file: {file}");
            took
        });
    }
}

/// Deleted before it is heard of: it stays gone, and nobody is told that it was made.
#[test]
fn a_duplicate_deleted_at_once_is_gone() {
    quick(FRAME, || {
        let mut desk = Desk::new();
        desk.on_decks();
        let asleep = desk.falls_asleep();
        let took = desk.duplicates();
        let decks = desk.host.app.held::<Library>().and_then(|l| l.decks()).expect("the decks");
        let copy = decks.iter().find(|d| d.entry.name == "Other copy").expect("the copy").entry.id.clone();
        let wakes = asleep.wakes_in(Duration::from_millis(100));
        library::delete(&mut desk.host.app, &copy).expect("deleted");
        library::reread(&mut desk.host.app);
        wakes.join().expect("over");
        desk.settles();
        assert_eq!((desk.listed().len(), desk.kept().len()), (2, 2));
        assert!(!desk.says("Duplicated"));
        assert!(library::versions(&desk.root, &copy).is_empty());
        took
    });
}

/// A deck of many versions on a slow drive: the next is made of them all, and neither the deck nor the settings wait for that.
#[test]
fn a_version_holds_up_neither_the_deck_nor_the_settings() {
    let mut desk = Desk::new();
    desk.adds(900_000_001);
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.keeps_slowly(FRAME);
    let (goes, held) = std::sync::mpsc::channel::<()>();
    desk.adds(900_000_003);
    desk.host.app.update_settings(|s| s.scale = 1.1);
    let library = desk.host.app.library.as_mut().expect("one");
    // The rest is asked before it is begun.
    library.ask_each(|_| std::thread::sleep(Duration::from_millis(300)));
    library.ask_last(move |_| held.recv_timeout(LONG).expect("it goes on"));
    let last = desk.host.last.clone();
    let looks = std::thread::Builder::new()
        .spawn(move || {
            // All that is owed is kept while the version waits.
            let until = Instant::now() + LONG;
            let mut seen = false;
            while Instant::now() < until {
                let words = last.words();
                seen |= !words.is_empty();
                if seen && words.is_empty() {
                    break;
                }
                std::thread::yield_now();
            }
            let words = last.words();
            goes.send(()).expect("it waits");
            (seen, words)
        })
        .expect("begun");
    desk.host.keeps_first();
    assert_eq!(looks.join().expect("over"), (true, String::new()));
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
    let print = |v: &neue_core::deck::deck_versions::DeckVersion| v.main.len();
    let lengths: Vec<usize> = library::versions(&desk.root, &id).iter().map(print).collect();
    assert!(lengths.contains(&desk.host.app.builder.deck.main.len()), "and its version is made: {lengths:?}");
}

/// Once a close is known to be slow no version is waited for: it is given up, and the deck's others are as they were.
#[test]
fn a_slow_close_gives_up_the_version_it_is_at() {
    let mut desk = Desk::new();
    desk.adds(900_000_001);
    desk.host.keeps_first();
    let id = desk.host.app.builder.deck_id.clone().expect("its id");
    let before = library::versions(&desk.root, &id).len();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_003);
    assert!(desk.host.keeps_slowly(Duration::from_millis(50)));
    drop(asleep);
    desk.host.keeps_first();
    assert_eq!((library::versions(&desk.root, &id).len(), desk.host.last.words()), (before, String::new()));
    assert_eq!(desk.stored(&id), desk.host.app.builder.deck);
    // An app that goes on after all makes them as ever.
    desk.adds(900_000_004);
    desk.host.keeps_first();
    assert_eq!(library::versions(&desk.root, &id).len(), before + 1);
}

/// A deck's first save is refused, and the one asked behind it as well: it is in no library, and has no id.
#[test]
fn a_first_save_and_the_one_behind_it_refused_leave_no_id() {
    let mut desk = Desk::new();
    desk.host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(400)).expect("set");
    desk.host.app.builder.new_deck();
    let asleep = desk.falls_asleep();
    desk.adds(900_000_001);
    desk.asks_to_save();
    // The first is under way by then.
    desk.turns(Duration::from_millis(100));
    desk.adds(900_000_003);
    desk.asks_to_save();
    assert!(desk.host.app.builder.deck_id.is_some(), "it has one while they are on their way");
    desk.until("both are refused", |host| host.app.saving.is_none());
    assert!(desk.host.app.builder.deck_id.is_none() && desk.host.app.builder.dirty);
    drop(asleep);
}

/// The World's text is refused by the disk: the last line names it.
#[test]
fn a_world_s_text_that_was_refused_is_named() {
    use neue_pages::world::Worlds;
    let mut desk = Desk::new();
    desk.host.app.with(|w: &mut Worlds, app| {
        w.create(app, "Lamps", None, "user");
        w.write(app, "lamps.js", "print(1);", "user").expect("a file");
        w.open_in_editor(app, "lamps.js");
        w.person_edited("print(2);".to_string());
    });
    let worlds = desk.root.files("world").expect("listed");
    let at = worlds.iter().find(|file| file.ends_with("lamps.js")).expect("the file");
    let at = desk.root.file_path(at).expect("its path");
    std::fs::remove_file(&at).expect("gone");
    std::fs::create_dir(&at).expect("in the way");
    desk.host.closing();
    assert_eq!(desk.host.last.words(), " \u{b7} not kept: the World's editor");
}

/// So are its desktop and what one of its apps holds, however often the close asks after them, and both are written once the
/// disk takes them.
#[test]
fn a_world_s_desktop_and_an_app_s_state_that_were_refused_are_owed_still() {
    use neue_core::json::Element;
    use neue_core::world::apps::app_manifest::AppManifest;
    use neue_core::world::apps::ui_node::PRESS;
    use neue_core::world::desk::app_ref::AppRef;
    use neue_pages::world::Worlds;
    const COUNTER: &str = "function init() { return { n: 0 }; }
function view(s) { return ui.button({ id: 'add', label: String(s.n) }); }
function on(s, e) { s.n = s.n + 1; return s; }";
    let mut desk = Desk::new();
    let world = desk.host.app.with(|w: &mut Worlds, app| {
        w.create(app, "Lamps", None, "user");
        let own = AppManifest { name: "Counter".into(), kind: "tracker".into(), ..AppManifest::new("counter") };
        w.make_app(app, &own, COUNTER).expect("begun");
        w.open.as_ref().expect("a world").id.clone()
    });
    let until = |desk: &mut Desk, ok: fn(&Worlds) -> bool| {
        let end = Instant::now() + Duration::from_mins(1);
        while !desk.host.app.with(|w: &mut Worlds, app| {
            w.hear(app);
            ok(w)
        }) {
            assert!(Instant::now() < end, "the app answers");
            std::thread::sleep(Duration::from_millis(3));
        }
    };
    until(&mut desk, |w| w.apps.made.is_some());
    desk.host.app.with(|w: &mut Worlds, app| {
        w.desk.open(&AppRef::Made("counter".into()));
        w.app_host(app, "counter");
    });
    until(&mut desk, |w| w.apps.live("counter").is_some_and(|host| host.tree.is_some()));
    let files = ["desk.json", "apps/counter/state.json"].map(|at| format!("world/{world}/{at}"));
    let files = files.map(|at| desk.root.file_path(&at).expect("its path"));
    for at in &files {
        let _ = std::fs::remove_file(at);
        std::fs::create_dir_all(at).expect("in the way");
    }
    desk.host.app.with(|w: &mut Worlds, app| {
        w.desk.open(&AppRef::parse("terminal").expect("an app"));
        w.send_app(app, "counter", ("add", PRESS, Element::literal("true")), "user");
    });
    until(&mut desk, |w| w.apps.live("counter").is_some_and(|host| host.answered == 1 && host.idle()));
    for _ in 0..2 {
        desk.host.closing();
        assert_eq!(desk.host.last.words(), " \u{b7} not kept: the World's editor");
    }
    for at in &files {
        std::fs::remove_dir(at).expect("out of the way");
    }
    desk.host.closing();
    assert_eq!(desk.host.last.words(), "");
    let text = files.map(|at| std::fs::read_to_string(at).expect("written"));
    assert!(text[0].contains("counter") && text[1].contains("\"n\":1"), "{text:?}");
}
