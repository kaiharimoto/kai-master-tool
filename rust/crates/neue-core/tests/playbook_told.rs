//! What a playbook entry is and what is said of it: one line is one entry whatever it is called, and a run proves the steps and the board and no
//! word beside them.

use neue_core::ai::playbook::playbook::{Check, Confidence, Kind, Play, Playbook, Source, Step, line_print};
use neue_core::ai::playbook::playbook_edits::{self, Draft};
use neue_core::ai::playbook::playbook_search;

fn line(title: &str, steps: &[(&str, &str)]) -> Draft {
    let step = |(card, action): &(&str, &str)| Step {
        card: (*card).into(),
        action: (*action).into(),
        result: "It stands".into(),
    };
    Draft {
        kind: Some(Kind::Line),
        title: Some(title.into()),
        needs: Some(vec!["Paper Kite".into(), "Quiet Reed".into()]),
        steps: Some(steps.iter().map(step).collect()),
        end_board: Some("Paper Kite on the field".into()),
        why: Some("It can be used twice.".into()),
        sources: Some(vec![Source { ref_: "ch. 1".into(), note: String::new() }]),
        ..Draft::default()
    }
}

/// A run that proves `p` as it stands.
fn check(p: &Play) -> Check {
    Check {
        tool: "engine".into(),
        at: 1,
        seed: None,
        note: String::new(),
        entry: line_print(p),
        deck: String::new(),
        library: String::new(),
        first: None,
        cards: Vec::new(),
    }
}

const STEPS: [(&str, &str); 2] = [("Paper Kite", "Normal Summon"), ("Quiet Reed", "Set")];

fn with(all: &[Draft]) -> Playbook {
    let out = playbook_edits::add(&Playbook::new("d"), all, 1, true);
    assert_eq!(out.changed.len(), all.len(), "{:?}", out.said);
    out.book
}

/// The same needs, steps, board and turn under another title are the same line: the second write says which entry holds it. Another turn or
/// another step is another line, and an entry's own words may still be mended.
#[test]
fn a_line_is_one_entry_whatever_it_is_called() {
    let other = [STEPS[0], ("Quiet Reed", "Normal Summon")];
    let book = with(&[line("The kite first", &STEPS), line("The reed as well", &other)]);
    let ids: Vec<&str> = book.entries.iter().map(|e| e.id.as_str()).collect();
    let again =
        Draft { needs: Some(vec!["quiet reed".into(), "Paper  Kite".into()]), ..line("A guarded kite", &STEPS) };
    let out = playbook_edits::add(&book, std::slice::from_ref(&again), 2, true);
    assert!(out.changed.is_empty() && out.book == book);
    assert!(
        out.message().contains(&format!("is the very line {} (\u{201c}The kite first\u{201d})", ids[0])),
        "{:?}",
        out.said
    );
    // Two of one call are one as well.
    let out = playbook_edits::add(&Playbook::new("d"), &[line("One", &STEPS), line("Two", &STEPS)], 2, true);
    assert_eq!(out.changed.len(), 1, "{:?}", out.said);
    let second = Draft { going: Some(neue_core::ai::playbook::playbook::Going::Second), ..again };
    assert_eq!(playbook_edits::add(&book, &[second], 2, true).changed.len(), 1);
    // Changed into another's line it is refused; mended in its words it is not, even where both stood already.
    let into = Draft { steps: line("", &STEPS).steps, ..Draft::default() };
    let out = playbook_edits::update(&book, ids[1], &into, 2, true);
    assert!(out.changed.is_empty() && out.message().contains(&format!("the very line {}", ids[0])), "{:?}", out.said);
    let mut both = book.clone();
    both.entries[1].steps = both.entries[0].steps.clone();
    let words = Draft { title: Some("Renamed".into()), ..Draft::default() };
    assert_eq!(playbook_edits::update(&both, ids[1], &words, 2, true).changed, [ids[1]]);
}

/// A run proves the steps and the board: they are called so, and each word beside them is told as somebody's.
#[test]
fn what_a_run_proves_is_the_steps_and_the_board() {
    let book = with(&[Draft { through: Some(vec!["one hand trap".into()]), ..line("The kite first", &STEPS) }]);
    let told = &book.entries[0];
    let ran = Play { check: Some(check(told)), confidence: Confidence::Verified, ..told.clone() };
    for compact in [false, true] {
        let said = playbook_search::render(&ran, compact);
        assert!(said.lines().next().expect("a head").contains("its steps and end board verified"), "{said}");
        let (proven, beside) = said.split_once("\nTold, and not run:\n").expect("both parts");
        assert!(proven.contains("Ends on: ") && proven.contains("(told) It stands"), "{said}");
        assert!(
            beside.contains("Why: It can be used twice.") && beside.contains("Plays through: one hand trap"),
            "{said}"
        );
        let said = playbook_search::render(told, compact);
        assert!(!said.contains("verified") && !said.contains("old"), "nothing of it was run: {said}");
    }
    let bare = Play { why: String::new(), through: Vec::new(), ..ran };
    assert!(!playbook_search::render(&bare, false).contains("Told, and"), "there is nothing beside them");
}
