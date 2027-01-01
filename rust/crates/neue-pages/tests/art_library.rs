//! Every card's full-size picture (`neue_pages::art_library`), fetched from a made-up server in this process: what is first,
//! how fast, what is kept and what is not, what it says of itself, and where it is drawn.

use neue_pages_common as common;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use common::said::stored;
use common::window::Window;
use neue_core::ai::report::book::guide_book;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::present::present_model::{Element, Slide};
use neue_core::search::card_index::CardIndex;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::start::start_steps::StartStep;
use neue_core::stored::generated::{PrepDoc, WebLibrary};
use neue_pages::art_library::{self, FOLDER, Library, Manners, Told, Ways};
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::menus::Ask;
use neue_pages::present::holder::Presentations;
use neue_pages::shell::{PageId, Waker};
use neue_pages::{shot, showcase, start};
use neue_profile::DataRoot;
use neue_store::prefs;
use skia_safe::{Color, EncodedImageFormat, Image, surfaces};

const FIRST: i32 = 900_000_001;

/// An original: 813 by 1185, of one colour.
fn original(color: Color) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((813, 1185)).expect("room");
    surface.canvas().clear(color);
    let jpeg = surface.image_snapshot().encode(None, EncodedImageFormat::JPEG, 90).expect("a jpeg");
    jpeg.as_bytes().to_vec()
}

fn url(id: i32) -> String {
    format!("https://pictures.example/cards/{id}.jpg")
}

/// What the made-up server answers for a picture.
#[derive(Clone)]
enum Answer {
    Is(Vec<u8>),
    Nowhere,
    Refuses,
}

#[derive(Default)]
struct Kept {
    answers: HashMap<String, Answer>,
    asked: Vec<(String, Instant)>,
    /// Nothing is answered while it is, but for so many.
    shut: bool,
    lets: usize,
    /// How many are being answered now, and the most there ever were.
    now: usize,
    most: usize,
}

/// The made-up server, and the network to it.
struct Server {
    kept: Mutex<Kept>,
    opens: Condvar,
    picture: Vec<u8>,
    allows: Mutex<HashSet<String>>,
}

impl Server {
    fn new() -> Arc<Self> {
        let picture = original(Color::BLUE);
        let (kept, opens) = (Mutex::default(), Condvar::new());
        Arc::new(Server { kept, opens, picture, allows: Mutex::default() })
    }

    fn answers(&self, id: i32, answer: Answer) {
        self.kept.lock().unwrap().answers.insert(url(id), answer);
    }

    fn shut(&self, shut: bool) {
        self.kept.lock().unwrap().shut = shut;
        self.opens.notify_all();
    }

    /// Shut, it answers `more` all the same.
    fn lets(&self, more: usize) {
        self.kept.lock().unwrap().lets += more;
        self.opens.notify_all();
    }

    /// The numbers of the pictures asked for, in the order they were.
    fn asked(&self) -> Vec<i32> {
        let number = |url: &str| url.rsplit('/').next().unwrap().trim_end_matches(".jpg").parse::<i32>().unwrap();
        self.kept.lock().unwrap().asked.iter().map(|(url, _)| number(url)).collect()
    }
}

impl Ways for Server {
    fn may_ask(&self, url: &str) -> bool {
        url.starts_with("https://pictures.example/") || self.allows.lock().unwrap().contains(url)
    }

    fn picture(&self, url: &str) -> Result<Option<Vec<u8>>, String> {
        let mut kept = self.kept.lock().unwrap();
        kept.asked.push((url.to_string(), Instant::now()));
        kept.now += 1;
        kept.most = kept.most.max(kept.now);
        let mut kept = self.opens.wait_while(kept, |kept| kept.shut && kept.lets == 0).unwrap();
        kept.lets = kept.lets.saturating_sub(1);
        kept.now -= 1;
        match kept.answers.get(url).cloned() {
            None => Ok(Some(self.picture.clone())),
            Some(Answer::Is(bytes)) => Ok(Some(bytes)),
            Some(Answer::Nowhere) => Ok(None),
            Some(Answer::Refuses) => Err("503".into()),
        }
    }
}

thread_local! {
    /// Whether the made-up phone's network costs nothing.
    static FREE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

const QUICK: Manners = Manners { pace: Duration::ZERO, again: Duration::from_millis(150) };

/// `n` made-up cards, each with an original on the made-up server.
fn cards(n: i32) -> Vec<Card> {
    let app = common::scene();
    let one = app.builder.cards.by_id(CardId(FIRST)).expect("a card").clone();
    (0..n).map(|i| Card { id: CardId(FIRST + i), image_url: Some(url(FIRST + i)), ..one.clone() }).collect()
}

fn pool(cards: &[Card]) -> Arc<CardIndex> {
    Arc::new(CardIndex::build(cards.to_vec()))
}

fn ids(cards: &[Card]) -> Vec<i32> {
    cards.iter().map(|card| card.id.0).collect()
}

/// A folder of its own and the library in it.
struct Shelf {
    dir: tempfile::TempDir,
    server: Arc<Server>,
    library: Arc<Library>,
}

impl Shelf {
    fn new() -> Self {
        Self::with(QUICK, |_| {})
    }

    /// Its folder as `before` leaves it when it opens.
    fn with(manners: Manners, before: impl FnOnce(&Path)) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir(FOLDER).expect("made");
        before(&dir.path().join("data").join(FOLDER));
        let server = Server::new();
        let library = Library::open(root, Arc::clone(&server) as Arc<dyn Ways>, manners, Waker::default());
        Shelf { dir, server, library }
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("data").join(FOLDER)
    }

    fn files(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.folder()).expect("the folder");
        let mut names: Vec<String> = all.map(|one| one.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    fn until(&self, what: &str, is: impl Fn(&Told) -> bool) -> Told {
        until(what, || Some(self.library.told()).filter(|told| is(told)))
    }
}

/// `is`, once it is; it is looked for for a while and no longer.
fn until<T>(what: &str, mut is: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(it) = is() {
            return it;
        }
        assert!(began.elapsed() < Duration::from_mins(1), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Long enough for what would come to have come.
fn a_while() {
    std::thread::sleep(Duration::from_millis(120));
}

#[test]
fn the_whole_pool_is_fetched_in_its_own_order_each_once_and_kept() {
    let shelf = Shelf::new();
    let all = cards(12);
    shelf.library.catalogue(&pool(&all));
    a_while();
    assert!(shelf.server.asked().is_empty(), "nothing is asked for before it is turned on");
    assert_eq!((shelf.library.told().count.total, shelf.library.told().running), (12, false));

    shelf.library.enable(true);
    let told = shelf.until("all of them", |told| told.count.complete());
    assert_eq!((told.count.have, told.count.unavailable, told.count.total, told.running), (12, 0, 12, false));
    assert_eq!(told.count.bytes, 12 * i64::try_from(shelf.server.picture.len()).unwrap());
    let mut asked = shelf.server.asked();
    asked.sort_unstable();
    assert_eq!(asked, ids(&all), "each once");
    assert_eq!(shelf.files(), ids(&all).iter().map(|id| format!("{id}.jpg")).collect::<Vec<_>>());
    assert_eq!(shelf.library.read(FIRST).as_deref(), Some(shelf.server.picture.as_slice()));
}

#[test]
fn what_is_on_screen_goes_before_the_rest_the_first_of_it_first() {
    let shelf = Shelf::new();
    let all = cards(40);
    shelf.server.shut(true);
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&all));
    until("four are out", || (shelf.server.asked().len() == 4).then_some(()));
    // A picture of the person's own has a number below nought, and is here already.
    let own = Card { id: CardId(-3), ..all[0].clone() };
    shelf.library.want([&all[30], &own, &all[31], &all[32]]);
    shelf.library.want([&all[20]]);
    // The one more goes first: two are answered, so two are taken, and which of the two asks first is the system's to say.
    let mut before = 4;
    for next in [[20, 30], [31, 32]] {
        shelf.server.lets(2);
        until("two more are out", || (shelf.server.asked().len() == before + 2).then_some(()));
        let asked = shelf.server.asked();
        let next = HashSet::from(next.map(|i: usize| all[i].id.0));
        assert_eq!(asked[before..].iter().copied().collect::<HashSet<_>>(), next, "{asked:?}");
        before += 2;
    }
    shelf.server.shut(false);
    shelf.until("all of them", |told| told.count.complete());
    let asked = shelf.server.asked();
    assert_eq!(asked.len(), 40, "none twice");
    assert!(!asked.contains(&-3));
}

#[test]
fn four_at_a_time_each_begun_a_while_after_the_last() {
    let pace = Duration::from_millis(30);
    let shelf = Shelf::with(Manners { pace, ..QUICK }, |_| {});
    shelf.server.shut(true);
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&cards(12)));
    // The fourth asked for, however long that takes, a fifth would come a while after it.
    until("four", || (shelf.server.asked().len() >= 4).then_some(()));
    a_while();
    a_while();
    assert_eq!(shelf.server.asked().len(), 4, "four and no more");
    shelf.server.shut(false);
    shelf.until("all of them", |told| told.count.complete());
    let kept = shelf.server.kept.lock().unwrap();
    assert_eq!(kept.most, 4);
    let (first, last) = (kept.asked[0].1, kept.asked[11].1);
    // Each waits for its own turn, so the last begins no sooner than eleven of them after the first.
    assert!(last - first + Duration::from_millis(5) >= pace * 11, "{:?}", last - first);
}

#[test]
fn the_manners_are_the_kotlin_apps() {
    let manners = Manners::default();
    assert_eq!((manners.pace, manners.again), (Duration::from_millis(90), Duration::from_secs(30)));
}

#[test]
fn one_there_is_no_original_of_is_settled_and_the_library_whole_without_it() {
    let shelf = Shelf::new();
    let mut all = cards(6);
    shelf.server.answers(FIRST, Answer::Nowhere);
    // A page of an error, and a picture too small to be one.
    shelf.server.answers(FIRST + 1, Answer::Is(b"<html>".repeat(1_000)));
    shelf.server.answers(FIRST + 2, Answer::Is(vec![0xff, 0xd8, 0xff]));
    all[3].image_url = Some("https://elsewhere.example/3.jpg".into());
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&all));
    let told = shelf.until("whole", |told| told.count.complete());
    assert_eq!((told.count.have, told.count.unavailable, told.problem), (2, 4, None));
    assert!(!told.running);
    assert_eq!(shelf.files().len(), 2, "nothing of an error is kept");
    assert!(shelf.server.kept.lock().unwrap().asked.iter().all(|(url, _)| url.contains("pictures.example")));
    // Known to be nowhere, it is not asked for again in this run.
    let before = shelf.server.asked().len();
    shelf.library.want(&all);
    a_while();
    assert_eq!(shelf.server.asked().len(), before);
}

#[test]
fn with_no_network_it_says_so_and_goes_on_by_itself_when_there_is_one() {
    let shelf = Shelf::new();
    let all = cards(3);
    for card in &all {
        shelf.server.answers(card.id.0, Answer::Refuses);
    }
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&all));
    let told = shelf.until("a problem", |told| told.problem.is_some());
    assert_eq!((told.problem, told.count.have, told.running), (Some("Waiting for the network"), 0, true));
    until("again", || (shelf.server.asked().len() >= 6).then_some(()));
    let asked = shelf.server.kept.lock().unwrap().asked.clone();
    for card in &all {
        let times: Vec<Instant> = asked.iter().filter(|(to, _)| *to == url(card.id.0)).map(|(_, at)| *at).collect();
        assert!(times.windows(2).all(|two| two[1] - two[0] >= QUICK.again), "it does not ask again at once: {times:?}");
    }
    shelf.server.kept.lock().unwrap().answers.clear();
    let told = shelf.until("whole", |told| told.count.complete());
    assert_eq!(told.problem, None);
}

#[test]
fn download_all_waits_no_longer_for_the_network() {
    let shelf = Shelf::with(Manners { again: Duration::from_mins(10), ..QUICK }, |_| {});
    let all = cards(8);
    for card in &all {
        shelf.server.answers(card.id.0, Answer::Refuses);
    }
    shelf.library.download_all();
    shelf.library.catalogue(&pool(&all));
    a_while();
    assert!(shelf.server.asked().is_empty(), "turned off, it fetches nothing though asked for");
    shelf.library.enable(true);
    until("four wait", || (shelf.server.asked().len() == 4).then_some(()));
    a_while();
    assert_eq!(shelf.server.asked().len(), 4);
    shelf.server.kept.lock().unwrap().answers.clear();
    shelf.library.download_all();
    let told = shelf.until("whole", |told| told.count.complete());
    assert_eq!((told.problem, told.count.have), (None, 8));
}

#[test]
fn turned_off_it_stops_at_the_picture_in_hand_and_what_is_here_is_still_read() {
    let shelf = Shelf::new();
    let all = cards(20);
    shelf.server.shut(true);
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&all));
    until("four are out", || (shelf.server.asked().len() == 4).then_some(()));
    shelf.library.enable(false);
    assert!(!shelf.library.told().running);
    shelf.server.shut(false);
    let told = shelf.until("the four", |told| told.count.have == 4);
    a_while();
    assert_eq!((shelf.server.asked().len(), told.running), (4, false));
    let here: Vec<i32> = ids(&all).into_iter().filter(|id| shelf.library.has(*id)).collect();
    assert_eq!(here.len(), 4);
    assert!(shelf.library.read(here[0]).is_some());
    shelf.library.enable(true);
    shelf.until("whole", |told| told.count.complete());
    assert_eq!(shelf.server.asked().len(), 20, "it goes on where it stopped");
}

#[test]
fn an_app_closed_in_the_middle_goes_on_with_what_is_not_here() {
    let shelf = Shelf::with(QUICK, |folder| {
        std::fs::write(folder.join(format!("{FIRST}.jpg")), vec![1; 5_000]).unwrap();
        // Written by an app that is gone; and what is no picture of a card's.
        std::fs::write(folder.join(format!("{}.jpg.writing-1-7", FIRST + 1)), vec![1; 700]).unwrap();
        std::fs::write(folder.join(format!("{}.jpg.part", FIRST + 2)), vec![1; 700]).unwrap();
        std::fs::write(folder.join("words.txt"), "kept").unwrap();
        std::fs::write(folder.join("x.jpg"), "kept").unwrap();
    });
    let told = until("the folder is read", || Some(shelf.library.told()).filter(|told| told.count.bytes > 0));
    assert_eq!(told.count.bytes, 5_000);
    assert!(shelf.library.has(FIRST) && !shelf.library.has(FIRST + 1));
    assert_eq!(shelf.files(), [format!("{FIRST}.jpg"), "words.txt".into(), "x.jpg".into()]);
    shelf.library.catalogue(&pool(&cards(3)));
    shelf.library.enable(true);
    let told = shelf.until("whole", |told| told.count.complete());
    assert_eq!(told.count.have, 3);
    let mut asked = shelf.server.asked();
    asked.sort_unstable();
    assert_eq!(asked, [FIRST + 1, FIRST + 2]);
}

#[test]
fn one_taken_away_by_somebody_is_fetched_again_in_its_turn() {
    let shelf = Shelf::new();
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&cards(2)));
    shelf.until("whole", |told| told.count.complete());
    std::fs::remove_file(shelf.folder().join(format!("{FIRST}.jpg"))).unwrap();
    assert_eq!(shelf.library.read(FIRST), None);
    assert_eq!(shelf.library.told().count.have, 1);
    shelf.library.download_all();
    shelf.until("whole again", |told| told.count.complete());
    assert_eq!(shelf.server.asked().len(), 3);
}

#[test]
fn one_asked_for_now_is_here_when_it_is_answered() {
    let shelf = Shelf::new();
    let address = url(FIRST);
    assert_eq!(shelf.library.ensure(FIRST, Some(&address)).as_ref(), Some(&shelf.server.picture));
    assert_eq!(shelf.library.ensure(FIRST, Some(&address)).as_ref(), Some(&shelf.server.picture));
    assert_eq!(shelf.server.asked(), [FIRST], "read from the disk the second time, though it is turned off");
    assert_eq!(shelf.library.ensure(FIRST + 1, None), None);
    shelf.server.answers(FIRST + 2, Answer::Refuses);
    assert_eq!(shelf.library.ensure(FIRST + 2, Some(&url(FIRST + 2))), None);
    shelf.server.kept.lock().unwrap().answers.clear();
    assert!(shelf.library.ensure(FIRST + 2, Some(&url(FIRST + 2))).is_some(), "no answer settles nothing");
}

#[test]
fn a_card_that_stands_twice_in_the_pool_counts_twice() {
    let shelf = Shelf::new();
    let mut all = cards(3);
    all.push(all[0].clone());
    shelf.library.enable(true);
    shelf.library.catalogue(&pool(&all));
    let told = shelf.until("whole", |told| told.count.complete());
    assert_eq!((told.count.have, told.count.total), (4, 4));
    assert_eq!(shelf.server.asked().len(), 3);
    // The pool brought up to date: what is here is counted against the new one.
    shelf.library.catalogue(&pool(&cards(2)));
    assert_eq!((shelf.library.told().count.have, shelf.library.told().count.total), (2, 2));
}

// ---- in the window

/// The made-up scene's window, its cards' pictures on the made-up server.
struct Drawn {
    w: Window,
    server: Arc<Server>,
}

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

impl Drawn {
    fn over((form, size, density): (Form, (i32, i32), f32), sets: impl FnOnce(&mut Window, &Server)) -> Self {
        let mut w = Window::bare(form, size, density);
        let server = Server::new();
        let had = w.hands.app.builder.cards.cards().to_vec();
        let told = |card: Card| Card { image_url: Some(url(card.id.0)), ..card };
        w.hands.app.builder.renew_pool(CardIndex::build(had.into_iter().map(told).collect()));
        // Somebody who has been here before, and is past the setup's step about them.
        w.hands.app.update_settings(|s| s.start.seen = "1.0.0".into());
        sets(&mut w, &server);
        let ways = Arc::clone(&server) as Arc<dyn Ways>;
        assert!(art_library::opened_by(&mut w.hands.app, ways, QUICK).is_some());
        w.settled();
        Drawn { w, server }
    }

    fn desk() -> Self {
        Self::over(DESK, |_, _| {})
    }

    fn told(&self) -> Told {
        art_library::told(&self.w.hands.app).expect("a library").clone()
    }

    /// A tick and a frame, as the window has them: what the frame drew is what is wanted.
    fn settled(&mut self) {
        self.w.hands.clock += 20;
        self.w.hands.app.faces.frame();
        self.w.settled();
        self.w.hands.app.faces.settle();
    }

    fn until(&mut self, what: &str, is: impl Fn(&Self) -> bool) {
        until(what, || {
            self.settled();
            is(self).then_some(())
        });
    }

    /// So much later, with somebody there.
    fn later(&mut self, ms: i64) {
        self.w.hands.clock += ms;
        self.w.hands.dispatch(Input::Moved(10.0, 10.0));
        self.settled();
    }

    fn library(&self) -> &Arc<Library> {
        art_library::library(&self.w.hands.app).expect("a library")
    }
}

#[test]
fn the_card_read_the_deck_and_the_search_are_first() {
    let deck = [CardId(900_000_050), CardId(900_000_051), CardId(900_000_050)];
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.builder.deck = Deck { main: deck.to_vec(), extra: vec![CardId(900_000_055)], side: Vec::new() };
        w.hands.app.builder.selection = Some(Selection::InDeck(deck[1], DeckSection::Main, 1));
        server.shut(true);
    });
    until("four are out", || (one.server.asked().len() == 4).then_some(()));
    one.server.shut(false);
    one.until("whole", |one| one.told().count.complete());
    let asked = one.server.asked();
    let found = one.w.hands.app.builder.results().0[0].id.0;
    // Taken in this order, by four threads at once: which of the four asks first is the system's to say.
    let first = HashSet::from([900_000_051, 900_000_050, 900_000_055, found]);
    assert_eq!(asked[..4].iter().copied().collect::<HashSet<_>>(), first, "{asked:?}");
}

/// A talk about the pool's last cards, which the library would come to last. Shown or written out, theirs are taken next: a card on
/// the slide after this one is drawn large the moment it is turned to.
#[test]
fn the_cards_of_a_show_and_of_an_export_go_before_the_rest_of_the_library() {
    for how in ["shown", "written out"] {
        let mut one = Drawn::over(DESK, |_, server| server.shut(true));
        let pool: Vec<i32> = one.w.hands.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
        let talk = [pool[pool.len() - 2], pool[pool.len() - 1], pool[pool.len() - 3]];
        let of = |id: &str, cards: &[i32]| {
            let fan =
                Element { cards: cards.to_vec(), ..Element::placed("c", Element::CARD, 100.0, 100.0, 200.0, 290.0) };
            Slide { elements: vec![fan], ..Slide::new(id) }
        };
        one.w.go(PageId::Present);
        one.until("Present read", |one| one.w.hands.app.held::<Presentations>().is_some_and(|present| present.loaded));
        one.w.click("present:new");
        one.w.click("presentnew:blank");
        one.w.hands.app.with(|present: &mut Presentations, _| {
            present.edit("Test", None, |mut p, _| {
                p.slides = vec![of("one", &talk[..1]), of("two", &talk[1..])];
                p
            });
            present.seal();
        });
        until("four are out", || (one.server.asked().len() == 4).then_some(()));
        if how == "shown" {
            one.w.key("f5");
        } else {
            one.w.click("present:bar:export");
            one.w.click("menu:export:pdf");
        }
        one.server.lets(talk.len());
        until("as many more", || (one.server.asked().len() == 4 + talk.len()).then_some(()));
        let next: HashSet<i32> = one.server.asked()[4..].iter().copied().collect();
        assert_eq!(next, HashSet::from(talk), "{how}: {:?}", one.server.asked());
        one.server.shut(false);
    }
}

#[test]
fn every_card_is_drawn_from_its_original_once_it_is_here() {
    let mut one = Drawn::over(DESK, |_, server| server.shut(true));
    let slot = one.w.hands.middle("card:main:5");
    let blue = |one: &mut Drawn| {
        let painted = picture(one);
        let (x, y) = (slot.0 as i32, slot.1 as i32);
        let color = painted.peek_pixels().expect("pixels").get_color((x, y));
        color.b() > 200 && color.r() < 60 && color.g() < 60
    };
    assert!(!blue(&mut one), "the small picture while there is no other");
    one.server.shut(false);
    one.until("the originals are here", |one| one.told().count.complete());
    until("drawn from it", || {
        one.settled();
        blue(&mut one).then_some(())
    });
    // Turned off, what is here is still drawn.
    one.w.hands.app.update_settings(|s| s.hd_art = false);
    one.w.settled();
    one.w.hands.clock += 1_000;
    one.w.settled();
    assert!(blue(&mut one));
}

/// Settings opened on what there is without a network.
fn offline(w: &mut Window) {
    w.go(PageId::Settings);
    let place = SettingsTopic::ENTRIES.iter().position(|topic| *topic == SettingsTopic::Offline).expect("a topic");
    w.click(&format!("settings:family:{}", SettingsTopic::Offline.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

#[test]
fn an_original_of_a_card_on_screen_has_the_window_drawn_again_by_itself() {
    // One picture of a large pool: no figure changes with it.
    let mut one = Drawn::over(DESK, |w, server| {
        let first = w.hands.app.builder.deck.main[0];
        let alone =
            |card: &Card| Card { image_url: card.image_url.clone().filter(|_| card.id == first), ..card.clone() };
        let cards: Vec<Card> = w.hands.app.builder.cards.cards().iter().map(alone).collect();
        let more = (0..1_000).map(|i| Card { id: CardId(FIRST + 1_000 + i), image_url: None, ..cards[1].clone() });
        w.hands.app.builder.renew_pool(CardIndex::build(cards.iter().cloned().chain(more).collect()));
        server.shut(true);
    });
    one.settled();
    let library = Arc::clone(one.library());
    let id = one.w.hands.app.builder.deck.main[0].0;
    // The tick as the window has it, with nothing drawn that it does not ask for.
    let quiet = |one: &mut Drawn| {
        one.w.hands.clock += 20;
        let drawn = one.w.hands.dispatch(Input::Tick).redraw;
        if drawn {
            one.w.hands.app.faces.settle();
        }
        drawn
    };
    until("begun", || (one.server.asked().len() == 1).then_some(()));
    quiet(&mut one);
    assert!(!quiet(&mut one), "nothing came");
    let folder = one.w.dir.path().join("data").join(FOLDER);
    assert!(!folder.join(format!("{id}.jpg")).exists());
    one.server.shut(false);
    until("here", || library.has(id).then_some(()));
    until("drawn from it", || {
        quiet(&mut one);
        one.w.hands.app.faces.has_sharp(id).then_some(())
    });
}

#[test]
fn a_card_whose_original_could_not_be_had_is_drawn_from_it_once_it_comes() {
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.update_settings(|s| s.hd_art = false);
        for card in w.hands.app.builder.cards.cards() {
            server.answers(card.id.0, Answer::Refuses);
        }
    });
    let deck: Vec<i32> = one.w.hands.app.builder.deck.main.iter().map(|id| id.0).collect();
    one.w.hands.app.faces.pose(deck.clone());
    one.until("known to be nowhere", |one| one.w.hands.app.faces.all_posed());
    one.w.hands.app.faces.pose(Vec::new());
    one.server.kept.lock().unwrap().answers.clear();
    one.w.hands.app.update_settings(|s| s.hd_art = true);
    one.until("sharp", |one| deck.iter().all(|id| one.w.hands.app.faces.has_sharp(*id)));
}

/// A card worn with another of its artworks (`CardArt.show`): that one's original is fetched, at its own address, and drawn.
#[test]
fn a_card_worn_with_another_artwork_has_that_ones_original() {
    let other = 900_100_001;
    let own = |w: &mut Window, server: &Server| {
        let first = w.hands.app.builder.deck.main[0];
        let with = |card: &Card| {
            let alternate_ids = if card.id == first { vec![first, CardId(other)] } else { card.alternate_ids.clone() };
            Card { alternate_ids, ..card.clone() }
        };
        let cards = w.hands.app.builder.cards.cards().iter().map(with).collect();
        w.hands.app.builder.renew_pool(CardIndex::build(cards));
        w.hands.app.update_settings(|s| s.arts.0 = [(first.0, other)].into_iter().collect());
        server.answers(first.0, Answer::Nowhere);
    };
    let mut one = Drawn::over(DESK, own);
    one.until("whole", |one| one.told().count.complete());
    one.until("drawn from it", |one| one.w.hands.app.faces.has_sharp(other));
    assert_eq!(one.server.asked().iter().filter(|id| **id == other).count(), 1);
    // The deck's picture asks for it though nothing else does.
    let mut one = Drawn::over(DESK, |w, server| {
        own(w, server);
        w.hands.app.update_settings(|s| s.hd_art = false);
    });
    shot::take(&mut one.w.hands.app);
    one.until("asked for", |one| one.server.asked().contains(&other));
}

/// A card whose small picture could not be had shows its original, and not its name over it.
#[test]
fn a_card_drawn_from_its_original_never_says_that_it_has_no_picture() {
    let stranger = CardId(900_200_001);
    let mut one = Drawn::over(DESK, |w, _| {
        let mut cards = w.hands.app.builder.cards.cards().to_vec();
        cards.push(Card { id: stranger, image_url: Some(url(stranger.0)), ..cards[0].clone() });
        w.hands.app.builder.renew_pool(CardIndex::build(cards));
        w.hands.app.builder.deck.main[0] = stranger;
        w.hands.app.update_settings(|s| s.foil = "off".into());
    });
    one.until("drawn from it", |one| one.w.hands.app.faces.has_sharp(stranger.0));
    one.until("whole", |one| one.told().count.complete());
    // The middle of the card alone, where the name would be: its neighbours may still be on their way.
    let pixels = |one: &mut Drawn| {
        one.settled();
        let shot = picture(one);
        let info = skia_safe::ImageInfo::new_n32_premul((40, 40), None);
        let mut bytes = vec![0; 40 * 40 * 4];
        let (x, y) = one.w.hands.middle("card:main:0");
        let from = (x as i32 - 20, y as i32 - 20);
        assert!(shot.read_pixels(&info, &mut bytes, 160, from, skia_safe::image::CachingHint::Allow));
        bytes
    };
    let before = pixels(&mut one);
    one.w.hands.app.faces.fail(stranger.0);
    assert!(one.w.hands.app.faces.failed(stranger.0));
    one.w.hands.lay_out();
    assert!(before == pixels(&mut one), "nothing is said over it");
}

/// The window as it is painted.
fn picture(one: &mut Drawn) -> Image {
    let (width, height) = one.w.hands.size;
    let mut surface = surfaces::raster_n32_premul((width, height)).expect("room");
    one.w.hands.page.paint(surface.canvas());
    surface.image_snapshot()
}

#[test]
fn the_setting_starts_and_stops_it_and_its_row_says_how_far_it_is() {
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.update_settings(|s| s.hd_art = false);
        server.answers(FIRST, Answer::Nowhere);
    });
    offline(&mut one.w);
    a_while();
    assert!(one.server.asked().is_empty());
    let said = |one: &Drawn| art_library::described(&one.w.hands.app);
    one.until("counted", |one| one.told().count.total == 60);
    assert_eq!(said(&one), "0 of 60 \u{b7} 0 MB \u{b7} off");
    assert!(one.w.has("settings:art:all") && one.w.has("settings:art:folder"));

    one.w.click("settings:art:on:on");
    assert!(one.w.hands.app.settings().hd_art);
    one.until("whole", |one| one.told().count.complete());
    assert_eq!((one.told().count.have, one.told().count.unavailable), (59, 1));
    assert!(said(&one).starts_with("60 of 60 \u{b7} ") && said(&one).ends_with(" \u{b7} every card"), "{}", said(&one));
    assert!(!one.w.has("settings:art:all"), "there is nothing left to download");

    one.w.click("settings:art:folder");
    let asked: Vec<Ask> = std::mem::take(&mut one.w.hands.app.asked);
    // The folder is held by its whole name, which a temporary folder's own is not on Windows and the Mac.
    let folder = one.w.dir.path().join("data").join(FOLDER).canonicalize().expect("a folder");
    let whole = |path: &Path| path.canonicalize().is_ok_and(|path| path == folder);
    assert!(matches!(asked.as_slice(), [Ask::Show(path)] if whole(Path::new(path))), "{asked:?}");
}

/// The app as it opens for somebody new, who has answered `done` of the setup's steps, the steps shown from the one at `at`.
fn new_here(done: &'static [&'static str], at: Option<usize>) -> Drawn {
    let mut one = Drawn::over(DESK, |w, _| {
        w.hands.app.version = "0.5.0".into();
        w.hands.app.update_settings(|s| {
            s.start.seen = String::new();
            s.start.done = done.iter().map(|step| (*step).to_string()).collect();
        });
    });
    if let Some(at) = at {
        start::show(&mut one.w.hands.app, vec![StartStep::Look, StartStep::Art, StartStep::Play], at);
        one.w.settled();
    }
    one
}

/// Ticks and frames go by, and nothing is asked of the network for an original.
fn silent(one: &mut Drawn, why: &str) {
    for _ in 0..4 {
        a_while();
        one.settled();
    }
    assert!(one.server.asked().is_empty(), "{why}");
}

/// Two gigabytes are asked about before they are fetched: nothing before the yes, nor after a restart in the middle of the steps.
#[test]
fn nothing_is_fetched_before_somebody_agrees_to_it() {
    let mut one = new_here(&[], Some(0));
    silent(&mut one, "nobody was asked yet");
    one.w.click("start:next");
    silent(&mut one, "asked, and not answered");
    assert!(art_library::described(&one.w.hands.app).ends_with(" \u{b7} paused"), "as Kotlin says it");
    one.w.click("start:art:all");
    one.until("whole", |one| one.told().count.complete());
    assert!(one.w.hands.app.settings().hd_art);
    // Closed in the middle, it opens to the same question.
    let mut one = new_here(&["look"], None);
    silent(&mut one, "closed in the middle of the steps");
    assert!(one.w.hands.app.settings().hd_art && start::art_unanswered(&one.w.hands.app));
}

#[test]
fn the_step_left_without_a_yes_is_a_no_and_settings_is_the_way_back() {
    for (at, way) in [
        (1, "start:skip"),
        (1, "start:next"),
        (1, "start:art:none"),
        (1, "start:later"),
        (1, "escape"),
        (0, "start:later"),
    ] {
        let mut one = new_here(&[], Some(at));
        if way == "escape" {
            one.w.key(way);
        } else {
            one.w.click(way);
        }
        silent(&mut one, way);
        assert!(!one.w.hands.app.settings().hd_art && !start::art_unanswered(&one.w.hands.app), "{way}");
        assert!(art_library::described(&one.w.hands.app).ends_with(" \u{b7} off"), "{way}");
        art_library::download_all(&mut one.w.hands.app);
        one.until("whole", |one| one.told().count.complete());
    }
}

/// Whoever updates past the step goes on, and is not stopped by looking at the steps again.
#[test]
fn whoever_was_here_before_goes_on() {
    // The Rust app over the Kotlin app's settings, at the numbers of the switch, begins with nothing asked too.
    let mut one = Drawn::over(DESK, |w, _| {
        w.hands.app.version = "2.0.0".into();
        w.hands.app.update_settings(|s| s.start.seen = "1.3.5".into());
    });
    one.until("whole", |one| one.told().count.complete());
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.version = "0.6.0".into();
        w.hands.app.update_settings(|s| s.start.seen = "0.5.0".into());
        server.shut(true);
    });
    one.until("begun", |one| one.told().running);
    for leaves in ["start:skip", "start:later"] {
        start::show(&mut one.w.hands.app, vec![StartStep::Look, StartStep::Art], 1);
        one.w.settled();
        one.w.click(leaves);
        assert!(one.w.hands.app.settings().hd_art, "{leaves}");
    }
    one.server.shut(false);
    one.until("whole", |one| one.told().count.complete());
}

#[test]
fn download_all_turns_it_on() {
    let mut one = Drawn::over(DESK, |w, _| w.hands.app.update_settings(|s| s.hd_art = false));
    offline(&mut one.w);
    one.w.click("settings:art:all");
    assert!(one.w.hands.app.settings().hd_art);
    one.until("whole", |one| one.told().count.complete());
}

#[test]
fn the_bar_and_the_index_say_how_far_it_is_only_while_it_goes() {
    let mut one = Drawn::over(DESK, |_, server| server.shut(true));
    let app = |one: &Drawn| (art_library::work(&one.w.hands.app), art_library::line(&one.w.hands.app));
    one.until("begun", |one| one.told().running);
    let (work, line) = app(&one);
    let work = work.expect("in the bar");
    assert_eq!((work.label.as_str(), work.figure.as_str()), ("Card art", "0%"));
    assert_eq!(work.detail, "Downloading every card's full-size picture for offline use: 0 of 60");
    assert_eq!(line.as_deref(), Some("HD art 0%"));
    assert!(one.w.has("shell:work"));
    one.server.shut(false);
    one.until("whole", |one| one.told().count.complete());
    assert_eq!(app(&one), (None, None));
    assert!(!one.w.has("shell:work"));
}

#[test]
fn nobody_there_is_told_nothing_and_whoever_comes_back_is_told_all_of_it() {
    let mut one = Drawn::over(DESK, |_, server| server.shut(true));
    one.until("begun", |one| one.told().running);
    one.w.hands.app.ambient.gone();
    one.w.settled();
    one.server.shut(false);
    let library = Arc::clone(one.library());
    until("whole on the disk", || library.told().count.complete().then_some(()));
    one.w.settled();
    assert_eq!(one.told().count.have, 0, "it went on, and said nothing");
    one.w.hands.app.ambient.input(one.w.hands.clock);
    one.w.settled();
    assert_eq!(one.told().count.have, 60);
}

#[test]
fn a_phone_waits_for_a_network_that_costs_nothing_and_looks_again() {
    let mut one = Drawn::over(PHONE, |w, _| {
        w.hands.app.android = true;
        w.hands.app.unmetered = || FREE.get();
        FREE.set(false);
    });
    a_while();
    one.w.settled();
    assert!(one.server.asked().is_empty(), "nothing over a network that is paid for");
    let said = art_library::described(&one.w.hands.app);
    assert_eq!(said, "Waiting for Wi-Fi. 0 of 60 \u{b7} 0 MB \u{b7} paused");
    FREE.set(true);
    one.w.hands.clock += 29_000;
    one.w.settled();
    a_while();
    assert!(one.server.asked().is_empty(), "looked at each half minute");
    one.w.hands.clock += 1_000;
    one.w.hands.app.ambient.input(one.w.hands.clock);
    one.until("whole", |one| one.told().count.complete());
    // Off the Wi-Fi again, it stops.
    FREE.set(false);
    one.w.hands.clock += 30_000;
    one.w.settled();
    assert!(art_library::described(&one.w.hands.app).starts_with("Waiting for Wi-Fi. "));
}

#[test]
fn a_tablets_row_has_no_folder_to_open() {
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.android = true;
        server.shut(true);
    });
    offline(&mut one.w);
    assert!(one.w.has("settings:art:on:off") && !one.w.has("settings:art:folder"));
    one.server.shut(false);
}

#[test]
fn a_card_opened_large_is_shown_full_screen_and_put_away_again() {
    let mut one = Drawn::desk();
    let id = one.w.hands.app.builder.deck.main[0];
    one.w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    one.w.key("space");
    one.w.settled();
    one.w.click("viewer:full");
    assert!(showcase::is_open(&one.w.hands.app) && one.w.hands.app.desk.viewing.is_none());
    one.w.key("escape");
    assert!(!showcase::is_open(&one.w.hands.app));
}

#[test]
fn the_picture_of_the_deck_waits_for_its_cards_originals_and_no_longer_than_it_should() {
    let mut one = Drawn::over(DESK, |w, server| {
        w.hands.app.update_settings(|s| s.hd_art = false);
        server.shut(true);
    });
    shot::take(&mut one.w.hands.app);
    one.settled();
    let kept = |one: &mut Drawn| {
        let asked = std::mem::take(&mut one.w.hands.app.asked);
        asked
            .into_iter()
            .find_map(|ask| if let Ask::KeepPicture { png, missing, .. } = ask { Some((png, missing)) } else { None })
    };
    assert!(kept(&mut one).is_none(), "it waits, though the library is turned off");
    // Asked for twice, it is taken once.
    shot::take(&mut one.w.hands.app);
    one.server.shut(false);
    let mut taken = None;
    until("taken", || {
        one.settled();
        taken = kept(&mut one);
        taken.is_some().then_some(())
    });
    assert_eq!(taken.expect("taken").1, 0);
    one.w.settled();
    assert!(kept(&mut one).is_none());
    let mut deck: Vec<i32> = one.w.hands.app.builder.deck.main.iter().map(|id| id.0).collect();
    deck.dedup();
    let asked = one.server.asked();
    assert!(deck.iter().all(|id| asked.contains(id)), "each card of the deck: {asked:?}");

    // A server that says nothing: the small pictures, once it has waited long enough.
    let mut one = Drawn::over(DESK, |_, server| server.shut(true));
    one.w.hands.app.with(|sets: &mut shot::Sets, _| sets.poses = Duration::from_millis(200));
    let began = Instant::now();
    shot::take(&mut one.w.hands.app);
    until("taken without them", || {
        one.settled();
        kept(&mut one)
    });
    assert!(began.elapsed() >= Duration::from_millis(200));
    one.server.shut(false);
}

/// What a frame costs at 3840 by 2160 with every card drawn from its original, and with none here: a hand over a card, the pool turned,
/// and the deck made larger and smaller, which draws every card anew.
/// `cargo test --release -p neue-pages --test art_library -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn what_the_originals_cost() {
    for originals in [false, true] {
        let mut one = Drawn::over((Form::Desk, (3840, 2160), 2.0), |w, server| {
            w.hands.app.update_settings(|s| s.foil = "holo".into());
            let ids: Vec<i32> = w.hands.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
            let small = skia_safe::images::raster_from_data(
                &skia_safe::ImageInfo::new_n32_premul((168, 246), None),
                skia_safe::Data::new_copy(&vec![200; 168 * 246 * 4]),
                168 * 4,
            );
            for id in ids {
                w.hands.app.faces.put(id, small.clone().expect("a picture"));
            }
            server.shut(!originals);
        });
        if originals {
            one.until("the originals are here", |one| one.told().count.complete());
            for _ in 0..200 {
                one.settled();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let mut surface = surfaces::raster_n32_premul((3840, 2160)).expect("a surface");
        let mut frames = |name: &str, does: &mut dyn FnMut(&mut Window, i32)| {
            let mut took = Vec::new();
            let shaded = one.w.hands.app.faces.lights().shaded_anew();
            for i in 0..40 {
                one.w.hands.clock += 17;
                one.w.hands.app.faces.frame();
                does(&mut one.w, i);
                one.w.hands.dispatch(Input::Tick);
                let begun = Instant::now();
                one.w.hands.app.faces.lights().paints(surface.canvas());
                one.w.hands.page.paint(surface.canvas());
                one.w.hands.app.faces.lights().settle();
                took.push(begun.elapsed().as_secs_f64() * 1_000.0);
                one.w.hands.app.faces.settle();
            }
            took.sort_by(f64::total_cmp);
            let anew = (one.w.hands.app.faces.lights().shaded_anew() - shaded) / 40;
            println!(
                "originals {originals}, {name}: middle {:.1} ms, slowest tenth {:.1}, {anew} cards shaded a frame",
                took[20], took[36]
            );
        };
        frames("at rest", &mut |_, _| {});
        let on = |w: &Window, id: &str| w.hands.middle(id);
        frames("a hand over a card", &mut |w, i| {
            let (x, y) = on(w, "card:main:5");
            w.hands.dispatch(Input::Moved(x + (i % 20) as f32 * 4.0, y));
        });
        let wheel = |i: i32| {
            let notches = if i % 8 < 4 { 1.0 } else { -1.0 };
            Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 })
        };
        frames("the deck larger and smaller", &mut |w, i| {
            w.hands.dispatch(wheel(i));
        });
        frames("the pool turned", &mut |w, i| {
            w.hands.dispatch(Input::Moved(220.0, 1_400.0));
            w.hands.dispatch(wheel(i));
        });
    }
}

// ---- before an event -------------------------------------------------------------------------------------------------

/// Two decks of an event that lies ahead and one of an event that is over, in a folder of their own, with the originals not wanted.
fn before_an_event(sets: impl FnOnce(&Server)) -> Drawn {
    Drawn::over(DESK, |w, server| {
        let had = w.hands.app.builder.cards.cards().to_vec();
        let small = |card: Card| Card { image_url_small: Some(small(card.id.0)), ..card };
        w.hands.app.builder.renew_pool(CardIndex::build(had.into_iter().map(small).collect()));
        w.hands.app.update_settings(|s| s.hd_art = false);
        w.hands.app.unmetered = || FREE.get();
        let library = w.hands.app.library.as_deref().expect("a library");
        let deck = |main: &[i32], side: &[i32]| Deck {
            main: main.iter().map(|id| CardId(*id)).collect(),
            extra: Vec::new(),
            side: side.iter().map(|id| CardId(*id)).collect(),
        };
        for (id, deck) in [
            ("mine", deck(&[FIRST, FIRST, FIRST + 1], &[FIRST + 2])),
            ("theirs", deck(&[FIRST + 1, FIRST + 3], &[])),
            ("over", deck(&[FIRST + 9], &[])),
        ] {
            neue_store::decks::save(library, id, id, &deck, None, "", 1).expect("kept");
        }
        let webs =
            r#"{"webs":[{"id":"w","name":"Field","entries":[{"deckId":"mine","mine":true},{"deckId":"theirs"}]}]}"#;
        prefs::save_webs(library, &stored::<WebLibrary>(webs)).expect("kept");
        let events = r#"{"events":[{"id":"e","name":"Autumn","date":"2999-10-01","deckId":"mine","webId":"w"},
            {"id":"o","name":"Spring","date":"2000-04-01","deckId":"over"}]}"#;
        prefs::save_prep(library, &stored::<PrepDoc>(events)).expect("kept");
        let guide = format!(
            r#"{{"title":"A","chapters":[{{"id":"c","title":"B","sections":[{{"id":"s","title":"","blocks":[{{"type":"board","id":"b","monsters":["{}"]}}]}}]}}]}}"#,
            w.hands.app.builder.cards.by_id(CardId(FIRST + 5)).expect("a card").name
        );
        let root = w.hands.app.folder.as_ref().expect("a folder");
        root.create_dir("ai/guides").expect("made");
        root.write(&format!("ai/{}", guide_book::path("mine")), guide.as_bytes()).expect("written");
        sets(server);
    })
}

fn small(id: i32) -> String {
    format!("https://pictures.example/cards_small/{id}.jpg")
}

/// The passcodes of the small pictures kept.
fn kept_small(one: &Drawn) -> Vec<i32> {
    let root = one.w.hands.app.folder.as_ref().expect("a folder");
    let mut all: Vec<i32> = root
        .list("pictures/cards_small")
        .unwrap_or_default()
        .iter()
        .filter_map(|name| name.strip_suffix(".jpg")?.parse().ok())
        .collect();
    all.sort_unstable();
    all
}

const NEEDED: [i32; 5] = [FIRST, FIRST + 1, FIRST + 2, FIRST + 3, FIRST + 5];

/// B1888: what is needed in a hall with no network is fetched in the days before, whether the originals are wanted or not.
#[test]
fn the_pictures_of_an_event_s_decks_are_fetched_before_it() {
    FREE.set(true);
    let mut one = before_an_event(|_| {});
    a_while();
    assert!(one.server.asked().is_empty(), "the app opens first");
    one.later(21_000);
    one.until("all here", |one| kept_small(one) == NEEDED);
    a_while();
    // The person's own first, each once, and nobody is told.
    assert_eq!(one.server.asked(), [FIRST, FIRST + 1, FIRST + 2, FIRST + 5, FIRST + 3]);
    assert_eq!(one.told().problem, None);
    // Read again a while after, nothing is asked for that is here.
    one.later(301_000);
    for _ in 0..5 {
        one.settled();
        a_while();
    }
    assert_eq!(one.server.asked().len(), NEEDED.len());
}

/// Never over a line that costs, and from where it was when there is another; one that could not be had is asked for again.
#[test]
fn an_event_s_pictures_wait_for_a_network_that_costs_nothing() {
    FREE.set(false);
    let mut one = before_an_event(|server| {
        server.kept.lock().unwrap().answers.insert(small(FIRST + 1), Answer::Refuses);
    });
    one.later(21_000);
    for _ in 0..5 {
        one.settled();
        a_while();
    }
    assert!(one.server.asked().is_empty(), "{:?}", one.server.asked());
    FREE.set(true);
    one.later(31_000);
    one.until("the rest", |one| kept_small(one).len() == NEEDED.len() - 1);
    assert!(!kept_small(&one).contains(&(FIRST + 1)));
    one.server.kept.lock().unwrap().answers.clear();
    one.until("that one too", |one| kept_small(one) == NEEDED);
}
