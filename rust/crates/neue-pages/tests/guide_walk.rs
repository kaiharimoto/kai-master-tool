//! A guide's page written for a browser to open (`tools/guide/walk.sh`): the made-up guides of `fixtures/ui/reader/browser.json`
//! made as the app makes them, each beside Kotlin's page of the same (`GuideBrowserTest`), and the reader's own guide kept by
//! the app's own **HTML**, both as it is and with a home of its own.

use neue_pages_common as common;

use std::fs;
use std::path::PathBuf;

use common::hands::Hands;
use neue_core::ai::report::book::book_flow::Decks;
use neue_core::ai::report::book::book_html::{self, Page};
use neue_core::ai::report::book::book_marks::BookMarks;
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_card_links::GuideCardLinks;
use neue_core::ai::report::book::guide_deck_fit::GuideDeckFit;
use neue_core::ai::report::book::guide_home::GuideHome;
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::ai::report::book::ink::Weight;
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::json::{self, Element, Object};
use neue_core::model::card::{Card, CardId};
use neue_kit::fonts::FILES;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::reader::home_page::{self, CARD_CSS, CARD_JS, Home};
use neue_pages::reader::{exports, shelf, type_of_books};
use neue_pages::{library, scene};
use neue_profile::DataRoot;
use neue_store::guide_art::Files;

const ASKED: &str = include_str!("../../../../fixtures/ui/reader/browser.json");
const GUIDE: &str = include_str!("../../../../fixtures/ui/reader/guide.json");

/// One page asked for, as the fixture has it.
struct Asked<'a>(&'a Object, &'a [Element]);

impl Asked<'_> {
    fn word(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Element::content)
    }

    fn names(&self, key: &str) -> Option<Vec<String>> {
        Some(list(self.0.get(key)?).iter().filter_map(Element::content).map(str::to_string).collect())
    }

    fn art(&self, name: &str) -> Option<String> {
        let at = usize::try_from(int(self.0.get("art")?.as_object()?.get(name)?)).ok()?;
        self.1[at].content().map(str::to_string)
    }

    /// The cards, read as the pool's are.
    fn cards(&self) -> Vec<Card> {
        let rows = json::write(self.0.get("cards").expect("cards")).expect("written");
        scene::cards_of(&format!(r#"{{"data":{rows}}}"#)).expect("the cards")
    }

    fn fit(&self) -> Option<GuideDeckFit> {
        let fit = self.0.get("fit")?.as_object()?;
        let map = |key: &str| fit.get(key).and_then(Element::as_object).expect("a map").entries();
        let whole = |s: &str| s.parse::<i32>().expect("a number");
        let groups = list(fit.get("groups").expect("groups")).iter().filter_map(Element::as_object);
        let group = |g: &Object| DeckGroup {
            id: g.get("id").and_then(Element::content).expect("an id").to_string(),
            name: g.get("name").and_then(Element::content).expect("a name").to_string(),
            color: int(g.get("color").expect("a colour")),
            order: int(g.get("order").expect("an order")),
        };
        let of = |(id, group): (&str, &Element)| (CardId(whole(id)), group.content().expect("a group").to_string());
        let fitted = list(fit.get("fitted").expect("an order")).iter();
        Some(GuideDeckFit {
            groups: DeckGroups {
                groups: groups.map(group).collect(),
                assignments: map("assignments").map(of).collect(),
                fitted: fitted.map(|id| CardId(int(id))).collect(),
            },
            ids: map("ids").map(|(name, id)| (name.to_string(), int(id))).collect(),
            palette: map("palette").map(|(at, rgb)| (whole(at), int(rgb))).collect(),
            shown: None,
            shown_ids: Vec::new(),
        })
    }

    fn page(&self) -> String {
        let book = guide_book::read(self.word("book")).expect("a guide").with_ids();
        let zones = ["main", "extra", "side"].map(|zone| self.names(zone));
        let decks = Decks { main: zones[0].as_deref(), extra: zones[1].as_deref(), side: zones[2].as_deref() };
        let (cards, art, none) = (self.cards(), |name: &str| self.art(name), BookNotes::default());
        let card = |name: &str| cards.iter().find(|c| c.name == name).cloned();
        let named: Vec<String> = zones.iter().flatten().flatten().cloned().collect();
        if self.word("fixed") == Some("true") {
            let links = GuideCardLinks::new(&book, &named, &card).expect("the links");
            let pictured = |name: &str| self.art(name).map(|_| name.to_string());
            let faces = type_of_books();
            let page = Page {
                fonts: &[(Weight::Regular, FILES[0].1), (Weight::Medium, FILES[1].1)],
                art: &art,
                hero: &art,
                decks,
                marks: BookMarks { card: Some(&pictured), terms: true, ..BookMarks::NONE },
                links: Some(&links),
                card_css: CARD_CSS,
                card_js: CARD_JS,
                ..Page::plain(&faces, &none)
            };
            return book_html::render(&book, &page, &guide_book::kept).expect("a page");
        }
        let shared = guide_book::for_export(&book, guide_book::kept).with_ids();
        let links = GuideCardLinks::new(&shared, &named, &card).expect("the links");
        let (same, fit) = (|name: &str| Some(name.to_string()), self.fit());
        let marks = BookMarks { card: Some(&same), terms: true, ..BookMarks::NONE };
        let reading =
            Reading { decks, art: &art, marks, links: Some(&links), fit: fit.as_ref(), ..Reading::plain(&none) };
        let cover = self.word("cover").and_then(|name| self.art(name));
        home_page::render(&book, &Home { reading, pack: &Files::new(), cover, preview: false }).expect("a page")
    }
}

fn int(e: &Element) -> i32 {
    e.int_or_null().expect("a whole number")
}

fn list(e: &Element) -> &[Element] {
    match e {
        Element::Array(all) => all,
        _ => panic!("not a list"),
    }
}

/// The person's own marks on it, which go with a page they ask for them on.
const MARKS: &str = r#"{"version":1,"marks":[{"block":"start/why","note":"Try this one first.","highlight":true,"at":5},
    {"block":"against/marsh","note":"A longer note, which has to go over to a second line of the page on a phone held upright.","at":6}]}"#;

/// The reader's guide with `home`, kept by the app's own HTML, with the person's marks where `marked`.
fn kept(home: GuideHome, marked: bool) -> Vec<u8> {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
    hands.app.folder = Some(root);
    library::save_builder(&mut hands.app).expect("the deck is saved");
    let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
    let book = GuideBook { home, ..guide_book::read(Some(GUIDE)).expect("the made-up guide") };
    let text = guide_book::write(&book).expect("written");
    shelf::write(&hands.app, &guide_book::path(&deck), &text).expect("the guide is written");
    shelf::write(&hands.app, &book_notes::path(&deck), MARKS).expect("the marks are written");
    exports::deliver(&mut hands.app, &deck, exports::Kind::Html, marked);
    for _ in 0..6_000 {
        hands.dispatch(Input::Tick);
        if let Some(Ask::KeepDocument { bytes, .. }) = hands.app.asked.pop() {
            return bytes;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the page was never made")
}

/// The pages, written into the folder `NEUE_GUIDE_WALK` names.
#[test]
#[ignore = "writes the pages tools/guide/walk.sh opens in a browser"]
fn write_the_pages_for_a_browser() {
    let folder = PathBuf::from(std::env::var_os("NEUE_GUIDE_WALK").expect("NEUE_GUIDE_WALK names a folder"));
    fs::create_dir_all(&folder).expect("the folder");
    let asked = json::parse(ASKED).expect("the fixture");
    let asked = asked.as_object().expect("an object");
    let pictures = list(asked.get("pictures").expect("pictures"));
    let pages = list(asked.get("pages").expect("pages"));
    let homes: Vec<_> = pages.iter().filter_map(Element::as_object).map(|page| Asked(page, pictures)).collect();
    let mut own = None;
    for page in &homes {
        let name = page.word("name").expect("a name");
        fs::write(folder.join(format!("{name}.html")), page.page()).expect("written");
        if name == "lantern-home" {
            own = guide_book::read(page.word("book")).map(|book| book.home);
        }
    }
    let plain = guide_book::read(Some(GUIDE)).expect("the made-up guide").home;
    let own = own.expect("a home");
    for (name, home, marked) in
        [("fixed", &plain, false), ("home", &own, false), ("fixed-marked", &plain, true), ("home-marked", &own, true)]
    {
        fs::write(folder.join(format!("app-{name}.html")), kept(home.clone(), marked)).expect("written");
    }
}
