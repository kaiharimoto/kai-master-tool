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
use neue_core::duel::mapper::compare::version_compare::{self, DeckChange};
use neue_core::duel::mapper::mapper::{self as core, MapperRun, MapperSetup};
use neue_core::duel::mapper::mapper_files::{StarterRun, decode_starters};
use neue_core::duel::mapper::mapper_view::Order;
use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::mapper::starter_table;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::duel::matches::series::match_series::{SeriesGame, SeriesMatch};
use neue_core::duel::matches::series::series_compare::{OpponentRun, SeriesCoverage, SeriesRun};
use neue_core::duel::search::ladder::bench;
use neue_core::kotlinx::Map;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::{Effects, Shelf, goldfish_deck};
use neue_pages::mapper::puzzles::Puzzles;
use neue_pages::mapper::runs::{Ask, name};
use neue_pages::mapper::series::Series;
use neue_pages::mapper::{Mappers, Show, Side, Tab};
use neue_pages::pages;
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

/// The deck's boards going first, mapped once for every test.
pub fn mapped(w: &Window) -> Side {
    static KEPT: OnceLock<Side> = OnceLock::new();
    let make = || {
        let app = &w.hands.app;
        let kit = app.held::<Effects>().expect("read").kit(app);
        let deck = goldfish_deck(app);
        let scripts = core::scripts(&deck, &kit);
        let from =
            BoardLibrary { deck_id: DECK.into(), ..BoardLibrary::default() }.rebased(&deck.fingerprint, &scripts);
        let set = starter_table::Settings::default();
        let table = starter_table::run(&deck.main, &deck.extra, &kit, &from, &set).expect("mapped");
        let setup = MapperSetup { hands: 12, budget: 5_000, ..MapperSetup::new(deck.clone()) };
        let (run, library): (MapperRun, _) = core::run_here(&setup, &kit, &table.library, 0).expect("mapped");
        let kept = decode_starters("{}").expect("a table");
        let starters = StarterRun { deck: deck.fingerprint, library: scripts, rows: table.rows, ..kept };
        Side { library, run: Some(run), starters: Some(starters), unreadable: Vec::new() }
    };
    KEPT.get_or_init(make).clone()
}

/// The page over the deck's boards, or over what `change` leaves of them.
pub fn page(form: Form, size: (i32, i32), density: f32, change: impl FnOnce(&mut Side)) -> Window {
    let mut w = over(form, size, density, PageId::Mapper, &WRITTEN);
    opened(&mut w);
    let mut kept = mapped(&w);
    change(&mut kept);
    let text = |text: Result<String, _>| text.expect("writes");
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    std::fs::write(folder(&w).join("library.json"), text(kept.library.encode())).expect("written");
    if let Some(run) = &kept.run {
        std::fs::write(folder(&w).join("run.json"), text(run.encode())).expect("written");
    }
    if let Some(table) = &kept.starters {
        std::fs::write(folder(&w).join("starters.json"), text(table.encode())).expect("written");
    }
    on(&mut w, |m, app, _| m.open(app, None));
    w.settled();
    opened(&mut w);
    w.settled();
    w
}

pub fn desk() -> Window {
    page(Form::Desk, (1920, 1080), 1.0, |_| ())
}

pub fn phone() -> Window {
    page(Form::Phone { tall: true }, (1080, 2400), 2.625, |_| ())
}

pub fn says(w: &Window, words: &str) {
    assert!(w.mentions(words), "{words:?} is not in {:#?}", w.said());
}

pub fn never(w: &Window, words: &str) {
    assert!(!w.mentions(words), "{words:?} is in {:#?}", w.said());
}

/// What the studio's demo maps, once: mapping it takes an unoptimised engine some seconds.
static MAPPED: [OnceLock<Side>; 2] = [OnceLock::new(), OnceLock::new()];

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
    let stressing = shot.arg("mapper-tab") == Some("stress");
    if stressing {
        for file in std::fs::read_dir(folder_of("mapper").join("stress")).expect("the answers").flatten() {
            let name = file.file_name().into_string().expect("a name");
            root.write(&format!("effects/{name}"), &std::fs::read(file.path()).expect("a script")).expect("written");
        }
    }
    let shelf = Shelf::read(Some(&root), &app.builder.cards);
    app.with(|e: &mut Effects, _| e.give(shelf));
    let kit = app.held::<Effects>().expect("given").kit(app);
    let deck = goldfish_deck(app);
    let moment = shot.arg("mapper-moment");
    let side = if moment == Some("first") {
        Side::default()
    } else {
        let mapped = MAPPED[usize::from(stressing)].get_or_init(|| {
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
        if stressing {
            stressed(m, app, &deck, shot);
        }
        if shot.arg("mapper-compare") == Some("result") {
            let kit = app.with(|e: &mut Effects, app| e.kit(app));
            let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
            let cut = main.iter().copied().find(|c| kit.inert(*c) && *c != LANTERN).expect("a card that does nothing");
            let change = DeckChange { out: Some(cut), into: Some(LANTERN), copies: 1 };
            let with = version_compare::apply(&deck, &[change], &|_| false).expect("made");
            let label = format!("Cut 1 {}, add 1 {}", name(app, cut), name(app, LANTERN));
            m.demo_compare(app, [deck.clone(), with], &label, 120, 6_000);
        }
    });
}

/// The studio's first card with a search, and the two that stand for the hand traps it is tested against.
const LANTERN: i32 = 900_000_001;
const GAZEBO: i32 = 900_000_014;
const HINGE: i32 = 900_000_015;

/// The sets the studio tests, each held against the library and the starters.
fn stressed(m: &mut Mappers, app: &mut App, deck: &GoldfishDeck, shot: &Shot) {
    let one =
        StressSet { why: "played by 61 % of the field".into(), share: Some(0.61), ..StressSet::new(vec![GAZEBO]) };
    let two = StressSet {
        by: stress_suite::AI.into(),
        why: "the field's two most played answers together".into(),
        ..StressSet::new(vec![GAZEBO, HINGE])
    };
    m.tab = Tab::Stress;
    if shot.arg("mapper-stress-empty") == Some("true") {
        m.demo_suite(&[]);
        return;
    }
    m.demo_stress(app, deck, &[one.clone(), two], 6_000);
    let hands = &m.stress_report(&one.key()).expect("tested").hands;
    let choke = hands.iter().find(|h| !h.result.chokes().is_empty()).or(hands.first());
    m.stress_starter = choke.filter(|_| shot.arg("mapper-stress-select") != Some("none")).map(|h| h.starter.clone());
}

/// What the studio opens over the page: a comparison, a search of the ratios, a series, the puzzles.
pub fn over_page(app: &mut App, shot: &Shot) {
    match shot.arg("puzzles") {
        Some("save") => pages::save_puzzle(app),
        Some(how) => app.with(|z: &mut Puzzles, app| {
            app.with(|m: &mut Mappers, _| m.tab = Tab::Puzzles);
            z.load();
            if how == "demo" {
                for name in ["set-p12", "set-p10", "set-p03"] {
                    let file = folder_of("mapper").join("puzzles").join(format!("{name}.json"));
                    let text = std::fs::read_to_string(file).expect("a puzzle");
                    z.keep(map_puzzle::decode(&text).expect("a puzzle"));
                }
                z.selected = Some("set-p12".into());
            }
        }),
        None => {}
    }
    if shot.arg("mapper-compare") == Some("result") {
        pages::show_compare(app, None);
    }
    if shot.arg("mapper-tab") == Some("stress") && shot.arg("mapper-stress-select") != Some("none") {
        pages::show_line(app);
    }
    match shot.arg("mapper-ratios") {
        Some("result") => pages::show_ratios(app, Some((4, 60, 6_000))),
        Some(_) => pages::show_ratios(app, None),
        None => {}
    }
    if shot.arg("mapper-series") == Some("result") {
        let run = a_series(app);
        let id = run.id.clone();
        app.with(|s: &mut Series, _| s.put(run));
        pages::show_compare(app, Some(&id));
    }
}

/// The studio's made-up series.
fn a_series(app: &App) -> SeriesRun {
    let played = |wins: &[i32]| {
        let games = |opener: i32, winner: i32| {
            let game = |first: i32, turns: i32| SeriesGame { first, winner: Some(winner), how: "lp".into(), turns };
            vec![game(opener, 6), game(1 - opener, 7)]
        };
        let one = |(i, w): (usize, &i32)| {
            let opener = i32::from(i % 2 == 1);
            SeriesMatch { seed: i as i64 / 2, opener, games: games(opener, *w), winner: Some(*w) }
        };
        wins.iter().enumerate().map(one).collect::<Vec<_>>()
    };
    let deck = |id: &str, name: &str, share: f64, a: &[i32], b: &[i32]| OpponentRun {
        id: id.into(),
        name: name.into(),
        share,
        a: played(a),
        b: played(b),
    };
    let covers = |deck: &str, name: &str, written: i32| SeriesCoverage {
        deck: deck.into(),
        name: name.into(),
        written,
        copies: 40,
    };
    let mine = app.builder.name.clone();
    SeriesRun {
        id: "studio-series".into(),
        deck: app.builder.deck_id.clone().unwrap_or_default(),
        label: "Cut 1 Example Lantern, add 1 Example Veil".into(),
        name_a: mine.clone(),
        name_b: format!("{mine} with Example Veil"),
        print_a: String::new(),
        print_b: String::new(),
        pairs: 8,
        version: "search-v0".into(),
        strength: "Fast".into(),
        opponents: vec![
            deck(
                "o1",
                "Example Embers",
                45.0,
                &[0, 1, 1, 0, 1, 1, 0, 1, 0, 0, 1, 1, 0, 1, 1, 1],
                &[0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1],
            ),
            deck(
                "o2",
                "Example Mirrors",
                35.0,
                &[0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0],
                &[0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0],
            ),
            deck("o3", "Example Storms", 20.0, &[1, 1, 0, 1, 1, 0, 1, 1], &[1, 1, 0, 1, 0, 0, 1, 1]),
        ],
        coverage: vec![
            covers("d", &mine, 31),
            covers("o1", "Example Embers", 12),
            covers("o2", "Example Mirrors", 22),
            covers("o3", "Example Storms", 9),
        ],
        at: 1,
        complete: false,
        pairing: 1,
    }
}
