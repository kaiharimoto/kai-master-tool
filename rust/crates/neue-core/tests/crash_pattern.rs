//! A crash that keeps coming back, told once a day (`docs/improve/a-crash-that-repeats.md`).

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_pattern::{self, Pattern};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// Some day at midnight.
const T: i64 = 20_000 * DAY;

/// A stamp of these tests: the minutes since [`T`], in nineteen characters.
fn stamp(at: i64) -> String {
    format!("{:019}", (at - T) / MINUTE)
}

fn began(stamp: &str) -> Option<i64> {
    Some(T + stamp.parse::<i64>().ok()? * MINUTE)
}

/// A run that started at `from` and wrote its log until `to`, written down at `at`.
fn ended(kind: &str, id: &str, from: i64, to: i64, at: i64) -> CrashEntry {
    CrashEntry {
        kind: kind.into(),
        at,
        version: "1.2.18".into(),
        session: stamp(from),
        id: id.into(),
        log: vec![format!("{}  started", stamp(from)), format!("{}  drawing", stamp(to)), "a line of its own".into()],
        ..CrashEntry::default()
    }
}

/// Seventeen ends, each two hours and a half after its start, the next start at once.
fn seventeen() -> Vec<CrashEntry> {
    let start = |i: i64| T + i * 150 * MINUTE;
    (0..17).map(|i| ended("unclean", "c51f", start(i), start(i + 1), start(i + 1))).collect()
}

fn read(entries: &[CrashEntry]) -> Vec<Pattern> {
    crash_pattern::patterns(entries, began)
}

fn is_due(entries: &[CrashEntry], told: &[(String, i64)], now: i64) -> bool {
    crash_pattern::due(&read(entries), told, "1.2.18", now).is_some()
}

#[test]
fn seventeen_ends_in_two_days_are_said_with_how_often() {
    let all = read(&seventeen());
    let [pattern] = all.as_slice() else { panic!("one pattern: {all:?}") };
    assert_eq!(pattern.often(), "17 times in 43 h, about every 2 h 30 min");
    let words = pattern.words();
    assert!(words.starts_with("Neue has ended without closing 17 times in 43 h"), "{words}");
    assert!(!words.contains("crash") && words.contains("switch the computer off"), "{words}");
    assert!(is_due(&seventeen(), &[], T + 43 * HOUR));
}

#[test]
fn the_third_end_within_a_day_is_told_and_no_sooner() {
    let one = |at: i64| ended("caught", "a", at - MINUTE, at, at);
    let two = [one(T), one(T + 10 * HOUR)];
    assert!(!is_due(&two, &[], T + 10 * HOUR));
    let three = [one(T), one(T + 10 * HOUR), one(T + 20 * HOUR)];
    assert!(is_due(&three, &[], T + 20 * HOUR));
    assert_eq!((three.len(), crash_pattern::WITHIN), (crash_pattern::RUNS, DAY));
    let slow = [one(T), one(T + 12 * HOUR), one(T + 25 * HOUR)];
    assert!(!is_due(&slow, &[], T + 25 * HOUR));
    // Three once, long over.
    assert!(!is_due(&three, &[], T + 9 * DAY));
    // Three that are not alike.
    let mixed = [one(T), one(T + HOUR), ended("caught", "b", T + HOUR, T + 2 * HOUR, T + 2 * HOUR)];
    assert!(!is_due(&mixed, &[], T + 2 * HOUR));
}

#[test]
fn a_pattern_told_is_quiet_for_a_day_and_another_is_not() {
    let now = T + 43 * HOUR;
    let told = |id: &str, at: i64| [(id.to_string(), at)];
    assert!(!is_due(&seventeen(), &told("c51f", now), now));
    assert!(!is_due(&seventeen(), &told("c51f", now - DAY + 1), now));
    assert!(is_due(&seventeen(), &told("c51f", now - DAY), now));
    assert!(is_due(&seventeen(), &told("another", now), now));
    // Told by a clock that was ahead: it must not keep quiet until then.
    assert!(is_due(&seventeen(), &told("c51f", now + 300 * DAY), now));
}

#[test]
fn a_crash_of_the_version_before_is_not_told_by_the_one_that_may_mend_it() {
    let now = T + 43 * HOUR;
    let due = |entries: &[CrashEntry], version: &str| crash_pattern::due(&read(entries), &[], version, now).is_some();
    let mut all = seventeen();
    assert!(due(&all, "1.2.18"));
    assert!(!due(&all, "1.2.19"));
    // It was not mended: the first end of the new version says so at once.
    all.push(CrashEntry { version: "1.2.19".into(), ..ended("unclean", "c51f", now - HOUR, now, now) });
    assert!(due(&all, "1.2.19"));
}

#[test]
fn one_launch_with_two_entries_is_one_run_by_the_one_that_says_more() {
    let both = |i: i64, id: &str| {
        let (from, to) = (T + i * HOUR, T + i * HOUR + 30 * MINUTE);
        [ended("unclean", "end", from, to, to), ended("native", id, from, to, to + 1)]
    };
    let two: Vec<CrashEntry> = (0..2).flat_map(|i| both(i, "frame")).collect();
    let all = read(&two);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((all[0].id(), all[0].stretch().len()), ("frame", 2));
    assert!(!is_due(&two, &[], T + 2 * HOUR), "four entries, two runs");
    let mut backwards = two;
    backwards.reverse();
    assert_eq!(read(&backwards), all, "whichever is read first");
    assert_eq!(all[0].newest().entry.kind, "native");
}

#[test]
fn entries_that_name_no_launch_are_each_a_run() {
    let lost = |at: i64| CrashEntry { session: String::new(), ..ended("native", "n", at, at, at) };
    let three = [lost(T), lost(T + HOUR), lost(T + 2 * HOUR)];
    assert!(is_due(&three, &[], T + 2 * HOUR));
    let words = read(&three)[0].words();
    assert_eq!(
        words,
        "Neue has crashed the same way 3 times. To have it looked at, press Report an issue in Settings and give it this number alone, since that page is public: n."
    );
}

#[test]
fn the_memory_guard_s_notes_are_no_crash() {
    let guard: Vec<CrashEntry> = (0..9).map(|i| ended("guard", "g", T + i, T + i, T + i * HOUR)).collect();
    assert!(read(&guard).is_empty());
}

#[test]
fn an_old_run_of_the_same_crash_is_not_in_the_count_and_is_in_the_table() {
    let mut all = seventeen();
    all.push(ended("unclean", "c51f", T - 30 * DAY, T - 30 * DAY + 5 * MINUTE, T - 30 * DAY + HOUR));
    let read = read(&all);
    assert!(read[0].often().starts_with("17 times"), "{}", read[0].often());
    let table = read[0].table();
    assert_eq!(table.len(), 18);
    assert!(table[0].starts_with(&stamp(T + 16 * 150 * MINUTE)) && table[0].contains("ran 2 h 30 min"), "{}", table[0]);
    assert!(table[17].contains("ran 5 min"), "{}", table[17]);
}

#[test]
fn a_night_with_the_app_closed_does_not_change_how_often() {
    let starts = [0, 2, 4, 6, 20, 22, 24].map(|h| T + h * HOUR);
    let all: Vec<CrashEntry> = starts.iter().map(|s| ended("caught", "a", *s, s + HOUR, s + HOUR)).collect();
    assert_eq!(read(&all)[0].often(), "7 times in 25 h, about every 2 h");
}

#[test]
fn the_table_says_what_is_not_known() {
    let bare =
        CrashEntry { kind: "native".into(), at: T, version: "1.2.18".into(), id: "n".into(), ..CrashEntry::default() };
    let known = CrashEntry {
        page: "Builder".into(),
        running: vec!["a crew".into(), "a study".into()],
        ..ended("caught", "n", T + HOUR, T + 2 * HOUR, T + 2 * HOUR)
    };
    let said = read(&[bare, known])[0].table();
    assert_eq!(said[0], format!("{} · ran 1 h · v1.2.18 · Builder · a crew; a study", stamp(T + HOUR)));
    assert_eq!(said[1], "start unknown · ran for an unknown time · v1.2.18 · page unknown · nothing noted");
}

#[test]
fn only_the_runs_since_the_last_day_apart_are_counted() {
    let one = |at: i64| ended("caught", "a", at - MINUTE, at, at);
    // Two breaks: the count goes back to the last of them, not the first.
    let all = [0, 5 * DAY, 10 * DAY, 10 * DAY + HOUR, 10 * DAY + 2 * HOUR].map(|t| one(T + t));
    assert_eq!(read(&all)[0].often(), "3 times in 2 h, about every 1 h");
}

#[test]
fn entries_dated_far_ahead_are_not_of_today() {
    let ahead = (1..=3).map(|i| ended("caught", "a", T + 30 * DAY, T + 30 * DAY, T + 30 * DAY + i * HOUR));
    let ahead: Vec<CrashEntry> =
        ahead.enumerate().map(|(i, e)| CrashEntry { session: format!("lost {i}"), ..e }).collect();
    assert!(!is_due(&ahead, &[], T));
    assert!(is_due(&ahead, &[], T + 30 * DAY));
}

#[test]
fn how_often_is_the_middle_gap_and_not_the_shortest() {
    let starts = [0, 1, 5, 10, 16].map(|h| T + h * HOUR);
    let all: Vec<CrashEntry> = starts.iter().map(|s| ended("caught", "a", *s, *s, *s)).collect();
    // Gaps of 1, 4, 5 and 6 hours.
    assert_eq!(read(&all)[0].often(), "5 times in 16 h, about every 5 h");
}

#[test]
fn a_run_whose_times_do_not_read_says_so_and_is_still_counted() {
    let good = |h: i64| ended("caught", "a", T + h * HOUR, T + h * HOUR, T + h * HOUR);
    let backwards = ended("caught", "a", T + 2 * HOUR, T + HOUR, T + 2 * HOUR);
    assert!(read(&[backwards])[0].table()[0].contains("ran for an unknown time"));
    let no_start = CrashEntry { session: "no stamp".into(), ..good(1) };
    assert_eq!(read(&[good(0), no_start, good(2), good(3)])[0].often(), "4 times", "a gap would be two");
}

#[test]
fn of_two_patterns_the_one_seen_last_comes_first() {
    let three = |id: &str, from: i64| (0..3).map(move |i| (id.to_string(), from + i * HOUR)).collect::<Vec<_>>();
    let all: Vec<CrashEntry> = [three("b", T + 5 * HOUR), three("a", T)]
        .concat()
        .into_iter()
        .map(|(id, at)| ended("caught", &id, at, at, at))
        .collect();
    let all = read(&all);
    assert_eq!(all.iter().map(Pattern::id).collect::<Vec<_>>(), ["b", "a"]);
    let told = |id: &str| [(id.to_string(), T + 7 * HOUR)];
    let first = |told: &[(String, i64)]| crash_pattern::due(&all, told, "1.2.18", T + 7 * HOUR).map(Pattern::id);
    assert_eq!((first(&[]), first(&told("b"))), (Some("b"), Some("a")));
}
