//! A member's decks at the Lounge, and one of them brought again ([`lounge_brought`] says what becomes of it). What each was as it was
//! brought is a file beside them, `lounge/brought/<member>.json`, which an older version neither reads nor needs.

use std::collections::HashMap;

use neue_core::duel::lounge::lounge_brought::{self, AllBrought, Becomes, Beside, Brought, CODE, Here};
use neue_core::duel::lounge::lounge_decks::{self, Kept as KeptDeck};
use neue_core::duel::lounge::lounge_wire::{DeckInfo, DeckSave};
use neue_core::duel::net::duel_wire;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;

use super::{Around, HOST, LoungeHost, deck_id, plain};
use crate::pages::duel::store::{Kept, Store};

/// A kept deck as its member's list says it, for as long as neither its file nor the rules are others.
pub(super) struct Listed {
    file: (u64, i64),
    mark: (u64, bool),
    info: Option<DeckInfo>,
    deck: Deck,
    library: Option<String>,
}

/// What is to be done of a deck that is brought.
pub(super) struct Settled {
    /// The one whose place it takes.
    pub instead: Option<String>,
    /// The one it is already, and nothing is written.
    pub same: Option<String>,
    /// What it is called.
    pub name: String,
    /// What its member is told.
    pub said: Option<String>,
    brought: Brought,
}

fn brought_file(member: &str) -> Option<String> {
    plain(member).then(|| format!("brought/{member}.json"))
}

fn read(text: &str) -> Option<AllBrought> {
    kotlinx::decode(text, &duel_wire::JSON).ok()
}

/// What was kept of a member's decks as they were brought let go of with them.
pub(super) fn forget(files: &Store, member: &str) -> Result<(), String> {
    match brought_file(member).filter(|file| !files.is_none(file)) {
        Some(file) => files.remove(&file),
        None => Ok(()),
    }
}

/// Where a deck that is saved was brought from; none for one built or changed at the Lounge, and from a page of before.
pub(super) fn from(me: &str, w: &DeckSave) -> Option<String> {
    if w.id.is_some() {
        return None;
    }
    let library = w.library.as_deref().filter(|_| me == HOST).map(lounge_brought::library);
    library.or_else(|| match w.from.as_deref()? {
        "file" => Some(lounge_brought::file(&w.name)),
        CODE => Some(CODE.to_string()),
        _ => None,
    })
}

impl LoungeHost {
    /// A member's decks as they are now, the last written first. Each is read and checked once, however often the list is asked for:
    /// whoever asks must not cost the window its frames.
    pub(super) fn looks_through(&mut self, me: &str, around: &Around<'_>) -> Vec<String> {
        let mut said = self.infos.remove(me).unwrap_or_default();
        let mark = (around.mark, around.rules.is_some());
        let (mut ids, mut now) = (Vec::new(), HashMap::new());
        for found in self.deck_files(me) {
            let Some(id) = deck_id(&found) else { continue };
            let file = (found.length, found.modified);
            let listed = said.remove(id).filter(|listed| (listed.file, listed.mark) == (file, mark));
            let listed = listed.unwrap_or_else(|| {
                let kept = self.read_deck(me, id);
                let deck = kept.as_ref().and_then(|kept| lounge_decks::read(&kept.text));
                let (info, library) = match (&kept, &deck) {
                    (Some(KeptDeck { name, library, .. }), Some(deck)) => {
                        (Some(lounge_decks::info(id, name, deck, &around.issues(deck))), library.clone())
                    }
                    _ => (None, None),
                };
                Listed { file, mark, info, deck: deck.unwrap_or_default(), library }
            });
            now.insert(id.to_string(), listed);
            ids.push(id.to_string());
        }
        self.infos.insert(me.to_string(), now);
        ids
    }

    /// The list a member is sent of them.
    pub(super) fn listed(&mut self, me: &str, around: &Around<'_>) -> Vec<DeckInfo> {
        let ids = self.looks_through(me, around);
        let (here, all) = (self.here(me, &ids), self.brought_of(me, &ids).1);
        let info = |one: &Here<'_>| {
            let info = self.infos.get(me)?.get(one.id)?.info.clone()?;
            let beside = lounge_brought::beside(one, &here, &all);
            Some(DeckInfo { brought: beside.flatten(), changed: beside == Some(None), ..info })
        };
        here.iter().filter_map(info).collect()
    }

    fn here<'a>(&'a self, me: &str, ids: &'a [String]) -> Vec<Here<'a>> {
        let Some(all) = self.infos.get(me) else { return Vec::new() };
        let one = |id: &'a String| {
            let listed = all.get(id)?;
            Some(Here { id, name: &listed.info.as_ref()?.name, deck: &listed.deck })
        };
        ids.iter().filter_map(one).collect()
    }

    /// What is known of those decks as they were brought, and whether the file of it may be written over. A library deck of before this
    /// was kept is as it was brought: there is no changing one in the Lounge's window.
    fn brought_of(&self, me: &str, ids: &[String]) -> (bool, Vec<Brought>) {
        let kept = brought_file(me).map_or(Kept::Unread, |file| self.files.read(&file, read));
        let (ours, mut all) = match kept {
            Kept::None => (true, Vec::new()),
            Kept::Read(all) => (true, all.decks),
            Kept::Unread => (false, Vec::new()),
        };
        all.retain(|one| ids.contains(&one.id));
        for id in ids.iter().filter(|_| me == HOST) {
            let listed = self.infos.get(me).and_then(|all| all.get(id));
            let Some((listed, library)) = listed.and_then(|l| Some((l, l.library.as_ref()?))) else { continue };
            let Some(info) = listed.info.as_ref().filter(|_| all.iter().all(|one| one.id != *id)) else { continue };
            all.push(Brought {
                id: id.clone(),
                from: lounge_brought::library(library),
                title: info.name.clone(),
                name: info.name.clone(),
                cards: lounge_brought::cards(&listed.deck),
                at: listed.file.1,
            });
        }
        (ours, all)
    }

    /// What becomes of a deck that is brought `from` there.
    pub(super) fn settles(
        &mut self,
        me: &str,
        (from, title, deck): (&str, &str, &Deck),
        around: &Around<'_>,
    ) -> Settled {
        let ids = self.looks_through(me, around);
        let (here, all) = (self.here(me, &ids), self.brought_of(me, &ids).1);
        let canonical = |id: CardId| around.cards.map_or(id, |cards| card_identity::canonical(id, cards));
        let becomes = lounge_brought::settle((from, title, deck), &here, &all, &canonical);
        let called = |id: &str| here.iter().find(|one| one.id == id).map(|one| one.name.to_string());
        let title = lounge_decks::name(title);
        let (instead, same, name, of) = match &becomes {
            Becomes::Here(id) => (None, Some(id.clone()), called(id).unwrap_or_default(), None),
            Becomes::Instead(id, name) => (Some(id.clone()), None, name.clone(), Some(id)),
            Becomes::More(name, Beside::Changed(id)) => (None, None, name.clone(), Some(id)),
            Becomes::More(name, _) => (None, None, name.clone(), None),
        };
        let said = lounge_brought::words(&becomes, &title, &name, of.is_some_and(|id| self.is_readied(me, id)));
        let brought = Brought {
            id: String::new(),
            from: from.to_string(),
            title,
            name: name.clone(),
            cards: lounge_brought::cards(deck),
            at: around.now,
        };
        Settled { instead, same, name, said, brought }
    }

    /// Whether the seat a member has is readied with a deck for a duel that is not dealt yet.
    fn is_readied(&self, me: &str, deck: &str) -> bool {
        let seat = self.lounge.seat_of(me).filter(|(room, _)| !room.playing && !room.siding());
        seat.is_some_and(|(room, at)| {
            room.seats.get(at).is_some_and(|seat| seat.ready && seat.deck.as_deref() == Some(deck))
        })
    }

    /// A deck that was brought is kept under `id`: what it was is written beside it.
    pub(super) fn was_brought(&mut self, me: &str, id: &str, settled: Settled) {
        let ids = self.deck_ids(me);
        let (ours, mut all) = self.brought_of(me, &ids);
        let Some(file) = brought_file(me).filter(|_| ours) else { return };
        all.retain(|one| one.id != id);
        all.push(Brought { id: id.to_string(), ..settled.brought });
        let written = kotlinx::encode(&AllBrought { decks: all }, &duel_wire::JSON)
            .map_err(|_| "it does not write".to_string())
            .and_then(|text| self.files.write(&file, &text));
        if let Err(why) = written {
            self.unsaid.push(format!("When a deck was brought to the Lounge could not be kept: {why}"));
        }
    }

    /// Whoever has a deck at a seat has it there by the name it has now.
    pub(super) fn is_called(&mut self, me: &str, deck: &str, name: &str) {
        let seats = self.lounge.rooms.iter_mut().filter(|room| !room.playing && !room.siding());
        for seat in seats.flat_map(|room| &mut room.seats) {
            let theirs = [&seat.member, &seat.ai_deck_of].into_iter().any(|of| of.as_deref() == Some(me));
            if theirs && seat.deck.as_deref() == Some(deck) {
                seat.deck_name = name.to_string();
            }
        }
    }
}
