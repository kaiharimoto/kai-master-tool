//! A course written in another alphabet: a page of Japanese, Chinese or Thai has no space between its words, and is as much of a chapter as one
//! of English is. The texts are made up.

use neue_core::ai::course::chapters;
use neue_core::ai::course::course_reading::{self as reading, Doc, LONGEST, MIN_WORDS};
use neue_core::ai::course::study_chunks;
use neue_core::ai::course::transcript::{Line, Transcript};

/// A sentence of twenty letters and its full stop.
const JAPANESE: &str = "\u{5148}\u{653b}\u{3067}\u{706f}\u{706b}\u{306e}\u{756a}\u{4eba}\u{3092}\u{53ec}\u{559a}\u{3057}\u{3066}\u{7f60}\u{3092}\u{4e8c}\u{679a}\u{4f0f}\u{305b}\u{308b}\u{3002}";
/// A sentence of twenty letters in four words, which nothing parts.
const THAI: &str = "\u{0e40}\u{0e23}\u{0e34}\u{0e48}\u{0e21}\u{0e14}\u{0e49}\u{0e27}\u{0e22}\u{0e42}\u{0e04}\u{0e21}\u{0e44}\u{0e1f}\u{0e41}\u{0e25}\u{0e30}\u{0e14}\u{0e36}\u{0e07}";

#[test]
fn words_are_counted_where_no_space_parts_them() {
    assert_eq!(chapters::words(JAPANESE), 10);
    assert_eq!(chapters::words(THAI), 5);
    // Names in Latin letters among them are words of their own, and so is the letter that is left over.
    assert_eq!(chapters::words("Lantern\u{3092}\u{5f15}\u{304f} Keeper"), 4);
    assert_eq!(chapters::words("\u{7f60} \u{2014} \u{7f60}"), 2);
    // Where spaces part them each piece is one, as ever: Russian, Korean, Greek.
    for (text, many) in [
        ("\u{041d}\u{0430}\u{0447}\u{043d}\u{0438} \u{0441} \u{0444}\u{043e}\u{043d}\u{0430}\u{0440}\u{044f}.", 3),
        ("\u{b4f1}\u{bd88}\u{c744} \u{b4e0} \u{c218}\u{d638}\u{c790}", 3),
        ("\u{03a6}\u{03b1}\u{03bd}\u{03ac}\u{03c1}\u{03b9}, 3\u{00d7}", 2),
        ("Open on the Warden \u{2014} it's 50/50.", 6),
        (" -- \u{2026} ", 0),
        ("", 0),
    ] {
        assert_eq!(chapters::words(text), many, "{text}");
    }
}

#[test]
fn a_chapter_without_spaces_is_cut_and_noted_like_any_other() {
    // One paragraph of 8,000 words: a part of a study holds 3,000.
    let text = JAPANESE.repeat(800);
    let sections = reading::sections(&text);
    assert_eq!(sections.len(), 3);
    assert!(
        sections.iter().all(|s| (MIN_WORDS..=LONGEST).contains(&s.words())),
        "{:?}",
        sections.iter().map(reading::Section::words).collect::<Vec<_>>()
    );
    assert_eq!(sections.iter().map(|s| s.text.as_str()).collect::<String>(), text, "nothing is lost where it is cut");
    assert_eq!(study_chunks::parts(&text, study_chunks::WORDS).len(), 3);
    // Its sections are ones the notes must cite.
    assert_eq!(reading::coverage(&text, "\u{706f}\u{706b} (\u{a7}1)", None), (1, 3));
}

#[test]
fn captions_without_spaces_are_enough() {
    let lines: Vec<Line> = (0..12).map(|n| Line { at_ms: n * 5_000, text: format!("{n}{JAPANESE}") }).collect();
    assert!(Transcript::of(&lines, 240).words() >= 120);
}

#[test]
fn a_word_of_one_letter_is_found() {
    let doc = Doc { reference: "ch. 1".into(), title: "One".into(), text: format!("A line.\n{JAPANESE}\nAnother.") };
    let found =
        |query: &str| reading::search(std::slice::from_ref(&doc), query, 5).iter().map(|h| h.line).collect::<Vec<_>>();
    assert_eq!(found("\u{7f60}"), [2]);
    assert_eq!(found("\u{53ec}\u{559a}"), [2]);
    assert!(found("x").is_empty(), "one letter of ours says nothing");
}
