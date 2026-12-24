//! A card's history through a region's lists: each list's names are asked of the pool once, however many cards are read
//! (`BanlistHistory.reached`). `cargo test --release -p neue-core --test banlist_history -- --ignored --nocapture` says what
//! that is worth.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Instant;

use neue_core::cards::banlists::{BanSpell, BanlistHistory, LimitationList, Lookup, Reached};
use neue_core::model::card::{BanStatus, Card, CardId, Format};

const LISTS: i32 = 60;
const NAMED: i32 = 150;

fn card(n: i32) -> Card {
    Card { id: CardId(900_000_000 + n), name: format!("Made-up card {n}"), ..Card::default() }
}

/// Sixty lists of a hundred and fifty names the pool writes another way, each one card further on than the last.
fn history() -> BanlistHistory {
    let list = |i: i32| {
        let names = (i..i + NAMED).map(|n| (format!("As printed {n}"), BanStatus::Forbidden)).collect();
        LimitationList::new(Format::Tcg, &format!("List {i:03}"), &format!("{}-01-01", 1_960 + i), None, names)
    };
    BanlistHistory::new(Format::Tcg, &(0..LISTS).map(list).collect::<Vec<_>>())
}

fn pool() -> HashMap<String, Card> {
    (1..=LISTS + NAMED).map(|n| (format!("As printed {n}"), card(n))).collect()
}

#[test]
fn a_list_s_names_are_asked_of_the_pool_once_for_every_card_read() {
    let (history, pool, asked) = (history(), pool(), Cell::new(0));
    let lookup = |name: &str| {
        asked.set(asked.get() + 1);
        pool.get(name)
    };
    let lookup: &Lookup<'_> = &lookup;
    let read = |kept: Option<&Reached>| -> Vec<Vec<BanSpell>> {
        let each = (1..=LISTS + NAMED).chain([900]).map(card);
        each.map(|c| history.history_of_card(&c, Some((lookup, kept.unwrap_or(&Reached::default()))))).collect()
    };
    let apart = read(None);
    let one_look = LISTS * NAMED;
    assert_eq!(asked.replace(0), one_look * (LISTS + NAMED + 1), "a look on its own reads each list once");
    let kept = Reached::default();
    assert_eq!(read(Some(&kept)), apart);
    assert_eq!(asked.get(), one_look);
    assert_eq!(read(Some(&kept)), apart);
    assert_eq!(asked.get(), one_look, "and never again");
    assert!(apart.last().is_some_and(Vec::is_empty) && apart.iter().filter(|spells| !spells.is_empty()).count() > 200);
}

#[test]
fn a_card_its_lists_name_asks_the_pool_nothing() {
    let history = history();
    let named = Card { name: "As printed 100".into(), ..card(100) };
    let none = |_: &str| -> Option<&Card> { panic!("the pool was asked") };
    assert_eq!(history.history_of_card(&named, Some((&none, &Reached::default()))).len(), 1);
}

#[test]
#[ignore = "a measure, read by hand"]
fn what_a_look_costs() {
    let (history, pool) = (history(), pool());
    let lookup = |name: &str| pool.get(name);
    let kept = Reached::default();
    for (called, reached) in [("each look on its own", None), ("kept between looks", Some(&kept))] {
        let begun = Instant::now();
        for n in 1..=200 {
            let fresh = Reached::default();
            std::hint::black_box(history.history_of_card(&card(n), Some((&lookup, reached.unwrap_or(&fresh)))));
        }
        println!("{called}: {:?} a look", begun.elapsed() / 200);
    }
}
