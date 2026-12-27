//! Every deck's first version (`sweepVersions`; B1225): made after the first frame, a deck at a time and in the library's own
//! order, so that it holds up nobody and undoes nothing the person does meanwhile.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::Outcome;
use neue_pages::library;
use neue_profile::DataRoot;
use neue_store::decks;
use skia_safe::Surface;

const DECKS: usize = 200;
const LONG: Duration = Duration::from_mins(2);

/// Two hundred decks in the library and the made-up scene's own, none with a version.
fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let mut library = neue_store::open(&root).expect("the database");
    let all = library.transaction().expect("begun");
    for (i, at) in (0..DECKS).zip(1_i64..) {
        decks::save(&all, &id(i), &format!("Lantern {i}"), &deck(i), None, "", at).expect("kept");
    }
    all.commit().expect("kept");
    (dir, root)
}

fn id(i: usize) -> String {
    format!("d{i:03}")
}

fn deck(i: usize) -> Deck {
    let card = 900_000_001 + i32::try_from(i % 5).expect("few");
    let more = 900_000_001 + i32::try_from(i % 7).expect("few");
    Deck { main: vec![CardId(card), CardId(card), CardId(more)], ..Deck::default() }
}

struct Window {
    host: Host,
    said: Rc<RefCell<Vec<String>>>,
    surface: Surface,
}

impl Window {
    fn open(root: &DataRoot) -> Self {
        let said = Rc::new(RefCell::new(Vec::new()));
        let heard = Rc::clone(&said);
        let say = Box::new(move |words: &str| heard.borrow_mut().push(words.to_string()));
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, say);
        hold_still(&mut host.app, true);
        host.set_window(1600, 900, 1.0);
        Window { host, said, surface: skia_safe::surfaces::raster_n32_premul((64, 64)).expect("a canvas") }
    }

    /// The window's own loop, once.
    fn turn(&mut self) {
        self.host.tick();
        if self.host.take_redraw() {
            self.host.lay_out().expect("a page");
            self.host.paint(self.surface.canvas());
        }
    }

    /// Turned until so many decks have a version.
    fn until(&mut self, root: &DataRoot, many: usize) {
        let until = Instant::now() + LONG;
        while swept(root) < many {
            assert!(Instant::now() < until, "{} of {many}", swept(root));
            self.turn();
        }
    }

    /// Turned until nothing is left of it and nothing is under way.
    fn ends(&mut self) {
        let until = Instant::now() + LONG;
        while library::sweep_versions(&mut self.host.app) {
            assert!(Instant::now() < until, "it never ends");
            self.turn();
        }
        self.host.app.library.as_ref().expect("one").settle();
        self.turn();
    }
}

/// How many decks have a version.
fn swept(root: &DataRoot) -> usize {
    let files = root.files("deckversions").unwrap_or_default();
    let decks = files.iter().filter_map(|file| file.strip_suffix(".json")?.split('/').nth(1));
    decks.collect::<HashSet<_>>().len()
}

fn cards(versions: &[DeckVersion]) -> Vec<Vec<i32>> {
    versions.iter().map(|v| v.main.clone()).collect()
}

fn ids(deck: &Deck) -> Vec<i32> {
    deck.main.iter().map(|id| id.0).collect()
}

/// The first frame waits for none of it, each deck has one afterwards, and the second opening makes no more.
#[test]
fn each_deck_has_its_first_version_after_the_first_frame() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    window.host.tick();
    window.host.lay_out().expect("a page");
    window.host.tick();
    window.host.app.library.as_ref().expect("one").settle();
    assert_eq!(swept(&root), 0, "nothing before a frame was drawn");
    window.ends();
    for i in 0..DECKS {
        let kept = library::versions(&root, &id(i));
        assert_eq!(cards(&kept), [ids(&deck(i))], "{i}");
        assert_eq!((kept[0].at, kept[0].name.as_str()), (i64::try_from(i).expect("few") + 1, &*format!("Lantern {i}")));
    }
    drop(window);
    let files = root.files("deckversions").expect("read");
    let mut again = Window::open(&root);
    again.turn();
    again.ends();
    assert_eq!(root.files("deckversions").expect("read"), files);
}

/// The person's own while it is under way: a deck deleted is not brought back, one renamed has its new name, one saved keeps what
/// it was as well, and the one that is open is looked at first of all.
#[test]
fn it_undoes_nothing_the_person_does_meanwhile() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    let open = window.host.app.builder.deck_id.clone().expect("a deck");
    let was = ids(&window.host.app.builder.deck);
    window.until(&root, 1);
    assert_eq!(cards(&library::versions(&root, &open)), [was], "the open one first");
    window.until(&root, 3);
    // The last to be looked at are the oldest.
    assert!(swept(&root) < DECKS / 2, "it is under way");
    let (gone, renamed, saved) = (id(1), id(2), id(3));
    library::delete(&mut window.host.app, &gone).expect("deleted");
    let library = window.host.app.library.as_ref().expect("one");
    decks::rename(library, &renamed, "Another name", 77).expect("renamed");
    assert!(library::load(&mut window.host.app, &saved));
    // It is the open one now, and goes before all the others.
    let until = Instant::now() + LONG;
    while library::versions(&root, &saved).is_empty() {
        assert!(Instant::now() < until, "it never came");
        window.turn();
    }
    window.host.app.builder.deck.main.push(CardId(900_000_004));
    window.host.app.builder.dirty = true;
    window.host.edited(Outcome { edited: true, save: true, ..Outcome::default() });
    assert!(swept(&root) < DECKS, "it is still under way");
    window.ends();
    let mut more = ids(&deck(3));
    more.push(900_000_004);
    assert_eq!(cards(&library::versions(&root, &saved)), [ids(&deck(3)), more.clone()]);
    let library = window.host.app.library.as_ref().expect("one");
    let stored = |id: &str| decks::by_id(library, id).expect("read");
    assert_eq!(ids(&stored(&saved).expect("there").entry.deck), more, "the save stands");
    assert!(stored(&gone).is_none() && !root.list("deckversions").expect("read").contains(&gone), "it stays deleted");
    assert_eq!(library::versions(&root, &renamed)[0].name, "Another name");
    assert_eq!(swept(&root), DECKS, "the scene's own and every other");
}

/// Closed half way: nothing is lost, and the next opening does the rest.
#[test]
fn closed_half_way_the_next_opening_goes_on() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    window.until(&root, 5);
    window.host.closing();
    drop(window);
    let made = swept(&root);
    assert!((5..DECKS).contains(&made), "{made}: closed in the middle");
    assert!(
        root.files("deckversions").expect("read").iter().all(|file| file.strip_suffix(".json").is_some()),
        "and none half written"
    );
    let mut again = Window::open(&root);
    again.turn();
    again.ends();
    assert_eq!(swept(&root), DECKS + 1);
}

/// A file a power cut left short, empty or as noughts is none, and is made again as it was.
#[test]
fn a_file_cut_short_is_made_again() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    window.turn();
    window.ends();
    drop(window);
    let file = |i: usize| {
        let version = &library::versions(&root, &id(i))[0];
        deck_versions::path(&version.deck_id, &version.print)
    };
    let files = [file(10), file(11), file(12)];
    let whole = files.clone().map(|file| root.read(&file).expect("read"));
    let left = [whole[0][..whole[0].len() / 2].to_vec(), Vec::new(), vec![0; whole[2].len()]];
    for (file, left) in files.iter().zip(&left) {
        root.write(file, left).expect("cut");
    }
    assert!((10..13).all(|i| library::versions(&root, &id(i)).is_empty()), "each reads as none");
    let mut again = Window::open(&root);
    again.turn();
    again.ends();
    assert_eq!(files.map(|file| root.read(&file).expect("read")), whole);
}

/// A library opened before there are any cards waits for them, since a version is told by its cards.
#[test]
fn without_cards_it_waits_for_the_first_pool() {
    let (_dir, root) = root();
    let cards = neue_store::cards::all(&neue_store::open(&root).expect("one")).expect("read");
    let mut store = neue_store::open(&root).expect("one");
    neue_store::cards::replace_all(&mut store, &[], 1).expect("emptied");
    drop(store);
    let mut window = Window::open(&root);
    for _ in 0..5 {
        window.turn();
    }
    window.host.app.library.as_ref().expect("one").settle();
    assert_eq!(swept(&root), 0);
    window.host.app.builder.renew_pool(CardIndex::build(cards));
    window.turn();
    window.ends();
    assert_eq!(swept(&root), DECKS + 1);
}

/// A close that is known to be slow gives up the deck it is at, which is not passed by: an app that goes on, as a phone's does, makes
/// it after all, and nobody waited for the versions it has.
#[test]
fn a_slow_close_leaves_the_deck_it_is_at_for_later() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    let open = window.host.app.builder.deck_id.clone().expect("a deck");
    library::hurries(&window.host.app, true);
    window.turn();
    window.turn();
    window.host.app.library.as_ref().expect("one").settle();
    assert_eq!(swept(&root), 0, "none is made in a hurry");
    library::hurries(&window.host.app, false);
    window.until(&root, 1);
    assert_eq!(library::versions(&root, &open).len(), 1, "the one it was at, first");
    window.ends();
    assert_eq!(swept(&root), DECKS + 1);
}

/// One deck whose row holds what does not read goes without a version, and every deck after it has one. The log says so once.
#[test]
fn a_deck_that_does_not_read_keeps_no_other_from_its_version() {
    let (_dir, root) = root();
    let mut window = Window::open(&root);
    // The last saved is looked at right after the open one.
    let broken = id(DECKS - 1);
    let library = window.host.app.library.as_ref().expect("one");
    let sql = "UPDATE deckEntity SET createdAtEpochMs = 'no time' WHERE id = ?";
    library.execute(sql, [&broken]).expect("broken");
    assert!(decks::by_id(library, &broken).is_err(), "it does not read");
    window.turn();
    window.ends();
    window.turn();
    assert_eq!(swept(&root), DECKS, "the scene's own and all but one");
    assert!(library::versions(&root, &broken).is_empty());
    let said = window.said.borrow().iter().filter(|line| line.contains("kept no version of: 1")).count();
    assert_eq!(said, 1);
}
