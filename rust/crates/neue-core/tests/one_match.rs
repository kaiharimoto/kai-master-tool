//! A match in the Lounge by its records (B1801, B1802): each says which game it was and the deck that was brought, and those an older app
//! kept, which say neither, are read by their order.

use neue_core::prep::ledger_record::{LOUNGE, Record, RecordSeat};
use neue_core::prep::matchup_ledger;

const HOUR: i64 = 3_600_000;

/// A duel dealt at `created` and ended an hour later, won by `winner`, its first seat dealt `print`.
fn duel(id: &str, created: i64, rolled: bool, winner: Option<i32>, print: &str) -> Record {
    let seat = |name: &str, deck: Option<&str>, player: &str, print: &str| RecordSeat {
        name: name.into(),
        deck_id: deck.map(String::from),
        deck_name: format!("{name}'s"),
        player: player.into(),
        deck_print: Some(print.into()),
        ..RecordSeat::default()
    };
    Record {
        id: id.into(),
        ended: created + HOUR,
        seats: vec![seat("Nia", Some("d"), "person", print), seat("Mira", None, "guest", "theirs")],
        winner,
        kind: Some(LOUNGE.into()),
        created,
        rolled,
        ..Record::default()
    }
}

/// Each game's number and version, by its id.
fn read(records: &[Record]) -> Vec<(String, i32, String)> {
    let games = matchup_ledger::from_records(records, "d").into_iter();
    games.map(|g| (g.id.split(':').nth(1).unwrap_or("").into(), g.game, g.deck_print.unwrap_or_default())).collect()
}

fn line(id: &str, game: i32, print: &str) -> (String, i32, String) {
    (id.into(), game, print.into())
}

#[test]
fn an_older_match_is_read_by_its_order() {
    // Whatever order the files come in.
    let all = [
        duel("c", 4 * HOUR, false, Some(0), "sided again"),
        duel("a", 0, true, Some(0), "brought"),
        duel("b", 2 * HOUR, false, Some(1), "sided"),
        // Another match of the same two: its dice were rolled.
        duel("d", 6 * HOUR, true, Some(1), "another"),
    ];
    let brought = [line("c", 3, "brought"), line("a", 1, "brought"), line("b", 2, "brought"), line("d", 1, "another")];
    assert_eq!(read(&all), brought);
}

#[test]
fn what_is_no_later_game_is_a_first() {
    // Won already, a day too late, dealt before the other ended, and after nothing at all.
    let won = [
        duel("a", 0, true, Some(0), "x"),
        duel("b", 2 * HOUR, false, Some(0), "y"),
        duel("c", 4 * HOUR, false, Some(0), "z"),
    ];
    assert_eq!(read(&won), [line("a", 1, "x"), line("b", 2, "x"), line("c", 1, "z")]);
    let day = 24 * HOUR;
    for (later, game) in [(HOUR, 2), (HOUR + day, 2), (HOUR + day + 1, 1), (HOUR - 1, 1)] {
        let two = [duel("a", 0, true, None, "x"), duel("b", later, false, None, "y")];
        assert_eq!(read(&two)[1].1, game, "{later}");
    }
    assert_eq!(read(&[duel("a", 0, false, None, "x")]), [line("a", 1, "x")]);
    // Another's duel between is none of theirs, and another deck is another match.
    let mut other = duel("b", 2 * HOUR, false, Some(1), "y");
    other.seats[1].name = "Ash".into();
    let mut deck = duel("c", 4 * HOUR, false, Some(1), "z");
    deck.seats[0].deck_name = "Another".into();
    let mixed = [duel("a", 0, true, Some(0), "x"), other, deck, duel("d", 6 * HOUR, false, Some(1), "w")];
    assert_eq!(read(&mixed).iter().map(|r| r.1).collect::<Vec<_>>(), [1, 1, 1, 2]);
}

#[test]
fn a_record_that_says_it_is_taken_at_its_word() {
    let mut said = duel("b", 2 * HOUR, true, Some(1), "sided");
    (said.game, said.seats[0].brought) = (3, Some("brought".into()));
    // One of a match played half on an older app follows what the last of it said.
    let all = [duel("a", 0, true, Some(0), "x"), said, duel("c", 4 * HOUR, false, Some(0), "y")];
    assert_eq!(read(&all), [line("a", 1, "x"), line("b", 3, "brought"), line("c", 4, "brought")]);
}

#[test]
fn every_deck_s_games_are_each_there_once() {
    let mut both = duel("m", 0, true, Some(0), "x");
    (both.kind, both.seats[1].deck_id) = (Some("ai-vs-ai".into()), Some("e".into()));
    for seat in &mut both.seats {
        seat.player = "ai".into();
    }
    let mut nobodys = duel("n", 0, true, Some(0), "x");
    nobodys.seats[0].deck_id = None;
    // The person's seat is the second.
    let mut theirs = duel("p", 0, true, Some(1), "x");
    theirs.seats.swap(0, 1);
    (theirs.seats[0].deck_id, theirs.seats[1].deck_id) = (Some("e".into()), Some("d".into()));
    let games = matchup_ledger::every(&[], &[both, nobodys, theirs]);
    let of: Vec<(&str, Option<&str>, &str)> =
        games.iter().map(|g| (g.id.as_str(), g.deck_id.as_deref(), g.result.as_str())).collect();
    assert_eq!(of, [("record:m:0", Some("d"), "W"), ("record:p:1", Some("d"), "W")]);
}
