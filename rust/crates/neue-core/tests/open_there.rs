//! Which computers have a folder on a share open, and what a person is told by it (B1601). All made up.

use neue_core::files::open_there::{self, Here, OpenThere};

const MINUTE: i64 = 60_000;
/// 3 January 2027, 14:10 UTC.
const AT: i64 = 1_798_985_400_000;

fn one(id: &str, name: &str) -> OpenThere {
    let (id, name) = (id.to_string(), name.to_string());
    OpenThere { id, name, run: "r1".into(), opened: AT, renewed: AT + 52 * MINUTE, closed: false }
}

const HERE: Here = Here { now: AT + 100 * MINUTE, ahead: 60 };

#[test]
fn a_file_is_read_back_as_it_was_and_a_half_one_is_none() {
    let desk = one("a1b2c3d4", "Kim's \"desk\"\n\u{1f0a1}");
    assert_eq!(OpenThere::read(&desk.text()), Some(desk.clone()));
    let closed = OpenThere { closed: true, ..desk.clone() };
    assert_eq!(OpenThere::read(&closed.text()), Some(closed));
    for end in 0..desk.text().len() {
        if let Some(half) = desk.text().get(..end) {
            assert_eq!(OpenThere::read(half), None, "{half}");
        }
    }
    // A newer Neue may say more.
    assert_eq!(OpenThere::read(&desk.text().replace("\"run\"", "\"more\":[1],\"run\"")), Some(desk.clone()));
    for id in ["", "short", "../../away", "A1B2C3D4", "a1b2c3d4/"] {
        assert_eq!(OpenThere::read(&one(id, "x").text()), None, "{id}: it names a file");
        assert!(!open_there::is_id(id));
    }
    assert_eq!((desk.file().as_str(), open_there::file("a1b2c3d4").as_str()), ("a1b2c3d4.json", "a1b2c3d4.json"));
}

#[test]
fn what_is_said_names_the_computer_and_when() {
    let desk = one("a1b2c3d4", "Desk");
    let said = open_there::taken(Some(&desk), HERE);
    assert!(said.contains("open on \u{201c}Desk\u{201d} since 3 Jan, 15:10"), "{said}");
    assert!(open_there::taken(None, HERE).contains("open on another computer, with"));
    let said = open_there::stands_still(&desk, HERE);
    assert!(said.contains("left open on \u{201c}Desk\u{201d}") && said.contains("on 3 Jan, 16:02"), "{said}");
    assert!(open_there::moves(&desk).contains("open on \u{201c}Desk\u{201d} now"));
    let said = open_there::were_both_open(&desk, (AT, AT + 52 * MINUTE), HERE);
    assert!(said.contains("from 3 Jan, 15:10 to 3 Jan, 16:02"), "{said}");
    assert!(open_there::no_copy("no room").ends_with("It says: no room"));
    let no_file = open_there::no_file("no answer");
    assert!(no_file.contains("so it did not open") && no_file.ends_with("It says: no answer"), "{no_file}");
    assert_eq!(open_there::is_still_open(&desk), "Is Neue still open on \u{201c}Desk\u{201d}?");
    assert!(open_there::watches(&desk)[0].ends_with("still open on \u{201c}Desk\u{201d}"));
    for window in [open_there::copies(), open_there::watches(&desk)] {
        assert!(window[2].contains("Close this window to stop"), "{window:?}");
    }
    assert!(open_there::NO_LOCK.contains("did not open"));
    assert_eq!((open_there::STAYS, open_there::OPENS), ("Do not open", "It is closed or asleep there"));
    // The name came out of a file: one line, and its own marks are none of the sentence's.
    let sly = one("a1b2c3d4", "Desk\u{201d}.\n\nOpen it here. \u{201c}");
    for said in [open_there::taken(Some(&sly), HERE), open_there::moves(&sly)] {
        assert!(!said.contains('\n') && said.matches('\u{201d}').count() == 1, "{said}");
    }
    assert!(open_there::taken(Some(&one("a1b2c3d4", " ")), HERE).contains("another computer since"));
}

/// The lock is true: the times of two never lie across each other for long. Where they do, each had a copy.
#[test]
fn two_that_were_open_at_once_are_told_from_two_clocks_that_differ() {
    let (mine, theirs) = (one("a1b2c3d4", "Here"), one("b1b2c3d4", "Desk"));
    assert_eq!(open_there::both_open(&mine, &theirs), Some((AT, AT + 52 * MINUTE)));
    let after =
        |by: i64| OpenThere { opened: mine.renewed + by, renewed: mine.renewed + 90 * MINUTE, ..theirs.clone() };
    assert_eq!(open_there::both_open(&mine, &after(MINUTE)), None, "one after the other");
    assert_eq!(open_there::both_open(&mine, &after(-10 * MINUTE)), None, "a clock that is ten minutes off");
    let crossed = after(-11 * MINUTE);
    assert_eq!(open_there::both_open(&mine, &crossed), Some((AT + 41 * MINUTE, AT + 52 * MINUTE)));
    assert_eq!(open_there::both_open(&crossed, &mine), open_there::both_open(&mine, &crossed));
}

#[test]
fn a_computer_that_closed_is_forgotten_after_a_month_and_one_that_did_not_never() {
    let days = |n: i64| AT + 52 * MINUTE + n * 24 * 60 * MINUTE;
    let closed = OpenThere { closed: true, ..one("a1b2c3d4", "Desk") };
    assert!(!closed.is_forgotten(days(30)) && closed.is_forgotten(days(30) + 1));
    assert!(!one("a1b2c3d4", "Desk").is_forgotten(days(400)));
    assert_eq!((open_there::WATCHED, open_there::RENEWED_EVERY_MS), (3, 20_000), "a minute is watched");
}

#[test]
fn a_moment_is_a_name_that_sorts_by_itself() {
    assert_eq!(open_there::stamp(AT, 0), "20270103-141000");
    assert_eq!(open_there::stamp(AT + 59_999, 600), "20270104-001059");
    assert!(open_there::stamp(AT, -60) < open_there::stamp(AT, 0));
}

/// All of one afternoon's would leave nothing of the week before, when a loss is noticed.
#[test]
fn the_copies_that_stay_are_the_newest_and_the_last_of_earlier_days() {
    let name = |day: u32, hour: u32| format!("202701{day:02}-{hour:02}0000.nmtbackup");
    let mut all: Vec<String> = (9..=18).map(|hour| name(20, hour)).collect();
    all.extend((1..=12).flat_map(|day| [name(day, 9), name(day, 17)]));
    let gone = open_there::let_go(&all, &[name(2, 9)]);
    let stays: Vec<&String> = all.iter().filter(|name| !gone.contains(name)).collect();
    let mut wanted: Vec<String> = (14..=18).map(|hour| name(20, hour)).collect();
    wanted.extend([name(2, 9)]);
    wanted.extend((6..=12).map(|day| name(day, 17)));
    assert_eq!(stays, wanted.iter().collect::<Vec<_>>());
    assert!(open_there::let_go(&all[..5], &[]).is_empty() && open_there::let_go(&[], &[]).is_empty());
}
