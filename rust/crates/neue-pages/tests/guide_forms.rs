//! A guide's three forms held against each other: the reader, the page and the print of one made-up book with every kind of block
//! (`fixtures/guide-forms/book.json`). What one of them says, the others say.

#[path = "../../neue-core/tests/told/mod.rs"]
mod told;

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::ai::report::book::guide_book;
use neue_kit::reader::{Does, Said};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::reader::exports::{self, Kind};
use neue_pages::reader::page::LIST;
use neue_pages::reader::{page, shelf};
use neue_profile::DataRoot;
use tempfile::TempDir;
use told::{BOOK, unsaid};

struct Reading {
    hands: Hands,
    deck: String,
    _dir: TempDir,
}

impl Reading {
    fn new(form: Form, (width, height): (i32, i32), density: f32) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut hands = Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        hands.app.folder = Some(root);
        library::save_builder(&mut hands.app).expect("the deck is saved");
        let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
        shelf::write(&hands.app, &guide_book::path(&deck), BOOK).expect("the guide is written");
        page::open(&mut hands.app, None);
        for _ in 0..3 {
            hands.lay_out();
        }
        Reading { hands, deck, _dir: dir }
    }

    fn made(&mut self, kind: Kind) -> Vec<u8> {
        exports::deliver(&mut self.hands.app, &self.deck.clone(), kind, false);
        for _ in 0..6_000 {
            self.hands.dispatch(Input::Tick);
            if let Some(Ask::KeepDocument { bytes, .. }) = self.hands.app.asked.pop() {
                return bytes;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("{kind:?} was not made")
    }

    /// Every line a listener comes to, from the guide's title to its end, with each hand's answer asked for and each stepper walked.
    fn heard(&mut self) -> Vec<String> {
        self.hands.app.listened = true;
        let (mut all, mut last) = (Vec::<String>::new(), Vec::<String>::new());
        let mut down = -1;
        let mut pressed = std::collections::HashSet::new();
        for _ in 0..2_000 {
            for _ in 0..3 {
                self.hands.lay_out();
            }
            let page = self.hands.page.said();
            let book = page.all().into_iter().find(|s| s.does == Does::Scrolls(LIST.into())).expect("the guide's list");
            let line = |s: &&Said| {
                [Some(s.name.clone()), s.more.clone(), s.value.clone()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let now: Vec<String> = book.all().iter().skip(1).map(line).collect();
            let at = self.hands.app.scrolled(LIST);
            let same = now == last && at == down;
            all.extend(now.iter().filter(|line| !last.contains(line)).cloned());
            (last, down) = (now, at);
            let shows =
                book.all().into_iter().filter(|s| !s.off && (s.name == "Next step" || s.name == "Show the answer"));
            let more = shows.filter(|s| matches!(&s.does, Does::Press(does) if pressed.insert(does.clone())));
            if let Some(does) = more.map(|s| s.does.clone()).next() {
                self.hands.dispatch(Input::Asked(&does, neue_pages::desk::Ask::Press));
                continue;
            }
            if same {
                return all;
            }
            self.hands.dispatch(Input::Asked(&Does::Scrolls(LIST.into()), neue_pages::desk::Ask::On));
        }
        panic!("the guide has no end");
    }
}

/// A desk's window and a phone's say every word of the guide to who listens.
#[test]
fn the_reader_says_every_word_of_a_guide() {
    let windows = [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 3.0)];
    for (form, size, density) in windows {
        let heard = Reading::new(form, size, density).heard();
        assert_eq!(unsaid(&heard.join("\n")), Vec::<String>::new());
    }
}

/// The three files as the app makes them, kept in the folder `NEUE_FORMS_OUT` names, for browsers and readers of prints that are not
/// here (`tools/rust/guide_forms.py`).
#[test]
fn its_files_are_made_from_the_same_guide() {
    let out = std::env::var("NEUE_FORMS_OUT").ok();
    let mut desk = Reading::new(Form::Desk, (1920, 1080), 1.0);
    for (kind, name) in [(Kind::Html, "guide.html"), (Kind::Pdf, "guide.pdf"), (Kind::Slides, "slides.pdf")] {
        let made = desk.made(kind);
        assert!(made.starts_with(if kind == Kind::Html { b"<!do" } else { b"%PDF" }) && made.len() > 100_000, "{name}");
        if let Some(out) = &out {
            std::fs::write(format!("{out}/{name}"), made).expect("kept");
        }
    }
}

/// The page has the Extra and Side Decks whichever deck is on the builder, and so have the prints.
#[test]
fn a_print_is_the_same_whichever_deck_is_open() {
    let mut desk = Reading::new(Form::Desk, (1920, 1080), 1.0);
    let id = desk.deck.clone();
    let pages = |desk: &mut Reading| {
        [Kind::Pdf, Kind::Slides].map(|kind| desk.made(kind).windows(12).filter(|at| *at == b"/Type /Page ").count())
    };
    let open = pages(&mut desk);
    let other = library::duplicate(&mut desk.hands.app, &id).expect("a copy");
    assert!(library::load(&mut desk.hands.app, &other));
    assert_eq!(pages(&mut desk), open, "a print made with another deck open leaves pages out");
}

/// B1783: made by the app, a page of the guide's own design has the day the ordinary one has, and no form of it another.
#[test]
fn a_page_of_its_own_design_has_the_ordinary_ones_day() {
    let mut desk = Reading::new(Form::Desk, (1920, 1080), 1.0);
    let html = |desk: &mut Reading| String::from_utf8(desk.made(Kind::Html)).expect("words");
    let plain = html(&mut desk);
    let at = plain.find("Updated ").expect("the ordinary page's");
    let day: String = plain[at..].chars().take_while(|c| *c != '<').collect();
    let mut book: serde_json::Value = serde_json::from_str(BOOK).expect("a book");
    book["home"] = serde_json::json!({ "enabled": true, "artwork": "cover" });
    shelf::write(&desk.hands.app, &guide_book::path(&desk.deck), &book.to_string()).expect("written");
    let own = html(&mut desk);
    let designed = |page: &str| page.contains(r#"<div class="cg-reader"#);
    assert_eq!((designed(&own), designed(&plain)), (true, false), "its own design");
    assert!(own.contains(&format!("<p>{day}</p>")), "{day}");
}
