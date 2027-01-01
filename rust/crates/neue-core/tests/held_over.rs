//! Which drafts are asked of the person (`ai::swarm::keep::held_over`).

use neue_core::ai::swarm::keep::draft::{Draft, HELD, KEPT, OPEN, REFUSED, UNDONE, WAITING};
use neue_core::ai::swarm::keep::held_over;
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome, Reversal};

fn entry(n: i32, draft: &str, outcome: JournalOutcome) -> JournalEntry {
    JournalEntry::new(n, i64::from(n), "camp-1", draft, outcome)
}

fn draft(id: &str, state: &str) -> Draft {
    Draft { state: state.to_string(), ..Draft::new(id, "playbook:deck-1") }
}

/// It is asked while its last decision holds it, whatever was decided of another, and of no other state of the draft.
#[test]
fn what_is_held_is_asked_until_it_is_decided() {
    use JournalOutcome::{Held, Kept, Undone, Waiting};
    let all = [entry(1, "d1", Held), entry(2, "d2", Kept), entry(3, "d1", Waiting)];
    assert_eq!(held_over::of(&all, &draft("d1", HELD)).map(|e| e.n), Some(1), "a waiting line decides nothing");
    assert_eq!(held_over::of(&all, &draft("d2", HELD)), None);
    assert_eq!(held_over::of(&all, &draft("d3", HELD)), None, "nothing was decided of it");
    for state in [OPEN, WAITING, KEPT, UNDONE, REFUSED] {
        assert_eq!(held_over::of(&all, &draft("d1", state)), None, "{state}");
    }
    for outcome in [Kept, Undone, JournalOutcome::Refused] {
        let all = [entry(1, "d1", Held), entry(4, "d1", outcome)];
        assert_eq!(held_over::of(&all, &draft("d1", HELD)), None, "{outcome:?}");
    }
    // Held again, it is asked by the newer decision.
    let all = [entry(1, "d1", Held), entry(4, "d1", Undone), entry(7, "d1", Held)];
    assert_eq!(held_over::of(&all, &draft("d1", HELD)).map(|e| e.n), Some(7));
}

/// The person agreeing that it was right to hold it is no answer: it is asked still.
#[test]
fn a_look_at_it_is_no_answer() {
    let held = entry(1, "d1", JournalOutcome::Held);
    let agreed = keep_journal::agreement(std::slice::from_ref(&held), &held, "desk", 9, false);
    let all = [held.clone(), agreed];
    assert_eq!(held_over::of(&all, &draft("d1", HELD)).map(|e| e.n), Some(1));
    let undone = keep_journal::reversal(&all, &held, JournalOutcome::Undone, 10, Reversal::default());
    assert_eq!(held_over::of(&[all.as_slice(), &[undone]].concat(), &draft("d1", HELD)), None);
}
