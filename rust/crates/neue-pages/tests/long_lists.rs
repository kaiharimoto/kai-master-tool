//! The lists that grow: a library of effects, a run's hands and a starter table of hundreds. Only what is in view is laid out,
//! and each row stands where it would with all of them there; what a row says follows what it is read from.

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::fs;
use std::time::Instant;

use common::effects::{open, stock};
use common::mapper::{app, mapper, page, says, until};
use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::duel::effects::goldfish::goldfish_browse::HandPick;
use neue_core::duel::effects::goldfish::goldfish_result::{GoldfishResult, HandEnd, HandOutcome};
use neue_core::duel::mapper::starter_table::Row;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::effects::goldfish::{GoldfishRuns, Shown};
use neue_pages::effects::{Effects, Tab};
use neue_pages::mapper::{Mappers, Side, Tab as MapperTab};

/// The first of the made-up cards of a long library.
const FIRST: i32 = 900_100_000;
const LANTERN: i32 = 900_000_001;

fn scroll(w: &mut Window, name: &str, by: f32) {
    w.hands.app.scrolls.insert(name.to_string(), by);
    w.hands.lay_out();
}

/// What there is to press in view called `prefix…`.
fn named(w: &Window, prefix: &str) -> Vec<String> {
    let all = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
    all.filter(|name| name.starts_with(prefix) && w.has(name)).collect()
}

/// Every row called `prefix…` stands one place down its list from wherever the list is scrolled, and in view there is no room
/// where rows ought to be. How many rows there were.
fn steady(w: &mut Window, list: &str, prefix: &str, step: usize) -> usize {
    let mut stood: BTreeMap<String, i32> = BTreeMap::new();
    scroll(w, list, 0.0);
    let most = w.hands.page.scroll(list).expect("it scrolls").1;
    for by in (0..=most).step_by(step) {
        scroll(w, list, by as f32);
        let of = |name: &str| Some(w.hands.page.whole(name)?[1] as i32 + by);
        let rows: Vec<(String, i32)> =
            named(w, prefix).into_iter().filter_map(|name| of(&name).map(|at| (name, at))).collect();
        for (name, at) in rows {
            let was = *stood.entry(name.clone()).or_insert(at);
            assert_eq!(was, at, "{name} scrolled by {by}");
        }
    }
    scroll(w, list, 0.0);
    stood.len()
}

/// How long one layout takes, the best of a few, with nothing changed.
fn layout(w: &mut Window) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..5 {
        let begun = Instant::now();
        w.hands.lay_out();
        best = best.min(begun.elapsed().as_secs_f64() * 1_000.0);
    }
    best
}

/// A library of `many` cards beside the studio's three, each a script with a warning, a third of them with a long name.
fn library(form: Form, size: (i32, i32), density: f32, many: i32) -> Window {
    let mut w = Window::bare(form, size, density);
    stock(app(&mut w), "library");
    let b = &mut app(&mut w).builder;
    b.deck_id = Some("demo".into());
    let model = b.cards.by_id(CardId(LANTERN)).expect("a card").clone();
    let mut pool = b.cards.cards().to_vec();
    pool.extend((0..many).map(|i| {
        let long = if i % 3 == 0 { " of the very long and winding name" } else { "" };
        Card { id: CardId(FIRST + i), name: format!("Made-up Row {i:04}{long}"), ..model.clone() }
    }));
    b.renew_pool(CardIndex::build(pool));
    let folder = w.dir.path().join("data").join("effects");
    let script = fs::read_to_string(folder.join("900000002.json")).expect("a script");
    for i in 0..many {
        let card = FIRST + i;
        fs::write(folder.join(format!("{card}.json")), script.replace("900000002", &card.to_string()))
            .expect("written");
    }
    open(&mut w);
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.settled();
    w
}

#[test]
fn a_long_library_stands_as_it_does_whole_and_a_reason_typed_moves_what_is_under_it() {
    let mut w = library(Form::Desk, (1920, 1080), 1.0, 300);
    says(&w, "2 of 33 cards play in the goldfish");
    let made = w.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("effects:card:")).count();
    assert!(made < 60, "{made} cards laid out");
    assert_eq!(steady(&mut w, "scroll:effects", &format!("effects:card:{}", FIRST / 1_000), 331), 300);
    println!("a library of 303: {:.1} ms a layout", layout(&mut w));

    // A row far down whose warning is being accepted: it grows by its field, and is as tall as it was once that is done.
    let accept = "effects:accept:";
    let most = w.hands.page.scroll("scroll:effects").expect("it scrolls").1;
    scroll(&mut w, "scroll:effects", most as f32 / 2.0);
    let press = named(&w, accept).into_iter().nth(1).expect("a warning");
    w.click(&press);
    let now = w.hands.page.scroll("scroll:effects").expect("it scrolls").1;
    assert!(now > most, "its field takes room: {most} then {now}");
    let of = &press[accept.len()..];
    w.click(&format!("effects:in:why:{of}"));
    w.typed("The text says so");
    w.key("enter");
    let card: i32 = of.split(':').next().expect("a card").parse().expect("a number");
    let e = w.hands.app.held::<Effects>().expect("read");
    let review = e.shelf().entry(&w.hands.app.builder.cards, card).and_then(|e| e.review.clone());
    assert_eq!(review.map(|r| r.accepted.len()), Some(1));
    w.settled();
    // Its row says it now, and the list is still steady: no height of before is left.
    steady(&mut w, "scroll:effects", &format!("effects:card:{}", FIRST / 1_000), 331);
}

#[test]
fn a_long_library_stands_so_on_a_phone_and_with_large_letters() {
    let mut w = library(Form::Phone { tall: true }, (1080, 2400), 2.625, 90);
    assert_eq!(steady(&mut w, "scroll:effects", &format!("effects:card:{}", FIRST / 1_000), 701), 90);
    let most = w.hands.page.scroll("scroll:effects").expect("it scrolls").1;
    app(&mut w).update_settings(|s| s.ai.enabled = false);
    w.settled();
    assert!(w.hands.page.scroll("scroll:effects").expect("it scrolls").1 < most, "no row asks Ai");
    steady(&mut w, "scroll:effects", &format!("effects:card:{}", FIRST / 1_000), 701);
}

#[test]
fn a_folder_that_cannot_be_looked_into_is_said() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    fs::write(w.dir.path().join("data").join("effects"), "not a folder").expect("written");
    open(&mut w);
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.settled();
    says(&w, "The library could not be read: ");
    assert!(!w.mentions("No card's effect is written yet"));
    // Where there is no folder, nothing was ever written.
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    open(&mut w);
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.settled();
    says(&w, "No card's effect is written yet");
}

#[test]
fn a_long_list_of_hands_stands_as_it_does_whole() {
    let mut w = library(Form::Desk, (1920, 1080), 1.0, 60);
    let main = w.hands.app.builder.deck.main.clone();
    app(&mut w).with(|e: &mut Effects, _| e.pane.tab = Tab::Goldfish);
    w.settled();
    until(&mut w, "the deck's file", |w| w.hands.app.held::<GoldfishRuns>().is_some_and(GoldfishRuns::read));
    let none = HandOutcome {
        index: 0,
        hand: Vec::new(),
        reduced: Vec::new(),
        end: HandEnd::NoLine,
        line: None,
        moves: 0,
        held_unknown: false,
        touched_unknown: false,
    };
    let empty = r#"{"deck":"d","library":"l","target":{"id":"t","deck":"demo","name":"Any","by":"person","at":0},"first":true,"hands":480,"seed":1,"budget":1,"reached":0,"noLine":480,"undecided":0}"#;
    let result: GoldfishResult = neue_core::kotlinx::constant(empty);
    let hand = |i: i32| HandOutcome {
        index: i,
        hand: (0..5 + i % 2).map(|k| main[((i + k) as usize) % main.len()].0).collect(),
        ..none.clone()
    };
    let result = GoldfishResult { outcomes: (0..480).map(hand).collect(), ..result };
    app(&mut w).with(|g: &mut GoldfishRuns, _| {
        g.put(Shown { result, setup: Err("made for this test".into()), kept: false, deck_id: Some("demo".into()) });
        g.listed = 480;
        g.picked = Some(HandPick::End(HandEnd::NoLine));
    });
    w.settled();
    println!("480 hands: {:.1} ms a layout", layout(&mut w));
    assert_eq!(steady(&mut w, "scroll:effects", "goldfish:hand:", 401), 480);
}

#[test]
fn a_long_starter_table_stands_as_it_does_whole() {
    let more = |side: &mut Side| {
        let table = side.starters.as_mut().expect("a table");
        let (row, codes) = (table.rows[0].clone(), table.rows.iter().flat_map(|r| r.cards.clone()).collect::<Vec<_>>());
        for i in 0..200 {
            let cards = vec![codes[i % codes.len()], codes[(i / 7) % codes.len()], FIRST + i as i32];
            table.rows.push(Row { cards, complete: i % 4 != 0, ..row.clone() });
        }
    };
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let mut w = page(form, size, density, more);
        app(&mut w).with(|m: &mut Mappers, _| m.tab = MapperTab::Starters);
        w.settled();
        let rows = mapper(&w).starter_rows().len();
        assert!(rows > 200);
        println!("{rows} starters: {:.1} ms a layout", layout(&mut w));
        let made = w.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("mapper:starter:")).count();
        assert!(made < 80, "{made} rows laid out");
        assert_eq!(steady(&mut w, "scroll:mapper", "mapper:starter:", 433), rows);

        // What the tab says is read again as what it stands on is another: the weights, the groups and the deck.
        let best = |w: &Window| w.said().into_iter().filter(|s| s.starts_with("Best: ")).collect::<Vec<_>>();
        let was = best(&w);
        assert!(!was.is_empty());
        app(&mut w).with(|m: &mut Mappers, _| {
            let heads: Vec<String> = m.query().weights.0.iter().map(|(head, _)| head.clone()).collect();
            for head in &heads {
                m.weigh(head, 0.0);
            }
            m.weigh("banished", 40.0);
            m.weigh("field", -9.0);
        });
        w.settled();
        assert_ne!(best(&w), was);
        assert!(!w.mentions("in Starters"));
        let one = mapper(&w).starter_rows().iter().find(|row| row.cards.len() == 1).expect("a card alone").cards[0];
        let groups = &mut app(&mut w).builder.groups.groups;
        groups.groups = vec![DeckGroup { id: "a".into(), name: "Starters".into(), color: 0, order: 0 }];
        groups.assignments = vec![(CardId(one), "a".into())];
        w.settled();
        while !w.mentions("in Starters") {
            let by = w.hands.page.scroll("scroll:mapper").expect("it scrolls");
            assert!(by.0 < by.1, "never said");
            scroll(&mut w, "scroll:mapper", by.0 as f32 + 300.0);
        }
        scroll(&mut w, "scroll:mapper", 0.0);
        let odds = |w: &Window| w.said().into_iter().find(|s| s.starts_with("Opening a mapped starter"));
        let was = odds(&w).expect("the chance");
        app(&mut w).builder.deck.main.retain(|id| id.0 != one);
        w.settled();
        assert_ne!(odds(&w), Some(was));
    }
}
