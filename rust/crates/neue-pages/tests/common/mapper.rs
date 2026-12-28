//! Gameplay Mapper over the ladder's made-up cards, a few of them written, its deck saved in the test's own library; and the
//! studio's demo of it over the builder's (`MapperStudio.kt`, `Mappers.demo`).

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use neue_core::ai::chat::ToolUse;
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::compare::version_compare::{self, DeckChange};
use neue_core::duel::mapper::map_deal::MapDeal;
use neue_core::duel::mapper::mapper::{self as core, MapperRun, MapperSetup};
use neue_core::duel::mapper::mapper_files::{StarterRun, decode_starters};
use neue_core::duel::mapper::mapper_view::Order;
use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::mapper::starter_table;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::duel::mapper::train::gate_set::{GateDeal, GateSet};
use neue_core::duel::mapper::train::hardware_plan::HardwareProbe;
use neue_core::duel::mapper::train::net_prior::PriorNet;
use neue_core::duel::mapper::train::train_ladder::{self, TrainLadder};
use neue_core::duel::mapper::train::train_loop::{Progress, TrainHelper, TrainNote, TrainState};
use neue_core::duel::mapper::train::trainer::{Found, Trainer};
use neue_core::duel::mapper::train::trainer_link::{Eval, Step, TrainEvent};
use neue_core::duel::mapper::training_export;
use neue_core::duel::matches::series::match_series::{SeriesGame, SeriesMatch};
use neue_core::duel::matches::series::series_compare::{OpponentRun, SeriesCoverage, SeriesRun};
use neue_core::duel::search::ladder::bench;
use neue_core::json::Element;
use neue_core::kotlinx::{Map, constant};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::{Effects, Shelf, goldfish_deck};
use neue_pages::mapper::puzzles::Puzzles;
use neue_pages::mapper::runs::{Ask, name};
use neue_pages::mapper::series::Series;
use neue_pages::mapper::training::{Training, train_over};
use neue_pages::mapper::{Mappers, Show, Side, Tab};
use neue_pages::pages;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::{Caller, Host, Waiting};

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

/// The Mapper's run as the window has it.
fn seen(w: &Window) -> String {
    let Some(m) = w.hands.app.held::<Mappers>() else { return "never asked for".into() };
    format!("{:?}, {:?}, stopping {}, said {:?}", m.running().map(|r| r.kind), m.progress(), m.stopping(), m.said)
}

/// The window ticks, as a thread that found something wakes it, until `done`.
pub fn until(w: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    let mut last = (seen(w), Instant::now());
    while !done(w) {
        let now = seen(w);
        if now != last.0 {
            last = (now, Instant::now());
        }
        // Whether it was slow or stood still.
        let (saw, since) = (&last.0, last.1.elapsed().as_secs());
        assert!(begun.elapsed() < Duration::from_mins(2), "{what} never came; for {since} s it was {saw}");
        std::thread::sleep(Duration::from_millis(5));
        w.hands.dispatch(Input::Tick);
    }
    w.hands.lay_out();
}

/// A tool of Ai's called, and what it came to: whether it was refused, and its words.
pub fn asked(w: &mut Window, name: &str, input: &str) -> (bool, String) {
    let waiting = asking(w, name, input);
    came(w, name, &waiting)
}

/// A tool of Ai's called, everything it may do allowed.
pub fn asking(w: &mut Window, name: &str, input: &str) -> Waiting {
    let Ok(Element::Object(input)) = neue_core::json::parse(input) else { panic!("{input}") };
    let made = ToolUse { id: "call".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    app(w).update_settings(|s| (s.ai.tiers.write, s.ai.tiers.outward) = ("allow".into(), "allow".into()));
    app(w).with(|h: &mut Host, _| h.calls()).ask(made, Caller::default)
}

/// What it came to.
pub fn came(w: &mut Window, name: &str, waiting: &Waiting) -> (bool, String) {
    let came = std::cell::RefCell::new(None);
    until(w, name, |_| {
        let mut came = came.borrow_mut();
        if came.is_none() {
            *came = waiting.now();
        }
        came.is_some()
    });
    let result = came.into_inner().expect("an answer");
    (result.is_error, result.content)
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
    // The studio is a desktop: it has the Training tab at every size.
    train_over(app, std::sync::Arc::new(Untrained));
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

/// The studio's two networks: the first in use, the second judged against it and kept as a file.
fn networks() -> TrainLadder {
    let each =
        |x: f64| training_export::board_heads().iter().map(|h| format!("\"{h}\":{x}")).collect::<Vec<_>>().join(",");
    let gate = |of: &str, own: f64, other: f64| {
        format!(
            r#"{{{of},"valueError":{{{}}},"againstError":{{{}}},"hands":40,"budget":20000}}"#,
            each(own),
            each(other)
        )
    };
    let first = r#""candidate":1,"against":0,"promote":true,"wins":26,"losses":7,"ties":7,"p":0.0012,"score":0.74,"low":0.59,"high":0.86,"elo":181.0,"eloLow":64.0,"eloHigh":315.0,"recall":0.71,"againstRecall":0.58,"why":"It found more of the front on 26 hands and less on 7 (p 0.001): search rating +181.""#;
    let second = r#""candidate":2,"against":1,"wins":15,"losses":13,"ties":12,"p":0.425,"score":0.525,"low":0.37,"high":0.67,"elo":17.0,"eloLow":-92.0,"eloHigh":125.0,"recall":0.73,"againstRecall":0.71,"why":"Its edge is not clear yet: more of the front on 15 hands, less on 13 (p 0.425, needed below 0.05).""#;
    let text = format!(
        r#"{{"version":1,"deckId":"studio","inUse":1,"attempts":1,"versions":[
{{"version":1,"file":"nets/net-1.onnx","tier":"M","round":1,"records":38400,"promoted":true,"rated":{{"version":1,"elo":1181.0,"low":1064.0,"high":1315.0,"parent":0,"hands":40}}}},
{{"version":2,"file":"nets/net-2.onnx","tier":"M","round":2,"records":40100,"rated":{{"version":2,"elo":1198.0,"low":1089.0,"high":1306.0,"parent":1,"hands":40}}}}],
"gates":[{},{}]}}"#,
        gate(first, 0.4, 0.9),
        gate(second, 0.38, 0.4)
    );
    train_ladder::decode(&text).expect("a ladder")
}

/// `studioTraining`: the switch on, a machine probed, two networks judged and a third being trained, all of it made up.
/// A desktop's trainer on a computer that has no Python.
struct Untrained;

impl Trainer for Untrained {
    fn python(&self, _: &str) -> Option<Found> {
        None
    }

    fn missing(&self, _: &Found) -> Result<Vec<&'static str>, String> {
        Err("There is no Python.".into())
    }

    fn probe(&self, _: &Found, _: &std::path::Path) -> Result<HardwareProbe, String> {
        Err("There is no Python.".into())
    }

    fn helper(&self, _: &Found, _: &std::path::Path) -> Result<Box<dyn TrainHelper>, String> {
        Err("There is no Python.".into())
    }

    fn load(&self, _: &std::path::Path, _: i32) -> Result<std::rc::Rc<dyn PriorNet>, String> {
        Err("There is no engine.".into())
    }

    fn close(&self) {}
}

fn trained(app: &mut App, moment: &str) {
    let probe = HardwareProbe {
        device: "cuda".into(),
        device_name: "NVIDIA GeForce RTX 4070".into(),
        memory_bytes: 12 << 30,
        cpu_cores: 16,
        torch: "2.6.0".into(),
        steps_per_s: 312.4,
    };
    app.update_settings(|s| (s.mapper_train.on, s.mapper_train.probe) = (true, Some(probe)));
    app.with(|m: &mut Mappers, _| m.tab = Tab::Training);
    let python = Found { command: vec!["python3".into()], version: "Python 3.12.3".into() };
    app.with(|t: &mut Training, app| {
        t.demo(app, python, moment == "running");
        if moment == "first" {
            return;
        }
        t.curves.add(TrainEvent::Start { tier: "M".into(), records: 41_200, skipped: 0 });
        for s in (20..=1_400).step_by(20) {
            let at = f64::from(s);
            let loss = 0.85 + 1.9 * (-at / 380.0).exp() + 0.04 * (at / 37.0).sin();
            t.curves.add(TrainEvent::Step(Step {
                step: s,
                loss,
                policy_loss: loss * 0.72,
                value_loss: loss * 0.28,
                lr: 3e-4,
                steps_per_second: 41.0,
            }));
            if s % 280 == 0 {
                let of = |a: f64, b: f64| vec![("interruptions".to_string(), a), ("negates".to_string(), b)];
                t.curves.add(TrainEvent::Eval(Eval {
                    step: s,
                    val_loss: loss + 0.12,
                    top1: 0.38 + at / 6_000.0,
                    value_error: of(0.41, 0.33),
                    objective: loss + 0.1,
                    baseline: of(0.92, 0.71),
                    held_out: true,
                }));
            }
        }
        let each = |x: f64| Map(training_export::board_heads().into_iter().map(|h| (h, x)).collect::<Vec<_>>());
        let deal = |k: i32| GateDeal {
            deal: MapDeal::new(vec![k], k % 2 == 0, 1, Vec::new()),
            front: vec![format!("b{k}")],
            most: each(1.0),
            moves: 9_000,
            bare: 0.5,
        };
        let set: GateSet = constant("{}");
        t.gate_set = Some(GateSet { print: "studio".into(), hands: (0..40).map(deal).collect(), ..set });
        t.ladder = networks();
        let log = |by: &str, what: &str| TrainNote { at: 1, by: by.into(), what: what.into() };
        let running = moment == "running";
        t.state = TrainState {
            round: 3,
            phase: if running { "training" } else { "gating" }.into(),
            candidate: 3,
            trained: true,
            records: 41_200,
            said: if running { "" } else { "Paused before the gate: Resume or Judge carries on." }.into(),
            log: vec![
                log("loop", "Network 1 passed the gate and is in use."),
                log("loop", "Network 2 did not pass the gate: it stays a file."),
                log("ai", "Set the training (the held-out objective was still falling): epochs 6"),
                log("person", "Started a round"),
                log("loop", "Mapped round 3: 41,200 records"),
            ],
            ..t.state.clone()
        };
        let last = t.curves.steps.last().cloned().map(TrainEvent::Step);
        t.progress = running.then(|| Progress { phase: "training", event: last, ..Progress::default() });
    });
}

/// What the studio opens over the page: a comparison, a search of the ratios, a series, the puzzles.
pub fn over_page(app: &mut App, shot: &Shot) {
    match shot.arg("puzzles") {
        Some("save") => pages::save_puzzle(app),
        Some(how) => {
            train_over(app, std::sync::Arc::new(Untrained));
            app.with(|z: &mut Puzzles, app| {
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
            });
        }
        None => {}
    }
    if shot.arg("mapper-compare") == Some("result") {
        pages::show_compare(app, None);
    }
    if shot.arg("mapper-tab") == Some("stress") && shot.arg("mapper-stress-select") != Some("none") {
        pages::show_line(app);
    }
    if shot.arg("mapper-tab") == Some("training") {
        trained(app, shot.arg("mapper-train").unwrap_or("running"));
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
