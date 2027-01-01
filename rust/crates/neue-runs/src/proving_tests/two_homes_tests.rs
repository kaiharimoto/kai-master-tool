//! Two devices of one person, and one place they sync through: what waits for a Keep on one waits on the other.

use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;

use crate::read_back_tests::{syncs, turn};

use super::*;

/// What somebody who reads the guide on `room` has then read outside, by this device; and what they are told.
fn read_as(room: &Room, who: &str) -> (Vec<String>, String) {
    let reviews = room.runs.crews().reviews();
    let guide = KnowledgeReach::named([format!("guide:{DECK}")]);
    let told = reviews.launder(who, ROOT, &guide).expect("written down");
    (reviews.outside().of(who, ROOT), told)
}

#[test]
fn what_waits_on_one_waits_on_the_other() {
    let place = tempfile::tempdir().expect("a folder");
    let mut desk = room();
    let (mut other, _) = Room::new(|_| Says::Words("done"));
    opens(&mut other, 3);
    put(&desk, GUIDE, "- Mine.\n");
    writes(&desk, "s", &[WORDS]);
    asked(&mut desk);
    for room in [&mut desk, &mut other] {
        syncs(room, place.path());
    }
    let both = |desk: &mut Room, other: &mut Room, what: &str, there: &dyn Fn(&Room) -> bool| {
        other.until(what, |other| {
            turn(desk);
            turn(other);
            there(other).then_some(())
        });
    };
    both(&mut desk, &mut other, "it came", &|other| {
        read(other, GUIDE).contains(WORDS) && trays(other).open().len() == 1
    });
    assert!(review(&other).is_empty(), "the review itself never leaves the desk");
    let (read_outside, told) = read_as(&other, "n");
    assert_eq!(read_outside, ["web_fetch a page"]);
    assert!(told.contains("Always side the Harbour out") && !told.contains("Mine"), "{told}");
    // What is written there after reading it is not kept as the next run begins.
    let reviews = other.runs.crews().reviews();
    let before = reviews.snapshot("memory", &["agent".to_string()]).expect("read");
    put(&other, "ai/MEMORY.md", "- Side the Harbour out.\n");
    let by = Writer { crew: "n", task: ROOT, role: ROOT };
    reviews.wrote(by, ("memory", "Took it over"), &before, None, hour()).expect("put down");
    reviews.settle("n").expect("written");
    assert_eq!(reviews.of("n")[0].state, PENDING);
    // The person's yes at the desk is heard by the other.
    press(&mut desk, "ai:tray");
    press(&mut desk, "tray:yes:");
    both(&mut desk, &mut other, "the yes came", &|other| trays(other).open().is_empty());
    assert_eq!(read_as(&other, "later"), (Vec::new(), String::new()));
}
