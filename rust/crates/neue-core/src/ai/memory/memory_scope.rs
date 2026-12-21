//! `core/ai/memory/MemoryScope.kt`: which deck's or web's notes Ai reads now, one file at a time, never the library.
//!
//! `WebLibrary.byId` and `webOf`, which it reads, are written here over the stored library.
//!
//! Parity lane: `ai-memory`.

use crate::stored::generated::{DeckWeb, WebLibrary};

use super::ai_memory::{self, MemoryKind};

/// `MemoryScope`: a kind of file, the deck's or web's id and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryScope {
    /// The kind of file.
    pub kind: MemoryKind,
    /// The deck's or web's id.
    pub id: String,
    /// Its name.
    pub name: String,
}

impl MemoryScope {
    /// `path`.
    #[must_use]
    pub fn path(&self) -> String {
        ai_memory::path(self.kind, Some(&self.id))
    }
}

/// `WebLibrary.byId(id)`.
fn by_id<'a>(webs: &'a WebLibrary, id: Option<&str>) -> Option<&'a DeckWeb> {
    let id = id?;
    webs.webs.iter().find(|w| w.id == id)
}

/// `WebLibrary.webOf(deckId)`.
fn web_of<'a>(webs: &'a WebLibrary, deck_id: &str) -> Option<&'a DeckWeb> {
    webs.webs.iter().find(|w| w.entries.iter().any(|e| e.deck_id == deck_id))
}

/// `MemoryScope.of(page, openDeckId, openDeckName, selectedWebId, webs)`: on Format, Siding or Prep the web looked
/// at; elsewhere the open deck, its web's notes when it is in one; nothing while the deck was never saved.
#[must_use]
pub fn of(
    page: &str,
    open_deck_id: Option<&str>,
    open_deck_name: &str,
    selected_web_id: Option<&str>,
    webs: &WebLibrary,
) -> Option<MemoryScope> {
    let web = |w: &DeckWeb| MemoryScope { kind: MemoryKind::Web, id: w.id.clone(), name: w.name.clone() };
    if (page == "FORMAT" || page == "SIDING" || page == "PREP")
        && let Some(w) = by_id(webs, selected_web_id)
    {
        return Some(web(w));
    }
    let id = open_deck_id?;
    if let Some(w) = web_of(webs, id) {
        return Some(web(w));
    }
    let name = if crate::kotlin::is_blank(open_deck_name) { "this deck" } else { open_deck_name };
    Some(MemoryScope { kind: MemoryKind::Deck, id: id.to_string(), name: name.to_string() })
}
