//! The clock set back while the app is open, or a journey west (B1306, B1307, B1329): a day's budget is not given twice, nothing waits
//! as long as the clock was set back, and what is kept in a time still to come holds nothing up. Kotlin's `AiSpendDayTest`, `DrillTest`
//! and `CourseStudyTest` hold the same.

use neue_core::ai::chat::Usage;
use neue_core::ai::course::course::Course;
use neue_core::ai::course::human_pace;
use neue_core::ai::lab::lab_budget::{self, Day};
use neue_core::duel::lounge::ai_spend::AiSpend;
use neue_core::kotlinx::constant;
use neue_core::prep::drill;
use neue_core::stored::generated::{DrillStat, LabPrefs};

const DAY: i64 = 86_400_000;
const HOUR: i64 = 3_600_000;

#[test]
fn the_lounges_day_is_not_given_twice() {
    let spent = AiSpend::default().add("2026-12-27", 1_000);
    assert!(spent.spent("2026-12-26", 1_000), "over midnight, back");
    assert_eq!(spent.add("2026-12-26", 5).tokens, 1_005);
    assert!(!spent.spent("2026-12-28", 1_000), "a new day");
    assert!(!spent.spent("2026-12-20", 1_000), "a clock that was a week ahead holds nothing up");
    assert_eq!(AiSpend::default().add("2027-01-01", 9).on("2026-12-31").tokens, 9);
}

#[test]
fn the_labs_day_is_not_given_twice() {
    let prefs = constant::<LabPrefs>(r#"{"allowed":true}"#);
    let usage = Usage { input: prefs.day_tokens, ..Usage::default() };
    let day = lab_budget::add(&Day { date: "2026-12-27".into(), ..Day::default() }, "2026-12-27", &usage, Some(1.0));
    let on = |today| lab_budget::on(&day, today);
    assert!(lab_budget::start_refusal(&prefs, &on("2026-12-26")).is_some());
    assert_eq!((on("2026-12-26").tokens, on("2026-12-28").tokens, on("2026-12-20").tokens), (day.tokens, 0, 0));
}

#[test]
fn a_course_has_no_second_days_pages_and_no_long_wait() {
    let day = DAY * 20_000;
    let mut course = constant::<Course>(r#"{"id":"c","start":"https://course.example/a"}"#);
    for i in 0..i64::from(human_pace::DAILY) {
        course = human_pace::loaded(&course, day + 60_000 + i);
    }
    assert!(human_pace::spent(&course, day - HOUR), "an hour back, over midnight");
    assert_eq!(human_pace::loaded(&course, day - HOUR).loads, human_pace::DAILY + 1);
    assert!(!human_pace::spent(&course, day - 3 * DAY), "a clock that was days ahead holds nothing up");
    assert!(human_pace::spent_on(20_000, human_pace::DAILY, day - HOUR));
    assert!(!human_pace::counts(20_000, 20_001) && !human_pace::spent_on(20_000, human_pace::DAILY - 1, day));
    assert_eq!(human_pace::wait(day, day - DAY, 0.0), human_pace::MIN_GAP_MS);
}

#[test]
fn a_drill_answered_in_a_time_still_to_come_is_due() {
    let now = 1_800_000_000_000;
    let stat = |seen, last_at, box_| DrillStat { seen, correct: seen, last_at, box_ };
    let ahead = stat(3, now + 365 * DAY, 4);
    assert_eq!((drill::due_words(Some(&ahead), now).as_str(), drill::is_due(Some(&ahead), now)), ("due now", true));
    let fresh = stat(1, now - HOUR, 3);
    let stats = [("a".to_string(), ahead), ("b".to_string(), fresh)];
    assert_eq!(drill::next(&["a", "b"], &stats, now), Some("a"));
    let beside = stat(3, now + 60_000, 4);
    assert!(!drill::is_due(Some(&beside), now), "another device's clock, a minute on");
    assert_eq!(drill::due_words(Some(&beside), now), "due in 8 days");
}
