//! What an opening hand's odds are with the cards that come after it, held to a count of every deal one by one; and names with commas in a
//! list of them. Kotlin has no like of either. Every card is made up.

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::further::{self, Further};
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

fn counted(main: &[CardId], condition: &str, more: Further) -> Result<goal_count::Odds, String> {
    let groups = DeckGroups::default();
    let over = Over { main, groups: &groups, name: &name, searchers: None, known: None };
    further::further(&asks(condition), over, more)
}

/// Every way to deal `main` out into places of these sizes, and in how many `holds` is told the cards of each place and says yes.
fn by_hand(main: &[CardId], sizes: [usize; 3], holds: &dyn Fn(&[Vec<CardId>; 3]) -> bool) -> f64 {
    fn deal(
        rest: &[CardId],
        sizes: [usize; 3],
        places: &mut [Vec<CardId>; 3],
        holds: &dyn Fn(&[Vec<CardId>; 3]) -> bool,
    ) -> (u64, u64) {
        let full = (0..3).all(|p| places[p].len() == sizes[p]);
        if full {
            return (u64::from(holds(places)), 1);
        }
        let Some((card, rest)) = rest.split_first() else { return (0, 0) };
        let (mut good, mut all) = deal(rest, sizes, places, holds);
        for p in 0..3 {
            if places[p].len() < sizes[p] {
                places[p].push(*card);
                let (g, a) = deal(rest, sizes, places, holds);
                (good, all) = (good + g, all + a);
                places[p].pop();
            }
        }
        (good, all)
    }
    let (good, all) = deal(main, sizes, &mut Default::default(), holds);
    f64::from(u32::try_from(good).expect("few")) / f64::from(u32::try_from(all).expect("few"))
}

fn of(place: &[CardId], n: usize) -> usize {
    place.iter().filter(|c| **c == id(n)).count()
}

/// Whether a hand, what is drawn and what is looked at hold what is asked.
type Holds = fn(&[Vec<CardId>; 3]) -> bool;

#[test]
fn a_draw_and_a_look_are_counted_as_every_deal_one_by_one_has_them() {
    // Two herons, two wardens, three bells and four blanks.
    let main = deck([2, 0, 2, 0, 3, 4]);
    let more = |draws, look| Further { draws, look };
    let cases: [(&str, Further, Holds); 6] = [
        // Live with a bell in hand, or with a heron that finds one among the next two.
        ("Bell>=1 | Paper Heron>=1 & look(Bell)>=1", more(0, 2), |p| {
            of(&p[0], 4) >= 1 || of(&p[0], 0) >= 1 && of(&p[2], 4) >= 1
        }),
        ("Paper Heron>=1 & draw(Bell)>=1", more(1, 0), |p| of(&p[0], 0) >= 1 && of(&p[1], 4) >= 1),
        ("seen(Bell)>=3", more(2, 0), |p| of(&p[0], 4) + of(&p[1], 4) >= 3),
        ("Bell=0 & draw(Bell)=0 & look(any(Bell, Paper Heron))<=1", more(1, 2), |p| {
            of(&p[0], 4) == 0 && of(&p[1], 4) == 0 && of(&p[2], 4) + of(&p[2], 0) <= 1
        }),
        ("seen(Warden of Dusk)>=2 & look(Bell)=2 | Bell>=3", more(1, 3), |p| {
            of(&p[0], 2) + of(&p[1], 2) >= 2 && of(&p[2], 4) == 2 || of(&p[0], 4) >= 3
        }),
        ("Paper Heron<=1 & seen(Paper Heron)>=1 & look(Warden of Dusk)>=1", more(2, 1), |p| {
            of(&p[0], 0) <= 1 && of(&p[0], 0) + of(&p[1], 0) >= 1 && of(&p[2], 2) >= 1
        }),
    ];
    for (condition, more, holds) in cases {
        let odds = counted(&main, condition, more).expect(condition);
        let size = |n: i32| usize::try_from(n).expect("small");
        for (hand, odds) in [(5, odds.first), (6, odds.second)] {
            let one_by_one = by_hand(&main, [hand, size(more.draws), size(more.look)], &holds);
            assert!((odds - one_by_one).abs() < 1e-12, "{condition}, {hand}: {odds} and {one_by_one}");
            assert!(odds > 0.0 && odds < 1.0, "{condition}: asks nothing");
        }
    }
}

/// What is wrong to multiply: the cards a look finds are fewer where the hand has them already.
#[test]
fn it_is_not_the_product_of_its_steps() {
    let main = deck([3, 0, 0, 0, 8, 29]);
    let both =
        counted(&main, "Paper Heron>=1 & Bell=0 & look(Bell)>=1", Further { draws: 0, look: 3 }).expect("odds").first;
    let hand =
        counted(&main, "Paper Heron>=1 & Bell=0 & look(Blank)>=0", Further { draws: 0, look: 3 }).expect("odds").first;
    let look = counted(&main, "look(Bell)>=1", Further { draws: 0, look: 3 }).expect("odds").first;
    assert!((both - hand * look).abs() > 0.004, "{both} and {}", hand * look);
}

#[test]
fn what_is_asked_and_not_given_or_given_and_not_asked_is_said() {
    let main = deck([3, 0, 0, 0, 3, 10]);
    let why = |condition: &str, draws, look| counted(&main, condition, Further { draws, look }).expect_err(condition);
    assert!(why("draw(Bell)>=1", i32::MAX, 0).contains("fewer than are dealt"));
    assert!(why("draw(Bell)>=1", 0, 2).contains("draws does not say how many"));
    assert!(why("look(Bell)>=1", 0, 0).contains("look does not say how many"));
    assert!(why("Bell>=1", 1, 0).contains("asks nothing of it: write draw(X)>=1"));
    assert!(why("look(Bell)>=1", 0, 11).contains("16 cards, fewer than"));
    assert!(why("look(No Such Lantern)>=1", 0, 2).contains("neither a group"));
    for (condition, beyond) in
        [("Bell>=1 & look(Bell)>=1", true), ("Bell>=1 | seen(Bell)>=2", true), ("Bell>=1", false)]
    {
        assert_eq!(further::beyond(&asks(condition)), beyond, "{condition}");
    }
}

/// The window waits for the answer: what asks for too much is refused at once, and what a deck's question comes to is counted.
#[test]
fn a_question_with_too_much_in_it_is_refused_before_it_is_worked_at() {
    let main: Vec<CardId> = deck([3, 3, 3, 3, 3, 45]);
    let three = "seen(Paper Heron)>=2 & look(Bell)>=2 & draw(\"Bell, Warden of Dusk\")>=1 | seen(Warden of Dusk)>=3 & look(Warden of Dusk)>=1 | look(\"Kiln, the Last of Rope, Ash\")>=2 & seen(Bell)>=2";
    assert!(counted(&main, three, Further { draws: 20, look: 30 }).is_ok(), "three of them are counted");
    let much = format!(
        "{three} | draw(Bell)>=3 & look(\"Bell, Warden of Dusk\")>=3 | look(Paper Heron)>=3 & draw(\"Kiln, the Last of Rope, Ash\")>=3"
    );
    let began = std::time::Instant::now();
    let why = counted(&main, &much, Further { draws: 20, look: 30 }).expect_err("too much");
    assert!(why.contains("too many groups at once"), "{why}");
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    let real = "Paper Heron>=1 & look(Bell)>=1 | \"Bell, Warden of Dusk\">=1 & seen(Bell)>=1 | draw(Warden of Dusk)>=1 & Paper Heron>=1";
    assert!(counted(&main, real, Further { draws: 3, look: 6 }).is_ok());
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
