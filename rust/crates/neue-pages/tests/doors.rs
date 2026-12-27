//! The doors from one page into another that were shut until both were here (R7.15): each pressed as a window presses it, and
//! what it opens on.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::ai::report::book::guide_book;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::world::YOU;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::mapper::Mappers;
use neue_pages::present::holder::Presentations;
use neue_pages::reader::{page, shelf};
use neue_pages::shell::PageId;
use neue_pages::world::Worlds;

/// The made-up guide's text.
const GUIDE: &str = include_str!("../../../../fixtures/ui/reader/guide.json");

/// The window ticks until `done`.
fn until(w: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done(w) {
        assert!(Instant::now() < end, "waited for {what}: {:?}", w.said());
        std::thread::sleep(Duration::from_millis(2));
        w.hands.dispatch(Input::Tick);
        w.hands.lay_out();
    }
    w.settled();
}

/// A deck kept and on the builder, with a guide and Ai's notes of it.
fn kept() -> Window {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.keep("d1", "Lantern Parade", &[0, 0, 1], None);
    neue_pages::library::load(&mut w.hands.app, "d1");
    shelf::write(&w.hands.app, &guide_book::path("d1"), GUIDE).expect("the guide is written");
    let root = w.hands.app.folder.clone().expect("a folder");
    for (folder, file) in [("ai/decks", "ai/decks/d1.md"), ("ai", "ai/SOUL.md")] {
        root.create_dir(folder).expect("a folder");
        root.write(file, b"# Notes\n\n- A lantern goes out.\n").expect("written");
    }
    w
}

#[test]
fn one_more_copy_is_compared_on_the_mappers_page() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    let state = &w.hands.app.builder;
    let find = |id| state.cards.by_id(id);
    let same = |id: CardId| card_identity::canonical(id, find);
    let copies = |id: CardId| state.deck.main.iter().filter(|other| same(**other) == same(id)).count();
    let id = *state.deck.main.iter().find(|id| (1..=2).contains(&copies(**id))).expect("a card with room for one more");
    let name = find(id).expect("the card").name.clone();
    w.hands.app.builder.selection = Some(Selection::InPool(id, 0));
    w.settled();
    w.click("inspect:one-more");
    w.settled();
    assert_eq!(w.hands.app.page(), PageId::Mapper);
    assert!(w.says("Compare with\u{2026}"), "{:?}", w.said());
    // It is filled in: a copy to add, and none to cut.
    assert!(w.has("compare:not-into") && w.mentions(&name), "{:?}", w.said());
    // Opened again by hand, it is empty.
    w.key("escape");
    w.settled();
    w.hands.app.with(|m: &mut Mappers, _| m.comparing = true);
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert!(w.says("Compare with\u{2026}") && !w.has("compare:not-into"), "{:?}", w.said());
}

#[test]
fn the_worlds_library_opens_ais_brain_and_the_reader() {
    let mut w = kept();
    w.go(PageId::World);
    w.hands.app.with(|worlds: &mut Worlds, app| {
        worlds.create(app, "Reads", None, YOU);
        worlds.desk.open(&BuiltInApp::Library.app());
    });
    let read = |w: &Window, ok: &dyn Fn(&Worlds) -> bool| w.hands.app.held::<Worlds>().is_some_and(ok);
    let open = |w: &mut Window, path: &str| {
        until(w, "the catalogue", |w| read(w, &|x| x.library.ready));
        w.click(&format!("world:library:doc:{path}"));
        until(w, path, |w| read(w, &|x| x.library.opened.as_ref().is_some_and(|o| o.doc.path == path)));
    };
    open(&mut w, "ai/decks/d1.md");
    w.click("world:library:edit");
    w.settled();
    assert!(w.says("Ai's brain") && w.mentions("A lantern goes out."), "{:?}", w.said());
    w.key("escape");
    w.settled();
    assert!(!w.says("Ai's brain"));
    open(&mut w, &format!("ai/{}", guide_book::path("d1")));
    assert!(!w.has("world:library:edit"), "a guide is not edited as a note is");
    w.click("world:library:reader");
    w.settled();
    assert!(w.has("reader:tools"), "{:?}", w.said());
}

#[test]
fn a_guide_begins_a_deck_profile_of_its_own_deck() {
    let mut w = kept();
    w.keep("d2", "Reed", &[2], None);
    neue_pages::library::load(&mut w.hands.app, "d2");
    w.go(PageId::Decks);
    page::open(&mut w.hands.app, Some("d1"));
    w.settled();
    w.click("reader:tools");
    w.settled();
    w.click("tools:profile");
    w.settled();
    assert_eq!(w.hands.app.page(), PageId::Present);
    assert!(!w.has("reader:tools"), "the reader is put away");
    assert!(w.says("New deck profile") && w.says("Lantern Parade\u{2026}") && !w.mentions("Reed"), "{:?}", w.said());
}

/// Where a talk's last edit cannot be written it is not left behind: the guide stays, and why is said.
#[test]
fn a_talk_that_cannot_be_kept_keeps_the_guide_open() {
    let mut w = kept();
    let talk = neue_core::present::present_codec::decode(Some(r#"{"id":"p1","name":"First"}"#)).expect("one");
    std::fs::write(w.dir.path().join("data/present"), "in the way").expect("written");
    w.go(PageId::Decks);
    w.hands.app.with(|present: &mut Presentations, _| present.create(talk));
    page::open(&mut w.hands.app, Some("d1"));
    w.settled();
    w.click("reader:tools");
    w.settled();
    w.click("tools:profile");
    w.settled();
    assert_eq!(w.hands.app.page(), PageId::Decks);
    assert!(w.has("reader:tools") && w.mentions("Presentation could not be saved."), "{:?}", w.said());
}
