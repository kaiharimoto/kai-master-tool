//! The amount a day at which a campaign stops (IMPROVEMENTS 122).

use neue_core::ai::swarm::campaign::RUNNING;
use neue_core::ai::swarm::campaign_log;
use neue_core::ai::swarm::day_stop::{self, DayStop};
use neue_core::ai::swarm::swarm_paths;
use neue_core::ai::usage::dollars;

#[test]
fn what_is_typed_is_an_amount_or_says_why_not() {
    assert_eq!(day_stop::typed("  "), Ok(None));
    assert_eq!(day_stop::typed("$20"), Ok(Some(DayStop { cents: 2_000 })));
    assert_eq!(day_stop::typed("2,50"), Ok(Some(DayStop { cents: 250 })));
    assert_eq!(day_stop::typed("twenty"), Err(dollars::UNCLEAR));
    assert_eq!(day_stop::typed("99999999999"), Err(dollars::TOO_MUCH));
    assert!(day_stop::typed("0").is_err(), "nothing is no amount to work with");
}

#[test]
fn a_file_that_says_no_amount_is_never_taken_for_none() {
    assert_eq!(day_stop::read(None), Ok(None));
    let stop = DayStop { cents: 1_250 };
    assert_eq!(day_stop::read(Some(&day_stop::write(&stop).expect("written"))), Ok(Some(stop)));
    assert_eq!(day_stop::read(Some(r#"{"cents":5,"later":true}"#)), Ok(Some(DayStop { cents: 5 })), "a newer app's");
    for broken in ["", "{", "{}", r#"{"cents":0}"#, r#"{"cents":-5}"#, r#"{"cents":1000000000}"#, r#"{"cents":"x"}"#] {
        assert_eq!(day_stop::read(Some(broken)), Err(day_stop::UNREADABLE), "{broken}");
    }
}

#[test]
fn it_is_reached_at_the_amount_and_not_a_cent_before() {
    let stop = DayStop { cents: 30 };
    assert!(!stop.is_reached(0.0) && !stop.is_reached(0.29) && !stop.is_reached(0.2999));
    assert!(stop.is_reached(0.3) && stop.is_reached(0.1 + 0.2) && stop.is_reached([0.1; 3].iter().sum()));
    assert!(stop.is_reached(5.0));
}

#[test]
fn its_words_say_the_amount_and_whether_it_was_reached() {
    assert_eq!(
        (DayStop { cents: 5 }.amount(), DayStop { cents: 2_000 }.amount()),
        ("$0.05".to_string(), "$20".to_string())
    );
    assert_eq!(DayStop { cents: 2_000 }.words(false, false), "Stops for the day at $20");
    let words = DayStop { cents: 125_050 }.words(true, false);
    let paused = DayStop { cents: 125_050 }.words(true, true);
    assert_eq!(paused, "Stopped for today at $1,250.50");
    assert_eq!(words, "Stopped for today at $1,250.50: it goes on by itself tomorrow");
    let day = |at: i64| at / 10;
    let line = |at| campaign_log::entry(1, at, day_stop::SAID, &words);
    let said = |log: &[_], words: &str, now: i64| day_stop::is_said(log, words, &|at| day(at) == day(now));
    assert!(said(&[line(12)], &words, 19) && !said(&[line(12)], &words, 20), "once a day");
    assert!(said(&[line(12)], &format!("{paused}."), 19), "and not again for being paused");
    assert!(!said(&[line(12)], "Stopped for today at $1,250", 19));
    assert!(!said(&[line(12)], "another amount", 19) && !said(&[], &words, 19));
}

/// It is the campaign's own on this desk, goes into a backup with its record, and changes no campaign's state.
#[test]
fn it_is_kept_with_the_campaigns_record() {
    assert_eq!(day_stop::path("c1"), format!("swarm/c1/{}", day_stop::FILE));
    assert!(swarm_paths::backed_up(&day_stop::path("c1")) && !swarm_paths::backed_up("swarm/c1/drafts/day-stop.json"));
    let view = campaign_log::fold(&[campaign_log::entry(1, 1, day_stop::SAID, "x")], &|_| "a day".into());
    assert_eq!(view.state, RUNNING);
}
