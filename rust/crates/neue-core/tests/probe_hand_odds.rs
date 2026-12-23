//! The critic's probe for entries 19 and 22: what a hand question answers today for names with commas. Made-up cards.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::hand::goal_count::{Over, odds, problem};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

const NAMES: [&str; 10] = [
    "Mirra, Keeper of Lamps",
    "Oto, Oto, and Oto",
    "Lamp & Bell, the Pair",
    "Salt \"Iron\" Hound",
    "Plain Hound",
    "Mirra",
    "Bell (Broken), Again",
    "any",
    "Quiet, Now",
    "Mirra, Plain Hound",
];

fn id(i: usize) -> CardId {
    CardId(900_000_001 + i32::try_from(i).unwrap())
}

fn name(c: CardId) -> Option<String> {
    usize::try_from(c.0 - 900_000_001).ok().and_then(|i| NAMES.get(i)).map(|n| (*n).to_string())
}

#[test]
fn what_it_says_today() {
    // Three copies of each name and blanks to forty.
    let mut main: Vec<CardId> = (0..NAMES.len()).flat_map(|i| [id(i); 3]).collect();
    while main.len() < 40 {
        main.push(id(500 + main.len()));
    }
    let groups = DeckGroups {
        groups: vec![DeckGroup { id: "g".into(), name: "Quiet".into(), color: 0, order: 0 }],
        assignments: vec![(id(4), "g".into())],
        fitted: vec![],
    };
    let over = Over { main: &main, groups: &groups, name: &name, searchers: None };
    for condition in [
        "Mirra, Keeper of Lamps>=1",
        "\"Mirra, Keeper of Lamps\">=1",
        "any(Mirra, Keeper of Lamps)>=1",
        "any(\"Mirra, Keeper of Lamps\")>=1",
        "any(\"Mirra, Keeper of Lamps\", Plain Hound)>=1",
        "any(Mirra, Keeper of Lamps, Plain Hound)>=1",
        "any(\"Oto, Oto, and Oto\", Plain Hound)>=1",
        "any(Quiet, Now)>=1",
        "any(\"Quiet, Now\")>=1",
        "any(\"Lamp & Bell, the Pair\", Plain Hound)>=1",
        "any(Bell (Broken), Again, Plain Hound)>=1",
        "Bell (Broken), Again>=1",
        "Salt \"Iron\" Hound>=1",
        "any(Salt \"Iron\" Hound, Plain Hound)>=1",
        "any(\u{201c}Mirra, Keeper of Lamps\u{201d}, Plain Hound)>=1",
        "any(Plain Hound, any(Mirra, Quiet))>=1",
        "any(900000001, Plain Hound)>=1",
        "900000001>=1",
        "Mirra, Plain Hound>=1",
        "any(\"Mirra, Plain Hound\")>=1",
    ] {
        let goal = HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: vec![], condition: condition.into() };
        let said = match problem(&goal, over) {
            Some(p) => format!("REFUSED {p}"),
            None => format!("{:.4}", odds(&goal, over).unwrap().first),
        };
        println!("{condition:55} {said}");
    }
}
