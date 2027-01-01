//! The data folder on a drive that goes away while the app is open, and comes back: what was changed meanwhile is written then,
//! and nothing is made where the drive was.
#![cfg(unix)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use neue_core::duel::action::DuelAction;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::NeueTheme;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Input, Outcome};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::prep::Prep;
use neue_pages::shell::{Note, PageId};
use neue_profile::DataRoot;
use neue_store::start::{self, Began};

struct Desk {
    dir: tempfile::TempDir,
    host: Host,
    said: Rc<RefCell<Vec<String>>>,
}

fn opened(data: &Path) -> (Host, Rc<RefCell<Vec<String>>>) {
    opened_as(&DataRoot::open_at(data).expect("a data folder"))
}

fn opened_as(root: &DataRoot) -> (Host, Rc<RefCell<Vec<String>>>) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&said);
    let say = Box::new(move |words: &str| heard.borrow_mut().push(words.to_string()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, say);
    host.app.version = "2.0.0".into();
    host.set_window(1600, 900, 1.0);
    (host, said)
}

/// Every file of `from` made again in `to`: a drive that comes back is another file system, and its files are other files.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("read") {
        let (at, name) = entry.map(|e| (e.path(), e.file_name())).expect("a file");
        if at.is_dir() {
            copy(&at, &to.join(name));
        } else {
            fs::copy(&at, to.join(name)).expect("copied");
        }
    }
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let data = dir.path().join("drive/data");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        fs::create_dir(dir.path().join("drive")).expect("a drive");
        seed::seed(&DataRoot::open_at(&data).expect("one"), &scene, 1_797_893_759_000).expect("the made-up scene");
        let (host, said) = opened(&data);
        Desk { dir, host, said }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn goes(&self) {
        fs::rename(self.at("drive"), self.at("away")).expect("it goes");
        // Where a drive stands on Linux and on a Mac there may be an empty folder without it.
        fs::create_dir(self.at("drive")).expect("a folder");
    }

    fn comes_back(&self) {
        copy(&self.at("away"), &self.at("drive"));
    }

    fn changes(&mut self) {
        self.host.app.builder.deck.main.push(CardId(900_000_001));
        self.host.app.builder.dirty = true;
        self.host.edited(Outcome { edited: true, ..Outcome::default() });
        self.host.save();
    }

    /// What the next start finds: the Main Deck's cards, the scale, and the events of Prep.
    fn next(self) -> (usize, String, usize) {
        let data = self.at("drive/data");
        drop(self.host);
        let (mut host, _) = opened(&data);
        let events = host.app.with(|prep: &mut Prep, _| prep.doc().events.len());
        (host.app.builder.deck.main.len(), host.app.settings().scale.to_string(), events)
    }
}

#[test]
fn what_was_changed_while_the_drive_was_away_is_written_when_it_is_back() {
    let mut desk = Desk::new();
    let main = desk.host.app.builder.deck.main.len();
    desk.goes();
    desk.changes();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    assert!(desk.host.app.builder.dirty, "it is owed");
    let words = desk.host.app.notes.said().expect("said").words().to_string();
    assert!(words.contains("They will be tried again"), "{words}");
    assert_eq!(desk.host.app.notes.said().map(Note::lasts), Some(20_000), "long enough to be read (B1525)");
    for page in PageId::ALL {
        desk.host.app.go(page, None);
        desk.host.dispatch(Input::Tick);
        desk.host.lay_out().expect("a page");
    }
    assert_eq!(fs::read_dir(desk.at("drive")).expect("read").count(), 0, "nothing is made where the drive was");
    desk.comes_back();
    desk.said.borrow_mut().clear();
    desk.host.save();
    desk.host.keep_settings();
    assert!(!desk.host.app.builder.dirty);
    let said = desk.said.borrow().join("; ");
    assert_eq!(said.matches("the library was opened again").count(), 1, "{said}");
    assert_eq!(desk.next(), (main + 1, "1.25".to_string(), 0));
}

/// Nothing was tried while it was away: it goes and comes back unseen, and nobody is told of a failure there was not.
#[test]
fn a_drive_that_was_back_before_anything_was_written_is_never_heard_of() {
    let mut desk = Desk::new();
    desk.goes();
    desk.comes_back();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    assert!(desk.host.app.notes.said().is_none(), "{:?}", desk.said.borrow());
    assert_eq!(desk.next().1, "1.25");
}

/// What only Prep owes brings the library back as well.
#[test]
fn an_event_typed_while_it_was_away_is_kept_too() {
    let mut desk = Desk::new();
    desk.goes();
    desk.host.app.go(PageId::Prep, None);
    desk.host.dispatch(Input::Tick);
    desk.host.lay_out().expect("a page");
    let at = desk.host.laid().expect("a page").placed.press_at("prep:new").expect("New event");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    desk.host.dispatch(Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
    desk.host.dispatch(Input::Released(x, y, neue_pages::desk::Button::Primary));
    desk.host.keep_settings();
    desk.comes_back();
    desk.host.keep_settings();
    assert_eq!(desk.next().2, 1);
}

/// The drive was at another computer while it was away: what was made there is the newer, and what this window still held is kept
/// beside it, or let go of and said.
#[test]
fn what_was_made_elsewhere_meanwhile_is_never_written_over() {
    for (deck, auto) in [(true, true), (true, false), (false, true)] {
        let mut desk = Desk::new();
        desk.host.app.update_settings(|s| s.auto_save_on = auto);
        desk.host.dispatch(Input::Tick);
        desk.host.keep_settings();
        let main = desk.host.app.builder.deck.main.len();
        let name = desk.host.app.builder.name.clone();
        desk.goes();
        if deck {
            desk.changes();
        }
        desk.host.app.update_settings(|s| s.scale = 1.25);
        desk.host.dispatch(Input::Tick);
        desk.host.keep_settings();
        desk.comes_back();
        let data = desk.at("drive/data");
        let (mut other, _) = opened(&data);
        other.app.builder.deck.main.extend([CardId(900_000_002); 30]);
        other.app.builder.dirty = true;
        other.save();
        other.app.update_settings(|s| s.theme = NeueTheme::Ink);
        other.dispatch(Input::Tick);
        other.keep_settings();
        drop(other);
        desk.host.save();
        desk.host.keep_settings();
        let said = desk.host.app.notes.said().expect("said").words().to_string();
        assert!(said.contains("was changed somewhere else meanwhile"), "{said}");
        assert_eq!(said.contains("(from this window)"), deck, "{said}");
        assert_eq!(desk.host.app.settings().theme, NeueTheme::Ink, "the window wears what stands there");
        assert_eq!(
            (desk.host.app.builder.deck.main.len(), desk.host.app.builder.dirty),
            if deck { (main + 1, !auto) } else { (main + 30, false) }
        );
        // Saved by hand where nothing is saved unasked, it is a deck of its own there too.
        desk.host.edited(Outcome { save: true, ..Outcome::default() });
        let library = desk.host.app.library.as_deref().expect("a library");
        let mut kept: Vec<(String, usize)> = neue_store::decks::all(library)
            .expect("read")
            .into_iter()
            .map(|d| (d.entry.name, d.entry.deck.main.len()))
            .collect();
        kept.retain(|(of, _)| of.starts_with(&name));
        kept.sort();
        let mut want = vec![(name.clone(), main + 30)];
        if deck {
            want.push((format!("{name} (from this window)"), main + 1));
        }
        assert_eq!(kept, want);
        assert_eq!(neue_store::prefs::neue_ui(library).expect("read").value.theme, NeueTheme::Ink);
    }
}

/// What the app's own other threads wrote (the pool, a backup put back) is not another computer's work.
#[test]
fn what_another_thread_of_the_app_wrote_is_its_own() {
    let mut desk = Desk::new();
    let root = DataRoot::open_at(&desk.at("drive/data")).expect("the folder");
    let thread = neue_store::open(&root).expect("a connection of its own");
    neue_store::prefs::upsert(&thread, "made.up", "a word").expect("written");
    drop(thread);
    desk.changes();
    desk.goes();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    desk.comes_back();
    desk.host.keep_settings();
    assert_eq!(desk.next().1, "1.25");
}

/// A duel called `id` dealt in the window, its first turn ended.
fn plays(host: &mut Host, id: &str) {
    let main: Vec<i32> = host.app.builder.cards.cards().iter().map(|c| c.id.0).cycle().take(40).collect();
    let seat = |name: &str| SeatSetup { name: name.into(), main: main.clone(), ..SeatSetup::default() };
    let header = DuelHeader { id: id.into(), seed: 7, seats: vec![seat("One"), seat("Two")], ..DuelHeader::default() };
    host.app.with(|d: &mut Duels, app| {
        d.start(app, &header);
        assert!(d.act(app, &[DuelAction::EndTurn], Some(0)));
    });
}

/// The duel another computer left in play is kept as a replay beside the one on this table, and is on it where there is none.
#[test]
fn a_duel_left_in_play_elsewhere_is_kept() {
    for here in [true, false] {
        let mut desk = Desk::new();
        if here {
            plays(&mut desk.host, "here");
        } else {
            desk.host.app.with(|_: &mut Duels, _| ());
        }
        desk.goes();
        desk.changes();
        desk.comes_back();
        let (mut other, _) = opened(&desk.at("drive/data"));
        plays(&mut other, "elsewhere");
        other.app.update_settings(|s| s.theme = NeueTheme::Ink);
        other.dispatch(Input::Tick);
        other.keep_settings();
        drop(other);
        desk.host.save();
        let on_it = |host: &mut Host| {
            host.app.with(|d: &mut Duels, app| {
                if here {
                    assert!(d.act(app, &[DuelAction::EndTurn], Some(1)), "it is played on");
                }
                d.game.as_ref().map(|g| g.header.id.clone())
            })
        };
        assert_eq!(on_it(&mut desk.host).as_deref(), Some(if here { "here" } else { "elsewhere" }));
        let duel = desk.at("drive/data/duel");
        let current = fs::read_to_string(duel.join("current.json")).expect("kept");
        assert_eq!(current.contains("\"here\""), here);
        let replays: Vec<String> = fs::read_dir(duel.join("replays"))
            .into_iter()
            .flatten()
            .map(|file| fs::read_to_string(file.expect("a file").path()).expect("words"))
            .collect();
        let kept = replays.iter().filter(|r| r.contains("\"elsewhere\"") && r.contains("Left in play on the drive"));
        assert_eq!(kept.count(), usize::from(here));
        // The other computer dealt its duel over the one left here, and kept that one first (B172).
        let first = replays.iter().filter(|r| r.contains("\"here\"") && !r.contains("\"elsewhere\""));
        assert_eq!(first.count(), usize::from(here));
        assert_eq!(replays.len(), 2 * usize::from(here));
    }
}

/// A folder taken over from the Kotlin app, its library `stood` with a deck of `cards`, as `last` left it.
fn taken(data: &Path, last: &str, cards: usize) -> DataRoot {
    fs::create_dir_all(data.join("backups")).expect("a folder");
    fs::write(data.join("backups/last-version.txt"), last).expect("written");
    let root = DataRoot::open_taken_at(data).expect("a folder taken over");
    let library = neue_store::open(&root).expect("a library");
    let deck = Deck { main: vec![CardId(900_000_001); cards], ..Deck::default() };
    neue_store::decks::save(&library, "made-up", "Made up", &deck, None, "", 1).expect("saved");
    root
}

/// The folder the app takes over from the Kotlin one is another name's: its library is opened again as the preview's is.
#[test]
fn a_library_taken_over_is_opened_again_as_well() {
    let mut desk = Desk::new();
    let data = desk.at("drive/taken");
    let root = taken(&data, "1.3.3", 40);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
    fs::write(data.join("backups/last-version.txt"), "2.0.0").expect("written");
    (desk.host, desk.said) = opened_as(&root);
    desk.goes();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    desk.comes_back();
    desk.host.keep_settings();
    let kept = start::kept(&root);
    assert_eq!(kept.len(), 1, "it was kept at the first start, and not again: {kept:?}");
    let library = neue_store::open(&root).expect("there");
    assert_eq!(neue_store::prefs::neue_ui(&library).expect("read").value.scale.to_string(), "1.25", "{:?}", desk.said);
}

/// The Kotlin app's library was away as this one first started, and comes back while it is open: a copy of it is kept before a byte
/// is written to it, as at any first start.
#[test]
fn a_library_no_start_has_kept_is_kept_before_it_is_written_to() {
    let mut desk = Desk::new();
    let data = desk.at("drive/taken");
    let root = taken(&data, "1.3.3", 40);
    let (db, away) = (data.join("kai_master_tool.db"), desk.at("not-down-yet"));
    fs::rename(&db, &away).expect("away");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Gone)));
    (desk.host, desk.said) = opened_as(&root);
    let was = fs::read(&away).expect("read");
    fs::rename(&away, &db).expect("the synced folder is down");
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    let kept = start::kept(&root);
    assert_eq!(kept.len(), 1, "{:?}", desk.said);
    assert_eq!(fs::read(data.join(&kept[0]).join("kai_master_tool.db")).expect("kept"), was);
    let decks = neue_store::decks::all(desk.host.app.library.as_deref().expect("open")).expect("read");
    assert_eq!(decks.iter().map(|d| d.entry.name.as_str()).collect::<Vec<_>>(), ["Made up"]);
}

/// A way back asked for before the drive went is the next start's, and not done under a window that goes on with what it has.
#[test]
fn a_way_back_asked_for_waits_for_the_next_start() {
    let mut desk = Desk::new();
    let root = taken(&desk.at("drive/taken"), "1.3.3", 40);
    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!("not kept") };
    root.write("backups/last-version.txt", b"2.0.0").expect("written");
    (desk.host, desk.said) = opened_as(&root);
    let library = desk.host.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "since", "Made since", &Deck::default(), None, "", 2).expect("saved");
    start::ask_back(&root, &kept.place).expect("asked");
    desk.goes();
    desk.host.app.update_settings(|s| s.scale = 1.25);
    desk.host.dispatch(Input::Tick);
    desk.host.keep_settings();
    desk.comes_back();
    desk.host.keep_settings();
    let decks = neue_store::decks::all(desk.host.app.library.as_deref().expect("open")).expect("read");
    assert_eq!(decks.len(), 2, "{:?}", desk.said);
    assert!(desk.said.borrow().iter().any(|said| said.contains("the library was opened again")));
    assert!(start::is_asked(&root));
    drop(desk.host);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(_))));
}
