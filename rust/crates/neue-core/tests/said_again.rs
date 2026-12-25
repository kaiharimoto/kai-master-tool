//! What a guide says again across its chapters (`docs/improve/what-a-guide-says-again.md`), held to a made-up guide of a
//! real size with repeats planted in it, and pairs that only look alike. Every card and every word here is made up.

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::said_again::{self, Again};
use neue_core::json::{Element, to_text};
use neue_core::kotlin::random::Random;

/// Said twice word for word.
const WHOLE: [&str; 10] = [
    "The deck wins by making the other player answer one Clock at a time until they have nothing left.",
    "Keep Fern in hand until the Kettle has resolved, or the whole line folds to a single trap.",
    "A hand with no Lamp and no Kettle is a hand you send back in your head and play for time.",
    "Every card in the Side Deck has to change a matchup you lose, not one you already win.",
    "Banish the Bell from the Graveyard only when you are sure the turn will come back to you.",
    "The other player sees one face-down card and has to respect everything it could be.",
    "Normal Summon the Lamp before anything else so the search resolves while the board is still empty.",
    "Losing the Clock to a trap is fine, because the Kettle brings it back during the End Phase.",
    "Play the first two turns of the match as slowly as the rules allow and read what they keep.",
    "You are never trying to clear their board, only to leave them one monster short of a win.",
];

/// Said again with a few words changed.
const CHANGED: [(&str, &str); 10] = [
    (
        "A Moss on the field turns every trap you draw into a second copy of the best one.",
        "A Moss on the field turns every trap you draw into another copy of the best one.",
    ),
    (
        "The Kettle is the card the whole deck is built around, and everything else is there to find it.",
        "The Kettle is the card this deck is built around, and everything else is here to find it.",
    ),
    (
        "Set the trap you want them to hit and keep the one that matters in your hand.",
        "Set the trap you want them to hit, and keep the trap that matters in your hand.",
    ),
    (
        "When the Lamp is stopped the turn is over unless Fern is already in the Graveyard.",
        "When the Lamp gets stopped, your turn is over unless Fern is already in the Graveyard.",
    ),
    (
        "The Bell looks like a win condition but it is really a way to buy a turn.",
        "The Bell may look like a win condition, but it is really a way to buy a turn.",
    ),
    (
        "Most players will use their removal on the Clock because it is the card they can see.",
        "Most players use their removal on the Clock because that is the card they can see.",
    ),
    (
        "The Extra Deck is a toolbox here, and you should know which tool you want before the game starts.",
        "The Extra Deck is a toolbox, and you should know which tool you want before the game starts.",
    ),
    (
        "Drawing the Salt late is painful, so the deck plays it only as something to discard.",
        "Drawing Salt late is painful, so this deck plays it only as something to discard.",
    ),
    (
        "If they pass with cards in hand, assume they are holding a way to stop the Kettle.",
        "If they pass with cards in hand, assume that they hold a way to stop the Kettle.",
    ),
    (
        "The mirror comes down to who resolves Moss while the other player has no answer in hand.",
        "The mirror comes down to who resolves Moss while the other player has no answer.",
    ),
];

/// Said again wholly anew: how many of these are found is written down and not aimed at.
const ANEW: [(&str, &str); 10] = [
    (
        "Your traps do the work on their turn, so do not spend them on your own.",
        "Nothing you have set should be flipped while it is still you who is playing.",
    ),
    (
        "The Lamp finds the Kettle, and that is the opening you want in most games.",
        "Ideally you begin by searching your key monster with the little one.",
    ),
    (
        "Time is on your side in a long game because the Clock keeps coming back.",
        "Drawn-out matches favour you, since the recursion never really stops.",
    ),
    (
        "Do not overextend into a board wipe when a smaller field already wins.",
        "If what you have is enough, holding the rest back costs you nothing.",
    ),
    (
        "Fern makes a bad hand playable by turning any spare card into a search.",
        "Awkward openings are rescued by a monster that trades leftovers for what you need.",
    ),
    (
        "The deck is weakest on the turn before its traps are live.",
        "Until your set cards can be used, there is very little you can do about a fast start.",
    ),
    (
        "Watch how many cards they keep back when they attack.",
        "The size of their grip during battle tells you a great deal.",
    ),
    (
        "Siding is about removing the cards that rot in your hand.",
        "What leaves for game two is whatever you hated drawing in game one.",
    ),
    ("The Bell should be the last thing you commit.", "Hold your finisher until every other piece has been used."),
    (
        "You can afford to take damage early to keep a card.",
        "Life points are a resource, and trading some for an extra option is usually right.",
    ),
];

/// Alike to the eye and different in what they say: a number, a card, an order, a side, a "not".
const ALIKE: [(&str, &str); 30] = [
    (
        "Going first, side out two copies of the Kettle for the Salt Clock and keep the rest as it is.",
        "Going second, side out two copies of the Kettle for the Salt Clock and keep the rest as it is.",
    ),
    (
        "Against Tin Harbor you take out two Lamps and bring in the pair of Copper Bells.",
        "Against Tin Harbor you take out three Lamps and bring in the pair of Copper Bells.",
    ),
    (
        "Against Glass Orchard the Moss is the best card you can open and you should dig for it.",
        "Against Paper Lantern the Moss is the best card you can open and you should dig for it.",
    ),
    (
        "You should chain the trap to their first summon because the second one cannot be stopped.",
        "You should not chain the trap to their first summon because the second one cannot be stopped.",
    ),
    (
        "Use the Bell before they set their cards, while the back row is still empty.",
        "Use the Bell after they set their cards, while the back row is still empty.",
    ),
    (
        "With three copies in the deck you open the Kettle in about 34% of your hands.",
        "With two copies in the deck you open the Kettle in about 24% of your hands.",
    ),
    (
        "Hold the Fern for their turn when they have one card in the Graveyard already.",
        "Hold the Moss for their turn when they have one card in the Graveyard already.",
    ),
    (
        "This matchup is worse going first because they can break any board you make.",
        "This matchup is better going first because they can break any board you make.",
    ),
    (
        "Special Summon the Clock from the hand and leave the rest of the board alone.",
        "Special Summon the Clock from the Graveyard and leave the rest of the board alone.",
    ),
    (
        "Never attack into a set card when you are ahead on cards and life.",
        "Always attack into a set card when you are ahead on cards and life.",
    ),
    (
        "Tribute the Lamp for the Bell when you have nothing else to do that turn.",
        "Tribute the Bell for the Lamp when you have nothing else to do that turn.",
    ),
    (
        "The Kettle can be used once each turn, so the other copy waits in your hand.",
        "The Kettle can be used twice each turn, so the other copy waits in your hand.",
    ),
    (
        "Search the Salt with the first effect and keep the other effect for the End Phase.",
        "Search the Salt with the second effect and keep the other effect for the End Phase.",
    ),
    (
        "You lose this game if they open more than one way to remove a set card.",
        "You win this game if they open fewer than one way to remove a set card.",
    ),
    (
        "Side in the Copper Bell here, since they have no answer to it on the first turn.",
        "Side in the Iron Bell here, since they have no answer to it on the first turn.",
    ),
    (
        "Without the Lamp this hand does nothing and you are playing for the next draw.",
        "With the Lamp and Fern this hand does everything and you are not playing for the next draw.",
    ),
    (
        "Leave the monster in attack position when they have at least 2000 on the field.",
        "Leave the monster in attack position when they have at least 1800 on the field.",
    ),
    (
        "The Extra Deck needs both copies of the Tin Clock for this line to work.",
        "The Extra Deck needs both copies of the Tin Kettle for this line to work.",
    ),
    // The same turn of phrase about something else.
    (
        "The best thing about this card is that nobody expects it to be there.",
        "The best thing about this matchup is that they have to come to you.",
    ),
    (
        "If you remember one thing from this chapter, let it be how to count their outs.",
        "If you remember one thing from this chapter, let it be when to stop drawing.",
    ),
    (
        "There are three ways to lose a game like this, and the common one is impatience.",
        "There are three ways to build a board like this, and the common one is two traps.",
    ),
    (
        "What matters here is how many cards you have when the dust settles.",
        "What matters here is which of their monsters is left on the field.",
    ),
    (
        "It is tempting to play around everything, and it is how most games are thrown away.",
        "It is tempting to cut the third copy, and in a smaller room it would be right.",
    ),
    (
        "The short answer is yes, as long as the trap has been on the field for a turn.",
        "The short answer is yes, as long as nobody has touched the pile of banished cards.",
    ),
    (
        "On paper this looks like an even game, but their recovery is much slower.",
        "On paper this looks like an even trade, but you are the one who draws from it.",
    ),
    (
        "Think about what they need next, and take that away before you build anything.",
        "Think about what the judge will ask next, and have the text ready before you call.",
    ),
    (
        "Players who are new to the deck often forget that the effect is optional.",
        "Players who are new to the deck often forget to count the cards they banished.",
    ),
    (
        "The easiest way to see this is to lay the two hands side by side.",
        "The easiest way to win this is to make them play from the top of the deck.",
    ),
    (
        "From here the turn is simple, and there is only one real decision left in it.",
        "From here the match is a race, and you are a turn ahead in every version of it.",
    ),
    (
        "As a rule you want to end the turn with more set cards than monsters.",
        "As a rule you want to test a new card for ten games before you judge it.",
    ),
];

/// A rule said again where it is needed, as a guide should.
const RIGHTLY: [&str; 10] = [
    "The Kettle can only be used once per turn, whichever of its effects you choose to use.",
    "A trap cannot be activated on the turn it was set unless a card says that it can.",
    "The Clock returns to the hand during the End Phase, so it is never there for their Battle Phase.",
    "The Lamp must be Normal Summoned for its search, and a Special Summon gives you nothing.",
    "Banished cards are out of reach for this deck, since nothing in it brings them back.",
    "Fern may be discarded for the cost of any trap that asks you to discard a card.",
    "The Bell needs two monsters with the same Level, and the Clock does not count as one.",
    "You choose what the Moss copies when it resolves and not when you activate it.",
    "The Salt can be drawn from the Extra Deck side of nothing, so it is only ever a cost.",
    "Both players may respond before the Kettle resolves, and after that the chain is closed.",
];

/// Sentences nobody planted: made of parts, so that no two of them share much but by chance.
fn filler(random: &mut Random) -> String {
    const WHEN: [&str; 14] = [
        "Early on",
        "In a slow game",
        "With a full grip",
        "Once the board is set",
        "Facing a wall of traps",
        "By the time they draw",
        "On a good day",
        "Late in the round",
        "Under pressure",
        "Given the choice",
        "In testing",
        "At a large event",
        "From a losing seat",
        "When both of you stall",
    ];
    const WHO: [&str; 16] = [
        "a patient player",
        "the turn player",
        "your opponent",
        "anyone holding removal",
        "a nervous beginner",
        "the person across from you",
        "whoever blinks",
        "a careful reader",
        "the stronger hand",
        "a control deck",
        "somebody new",
        "the judge",
        "an aggressive list",
        "your testing partner",
        "the crowd",
        "a tired mind",
    ];
    const DOES: [&str; 18] = [
        "gives up tempo for",
        "looks straight past",
        "spends too long on",
        "trades evenly with",
        "builds everything around",
        "quietly prepares for",
        "misreads",
        "pays dearly for",
        "saves mana worth of",
        "leans on",
        "wastes good draws chasing",
        "overvalues",
        "finds room for",
        "is punished by",
        "gets away with",
        "sets a trap for",
        "asks a lot of",
        "comes back through",
    ];
    const WHAT: [&str; 18] = [
        "a single strong monster",
        "an empty back row",
        "the card on top",
        "small advantages",
        "an early lead",
        "the graveyard",
        "a second engine",
        "one clean answer",
        "raw damage",
        "a hidden resource",
        "cheap interaction",
        "the last few life points",
        "an unprotected starter",
        "awkward sequencing",
        "a familiar pattern",
        "the discard pile",
        "an open question",
        "a brave attack",
    ];
    const AND: [&str; 18] = [
        "and the rest of the hand follows",
        "but the price shows up later",
        "which is why the numbers look odd",
        "so plan the next draw around it",
        "and that is a fair bargain",
        "though few people notice",
        "while the clock keeps running",
        "because nothing else is left",
        "and it rarely matters in the end",
        "so write it down after the match",
        "but only with the right support",
        "and the table goes quiet",
        "which rewards practice",
        "so take a breath",
        "and every list feels the same there",
        "though it can be learned",
        "but it teaches you something",
        "and you will see it often",
    ];
    let mut pick = |of: &[&str]| {
        of[usize::try_from(random.next_int_until(i32::try_from(of.len()).expect("few"))).expect("an index")].to_string()
    };
    format!("{} {} {} {} {}.", pick(&WHEN), pick(&WHO), pick(&DOES), pick(&WHAT), pick(&AND))
}

const CHAPTERS: usize = 12;

/// The made-up guide: `per` sentences of filler a chapter, and each planted pair in two chapters. The rules said again
/// rightly stand in it only `with_rules`.
fn guide(seed: i64, per: usize, with_rules: bool) -> GuideBook {
    let random = &mut Random::new(seed);
    let mut chapters: Vec<Vec<String>> = (0..CHAPTERS).map(|_| (0..per).map(|_| filler(random)).collect()).collect();
    let rules: &[&str] = if with_rules { &RIGHTLY } else { &[] };
    let whole = WHOLE.iter().chain(rules).map(|s| (*s, *s));
    for (i, (a, b)) in whole.chain(CHANGED).chain(ANEW).chain(ALIKE).enumerate() {
        let first = i % (CHAPTERS - 1);
        let next = first
            + 1
            + usize::try_from(random.next_int_until(i32::try_from(CHAPTERS - 1 - first).expect("few")))
                .expect("an index");
        for (chapter, text) in [(first, a), (next, b)] {
            let at = usize::try_from(random.next_int_until(i32::try_from(per).expect("few"))).expect("an index");
            chapters[chapter].insert(at, text.to_string());
        }
    }
    book(&chapters)
}

/// A book of these chapters, five sentences a block.
fn book(chapters: &[Vec<String>]) -> GuideBook {
    let quoted = |s: &str| to_text(&Element::string(s));
    let chapters: Vec<String> = chapters
        .iter()
        .enumerate()
        .map(|(c, sentences)| {
            let blocks: Vec<String> = sentences
                .chunks(5)
                .enumerate()
                .map(|(b, five)| format!(r#"{{"type":"text","id":"c{c}b{b}","text":{}}}"#, quoted(&five.join(" "))))
                .collect();
            format!(
                r#"{{"id":"c{c}","title":"Chapter {c}","sections":[{{"id":"c{c}s","title":"S","blocks":[{}]}}]}}"#,
                blocks.join(",")
            )
        })
        .collect();
    let text = format!(r#"{{"title":"A guide","chapters":[{}]}}"#, chapters.join(","));
    guide_book::read(Some(&text)).expect("a book")
}

/// A sentence and the one that says it again.
type Pair = (String, String);

/// The pairs a list names.
fn named(book: &GuideBook) -> (Vec<Pair>, usize) {
    let list = said_again::of(book);
    assert!(list.found.len() <= said_again::MOST);
    let pair = |a| match a {
        Again::Sentence { first, again } => (first.words, again.words),
        Again::Chapter { .. } => panic!("no chapter of this one is half said before: {a:?}"),
    };
    (list.found.into_iter().map(pair).collect(), list.more)
}

#[test]
fn a_guide_s_repeats_are_named_and_what_only_looks_like_one_is_not() {
    for (with_rules, rightly) in [(false, 0), (true, 10)] {
        for seed in 0..5 {
            let (found, more) = named(&guide(seed, 65, with_rules));
            // The ten said twice word for word, the eight of ten with a word or two changed, and the rules.
            assert_eq!(found.len() + more, 18 + rightly, "seed {seed}: {found:#?}");
            for (a, b) in &found {
                let whole = a == b && (WHOLE.contains(&a.as_str()) || RIGHTLY.contains(&a.as_str()));
                assert!(whole || CHANGED.contains(&(a.as_str(), b.as_str())), "seed {seed}: {a} / {b}");
            }
            for s in WHOLE {
                assert!(found.iter().any(|(a, _)| a == s), "said twice and not named, seed {seed}: {s}");
            }
        }
    }
}

/// How many of `pairs` are named when each stands alone in a guide of two chapters.
fn caught(pairs: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    let one = |(a, b): &&(&str, &str)| !named(&two(&[a], &[b])).0.is_empty();
    pairs.iter().filter(one).map(|(a, _)| *a).collect()
}

/// A guide of two chapters.
fn two(first: &[&str], then: &[&str]) -> GuideBook {
    let own = |s: &[&str]| s.iter().map(ToString::to_string).collect::<Vec<_>>();
    book(&[own(first), own(then)])
}

#[test]
fn each_kind_of_pair_by_itself() {
    // Two are let go for a word that can turn a sentence round: "second" for "another", "one" for "trap".
    assert_eq!(caught(&CHANGED).len(), 8);
    // Nothing here knows that two sentences mean the same.
    assert_eq!(caught(&ANEW), [""; 0]);
    assert_eq!(caught(&ALIKE), [""; 0]);
}

#[test]
fn a_word_that_carries_something_is_not_swapped_for_another() {
    let same = "When the turn is over you draw a card and the board stays as it was.";
    for (other, is) in [
        ("When the turn is over you discard a card and the board stays as it was.", false),
        ("When the turn is over they draw a card and the board stays as it was.", false),
        ("When the turn was over you draw a card and the board stays as it is.", true),
        ("When the turn is over you draw a card and the board will stay as it was.", true),
    ] {
        assert_eq!(!named(&two(&[same], &[other])).0.is_empty(), is, "{other}");
    }
}

#[test]
fn a_chapter_half_said_before_is_one_line_and_not_its_sentences() {
    let mut then = WHOLE[..3].to_vec();
    then.extend([ANEW[0].0, ANEW[1].0, ANEW[2].0]);
    let list = said_again::of(&two(&WHOLE[..5], &then));
    assert_eq!(list.more, 0);
    let [only] = &list.found[..] else { panic!("one line: {list:?}") };
    assert_eq!(
        said_again::words(only),
        "3 of the 6 longer sentences of \u{201c}Chapter 1\u{201d} are said before, in \u{201c}Chapter 0\u{201d}."
    );
    // One less, and each is named by itself, with where it stands.
    then.remove(0);
    then.push(ANEW[3].0);
    let list = said_again::of(&two(&WHOLE[..5], &then));
    assert_eq!(list.found.len(), 2);
    let line = said_again::words(&list.found[0]);
    assert!(line.starts_with("\u{201c}Chapter 1\u{201d} says \u{201c}"), "{line}");
    assert!(line.contains(", and \u{201c}Chapter 0\u{201d} had said \u{201c}"), "{line}");
}

/// The outline's part: what the list is, each finding in words, and how many more; nothing of a guide that says nothing over. A
/// sentence longer than any is written is not compared.
#[test]
fn the_outline_carries_it_as_a_list_and_never_as_a_verdict() {
    let two = |one: &str, other: &str| book(&[vec![one.to_string()], vec![other.to_string()]]);
    let listed = said_again::listed(&two(WHOLE[0], WHOLE[0]));
    assert!(listed.starts_with("Said in two places (found by code: some are meant to be"), "{listed}");
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert!(listed.contains(&format!("- \u{201c}Chapter 1\u{201d} says \u{201c}{}", WHOLE[0])), "{listed}");
    assert_eq!(said_again::listed(&two(WHOLE[0], WHOLE[1])), "");
    let long = "moss and reeds ".repeat(20_000);
    assert_eq!(said_again::listed(&two(&long, &long)), "");
}
