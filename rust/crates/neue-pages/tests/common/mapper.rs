//! Gameplay Mapper over the ladder's made-up cards, a few of them written, its deck saved in the test's own library.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::search::ladder::bench;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::{Effects, goldfish_deck};
use neue_pages::mapper::Mappers;
use neue_pages::shell::{App, PageId};

use super::window::Window;

/// Cards of the ladder's, by the names it has for them (`fx_ref`).
pub const SCOUT: i32 = 900_000_001;
pub const CALL: i32 = 900_000_034;
pub const LAMP: i32 = 900_000_002;
pub const BRIDGE: i32 = 900_000_010;
pub const WARD: i32 = 900_000_047;
pub const SNARE: i32 = 900_000_039;
pub const KNIGHT: i32 = 900_000_004;

/// The cards with an effect written: few enough that a starter is mapped in a moment.
pub const WRITTEN: [i32; 6] = [SCOUT, CALL, LAMP, BRIDGE, WARD, SNARE];

/// The deck's id in the library.
pub const DECK: &str = "example-scouts";

/// A window on `page` over the bench's first deck, `written` of its cards in the library of effects.
pub fn over(form: Form, size: (i32, i32), density: f32, page: PageId, written: &[i32]) -> Window {
    let mut w = Window::bare(form, size, density);
    let folder = w.dir.path().join("data").join("effects");
    std::fs::create_dir_all(&folder).expect("a folder");
    for script in fx_ref::all_scripts().iter().filter(|s| written.contains(&s.card)) {
        std::fs::write(folder.join(format!("{}.json", script.card)), FxCodec::encode(script)).expect("written");
    }
    let deck = &bench::decks()[0];
    let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let b = &mut w.hands.app.builder;
    b.cards = std::sync::Arc::new(CardIndex::build(fx_ref::cards()));
    b.deck = Deck { main: ids(&deck.main), extra: ids(&deck.extra), ..Deck::default() };
    b.name = "Example Scouts".into();
    b.deck_id = Some(DECK.into());
    w.go(page);
    app(&mut w).with(|e: &mut Effects, _| assert!(e.problem.is_none()));
    until(&mut w, "the library of effects", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w
}

pub fn app(w: &mut Window) -> &mut App {
    &mut w.hands.app
}

/// The Mapper's files.
pub fn folder(w: &Window) -> PathBuf {
    w.dir.path().join("data").join("effects").join("mapper").join(DECK)
}

/// The Mapper, changed.
pub fn on<R>(w: &mut Window, change: impl FnOnce(&mut Mappers, &mut App, &GoldfishDeck) -> R) -> R {
    let deck = goldfish_deck(&w.hands.app);
    w.hands.app.with(|m: &mut Mappers, app| change(m, app, &deck))
}

/// The Mapper, read.
pub fn mapper(w: &Window) -> &Mappers {
    w.hands.app.held::<Mappers>().expect("the Mapper was asked for")
}

/// The window ticks, as a thread that found something wakes it, until `done`.
pub fn until(w: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while !done(w) {
        assert!(begun.elapsed() < Duration::from_mins(2), "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
        w.hands.dispatch(Input::Tick);
    }
    w.hands.lay_out();
}

/// The deck's files read.
pub fn opened(w: &mut Window) {
    on(w, |m, app, deck| m.open(app, deck.id.as_deref()));
    until(w, "the deck's boards", |w| mapper(w).loaded());
}

/// The run under way over.
pub fn over_with(w: &mut Window) {
    until(w, "the run's end", |w| !mapper(w).busy());
}

/// What was said last.
pub fn said(w: &Window) -> String {
    mapper(w).said.clone().unwrap_or_default()
}
