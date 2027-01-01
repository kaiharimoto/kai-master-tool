//! A deck's games as everybody counts them (`prep/Ledgers.kt`): Prep's, and the Lounge's and Ai vs Ai's off the duels' records, with an
//! earlier list's and an older deck's that it was duplicated from. Whoever says how often a deck won reads them here, also away from the
//! window; `neue-lanes --test games_law` holds that nobody counts Prep's own document instead (B1803).

use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::duel::record::duel_results;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::prep::ledger_record::Record;
use neue_core::prep::matchup_ledger;
use neue_core::prep::opponent_match::{self, Folded, Opponent};
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding;
use neue_core::stored::generated::{DeckWeb, PrepDoc, TestGame};
use neue_profile::DataRoot;
use neue_store::decks::StoredDeck;

use super::{Ledger, Prep, files_in};
use crate::library;
use crate::shell::App;
use crate::webs::Webs;

/// What every deck's ledger is read from, the duels' records read once.
pub struct Ledgers<'a> {
    doc: &'a PrepDoc,
    saved: &'a [StoredDeck],
    cards: &'a CardIndex,
    root: Option<&'a DataRoot>,
    records: Vec<Record>,
}

impl Prep {
    /// The ledgers, from the files as they are this moment.
    pub fn ledgers<'a>(&'a self, app: &'a App) -> Ledgers<'a> {
        let saved = app.held::<Webs>().map(Webs::saved).unwrap_or_default();
        Ledgers::new(&self.doc, saved, &app.builder.cards, app.folder.as_ref())
    }
}

impl<'a> Ledgers<'a> {
    /// Of this document, these decks and this pool.
    pub fn new(
        doc: &'a PrepDoc,
        saved: &'a [StoredDeck],
        cards: &'a CardIndex,
        root: Option<&'a DataRoot>,
    ) -> Ledgers<'a> {
        let kept = root.map(|root| files_in(root, &format!("duel/{}", duel_results::FOLDER))).unwrap_or_default();
        let records =
            kept.iter().filter_map(|(_, text)| duel_results::decode(text)).map(|r| Record::from(&r)).collect();
        Ledgers { doc, saved, cards, root, records }
    }

    /// A deck's, with `web`'s decks as those it met; or, with no deck, every deck's. An event's round is a match's result: it is no game of
    /// practice, and counts in no number made of them.
    pub fn read(&self, deck: Option<&str>, web: Option<&DeckWeb>) -> Ledger {
        let practised: Vec<TestGame> = self.doc.games.iter().filter(|g| g.round.is_none()).cloned().collect();
        self.read_of(&practised, deck, web)
    }

    /// The same games with the events' rounds among them: what each round was called from, and how it went.
    pub fn with_rounds(&self, deck: Option<&str>, web: Option<&DeckWeb>) -> Vec<TestGame> {
        self.read_of(&self.doc.games, deck, web).games
    }

    fn read_of(&self, logged: &[TestGame], deck: Option<&str>, web: Option<&DeckWeb>) -> Ledger {
        let sources: Vec<&str> = self.doc.sources.iter().map(String::as_str).collect();
        let read = |all: Vec<TestGame>, earlier: Option<Folded>, versions: Vec<DeckVersion>| Ledger {
            games: matchup_ledger::select(&all, &sources),
            sources: matchup_ledger::by_source(&all),
            all,
            earlier,
            versions,
        };
        let Some(deck) = deck else {
            return read(matchup_ledger::every(logged, &self.records), None, Vec::new());
        };
        let versions = |id: &str| self.root.map(|root| library::versions(root, id)).unwrap_or_default();
        let lineage = deck_versions::lineage(deck, versions);
        let lineage: Vec<(&str, &str)> = lineage.iter().map(|(d, p)| (d.as_str(), p.as_str())).collect();
        let gathered = matchup_ledger::gather(logged, &self.records, deck, &lineage);
        let by_id = |id: &str| self.saved.iter().find(|d| d.entry.id == id);
        let cards_of = |id: &str| by_id(id).map(|d| distinct(self.cards, &d.entry.deck));
        let matchups = by_id(deck).map(|d| deck_siding::read(d.extended.as_ref()).matchups).unwrap_or_default();
        let opponents: Vec<Opponent> = web
            .map(|w| w.entries.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|e| e.deck_id != deck)
            .filter_map(|e| {
                let them = by_id(&e.deck_id)?;
                let known = matchups.iter().find(|m| m.deck_id.as_deref() == Some(&*e.deck_id));
                Some(Opponent {
                    id: e.deck_id.clone(),
                    name: them.entry.name.clone(),
                    cards: distinct(self.cards, &them.entry.deck),
                    covers: known.map(|m| m.covers.clone()).unwrap_or_default(),
                })
            })
            .collect();
        let earlier =
            (!opponents.is_empty()).then(|| opponent_match::fold(&gathered, &opponents, cards_of, self.doc.earlier));
        let all = earlier.as_ref().map_or(gathered, |f| f.games.clone());
        read(all, earlier, versions(deck))
    }
}

/// A deck's distinct Main and Extra Deck cards, by card once the pool is read.
pub(super) fn distinct(cards: &CardIndex, deck: &Deck) -> Vec<CardId> {
    let both: Vec<CardId> = deck.main.iter().chain(&deck.extra).copied().collect();
    // With no pool every passcode is its own card.
    card_identity::distinct(&both, |id| cards.by_id(id))
}
