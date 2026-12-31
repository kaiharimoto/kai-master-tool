//! The person's words in an entry, found also where they are written without spaces (LATER 69).

use neue_core::ai::playbook::playbook::{Confidence, Source};
use neue_core::ai::playbook::playbook_edits::{ACCOUNT, Draft, from_person};

const CARD: &str = "made up lantern of dawn";

/// Whether a source with `note` counts as the person's, who said `said`.
fn counts(note: &str, said: &str) -> bool {
    let source = Source { ref_: "the person".into(), note: note.into() };
    let draft = Draft {
        sources: Some(vec![source]),
        confidence: Some(Confidence::Stated),
        title: Some("A title of Ai's own".into()),
        ..Draft::default()
    };
    let (out, told) = from_person(&draft, &[said.to_string()], &[], &|words| words == CARD);
    let theirs = out.sources.as_ref().is_some_and(|all| !all[0].ref_.starts_with(ACCOUNT));
    assert_eq!((theirs, theirs), (told.is_none(), out.confidence == Some(Confidence::Stated)));
    theirs
}

#[test]
fn words_without_spaces_are_found_by_their_letters() {
    let said = "\u{5148}\u{653b}\u{3067}\u{306f}\u{5fc5}\u{305a}\u{706f}\u{7c60}\u{3092}\u{51fa}\u{3057}\u{3066}\u{3001}\u{76f8}\u{624b}\u{3092}\u{5f85}\u{3064}\u{3002}";
    // Out of the middle of what they said, and across its marks.
    assert!(counts("\u{5fc5}\u{305a}\u{706f}\u{7c60}\u{3092}\u{51fa}\u{3057}\u{3066}", said));
    assert!(counts("\u{51fa}\u{3057}\u{3066}\u{3001}\u{76f8}\u{624b}\u{3092}\u{5f85}\u{3064}", said));
    // Too few of them, in another order, or others.
    assert!(!counts("\u{5fc5}\u{305a}\u{706f}\u{7c60}", said));
    assert!(!counts("\u{706f}\u{7c60}\u{3092}\u{5fc5}\u{305a}\u{51fa}\u{3057}\u{3066}", said));
    assert!(!counts("\u{5fc5}\u{305a}\u{706f}\u{7c60}\u{3092}\u{5f15}\u{3057}\u{3066}", said));
    // A name in katakana is one word, however long: the person having said it makes nothing theirs.
    let named = "\u{30e1}\u{30a4}\u{30c9}\u{30a2}\u{30c3}\u{30d7}\u{30ed}\u{30fc}\u{30ba}";
    let said = format!("{named}\u{306f}\u{4f55}\u{3092}\u{3059}\u{308b}\u{306e}");
    assert!(!counts(named, &said) && !counts(&format!("{named}\u{306f}"), &said));
    assert!(counts(&format!("{named}\u{306f}\u{4f55}\u{3092}\u{3059}"), &said));
    assert!(!counts(&format!("{}\u{306f}\u{4f55}\u{3092}\u{3059}", &named[3..]), &said), "the name whole");
    // Beside a name in Latin letters, which counts as words do and stands whole.
    let said = "Made-up Lantern\u{3092}\u{5148}\u{306b}\u{51fa}\u{3059}";
    assert!(counts("Made-up Lantern\u{3092}\u{5148}", said));
    assert!(!counts("up Lanterns\u{3092}\u{5148}", said));
}

#[test]
fn words_with_spaces_are_found_as_ever() {
    let said = "Always hold the Lantern until they act";
    assert!(counts("hold the Lantern", said) && counts("until they act", said));
    assert!(!counts("the Lantern", said), "two are too few");
    assert!(!counts("old the Lantern", said) && !counts("hold the Lan", said), "whole words");
    assert!(!counts("hold a Lantern", said));
}

/// That they named a card is not that they said what stands of it.
#[test]
fn a_cards_name_alone_makes_nothing_theirs() {
    let said = "What does Made-up Lantern of Dawn do? Hold the Made-up Lantern of Dawn until they act.";
    for name in ["Made-up Lantern of Dawn", "made-up lantern of dawn!"] {
        assert!(!counts(name, said), "{name}");
    }
    assert!(counts("Hold the Made-up Lantern of Dawn", said));
    // Nor as a sentence of the entry's own.
    let source = Source { ref_: "the person".into(), note: String::new() };
    let draft =
        |title: &str| Draft { sources: Some(vec![source.clone()]), title: Some(title.into()), ..Draft::default() };
    let theirs = |title: &str| from_person(&draft(title), &[said.to_string()], &[], &|w| w == CARD).1.is_none();
    assert!(!theirs("Made-up Lantern of Dawn"));
    assert!(theirs("Hold the Made-up Lantern of Dawn until they act"));
}

/// Each script that is written without spaces, by its own letters.
#[test]
fn every_script_without_spaces_is_read_by_its_letters() {
    for first in [0x0e01_u32, 0x1000, 0x1780, 0x3041, 0x3400, 0x4e00, 0xf900] {
        let text = |from: u32, n: u32| (from..from + n).filter_map(char::from_u32).collect::<String>();
        let said = text(first, 20);
        assert!(counts(&text(first + 5, 8), &said), "{first:x}");
        assert!(!counts(&text(first + 5, 5), &said), "{first:x}: too few");
    }
    // A name in halfwidth katakana is one word, as in the other.
    let named = "\u{ff92}\u{ff72}\u{ff84}\u{ff9e}\u{ff71}\u{ff6f}\u{ff8c}\u{ff9f}";
    let said = format!("{named}\u{306f}\u{4f55}\u{3092}\u{3059}\u{308b}\u{306e}");
    assert!(!counts(named, &said) && counts(&format!("{named}\u{306f}\u{4f55}\u{3092}\u{3059}"), &said));
}
