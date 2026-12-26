//! `prep/weak_spot.rs`: where the person loses most, by the games logged.

use neue_core::prep::test_stats::{Rate, Row};
use neue_core::prep::weak_spot;

fn row(name: &str, first: (i32, i32), second: (i32, i32)) -> Row {
    let rate = |(wins, games)| Rate { wins, games };
    let none = Rate::NONE;
    Row {
        opponent: name.to_lowercase(),
        name: name.to_string(),
        first: rate(first),
        second: rate(second),
        pre_side: none,
        post_side: none,
        all: none,
        avg_minutes: None,
        pre_first: none,
        pre_second: none,
        post_first: none,
        post_second: none,
    }
}

fn said(rows: &[Row], shares: &[(&str, i32)]) -> Option<String> {
    let shares: Vec<_> = shares.iter().map(|(k, s)| ((*k).to_string(), *s)).collect();
    weak_spot::of(rows, &shares).map(|spot| spot.words(&spot.name))
}

/// The week two strangers logged.
#[test]
fn the_turn_lost_twice_is_named() {
    let rows = [row("Heron", (1, 1), (0, 2)), row("Moth", (1, 1), (1, 1)), row("Kiln", (0, 1), (1, 1))];
    let shares = [("heron", 25), ("moth", 15), ("kiln", 10)];
    assert_eq!(said(&rows, &shares).as_deref(), Some("going second against Heron, where you are 0\u{2013}2"));
}

#[test]
fn a_worse_record_against_more_of_the_room_comes_first() {
    let rows = [row("Heron", (1, 4), (2, 2)), row("Moth", (0, 4), (2, 2))];
    let told = |heron, moth| said(&rows, &[("heron", heron), ("moth", moth)]);
    assert_eq!(told(20, 20).as_deref(), Some("going first against Moth, where you are 0\u{2013}4"));
    assert_eq!(told(50, 10).as_deref(), Some("going first against Heron, where you are 1\u{2013}3"));
}

#[test]
fn one_loss_an_even_record_and_a_deck_nobody_brings_say_nothing() {
    assert_eq!(said(&[row("Heron", (0, 1), (1, 2))], &[("heron", 25)]), None);
    assert_eq!(said(&[row("Heron", (0, 5), (0, 5))], &[("moth", 25), ("heron", 0)]), None);
    assert_eq!(said(&[], &[("heron", 25)]), None);
}
