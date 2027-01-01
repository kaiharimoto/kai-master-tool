//! The decks of the events that lie ahead: what a person will look at in a hall, where there may be no network.

use crate::stored::generated::{PrepDoc, WebLibrary};

/// The ids of those decks, each once: of every event from `today` on, the nearest first, the person's own deck and then the decks of its field.
/// An event with no date yet lies nowhere.
#[must_use]
pub fn decks(doc: &PrepDoc, webs: &WebLibrary, today: &str) -> Vec<String> {
    let mut events: Vec<_> = doc.events.iter().filter(|e| !e.date.is_empty() && e.date.as_str() >= today).collect();
    events.sort_by(|a, b| a.date.cmp(&b.date));
    let mut all: Vec<String> = Vec::new();
    for event in events {
        let field = webs.webs.iter().find(|web| Some(&web.id) == event.web_id.as_ref());
        let field = field.into_iter().flat_map(|web| web.entries.iter().map(|e| &e.deck_id));
        for id in event.deck_id.iter().chain(field) {
            if !all.contains(id) {
                all.push(id.clone());
            }
        }
    }
    all
}
