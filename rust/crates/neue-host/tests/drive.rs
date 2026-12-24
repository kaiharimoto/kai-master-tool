//! The data folder on a drive that goes away while the app is open, and comes back: what was changed meanwhile is written then,
//! and nothing is made where the drive was.
#![cfg(unix)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use neue_core::model::card::CardId;
use neue_core::stored::generated::NeueTheme;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Input, Outcome};
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

struct Desk {
    dir: tempfile::TempDir,
    host: Host,
    said: Rc<RefCell<Vec<String>>>,
}

fn opened(data: &Path) -> (Host, Rc<RefCell<Vec<String>>>) {
    let root = DataRoot::open_at(data).expect("a data folder");
    let said = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&said);
    let say = Box::new(move |words: &str| heard.borrow_mut().push(words.to_string()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, say);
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
        let library = desk.host.app.library.as_ref().expect("a library");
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
