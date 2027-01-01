//! A deck brought to the Lounge again (B1792): the same, another, one that was changed there, and another deck of its name.

#![allow(clippy::unwrap_used)]

use neue_core::duel::lounge::lounge_brought::{self, AllBrought, Becomes, Beside, Brought, Here};
use neue_core::duel::net::duel_wire;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;

/// A deck of those cards, each once.
fn deck(main: impl IntoIterator<Item = i32>) -> Deck {
    Deck { main: main.into_iter().map(|n| CardId(900_000_000 + n)).collect(), ..Deck::default() }
}

fn itself(id: CardId) -> CardId {
    id
}

/// One that was brought from a file of that name, and is called so.
fn brought(id: &str, title: &str, name: &str, of: &Deck, at: i64) -> Brought {
    let (title, name) = (title.to_string(), name.to_string());
    Brought { id: id.into(), from: lounge_brought::file(&title), title, name, cards: lounge_brought::cards(of), at }
}

fn comes(title: &str, of: &Deck, here: &[(&str, &str, &Deck)], all: &[Brought]) -> Becomes {
    let here: Vec<Here<'_>> = here.iter().map(|(id, name, deck)| Here { id, name, deck }).collect();
    lounge_brought::settle((&lounge_brought::file(title), title, of), &here, all, &itself)
}

fn instead(id: &str, name: &str) -> Becomes {
    Becomes::Instead(id.into(), name.into())
}

fn more(name: &str, beside: Beside) -> Becomes {
    Becomes::More(name.into(), beside)
}

#[test]
fn the_same_deck_is_no_second_one_whatever_order_its_cards_are_in() {
    let (ours, turned) = (deck(1..=40), deck((1..=40).rev()));
    let all = [brought("a", "Lanterns", "Lanterns", &ours, 1)];
    let here = [("a", "Lanterns", &ours)];
    assert_eq!(comes("Lanterns", &turned, &here, &all), Becomes::Here("a".into()));
    // One from a version that kept nothing of it is known by its name.
    assert_eq!(comes("Lanterns", &turned, &here, &[]), Becomes::Here("a".into()));
    // Under another name it is another deck, and a card that went to the Side Deck makes it another as well.
    assert_eq!(comes("Boats", &ours, &here, &all), more("Boats", Beside::Nothing));
    let mut sided = ours.clone();
    sided.side.extend(sided.main.pop());
    assert_eq!(comes("Lanterns", &sided, &here, &all), instead("a", "Lanterns"));
}

#[test]
fn another_list_takes_the_place_of_the_one_nobody_changed() {
    let (old, new) = (deck(1..=40), deck(21..=60));
    let all = [brought("a", "Lanterns", "Lanterns", &old, 1)];
    assert_eq!(comes("Lanterns", &new, &[("a", "Lanterns", &old)], &all), instead("a", "Lanterns"), "half of it");
    // Less than half of it is another deck in a file of the same name.
    let other = deck(22..=61);
    assert_eq!(comes("deck", &other, &[("a", "deck", &old)], &[brought("a", "deck", "deck", &old, 1)]), {
        more("deck 2", Beside::Another)
    });
    // A longer list is measured by its own length: a deck of five cards is not half of one of forty.
    assert_eq!(comes("Lanterns", &deck(1..=5), &[("a", "Lanterns", &old)], &all), more("Lanterns 2", Beside::Another));
    // Counted with its copies, whichever artwork each is of.
    let (three, art) = (deck([1, 1, 1, 2]), deck([7, 7, 1, 3]));
    let here = [Here { id: "a", name: "Lanterns", deck: &three }];
    let all = [brought("a", "Lanterns", "Lanterns", &three, 1)];
    let lanterns = lounge_brought::file("Lanterns");
    let one = |id: CardId| if id == CardId(900_000_007) { CardId(900_000_001) } else { id };
    assert_eq!(lounge_brought::settle((&lanterns, "Lanterns", &art), &here, &all, &one), instead("a", "Lanterns"));
    assert_eq!(
        lounge_brought::settle((&lanterns, "Lanterns", &art), &here, &all, &itself),
        more("Lanterns 2", Beside::Another)
    );
}

#[test]
fn what_was_changed_at_the_lounge_is_never_taken_away() {
    let (old, changed, new) = (deck(1..=40), deck(2..=41), deck(3..=42));
    let all = [brought("a", "Lanterns", "Lanterns", &old, 1)];
    let here = [("a", "Lanterns", &changed)];
    let stays = more("Lanterns", Beside::Changed("a".into()));
    assert_eq!(comes("Lanterns", &new, &here, &all), stays);
    assert_eq!(comes("Lanterns", &old, &here, &all), stays, "the one it was made of, too");
    assert_eq!(comes("Lanterns", &new, &[("a", "My Lanterns", &old)], &all), stays, "and so is a name given here");
    // A third is held to the one that is as it was brought: there are never three.
    let all = [all[0].clone(), brought("b", "Lanterns", "Lanterns", &new, 2)];
    let here = [("a", "Lanterns", &changed), ("b", "Lanterns", &new)];
    assert_eq!(comes("Lanterns", &deck(4..=43), &here, &all), instead("b", "Lanterns"));
    // And the rows say which is which.
    let here: Vec<Here<'_>> = here.iter().map(|(id, name, deck)| Here { id, name, deck }).collect();
    assert_eq!([0, 1].map(|i| lounge_brought::beside(&here[i], &here, &all)), [Some(None), Some(Some(2))]);
    assert_eq!(lounge_brought::beside(&here[1], &here[1..], &all), None, "alone it needs no words");
}

#[test]
fn the_second_deck_of_a_name_has_a_number_and_keeps_it() {
    let (one, two) = (deck(1..=40), deck(101..=140));
    let all = [brought("a", "deck", "deck", &one, 1), brought("b", "deck", "deck 2", &two, 2)];
    let here = [("a", "deck", &one), ("b", "deck 2", &two)];
    assert_eq!(comes("deck", &deck(102..=141), &here, &all), instead("b", "deck 2"));
    assert_eq!(comes("deck", &deck(2..=41), &here, &all), instead("a", "deck"));
    assert_eq!(comes("deck", &deck(201..=240), &here, &all), more("deck 3", Beside::Another));
    // One that was built here has its name as well.
    assert_eq!(comes("Mine", &one, &[("c", "Mine", &two)], &[]), more("Mine 2", Beside::Another));
    let long = "x".repeat(60);
    let Becomes::More(name, _) = comes(&long, &one, &[("c", &long, &two)], &[]) else { panic!("one more") };
    assert!(name.len() == 60 && name.ends_with("x 2"), "{name}");
}

#[test]
fn a_library_deck_called_otherwise_since_is_called_so_here() {
    let (old, new) = (deck(1..=40), deck(2..=41));
    let from = lounge_brought::library("l1");
    let all = [Brought { from: from.clone(), ..brought("a", "Lanterns", "Lanterns", &old, 1) }];
    let here = [Here { id: "a", name: "Lanterns", deck: &old }];
    assert_eq!(lounge_brought::settle((&from, "Harbour", &new), &here, &all, &itself), instead("a", "Harbour"));
    // Another library deck of its name is another deck.
    let other = lounge_brought::library("l2");
    assert_eq!(
        lounge_brought::settle((&other, "Lanterns", &new), &here, &all, &itself),
        more("Lanterns 2", Beside::Another)
    );
}

#[test]
fn a_pasted_code_takes_nobodys_place() {
    let (old, new) = (deck(1..=40), deck(2..=41));
    let all = [Brought { from: lounge_brought::CODE.into(), ..brought("a", "Pasted deck", "Pasted deck", &old, 1) }];
    let here = [Here { id: "a", name: "Pasted deck", deck: &old }];
    let pasted = |deck| lounge_brought::settle((lounge_brought::CODE, "Pasted deck", deck), &here, &all, &itself);
    assert_eq!(pasted(&old), Becomes::Here("a".into()));
    assert_eq!(pasted(&new), more("Pasted deck", Beside::Nothing));
}

#[test]
fn what_is_said_of_it() {
    let said = |becomes: &Becomes, name, seat| lounge_brought::words(becomes, "deck", name, seat);
    let (here, instead) = (Becomes::Here("a".into()), instead("a", "Lanterns"));
    let changed = more("Lanterns", Beside::Changed("a".into()));
    for (becomes, name, seat, says) in [
        (&here, "Lanterns", true, "Lanterns is here already, just as you brought it."),
        (&instead, "Lanterns", false, "Lanterns is brought again and takes the older one's place."),
        (
            &instead,
            "Lanterns",
            true,
            "Lanterns is brought again and takes the older one's place, and your seat has the new one.",
        ),
        (&changed, "Lanterns", false, "You changed Lanterns here, so both stay."),
        (&changed, "Lanterns", true, "You changed Lanterns here, so both stay. Your seat keeps the one you changed."),
        (&more("deck 2", Beside::Another), "deck 2", false, "Another deck is called deck here, so this one is deck 2."),
    ] {
        assert_eq!(said(becomes, name, seat).as_deref(), Some(says));
    }
    assert_eq!(said(&more("deck", Beside::Nothing), "deck", false), None);
}

/// What is kept of it is read by every version after this.
#[test]
fn what_is_kept_is_read_again() {
    let all = AllBrought { decks: vec![brought("a", "deck", "deck 2", &deck([1]), 7)] };
    let text = kotlinx::encode(&all, &duel_wire::JSON).unwrap();
    assert_eq!(kotlinx::decode::<AllBrought>(&text, &duel_wire::JSON).unwrap(), all);
    let kept =
        r#"{"decks":[{"id":"a","from":"file:deck","title":"deck","name":"deck 2","cards":"c","at":7,"newer":1}]}"#;
    let read: AllBrought = kotlinx::decode(kept, &duel_wire::JSON).unwrap();
    assert_eq!((read.decks[0].name.as_str(), read.decks[0].at), ("deck 2", 7));
}
