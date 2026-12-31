//! Names with commas in a list of them, that Kotlin has no like of. Every card is made up.

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;
use neue_core::world::goals;

const NAMES: [&str; 6] =
    ["Paper Heron", "Bell, Warden of Dusk", "Warden of Dusk", "Kiln, the Last of Rope, Ash", "Bell", "Blank"];

fn id(n: usize) -> CardId {
    CardId(900_000_001 + i32::try_from(n).expect("small"))
}

fn name(card: CardId) -> Option<String> {
    let n = usize::try_from(card.0 - 900_000_001).ok()?;
    NAMES.get(n).map(ToString::to_string)
}

fn asks(condition: &str) -> HandGoal {
    HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: Vec::new(), condition: condition.into() }
}

/// A deck by how many copies of each of [`NAMES`] it has.
fn deck(copies: [usize; 6]) -> Vec<CardId> {
    copies.iter().enumerate().flat_map(|(n, of)| vec![id(n); *of]).collect()
}

/// Many cards have a comma in their name. Such a name was cut in two inside any(…), and neither half was a card.
#[test]
fn a_name_with_commas_is_one_name_in_a_list() {
    let is = |w: &str| NAMES.contains(&w);
    let read = |list: &str| goals::listed(list, &is);
    assert_eq!(
        read("Bell, Warden of Dusk, Paper Heron"),
        ["Bell, Warden of Dusk", "Paper Heron"],
        "the longest name first"
    );
    assert_eq!(read("Paper Heron, Bell"), ["Paper Heron", "Bell"]);
    assert_eq!(read("\"Bell\", Warden of Dusk"), ["Bell", "Warden of Dusk"], "quoted, it is what it says");
    assert_eq!(read("Kiln, the Last of Rope, Ash,Nobody"), ["Kiln, the Last of Rope, Ash", "Nobody"]);
    assert_eq!(read("any(Bell, Blank), \"Nobody, at all\" , "), ["any(Bell, Blank)", "Nobody, at all"]);
    let main = deck([1, 2, 0, 1, 0, 6]);
    let groups = DeckGroups::default();
    let over = Over { main: &main, groups: &groups, name: &name, searchers: None, known: None };
    let odds = |condition: &str| goal_count::odds(&asks(condition), over).expect(condition).first;
    let apart = odds("Bell, Warden of Dusk>=1 | \"Kiln, the Last of Rope, Ash\">=1 | Paper Heron>=1");
    for condition in [
        "any(Bell, Warden of Dusk, Kiln, the Last of Rope, Ash, Paper Heron)>=1",
        "any(\"Bell, Warden of Dusk\", \"Kiln, the Last of Rope, Ash\", Paper Heron)>=1",
        "any(900000002, 900000004, 900000001)>=1",
    ] {
        assert!((odds(condition) - apart).abs() < 1e-12, "{condition}");
    }
    assert!(goal_count::odds(&asks("any(Bell, Nobody)>=1"), over).is_err_and(|why| why.contains("Bell")));
}
