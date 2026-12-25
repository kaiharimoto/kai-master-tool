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
