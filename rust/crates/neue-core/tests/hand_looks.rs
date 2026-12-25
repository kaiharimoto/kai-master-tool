//! A question that counts a draw and a look at the top of the Deck (`docs/improve/draws-and-looks.md`), held to answers
//! found another way: fractions worked out by the critic's script, and every order of a small deck dealt out.

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::goal_count::{self, Odds, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::hand::look;
use neue_core::model::card::CardId;

const NAMES: &[&str] = &["Rest", "Trap", "Dig", "Pull", "Kiln, the Second"];

fn name(id: CardId) -> Option<String> {
    usize::try_from(id.0).ok().and_then(|i| NAMES.get(i)).map(ToString::to_string)
}

fn goal(condition: &str) -> HandGoal {
    HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: Vec::new(), condition: condition.into() }
}

/// The odds of `condition` on a deck of so many cards of each of [`NAMES`].
fn ask(condition: &str, copies: &[usize]) -> Result<Odds, String> {
    let ids = copies.iter().zip(0..).flat_map(|(n, id)| std::iter::repeat_n(CardId(id), *n));
    let main: Vec<CardId> = ids.collect();
    goal_count::odds(
        &goal(condition),
        Over { main: &main, groups: &DeckGroups::default(), name: &name, searchers: None, known: None },
    )
}

fn odds(condition: &str, copies: &[usize]) -> Odds {
    ask(condition, copies).unwrap_or_else(|e| panic!("{condition}: {e}"))
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-10, "{what}: {a} is not {b}");
}

#[test]
fn the_critic_s_eight_answers() {
    let forty = [25, 9, 3, 3];
    // Trap in hand.
    close(odds("Trap>=1", &forty).first, 0.741_779_735_200_788, "trap in hand");
    // Trap in hand or the next one.
    close(odds("Trap>=1 | next(1, Trap)>=1", &forty).first, 0.808_179_231_863_442, "trap in hand or the next one");
    // Dig in hand, trap in the next 3.
    close(odds("Dig>=1 & next(3, Trap)>=1", &forty).first, 0.187_189_517_452_675, "dig in hand, trap in the next 3");
    // Trap in hand, or dig and trap in the next 3.
    close(
        odds("Trap>=1 | Dig>=1 & next(3, Trap)>=1", &forty).first,
        0.807_395_349_191_015,
        "trap in hand, or dig and trap in the next 3",
    );
    // The same going second.
    close(odds("Trap>=1 | Dig>=1 & next(3, Trap)>=1", &forty).second, 0.865_846_382_197_001, "the same going second");
    // Pull draws 1, then dig looks at the 3 after it.
    close(
        odds(
            "Pull>=1 & Dig>=1 & next(3 after 1, Trap)>=1 | Pull>=1 & next(1, Dig)>=1 & next(3 after 1, Trap)>=1",
            &forty,
        )
        .first,
        0.066_902_010_371_438,
        "pull draws 1, then dig looks at the 3 after it",
    );
    // Exactly 1 trap in the next 3, none in hand.
    close(
        odds("Trap=0 & next(3, Trap)=1", &forty).first,
        0.115_400_194_734_560,
        "exactly 1 trap in the next 3, none in hand",
    );
    // A deck of 6: the next 3 run past its end by 2.
    close(
        odds("Dig>=1 & next(3, Trap)>=1", &[4, 1, 1]).first,
        0.166_666_666_666_667,
        "a deck of 6: the next 3 run past its end by 2",
    );
}

/// Every order the first cards of a small deck can come in, each as likely as the next: how often `met` holds.
fn dealt_out(copies: &[usize], cards: usize, met: &dyn Fn(&[usize]) -> bool) -> f64 {
    fn go(left: &mut Vec<usize>, seen: &mut Vec<usize>, cards: usize, met: &dyn Fn(&[usize]) -> bool) -> f64 {
        let all: usize = left.iter().sum();
        if seen.len() == cards || all == 0 {
            return if met(seen) { 1.0 } else { 0.0 };
        }
        let mut chance = 0.0;
        for kind in 0..left.len() {
            if left[kind] > 0 {
                #[allow(clippy::cast_precision_loss)] // A handful of cards.
                let p = left[kind] as f64 / all as f64;
                left[kind] -= 1;
                seen.push(kind);
                chance += p * go(left, seen, cards, met);
                seen.pop();
                left[kind] += 1;
            }
        }
        chance
    }
    go(&mut copies.to_vec(), &mut Vec::new(), cards, met)
}

/// Whether the first cards of a Deck, by kind, meet a condition.
type Met = fn(&[usize]) -> bool;

/// How many of `kind` lie from the `from`th card to before the `to`th.
fn of(seen: &[usize], kind: usize, from: usize, to: usize) -> usize {
    seen.iter().take(to).skip(from).filter(|k| **k == kind).count()
}

#[test]
fn looks_that_overlap_touch_and_pass_the_end_match_every_order_dealt_out() {
    let deck = [4, 3, 2, 2];
    let cases: &[(&str, Met)] = &[
        ("next(1, Trap)>=1", |s| of(s, 1, 5, 6) >= 1),
        ("next(3, Trap)>=1 & next(2 after 1, Dig)>=1", |s| of(s, 1, 5, 8) >= 1 && of(s, 2, 6, 8) >= 1),
        ("next(2, Trap)=1 & next(2 after 1, Trap)=1", |s| of(s, 1, 5, 7) == 1 && of(s, 1, 6, 8) == 1),
        ("next(2, Trap)>=1 | next(2 after 3, Trap)>=2", |s| of(s, 1, 5, 7) >= 1 || of(s, 1, 8, 10) >= 2),
        ("Trap<=1 & next(3 after 1, Trap)>=1 | Pull=0 & next(1, Pull)>=1", |s| {
            of(s, 1, 0, 5) <= 1 && of(s, 1, 6, 9) >= 1 || of(s, 3, 0, 5) == 0 && of(s, 3, 5, 6) >= 1
        }),
        ("next(4, any(Trap, Dig))>=3 & Dig>=1", |s| of(s, 1, 5, 9) + of(s, 2, 5, 9) >= 3 && of(s, 2, 0, 5) >= 1),
        // Six cards are left after the hand.
        ("next(9 after 4, Trap)>=1", |s| of(s, 1, 9, 11) >= 1),
        ("next(60, Trap)>=2", |s| of(s, 1, 5, 11) >= 2),
        ("next(2 after 50, Trap)=0", |_| true),
        ("next(2 after 50, Trap)>=1", |_| false),
        ("next(2, Trap)>=3", |_| false),
    ];
    for (condition, met) in cases {
        close(odds(condition, &deck).first, dealt_out(&deck, 11, met), condition);
    }
}

#[test]
fn a_card_on_top_of_the_deck_is_as_likely_as_a_card_in_the_hand() {
    let copies = [31, 9];
    // The sixth card, drawn going first, is the sixth card of a hand going second.
    close(odds("Trap>=1 | next(1, Trap)>=1", &copies).first, odds("Trap>=1", &copies).second, "a draw");
    close(odds("next(5, Trap)>=2", &copies).second, odds("Trap>=2", &copies).first, "five on top");
}

#[test]
fn a_look_takes_whatever_a_condition_counts_and_the_spacing_people_write() {
    let copies = [30, 6, 0, 0, 4];
    let any = odds("next(3, any(Trap, Kiln, the Second))>=1", &copies);
    close(any.first, odds("next(3, Rest)<=2", &copies).first, "three that are not all the rest");
    let plain = odds("next(3 after 1, Kiln, the Second)>=1", &copies).first;
    close(odds("NEXT ( 3  After 1 ,\"Kiln, the Second\" ) >= 1", &copies).first, plain, "spacing");
}

#[test]
fn a_look_that_does_not_read_says_how_to_write_one() {
    for wrong in ["next(Trap)", "next(0, Trap)", "next(3 before 1, Trap)", "next(3 after, Trap)", "any(next(3, Trap))"]
    {
        let why = ask(&format!("{wrong}>=1"), &[37, 3]).expect_err(wrong);
        assert!(why.contains("next(3 after 1, Traps)>=1"), "{wrong}: {why}");
    }
    let why = ask("next(3, Trop)>=1", &[37, 3]).expect_err("no such card");
    assert!(why.starts_with("\u{201c}Trop\u{201d} is neither"), "{why}");
}

#[test]
fn only_a_question_that_looks_says_what_a_look_leaves_out() {
    assert!(look::looks(&goal("Trap>=1 | Dig>=1 & next(3, Trap)>=1")));
    assert!(!look::looks(&goal("Trap>=1 & any(Dig, Pull)>=1")));
    assert!(!look::looks(&goal("")));
    assert!(look::LOOKS_AT.contains("as it was shuffled"));
}

#[test]
fn what_the_page_says_of_a_look_is_a_look_that_reads() {
    let written: Vec<&str> = look::HOW.split(' ').collect();
    let first = written[..2].join(" ");
    let second = look::HOW.split("and ").nth(1).and_then(|s| s.split(" at the").next()).expect("the second one");
    for example in [first.as_str(), second] {
        let asked = example.replace("Traps", "Trap");
        assert!(look::looks(&goal(&asked)) && ask(&asked, &[37, 3]).is_ok(), "{example}");
    }
}

#[test]
fn a_question_too_large_to_count_is_refused_and_not_waited_for() {
    let looks: Vec<String> =
        (0..12).map(|i| format!("next(1 after {i}, Trap)>=1 & next(1 after {i}, Dig)=0")).collect();
    let began = std::time::Instant::now();
    let asked = ask(&looks.join(" | "), &[10, 20, 20, 10]);
    assert!(asked.is_err_and(|e| e.starts_with("too many looks at once to count exactly. Ask about fewer")));
    assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
}

#[test]
fn many_looks_at_one_large_group_are_refused_before_they_are_listed() {
    // The critic's: each look of one card doubled the list, and twenty-four took 3.3 GB before anyone counted it.
    for n in [19, 24, 40] {
        let looks: Vec<String> = (0..n).map(|i| format!("next(1 after {i}, Trap)>=1")).collect();
        let began = std::time::Instant::now();
        let asked = ask(&looks.join(" & "), &[30, 30]);
        assert!(asked.is_err_and(|e| e.starts_with("too many looks at once to count exactly. Ask about fewer")), "{n}");
        assert!(began.elapsed().as_millis() < 1_000, "{n}: {:?}", began.elapsed());
    }
}
