//! `prep/still_asks.rs`, held to the line `prep/policy.rs` draws, which the lane `prep-day` holds to Kotlin's.

use neue_core::prep::policy::{Swiss, cut_record, swiss};
use neue_core::prep::still_asks;

fn asks(rounds: i32, top_cut: i32, players: i32, won: i32, not_won: i32) -> Option<String> {
    still_asks::of(Swiss { rounds, top_cut, ..swiss(2, players) }, players, won, not_won)
}

/// Where `cut_record` draws its line, one round after another.
#[test]
fn a_record_asks_what_the_line_it_is_held_to_leaves() {
    // 64 players over 7 rounds: 6-1 or better fits in the eight, and some 5-2s.
    assert_eq!(
        cut_record(Swiss { rounds: 7, top_cut: 8, ..swiss(2, 64) }, 64),
        "6-1 or better makes Top 8; some 5-2s make it on tie-breakers"
    );
    let of = |won, not_won| asks(7, 8, 64, won, not_won);
    let said = |words: &str| Some(words.to_string());
    assert_eq!(of(0, 0), None, "nothing is played");
    assert_eq!(of(1, 0), said("Win 5 of the 6 left for Top 8"));
    assert_eq!(of(0, 1), said("Win all 6 left for Top 8"));
    assert_eq!(of(4, 2), said("Win the last round, and tie-breakers decide Top 8"));
    assert_eq!(of(3, 2), said("Win both rounds left, and tie-breakers decide Top 8"));
    assert_eq!(of(5, 1), said("Win the last round for Top 8"));
    assert_eq!(of(6, 0), said("This record should make Top 8"));
    assert_eq!(of(6, 1), said("This record should make Top 8"));
    assert_eq!(of(5, 2), said("Tie-breakers decide whether this record makes Top 8"));
    assert_eq!(of(2, 3), said("Play on, though this record will probably miss Top 8"));
    assert_eq!(of(6, 2), None, "a round of the cut is no round of the Swiss");
}

#[test]
fn where_the_line_says_nothing_neither_does_this() {
    assert_eq!(asks(5, 0, 20, 1, 1), None, "no cut");
    assert_eq!(asks(4, 8, 8, 1, 1), None, "everyone makes it");
}

/// Every record of every size: what is asked is never more than what is left, and winning it always ends well.
#[test]
fn what_is_asked_can_be_won_and_is_enough() {
    for players in (9..400).step_by(7) {
        let s = swiss(2, players);
        for won in 0..=s.rounds {
            for not_won in 0..=(s.rounds - won) {
                let Some(asks) = still_asks::of(s, players, won, not_won) else { continue };
                let left = s.rounds - won - not_won;
                let needs = if asks.starts_with("Win all") {
                    left
                } else if asks.starts_with("Win both") {
                    2
                } else if asks.starts_with("Win the last") {
                    1
                } else if let Some(rest) = asks.strip_prefix("Win ") {
                    rest.split(' ').next().and_then(|n| n.parse().ok()).expect("a number")
                } else {
                    0
                };
                assert!(needs <= left && needs >= 0, "{players}: {won}-{not_won}: {asks}");
                if needs > 0 {
                    let after = still_asks::of(s, players, won + needs, not_won + left - needs).expect("an end");
                    assert!(!after.contains("miss"), "{players}: {won}-{not_won}: {asks}, then {after}");
                }
            }
        }
    }
}
