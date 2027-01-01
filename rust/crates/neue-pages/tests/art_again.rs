//! Pictures that are here asked for again (`neue_pages::art_library::again`, B1580): which are, when, what takes their place, and what
//! the person's own press says. The rule itself is held in `neue_pages::art_again`.

use neue_pages_common as common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use common::window::Window;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::prep::dates;
use neue_core::search::card_index::CardIndex;
use neue_pages::art_again::{Looked, http_date};
use neue_pages::art_library::{self, Library, Manners, Newer, Ways};
use neue_pages::builder::{Form, Selection};
use neue_pages::shell::Waker;
use neue_profile::DataRoot;
use skia_safe::{Color, EncodedImageFormat, surfaces};

const FIRST: i32 = 900_000_001;
const DAY: i64 = 86_400_000;
const LOOKED: &str = "card-art-hd/looked.json";
const QUICK: Manners = Manners { pace: Duration::ZERO, again: Duration::from_millis(50) };
const THEN: &str = "Fri, 02 Jan 2026 00:00:00 GMT";

fn picture(color: Color) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((421, 614)).expect("room");
    surface.canvas().clear(color);
    let jpeg = surface.image_snapshot().encode(None, EncodedImageFormat::JPEG, 90).expect("a jpeg");
    jpeg.as_bytes().to_vec()
}

fn small(id: i32) -> String {
    format!("https://pictures.example/cards_small/{id}.jpg")
}

fn large(id: i32) -> String {
    format!("https://pictures.example/cards/{id}.jpg")
}

fn kept(id: i32) -> String {
    format!("pictures/cards_small/{id}.jpg")
}

fn original(id: i32) -> String {
    format!("card-art-hd/{id}.jpg")
}

/// The made-up server: what it has now, whether it is reached, and what it was asked.
#[derive(Default)]
struct Server {
    has: Mutex<HashMap<String, Vec<u8>>>,
    away: Mutex<bool>,
    /// An address it always refuses.
    refuses: Mutex<Option<String>>,
    asked: Mutex<Vec<(String, Option<String>)>>,
}

impl Server {
    fn puts(&self, url: String, bytes: Vec<u8>) {
        self.has.lock().unwrap().insert(url, bytes);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().map(|(url, _)| url.clone()).collect()
    }
}

impl Ways for Server {
    fn may_ask(&self, url: &str) -> bool {
        url.starts_with("https://pictures.example/")
    }

    fn picture(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    /// It has what was put there, changed then; what was not put there has not changed.
    fn newer(&self, url: &str, since: Option<&str>) -> Result<Newer, String> {
        self.asked.lock().unwrap().push((url.to_string(), since.map(str::to_string)));
        if *self.away.lock().unwrap() || self.refuses.lock().unwrap().as_deref() == Some(url) {
            return Err("no network".into());
        }
        let has = self.has.lock().unwrap().get(url).cloned();
        Ok(has.map_or(Newer::Same, |bytes| Newer::Is(bytes, Some(THEN.into()))))
    }
}

fn until(what: &str, mut is: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(began.elapsed() < Duration::from_secs(20), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn now() -> i64 {
    neue_pages::library::now()
}

/// The day so many days from today.
fn in_days(days: i64) -> String {
    dates::iso(now().div_euclid(DAY) + days)
}

/// A folder of pictures kept so many days ago, and the server they came from.
struct Shelf {
    dir: tempfile::TempDir,
    root: DataRoot,
    server: Arc<Server>,
    old: Vec<u8>,
}

impl Shelf {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        Shelf { dir, root, server: Arc::default(), old: picture(Color::RED) }
    }

    fn path(&self, file: &str) -> PathBuf {
        Path::new(self.dir.path()).join("data").join(file)
    }

    fn keeps(&self, file: &str, days_ago: u64) {
        self.root.create_dir(file.rsplit_once('/').expect("a folder").0).expect("made");
        self.root.write(file, &self.old).expect("kept");
        let at = SystemTime::now() - Duration::from_hours(24 * days_ago);
        std::fs::File::options().write(true).open(self.path(file)).expect("open").set_modified(at).expect("dated");
    }

    fn read(&self, file: &str) -> Vec<u8> {
        self.root.read(file).expect("it is here")
    }

    fn looked(&self) -> Looked {
        self.root.read(LOOKED).map(|text| Looked::read(&String::from_utf8_lossy(&text))).unwrap_or_default()
    }

    fn opens(&self, cards: Vec<Card>, large: bool) -> Arc<Library> {
        let ways = Arc::clone(&self.server) as Arc<dyn Ways>;
        let library = Library::open(self.root.clone(), ways, QUICK, Waker::default());
        library.enable(large);
        library.catalogue(&Arc::new(CardIndex::build(cards)));
        library
    }
}

fn card(id: i32, released: Option<String>) -> Card {
    Card {
        id: CardId(id),
        name: format!("Card {id}"),
        image_url: Some(large(id)),
        image_url_small: Some(small(id)),
        tcg_date: released,
        ..Card::default()
    }
}

#[test]
fn both_sizes_of_a_card_newly_out_are_replaced_and_no_other_is_asked_about() {
    let shelf = Shelf::new();
    let (due, far, long_out, none, late) = (FIRST, FIRST + 1, FIRST + 2, FIRST + 3, FIRST + 4);
    let cards = vec![
        card(due, Some(in_days(-3))),
        card(far, Some(in_days(90))),
        card(long_out, Some(in_days(-900))),
        card(none, None),
        card(late, Some(in_days(-90))),
    ];
    for id in [due, far, long_out, none] {
        shelf.keeps(&kept(id), 40);
        shelf.keeps(&original(id), 40);
    }
    shelf.keeps(&kept(late), 20);
    shelf.keeps(&original(late), 20);
    let (new_small, new_large) = (picture(Color::GREEN), picture(Color::BLUE));
    shelf.server.puts(small(due), new_small.clone());
    shelf.server.puts(large(due), new_large.clone());
    let library = shelf.opens(cards, true);
    until("both are written", || shelf.looked().pictures.len() == 2);
    assert_eq!((shelf.read(&kept(due)), shelf.read(&original(due))), (new_small, new_large));
    assert_eq!(shelf.server.asked(), [small(due), large(due)], "one after the other, and no other card's");
    // Asked since a month before it was kept: it may have been an old one when it came.
    let since = shelf.server.asked.lock().unwrap()[0].1.clone().expect("a word");
    assert!(since.ends_with("GMT") && since != THEN, "{since}");
    let looked = shelf.looked();
    assert!(looked.pictures.values().all(|look| look.changed == THEN && now() - look.at < 60_000), "{looked:?}");
    drop(library);
    // Opened again the same day, nothing is asked twice.
    let server = shelf.server.asked().len();
    let _library = shelf.opens(vec![card(due, Some(in_days(-3)))], true);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(shelf.server.asked().len(), server);
}

#[test]
fn a_week_after_the_server_is_asked_by_its_own_word_and_what_has_not_changed_stays() {
    let shelf = Shelf::new();
    shelf.keeps(&kept(FIRST), 30);
    let mut looked = Looked::default();
    looked.looks(&kept(FIRST), now() - 8 * DAY, Some(THEN.into()));
    shelf.root.create_dir("card-art-hd").expect("made");
    shelf.root.write(LOOKED, looked.write().as_bytes()).expect("kept");
    let _library = shelf.opens(vec![card(FIRST, Some(in_days(-3)))], false);
    until("it is asked", || shelf.looked().at(&kept(FIRST)).is_some_and(|at| now() - at < DAY));
    assert_eq!(*shelf.server.asked.lock().unwrap(), [(small(FIRST), Some(THEN.to_string()))]);
    assert_eq!(shelf.read(&kept(FIRST)), shelf.old);
}

/// Where the large pictures are not wanted, none is asked for; one that is here goes with the small one it belonged to.
#[test]
fn the_large_ones_are_left_alone_where_they_are_not_wanted() {
    let shelf = Shelf::new();
    for id in [FIRST, FIRST + 1] {
        shelf.keeps(&kept(id), 40);
        shelf.keeps(&original(id), 40);
        shelf.server.puts(large(id), picture(Color::BLUE));
    }
    shelf.server.puts(small(FIRST), picture(Color::GREEN));
    let _library = shelf.opens(vec![card(FIRST, Some(in_days(-3))), card(FIRST + 1, Some(in_days(-3)))], false);
    until("both are asked about", || shelf.looked().pictures.len() == 2);
    assert_eq!(shelf.server.asked(), [small(FIRST), small(FIRST + 1)]);
    assert!(!shelf.path(&original(FIRST)).exists(), "it is no longer the card's picture");
    assert_eq!(shelf.read(&original(FIRST + 1)), shelf.old);
}

#[test]
fn what_is_no_picture_takes_no_pictures_place_and_with_no_network_it_waits() {
    let shelf = Shelf::new();
    shelf.keeps(&kept(FIRST), 40);
    // It begins as one, and is cut off.
    let whole = picture(Color::GREEN);
    shelf.server.puts(small(FIRST), [vec![0xff, 0xd8], vec![0; 4096]].concat());
    let library = shelf.opens(vec![card(FIRST, Some(in_days(-3)))], false);
    until("it is asked about", || shelf.looked().pictures.len() == 1);
    assert_eq!(shelf.read(&kept(FIRST)), shelf.old);
    drop(library);
    let shelf = Shelf::new();
    shelf.keeps(&kept(FIRST), 40);
    shelf.server.puts(small(FIRST), whole);
    *shelf.server.away.lock().unwrap() = true;
    let _library = shelf.opens(vec![card(FIRST, Some(in_days(-3)))], false);
    until("it is tried", || !shelf.server.asked().is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(shelf.server.asked().len(), 1, "and not again and again");
    assert_eq!((shelf.looked().pictures.len(), shelf.read(&kept(FIRST))), (0, shelf.old.clone()));
}

/// What is on screen is wanted with the large pictures on or off; off, nobody fetches it, and the small ones are asked about all the same.
#[test]
fn a_deck_on_screen_holds_nothing_up_where_the_large_ones_are_not_wanted() {
    let shelf = Shelf::new();
    shelf.keeps(&kept(FIRST), 40);
    let newly = card(FIRST, Some(in_days(-3)));
    let ways = Arc::clone(&shelf.server) as Arc<dyn Ways>;
    let library = Library::open(shelf.root.clone(), ways, QUICK, Waker::default());
    library.want([&newly, &card(FIRST + 1, None)]);
    library.catalogue(&Arc::new(CardIndex::build(vec![newly])));
    until("it is asked about", || shelf.looked().pictures.len() == 1);
    assert_eq!(shelf.server.asked(), [small(FIRST)]);
}

#[test]
fn one_that_is_always_refused_holds_up_no_other() {
    let shelf = Shelf::new();
    let cards: Vec<Card> = (0..3).map(|n| card(FIRST + n, Some(in_days(-3)))).collect();
    for card in &cards {
        shelf.keeps(&kept(card.id.0), 40);
    }
    shelf.keeps(&original(FIRST), 40);
    *shelf.server.refuses.lock().unwrap() = Some(small(FIRST));
    // What is an hour in the app is a tenth of a second and a bit here.
    let quick = Manners { pace: Duration::ZERO, again: Duration::from_millis(1) };
    let ways = Arc::clone(&shelf.server) as Arc<dyn Ways>;
    let library = Library::open(shelf.root.clone(), ways, quick, Waker::default());
    library.catalogue(&Arc::new(CardIndex::build(cards)));
    until("the others are asked about", || shelf.looked().pictures.len() == 2);
    assert_eq!(shelf.server.asked()[..3], [small(FIRST), small(FIRST + 1), small(FIRST + 2)]);
    // With no new small one here, the large one that is stays.
    assert_eq!((shelf.read(&kept(FIRST)), shelf.read(&original(FIRST))), (shelf.old.clone(), shelf.old.clone()));
}

// ---- in the window

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

/// The scene's window with its cards' pictures on the made-up server; none of them out in English lately.
fn window((form, size, density): (Form, (i32, i32), f32)) -> (Window, Arc<Server>, i32) {
    let mut w = Window::bare(form, size, density);
    let had = w.hands.app.builder.cards.cards().to_vec();
    let told = |card: Card| {
        let id = card.id.0;
        Card { image_url: Some(large(id)), image_url_small: Some(small(id)), tcg_date: None, ..card }
    };
    w.hands.app.builder.renew_pool(CardIndex::build(had.into_iter().map(told).collect()));
    w.hands.app.update_settings(|s| {
        s.start.seen = "1.0.0".into();
        s.hd_art = false;
    });
    let server = Arc::new(Server::default());
    let id = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    w.settled();
    (w, server, id.0)
}

fn opened(w: &mut Window, server: &Arc<Server>) {
    let ways = Arc::clone(server) as Arc<dyn Ways>;
    assert!(art_library::opened_by(&mut w.hands.app, ways, QUICK).is_some());
    w.settled();
}

fn said(w: &mut Window, words: &str) {
    until(words, || {
        w.hands.clock += 20;
        w.settled();
        w.hands.app.notes.said().is_some_and(|note| note.words().contains(words))
    });
}

#[test]
fn a_press_gets_the_picture_again_and_says_what_came_of_it() {
    let (mut w, server, id) = window(DESK);
    assert!(!w.has("art:again"), "with nobody to ask there is no button");
    opened(&mut w, &server);
    let name = w.hands.app.builder.cards.by_id(CardId(id)).expect("a card").name.clone();
    let root = w.hands.app.folder.clone().expect("a folder");
    w.click("art:again");
    assert_eq!(w.why_not("art:again").as_deref(), Some("Asking for it"));
    said(&mut w, &format!("There is no newer picture of {name}"));
    assert_eq!(w.why_not("art:again"), None);
    assert_eq!(*server.asked.lock().unwrap(), [(small(id), None)], "for what there is, and the large one is not here");
    // A newer one is drawn at once, and is in its file.
    let new = picture(Color::GREEN);
    server.puts(small(id), new.clone());
    w.click("art:again");
    said(&mut w, &format!("{name} has a newer picture now"));
    assert_eq!(root.read(&kept(id)).expect("kept"), new);
    let drawn = w.hands.app.faces.original(id).expect("a picture").peek_pixels().expect("pixels").get_color((20, 20));
    assert!(drawn.g() > drawn.r() && drawn.g() > drawn.b(), "{drawn:?}");
    *server.away.lock().unwrap() = true;
    w.click("art:again");
    said(&mut w, "could not be reached");
    assert_eq!(root.read(&kept(id)).expect("kept"), new);
}

#[test]
fn a_picture_of_the_persons_own_is_never_asked_for_nor_written_over() {
    let (mut w, server, id) = window(DESK);
    let own = picture(Color::YELLOW);
    let card = w.hands.app.builder.cards.by_id(CardId(id)).expect("a card").clone();
    let choice = neue_pages::own_art::keep(&mut w.hands.app, id, &own, 5).expect("kept");
    neue_pages::own_art::choose(&mut w.hands.app, &card, choice);
    opened(&mut w, &server);
    server.puts(small(id), picture(Color::GREEN));
    assert_eq!(w.why_not("art:again").as_deref(), Some("This picture is your own"));
    art_library::again(&mut w.hands.app, &card);
    std::thread::sleep(Duration::from_millis(100));
    w.settled();
    assert!(server.asked().is_empty());
    let root = w.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.read(&format!("custom-art/{id}/5.jpg")).expect("it is here"), own);
}

#[test]
fn a_card_opened_large_on_a_phone_has_the_button_too() {
    let (mut w, server, id) = window(PHONE);
    opened(&mut w, &server);
    w.hands.app.desk.viewing = None;
    w.key("space");
    w.settled();
    let mut down = 0.0;
    until("the button", || {
        down += 200.0;
        w.hands.app.scrolls.insert("scroll:viewer".to_string(), down);
        w.settled();
        (300.0..2_000.0).contains(&w.at("art:again").1)
    });
    w.tap("art:again");
    said(&mut w, "There is no newer picture of");
    assert_eq!(server.asked(), [small(id)]);
}

#[test]
fn what_is_remembered_of_it_stays_on_this_device() {
    use neue_core::backup::paths::{Route, route};
    assert_eq!(route(LOOKED), Route::None);
    assert!(http_date(now()).ends_with(" GMT"));
}
