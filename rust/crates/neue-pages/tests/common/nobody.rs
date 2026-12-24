//! An app with nothing in it, for a script to ask.

use neue_core::model::card::Card;
use neue_core::model::deck::DeckEntry;
use neue_core::world::world_api::WorldHost;

pub struct Nobody;

impl WorldHost for Nobody {
    fn card_by_id(&self, _: i32) -> Option<&Card> {
        None
    }
    fn card_named(&self, _: &str) -> Option<&Card> {
        None
    }
    fn search(&self, _: &str, _: i32) -> Vec<&Card> {
        Vec::new()
    }
    fn deck(&self, _: Option<&str>) -> Option<DeckEntry> {
        None
    }
    fn decks(&self) -> Vec<DeckEntry> {
        Vec::new()
    }
}
