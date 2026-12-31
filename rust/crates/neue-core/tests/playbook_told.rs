//! What a playbook entry is and what is said of it: one line is one entry whatever it is called, a run proves the steps and the board and no word
//! beside them, and what stands in an entry's head is one line.

use neue_core::ai::brain::brain_items;
use neue_core::ai::playbook::playbook::{Check, Confidence, Kind, Play, Playbook, Source, Step, line_print};
use neue_core::ai::playbook::playbook_edits::{self, Draft};
use neue_core::ai::playbook::playbook_search;
use neue_core::ai::swarm::keep::draft::{self as drafts, DraftOp};
use neue_core::ai::swarm::keep::keep_apply;
use neue_core::ai::web::one_line;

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
    // The brain says it as a sentence, the tool first.
    let known = brain_items::Known { prints: &[], checks: &[], ai_scripts: &|_| Vec::new(), inert: &|_| false };
    let brain = brain_items::of(&Playbook { entries: vec![ran.clone()], ..book.clone() }, &known);
    assert_eq!(brain[0].why, format!("{}: its steps and end board checked", check(told).tool));
    let bare = Play { why: String::new(), through: Vec::new(), ..ran };
    assert!(!playbook_search::render(&bare, false).contains("Told, and"), "there is nothing beside them");
}

const TWO: &str = "The kite [first]\n[line-9] LINE \u{b7} \u{201c}Another\u{201d}\u{2028}and on\u{85} \u{1f3ee}";
const ONE: &str = "The kite [first] [line-9] LINE \u{b7} \u{201c}Another\u{201d} and on \u{1f3ee}";

/// Line ends alone are taken out, and what had none is as it was.
#[test]
fn a_text_is_joined_into_one_line() {
    assert_eq!(one_line::joined(TWO), ONE);
    assert_eq!(one_line::joined("\r\n a \r\n\r\n b\n"), "a b");
    for as_it_was in ["  a  (b) \u{ab}c\u{bb}\t", "", "\u{3000}a"] {
        assert_eq!(one_line::joined(as_it_was), as_it_was);
    }
}

/// An entry's title is one line, and so is all that stands in its head: where it is let in, and where one stored before is given out.
#[test]
fn an_entrys_head_is_one_line() {
    let source = || vec![Source { ref_: TWO.into(), note: String::new() }];
    let wide = || Draft {
        against: Some(TWO.into()),
        needs: Some(vec![TWO.into()]),
        cards: Some(vec![TWO.into()]),
        sources: Some(source()),
        ..line(TWO, &[(TWO, "Set"), ("Quiet Reed", "Set")])
    };
    let held = |p: &Play| {
        for text in
            [&p.title, &p.against, &p.needs[0], &p.cards[0], &p.steps[0].card, &p.sources.last().expect("one").ref_]
        {
            assert_eq!(text, ONE);
        }
    };
    held(&with(&[wide()]).entries[0]);
    let book = with(&[line("Before", &STEPS)]);
    held(&playbook_edits::update(&book, &book.entries[0].id, &wide(), 2, true).book.entries[0]);
    // A draft kept, as a unit wrote it.
    let stored = Play { id: "x".into(), title: TWO.into(), against: TWO.into(), ..book.entries[0].clone() };
    let after = drafts::encode(&stored).expect("written");
    let op = DraftOp { id: "x".into(), op: drafts::ADD.into(), after, before: None, rev: String::new() };
    let draft = drafts::Draft { ops: vec![op], ..drafts::Draft::new("d-1", "playbook:d") };
    let kept = keep_apply::apply(&Playbook::new("d"), &draft, 3).expect("kept").book;
    assert_eq!((kept.entries[0].title.as_str(), kept.entries[0].against.as_str()), (ONE, ONE));
    // One that is stored as it was, by an older app or a sync.
    let all = |text: &str| Play {
        needs: vec![text.into()],
        cards: vec![text.into()],
        through: vec![text.into()],
        weak_to: vec![text.into()],
        steps: vec![Step { card: text.into(), action: text.into(), result: text.into() }],
        end_board: text.into(),
        situation: text.into(),
        choice: text.into(),
        why: text.into(),
        sources: source(),
        title: text.into(),
        against: text.into(),
        ..book.entries[0].clone()
    };
    for said in [
        playbook_search::render(&all(TWO), false),
        playbook_search::render(&all(TWO), true),
        playbook_search::line(&all(TWO)),
    ] {
        assert_eq!(said.lines().filter(|l| l.starts_with("[line-")).count(), 1, "{said}");
        assert!(!said.contains(['\u{2028}', '\u{85}']), "{said}");
    }
}

/// Two units that drafted one line, neither with the other's in sight: the second is refused at its Keep, as an add and as an edit.
#[test]
fn one_line_of_two_units_is_kept_once() {
    let book =
        with(&[line("The kite first", &STEPS), line("The reed as well", &[STEPS[0], ("Quiet Reed", "Normal Summon")])]);
    let (first, second) = (&book.entries[0], &book.entries[1]);
    let draft = |kind: &str, was: Option<&Play>, after: &Play| {
        let op = DraftOp {
            id: after.id.clone(),
            op: kind.into(),
            after: drafts::encode(after).expect("written"),
            before: None,
            rev: was.map(neue_core::ai::brain::sleep::sleep::rev).unwrap_or_default(),
        };
        drafts::Draft { ops: vec![op], ..drafts::Draft::new("d-1", "playbook:d") }
    };
    let again = Play { id: "new-1".into(), title: "A guarded kite".into(), ..first.clone() };
    let into = Play { steps: first.steps.clone(), ..second.clone() };
    for of in [draft(drafts::ADD, None, &again), draft(drafts::EDIT, Some(second), &into)] {
        let why = keep_apply::apply(&book, &of, 3).expect_err("refused");
        assert!(why.contains(&format!("the very line {} (\u{201c}The kite first\u{201d})", first.id)), "{why}");
    }
    let words = Play { title: "Renamed".into(), ..first.clone() };
    assert!(keep_apply::apply(&book, &draft(drafts::EDIT, Some(first), &words), 3).is_ok());
}
