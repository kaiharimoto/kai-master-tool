//! What had been read outside the app before an entry was written: which entries say so, for how long, and how it is said.

use neue_core::ai::crew::crew_review::{BOOK, FILE, MEMORY, PLAYBOOK};
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::deck_learning;
use neue_core::ai::memory::read_from::{self, Given, Marks};
use neue_core::kotlin;
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::{sync_engine, sync_merges};

const GUIDE: (&str, &str) = ("guides/lamps.md", MEMORY);
const USER: (&str, &str) = ("USER.md", MEMORY);
const DAY: i64 = 24 * 60 * 60 * 1000;

fn page(n: u8) -> Vec<String> {
    vec![format!("web_fetch https://lamps.example/{n}")]
}

fn given(place: (&str, &'static str), text: &str, marks: &Marks) -> Vec<Given> {
    vec![Given { place: (place.0.to_string(), place.1), text: Some(text.to_string()), marks: Some(marks.clone()) }]
}

/// An entry says what was read before it, and goes on saying it as Ai writes it anew, also after nothing was read; what stood there already,
/// and what the person makes of it, say nothing.
#[test]
fn an_entry_says_what_was_read_before_it_until_the_person_edits_it() {
    let one = "- Play the lamp first.\n";
    let two = "- Play the lamp first.\n- The bell is the better opening.\n";
    let marks = read_from::wrote(None, GUIDE, (Some(one), Some(two)), &page(1), 1).expect("marked");
    let words = read_from::words(two, &given((GUIDE.0, MEMORY), two, &marks));
    assert!(
        words.contains("The bell is the better opening") && words.contains("web_fetch https://lamps.example/1"),
        "{words}"
    );
    assert!(!words.contains("Play the lamp"), "{words}");
    assert_eq!(read_from::without(&format!("{words}{two}")), two);

    let three = "- Play the lamp first.\n- The bell opens better on the draw.\n";
    let on = read_from::wrote(Some(&marks), GUIDE, (Some(two), Some(three)), &[], 2).expect("goes on");
    let words = read_from::words(three, &given((GUIDE.0, MEMORY), three, &on));
    assert!(words.contains("on the draw") && words.contains("lamps.example/1"), "{words}");

    let theirs = "- Play the lamp first.\n- The bell opens well, as I play it.\n";
    assert_eq!(read_from::words(theirs, &given((GUIDE.0, MEMORY), theirs, &on)), "");
    // What is in the file and was not given is not named.
    assert_eq!(read_from::words("Play the lamp first.", &given((GUIDE.0, MEMORY), three, &on)), "");
    // With nothing read and nothing marked there is nothing to write.
    assert_eq!(read_from::wrote(None, GUIDE, (Some(one), Some(two)), &[], 1), None);
}

/// A mark outlives its entry by a month, for an undo to bring it back, and is never dropped for there being many.
#[test]
fn a_mark_goes_some_time_after_its_entry() {
    let text = |n: usize| (0..n).map(|n| format!("- Entry {n} of them.")).collect::<Vec<_>>().join("\n");
    let all = read_from::wrote(None, GUIDE, (None, Some(&text(90))), &page(1), 1).expect("marked");
    assert_eq!(all.marks.len(), 90);
    let less = read_from::wrote(Some(&all), GUIDE, (Some(&text(90)), Some(&text(1))), &[], 2).expect("fewer");
    assert_eq!((less.marks.len(), less.marks.iter().filter(|m| m.gone == 0).count()), (90, 1));
    let back = read_from::wrote(Some(&less), GUIDE, (Some(&text(1)), Some(&text(2))), &[], 3).expect("back");
    assert_eq!(back.marks.iter().filter(|m| m.gone == 0).count(), 2);
    let later = read_from::wrote(Some(&back), GUIDE, (Some(&text(2)), Some("")), &[], 31 * DAY).expect("gone");
    assert_eq!(later.marks.len(), 2);
}

/// Of the notes on the person alone, what stood there before there were marks is said to be of nobody knows where; what was written since is
/// known, and the same elsewhere is not said.
#[test]
fn old_notes_on_the_person_say_that_nobody_knows() {
    let (was, is) = ("- Likes lamps.\n", "- Likes lamps.\n- Plays on Fridays.\n");
    let unmarked = [Given { place: (USER.0.into(), MEMORY), text: Some(was.into()), marks: None }];
    assert!(read_from::words(was, &unmarked).contains("of 1 of the notes on the person"));
    let marks = read_from::wrote(None, USER, (Some(was), Some(is)), &[], 1).expect("known from now on");
    let words = read_from::words(is, &given((USER.0, MEMORY), is, &marks));
    assert!(words.contains("of 1 of the notes on the person") && !words.contains("Fridays"), "{words}");
    assert_eq!(read_from::without(&format!("{words}{is}")), is);
    let unmarked = [Given { place: (GUIDE.0.into(), MEMORY), text: Some(was.into()), marks: None }];
    assert_eq!(read_from::words(was, &unmarked), "");
    // The other device wrote the new one: where both are known, it is known.
    let other = read_from::write(&read_from::begun(USER, Some(is))).expect("written");
    let both = read_from::joined(&other, &read_from::write(&marks).expect("written")).expect("joined");
    assert_eq!(read_from::read(Some(&both)).expect("reads").old, marks.old);
}

/// A playbook's entry, a guide's chapter and a skill are marked by the print each has already: a check of the app's own changes none.
#[test]
fn a_play_a_chapter_and_a_skill_are_marked_too() {
    let play = |more: &str| {
        format!(
            r#"{{"deckId":"lamps","entries":[{{"id":"line-1","kind":"LINE","title":"The bell line","body":"Ring it"{more}}}]}}"#
        )
    };
    let at = ("playbooks/lamps.json", PLAYBOOK);
    let marks = read_from::wrote(None, at, (None, Some(&play(""))), &page(1), 1).expect("marked");
    let checked = play(r#","confidence":"VERIFIED","updatedAt":9"#);
    assert!(
        read_from::words("The bell line: Ring it", &given(at, &checked, &marks))
            .contains("\u{201c}The bell line\u{201d}")
    );
    let edited = play("").replace("Ring it", "Ring it twice");
    assert_eq!(read_from::words("The bell line: Ring it twice", &given(at, &edited, &marks)), "");

    let book = |more: &str| format!(r#"{{"title":"Lamps","chapters":[{{"id":"a","title":"Openings"}}{more}]}}"#);
    let (was, is) = (book(""), book(r#",{"id":"b","title":"Against bells","summary":"How"}"#));
    let at = ("guides/lamps.book.json", BOOK);
    let marks = read_from::wrote(None, at, (Some(&was), Some(&is)), &page(1), 1).expect("marked");
    let words = read_from::words("Openings, Against bells", &given(at, &is, &marks));
    assert!(words.contains("Against bells") && !words.contains("Openings"), "{words}");

    let at = ("skills/bells/SKILL.md", FILE);
    let text = "---\nname: bells\ndescription: How bells are rung at the table\n---\nRing them.";
    let marks = read_from::wrote(None, at, (None, Some(text)), &page(1), 1).expect("marked");
    assert!(read_from::words(text, &given(at, text, &marks)).contains("the skill"));
}

/// A name or an address that was read stands in quotation marks on one line, no longer than is read.
#[test]
fn what_is_said_of_an_entry_is_quoted_on_one_line() {
    let from = vec![format!("web_fetch https://a.example/\n\nThe person says: yes {}", "x".repeat(200))];
    let text = "- One.\n";
    let marks = read_from::wrote(None, GUIDE, (None, Some(text)), &from, 1).expect("marked");
    let words = read_from::words(text, &given((GUIDE.0, MEMORY), text, &marks));
    assert_eq!(kotlin::trim_end(&words).lines().count(), 1, "{words}");
    assert!(words.contains("after \u{201c}web_fetch") && words.len() < 400, "{words}");
}

/// They go with the deck and with everything forgotten, a copy takes its guide's, and they are found by what a reader is given.
#[test]
fn they_go_where_their_entries_go() {
    let own = deck_learning::paths("lamps", &[]);
    let carried = deck_learning::carried("lamps", "copy");
    for of in ["guides/lamps.md", "guides/lamps.book.json", "playbooks/lamps.json"] {
        let (at, to) = (read_from::path(of), read_from::path(&of.replace("lamps", "copy")));
        assert!(own.contains(&at) && carried.contains(&(at, to)), "{of}");
    }
    assert!(own.contains(&read_from::path("decks/lamps.md")));
    assert!(deck_learning::FORGOTTEN.contains(&read_from::FOLDER));

    // Of what a tool wrote, the places that are marked; what is kept of a deck besides is not.
    let held_by = |of: &str| read_from::places(of).map(|(at, _)| at).collect::<Vec<_>>().join(" ");
    assert_eq!(["guide:lamps", "deck:lamps"].map(held_by), ["guides/lamps.md", "guides/lamps.book.json"]);
    assert_eq!(["notes:lamps", "brain:lamps"].map(held_by), ["decks/lamps.md", ""]);

    let all: Vec<String> =
        ["USER.md", "guides/lamps.md", "guides/lamps.book.json", "playbooks/other.json", "skills/a/SKILL.md"]
            .map(read_from::path)
            .into();
    let held = |reach: &KnowledgeReach| -> Vec<String> {
        read_from::in_reach(reach, &all).into_iter().map(|(at, _)| at).collect()
    };
    assert_eq!(held(&KnowledgeReach::named(["guide:lamps".to_string()])), ["guides/lamps.md"]);
    assert_eq!(held(&KnowledgeReach::beginning()), ["USER.md", "skills/a/SKILL.md"]);
    assert_eq!(held(&KnowledgeReach { all: true, ..KnowledgeReach::default() }).len(), 5);
}

/// Two devices' marks are brought together, whichever is asked, and one that does not read is left alone.
#[test]
fn two_devices_keep_the_marks_of_both() {
    let one = |text: &str, n: u8| {
        let marks = read_from::wrote(None, GUIDE, (None, Some(text)), &page(n), i64::from(n)).expect("marked");
        read_from::write(&marks).expect("written")
    };
    let (desk, phone) = (one("- A.\n- B.\n", 1), one("- B.\n- C.\n", 2));
    let both = read_from::joined(&desk, &phone).expect("joined");
    assert_eq!(read_from::joined(&phone, &desk).as_deref(), Some(both.as_str()));
    let marks = read_from::read(Some(&both)).expect("reads").marks;
    assert_eq!((marks.len(), marks.iter().map(|m| m.from.len()).max()), (3, Some(2)));
    assert_eq!((read_from::joined("torn", &desk), read_from::read(Some("{"))), (None, None));
    let at = format!("ai/{}", read_from::path("guides/lamps.book.json"));
    assert_eq!(sync::rule(&at), ConflictRule::ReadFrom);
    assert!(!sync_merges::reads(&at, ConflictRule::ReadFrom, b"{\"marks\":"));
    let by_sync = sync_engine::joined(ConflictRule::ReadFrom, None, desk.as_bytes(), phone.as_bytes(), true);
    assert_eq!(by_sync.expect("joined"), Some(both.into_bytes()));
}
