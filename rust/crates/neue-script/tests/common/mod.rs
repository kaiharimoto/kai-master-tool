//! A made-up library for scripts to ask: a few cards, a deck, a world's files, two lists and some saved combos.
#![allow(dead_code)] // Each test file asks for some of it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::cards::banlists::{BanlistHistory, LimitationList};
use neue_core::duel::ai::combos::Combo;
use neue_core::model::card::{BanStatus, Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::world::world_api::WorldHost;
use neue_script::Host;

pub const LANTERN: i32 = 900_000_001;
pub const STARTER: i32 = 900_000_002;
pub const BRICK: i32 = 900_000_003;
pub const POT: i32 = 900_000_004;

pub fn card(id: i32, name: &str, kind: &str, frame: &str, text: &str) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: kind.to_string(),
        frame_type: frame.to_string(),
        description: text.to_string(),
        ..Card::default()
    }
}

/// The library of a test.
#[derive(Default)]
pub struct Library {
    pub cards: Vec<Card>,
    pub decks: Vec<DeckEntry>,
    pub groups: Vec<(String, Vec<i32>)>,
    pub files: Vec<(&'static str, String)>,
    pub lists: Option<BanlistHistory>,
    pub today: Option<String>,
    pub combos: Vec<Combo>,
    /// How long the app takes over the file `slow.md`: one call the engine cannot look up from.
    pub slow: Duration,
}

impl WorldHost for Library {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.cards.iter().find(|c| c.id.0 == id)
    }
    fn card_named(&self, name: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }
    fn search(&self, query: &str, limit: i32) -> Vec<&Card> {
        let q = query.to_lowercase();
        let found = self.cards.iter().filter(|c| c.name.to_lowercase().contains(&q));
        found.take(usize::try_from(limit).unwrap_or(0)).collect()
    }
    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        self.decks.iter().find(|d| id.is_none_or(|id| id == d.id)).cloned()
    }
    fn decks(&self) -> Vec<DeckEntry> {
        self.decks.clone()
    }
    fn pool(&self) -> &[Card] {
        &self.cards
    }
    fn groups(&self, _: &str) -> Vec<(String, Vec<i32>)> {
        self.groups.clone()
    }
    fn combos(&self, _: &str) -> Vec<Combo> {
        self.combos.clone()
    }
    fn file(&self, path: &str) -> Option<String> {
        if path == "slow.md" {
            std::thread::sleep(self.slow);
            return Some("slow".to_string());
        }
        self.files.iter().find(|(p, _)| *p == path).map(|(_, text)| text.clone())
    }
    fn banlists(&self, region: Format) -> Option<&BanlistHistory> {
        self.lists.as_ref().filter(|_| region == Format::Tcg)
    }
    fn today(&self) -> Option<String> {
        self.today.clone()
    }
}

pub fn deck(id: &str, name: &str, cards: &[(i32, usize)]) -> DeckEntry {
    let main = cards.iter().flat_map(|(id, n)| std::iter::repeat_n(CardId(*id), *n)).collect();
    DeckEntry {
        id: id.to_string(),
        name: name.to_string(),
        deck: Deck { main, ..Deck::default() },
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    }
}

/// `JsRuntimeTest`'s library, with cards of its own.
pub fn library() -> Library {
    let lantern = card(LANTERN, "Paper Lantern & Quiet Spring", "Tuner Effect Monster", "effect", "Discard this card.");
    Library {
        cards: vec![
            Card { atk: Some(0), def: Some(1800), level: Some(3), ..lantern },
            card(STARTER, "Starter", "Effect Monster", "effect", "Add 1 card."),
            card(BRICK, "Brick", "Normal Monster", "normal", ""),
            card(POT, "Jar of Wishes", "Spell Card", "spell", "Banish 10 cards."),
        ],
        decks: vec![deck("d1", "Test deck", &[(LANTERN, 3), (STARTER, 12), (BRICK, 22), (POT, 3)])],
        groups: vec![("Starters".to_string(), vec![STARTER])],
        files: vec![("lib/odds.js", "var lib = { twice: function (x) { return 2 * x; } }; lib;".to_string())],
        ..Library::default()
    }
}

/// `library()`, with two lists of its own and a day.
pub fn dated() -> Library {
    let list = |title: &str, start: &str, end: Option<&str>, cards: &[(&str, BanStatus)]| {
        LimitationList::new(Format::Tcg, title, start, end, cards.iter().map(|(n, s)| ((*n).to_string(), *s)).collect())
    };
    let lists = vec![
        list("January 2025 Lists (TCG)", "2025-01-01", Some("2025-03-31"), &[("Jar of Wishes", BanStatus::Limited)]),
        list(
            "April 2025 Lists (TCG)",
            "2025-04-01",
            None,
            &[
                ("Paper Lantern & Quiet Spring", BanStatus::SemiLimited),
                ("Jar of Wishes", BanStatus::Unlimited),
                ("Not In The Pool", BanStatus::Forbidden),
            ],
        ),
    ];
    Library {
        lists: Some(BanlistHistory::new(Format::Tcg, &lists)),
        today: Some("2026-10-04".to_string()),
        ..library()
    }
}

pub fn host(library: Library) -> Host {
    Arc::new(library)
}

/// What `asks` comes to, in less than `most`. A busy computer may be called away as it asks, which is no answer to how long it
/// takes: it is asked again, five times at most, and is too slow where it is so each time.
pub fn within<T>(most: Duration, mut asks: impl FnMut() -> T) -> T {
    let mut took = Vec::new();
    for _ in 0..5 {
        let began = Instant::now();
        let came = asks();
        took.push(began.elapsed());
        if took.last().is_some_and(|t| *t < most) {
            return came;
        }
    }
    panic!("not once in {most:?}: {took:?}")
}
