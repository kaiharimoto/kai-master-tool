//! What a page asks of a desk's dialogs and clipboard, from the ask to what is said: each through a system that writes down
//! what it was asked and is answered by hand.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::course::course;
use neue_core::update::release_track::{Release, Update};
use neue_host::system::{Answer, Installs, Opens, Pasted, Saves, System, is_page};
use neue_host::{Host, Leaves, builder, seed};
use neue_kit::fonts::Fonts;
use neue_kit::text::Caret;
use neue_pages::art_crop::ArtCrop;
use neue_pages::art_library::{Library, Ways};
use neue_pages::brought::{self, For};
use neue_pages::desk::{Button, Input};
use neue_pages::menus::{Ask, From};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::net::Role;
use neue_pages::reader::shelf::Books;
use neue_pages::shell::PageId;
use neue_pages::study;
use neue_pages::study::ways::Phone;
use neue_pages::updates;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;

/// What the system was asked, in order, and what is on its clipboard.
#[derive(Default)]
struct Asked {
    said: Vec<String>,
    clipboard: Option<Result<Option<Pasted>, String>>,
    words: Option<Result<Option<String>, String>>,
    refuses: bool,
    /// An installer is put over the app by a script.
    by_itself: bool,
    shown: usize,
}

struct Toy(Rc<RefCell<Asked>>);

impl System for Toy {
    fn open(&mut self, what: Opens) {
        self.0.borrow_mut().said.push(format!("open {what:?}: {} {:?}", what.title(), what.kinds()));
    }
    fn folder(&mut self, title: &str) {
        self.0.borrow_mut().said.push(format!("folder {title}"));
    }
    fn save(&mut self, what: Saves, name: &str, bytes: Vec<u8>) {
        self.0.borrow_mut().said.push(format!("save {what:?}: {} {name} {}", what.title(name), bytes.len()));
    }
    fn keep(&mut self, name: &str, from: PathBuf) {
        self.0.borrow_mut().said.push(format!("keep {name} from {}", from.display()));
    }
    fn open_own(&mut self, path: &Path) -> Result<(), String> {
        let mut asked = self.0.borrow_mut();
        asked.said.push(format!("show {}", path.display()));
        if asked.refuses { Err("nothing opens it".into()) } else { Ok(()) }
    }
    fn copy(&mut self, words: &str) -> Result<(), String> {
        let mut asked = self.0.borrow_mut();
        asked.said.push(format!("copy {words}"));
        if asked.refuses { Err("it is held".into()) } else { Ok(()) }
    }
    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        self.0.borrow_mut().clipboard.take().unwrap_or(Ok(None))
    }
    fn words(&mut self) -> Result<Option<String>, String> {
        self.0.borrow_mut().words.take().unwrap_or(Ok(None))
    }
    fn browse(&mut self, url: &str) -> Result<(), String> {
        let mut asked = self.0.borrow_mut();
        asked.said.push(format!("browse {url}"));
        if asked.refuses { Err("there is no browser".into()) } else { Ok(()) }
    }
    fn install(&mut self, file: &Path) -> Result<Installs, String> {
        let mut asked = self.0.borrow_mut();
        let name = file.file_name().expect("a file").to_string_lossy().into_owned();
        asked.said.push(format!("install {name}"));
        let does = if asked.by_itself { Installs::ByItself } else { Installs::ByHand };
        if asked.refuses { Err("there is no installer".into()) } else { Ok(does) }
    }
    fn show(&mut self, folder: &DataRoot, file: &str) -> Result<(), String> {
        let page = folder.read(file).map_err(|why| why.to_string())?;
        self.0.borrow_mut().said.push(format!("show {file}: {}", String::from_utf8_lossy(&page)));
        Ok(())
    }
    fn reveal(&mut self, _folder: &DataRoot) -> Result<(), String> {
        let mut asked = self.0.borrow_mut();
        asked.shown += 1;
        if asked.refuses { Err("there is no file manager".into()) } else { Ok(()) }
    }
}

fn scene() -> (Host, Rc<RefCell<Asked>>) {
    let mut host = alone();
    let asked = Rc::new(RefCell::new(Asked::default()));
    host.set_system(Box::new(Toy(Rc::clone(&asked))));
    (host, asked)
}

fn alone() -> Host {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    host.lay_out();
    host
}

/// What stands on the window.
fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("laid out").placed.readings().iter().any(|r| r.value.contains(words))
}

fn ask(host: &mut Host, what: Ask) {
    host.app.asked.push(what);
    host.answer_asks();
}

/// The note's own word pressed: `place` is put on the clipboard.
fn copies(host: &mut Host, asked: &Rc<RefCell<Asked>>, place: &str) {
    let at = host.lay_out().expect("laid out").placed.press_at("shell:note").expect("its word");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Moved(x, y));
    host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    host.dispatch(Input::Released(x, y, Button::Primary));
    host.answer_asks();
    assert_eq!(asked.borrow().said.last().map(String::as_str), Some(format!("copy {place}").as_str()));
}

/// A red picture, `width` by `height`, as a clipboard holds one.
fn red(width: usize, height: usize) -> Pasted {
    Pasted::Pixels(width, height, [255, 0, 0, 255].repeat(width * height))
}

#[test]
fn import_opens_a_deck_file_once_and_the_file_is_the_builders_deck() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::ImportFile);
    // A second while the first stands opens nothing.
    ask(&mut host, Ask::ImportFile);
    ask(&mut host, Ask::ChoosePicture);
    assert_eq!(asked.borrow().said, [r#"open Deck: Import deck ["ydk", "ydkx", "ydkw"]"#]);
    let was = host.app.builder.deck.clone();
    host.answered(Answer::Closed);
    assert_eq!(host.app.builder.deck, was, "put away, it changes nothing");
    ask(&mut host, Ask::ImportFile);
    assert_eq!(asked.borrow().said.len(), 2, "and it may be opened again");
    host.answered(Answer::Nowhere);
    assert!(says(&mut host, "nothing to choose a file with"), "where no dialog can stand that is said");
    ask(&mut host, Ask::ImportFile);
    let deck = b"#main\n900000003\n900000003\n!side\n900000004\n".to_vec();
    host.answered(Answer::Opened(Opens::Deck, "Reed Boat.ydk".into(), Ok(deck)));
    let builder = &host.app.builder;
    assert_eq!((builder.name.as_str(), builder.deck.main.len(), builder.deck.side.len()), ("Reed Boat", 2, 1));
    assert!(says(&mut host, "Imported 3 cards"));
    assert_eq!(host.shell.page(), PageId::Builder);
    ask(&mut host, Ask::ImportFile);
    host.answered(Answer::Opened(Opens::Deck, "gone.ydk".into(), Err("it is not a file".into())));
    assert!(says(&mut host, "gone.ydk could not be read: it is not a file"));
    assert_eq!(host.app.builder.name, "Reed Boat");
}

#[test]
fn words_are_pasted_into_the_field_that_has_the_keys_and_nowhere_else() {
    let (mut host, asked) = scene();
    let paste = |host: &mut Host, words: Result<Option<String>, String>| {
        asked.borrow_mut().words = Some(words);
        host.dispatch(Input::Key("v", true, false, false));
        host.answer_asks();
    };
    paste(&mut host, Ok(Some("lantern".into())));
    assert!(host.app.builder.query.is_empty() && says(&mut host, "What you copied is not a deck."));
    host.app.builder.search_focused = true;
    paste(&mut host, Ok(Some("reed\tboat\r\nlantern\r\n".into())));
    assert_eq!(host.app.builder.query, "reed boat lantern");
    paste(&mut host, Ok(None));
    paste(&mut host, Ok(Some("\n".into())));
    assert_eq!(host.app.builder.query, "reed boat lantern");
    paste(&mut host, Err("it is held".into()));
    assert!(says(&mut host, "The clipboard could not be read: it is held"));
}

#[test]
fn a_deck_and_its_picture_are_kept_where_the_person_says_and_it_is_said() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::Keep { name: "a.ydk".into(), text: "#main\n".into() });
    assert_eq!(asked.borrow().said, ["save Deck: Export deck a.ydk 6"]);
    host.answered(Answer::Saved(Saves::Deck, "b.ydk".into(), Ok(())));
    assert!(says(&mut host, "Exported b.ydk"));
    ask(&mut host, Ask::KeepPicture { name: "a.png".into(), png: vec![1, 2, 3], missing: 2 });
    assert_eq!(asked.borrow().said[1], "save Picture(2): Save a picture of the deck a.png 3");
    host.answered(Answer::Saved(Saves::Picture(2), "a.png".into(), Ok(())));
    assert!(says(&mut host, "Saved a.png \u{b7} 2 without a picture"));
    host.answered(Answer::Saved(Saves::Picture(0), "c.png".into(), Ok(())));
    assert!(says(&mut host, "Saved c.png") && !says(&mut host, "without a picture"));
    host.answered(Answer::Saved(Saves::Picture(0), "c.png".into(), Err("no room".into())));
    assert!(says(&mut host, "The picture could not be saved: no room"));
    host.answered(Answer::Saved(Saves::Deck, "c.ydk".into(), Err("no room".into())));
    assert!(says(&mut host, "c.ydk could not be saved: no room"));
    let named = |chosen: &str| Saves::Picture(0).named("deck.png", chosen, |_| false);
    assert_eq!((named("a"), named("a.PNG"), named("a.b")), ("a.png".into(), "a.PNG".into(), "a.b.png".into()));
    assert_eq!(Saves::Deck.named("a.ydk", "b", |_| true), "b", "a deck's file is what the person calls it");
}

#[test]
fn words_are_copied_and_said_to_be_only_once_they_are() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::Copy { text: "ydke://a".into(), said: "YDKe code copied".into() });
    assert_eq!(asked.borrow().said, ["copy ydke://a"]);
    assert!(says(&mut host, "YDKe code copied"));
    asked.borrow_mut().refuses = true;
    ask(&mut host, Ask::Copy { text: "b".into(), said: "Decklist copied as text".into() });
    assert!(says(&mut host, "That could not be copied: it is held") && !says(&mut host, "Decklist copied"));
}

#[test]
fn a_deck_copied_elsewhere_is_the_builders_and_anything_else_is_said_to_be_none() {
    let (mut host, asked) = scene();
    let cards = host.app.builder.deck.total_cards();
    for (held, said) in [
        (None, "What you copied is not a deck."),
        (Some(Ok(Some("see you on friday".to_string()))), "What you copied is not a deck."),
        (Some(Err("it is held".to_string())), "The clipboard could not be read: it is held"),
    ] {
        asked.borrow_mut().words = held;
        ask(&mut host, Ask::PasteDeck);
        assert!(says(&mut host, said) && host.app.builder.deck.total_cards() == cards, "{said}");
    }
    host.app.builder.search_focused = true;
    asked.borrow_mut().words = Some(Ok(Some("#main\n900000001\n".into())));
    ask(&mut host, Ask::PasteDeck);
    assert!(says(&mut host, "Imported 1 card.") && host.app.builder.deck.total_cards() == 1);
    assert!(host.app.builder.query.is_empty(), "a deck pasted in the search is searched for nowhere");
}

#[test]
fn a_picture_chosen_or_pasted_is_the_open_cards() {
    let (mut host, asked) = scene();
    let card = host.app.builder.cards.cards()[0].clone();
    ArtCrop::open(&mut host.app, &card, None);
    ask(&mut host, Ask::PastePicture);
    assert!(says(&mut host, "There is no picture on the clipboard."));
    asked.borrow_mut().clipboard = Some(Err("it is held".into()));
    ask(&mut host, Ask::PastePicture);
    assert!(says(&mut host, "The clipboard could not be read: it is held"));
    assert!(says(&mut host, "Drop a picture here"));
    // Pixels whose count is not the picture's are none.
    asked.borrow_mut().clipboard = Some(Ok(Some(Pasted::Pixels(9, 9, vec![0; 8]))));
    ask(&mut host, Ask::PastePicture);
    assert!(says(&mut host, "Drop a picture here"));
    asked.borrow_mut().clipboard = Some(Ok(Some(red(40, 30))));
    ask(&mut host, Ask::PastePicture);
    assert!(says(&mut host, "Another picture"), "it is taken");
    host.app.close_dialog();
    ArtCrop::open(&mut host.app, &card, None);
    ask(&mut host, Ask::ChoosePicture);
    let said = asked.borrow().said.last().cloned();
    let kinds = r#"open Picture: Choose a picture for this card ["jpg", "jpeg", "png", "webp"]"#;
    assert_eq!(said.as_deref(), Some(kinds));
    host.answered(Answer::Opened(Opens::Picture, "a.png".into(), Ok(b"no picture".to_vec())));
    assert!(says(&mut host, "Drop a picture here"));
}

#[test]
fn with_no_dialogs_what_is_written_out_is_kept_in_the_previews_own_folder() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut host = alone();
    ask(&mut host, Ask::Keep { name: "a.ydk".into(), text: "#main\n".into() });
    assert!(says(&mut host, "a.ydk could not be saved: this window has no folder of its own"));
    host.app.folder = Some(root.clone());
    ask(&mut host, Ask::Keep { name: "a/b: c?.ydk".into(), text: "#main\n".into() });
    assert_eq!(root.files("exports").expect("the folder"), ["exports/a b  c .ydk"]);
    assert_eq!(root.read("exports/a b  c .ydk").expect("the file"), b"#main\n");
    assert!(says(&mut host, "Saved a b  c .ydk in the exports folder"));
    ask(&mut host, Ask::KeepPicture { name: "p.png".into(), png: vec![7], missing: 0 });
    assert_eq!(root.read("exports/p.png").expect("the file"), [7]);
    ask(&mut host, Ask::ImportFile);
    assert!(says(&mut host, "Drop the file on the window"));
}

#[test]
fn a_web_s_file_is_opened_for_the_web_that_asked_or_as_a_web_of_its_own() {
    let (mut host, asked) = scene();
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    host.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
    ask(&mut host, Ask::Web { into: None, from: From::File });
    let field = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/format/field.ydkw");
    let field = std::fs::read(field).expect("the web");
    host.answered(Answer::Opened(Opens::Web(None), "field.ydkw".into(), Ok(field)));
    let web = host.app.held::<Webs>().and_then(|w| w.selected().cloned()).expect("a web");
    assert_eq!((web.name.as_str(), web.entries.len()), ("Winter Regional", 5));
    let into = Some(web.id.clone());
    ask(&mut host, Ask::Web { into: into.clone(), from: From::File });
    let kinds = r#"Import deck ["ydk", "ydkx", "ydkw"]"#;
    let said = [format!("open Web(None): {kinds}"), format!("open Web(Some({:?})): {kinds}", web.id)];
    assert_eq!(asked.borrow().said, said);
    let deck = b"#main\n900000003\n".to_vec();
    host.answered(Answer::Opened(Opens::Web(into), "Reed Boat.ydk".into(), Ok(deck)));
    assert!(says(&mut host, "Added \u{201c}Reed Boat\u{201d} to Winter Regional"));
    assert_eq!(host.app.held::<Webs>().and_then(|w| w.selected()).map(|w| w.entries.len()), Some(6));
}

#[test]
fn a_document_is_kept_where_the_person_says_and_keeps_its_kind() {
    let (mut host, asked) = scene();
    let sheet =
        || Ask::KeepDocument { name: "Reed Boat \u{b7} decklist.pdf".into(), bytes: vec![1, 2, 3, 4], missing: 0 };
    ask(&mut host, sheet());
    ask(&mut host, sheet());
    ask(&mut host, Ask::ImportFile);
    let said = "save Document(0): Save Reed Boat \u{b7} decklist.pdf Reed Boat \u{b7} decklist.pdf 4";
    assert_eq!(asked.borrow().said, [said], "one dialog at a time");
    host.answered(Answer::Saved(Saves::Document(0), "mine.pdf".into(), Ok(())));
    assert!(says(&mut host, "Saved mine.pdf"));
    host.answered(Answer::Saved(Saves::Document(3), "guide.pdf".into(), Ok(())));
    assert!(says(&mut host, "Saved guide.pdf \u{b7} 3 without a picture"));
    host.answered(Answer::Saved(Saves::Document(0), "mine.pdf".into(), Err("no room".into())));
    assert!(says(&mut host, "mine.pdf could not be saved there"));
    let named = |chosen: &str| Saves::Document(0).named("a.pdf", chosen, |_| false);
    assert_eq!((named("mine"), named("mine.PDF")), ("mine.pdf".to_string(), "mine.PDF".to_string()));
    assert_eq!(Saves::Document(0).named("a", "mine", |_| true), "mine");
    // The dialog asked about the name as it was typed, never about the one completed here (B88).
    let there = |name: &str| ["mine.pdf", "mine (2).pdf"].contains(&name);
    assert_eq!(Saves::Document(0).named("a.pdf", "mine", there), "mine (3).pdf");
    assert_eq!(Saves::Document(0).named("a.pdf", "mine.pdf", there), "mine.pdf", "that one was asked about");
}

/// What was saved lies where the person chose: its note opens that folder, and nothing is opened by itself (B1554).
#[test]
fn a_document_or_a_picture_saved_is_shown_in_its_folder_when_asked() {
    let folder = || PathBuf::from("/made-up/Reed Boat");
    let shows = |host: &mut Host| {
        let placed = &host.lay_out().expect("a page").placed;
        placed.readings().iter().any(|r| r.value == "Show").then(|| placed.press_at("shell:note").expect("its word"))
    };
    for (what, name, words) in [
        (Saves::Document(0), "mine.pdf", "Saved mine.pdf"),
        (Saves::Document(3), "guide.pdf", "Saved guide.pdf \u{b7} 3 without a picture"),
        (Saves::Picture(0), "deck.png", "Saved deck.png"),
        (Saves::Picture(2), "deck.png", "Saved deck.png \u{b7} 2 without a picture"),
    ] {
        let (mut host, asked) = scene();
        ask(&mut host, Ask::ImportFile);
        host.answered(Answer::SavedIn(what, name.into(), folder()));
        assert!(says(&mut host, words), "{words}");
        host.answer_asks();
        assert_eq!(asked.borrow().said.len(), 1, "nothing is opened by itself");
        let show = shows(&mut host).expect("its action");
        let at = (f32::midpoint(show[0], show[2]), f32::midpoint(show[1], show[3]));
        host.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        host.dispatch(Input::Released(at.0, at.1, Button::Primary));
        host.answer_asks();
        assert_eq!(asked.borrow().said[1..], ["show /made-up/Reed Boat"]);
        ask(&mut host, Ask::ImportFile);
        assert_eq!(asked.borrow().said.len(), 3, "the dialog is put away");
        // Where it lies is not known of one a phone saved, or that could not be.
        host.answered(Answer::Saved(what, name.into(), Ok(())));
        assert!(says(&mut host, words) && shows(&mut host).is_none());
        host.answered(Answer::Saved(what, name.into(), Err("no room".into())));
        assert!(shows(&mut host).is_none());
    }
    // A deck's file is only said to be there, as Kotlin says it.
    let (mut host, _) = scene();
    host.answered(Answer::SavedIn(Saves::Deck, "b.ydk".into(), folder()));
    assert!(says(&mut host, "Exported b.ydk") && shows(&mut host).is_none());
}

/// A course's copy says in its strip what became of it, and no other document does.
#[test]
fn a_course_s_copy_says_where_it_was_kept() {
    let (mut host, asked) = scene();
    let folder = DataRoot::scratch().expect("a folder");
    host.app.folder = Some(folder.root().clone());
    study::opened_by(
        &mut host.app,
        Arc::new(Phone { says: |_| {}, models: Box::new(|_| Err("no model here".into())) }),
    );
    let course = course::read(Some(r#"{"id":"c-1","start":"https://guides.example/a","title":"Lanterns"}"#));
    let course = course.expect("a course");
    let copy = |host: &mut Host| {
        host.app.with(|s: &mut study::Studies, app| s.save_copy(app, &course));
        for _ in 0..30_000 {
            host.dispatch(Input::Tick);
            let said = host.app.held::<study::Studies>().map(|s| s.shown().copy_said);
            if !host.app.asked.is_empty() || said != Some(Some("Writing the copy\u{2026}".into())) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let made = host.app.asked.pop().expect("a copy to keep");
        ask(host, made);
    };
    let said = |host: &Host| host.app.held::<study::Studies>().and_then(|s| s.shown().copy_said);
    copy(&mut host);
    host.answered(Answer::Saved(Saves::Document(0), "mine.html".into(), Ok(())));
    assert_eq!(said(&host).as_deref(), Some("Saved mine.html"));
    copy(&mut host);
    host.answered(Answer::Closed);
    assert_eq!(said(&host).as_deref(), Some("Not saved."));
    ask(&mut host, Ask::ImportFile);
    copy(&mut host);
    assert_eq!(said(&host).as_deref(), Some("Not saved."), "another dialog stands");
    assert_eq!(asked.borrow().said.iter().filter(|s| s.starts_with("save Document")).count(), 2);
    host.answered(Answer::Saved(Saves::Document(0), "sheet.pdf".into(), Ok(())));
    assert_eq!(said(&host).as_deref(), Some("Not saved."), "that was no copy of a course");
}

#[test]
fn a_page_is_opened_in_the_browser_and_nothing_else_an_address_may_name_is() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::Browse("https://example.com/releases/tag/a?b=c%20d#e".into()));
    assert_eq!(asked.borrow().said, ["browse https://example.com/releases/tag/a?b=c%20d#e"]);
    for no in [
        "http://example.com",
        "https://",
        "file:///etc/hosts",
        "javascript:alert(1)",
        "-https://example.com",
        " https://example.com",
        "https://example.com/a b",
        "https://example.com/\u{a0}",
        "https://example.com/\"&calc",
        "https://example.com\\a",
        "HTTPS://example.com",
        "",
    ] {
        assert!(!is_page(no), "{no:?}");
        ask(&mut host, Ask::Browse(no.into()));
    }
    assert_eq!(asked.borrow().said.len(), 1, "none of them reached the system");
    assert!(says(&mut host, "The page could not be opened: it is no web page"));
    asked.borrow_mut().refuses = true;
    ask(&mut host, Ask::Browse("https://example.com".into()));
    assert!(says(&mut host, "No browser opened. The page is https://example.com"));
    let at = host.lay_out().expect("a page").placed.press_at("shell:note").expect("Copy");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    host.dispatch(Input::Released(x, y, Button::Primary));
    let copied = |ask: &Ask| matches!(ask, Ask::Copy { text, .. } if text == "https://example.com");
    assert!(host.take_window_asks().iter().any(copied));
}

#[test]
fn the_data_folder_is_shown_where_there_is_one() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::DataFolder);
    assert_eq!(asked.borrow().shown, 0, "a scene has none");
    let dir = tempfile::tempdir().expect("a folder");
    host.app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    ask(&mut host, Ask::DataFolder);
    assert_eq!(asked.borrow().shown, 1);
    asked.borrow_mut().refuses = true;
    ask(&mut host, Ask::DataFolder);
    let place = host.app.folder.as_ref().expect("a folder").describe();
    let words = format!("The folder could not be opened. It is at {place}");
    assert!(says(&mut host, &words));
    copies(&mut host, &asked, &place);
    // One that started and failed says so later, and puts no dialog away that stands meanwhile.
    asked.borrow_mut().refuses = false;
    ask(&mut host, Ask::DataFolder);
    ask(&mut host, Ask::ImportFile);
    let before = asked.borrow().said.len();
    host.answered(Answer::Unopened(PathBuf::from(&place)));
    assert!(says(&mut host, &words));
    ask(&mut host, Ask::ImportFile);
    assert_eq!(asked.borrow().said.len(), before, "the dialog stands");
}

#[test]
fn a_video_is_opened_and_a_copy_of_it_kept_one_dialog_at_a_time() {
    let (mut host, asked) = scene();
    let video = || PathBuf::from("/made-up/Take 1.mp4");
    ask(&mut host, Ask::Show(video()));
    let keep = || Ask::KeepFile { name: "Take 1.mp4".into(), from: video() };
    ask(&mut host, keep());
    ask(&mut host, keep());
    assert_eq!(asked.borrow().said, ["show /made-up/Take 1.mp4", "keep Take 1.mp4 from /made-up/Take 1.mp4"]);
    host.answered(Answer::Saved(Saves::Document(0), "Take 1.mp4".into(), Ok(())));
    assert!(says(&mut host, "Saved Take 1.mp4"));
    asked.borrow_mut().refuses = true;
    ask(&mut host, Ask::Show(video()));
    assert!(says(&mut host, "Take 1.mp4 could not be opened. It is at /made-up/Take 1.mp4"));
}

#[test]
fn a_backups_file_is_asked_for_by_its_kind_and_one_that_is_none_is_said() {
    let (mut host, asked) = scene();
    let dir = tempfile::tempdir().expect("a folder");
    host.app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    ask(&mut host, Ask::ChooseBackup);
    ask(&mut host, Ask::ChooseBackup);
    assert_eq!(asked.borrow().said, [r#"open Backup: Choose a backup to restore ["nmtbackup", "zip"]"#]);
    assert!(Opens::Backup.most() > Opens::Deck.most(), "it holds every picture there is");
    host.answered(Answer::Opened(Opens::Backup, "a.nmtbackup".into(), Err("it is too large".into())));
    assert!(says(&mut host, "a.nmtbackup could not be read: it is too large"));
    ask(&mut host, Ask::ChooseBackup);
    assert_eq!(asked.borrow().said.len(), 2, "and it may be chosen again");
}

#[test]
fn words_with_nothing_to_say_are_copied_in_silence() {
    let (mut host, asked) = scene();
    let before = host.lay_out().expect("laid out").placed.readings().len();
    ask(&mut host, Ask::Copy { text: "a trace".into(), said: String::new() });
    assert_eq!(asked.borrow().said, ["copy a trace"]);
    assert_eq!(host.lay_out().expect("laid out").placed.readings().len(), before, "no note stands");
}

/// `B309`: the words of a field go to the clipboard, and the clipboard's into it.
#[test]
fn words_are_copied_out_of_a_field_and_pasted_into_it() {
    let (mut host, asked) = scene();
    let key = |host: &mut Host, key: &'static str| {
        std::thread::sleep(std::time::Duration::from_millis(30));
        host.dispatch(Input::Key(key, true, false, false));
        host.answer_asks();
    };
    key(&mut host, "k");
    host.dispatch(Input::Typed("lantern"));
    for of in ["a", "c"] {
        key(&mut host, of);
    }
    assert_eq!(asked.borrow().said, ["copy lantern"]);
    let field = |host: &Host| host.shell.field(&host.app).expect("the palette's").to_string();
    asked.borrow_mut().words = Some(Ok(Some("marsh\r\nchoir\n".into())));
    key(&mut host, "v");
    assert_eq!(field(&host), "marsh choir", "in place of what was chosen");
    // Nothing there, and one that will not be read.
    key(&mut host, "v");
    asked.borrow_mut().words = Some(Err("it is held".into()));
    key(&mut host, "v");
    assert_eq!(field(&host), "marsh choir");
    assert!(says(&mut host, "The clipboard could not be read: it is held"));
}

#[test]
fn a_guide_s_page_is_written_to_the_preview_s_folder_with_its_tuner_and_one_of_them_opened() {
    let (mut host, asked) = scene();
    let page =
        |html: &str, tuner: bool| Ask::OpenGuide { html: html.into(), finish: Some("<p>Tune</p>".into()), tuner };
    ask(&mut host, page("<p>One</p>", false));
    assert!(asked.borrow().said.is_empty());
    assert!(says(&mut host, "This window keeps nothing, so there is no page to open"));
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    host.app.folder = Some(root.clone());
    ask(&mut host, page("<p>One</p>", false));
    ask(&mut host, page("<p>Two</p>", true));
    ask(&mut host, Ask::OpenGuide { html: "<p>Three</p>".into(), finish: None, tuner: true });
    let shown = ["0/guide.html: <p>One</p>", "1/tuner.html: <p>Tune</p>", "2/guide.html: <p>Three</p>"];
    assert_eq!(asked.borrow().said, shown.map(|page| format!("show guide-preview/{page}")));
    // Both are there, and a later one took nothing from an earlier.
    for (file, words) in
        [("0/guide.html", "<p>One</p>"), ("0/tuner.html", "<p>Tune</p>"), ("1/guide.html", "<p>Two</p>")]
    {
        assert_eq!(root.read(&format!("guide-preview/{file}")).expect("the page"), words.as_bytes(), "{file}");
    }
}

/// Settings' All licences: the whole file, in a page of the app's own (B1560).
#[test]
fn everybody_s_licences_are_opened_from_settings() {
    let (mut host, asked) = scene();
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    host.app.folder = Some(root.clone());
    ask(&mut host, Ask::Notices);
    assert!(asked.borrow().said[0].starts_with("show guide-preview/0/guide.html: <!DOCTYPE html>"));
    let words = root.read("guide-preview/0/guide.html").expect("the page");
    assert_eq!(String::from_utf8(words).expect("text"), neue_host::notices::page());
}

/// A fetcher that writes down what is wanted of it, and the library it is given.
struct Wants(Rc<RefCell<Vec<i32>>>, Rc<RefCell<Option<Arc<Library>>>>);

impl neue_host::Pictures for Wants {
    fn may_ask(&self, _url: &str) -> bool {
        true
    }
    fn want(&mut self, cards: Vec<(i32, String)>) {
        *self.0.borrow_mut() = cards.into_iter().map(|(passcode, _)| passcode).collect();
    }
    fn originals(&mut self, library: Arc<Library>) {
        *self.1.borrow_mut() = Some(library);
    }
}

/// Every card's original, at once.
struct Originals(Vec<u8>);

impl Ways for Originals {
    fn may_ask(&self, _url: &str) -> bool {
        true
    }
    fn picture(&self, _url: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(Some(self.0.clone()))
    }
}

#[test]
fn a_card_drawn_from_its_original_asks_for_no_small_picture() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let mut loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    // A card of the pool's own with no picture here, drawn first in the deck.
    let id = neue_core::model::card::CardId(900_009_001);
    let mut cards = loaded.app.builder.cards.cards().to_vec();
    let mut card = cards[0].clone();
    card.id = id;
    let address = || Some("https://pictures.invalid/a.jpg".to_string());
    (card.image_url_small, card.image_url) = (address(), address());
    cards.push(card);
    loaded.app.builder.cards = Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    loaded.app.builder.deck.main[0] = id;
    let dir = tempfile::tempdir().expect("a folder");
    loaded.app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    // Somebody past the setup's step about the originals, before which none is fetched.
    loaded.app.update_settings(|s| s.start.seen = "9.0.0".into());
    let (wanted, given) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(None)));
    let pictures: Box<dyn neue_host::Pictures> = Box::new(Wants(Rc::clone(&wanted), Rc::clone(&given)));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, Some(pictures), Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    host.lay_out();
    assert!(wanted.borrow().contains(&id.0), "it is drawn, and has none");
    let mut surface = skia_safe::surfaces::raster_n32_premul((813, 1185)).expect("room");
    let jpeg = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::JPEG, 90).expect("a jpeg");
    host.opens_art(Arc::new(Originals(jpeg.as_bytes().to_vec())));
    assert!(given.borrow().is_some(), "who fetches pictures is given the library");
    let began = std::time::Instant::now();
    let mut width = 1600;
    while !host.app.faces.has_sharp(id.0) {
        assert!(began.elapsed() < std::time::Duration::from_mins(1), "never drawn from it");
        std::thread::sleep(std::time::Duration::from_millis(5));
        host.tick();
        width = 3201 - width;
        host.set_window(width, 900, 1.0);
        host.lay_out();
    }
    host.set_window(1602, 900, 1.0);
    host.lay_out();
    assert!(!wanted.borrow().contains(&id.0), "{:?}", wanted.borrow());
}

/// A guide's file waits for the pictures of cards no page draws (`library.ensure`), and is told of those nobody can get.
#[test]
fn a_picture_something_being_made_waits_for_is_fetched_though_no_page_draws_it() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let mut loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    // One with an address, one with none, and neither with a picture here.
    let mut cards = loaded.app.builder.cards.cards().to_vec();
    let (with, none) = (900_009_001, 900_009_002);
    for (id, url) in [(with, Some("https://pictures.invalid/a.jpg".to_string())), (none, None)] {
        let mut card = cards[0].clone();
        (card.id, card.name) = (neue_core::model::card::CardId(id), format!("Made-up Stranger {id}"));
        (card.image_url_small, card.image_url) = (url, None);
        cards.push(card);
    }
    loaded.app.builder.cards = std::sync::Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    let wanted = Rc::new(RefCell::new(Vec::new()));
    let pictures: Box<dyn neue_host::Pictures> = Box::new(Wants(Rc::clone(&wanted), Rc::default()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, Some(pictures), Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    host.lay_out();
    assert!(!wanted.borrow().contains(&with), "nothing draws it");
    host.app.faces.need(vec![with, none]);
    assert_eq!(host.app.faces.owed(), [with, none]);
    // Asked for as the window is next laid out, as the press that began it has it be.
    host.set_window(1601, 900, 1.0);
    host.lay_out();
    assert!(wanted.borrow().contains(&with) && !wanted.borrow().contains(&none), "{:?}", wanted.borrow());
    assert_eq!(host.app.faces.owed(), [with]);
    host.picture(with, None);
    host.lay_out();
    assert!(host.app.faces.owed().is_empty() && !wanted.borrow().contains(&with));
}

#[test]
fn artwork_is_chosen_by_its_kinds_and_handed_to_the_editor_that_asked() {
    let (mut host, asked) = scene();
    ask(&mut host, Ask::ChooseArt);
    let kinds = r#"["png", "webp", "jpg", "jpeg", "html", "zip"]"#;
    assert_eq!(asked.borrow().said, [format!("open Art: Choose artwork, HTML or an art pack {kinds}")]);
    host.answered(Answer::Opened(Opens::Art, "dusk.png".into(), Ok(vec![1, 2, 3])));
    let picked = host.app.with(|books: &mut Books, _| books.picked.take());
    assert_eq!(picked, Some(("dusk.png".to_string(), vec![1, 2, 3])));
}

/// B1317: artwork chosen for one guide's page is not handed to whatever is open once that has closed, and a dialog that did not open
/// asks for nothing in the place of the one that stands.
#[test]
fn a_file_chosen_for_a_dialog_that_closed_goes_nowhere_and_is_said() {
    let (mut host, _asked) = scene();
    let cards: Vec<_> = host.app.builder.cards.cards()[..2].to_vec();
    let asks = |host: &mut Host, what: Ask| {
        brought::ask(&mut host.app, For::Dialog, what);
        host.answer_asks();
    };
    let art = || Answer::Opened(Opens::Art, "dusk.png".into(), Ok(vec![1, 2, 3]));
    let picked = |host: &mut Host| host.app.with(|books: &mut Books, _| books.picked.take()).is_some();
    ArtCrop::open(&mut host.app, &cards[0], None);
    asks(&mut host, Ask::ChooseArt);
    // Pressed again under the system's dialog.
    asks(&mut host, Ask::ChooseArt);
    host.answered(art());
    assert!(picked(&mut host), "it is there still");
    asks(&mut host, Ask::ChooseArt);
    host.app.close_dialog();
    ArtCrop::open(&mut host.app, &cards[1], None);
    host.answered(art());
    assert!(!picked(&mut host) && says(&mut host, "The file was not used: what it was chosen for is closed."));
    // Nor a picture on another card.
    asks(&mut host, Ask::ChoosePicture);
    host.app.close_dialog();
    ArtCrop::open(&mut host.app, &cards[0], None);
    let Some(png) = png() else { panic!("a picture") };
    host.answered(Answer::Opened(Opens::Picture, "a.png".into(), Ok(png)));
    assert!(says(&mut host, "The picture was not used: what it was chosen for has changed."));
    assert!(!says(&mut host, "Another picture"), "the other card has none");
}

fn png() -> Option<Vec<u8>> {
    let mut surface = skia_safe::surfaces::raster_n32_premul((40, 30))?;
    Some(surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None)?.as_bytes().to_vec())
}

/// `B309`: an input method says all of a field and where its caret is, and is told where a hand has put it since.
#[test]
fn an_input_method_and_the_field_agree_on_the_caret() {
    let (mut host, _asked) = scene();
    assert_eq!(host.caret(), None, "nothing has the keys");
    host.dispatch(Input::Key("k", true, false, false));
    let at = |at: usize| Caret { at, from: at };
    host.written("marsh choir", at(5));
    assert_eq!(host.caret(), Some(at(5)));
    host.dispatch(Input::Typed("y"));
    assert_eq!(host.shell.field(&host.app), Some("marshy choir"));
    // The same words, and some of them chosen.
    host.written("marshy choir", Caret { at: 12, from: 7 });
    assert_eq!(host.caret(), Some(Caret { at: 12, from: 7 }));
    host.dispatch(Input::Key("left", false, false, false));
    assert_eq!(host.caret(), Some(at(7)));
    host.written("ab", at(9));
    assert_eq!(host.caret(), Some(at(2)), "never past its end");
}

/// Over a network that costs, a card shown alone is drawn from what is here (`library?.want(card)` waits); the one whose frame the
/// person puts their own art in is fetched all the same (`ArtCropDialog.kt`, `library.ensure`).
#[test]
fn a_whole_original_is_fetched_over_a_paid_network_for_the_persons_own_art_alone() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let mut loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let address = || Some("https://pictures.invalid/a.jpg".to_string());
    let mut cards = loaded.app.builder.cards.cards().to_vec();
    for card in &mut cards {
        card.image_url = address();
    }
    let card = cards[0].clone();
    let whole = neue_pages::faces::whole(card.id.0);
    loaded.app.builder.cards = Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    let wanted = Rc::new(RefCell::new(Vec::new()));
    let pictures: Box<dyn neue_host::Pictures> = Box::new(Wants(Rc::clone(&wanted), Rc::default()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, Some(pictures), Box::new(|_| {}));
    host.app.unmetered = || false;
    let mut width = 1600;
    let mut asked = |host: &mut Host| {
        width = 3201 - width;
        host.set_window(width, 900, 1.0);
        host.lay_out();
        wanted.borrow().contains(&whole)
    };
    // Full screen, and as the one a picture is put in. One opened large is the library's to fetch (`Library::want`).
    assert!(!asked(&mut host), "nothing shows it");
    neue_pages::showcase::open(&mut host.app, &card);
    assert!(!asked(&mut host), "full screen");
    assert!(!host.app.faces.failed(whole), "it waits, and is not taken for none");
    host.app.faces.want_whole(Some(card.id.0));
    assert!(asked(&mut host), "the person's own art");
    host.app.faces.show_whole(Some(card.id.0));
    assert!(!asked(&mut host));
    host.app.unmetered = || true;
    host.app.time += 30_000;
    assert!(asked(&mut host), "over one that costs nothing");
    host.dispatch(Input::Key("escape", false, false, false));
    assert!(!asked(&mut host), "nothing shows it now");
}

/// A card whose picture no network could bring is its name, and is asked for once more as the network is back or a minute after,
/// while somebody is there and not before (B792).
#[test]
fn a_picture_missed_for_want_of_a_network_is_asked_for_again_while_somebody_is_there() {
    let wanted = Rc::new(RefCell::new(Vec::new()));
    let pictures: Box<dyn neue_host::Pictures> = Box::new(Wants(Rc::clone(&wanted), Rc::default()));
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let made_up = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &made_up, 1_797_893_759_000).expect("the made-up scene");
    let mut host =
        Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), Some(pictures), Box::new(|_| {}));
    neue_pages::ai::face::hold_still(&mut host.app, true);
    // Whether anything is asked for once what is owed has been done, and when the window wakes next.
    let looks = |host: &mut Host| {
        let next = host.tick();
        host.lay_out();
        (wanted.borrow().clone(), next.map(|at| at.saturating_duration_since(std::time::Instant::now()).as_secs()))
    };
    host.set_window(1600, 900, 1.0);
    let (all, _) = looks(&mut host);
    let [card, gone, ..] = all[..] else { panic!("two cards with pictures: {all:?}") };
    for one in &all {
        if *one == gone { host.picture(gone, None) } else { host.picture_missed(*one) }
    }
    assert!(looks(&mut host).0.is_empty(), "each its name");
    // Nobody has done anything since: nothing wakes the window for them.
    assert!(host.tick().is_none_or(|at| at > std::time::Instant::now() + std::time::Duration::from_secs(65)));
    std::thread::sleep(std::time::Duration::from_millis(5));
    host.set_focused(true);
    assert!(host.misses_pictures());
    let (asked, wakes) = looks(&mut host);
    assert!(asked.is_empty() && wakes.is_some_and(|s| (55..=60).contains(&s)), "in a minute: {asked:?}, {wakes:?}");
    // The network is back while the window is not looked at: they are asked for as somebody is.
    host.set_focused(false);
    host.network_back();
    assert!(!host.misses_pictures() && looks(&mut host).0.is_empty(), "nobody is there");
    host.set_focused(true);
    let (asked, _) = looks(&mut host);
    assert_eq!(asked, all.iter().copied().filter(|p| *p != gone).collect::<Vec<i32>>(), "but the one there is not");
    assert!(host.app.faces.failed(card), "its name stands until it is here");
    // Drawn again meanwhile, they are asked for still; away again, once more after another minute.
    host.set_window(1601, 900, 1.0);
    assert_eq!(looks(&mut host).0.len(), all.len() - 1);
    host.picture_missed(card);
    assert!(!looks(&mut host).0.contains(&card) && host.misses_pictures());
    let mut surface = skia_safe::surfaces::raster_n32_premul((2, 2)).expect("a canvas");
    host.picture(card, Some(surface.image_snapshot()));
    looks(&mut host);
    assert!(!host.app.faces.failed(card) && !host.misses_pictures());
}

/// One that something waits for, and that fails while its card is off the screen, is asked for again once the card is back on it.
#[test]
fn a_picture_missed_off_the_screen_is_asked_for_again_once_its_card_is_back() {
    let wanted = Rc::new(RefCell::new(Vec::new()));
    let pictures: Box<dyn neue_host::Pictures> = Box::new(Wants(Rc::clone(&wanted), Rc::default()));
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let made_up = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &made_up, 1_797_893_759_000).expect("the made-up scene");
    let mut host =
        Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), Some(pictures), Box::new(|_| {}));
    neue_pages::ai::face::hold_still(&mut host.app, true);
    let goes = |host: &mut Host, to: PageId| {
        host.shell.go(&mut host.app, to, None);
        host.invalidate();
        host.lay_out();
    };
    host.set_window(1600, 900, 1.0);
    host.lay_out();
    let card = wanted.borrow()[0];
    // Something being made waits for it, so that it failed is kept while its card is not drawn.
    host.app.faces.need(vec![card]);
    goes(&mut host, PageId::Settings);
    host.picture_missed(card);
    host.lay_out();
    host.tick();
    assert!(!host.misses_pictures(), "it is not on the screen");
    goes(&mut host, PageId::Builder);
    assert!(host.app.faces.failed(card) && host.misses_pictures());
    host.tick();
    std::thread::sleep(std::time::Duration::from_millis(5));
    host.set_focused(true);
    let next = host.tick().map(|at| at.saturating_duration_since(std::time::Instant::now()).as_secs());
    assert!(next.is_some_and(|s| (55..=60).contains(&s)), "{next:?}");
}

/// A person's Update: one a script puts over the app closes it, as Kotlin does, with everything kept; one the person goes on in does not.
#[test]
fn an_update_that_goes_by_itself_closes_the_app_and_one_by_hand_says_what_to_do() {
    let (mut host, asked) = scene();
    let dir = tempfile::tempdir().expect("a folder");
    host.app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    let installer = || Ask::OpenInstaller("made-up-9.9.9.msi".into());
    ask(&mut host, installer());
    assert!(says(&mut host, "The installer is open. Close Neue, then go on in it."));
    assert_eq!(host.leaving(), None, "the person closes it");
    asked.borrow_mut().refuses = true;
    ask(&mut host, installer());
    assert!(says(&mut host, "Could not start the installer: there is no installer"));
    assert_eq!(host.leaving(), None);
    (asked.borrow_mut().refuses, asked.borrow_mut().by_itself) = (false, true);
    ask(&mut host, installer());
    assert!(!says(&mut host, "Close Neue"));
    assert_eq!(host.leaving(), Some(Leaves::HandedOver));
    assert_eq!(asked.borrow().said, ["install made-up-9.9.9.msi"; 3]);
}

/// LATER 75: where the person's own Update did not go on, the older app that opens again says so, once, with the way to try again. A new one
/// says nothing, and neither does one after an installer that was opened by hand, which the person saw for themselves.
#[test]
fn an_update_that_did_not_go_on_is_said_at_the_next_start() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let opens = |version: &str| {
        let (mut host, asked) = scene();
        (host.app.folder, host.app.version) = (Some(root.clone()), version.into());
        updates::came_back(&mut host.app);
        (host, asked)
    };
    let words = |host: &Host| host.app.notes.said().map(|note| note.words().to_string());
    // By a script (or not), refused (or not); the version that opens next; whether it is said.
    for (by_itself, refuses, next, said) in [
        (true, false, "1.2.3", true),
        (true, false, "1.2.4", false),
        (true, false, "1.3.0", false),
        (true, true, "1.2.3", false),
        (false, false, "1.2.3", false),
    ] {
        let (mut host, asked) = opens("1.2.3");
        assert_eq!(words(&host), None, "nobody pressed Update");
        (asked.borrow_mut().by_itself, asked.borrow_mut().refuses) = (by_itself, refuses);
        let release = Release {
            version_name: "1.2.4".into(),
            tag_name: "made-up-1.2.4".into(),
            notes: String::new(),
            html_url: String::new(),
            pre_release: true,
            assets: Vec::new(),
        };
        updates::offer(&mut host.app, Update { version_name: "1.2.4".into(), release, installer: None });
        ask(&mut host, Ask::OpenInstaller("made-up-1.2.4.msi".into()));
        let (host, _) = opens(next);
        let name = neue_core::edition::NAME;
        let told = format!("{name} 1.2.4 was not installed, so this is still 1.2.3. Your decks are as they were.");
        assert_eq!(words(&host), said.then_some(told), "{by_itself} {refuses} {next}");
        assert!(!said || host.app.notes.said().is_some_and(neue_pages::shell::Note::acts));
        assert_eq!(words(&opens("1.2.3").0), None, "once");
    }
}

/// B1747: the person's Update asks about a deck that could be kept nowhere before its installer is begun, and once: then a script waits.
#[test]
fn an_update_asks_about_a_deck_that_is_nowhere_before_anything_is_begun() {
    let (mut host, asked) = scene();
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    root.write("recovered", b"in the way of a copy").expect("written");
    host.app.folder = Some(root);
    asked.borrow_mut().by_itself = true;
    host.app.builder.name = "Lantern Parade".into();
    host.app.builder.dirty = true;
    // Somebody at the table has nothing to do with it: an update says in a way of its own what it waits for (B1723).
    host.app.with(|duels: &mut Duels, _| {
        (duels.net.role, duels.net.peer) = (Some(Role::Guest), Some("Mira".into()));
    });
    ask(&mut host, Ask::OpenInstaller("made-up-9.9.9.msi".into()));
    assert!(says(&mut host, "Close Neue?") && !says(&mut host, "Mira") && asked.borrow().said.is_empty());
    assert_eq!(host.leaving(), None);
    let at = host.lay_out().expect("a page").placed.press_at("unkept:close").expect("its press");
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    host.dispatch(Input::Released(x, y, Button::Primary));
    assert!(!host.closes_anyway(), "the installer closes it");
    host.answer_asks();
    assert_eq!(asked.borrow().said, ["install made-up-9.9.9.msi"]);
    assert_eq!(
        (host.leaving(), host.app.dialog_open()),
        (Some(Leaves::HandedOver), false),
        "and nobody is asked again"
    );
}
