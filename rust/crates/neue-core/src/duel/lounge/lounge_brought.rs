//! A deck brought to the Lounge that was brought before (B1792): what becomes of it beside the decks there.
//!
//! Brought again it is the same deck by where it comes from, a file by its name or a library deck by its number. Unchanged, nothing is
//! added. Another by now, it takes the place of the one brought before, as long as nobody has changed that here and the two are one
//! deck still: whoever changed theirs at the Lounge never loses it, and two files that share a name are two decks.

use super::lounge_decks;
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::sync::sha256::hex_text;

/// What a pasted code came from: it has no name to know it by, so it takes nobody's place.
pub const CODE: &str = "code";

/// Where a deck of a file called `name` came from.
#[must_use]
pub fn file(name: &str) -> String {
    format!("file:{}", lounge_decks::name(name))
}

/// Where the library deck `id` came from.
#[must_use]
pub fn library(id: &str) -> String {
    format!("library:{id}")
}

kotlinx_class! {
    /// What is kept of a deck as it was brought, beside the deck itself: older versions keep and change that as they always did.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Brought {
        /// The deck's id at the Lounge.
        "id" => pub id: String,
        /// Where it came from ([`file`], [`library`], [`CODE`]).
        "from" => pub from: String,
        /// What it was called there.
        "title" => pub title: String,
        /// What it was called here.
        "name" => pub name: String,
        /// Its cards ([`cards`]).
        "cards" => pub cards: String,
        /// When, by the host's clock.
        "at" => pub at: i64,
    }
}

kotlinx_class! {
    /// One member's.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct AllBrought {
        /// Each of them.
        "decks" => pub decks: Vec<Brought> = Vec::new(),
    }
}

/// A deck's cards, whatever order each part of it is in.
#[must_use]
pub fn cards(deck: &Deck) -> String {
    let part = |ids: &[CardId]| {
        let mut ids: Vec<i32> = ids.iter().map(|id| id.0).collect();
        ids.sort_unstable();
        ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
    };
    hex_text(&[part(&deck.main), part(&deck.extra), part(&deck.side)].join("/"))
}

/// A deck there already.
#[derive(Debug, Clone, Copy)]
pub struct Here<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its name.
    pub name: &'a str,
    /// Its cards.
    pub deck: &'a Deck,
}

impl Here<'_> {
    /// What is known of it as it was brought.
    fn brought<'b>(&self, all: &'b [Brought]) -> Option<&'b Brought> {
        all.iter().find(|one| one.id == self.id)
    }

    /// Whether nobody has changed it since.
    fn as_brought(&self, one: &Brought) -> bool {
        one.name == self.name && one.cards == cards(self.deck)
    }
}

/// What becomes of a deck that is brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Becomes {
    /// It is there as it is: the one of this id.
    Here(String),
    /// It takes the place of the one of this id, under this name.
    Instead(String, String),
    /// It is one more, under this name.
    More(String, Beside),
}

/// Why it is one more, where something of its name was there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Beside {
    /// Nothing was.
    Nothing,
    /// The one of this id was changed at the Lounge.
    Changed(String),
    /// Another deck has its name.
    Another,
}

/// What becomes of `deck`, brought `from` somewhere where it is called `title`, beside those `here`. `canonical` is a card's own number
/// whichever artwork it is of.
pub fn settle(
    (from, title, deck): (&str, &str, &Deck),
    here: &[Here<'_>],
    all: &[Brought],
    canonical: &dyn Fn(CardId) -> CardId,
) -> Becomes {
    let title = lounge_decks::name(title);
    let now = cards(deck);
    let known = |one: &&Here<'_>| one.brought(all).map_or(one.name == title, |brought| brought.from == from);
    if let Some(same) = here.iter().filter(known).find(|one| cards(one.deck) == now) {
        return Becomes::Here(same.id.to_string());
    }
    if from == CODE {
        return Becomes::More(title, Beside::Nothing);
    }
    let alike = |one: &Here<'_>| shared(&one.deck.main, &deck.main, canonical);
    let half = |one: &&(&Here<'_>, &Brought)| 2 * alike(one.0) >= one.0.deck.main.len().max(deck.main.len());
    let of_it = here.iter().filter_map(|one| Some((one, one.brought(all).filter(|b| b.from == from)?)));
    let (untouched, changed): (Vec<_>, Vec<_>) = of_it.partition(|(one, brought)| one.as_brought(brought));
    if let Some((old, brought)) = untouched.iter().filter(half).max_by_key(|(one, _)| alike(one)) {
        // Called otherwise where it came from, it is called so here; else as it was, the second of two files of one name too.
        let name = if brought.title == title { old.name.to_string() } else { free(&title, here, Some(old.id)) };
        return Becomes::Instead(old.id.to_string(), name);
    }
    if let Some((one, _)) = changed.iter().find(half).filter(|_| untouched.is_empty()) {
        return Becomes::More(title, Beside::Changed(one.id.to_string()));
    }
    let name = free(&title, here, None);
    let beside = if name == title { Beside::Nothing } else { Beside::Another };
    Becomes::More(name, beside)
}

/// Copies of cards in both.
fn shared(a: &[CardId], b: &[CardId], canonical: &dyn Fn(CardId) -> CardId) -> usize {
    let mut left: Vec<CardId> = b.iter().map(|id| canonical(*id)).collect();
    let mut both = 0;
    for id in a {
        if let Some(at) = left.iter().position(|other| *other == canonical(*id)) {
            left.swap_remove(at);
            both += 1;
        }
    }
    both
}

/// `name`, or the first of `name 2` and on that none of those here but `but` is called.
fn free(name: &str, here: &[Here<'_>], but: Option<&str>) -> String {
    let taken = |name: &str| here.iter().any(|one| Some(one.id) != but && one.name == name);
    let (mut free, mut next) = (name.to_string(), 2);
    while taken(&free) {
        let number = format!(" {next}");
        let room = 60 - crate::kotlin::length(&number);
        free = format!("{}{number}", crate::ai::take(name, room));
        next += 1;
    }
    free
}

/// Whether a deck stands beside another of the same origin, one as it was brought and one changed here, and which of the two it is:
/// when it was brought, or none for the one that was changed.
#[must_use]
pub fn beside(one: &Here<'_>, here: &[Here<'_>], all: &[Brought]) -> Option<Option<i64>> {
    let mine = one.brought(all)?;
    let as_brought = one.as_brought(mine);
    let other = |other: &Here<'_>| {
        let theirs = other.brought(all).filter(|b| other.id != one.id && b.from == mine.from);
        theirs.is_some_and(|b| other.name == one.name && other.as_brought(b) != as_brought)
    };
    here.iter().any(other).then(|| as_brought.then_some(mine.at))
}

/// What is said of it, `seat` where the member has readied the deck it is about, which is called `name`; none for one more that
/// nothing stood in the way of.
#[must_use]
pub fn words(becomes: &Becomes, title: &str, name: &str, seat: bool) -> Option<String> {
    match becomes {
        Becomes::Here(_) => Some(format!("{name} is here already, just as you brought it.")),
        Becomes::Instead(..) => {
            let seat = if seat { ", and your seat has the new one" } else { "" };
            Some(format!("{name} is brought again and takes the older one's place{seat}."))
        }
        Becomes::More(_, Beside::Changed(_)) => {
            let seat = if seat { " Your seat keeps the one you changed." } else { "" };
            Some(format!("You changed {name} here, so both stay.{seat}"))
        }
        Becomes::More(_, Beside::Another) => {
            Some(format!("Another deck is called {title} here, so this one is {name}."))
        }
        Becomes::More(_, Beside::Nothing) => None,
    }
}
