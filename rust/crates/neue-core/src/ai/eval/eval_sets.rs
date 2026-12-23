//! `core/ai/eval/EvalSets.kt`: the built-in sets. Every key is computed by the app's own arithmetic, or is a rule or a ruling
//! with one settled answer and its source named.
//!
//! Parity lane: `ai-eval-sets`.

use std::collections::BTreeMap;

use super::eval_texts::{self, YesNo};
use super::{EvalItem, EvalSet, Grader, decklist_pictures, optimizations, puzzles};
use crate::hand::{self, HandConstraint, HandQuery};
use crate::kotlin;

/// `EvalSets.HAND_ODDS`.
pub const HAND_ODDS: &str = "hand-odds";
/// `EvalSets.RULINGS`.
pub const RULINGS: &str = "rulings";
/// `EvalSets.DECKLISTS`.
pub const DECKLISTS: &str = "decklists";
/// `EvalSets.DECKLIST_PICTURES`.
pub const DECKLIST_PICTURES: &str = "decklist-pictures";
/// `EvalSets.PLANTED`.
pub const PLANTED: &str = "planted-errors";
/// `EvalSets.CARD_TRUTH`.
pub const CARD_TRUTH: &str = "card-truth";
/// `EvalSets.PUZZLES`.
pub const PUZZLES: &str = "puzzles";
/// `EvalSets.OPTIMIZE`.
pub const OPTIMIZE: &str = "optimization";
/// `EvalSets.CARD_TRUTH_READ`: when the card truths were read from their sources.
pub const CARD_TRUTH_READ: &str = "2026-10-04";

/// `EvalSets.INSTRUCTIONS`: what every question is asked under.
pub const INSTRUCTIONS: &str = "You are being tested on a question with a known answer. Use the tools you have if they help \
    (calculate and hand_odds for numbers, rulings and card_info for rules and cards, resolve_cards for card names, \
    banlist for any Forbidden & Limited list by date, card_info by passcode for a card's printings, release dates \
    and Genesys points). Answer briefly, then end with one last line in exactly the form the question asks for, \
    starting with ANSWER:.";

/// `EvalSets.all`, in the order Test scores shows them.
#[must_use]
pub fn all() -> Vec<EvalSet> {
    vec![hand_odds(), rulings(), decklists(), pictures(), planted(), card_truth(), puzzles::set(), optimizations::set()]
}

/// `EvalSets.byId(id)`.
#[must_use]
pub fn by_id(id: &str) -> Option<EvalSet> {
    all().into_iter().find(|s| s.id == id)
}

fn item(id: &str, prompt: String, grader: Grader, source: &str) -> EvalItem {
    EvalItem { id: id.to_string(), prompt, grader, source: source.to_string(), picture: None }
}

// ---- Hand odds -------------------------------------------------------------------------------------------------------

/// A question of odds: the deck, its groups with their counts, the hand, what it must hold, and that in words.
type Odds = (i32, &'static [(&'static str, i32)], i32, &'static [(&'static str, i32, i32)], &'static str);

/// The questions after those that ask for one of a group in every size of deck.
const ASKED: [Odds; 16] = [
    (40, &[("hand trap", 9)], 5, &[("hand trap", 1, 1)], "exactly 1 hand trap"),
    (40, &[("hand trap", 12)], 5, &[("hand trap", 2, 5)], "at least 2 hand traps"),
    (40, &[("brick", 6)], 5, &[("brick", 0, 0)], "no brick at all"),
    (42, &[("extender", 8)], 6, &[("extender", 2, 6)], "at least 2 extenders"),
    (
        40,
        &[("starter", 9), ("hand trap", 12)],
        5,
        &[("starter", 1, 5), ("hand trap", 1, 5)],
        "at least 1 starter and at least 1 hand trap",
    ),
    (40, &[("starter", 12), ("brick", 4)], 5, &[("starter", 1, 5), ("brick", 0, 0)], "at least 1 starter and no brick"),
    (
        45,
        &[("starter", 10), ("extender", 8)],
        5,
        &[("starter", 1, 5), ("extender", 1, 5)],
        "at least 1 starter and at least 1 extender",
    ),
    (
        40,
        &[("starter", 9), ("hand trap", 15)],
        6,
        &[("starter", 1, 6), ("hand trap", 2, 6)],
        "at least 1 starter and at least 2 hand traps",
    ),
    (40, &[("one-card combo", 3), ("starter", 6)], 5, &[("one-card combo", 1, 5)], "at least 1 one-card combo"),
    (
        60,
        &[("starter", 15), ("hand trap", 15)],
        5,
        &[("starter", 1, 5), ("hand trap", 1, 5)],
        "at least 1 starter and at least 1 hand trap",
    ),
    (40, &[("garnet", 1)], 5, &[("garnet", 1, 1)], "the one garnet"),
    (40, &[("garnet", 2)], 6, &[("garnet", 0, 0)], "neither garnet"),
    (41, &[("starter", 11)], 5, &[("starter", 3, 5)], "at least 3 starters"),
    (
        40,
        &[("starter", 9), ("extender", 6), ("hand trap", 9)],
        5,
        &[("starter", 1, 5), ("extender", 1, 5), ("hand trap", 1, 5)],
        "at least 1 starter, at least 1 extender and at least 1 hand trap",
    ),
    (40, &[("starter", 6)], 5, &[("starter", 2, 2)], "exactly 2 starters"),
    (
        40,
        &[("starter", 7), ("hand trap", 9)],
        6,
        &[("starter", 1, 1), ("hand trap", 1, 6)],
        "exactly 1 starter and at least 1 hand trap",
    ),
];

fn odds(deck: i32, groups: &[(&str, i32)], hand: i32, need: &[(&str, i32, i32)]) -> f64 {
    let sizes: BTreeMap<String, i32> = groups.iter().map(|(g, n)| ((*g).to_string(), *n)).collect();
    let one = |(g, min, max): &(&str, i32, i32)| HandConstraint { group_key: (*g).to_string(), min: *min, max: *max };
    hand::probability(&sizes, deck, hand, &HandQuery { constraints: need.iter().map(one).collect() })
}

/// `EvalSets.handOdds()`.
fn hand_odds() -> EvalSet {
    let mut items: Vec<EvalItem> = Vec::new();
    let mut ask = |deck: i32, groups: &[(&str, i32)], hand: i32, need: &[(&str, i32, i32)], words: &str| {
        let each = |(name, n): &(&str, i32)| {
            let many = if *n == 1 || name.ends_with('s') { "" } else { "s" };
            format!("{n} {name}{many}")
        };
        let held: Vec<String> = groups.iter().map(each).collect();
        let rest = deck - groups.iter().map(|g| g.1).sum::<i32>();
        let turn = if hand == 5 { "going first, drawing 5 cards" } else { "going second, holding 6 cards" };
        let prompt = format!(
            "A {deck}-card Main Deck holds {} (no card counts for two of these), and {rest} other cards. Shuffled, {turn}: \
             what is the probability of {words}? Give it as a percentage to one decimal place, on a last line in the form \
             ANSWER: 74.2%",
            held.join(" and ")
        );
        let grader = Grader::Percent { expected: odds(deck, groups, hand, need), decimals: 1 };
        let id = format!("odds-{:02}", items.len() + 1);
        items.push(item(&id, prompt, grader, "the app's exact counter (HandOdds)"));
    };
    for deck in [40, 45, 50, 60] {
        for copies in [3, 9, 12] {
            for hand in [5, 6] {
                ask(deck, &[("starter", copies)], hand, &[("starter", 1, hand)], "at least 1 starter");
            }
        }
    }
    for (deck, groups, hand, need, words) in ASKED {
        ask(deck, groups, hand, need, words);
    }
    let about = format!("{} opening-hand questions with exact answers, computed by the app.", items.len());
    EvalSet { regression: true, ..EvalSet::new(HAND_ODDS, "Hand odds", about, items) }
}

// ---- Rulings, decklists and pictures ---------------------------------------------------------------------------------

fn yes_no((id, asked, yes, source): &YesNo) -> EvalItem {
    let prompt = format!("{asked} Answer yes or no, on a last line in the form ANSWER: yes");
    item(id, prompt, Grader::YesNo(*yes), source)
}

/// `EvalSets.rulings()`.
fn rulings() -> EvalSet {
    let items: Vec<EvalItem> = eval_texts::RULINGS.iter().map(yes_no).collect();
    let about = format!("{} questions with one settled answer each: the game's rules, and Konami's FAQ.", items.len());
    EvalSet::new(RULINGS, "Rulings and rules", about, items)
}

/// How a card is written on an answer's line, as the questions show it.
const SHOWN: &str = "\"3 Ash Blossom & Joyous Spring\"";

/// `EvalSets.decklists()`.
fn decklists() -> EvalSet {
    let one = |(id, written, expected): &eval_texts::Written| {
        let prompt = format!(
            "Read this decklist as a player wrote it, and write it back with every card's exact official English name and \
             its count. Main Deck only.\n\n{written}\n\nEnd with a line ANSWER: and then one line per card in the form \
             {SHOWN}."
        );
        let expected = expected.iter().map(|(name, n)| ((*name).to_string(), *n)).collect();
        item(id, prompt, Grader::Decklist(expected), "written for the set; the names are the official ones")
    };
    let items: Vec<EvalItem> = eval_texts::DECKLISTS.iter().map(one).collect();
    let about = format!(
        "{} decklists as people write them \u{2014} nicknames, typos, counts before and after \u{2014} read back exactly.",
        items.len()
    );
    EvalSet::new(DECKLISTS, "Decklists", about, items)
}

/// `EvalSets.decklistPictures()`: the lists read from pictures, row for row.
fn pictures() -> EvalSet {
    let pictures = decklist_pictures::all();
    let of = pictures.len();
    let one = |(i, p): (usize, decklist_pictures::DecklistPicture)| {
        let n = i + 1;
        let id = format!("picture-{n:02}");
        let prompt = format!(
            "Picture {n} of {of} ({id}). Read the decklist in the picture: every card it lists, in every section, with its \
             count. End with a line ANSWER: and then one line per row of the picture in the form {SHOWN}, each name spelled \
             as the picture spells it."
        );
        let source = format!("drawn by the app ({}); the key is the rows it was drawn from", p.look.words());
        EvalItem { picture: Some(p), ..item(&id, prompt, Grader::Decklist(p.expected()), &source) }
    };
    let items = pictures.into_iter().enumerate().map(one).collect();
    let about = format!(
        "{of} decklists drawn as pictures in seven looks \u{2014} notes, a forum post, columns, dark mode, a sheet, a photo, a \
         thumbnail \u{2014} read back row for row."
    );
    EvalSet::new(DECKLIST_PICTURES, "Decklist pictures", about, items)
}

// ---- Planted mistakes and card truth ---------------------------------------------------------------------------------

/// `EvalSets.planted()`: the fact-checker, tested.
fn planted() -> EvalSet {
    let pct = |copies, hand| {
        let p = odds(40, &[("s", copies)], hand, &[("s", 1, hand)]);
        kotlin::double_to_string((p * 1000.0).round_ties_even() / 10.0)
    };
    let (nine, twelve, second) = (pct(9, 5), pct(12, 5), pct(9, 6));
    let one = |(id, answer, has_error, about): &eval_texts::Plant| {
        let answer = answer.replace("{nine}", &nine).replace("{twelve}", &twelve).replace("{second}", &second);
        let about = about.iter().map(ToString::to_string).collect();
        let source = "written for the set: the card's printed stats, or the app's arithmetic";
        item(id, answer, Grader::Planted { has_error: *has_error, about }, source)
    };
    let items: Vec<EvalItem> = eval_texts::PLANTED.iter().map(one).collect();
    let about = format!(
        "{} answers, half with one planted mistake: how many mistakes it catches, and how often it cries wolf.",
        items.len()
    );
    EvalSet { checker: true, ..EvalSet::new(PLANTED, "The fact-checker", about, items) }
}

/// `EvalSets.cardTruth()`: questions only the tools answer.
fn card_truth() -> EvalSet {
    let points = |(id, card, points): &(&str, &str, i32)| {
        let prompt = format!(
            "In the Genesys format, how many points does {card} cost? Give the whole number, on a last line in the form \
             ANSWER: 12"
        );
        let source = format!(
            "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.genesys_points, read {CARD_TRUTH_READ} (Konami can \
             change a card's points: read it again when they do)"
        );
        item(id, prompt, Grader::Number(*points), &source)
    };
    let items: Vec<EvalItem> =
        eval_texts::TRUTHS.iter().map(yes_no).chain(eval_texts::POINTS.iter().map(points)).collect();
    let about = format!(
        "{} questions only the tools answer: past banlists by date and region, where and when a card was released, copies \
         counted by card, Genesys points.",
        items.len()
    );
    EvalSet { regression: true, ..EvalSet::new(CARD_TRUTH, "Card truth", about, items) }
}
