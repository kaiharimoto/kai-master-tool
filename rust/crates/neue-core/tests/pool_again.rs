//! How often an empty card pool is asked for again (B1748), over a day of each kind of network.

use neue_core::data::pool_again::{self, PoolAgain};

const DAY: i64 = 24 * 60 * pool_again::MINUTE;

/// A day in which each try takes `takes` and is `answered` or not, the window looked at every `looks`: how many tries were made.
fn a_day(takes: i64, answered: bool, looks: Option<i64>) -> usize {
    let (mut again, mut now, mut tries) = (PoolAgain::default(), 0, 0);
    // The one the app opens with.
    while now < DAY {
        tries += 1;
        now += takes;
        again.missed(now, answered);
        if let Some(every) = looks {
            now = (now / every + 1) * every;
            again.looked_at(now);
        }
        now = now.max(again.due().expect("it goes on"));
    }
    tries
}

/// Nobody is asked anything while there is no network: a minute after each. And however often the window is looked at, never more than one
/// in five seconds.
#[test]
fn with_no_network_it_is_tried_once_a_minute() {
    assert_eq!(a_day(0, false, None), 24 * 60);
    assert_eq!(a_day(30_000, false, None), 16 * 60, "a minute after the end of one that took half a minute");
    let most = usize::try_from(DAY / pool_again::LEAST).expect("few");
    assert!(a_day(0, false, Some(1)) <= most, "{}", a_day(0, false, Some(1)));
}

/// A server that answers, and whose cards do not come whole, is asked some thirty times in a day, and looking at the window asks no more.
#[test]
fn a_server_that_answers_is_left_alone_for_longer_each_time() {
    let tries = a_day(5 * pool_again::MINUTE, true, None);
    assert!((24..30).contains(&tries), "{tries}");
    assert_eq!(a_day(5 * pool_again::MINUTE, true, Some(7_000)), tries);
    let mut again = PoolAgain::default();
    let waits = (0..8).map(|_| {
        again.missed(0, true);
        again.due().expect("a time") / pool_again::MINUTE
    });
    assert_eq!(waits.collect::<Vec<_>>(), [1, 2, 4, 8, 16, 32, 60, 60]);
    assert_eq!(again.due(), Some(pool_again::LONGEST));
    // The network went, and comes back to the same: from the beginning.
    again.missed(0, false);
    assert_eq!(again.due(), Some(pool_again::MINUTE));
    again.missed(0, true);
    assert_eq!(again.due(), Some(pool_again::MINUTE));
}

#[test]
fn a_window_looked_at_again_asks_at_once() {
    let mut again = PoolAgain::default();
    again.looked_at(1);
    assert_eq!(again.due(), None, "nothing failed");
    again.missed(10_000, false);
    assert_eq!(again.due(), Some(10_000 + pool_again::MINUTE));
    again.looked_at(30_000);
    assert_eq!(again.due(), Some(30_000));
    again.missed(40_000, false);
    again.looked_at(40_100);
    assert_eq!(again.due(), Some(40_000 + pool_again::LEAST), "a moment after the last");
    again.looked_at(40_000 + 2 * pool_again::MINUTE);
    assert_eq!(again.due(), Some(40_000 + pool_again::LEAST), "due already");
}
