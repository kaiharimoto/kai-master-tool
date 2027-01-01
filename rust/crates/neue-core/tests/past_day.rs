//! The day a deck is checked for, once it has gone by (B1870).

use neue_core::deck::past_day::{self, ChosenDay};

const DAY: &str = "2026-10-17";

fn over(today: &str, chosen: Option<&ChosenDay>, events: &[&str]) -> bool {
    past_day::is_over(DAY, today, chosen, events.iter().map(ToString::to_string))
}

#[test]
fn a_day_that_was_still_to_come_is_over_the_day_after() {
    for on in ["2026-10-01", DAY] {
        let chosen = Some(&ChosenDay::new(DAY, on));
        assert!(!over(DAY, chosen, &[DAY]) && over("2026-10-18", chosen, &[]) && over("2027-01-01", chosen, &[]));
    }
}

#[test]
fn a_past_day_chosen_by_hand_stays_and_one_nobody_knows_of_goes_by_the_events() {
    assert!(!over("2027-01-01", Some(&ChosenDay::new(DAY, "2026-12-20")), &[DAY]));
    assert!(over("2027-01-01", None, &["2026-11-02", DAY]) && !over("2027-01-01", None, &["2026-11-02"]));
    // What was chosen before it says nothing of this one.
    let other = Some(&ChosenDay::new("2026-09-01", "2026-12-20"));
    assert!(over("2027-01-01", other, &[DAY]));
    let chosen = ChosenDay::new("", DAY);
    for (day, today) in [("", "2027-01-01"), ("soon", "2027-01-01"), (DAY, "")] {
        assert!(!past_day::is_over(day, today, Some(&chosen), std::iter::once(day.to_string())));
    }
}

#[test]
fn it_is_kept_in_a_line_and_said_in_words() {
    let known = ChosenDay { said: true, ..ChosenDay::new(DAY, "2026-09-30") };
    let unknown = ChosenDay::new(DAY, "");
    for chosen in [known, unknown] {
        assert_eq!(ChosenDay::read(&chosen.write()), Some(chosen));
    }
    for broken in ["", "2026-10-17", "never 2026-10-01 1", "\u{0}"] {
        assert_eq!(ChosenDay::read(broken), None, "{broken:?}");
    }
    assert_eq!(past_day::words(DAY), "17 October is past, so decks are checked against today's list again.");
    assert_eq!(past_day::words("2026-13-01"), "2026-13-01 is past, so decks are checked against today's list again.");
}
