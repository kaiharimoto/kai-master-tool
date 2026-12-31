//! An entry of a playbook that was proven after it was written, taken back (B1448); `neue-ai/tests/crew_reviews.rs` plays the review's own order of it.

use neue_core::ai::crew::crew_review::{self, CrewWrite, KEPT};
use neue_core::ai::crew::crew_undo;
use neue_core::ai::crew::proven_alone;
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::kotlinx;

fn book(entries: &str) -> Playbook {
    playbook::read(Some(&format!(r#"{{"deckId":"d","entries":[{entries}]}}"#)), "d").expect("a playbook")
}

fn write(n: i32, before: &Playbook, after: &Playbook) -> CrewWrite {
    let of = r#""task":"t","role":"worker","tool":"x","resource":"playbook:d","words":"","at":1,"path":"playbooks/d.json","kind":"playbook""#;
    let base: CrewWrite = kotlinx::constant(&format!(r#"{{"n":{n},{of}}}"#));
    crew_review::playbook(&base, Some(before), Some(after)).expect("read").expect("it changed")
}

#[test]
fn a_check_goes_with_the_entry_it_proved() {
    let (none, plain) = (book(""), book(r#"{"id":"a","kind":"LINE","title":"The lantern first"}"#));
    let proven = |more: &str| {
        let check = r#""check":{"tool":"playbook_check","at":2}"#;
        let entry =
            format!(r#"{{"id":"a","kind":"LINE","title":"The lantern first","confidence":"VERIFIED",{check}{more}}}"#);
        book(&entry)
    };
    let all = [write(1, &none, &plain), write(2, &plain, &proven(""))];
    assert_eq!(crew_undo::playbook(&all, &all[0], &proven("")), Ok((none.clone(), vec![2])));
    // One that the app kept by itself too, and none that the person kept.
    for (why, along) in [(proven_alone::PROVED, vec![2]), ("", vec![])] {
        let mut kept = all.clone();
        (kept[1].state, kept[1].why) = (KEPT.to_string(), why.to_string());
        assert_eq!(crew_undo::playbook(&kept, &kept[0], &proven("")), Ok((none.clone(), along)), "{why:?}");
    }
    assert_eq!(
        crew_undo::playbook(&all[..1], &all[0], &proven("")),
        Ok((none, Vec::new())),
        "a check on no record too"
    );
    assert_eq!(crew_undo::playbook(&all, &all[1], &proven("")), Ok((plain, Vec::new())), "the check alone");
    let theirs = proven(r#","body":"The person's""#);
    assert!(crew_undo::playbook(&all, &all[0], &theirs).is_err_and(|why| why.contains("changed since this write")));
}
