//! Gameplay Mapper over the ladder's made-up cards, a few of them written, its deck saved in the test's own library; and the
//! studio's demo of it over the builder's (`MapperStudio.kt`, `Mappers.demo`).

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::mapper::{self as core, MapperSetup};
use neue_core::duel::mapper::mapper_files::{StarterRun, decode_starters};
use neue_core::duel::mapper::mapper_view::Order;
use neue_core::duel::mapper::starter_table;
use neue_core::duel::search::ladder::bench;
use neue_core::kotlinx::Map;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::{Effects, Shelf, goldfish_deck};
use neue_pages::mapper::runs::Ask;
use neue_pages::mapper::{Mappers, Show, Side, Tab};
use neue_pages::shell::{App, PageId};

use super::decks::{Shot, folder_of};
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

/// What the studio's demo maps, once: mapping it takes an unoptimised engine some seconds.
static MAPPED: OnceLock<Side> = OnceLock::new();

/// `studioMapper`: the page over the studio's own scripts, its starter table and its hands mapped in memory.
pub fn demo(app: &mut App, shot: &Shot) {
    app.update_settings(|s| s.ai.enabled = false);
    if app.builder.deck_id.is_none() {
        app.builder.deck_id = Some("demo".into());
    }
    let folder = folder_of("mapper").join("effects");
    let root = app.folder.clone().expect("a folder");
    root.create_dir("effects").expect("a folder");
    for file in std::fs::read_dir(folder).expect("the scripts").flatten() {
        let name = file.file_name().into_string().expect("a name");
        root.write(&format!("effects/{name}"), &std::fs::read(file.path()).expect("a script")).expect("written");
    }
    let shelf = Shelf::read(Some(&root), &app.builder.cards);
    app.with(|e: &mut Effects, _| e.give(shelf));
    let kit = app.held::<Effects>().expect("given").kit(app);
    let deck = goldfish_deck(app);
    let moment = shot.arg("mapper-moment");
    let side = if moment == Some("first") {
        Side::default()
    } else {
        let mapped = MAPPED.get_or_init(|| {
            let scripts = core::scripts(&deck, &kit);
            let from = BoardLibrary {
                deck_id: "demo".into(),
                deck: deck.fingerprint.clone(),
                library: scripts.clone(),
                ..BoardLibrary::default()
            };
            let set = starter_table::Settings { budget: 6_000, ..starter_table::Settings::default() };
            let t = starter_table::run(&deck.main, &deck.extra, &kit, &from, &set).expect("mapped");
            let setup = MapperSetup { hands: 60, budget: 6_000, ..MapperSetup::new(deck.clone()) };
            let (run, library) = core::run_here(&setup, &kit, &t.library, 0).expect("mapped");
            let table = StarterRun {
                deck_id: "demo".into(),
                deck: deck.fingerprint.clone(),
                library: scripts,
                moves: t.rows.iter().map(|r| i64::from(r.moves)).sum(),
                rows: t.rows,
                budget: 6_000,
                ..decode_starters("{}").expect("a table")
            };
            Side { library, run: Some(run), starters: Some(table), unreadable: Vec::new() }
        });
        Side { run: mapped.run.clone().filter(|_| moment != Some("uncounted")), ..mapped.clone() }
    };
    app.with(|m: &mut Mappers, app| {
        m.give(&deck, side);
        m.chosen_show = match shot.arg("mapper-show") {
            Some("overview") => Some(Show::Overview),
            Some("rows") => Some(Show::Rows),
            Some("map") => Some(Show::Map),
            Some("cards") => Some(Show::Cards),
            _ => None,
        };
        m.order = match shot.arg("mapper-order") {
            Some("often") => Order::Often,
            Some("shortest") => Order::Shortest,
            _ => Order::Asked,
        };
        m.tuning = shot.arg("mapper-tune") == Some("true");
        let weights = shot.arg("mapper-weights").unwrap_or("interruptions:1,negates:1,hand:0.5");
        let weights = weights.split(',').filter_map(|w| w.split_once(':'));
        let weights = weights.map(|(head, w)| (head.to_string(), w.parse().expect("a weight"))).collect();
        m.set_query(BoardPreset { weights: Map(weights), ..BoardPreset::default() });
        let key = |at: usize| m.ordered().get(at).map(|r| r.entry.key.clone());
        m.selected = match shot.arg("mapper-select") {
            Some("none") => None,
            Some(n) => key(n.parse::<usize>().expect("a place") - 1),
            None => key(0),
        };
        if shot.arg("mapper-without") == Some("true") {
            m.demo_without(app, &deck, &Ask::Any, 60, 6_000);
        }
        if shot.arg("mapper-tab") == Some("starters") {
            m.tab = Tab::Starters;
            let rows = m.starter_rows();
            let pair = rows.iter().find(|r| r.cards.len() == 2 && !r.together.is_empty());
            m.starter = pair.or(rows.first()).map(|r| r.cards.clone());
        }
    });
}
