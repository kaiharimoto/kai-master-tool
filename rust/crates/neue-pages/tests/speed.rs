//! What holds the window, measured and never held to a number a machine might miss:
//! `cargo test --release -p neue-pages --test speed -- --ignored --nocapture --test-threads 1`.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::table::Table;
use neue_core::duel::action::{self, DuelAction};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_pages::desk::Input;

fn told(what: &str, mut took: Vec<Duration>) {
    took.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1_000.0;
    println!("{what}: {:.1} ms in the middle, {:.1} ms at most", ms(took[took.len() / 2]), ms(took[took.len() - 1]));
}

/// A move of a long duel, its file and all.
#[test]
#[ignore = "a measurement"]
fn a_move_of_a_long_duel() {
    for away in [false, true] {
        for entries in [100, 1_000, 4_000] {
            let mut t = Table::desk();
            let waker = t.window.hands.app.waker.clone();
            t.window.hands.app.builder.away = away.then_some(waker);
            t.duels(|d, app| d.reload(app));
            let lp = |n: i32| DuelAction::Lp(action::Lp { seat: n % 2, delta: -1, set: None });
            t.duels(|d, app| d.act(app, &(0..entries).map(lp).collect::<Vec<_>>(), Some(0)));
            let took = (0..40).map(|n| {
                // The move and its file alone: the page is laid out after.
                let took = t.duels(|d, app| {
                    let begun = Instant::now();
                    assert!(d.act(app, &[lp(n)], Some(0)));
                    begun.elapsed()
                });
                std::thread::sleep(Duration::from_millis(80));
                took
            });
            let took = took.collect();
            told(
                &format!("a move after {entries} entries, a window that {}", ["waits", "does not"][usize::from(away)]),
                took,
            );
        }
    }
}

/// A letter typed into the search of a pool as large as the game's.
#[test]
#[ignore = "a measurement"]
fn a_letter_typed_in_the_pools_search() {
    for away in [false, true] {
        let mut hands = common::window::Window::desk(neue_pages::shell::PageId::Builder).hands;
        let words = ["Lantern", "Harbour", "Thimble", "Compass", "Orchard", "Saddle", "Kettle", "Upland"];
        let card = |n: usize| Card {
            id: CardId(900_100_000 + i32::try_from(n).expect("a number")),
            name: format!("Made-up {} {} {n}", words[n % 8], words[n / 8 % 8]),
            type_name: "Effect Monster".into(),
            description: format!(
                "Once per turn, you can add 1 \"{}\" card from your Deck to your hand. ",
                words[n / 64 % 8]
            )
            .repeat(5),
            ..Card::default()
        };
        hands.app.builder.renew_pool(CardIndex::build((0..14_752).map(card).collect()));
        hands.app.builder.away = away.then(|| hands.app.waker.clone());
        hands.app.builder.search_focused = true;
        hands.lay_out();
        let took = "lantern orchard".chars().map(|letter| {
            let begun = Instant::now();
            hands.dispatch(Input::Typed(&letter.to_string()));
            hands.lay_out();
            let took = begun.elapsed();
            let until = Instant::now() + Duration::from_millis(400);
            let mut longest = took;
            while Instant::now() < until {
                let begun = Instant::now();
                hands.dispatch(Input::Tick);
                hands.lay_out();
                longest = longest.max(begun.elapsed());
                std::thread::sleep(Duration::from_millis(10));
            }
            longest
        });
        let took = took.collect();
        told(&format!("a letter, a window that {}", ["waits", "does not"][usize::from(away)]), took);
    }
}

/// A turn of the wheel in a guide of some five hundred printed pages, as it is read and as its editor marks it up, with nine hundred
/// suggestions in it, a tenth of them on parts that a rewrite took out. On 1 January 2027: 7 ms and 18 ms at a desk.
#[test]
#[ignore = "a measurement"]
fn a_turn_of_the_wheel_in_a_long_guide() {
    use neue_core::ai::report::book::{book_suggestions, guide_book};
    use neue_pages::builder::Form;
    use neue_pages::desk::{Wheel, WheelSystem};
    use neue_pages::reader::{page, shelf};

    let (name, lines) = ("../../../fixtures/ui/reader/guide.json", "Lantern before the Kettle, and never both. ");
    let made = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).expect("a guide");
    let mut book: serde_json::Value = serde_json::from_str(&made).expect("json");
    let chapters = book["chapters"].as_array().expect("chapters").clone();
    let (mut all, mut targets) = (Vec::new(), Vec::new());
    for copy in 0..14 {
        for (c, chapter) in chapters.iter().enumerate() {
            let (mut chapter, id) = (chapter.clone(), format!("c{copy}-{c}"));
            chapter["id"] = id.clone().into();
            for (s, section) in chapter["sections"].as_array_mut().into_iter().flatten().enumerate() {
                let section_id = format!("{id}/{s}");
                section["id"] = section_id.clone().into();
                for (b, block) in section["blocks"].as_array_mut().into_iter().flatten().enumerate() {
                    block["id"] = format!("{section_id}/{b}").into();
                    if block["type"] == "text" {
                        block["text"] = lines.repeat(copy % 9 + 1).into();
                    }
                    targets.push((id.clone(), section_id.clone(), format!("{section_id}/{b}")));
                }
            }
            all.push(chapter);
        }
    }
    book["chapters"] = all.into();
    let items = (0..900).map(|n| {
        let (chapter, section, block) = &targets[n * 7 % targets.len()];
        let block = if n % 10 == 0 { format!("{block}-gone") } else { block.clone() };
        serde_json::json!({"id": format!("s{n}"), "pass": "p", "kind": "change", "text": lines, "at": 1, "state": (["OPEN", "CLEARED"][n % 2]),
            "target": {"chapter": chapter, "section": section, "block": block}})
    });
    let suggestions = serde_json::json!({"version": 1, "passes": [{"id": "p", "name": "A year's"}], "items": items.collect::<Vec<_>>()});
    for (form, width, height, density) in
        [(Form::Desk, 1920, 1080, 1.0), (Form::Phone { tall: true }, 1080, 2400, 2.625)]
    {
        let dir = tempfile::tempdir().expect("a folder");
        let root = neue_profile::DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut hands = common::hands::Hands::new(form, width, height, density);
        hands.app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        hands.app.folder = Some(root);
        neue_pages::library::save_builder(&mut hands.app).expect("the deck is saved");
        let deck = hands.app.builder.deck_id.clone().expect("a kept deck");
        shelf::write(&hands.app, &guide_book::path(&deck), &book.to_string()).expect("the guide");
        shelf::write(&hands.app, &book_suggestions::path(&deck), &suggestions.to_string()).expect("the suggestions");
        let begun = Instant::now();
        page::open(&mut hands.app, None);
        hands.lay_out();
        println!("{form:?}: open after {} ms", begun.elapsed().as_millis());
        for what in ["read", "marked up"] {
            let took = (0..300).map(|_| {
                let begun = Instant::now();
                hands.dispatch(Input::Moved(width as f32 * 0.6, height as f32 * 0.6));
                let wheel = Wheel { notches: 3.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
                hands.dispatch(Input::Wheel(wheel));
                begun.elapsed()
            });
            told(&format!("{form:?}, a turn of the wheel, {what}"), took.collect());
            page::turn_suggesting(&mut hands.app);
            hands.lay_out();
        }
    }
}
