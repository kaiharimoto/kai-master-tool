#![allow(missing_docs)]
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

fn ask(condition: &str, cards: &[&str], group: &str) -> String {
    let id = |i: usize| CardId(900_000_001 + i32::try_from(i).unwrap());
    let mut main: Vec<CardId> = (0..cards.len()).flat_map(|i| [id(i); 3]).collect();
    while main.len() < 40 { main.push(id(500 + main.len())); }
    let name = |c: CardId| usize::try_from(c.0 - 900_000_001).ok().and_then(|i| cards.get(i)).map(|n| (*n).to_string());
    let groups = DeckGroups { groups: vec![DeckGroup { id: "g".into(), name: group.into(), color: 0, order: 0 }], assignments: vec![], fitted: vec![] };
    let goal = HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: vec![], condition: condition.into() };
    match goal_count::odds(&goal, Over { main: &main, groups: &groups, name: &name, searchers: None }) {
        Ok(o) => format!("{:.4}", o.first), Err(e) => e,
    }
}
#[test]
fn group_like_a_list() { println!("GROUP {}", ask("any(Lamp, Kettle)>=1", &["Lamp", "Kettle"], "any(x), (y)")); }
#[test]
fn card_like_a_list() { println!("CARD {}", ask("any(Lamp)>=1", &["Lamp", "any(x), (y)"], "g")); }
#[test]
fn deep() {
    let long = "Lamp, Keeper of Tin";
    for n in [10, 100, 300] {
        let t = std::time::Instant::now();
        let c = format!("{}Lamp{}>=1", "any(".repeat(n), ")".repeat(n));
        println!("DEEP {n} {} {:?}", ask(&c, &["Lamp", long], "g"), t.elapsed());
    }
}
#[test]
fn wide() {
    let t = std::time::Instant::now();
    let c = format!("any({}Kettle)>=1", "Fern, Moss, ".repeat(5000));
    println!("WIDE {} {:?}", ask(&c, &["Fern", "Moss", "Fern, Moss", "Kettle"], "g").chars().rev().take(40).collect::<String>().chars().rev().collect::<String>(), t.elapsed());
}
#[test]
fn quoted_inner() {
    let cards = ["The \"Old\" Hound, the Last", "Lamp", "Bell (Cracked", "Moss)", "Fern"];
    for c in ["any(\"The \"Old\" Hound, the Last\", Lamp)>=1", "any(The \"Old\" Hound, the Last, Lamp)>=1",
        "any(Bell (Cracked, Lamp, Moss))>=1", "any(\"Bell (Cracked\", Lamp, \"Moss)\")>=1", "any(Bell (Cracked, Lamp)>=1",
        "any(\"Lamp, Fern\")>=1", "any(\"Lamp\" \"Fern\")>=1", "any(Lamp Fern)>=1", "any(\"Lamp, Fern)>=1"] {
        println!("Q {c:50} {}", ask(c, &cards, "g"));
    }
}
