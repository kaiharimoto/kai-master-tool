//! A hand's condition that names cards whose names hold commas, or names a card by its passcode
//! (`docs/improve/names-with-commas.md`).

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

/// A card's passcode, its copies and its name. A list read wrongly counts other cards.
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
    (900_000_009, 7, "Fern, Moss"),
    (900_000_010, 5, "Fern"),
    (900_000_011, 6, "Moss"),
    (900_000_012, 6, "Tin \"Sun\" Hound"),
    (900_000_013, 5, "\"Old\" Hound, the Last"),
    (900_000_014, 4, "Bell (Old, Worn)"),
    (900_000_015, 6, "Bell (Cracked"),
    // A name that is another card's passcode.
    (900_000_016, 9, "900000001"),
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
    answer(&goal, Over { main: &main, groups: &groups(), name: &name, searchers: None, known: None })
}

/// Holds `condition` to at least one of `copies` cards of the 86.
fn counts(condition: &str, copies: i32) {
    let odds = ask(condition, goal_count::odds).unwrap_or_else(|e| panic!("{condition}: {e}"));
    let none = |hand: i32| (0..hand).map(|i| f64::from(86 - copies - i) / f64::from(86 - i)).product::<f64>();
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
    counts("any( \" lamp, keeper of tin \" ,Kettle)>=1", 18);
    // Two names in quotes of their own are never one: “Keeper of Tin” is no card.
    refused("any(\"Lamp\", \"Keeper of Tin\")>=1", "Keeper of Tin");
}

#[test]
fn a_quoted_name_the_deck_does_not_have_is_refused_and_never_cut() {
    // The deck holds “Lamp” and “Kettle”. A card named “Lamp, Kettle” it holds no more, and its number is not theirs.
    refused("any(\"Lamp, Kettle\")>=1", "Lamp, Kettle");
}

#[test]
fn quotes_inside_a_name_are_the_name_s() {
    counts("any(Tin \"Sun\" Hound, Lamp)>=1", 7);
    counts("any(Lamp, \"Tin \"Sun\" Hound\")>=1", 7);
    counts("any(\"Old\" Hound, the Last, Lamp)>=1", 6);
}

#[test]
fn a_list_is_read_the_way_that_uses_every_piece() {
    // “Lamp, Keeper of Tin” first would leave “the Bell”, which is no card.
    counts("any(Lamp, Keeper of Tin, the Bell)>=1", 5);
    counts("any(Lamp, Keeper of Tin, Keeper of Tin, the Bell)>=1", 6);
}

#[test]
fn a_list_that_can_be_read_two_ways_is_refused_unless_quotes_settle_it() {
    // The deck holds “Fern”, “Moss” and “Fern, Moss”.
    let why = ask("any(Kettle, Fern, Moss)>=1", goal_count::problem);
    let said = "\u{201c}Kettle, Fern, Moss\u{201d} can be read two ways. Put each name in quotes.";
    assert_eq!(why.as_deref(), Some(said));
    counts("any(\"Fern, Moss\")>=1", 7);
    counts("any(\"Fern\", \"Moss\")>=1", 11);
    counts("any(\"Fern\", Moss)>=1", 11);
    // Every reading counts the same cards here, so there is nothing to ask.
    counts("any(Fern, Moss, \"Fern\", \"Moss\", \"Fern, Moss\")>=1", 18);
}

#[test]
fn a_list_no_reading_uses_whole_names_the_piece_that_failed_and_says_how_to_ask() {
    refused("any(Lamp, Keeper of Tin, Ketle)>=1", "Ketle");
    refused("any(Ketle, Lamp, Keeper of Tin)>=1", "Ketle");
    refused("any(Salt, Iron, Kettle)>=1", "Salt");
    let advice =
        |c: &str| ask(c, goal_count::problem).is_some_and(|e| e.ends_with(" Put a name that holds a comma in quotes."));
    assert!(advice("any(Salt, Iron, Kettle)>=1"));
    assert!(!advice("any(\"Salt, Iron\", Kettle)>=1"), "it was in quotes");
    assert!(!advice("Salt>=1"), "it was in no list");
}

#[test]
fn a_long_list_that_nearly_matches_is_read_at_once() {
    // Each comma is one more place to join or not: 2^100 readings, tried one by one.
    let nearly = format!("any({}Ketle)>=1", "Fern, Moss, ".repeat(100));
    let deep = format!("any({}Kettle)>=1", "Fern, Moss, ".repeat(100));
    let began = std::time::Instant::now();
    refused(&nearly, "Ketle");
    assert!(
        ask(&deep, goal_count::problem).is_some_and(|e| e.ends_with("can be read two ways. Put each name in quotes."))
    );
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
}

#[test]
fn a_list_may_hold_a_list_and_a_name_may_hold_brackets() {
    counts("any(any(Lamp, Keeper of Tin), Kettle)>=1", 18);
    counts("any(Lamp, Bell (Old, Worn), Kettle)>=1", 21);
    counts("any(Lamp, Bell (Cracked)>=1", 7);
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
    counts("900000001>=1", 9);
    refused("900000099>=1", "900000099");
    refused("99999999999>=1", "99999999999");
}

#[test]
fn an_empty_place_in_a_list_is_passed_over() {
    counts("any(, Lamp, Keeper of Tin,, \"\", Kettle,)>=1", 18);
}

/// The odds of a condition, or its refusal, on a deck of forty with three of each of `cards` and a group named `group`.
fn small(condition: &str, cards: &[&str], group: &str) -> Result<f64, String> {
    let id = |i: usize| CardId(1 + i32::try_from(i).expect("a few cards"));
    let mut main: Vec<CardId> = (0..cards.len()).flat_map(|i| [id(i); 3]).collect();
    // The rest have no name anyone knows.
    main.extend((main.len()..40).map(|i| id(500 + i)));
    let name = |c: CardId| usize::try_from(c.0 - 1).ok().and_then(|i| cards.get(i)).map(|n| (*n).to_string());
    let group = DeckGroup { id: "g".into(), name: group.into(), color: 0, order: 0 };
    let groups = DeckGroups { groups: vec![group], ..DeckGroups::default() };
    let goal =
        HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: Vec::new(), condition: condition.into() };
    goal_count::odds(&goal, Over { main: &main, groups: &groups, name: &name, searchers: None, known: None })
        .map(|o| o.first)
}

#[test]
fn a_name_that_looks_like_a_list_never_reads_itself() {
    // A shared deck may bring any name. Read as a list, this one asked for itself without end, which nothing can catch.
    let plain = small("any(Lamp, Kettle)>=1", &["Lamp", "Kettle"], "Plain");
    assert!(plain.is_ok());
    assert_eq!(small("any(Lamp, Kettle)>=1", &["Lamp", "Kettle"], "any(x), (y)"), plain);
    assert_eq!(small("any(Lamp, Kettle)>=1", &["Lamp", "Kettle", "any(x), (y)", "reach(x), (y)"], "Plain"), plain);
}

#[test]
fn lists_inside_lists_are_read_so_deep_and_no_deeper() {
    let nested = |n: usize| small(&format!("{}Lamp{}>=1", "any(".repeat(n), ")".repeat(n)), &["Lamp", "A, B"], "g");
    assert_eq!(nested(60), nested(1));
    assert_eq!(nested(100_000), Err("too many brackets inside each other".to_string()));
    // `reach(…)` too, where what searches what is known.
    let nobody = |_: &[CardId]| Vec::new();
    let reaching = |n: usize| {
        let deep = format!("{}Lamp{}>=1", "reach(".repeat(n), ")".repeat(n));
        ask(&deep, |goal, over| goal_count::odds(goal, Over { searchers: Some(&nobody), ..over }))
    };
    assert_eq!(reaching(60), reaching(1));
    assert!(reaching(1).is_ok());
    assert_eq!(reaching(100_000), Err("too many brackets inside each other".to_string()));
}

#[test]
fn a_member_that_only_one_way_through_the_list_holds_is_two_readings_too() {
    // The critic's: “Salt, Fern” is in one reading and not in the other, after the ways have parted.
    let why = small(
        "any(Salt, Salt, Fern, \"Salt\", \"Salt, Salt, Fern\")>=1",
        &["Salt", "Salt, Fern", "Salt, Salt, Fern"],
        "g",
    );
    assert!(why.is_err_and(|e| e.ends_with("can be read two ways. Put each name in quotes.")));
}

#[test]
fn quotes_are_not_advised_where_no_name_needs_them() {
    let why = small("any(Lamp, Ketle)>=1", &["Lamp", "Kettle"], "g").expect_err("no such card");
    assert!(why.ends_with("nor a card in the Main Deck."), "{why}");
}

#[test]
fn a_passcode_with_no_known_name_is_that_card_alone() {
    // The thirty-seven others here have no name either.
    let unnamed = small("540>=1", &["Lamp"], "g").expect("a passcode of the deck");
    assert!((unnamed - 5.0 / 40.0).abs() < 1e-12, "{unnamed}");
}

#[test]
fn a_bracket_closes_the_one_opened_last() {
    counts("any(any(Lamp, Bell (Old, Worn)), Kettle)>=1", 21);
    // A comma after the inner one closes is still inside the outer one.
    counts("any(any(Bell (Old, Worn), Lamp), Kettle)>=1", 21);
}

/// A card the deck has none of counts as nought copies (B601), but no piece of a name the deck does have is taken for one.
#[test]
fn a_piece_of_a_long_name_is_no_card_the_deck_lacks() {
    let main: Vec<CardId> = (0..3).map(|_| CardId(1)).chain((0..37).map(|_| CardId(2))).collect();
    let name = |id: CardId| Some(if id.0 == 1 { "Lantern, the Bright" } else { "Reed" }.to_string());
    let known = |n: &str| ["lantern", "the bright", "mirror"].contains(&n.to_lowercase().as_str());
    let groups = DeckGroups::default();
    let over = Over { main: &main, groups: &groups, name: &name, searchers: None, known: Some(&known) };
    let asks = |condition: &str| HandGoal {
        id: "q".into(),
        name: String::new(),
        hand_size: 5,
        asks: Vec::new(),
        condition: condition.into(),
    };
    let first = |condition: &str| goal_count::odds(&asks(condition), over).map(|o| o.first);
    let long = first("\"Lantern, the Bright\">=1");
    assert!(long.as_ref().is_ok_and(|p| *p > 0.3 && *p < 0.4), "{long:?}");
    assert_eq!(first("any(Lantern, the Bright)>=1"), long);
    assert_eq!(goal_count::absent(&asks("any(Lantern, the Bright)>=1"), over), Vec::<String>::new());
    // One it lacks beside it, in quotes and alone.
    assert_eq!(first("any(\"Lantern, the Bright\", Mirror)>=1"), long);
    assert_eq!(goal_count::absent(&asks("any(\"Lantern, the Bright\", Mirror)>=1"), over), ["Mirror"]);
    assert_eq!(first("Mirror>=1"), Ok(0.0));
    assert_eq!(first("next(3, Mirror)>=1"), Ok(0.0));
}
