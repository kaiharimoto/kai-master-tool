//! What a site posts as a tournament's list and is none is left out, and it is said how many and why (IMPROVEMENTS 6).

use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::remote::real_lists;
use neue_core::remote::tournament_decks::{DeckFormat, TournamentDeck};

/// A list of `main` cards, up to `copies` of each.
fn list(number: i32, main: usize, copies: usize) -> TournamentDeck {
    let card = |at: usize| CardId(900_000_001 + i32::try_from(at / copies).expect("small"));
    TournamentDeck {
        number,
        name: "Lanterns".into(),
        event: "A made-up regional".into(),
        placement: "Top 8".into(),
        players: None,
        pilot: Some("Somebody".into()),
        format: DeckFormat::Tcg,
        days_ago: 3,
        tier: 2,
        deck: Deck { main: (0..main).map(card).collect(), extra: Vec::new(), side: Vec::new() },
        url: String::new(),
        date: None,
        day: None,
    }
}

#[test]
fn what_is_no_deck_is_left_out_and_counted() {
    let extra = |mut d: TournamentDeck, n: i32| {
        d.deck.extra = (0..n).map(|at| CardId(900_000_100 + at)).collect();
        d
    };
    let nowhere = TournamentDeck { event: "an event".into(), placement: "Top".into(), ..list(8, 41, 3) };
    let mut turned = list(7, 40, 3);
    turned.deck.main.reverse();
    let by_another = TournamentDeck { pilot: Some("Somebody else".into()), ..list(9, 40, 3) };
    let lists = vec![
        list(1, 40, 3),
        list(2, 39, 3),
        list(3, 61, 3),
        extra(list(4, 45, 3), 16),
        extra(list(5, 60, 3), 15),
        turned,
        nowhere,
        by_another,
        TournamentDeck { event: "an event".into(), ..list(10, 50, 1) },
        TournamentDeck { pilot: None, ..list(11, 40, 3) },
        TournamentDeck { pilot: None, ..list(12, 40, 3) },
    ];
    let sorted = real_lists::sort(lists);
    assert_eq!(sorted.kept.iter().map(|d| d.number).collect::<Vec<_>>(), [1, 5, 9, 10, 11, 12]);
    assert_eq!(
        real_lists::left_words(&sorted.left),
        " 5 posted lists were left out, for they are no decks of an event: 3 of a size no deck may have, 1 with neither \
         an event nor a placement, 1 posted more than once."
    );
    let one = real_lists::sort(vec![list(1, 5, 1)]);
    assert_eq!(
        real_lists::left_words(&one.left),
        " 1 posted list was left out, for it is no deck of an event: 1 of a size no deck may have."
    );
    assert_eq!(real_lists::left_words(&real_lists::sort(vec![list(1, 40, 3)]).left), "");
}
