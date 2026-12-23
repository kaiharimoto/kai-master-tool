//! A hand's condition that names cards whose names hold commas, or names a card by its passcode
//! (`docs/improve/names-with-commas.md`).

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

/// A card's passcode, its copies and its name. No two counts are alike, so no two readings of a list are.
const CARDS: &[(i32, usize, &str)] = &[
    (900_000_001, 1, "Lamp"),
    (900_000_002, 2, "Lamp, Keeper of Tin"),
    (900_000_003, 4, "Keeper of Tin, the Bell"),
    (900_000_004, 8, "Salt, Iron, and Rain"),
    (900_000_005, 16, "Kettle"),
    // One card by two artworks.
    (900_000_006, 3, "Two Faces"),
    (900_000_007, 3, "Two Faces"),
    // No name is known for this one.
    (900_000_008, 1, ""),
];

fn name(id: CardId) -> Option<String> {
    CARDS.iter().find(|c| c.0 == id.0 && !c.2.is_empty()).map(|c| c.2.to_string())
}

fn groups() -> DeckGroups {
    let group = DeckGroup { id: "g".into(), name: "Bricks, mostly".into(), color: 0, order: 0 };
    DeckGroups { groups: vec![group], assignments: vec![(CardId(900_000_005), "g".into())], fitted: Vec::new() }
}

fn ask<T>(condition: &str, answer: impl FnOnce(&HandGoal, Over) -> T) -> T {
    let main: Vec<CardId> = CARDS.iter().flat_map(|c| std::iter::repeat_n(CardId(c.0), c.1)).collect();
    let goal =
        HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: Vec::new(), condition: condition.into() };
    answer(&goal, Over { main: &main, groups: &groups(), name: &name, searchers: None })
}

/// Holds `condition` to at least one of `copies` cards of the 38.
fn counts(condition: &str, copies: i32) {
    let odds = ask(condition, goal_count::odds).unwrap_or_else(|e| panic!("{condition}: {e}"));
    let none = |hand: i32| (0..hand).map(|i| f64::from(38 - copies - i) / f64::from(38 - i)).product::<f64>();
    assert!((odds.first - (1.0 - none(5))).abs() < 1e-12, "{condition}: {} is not {copies} cards", odds.first);
    assert!((odds.second - (1.0 - none(6))).abs() < 1e-12, "{condition}: {} is not {copies} cards", odds.second);
}

fn refused(condition: &str, word: &str) {
    let why = ask(condition, goal_count::problem).unwrap_or_else(|| panic!("{condition} was read"));
    assert!(why.starts_with(&format!("\u{201c}{word}\u{201d} is neither")), "{condition}: {why}");
}

#[test]
fn a_name_with_a_comma_is_one_name_wherever_it_stands() {
    counts("any(Lamp, Keeper of Tin)>=1", 2);
    counts("any(Lamp, Keeper of Tin, Kettle)>=1", 18);
    counts("any(Kettle, Lamp, Keeper of Tin)>=1", 18);
    counts("any(Lamp, Lamp, Keeper of Tin)>=1", 3);
    counts("any(Salt, Iron, and Rain, Lamp)>=1", 9);
    counts("any(salt,iron ,  AND RAIN)>=1", 8);
}

#[test]
fn quotes_keep_a_name_whole_and_apart() {
    counts("any(\"Lamp, Keeper of Tin\", Kettle)>=1", 18);
    counts("any(Kettle, \"Salt, Iron, and Rain\")>=1", 24);
    // Two names in quotes of their own are never one: “Keeper of Tin” is no card.
    refused("any(\"Lamp\", \"Keeper of Tin\")>=1", "Keeper of Tin");
    // Quotes round a list are still a list, as they were.
    counts("any(\"Lamp, Kettle\")>=1", 17);
}

#[test]
fn a_list_is_read_the_way_that_uses_every_piece() {
    // “Lamp, Keeper of Tin” first would leave “the Bell”, which is no card.
    counts("any(Lamp, Keeper of Tin, the Bell)>=1", 5);
    counts("any(Lamp, Keeper of Tin, Keeper of Tin, the Bell)>=1", 6);
}

#[test]
fn a_list_no_reading_uses_whole_names_the_piece_that_failed() {
    refused("any(Lamp, Keeper of Tin, Ketle)>=1", "Ketle");
    refused("any(Ketle, Lamp, Keeper of Tin)>=1", "Ketle");
    refused("any(Salt, Iron, Kettle)>=1", "Salt");
}

#[test]
fn a_group_may_hold_a_comma_too() {
    counts("any(Bricks, mostly, Lamp)>=1", 17);
}

#[test]
fn a_passcode_counts_every_artwork_of_its_card() {
    counts("900000006>=1", 6);
    counts("any(900000007, Lamp, Keeper of Tin)>=1", 8);
    counts("900000008>=1", 1);
    refused("900000009>=1", "900000009");
    refused("99999999999>=1", "99999999999");
}

#[test]
fn an_empty_place_in_a_list_is_passed_over() {
    counts("any(, Lamp, Keeper of Tin,, \"\", Kettle,)>=1", 18);
}
