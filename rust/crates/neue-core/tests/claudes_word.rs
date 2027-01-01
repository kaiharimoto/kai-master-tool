//! What Claude at the desk decides of Heavy Swarm's drafts is never the person's own word on the advisor: it neither agrees nor reverses in their
//! name, pauses no class and is no precedent (B1842).

use neue_core::ai::swarm::keep::draft::Who;
use neue_core::ai::swarm::keep::keep_journal::{DESK, DecidedBy, JournalEntry, JournalOutcome, OPERATOR};
use neue_core::ai::swarm::keep::keeper_calibration as calibration;
use neue_core::kotlinx::constant;

/// The advisor's Keep of a card's note, the `n`th decision.
fn kept(n: i32) -> JournalEntry {
    let text = r#"{"n":1,"at":1,"campaign":"k1","draft":"d1","kind":"card","outcome":"KEPT"}"#;
    let by = DecidedBy { keepers: vec![Who { model: "paper".into(), ..Who::default() }], ..DecidedBy::default() };
    JournalEntry { n, draft: format!("d{n}"), by, ..constant(text) }
}

/// The decision `of` turned round by `who`, as the `n`th.
fn turned(n: i32, of: &JournalEntry, who: &str, to: JournalOutcome, why: &str) -> JournalEntry {
    JournalEntry { n, outcome: to, by: DecidedBy::person(who), reverses: Some(of.n), why: why.into(), ..of.clone() }
}

#[test]
fn claudes_undo_is_no_word_of_the_persons() {
    let all = |who: &str| {
        let made: Vec<JournalEntry> = (1..=3).map(kept).collect();
        let undone = made.iter().map(|e| turned(e.n + 10, e, who, JournalOutcome::Undone, "It bricks"));
        [made.clone(), undone.collect()].concat()
    };
    let cls = calibration::of(&kept(1));
    let read = |all: &[JournalEntry]| {
        calibration::read(all, 0.5, &[])
            .into_iter()
            .find(|r| r.cls == cls)
            .map(|r| (r.reversed_of_ten, r.paused))
            .expect("its class")
    };
    let (theirs, claudes) = (all(DESK), all(OPERATOR));
    assert_eq!((read(&theirs), calibration::precedents(&theirs, cls).len()), ((3, true), 3));
    assert_eq!((read(&claudes), calibration::precedents(&claudes, cls).len()), ((0, false), 0));
    assert!(calibration::reviews(&claudes).is_empty(), "the person has looked at none of them");
    // The person's word on what Claude undid is theirs: put back, they agree with the advisor.
    let one = kept(1);
    let undone = turned(2, &one, OPERATOR, JournalOutcome::Undone, "It bricks");
    let back = turned(3, &undone, DESK, JournalOutcome::Kept, "");
    let whole = [one.clone(), undone, back];
    assert_eq!(calibration::reviews(&whole).iter().map(|(e, r)| (e.n, r.agreed)).collect::<Vec<_>>(), [(1, true)]);
    // And undone by them, then kept again by Claude, their last word is that it goes.
    let undone = turned(2, &one, DESK, JournalOutcome::Undone, "");
    let back = turned(3, &undone, OPERATOR, JournalOutcome::Kept, "It holds");
    assert!(!calibration::reviews(&[one, undone, back])[0].1.agreed);
}
