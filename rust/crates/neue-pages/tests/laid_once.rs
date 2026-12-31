//! One press, one notch of the wheel and one letter lay a page out once each, and what is drawn is the page laid out afresh,
//! pixel for pixel. Laid out a second time, as each was that needed something of what the first brought, it costs as much again.
//!
//! What each takes, by instructions, which another program at work does not move:
//! `NEUE_LAID="World wheel" valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*laid_once::counted*'
//! <the test's program> --ignored --exact what_each_takes`

use neue_pages_common as common;

use std::sync::OnceLock;

use common::hands::Hands;
use common::shootout::{self as made_up, Ask};
use common::table::Table;
use common::window::{Window, painted};
use common::{ai, demo, effects, mapper, worlds};
use neue_core::ai::report::book::guide_book;
use neue_core::duel::action::{DuelAction, Lp};
use neue_core::duel::state::ZoneKind;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::effects::Effects;
use neue_pages::library;
use neue_pages::prep::{Prep, Tab};
use neue_pages::reader::{page as reader, shelf};
use neue_pages::shell::{App, Drawn, PageId};
use neue_pages::shootout::View;
use neue_pages::webs::Webs;
use neue_pages::world::{LineKind, Worlds};
use neue_store::decks::{self, StoredDeck};

const SIZE: (i32, i32) = (1366, 768);
const PAGES: [&str; 14] = [
    "Prep", "Shootout", "World", "Reader", "Settings", "Found", "Builder", "Decks", "Siding", "Format", "Mapper",
    "Effects", "Duel", "Ai",
];
/// Where there are cards to carry.
const CARRIES: [&str; 2] = ["Builder", "Duel"];
/// How many moves of the pointer a card is carried by.
const MOVES: u8 = 20;

fn bare(page: PageId, seeds: impl FnOnce(&mut Window)) -> Window {
    // The settings of a topic are few: they are scrolled in a window less tall.
    let size = if page == PageId::Settings { (SIZE.0, 420) } else { SIZE };
    let mut w = Window::over(Form::Desk, size, 1.0, PageId::Builder);
    seeds(&mut w);
    w.go(page);
    w.settled();
    w
}

/// A duel of a thousand moves, its last lines in view.
fn long_duel() -> Table {
    let mut t = Table::new(Form::Desk, SIZE, 1.0);
    let lp = |n: i32| DuelAction::Lp(Lp { seat: n % 2, delta: -1, set: None });
    t.duels(|d, app| d.act(app, &(0..1_000).map(lp).collect::<Vec<_>>(), Some(0)));
    t.still();
    t
}

/// The wall's clock, stopped where it was first looked at.
fn stood() -> i64 {
    static AT: OnceLock<i64> = OnceLock::new();
    *AT.get_or_init(library::now)
}

/// A page as it is worked in, and what is pressed, where the wheel is turned and what is written in.
fn opened(page: &str, what: &str) -> (Window, [&'static str; 3]) {
    let (mut w, names) = opened_running(page, what);
    // The World's taskbar says the time, and a minute that turns between two drawings of a page is no layout's doing.
    if ["World", "Effects"].contains(&page) {
        w.hands.app.with(|worlds: &mut Worlds, _| (worlds.clock, worlds.desk.clock) = (stood, stood));
        w.hands.lay_out();
    }
    (w, names)
}

/// The same, the clock of World's going on.
fn opened_running(page: &str, what: &str) -> (Window, [&'static str; 3]) {
    match page {
        "Prep" => {
            let w = bare(PageId::Prep, |w| {
                demo::prep(&mut w.hands.app);
                w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
            });
            (w, ["prep:tab:1", "prep:in:name", "prep:in:name"])
        }
        "Shootout" => {
            let view = if what == "letter" { View::Trial } else { View::Results };
            let w = bare(PageId::Shootout, |w| {
                let ids = w.ids();
                made_up::demo(&mut w.hands.app, &ids[0], Some(ids[1].as_str()), &Ask::of(20, view));
            });
            (w, ["shootout:results", "", ""])
        }
        "World" => {
            let mut w = bare(PageId::World, |w| worlds::seed(&mut w.hands.app, false));
            let text = (0..200).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
            w.hands.app.with(|x: &mut Worlds, app: &mut App| {
                x.write(app, "long.js", &text, YOU).expect("written");
                x.open_in_editor(app, "long.js");
                (0..200).for_each(|i| x.line(LineKind::Out, format!("out {i}")));
                x.desk.open(&BuiltInApp::Editor.app());
            });
            w.settled();
            (w, ["world:apps", "world:field:code", "world:field:code"])
        }
        "Reader" => {
            let mut w = Window::over(Form::Desk, SIZE, 1.0, PageId::Builder);
            let app = &mut w.hands.app;
            library::save_builder(app).expect("the deck is saved");
            let deck = app.builder.deck_id.clone().expect("a kept deck");
            let guide = include_str!("../../../../fixtures/ui/reader/guide.json");
            shelf::write(app, &guide_book::path(&deck), guide).expect("the guide is written");
            reader::open(app, None);
            (0..3).for_each(|_| w.settled());
            if what == "letter" {
                // Open, they hold the page under them still.
                w.click("reader:contents");
                w.settled();
            }
            (w, ["reader:edit", "", "reader:find"])
        }
        "Settings" => {
            let mut w = bare(PageId::Settings, |_| {});
            // A family whose settings are more than are seen at once.
            let long = |w: &Window| w.hands.page.scroll("scroll:settings:detail").is_some_and(|(_, most)| most > 20);
            for family in 0..6 {
                if !long(&w) {
                    w.click(&format!("settings:family:{family}"));
                }
            }
            assert!(long(&w), "one of them is");
            (w, ["settings:family:5", "", "settings:find"])
        }
        _ => opened_too(page, what),
    }
}

/// The same of the rest of the pages.
fn opened_too(page: &str, what: &str) -> (Window, [&'static str; 3]) {
    match page {
        "Found" => {
            let mut w = bare(PageId::Settings, |_| {});
            w.click("settings:find");
            w.typed("e");
            w.settled();
            (w, ["settings:find", "", "settings:find"])
        }
        "Builder" => {
            let mut w = Window::over(Form::Desk, SIZE, 1.0, PageId::Builder);
            let b = &mut w.hands.app.builder;
            // A pool as large as the game's, searched on a thread as the app searches it.
            let card = |i: i32| Card {
                id: CardId(900_100_000 + i),
                name: format!("Made-up Lantern {i}"),
                type_name: "Effect Monster".into(),
                description: "Once per turn, you can add 1 \"Lantern\" card to your hand. ".repeat(5),
                ..Card::default()
            };
            let pool = b.cards.cards().iter().cloned().chain((0..14_000).map(card)).collect();
            b.renew_pool(CardIndex::build(pool));
            b.away = Some(w.hands.app.waker.clone());
            mapper::until(&mut w, "the whole pool", |w| w.hands.app.builder.results().1 > 14_000);
            (w, ["deck:groups", "wheel:pool", "field:search"])
        }
        "Decks" => {
            let mut w = Window::over(Form::Desk, SIZE, 1.0, PageId::Builder);
            let main: Vec<CardId> = w.hands.app.builder.cards.cards().iter().take(6).map(|card| card.id).collect();
            let db = w.hands.app.library.as_deref().expect("a library");
            for i in 0..300_i64 {
                let deck = Deck { main: main.clone(), ..Deck::default() };
                let (id, name, notes) = (format!("d{i}"), format!("Marsh Choir {i}"), String::new());
                let entry = DeckEntry { id, name, deck, created_at: 1, updated_at: 1_000_000 - i, notes };
                decks::put(db, &StoredDeck { entry, extended: None }).expect("kept");
            }
            w.go(PageId::Decks);
            w.settled();
            (w, ["decks:find", "", "decks:find"])
        }
        "Siding" => {
            // Lower, its note is only partly in sight, and a press in it brings its caret there.
            let size = if what == "letter" { SIZE } else { (SIZE.0, 420) };
            let mut w = Window::over(Form::Desk, size, 1.0, PageId::Format);
            let ids = w.ids();
            w.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
            w.settled();
            (w, ["siding:turn:1", "", "siding:note"])
        }
        "Format" => {
            let w = Window::over(Form::Desk, (SIZE.0, 420), 1.0, PageId::Format);
            (w, ["format:view:1", "", "format:name"])
        }
        "Mapper" => {
            let mut w = mapper::page(Form::Desk, SIZE, 1.0, |_| ());
            if what == "letter" {
                w.click("mapper:settings");
                w.settled();
            }
            (w, ["mapper:tab:1", "", "mapper:in:seed"])
        }
        "Effects" => {
            // The reason of its first warning is written below what a lower window shows.
            let mut w = Window::bare(Form::Desk, if what == "letter" { (SIZE.0, 1200) } else { SIZE }, 1.0);
            effects::stock(&mut w.hands.app, "library");
            w.hands.app.builder.deck_id = Some("demo".into());
            effects::open(&mut w);
            mapper::until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
            if what == "letter" {
                w.click("effects:accept:900000001:lint-opt-copy");
                w.settled();
            }
            (w, ["effects:tab:1", "", "effects:in:why:900000001:lint-opt-copy"])
        }
        "Duel" => {
            let t = long_duel();
            (t.window, ["duel:log:thinking", "scroll:duel:log", "duel:say"])
        }
        "Ai" => {
            let (mut w, _) = ai::open((Form::Desk, SIZE, 1.0));
            ai::show(&mut w, ai::long(200));
            (w, ["ai:more", "scroll:ai", "ai:box"])
        }
        _ => panic!("no page called {page}"),
    }
}

/// `input` as a window takes it, and how many times it laid the page out. What it left drawn is what is drawn afresh.
fn laid(hands: &mut Hands, input: Input<'_>) -> usize {
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    let outcome = hands.shell.input(&mut hands.app, &drawn, input, hands.clock);
    hands.clock += 40;
    if outcome.redraw { lays(hands, &format!("{input:?}")) } else { 0 }
}

/// How many times the window is laid out for one frame. What that left drawn is what is drawn afresh.
fn lays(hands: &mut Hands, what: &str) -> usize {
    let (width, height) = hands.size;
    let mut times = 0;
    let mut page = loop {
        hands.shell.prepare(&mut hands.app, hands.size);
        let page = hands.shell.lay_out(&hands.kit, &hands.app, width, height);
        times += 1;
        let drawn = Drawn { placed: &page, size: hands.size, density: hands.kit.density };
        if !hands.shell.settle(&mut hands.app, &drawn) {
            break page;
        }
    };
    let once = painted(hands.size, |canvas| page.paint(canvas));
    hands.lay_out();
    let afresh = painted(hands.size, |canvas| hands.page.paint(canvas));
    assert!(once == afresh, "{what}: drawn as it is afresh");
    times
}

fn wheel(notches: f32) -> Input<'static> {
    Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 })
}

fn middle(w: &Window, name: &str) -> (f32, f32) {
    if w.has(name) {
        return w.at(name);
    }
    let r = w.hands.page.whole(name).unwrap_or_else(|| panic!("no {name}"));
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

/// The inputs of one of the three, in order.
fn inputs(w: &Window, what: &str, [pressed, over, written]: [&str; 3]) -> Vec<Input<'static>> {
    let press = |name: &str| {
        let (x, y) = w.at(name);
        vec![Input::Moved(x, y), Input::Pressed(x, y, Button::Primary, false), Input::Released(x, y, Button::Primary)]
    };
    match what {
        "press" => press(pressed),
        "wheel" => {
            let (width, height) = (w.hands.size.0 as f32, w.hands.size.1 as f32);
            let (x, y) = if over.is_empty() { (width * 0.7, height * 0.6) } else { middle(w, over) };
            vec![Input::Moved(x, y), wheel(1.0), wheel(1.0), wheel(-1.0)]
        }
        // Shootout is answered by its keys.
        _ if written.is_empty() => ["1", "2"].map(|key| Input::Key(key, false, false, false)).to_vec(),
        _ => press(written).into_iter().chain([Input::Typed("a"), Input::Typed("b")]).collect(),
    }
}

#[test]
fn a_press_a_notch_and_a_letter_lay_a_page_out_once() {
    let mut wrong = Vec::new();
    for page in PAGES {
        for what in ["press", "wheel", "letter"] {
            let (mut w, names) = opened(page, what);
            let mut most = 0;
            for input in inputs(&w, what, names) {
                let times = laid(&mut w.hands, input);
                most = most.max(times);
                // A long note given the keys is scrolled to its caret, which nobody knows the place of before it is laid out.
                let brought = page == "Siding" && matches!(input, Input::Released(..) | Input::Pressed(..));
                // Another deck's row comes under the still pointer, and shows its actions there (B939), as another card does its hover.
                let under = page == "Decks" && matches!(input, Input::Wheel(_));
                if times > 1 + usize::from(brought || under) {
                    wrong.push(format!("{page}, a {what}: {input:?} laid it out {times} times"));
                }
            }
            if most == 0 {
                wrong.push(format!("{page}, a {what}: nothing came of it"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The page as cards are carried on it, and where one is taken up and let go.
fn carrying(page: &str) -> (Window, [(f32, f32); 2]) {
    if page == "Duel" {
        let t = long_duel();
        let ends = [t.card(t.hand(t.bottom())[0]), t.at_zone(t.bottom(), ZoneKind::Monster, 4)];
        return (t.window, ends);
    }
    let w = opened(page, "drag").0;
    let ends = ["card:main:0", "card:main:13"].map(|name| w.hands.middle(name));
    (w, ends)
}

/// The pointer taking a card up and carrying it, a frame between two moves.
fn carries([from, to]: [(f32, f32); 2]) -> (Vec<Input<'static>>, Vec<Input<'static>>) {
    let at = |i: u8| {
        let part = f32::from(i) / f32::from(MOVES);
        Input::Moved(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
    };
    let taken = vec![at(0), Input::Pressed(from.0, from.1, Button::Primary, false), at(2), Input::Tick];
    (taken, (3..MOVES + 3).flat_map(|i| [at(i), Input::Tick]).collect())
}

#[test]
fn a_card_carried_lays_a_page_out_once_a_move_at_most() {
    for page in CARRIES {
        let (mut w, ends) = carrying(page);
        let (taken, moves) = carries(ends);
        for input in taken {
            w.hands.dispatch(input);
        }
        let times: Vec<usize> = moves.into_iter().map(|input| laid(&mut w.hands, input)).collect();
        println!("{page}: {times:?}");
        assert!(times.iter().all(|times| *times < 2), "{page}: {times:?}");
    }
}

#[test]
fn a_window_made_larger_or_smaller_is_laid_out_once_a_step() {
    let mut wrong = Vec::new();
    for page in PAGES {
        let mut w = opened(page, "resize").0;
        for by in [-24, -24, 40, 120] {
            w.hands.size = (w.hands.size.0 + by, w.hands.size.1 + by / 2);
            let times = lays(&mut w.hands, page);
            if times > 1 {
                wrong.push(format!("{page}, by {by}: {times} times"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[inline(never)]
fn counted(hands: &mut Hands, inputs: &[Input<'_>]) {
    for input in inputs {
        hands.dispatch(*input);
        hands.clock += 16;
    }
}

#[inline(never)]
fn counted_step(hands: &mut Hands) {
    hands.lay_out();
}

#[test]
#[ignore = "a measure, for a program that counts"]
fn what_each_takes() {
    let asked = std::env::var("NEUE_LAID").unwrap_or_else(|_| "Prep press".into());
    let (page, what) = asked.split_once(' ').expect("a page and what is done");
    if what == "resize" {
        let mut w = opened(page, what).0;
        w.hands.size.0 -= 24;
        return counted_step(&mut w.hands);
    }
    // What leads to it is not counted: the pointer brought there, the field given the keys, and the card taken up.
    let (mut w, before, last) = if what == "drag" {
        let (w, ends) = carrying(page);
        let (taken, moves) = carries(ends);
        (w, taken, moves)
    } else {
        let (w, names) = opened(page, what);
        let mut inputs = inputs(&w, what, names);
        let last = inputs.split_off(inputs.len() - 1);
        (w, inputs, last)
    };
    for input in before {
        w.hands.dispatch(input);
        w.hands.clock += 40;
    }
    counted(&mut w.hands, &last);
}
