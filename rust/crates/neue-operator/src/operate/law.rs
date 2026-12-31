//! The 30-day law (`OperatorDeckLaw`, `DecisionLaw`): what the person decided within thirty days is theirs to take back, and no
//! call of Claude's does. A deck's cards are read as they were and would be, by card and never by spelling, against the
//! proposals the person decided; a setting against what Claude set and somebody has changed since.
//!
//! A new way for Claude's hand to change a deck's cards or a setting asks here first.

use std::rc::Rc;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::proposals::proposals;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::operator::decision_log::{self, Decision, SettingChange};
use neue_pages::shell::App;
use neue_pages::tools::Law;

use super::Shared;

/// The law over one call.
#[derive(Clone)]
pub struct DeskLaw(Shared);

impl DeskLaw {
    pub(crate) fn new(center: Shared) -> Self {
        Self(center)
    }

    pub(crate) fn shared(self) -> Rc<dyn Law> {
        Rc::new(self)
    }

    fn by_claude(&self, changes: &[(String, Option<String>, String)]) -> Vec<SettingChange> {
        let at = self.0.at();
        let change = |(path, before, after): &(String, Option<String>, String)| SettingChange {
            at,
            path: path.clone(),
            before: before.clone(),
            after: after.clone(),
        };
        changes.iter().map(change).collect()
    }

    /// What the person decided of a deck's proposals; or, in words, that it is not known.
    fn decided(&self, deck: &str, doing: &str) -> Result<Vec<Decision>, String> {
        let at = format!("ai/{}", proposals::path(deck));
        let book = self.0.files()?.deciding(&at, doing, proposals::read_book)?;
        Ok(book.map(|book| decision_log::proposals(&book.proposals, &at)).unwrap_or_default())
    }
}

impl Law for DeskLaw {
    fn change(&self, app: &App, deck: Option<&str>, (before, after): (&Deck, &Deck)) -> Option<String> {
        let deck = deck.filter(|_| before != after)?;
        let cards = &app.builder.cards;
        let card = |word: &str| match card_words::resolve(word, cards) {
            Resolved::Found { card, .. } => Some(card.id),
            Resolved::Unknown { .. } => None,
        };
        let canonical = |id| card_identity::canonical(id, |id| cards.by_id(id));
        let decided = match self.decided(deck, "this change to the deck") {
            Ok(decided) => decided,
            Err(why) => return Some(why),
        };
        let refusal = decision_log::deck_change(deck, (before, after), &decided, self.0.at(), card, canonical);
        refusal.map(|r| r.said())
    }

    fn deleting(&self, _: &App, deck: &str) -> Option<String> {
        match self.decided(deck, "deleting the deck") {
            Ok(decided) => decision_log::deleting(deck, &decided, self.0.at()).map(|r| r.said()),
            Err(why) => Some(why),
        }
    }

    fn settings(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Option<String> {
        let paths: Vec<String> = changes.iter().map(|(path, ..)| path.clone()).collect();
        let was = |path: &str| changes.iter().find(|(p, ..)| p == path).and_then(|(_, was, _)| was.clone());
        match self.0.setting_decisions() {
            Ok(mine) => decision_log::settings_refusal(&paths, was, &mine, self.0.at()).map(|r| r.said()),
            Err(why) => Some(why),
        }
    }

    fn kept(&self, _: &App, changes: &[(String, Option<String>, String)]) {
        self.0.keep_settings(&self.by_claude(changes));
    }

    fn keeps(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Result<(), String> {
        self.0.keeps_settings(&self.by_claude(changes))
    }
}
