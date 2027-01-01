//! A crash that keeps coming back, counted off its journal (`crash::crash_again`, improvements 24 and 27).

use neue_core::crash::crash_again::{self, Again};
use neue_core::crash::crash_entry::{CAUGHT, CrashEntry, GUARD};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

fn crash(id: &str, at: i64) -> CrashEntry {
    CrashEntry { kind: CAUGHT.into(), id: id.into(), at, session: format!("run {at}"), ..CrashEntry::default() }
}

/// Who is told, as each of `entries` is the last one there is.
fn told(entries: &[CrashEntry]) -> Vec<Option<usize>> {
    let after = |n: usize| crash_again::again(&entries[..=n], &entries[n].session).map(|again| again.times);
    (0..entries.len()).map(after).collect()
}

#[test]
fn how_often_a_crash_came_is_said_from_three_on() {
    let every = |n: i64, gap: i64| crash_again::pattern(&(0..n).map(|i| i * gap).collect::<Vec<_>>());
    assert_eq!(every(2, HOUR), None);
    assert_eq!(every(17, 161 * 60_000).as_deref(), Some("17 in 42 h, about every 2 h 41 m"));
    assert_eq!(every(3, 60_000).as_deref(), Some("3 in 2 m, about every 1 m"));
    assert_eq!(every(3, 5 * DAY).as_deref(), Some("3 in 10 days, about every 5 days"));
    assert_eq!(crash_again::pattern(&[HOUR, 0, 3 * HOUR]).as_deref(), Some("3 in 3 h, about every 1 h 30 m"));
}

#[test]
fn the_third_in_a_day_is_told_of_and_then_none_of_its_kind_for_a_day() {
    let every_two_and_a_half: Vec<CrashEntry> = (0..14).map(|n| crash("a", n * 5 * HOUR / 2)).collect();
    let mut want = vec![None; 14];
    want[2] = Some(3);
    // Twenty-five hours after the third: ten within the last day.
    want[12] = Some(10);
    assert_eq!(told(&every_two_and_a_half), want);
    // Once a day is no such crash.
    assert_eq!(told(&(0..5).map(|n| crash("a", n * DAY)).collect::<Vec<_>>()), [None; 5]);
}

#[test]
fn two_of_one_moment_are_told_of_in_whatever_order_they_are_read() {
    let run = |n: i64, at| CrashEntry { session: format!("run {n}"), ..crash("a", at) };
    let (one, two, three) = (run(1, 0), run(2, 1), run(3, 1));
    for all in [[one.clone(), two.clone(), three.clone()], [three, one, two]] {
        assert_eq!(crash_again::again(&all, "run 3"), Some(Again { times: 3, since: 0 }));
        assert_eq!(crash_again::again(&all, "run 1"), None, "two came after it");
    }
}

#[test]
fn it_is_the_crash_of_the_run_before_and_of_one_kind() {
    let mut all: Vec<CrashEntry> = [0, 1, 2].map(|n| crash("a", n * HOUR)).to_vec();
    assert_eq!(crash_again::again(&all, "run 7200000"), Some(Again { times: 3, since: 0 }));
    assert_eq!(crash_again::again(&all, "a later run, which was closed"), None);
    all.push(crash("b", 3 * HOUR));
    assert_eq!(crash_again::again(&all, "run 10800000"), None, "another kind");
    all.push(CrashEntry { kind: GUARD.into(), ..crash("a", 4 * HOUR) });
    assert_eq!(crash_again::again(&all, "run 14400000"), None, "the guard's note is no crash");
    assert_eq!(crash_again::again(&[], "run 0"), None);
}

#[test]
fn the_entries_of_a_crash_stand_side_by_side() {
    // Every stamp here is the hour in its place.
    let began = |_: &CrashEntry, stamp: &str| stamp.get(11..13)?.parse::<i64>().ok().map(|h| h * HOUR);
    let at = |hour: i64, log: &[&str]| CrashEntry {
        version: "1.2.18".into(),
        session: "2026-12-07 02:00:00".into(),
        log: log.iter().map(ToString::to_string).collect(),
        ..crash("a", hour * HOUR)
    };
    let told = [
        "2026-12-07 04:00:00  memory the computer 900 MB free of 32000 \u{b7} process private 9000 MB, working set 700 MB \u{b7} 40 frames in the last minute, software \u{b7} page: Duel",
        "2026-12-07 05:00:00  something else",
    ];
    let (whole, bare) = (at(9, &told), CrashEntry { running: vec!["a night".into()], ..at(8, &[]) });
    let rows = crash_again::side_by_side(&[&whole, &bare], began, |at| format!("h{}", at / HOUR));
    assert_eq!(
        rows,
        "- h9 \u{b7} v1.2.18 \u{b7} up 3 h \u{b7} private 9000 MB, working set 700 MB \u{b7} page Duel\n- h8 \u{b7} v1.2.18 \u{b7} up 6 h \u{b7} memory not said \u{b7} page ? \u{b7} ran: a night\n"
    );
    let many = vec![&bare; crash_again::ROWS + 2];
    assert!(crash_again::side_by_side(&many, began, |_| String::new()).ends_with("(and 2 older)\n"));
}
