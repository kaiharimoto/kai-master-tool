//! When a simulated match is over, and whose it is.

use neue_core::duel::matches::series::match_series::{self, MOST, SeriesGame, SeriesMatch};
use neue_core::duel::matches::series::series_compare::{self, SeriesRun};

fn games(winners: &[Option<i32>]) -> Vec<SeriesGame> {
    let game = |winner: &Option<i32>| SeriesGame { first: 0, winner: *winner, how: String::new(), turns: 4 };
    winners.iter().map(game).collect()
}

/// B1819: one win beside two draws was a match won. It is won by two wins alone, and goes on past a draw.
#[test]
fn a_match_is_won_by_two_wins_alone() {
    let is = |winners: &[Option<i32>]| {
        let games = games(winners);
        (match_series::over(&games), match_series::winner(&games))
    };
    let (ours, theirs, drawn) = (Some(0), Some(1), None);
    assert_eq!(is(&[ours, drawn, drawn]), (false, None));
    assert_eq!(is(&[ours, drawn, drawn, ours]), (true, ours));
    assert_eq!(is(&[ours, theirs, drawn]), (false, None));
    assert_eq!(is(&[ours, theirs, drawn, theirs]), (true, theirs));
    assert_eq!(is(&[theirs, theirs]), (true, theirs));
    assert_eq!(is(&[drawn; MOST - 1]), (false, None));
    let long: Vec<_> = std::iter::once(ours).chain([drawn; MOST - 1]).collect();
    assert_eq!(is(&long), (true, None), "nobody's");
}

/// The loser goes first; after a draw it is chance's, alike for both versions that play the seed, and not always the same seat.
#[test]
fn after_a_draw_somebody_is_chosen_by_chance_again() {
    assert_eq!(match_series::next_first(&games(&[Some(0)]), 5), 1);
    let drawn = games(&[None]);
    let first: Vec<i32> = (0..40).map(|seed| match_series::next_first(&drawn, seed)).collect();
    assert_eq!(first, (0..40).map(|seed| match_series::next_first(&drawn, seed)).collect::<Vec<_>>());
    let ours = first.iter().filter(|seat| **seat == 0).count();
    assert!((8..=32).contains(&ours), "{ours} of 40");
}

/// One that reached the bound is counted as not won, and that is said.
#[test]
fn a_match_that_is_nobody_s_is_said_to_be() {
    let text = r#"{"id":"r","nameA":"Lantern","nameB":"Lantern again","pairs":1,"complete":true,"pairing":3,
        "opponents":[{"id":"o","name":"Harbour","share":1.0}]}"#;
    let mut run: SeriesRun = series_compare::decode(text).expect("a run");
    let of = |winners: &[Option<i32>]| {
        let games = games(winners);
        SeriesMatch { seed: 1, opener: 0, winner: match_series::winner(&games), games }
    };
    run.opponents[0].a = vec![of(&[None; MOST])];
    run.opponents[0].b = vec![of(&[Some(0), Some(0)])];
    let said = series_compare::words(&run, &series_compare::read(&run), false);
    assert!(said.contains("1 match is nobody's: 7 games were played without two wins"), "{said}");
    run.opponents[0].a = vec![of(&[Some(0), None, Some(0)])];
    assert!(!series_compare::words(&run, &series_compare::read(&run), false).contains("nobody's"));
}
