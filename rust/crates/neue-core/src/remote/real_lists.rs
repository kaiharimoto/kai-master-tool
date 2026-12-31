//! Which of the lists a site calls a tournament's are decks somebody could have played there (IMPROVEMENTS 6): a page of them may be filled with
//! lists of a few cards, or with one list posted again and again. Those are left out before a field is made of them, and it is said how many
//! and why. How often a list plays one card is the banlist's check to say ([`crate::ai::meta::field_legality`]), which names the card.

use std::collections::BTreeMap;

use super::tournament_decks::TournamentDeck;
use crate::model::card::CardId;

/// Why a list is no deck of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unreal {
    /// Its Main Deck is under 40 cards or over 60, or its Extra or Side Deck over 15.
    Size,
    /// It says neither which event it was at nor how it was placed.
    Nowhere,
    /// The same cards by the same player at the same event as one before it.
    Again,
}

impl Unreal {
    fn words(self, n: usize) -> String {
        let why = match self {
            Self::Size => "of a size no deck may have",
            Self::Nowhere => "with neither an event nor a placement",
            Self::Again => "posted more than once",
        };
        format!("{n} {why}")
    }
}

/// What came of the lists of a page or more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sorted {
    /// Those that are decks, in the order they came.
    pub kept: Vec<TournamentDeck>,
    /// How many are none, by why.
    pub left: BTreeMap<Unreal, usize>,
}

fn sorted_cards(cards: &[CardId]) -> Vec<i32> {
    let mut all: Vec<i32> = cards.iter().map(|c| c.0).collect();
    all.sort_unstable();
    all
}

/// Which it is on its own; none where it is a deck.
fn unreal(d: &TournamentDeck) -> Option<Unreal> {
    let deck = &d.deck;
    if !(40..=60).contains(&deck.main.len()) || deck.extra.len() > 15 || deck.side.len() > 15 {
        return Some(Unreal::Size);
    }
    // What a list is read as where it says neither.
    (d.event == "an event" && d.placement == "Top").then_some(Unreal::Nowhere)
}

/// `lists` without those that are no decks.
#[must_use]
pub fn sort(lists: Vec<TournamentDeck>) -> Sorted {
    let mut out = Sorted::default();
    let mut seen = std::collections::BTreeSet::new();
    for d in lists {
        let mut again = || {
            let cards = [&d.deck.main, &d.deck.extra, &d.deck.side].map(|c| sorted_cards(c));
            !seen.insert((d.event.clone(), d.pilot.clone(), cards))
        };
        // Two whose players are not named may be two players.
        let named = d.pilot.is_some();
        match unreal(&d).or_else(|| (named && again()).then_some(Unreal::Again)) {
            None => out.kept.push(d),
            Some(why) => *out.left.entry(why).or_default() += 1,
        }
    }
    out
}

/// What was left out, in words; nothing where nothing was.
#[must_use]
pub fn left_words(left: &BTreeMap<Unreal, usize>) -> String {
    let all: usize = left.values().sum();
    if all == 0 {
        return String::new();
    }
    let (lists, are) = if all == 1 { ("list was", "it is no deck") } else { ("lists were", "they are no decks") };
    let why: Vec<String> = left.iter().map(|(why, n)| why.words(*n)).collect();
    format!(" {all} posted {lists} left out, for {are} of an event: {}.", why.join(", "))
}
