//! What Ai knows of a deck, read as one list with how each part of it is known (`AiBrainTools`' `brainRead`): the playbook, the
//! guide, the ledger of numbers and this device's own checks.

use std::cell::OnceCell;

use neue_core::ai::brain::brain_checks::{self, BrainCheck};
use neue_core::ai::brain::brain_items::{self, BrainItem, Known};
use neue_core::ai::evidence::ledger::{self, Proven};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::duel::effects::fx_asks::{self, FxAsked};
use neue_core::duel::effects::fx_library;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use super::files;
use crate::effects;
use crate::shell::App;

/// `BrainRead`: a deck's brain as its files are now.
pub(crate) struct BrainRead {
    /// The playbook as it is kept, checks on another version of the deck and all.
    pub book: Playbook,
    pub guide: Vec<String>,
    pub ledger: Vec<Proven>,
    pub checks: Vec<BrainCheck>,
    /// The deck's prints as it stands; none when that cannot be said.
    pub prints: Vec<String>,
}

/// `brainRead(deck)`; none when the playbook cannot be read.
pub(crate) fn read(app: &App, deck: &str) -> Option<BrainRead> {
    let book = files::playbook(app, deck)?;
    let paths = [ai_memory::path(MemoryKind::Guide, Some(deck)), ledger::path(deck), brain_checks::path(deck)];
    let [guide, ledger, checks] = paths.each_ref().map(|path| files::read(app, path));
    // Read whole or not at all: a file that could not be read says nothing of what it holds.
    if paths.iter().any(|path| files::is_unread(app, path)) {
        return None;
    }
    Some(BrainRead {
        book,
        guide: guide.map(|text| ai_memory::parse(&text).entries).unwrap_or_default(),
        ledger: ledger::read(ledger.as_deref()),
        checks: brain_checks::read(checks.as_deref()),
        prints: prints_now(app, deck),
    })
}

/// `printsNow(deck)`: the deck's prints as it stands, when it is the one on the builder and saved.
pub(crate) fn prints_now(app: &App, deck: &str) -> Vec<String> {
    let b = &app.builder;
    if b.deck_id.as_deref() != Some(deck) || b.dirty || b.deck.main.is_empty() {
        return Vec::new();
    }
    ledger::prints(&b.deck, Some(&|id| b.cards.by_id(id)))
}

impl BrainRead {
    /// `items()`: the playbook's entries, then the guide's.
    pub fn items(&self, app: &App) -> Vec<BrainItem> {
        self.items_on(app.folder.as_ref(), &app.builder.cards)
    }

    /// [`BrainRead::items`] away from the window, over the pool's `cards`.
    pub fn items_of(&self, root: Option<&DataRoot>, cards: &[Card]) -> Vec<BrainItem> {
        self.items_on(root, &CardIndex::build(cards.to_vec()))
    }

    fn items_on(&self, root: Option<&DataRoot>, cards: &CardIndex) -> Vec<BrainItem> {
        // The library of effects is read only when an entry turns on it.
        let kit: OnceCell<GoldfishKit> = OnceCell::new();
        let kit = || kit.get_or_init(|| effects::kit(root, cards.cards().to_vec()).0);
        let asked: OnceCell<FxAsked> = OnceCell::new();
        let asked = || {
            asked.get_or_init(|| {
                let path = format!("{}/{}", fx_library::FOLDER, fx_library::ASKED);
                let text =
                    root.and_then(|root| root.read(&path).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
                FxAsked::decode(text.as_deref())
            })
        };
        let inert = |name: &str| cards.by_name(name).is_some_and(|card| kit().inert(card.id.0));
        // Cards whose scripts a crew asked for, which the person has not played: a check through one is Ai's word, not a check.
        let ai_scripts = |codes: &[i32]| -> Vec<String> {
            let of_ais = |code: &&i32| {
                fx_asks::by_profile(asked().of(kit().canonical(**code))) && !kit().trust.played_by_you(**code)
            };
            let name = |code: &i32| cards.by_id(CardId(*code)).map_or_else(|| format!("#{code}"), |c| c.name.clone());
            codes.iter().filter(of_ais).map(name).collect()
        };
        let known = Known { prints: &self.prints, checks: &self.checks, ai_scripts: &ai_scripts, inert: &inert };
        let mut out = brain_items::of(&self.book, &known);
        out.extend(brain_items::guide(&self.guide, &self.ledger));
        out
    }
}
