//! Where a number and its proof are read otherwise than Kotlin reads them (B1534, B1535): of a calculation only what it worked out, and a share
//! in words, over what is counted, or with a decimal comma. What Kotlin reads is held by the lane `ai-evidence`.

use neue_core::ai::calc::calc;
use neue_core::ai::evidence::evidence::{self, Source, Verdict};
use neue_core::ai::evidence::numbers::{self, answer, claimed, values};

fn refused(entry: &str, sources: &[Source]) -> bool {
    match evidence::judge(entry, sources, "print", 1, &[], &|_| false) {
        Verdict::Refused(_) => true,
        Verdict::Proved(_) => false,
        Verdict::Words => panic!("{entry} claims no number"),
    }
}

fn sum(content: &str) -> Source {
    Source::new("calculate", "{}", content)
}

/// `calculate` of a number by itself says it back: no proof of it, however it is dressed.
#[test]
fn a_number_said_back_proves_nothing() {
    for bare in ["62", "0.62", "62%", "(62)", "-(-0.62)", "round(0.62, 2)", "max(0.62)", "min(0.7, 0.62)"] {
        let value = calc::eval(bare).expect("it reads");
        let content = format!("{bare} = {}", calc::format(value));
        assert!(calc::bare(bare), "{bare}");
        assert!(refused("It is there in 62 % of hands.", &[sum(&content)]), "{content}");
    }
    for works in ["31/50", "1 - 0.38", "0.31*2", "2^-1", "C(40,5)", "sqrt(0.4)", "round(31/50, 2)", "max(0.1, 31/50)"] {
        assert!(!calc::bare(works), "{works}");
    }
    // As the operator keeps a sum with a key in it.
    assert_eq!(answer("calculate", "12.5 + 0 * [withheld] = 12.5"), " 12.5");
}

/// The numbers somebody put into a sum are theirs: its answer is the app's.
#[test]
fn of_a_sum_its_answer_alone_is_proved() {
    let odds = sum("atleast(40,12,5,1) = 0.850639 (85.0639%)");
    assert!(!refused("You open one in 85.1% of hands.", std::slice::from_ref(&odds)));
    for of_the_sum in ["40% of hands", "12% of hands", "5% of hands"] {
        assert!(refused(of_the_sum, std::slice::from_ref(&odds)), "{of_the_sum}");
    }
    assert_eq!(answer("calculate", "31/50 = 0.62 (62%)"), " 0.62 (62%)");
    assert_eq!(answer("hand_odds", "at = 62"), "at = 62", "another tool's words are its own");
    let book = evidence::for_book(&[sum("62 = 62"), odds], &[], &|_| false);
    assert_eq!(book.calculated, ["", " 0.850639 (85.0639%)"], "the guide's book is held to the same");
}

#[test]
fn a_share_is_one_however_it_is_written() {
    for (text, share) in [
        ("sixty per cent of hands", 0.6),
        ("Sixty-five percent", 0.65),
        ("ninety %", 0.9),
        ("one hundred per cent", 1.0),
        ("two in three", 2.0 / 3.0),
        ("Nine out of ten", 0.9),
        ("nine in 10", 0.9),
        ("9 in ten", 0.9),
        ("two hands in three", 2.0 / 3.0),
        ("9 opening hands out of 10", 0.9),
        ("nine of ten hands", 0.9),
        ("9 of 10 hands", 0.9),
        ("23 of the 31 games", 23.0 / 31.0),
        ("nine games in ten", 0.9),
        ("three of five hands", 0.6),
        ("**two** in\u{a0}three", 2.0 / 3.0),
        ("one in every three", 1.0 / 3.0),
        ("62 out of every hundred", 0.62),
        ("one in a hundred", 0.01),
        ("It opens two in three", 2.0 / 3.0),
        ("It is the best. Two in three", 2.0 / 3.0),
        ("_two_ in three", 2.0 / 3.0),
        ("~two~ in `three`", 2.0 / 3.0),
        ("two\u{200b} in\u{2060} three\u{feff}", 2.0 / 3.0),
        ("two in one hundred", 0.02),
        ("sixty \u{ff05}", 0.6),
        ("sixty \u{fe6a}", 0.6),
        ("sixty \u{66a}", 0.6),
        ("sixty pct", 0.6),
        ("two dealt hands in three", 2.0 / 3.0),
        ("nine of all ten hands", 0.9),
        ("nine of every ten hands", 0.9),
        ("43,5 %", 0.435),
        ("in 43,5% of hands", 0.435),
    ] {
        let found = claimed(text);
        let [one] = found.as_slice() else { panic!("{text}: {found:?}") };
        assert!((one.value - share).abs() < 1e-9, "{text}: {one:?}");
        assert!(refused(text, &[]), "{text}: nobody computed it");
        // The app's own words and the person's are read the same way, so what is honest is proved.
        assert!(values(text, false).iter().any(|v| (v - share).abs() < 1e-9), "{text}");
        assert!(!refused(text, &[Source::new(evidence::PERSON, "", text)]), "{text}");
    }
    // A percentage in words is held as closely as one in digits, and a share to a tenth of a percent.
    let told = |text: &str| Source::new(evidence::PERSON, "", text);
    for (text, near, far) in [
        ("sixty per cent", "60.4%", "61%"),
        ("two in three", "66.7%", "66.8%"),
        ("two hands in three", "66.7%", "66.8%"),
        ("two of three hands", "66.7%", "66.8%"),
    ] {
        assert!(!refused(text, &[told(near)]) && refused(text, &[told(far)]), "{text}");
    }
    let range = claimed("40,5\u{2013}43,5 %");
    assert_eq!(range.iter().map(|c| (c.value * 1000.0).round()).collect::<Vec<_>>(), [405.0, 435.0]);
}

/// A share beside its own percentage is one number, asked for once; another number is another.
#[test]
fn a_share_and_its_percentage_are_one_number() {
    let written = |text: &str| claimed(text).into_iter().map(|c| c.written).collect::<Vec<_>>();
    assert_eq!(written("One in three: 33.3%"), ["33.3%"]);
    assert_eq!(written("33 % of hands, one in three"), ["33 %"]);
    for (text, first, second) in [
        ("One in three, not 40%", "One in three", "40%"),
        ("One in three\n33.3%", "One in three", "33.3%"),
        ("One in three. 33.3%", "One in three", "33.3%"),
        ("33.3%! One in three", "33.3%", "One in three"),
        ("One in three? 33.3%", "One in three", "33.3%"),
        ("Two in three; open one in 85.1% of hands", "Two in three", "85.1%"),
    ] {
        assert_eq!(written(text), [first, second]);
    }
}

/// Far apart, each is asked for by itself.
#[test]
fn a_share_far_from_its_percentage_is_another_number() {
    let far = format!("One in three {}33.3%", "and so on ".repeat(12));
    assert_eq!(claimed(&far).len(), 2);
    assert_eq!(claimed(&far.replacen("and so on ", "", 2)).len(), 1);
}

/// What counts a share, each word of it, and what does not.
#[test]
fn each_word_for_what_is_counted_makes_a_share() {
    let of = ["hand", "hands", "game", "games", "matches", "times", "openings", "duels", "deals", "tries"];
    let kinds = ["", "opening ", "sample ", "test ", "dealt ", "dealt  "];
    for text in of.iter().flat_map(|of| kinds.iter().map(move |kind| format!("19/20 {kind}{of}"))) {
        assert_eq!(claimed(&text).iter().map(|c| c.value).collect::<Vec<_>>(), [0.95], "{text}");
    }
    for text in ["19/20 copies", "19/20 handles", "19/20hands", "19/20 dealthands", "1/19/20 hands"] {
        assert_eq!(claimed(text), [], "{text}");
    }
}

/// Of an instrument's answer the numbers under a name for a chance count, and no others.
#[test]
fn a_key_that_names_a_chance_is_read_and_no_other() {
    for key in [
        "p",
        "prob",
        "probability",
        "odds",
        "rate",
        "share",
        "chance",
        "pct",
        "percent",
        "reached",
        "reach",
        "winrate",
        "win_rate",
        "expected",
        "is_probable",
        "as_percentage",
        "chances",
        "hit_rate",
        "hit_pct",
        "main_share",
        "Odds",
    ] {
        assert_eq!(values(&format!("\"{key}\":62.5"), false), [0.625], "{key}");
        assert_eq!(values(&format!("\"{key}\" : 6.25e-10"), false), [6.25e-10], "{key}");
    }
    for key in ["cp", "hop", "rated", "hands", "shares", "rate_of", "pct_of", "expected_cards", "share_of"] {
        assert_eq!(values(&format!("\"{key}\":62.5"), false), [], "{key}");
    }
    for out in ["-5.5", "100.5", "-62"] {
        assert_eq!(values(&format!("\"rate\":{out}"), false), [], "{out}");
    }
}

#[test]
fn an_estimate_says_so_in_so_many_words() {
    for text in ["62% (estimate)", "Estimate: 62%", "My estimate is 62%", "Roughly estimated, 62%"] {
        assert!(numbers::is_estimate(text), "{text}");
    }
    for text in ["62% (estimated by the app)", "To estimate 62%", "My estimator", "Roughly estimates"] {
        assert!(!numbers::is_estimate(text), "{text}");
    }
}

/// A long guide is read in the time its length takes.
#[test]
fn a_long_text_is_read_word_by_word() {
    let text = "Two in three hands hold it: nine of ten hands, \u{e9}-one, sixty per cent. ".repeat(4000);
    assert_eq!(claimed(&text).len(), 12_000);
}

/// A sum may be longer than an excerpt was: its answer comes last, and is what is asked for again.
#[test]
fn a_long_sum_is_kept_with_its_answer() {
    let sum_of = format!("{}0.31", "0+".repeat(240));
    let content = format!("{sum_of} = {}", calc::format(calc::eval(&sum_of).expect("it reads")));
    let verdict = evidence::judge("It is there in 31% of hands.", &[sum(&content)], "print", 1, &[], &|_| false);
    let Verdict::Proved(kept) = verdict else { panic!("{content}") };
    assert_eq!(kept.proofs[0].excerpt, content);
}

#[test]
fn what_counts_no_share_is_none() {
    for text in [
        "It comes back one in two turns.",
        "Two of three copies are in the deck.",
        "Keep one in hand and two in the deck.",
        "A match is the best two of three games.",
        "Draw one of the two.",
        "Two in one turn.",
        "One in one hand.",
        "One of three choices",
        "Someone in ten minutes",
        "Two hands in three games",
        "You need to win two of the three games in a match",
        "Win two of three games",
        "Win three of five matches",
        "Win two games in three",
        "They open it in one of the two games",
        "Play it in one of two duels",
        "He has nine hands in ten minutes",
        "two in 2 minutes",
        "Two hands in three weeks",
        "The best two in three",
        "3.two in three",
        "one, in three",
        "Three in two",
        "Sixty cards, ten of them traps",
        "Nine or ten hands",
        "Sixty per deck",
        "Two out three in",
        "Nine cards of ten",
        "Type-2 in three",
        "Two hands in three matches",
        "It negates one per century",
    ] {
        assert_eq!(claimed(text), [], "{text}");
    }
}

/// What is asked again later is asked of what was kept: each number of an entry stands in it.
#[test]
fn each_number_of_an_entry_is_kept_with_words_that_hold_it() {
    let said = |content: &str| Source::new(evidence::PERSON, "", content);
    let far = format!("I win 60% going first.{}I win 45% going second.", "\nNothing here.".repeat(9));
    let long =
        format!("{}I win 60% going first. {}I win 45% going second.", "So it goes. ".repeat(60), "And on. ".repeat(80));
    for sources in [
        vec![said("I win 60% going first."), said("I win 45% going second.")],
        vec![said(&far)],
        vec![said("I win 60% going first."), said("The list has 45 cards."), said("I win 45% going second.")],
        vec![said(&far.replace("Nothing", "45 cards"))],
        vec![said(&long)],
    ] {
        let entry = "I win 60% of games going first and 45% going second.";
        let verdict = evidence::judge(entry, &sources, "print", 1, &[], &|_| false);
        let Verdict::Proved(kept) = verdict else { panic!("{sources:?}") };
        let words: Vec<String> = kept.proofs.iter().map(|p| p.excerpt.clone()).collect();
        assert_eq!(numbers::unsourced(entry, &words, &[]), [], "{words:?}");
        assert_eq!(words.len(), 2, "{words:?}");
    }
    // Words that hold both are kept once.
    let both = [said("I win 60% going first and 45% going second.")];
    let Verdict::Proved(kept) = evidence::judge("60% first, 45% second", &both, "print", 1, &[], &|_| false) else {
        panic!("proved")
    };
    assert_eq!(kept.proofs.len(), 1);
}
