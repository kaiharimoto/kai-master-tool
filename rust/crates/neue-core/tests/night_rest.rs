//! When a night's games are played (`duel/matches/series/night_rest.rs`): beside light work, and never beside something heavy.

use neue_core::duel::matches::series::night_rest::{self, Load, Rest};

fn load(others: f64, cores: i32) -> Load {
    Load { others, cores }
}

#[test]
fn heavy_is_two_processors_or_a_third_of_a_small_computer() {
    assert!(!load(1.9, 16).heavy() && load(2.0, 16).heavy());
    assert!(!load(1.3, 4).heavy() && load(1.4, 4).heavy());
    assert!(!load(0.0, 0).heavy(), "one that says nothing of itself is not at work");
}

/// A program that starts, or a page that loads, stops nothing; a game does within a quarter of a minute, and the run comes back
/// only once it has been quiet for some three minutes.
#[test]
fn it_waits_while_something_heavy_runs_and_no_shorter() {
    let (quiet, game) = (load(0.4, 16), load(5.0, 16));
    let mut rest = Rest::default();
    for look in [quiet, game, game, quiet, game, game, quiet] {
        assert!(!rest.looks(look), "a short burst");
    }
    assert_eq!([game, game, game].map(|l| rest.looks(l)), [false, false, true]);
    let quiet_for = |rest: &mut Rest, looks: usize| (0..looks).map(|_| rest.looks(quiet)).collect::<Vec<_>>();
    assert!(quiet_for(&mut rest, 20).iter().all(|waits| *waits));
    assert!(rest.looks(game), "a loading screen is not the end of a game");
    assert!(quiet_for(&mut rest, 35).iter().all(|waits| *waits));
    assert!(!rest.looks(quiet) && !rest.waits());
    assert_eq!((36 * night_rest::LOOK_MS, night_rest::IDLE_MS), (180_000, 600_000));
}

/// A computer that does not say what it is at is left alone, and one that did not say once is no matter.
#[test]
fn what_cannot_be_read_is_taken_for_heavy() {
    let mut rest = Rest::default();
    assert_eq!([rest.unread(), rest.looks(load(0.1, 8)), rest.unread(), rest.unread()], [false; 4]);
    assert!(rest.unread());
}
