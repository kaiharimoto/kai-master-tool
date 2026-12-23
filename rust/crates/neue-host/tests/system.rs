//! What a page asks of a desk's dialogs and clipboard, from the ask to what is said: each through a system that writes down
//! what it was asked and is answered by hand.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use neue_host::system::{Answer, Opens, Pasted, Saves, System};
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::art_crop::ArtCrop;
use neue_pages::menus::{Ask, From};
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;

/// What the system was asked, in order, and what is on its clipboard.
#[derive(Default)]
struct Asked {
    said: Vec<String>,
    clipboard: Option<Result<Option<Pasted>, String>>,
    refuses: bool,
}

struct Toy(Rc<RefCell<Asked>>);

impl System for Toy {
    fn open(&mut self, what: Opens) {
        self.0.borrow_mut().said.push(format!("open {what:?}: {} {:?}", what.title(), what.kinds()));
    }
    fn save(&mut self, what: Saves, name: &str, bytes: Vec<u8>) {
        self.0.borrow_mut().said.push(format!("save {what:?}: {} {name} {}", what.title(name), bytes.len()));
    }
    fn copy(&mut self, words: &str) -> Result<(), String> {
        let mut asked = self.0.borrow_mut();
        asked.said.push(format!("copy {words}"));
        if asked.refuses { Err("it is held".into()) } else { Ok(()) }
    }
    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        self.0.borrow_mut().clipboard.take().unwrap_or(Ok(None))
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
    let named = |chosen: &str| Saves::Picture(0).named("deck.png", chosen);
    assert_eq!((named("a"), named("a.PNG"), named("a.b")), ("a.png".into(), "a.PNG".into(), "a.b.png".into()));
    assert_eq!(Saves::Deck.named("a.ydk", "b"), "b", "a deck's file is what the person calls it");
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
    assert!(says(&mut host, "Saved a b  c .ydk in the preview\u{2019}s exports folder"));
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
    host.app.library = Some(neue_store::open(&root).expect("the database"));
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
    let sheet = || Ask::KeepDocument { name: "Reed Boat \u{b7} decklist.pdf".into(), bytes: vec![1, 2, 3, 4] };
    ask(&mut host, sheet());
    ask(&mut host, sheet());
    ask(&mut host, Ask::ImportFile);
    let said = "save Document: Save Reed Boat \u{b7} decklist.pdf Reed Boat \u{b7} decklist.pdf 4";
    assert_eq!(asked.borrow().said, [said], "one dialog at a time");
    host.answered(Answer::Saved(Saves::Document, "mine.pdf".into(), Ok(())));
    assert!(says(&mut host, "Saved mine.pdf"));
    host.answered(Answer::Saved(Saves::Document, "mine.pdf".into(), Err("no room".into())));
    assert!(says(&mut host, "mine.pdf could not be saved there"));
    let named = |chosen: &str| Saves::Document.named("a.pdf", chosen);
    assert_eq!((named("mine"), named("mine.PDF")), ("mine.pdf".to_string(), "mine.PDF".to_string()));
    assert_eq!(Saves::Document.named("a", "mine"), "mine");
}
