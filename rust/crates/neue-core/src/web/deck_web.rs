//! `core/web/DeckWeb.kt`: a web of decks, the field expected at an event, and every web kept together. The documents are
//! [`crate::stored::generated`]'s; what is done to them is here.
//!
//! Parity lane: `deck-web`.

use crate::ai::web::one_line;
use crate::stored::generated::{DeckWeb, WebEntry, WebLibrary};

/// `WebEntry.SOURCE_TOPS`: a share taken from top cuts.
pub const SOURCE_TOPS: &str = "tops";
/// `WebEntry.SOURCE_ESTIMATE`: a guess of the room.
pub const SOURCE_ESTIMATE: &str = "estimate";
/// `WebEntry.SOURCE_HAND`: the person's own number.
pub const SOURCE_HAND: &str = "hand";

/// `WebEntry(deckId, mine, share)`.
#[must_use]
pub fn entry_of(deck_id: &str, mine: bool, share: Option<i32>) -> WebEntry {
    WebEntry { deck_id: deck_id.to_string(), mine, share, share_source: None }
}

impl DeckWeb {
    /// Its name as it goes into anybody's words: one line, whatever a file or another device brought.
    #[must_use]
    pub fn named(&self) -> String {
        one_line::joined(&self.name)
    }

    /// `mine`: the person's decks, in the web's order.
    pub fn mine(&self) -> impl Iterator<Item = &WebEntry> {
        self.entries.iter().filter(|e| e.mine)
    }

    /// `has`.
    #[must_use]
    pub fn has(&self, deck_id: &str) -> bool {
        self.entry(deck_id).is_some()
    }

    /// `entry`: the first of that deck.
    #[must_use]
    pub fn entry(&self, deck_id: &str) -> Option<&WebEntry> {
        self.entries.iter().find(|e| e.deck_id == deck_id)
    }

    /// `position`: where the deck stands, from 1.
    #[must_use]
    pub fn position(&self, deck_id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.deck_id == deck_id).map(|at| at + 1)
    }

    /// `with`: `entry` at the end; a deck already in the web stays where it is.
    #[must_use]
    pub fn with(mut self, entry: WebEntry) -> Self {
        if !self.has(&entry.deck_id) {
            self.entries.push(entry);
        }
        self
    }

    /// `without`.
    #[must_use]
    pub fn without(mut self, deck_id: &str) -> Self {
        self.entries.retain(|e| e.deck_id != deck_id);
        self
    }

    /// `starred`.
    #[must_use]
    pub fn starred(self, deck_id: &str, mine: bool) -> Self {
        self.edit(deck_id, |e| e.mine = mine)
    }

    /// `shared`: the deck's share of the field, 0 to 100, with where it came from; both cleared with none.
    #[must_use]
    pub fn shared(self, deck_id: &str, share: Option<i32>, source: Option<&str>) -> Self {
        self.edit(deck_id, |e| {
            e.share = share.map(|s| s.clamp(0, 100));
            e.share_source = source.filter(|_| share.is_some()).map(String::from);
        })
    }

    /// `moved`: the deck put at `index`, from 0, held to the web's ends; the others close up round it.
    #[must_use]
    pub fn moved(mut self, deck_id: &str, index: i32) -> Self {
        let Some(entry) = self.entry(deck_id).cloned() else { return self };
        self.entries.retain(|e| e.deck_id != deck_id);
        let at = usize::try_from(index.max(0)).unwrap_or(usize::MAX).min(self.entries.len());
        self.entries.insert(at, entry);
        self
    }

    /// `neighbour`: the deck so many along from this one, round from the last to the first; none when it is not in the web,
    /// or is alone.
    #[must_use]
    pub fn neighbour(&self, deck_id: &str, step: i32) -> Option<&str> {
        let at = i32::try_from(self.position(deck_id)?).ok()? - 1;
        let size = i32::try_from(self.entries.len()).ok().filter(|n| *n >= 2)?;
        let to = usize::try_from(at.wrapping_add(step).rem_euclid(size)).ok()?;
        self.entries.get(to).map(|e| e.deck_id.as_str())
    }

    /// `totalShare`: the shares written down, added up.
    #[must_use]
    pub fn total_share(&self) -> i32 {
        self.entries.iter().filter_map(|e| e.share).fold(0, i32::wrapping_add)
    }

    fn edit(mut self, deck_id: &str, change: impl Fn(&mut WebEntry)) -> Self {
        self.entries.iter_mut().filter(|e| e.deck_id == deck_id).for_each(change);
        self
    }
}

impl WebLibrary {
    /// `byId`.
    #[must_use]
    pub fn by_id(&self, id: Option<&str>) -> Option<&DeckWeb> {
        let id = id?;
        self.webs.iter().find(|w| w.id == id)
    }

    /// `webOf`: the web a deck belongs to.
    #[must_use]
    pub fn web_of(&self, deck_id: Option<&str>) -> Option<&DeckWeb> {
        let id = deck_id?;
        self.webs.iter().find(|w| w.has(id))
    }

    /// `deckIds`: whether some web holds the deck.
    #[must_use]
    pub fn holds(&self, deck_id: &str) -> bool {
        self.web_of(Some(deck_id)).is_some()
    }

    /// `put`: `web` in place of the one with its id, else last; its decks leave any other web.
    #[must_use]
    pub fn with_web(mut self, web: DeckWeb) -> Self {
        for other in self.webs.iter_mut().filter(|w| w.id != web.id) {
            other.entries.retain(|e| !web.has(&e.deck_id));
        }
        if self.by_id(Some(&web.id)).is_none() {
            self.webs.push(web);
            return self;
        }
        for other in self.webs.iter_mut().filter(|w| w.id == web.id) {
            other.clone_from(&web);
        }
        self
    }

    /// `remove`.
    #[must_use]
    pub fn remove(mut self, id: &str) -> Self {
        self.webs.retain(|w| w.id != id);
        self
    }
}

impl Default for WebLibrary {
    /// `WebLibrary.EMPTY`.
    fn default() -> Self {
        WebLibrary { webs: Vec::new() }
    }
}
