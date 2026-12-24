//! The changes Ai proposes, as their deck's book keeps them in `ai/proposals/<deck>.json` (`AiProposals.kt`): what became of each
//! is read from there when a conversation comes on screen, and put there when the person puts one aside.

use neue_core::ai::proposals::proposals::{self, DECLINED, Proposal, ProposalBook};
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::rows::Entry;
use super::state::AiState;
use super::stored;
use crate::library;
use crate::shell::App;

/// Where `deck`'s book is, in the app's folder.
fn at(deck: &str) -> String {
    format!("ai/{}", proposals::path(deck))
}

/// `proposalBook(deckId)`, to be written back: none where its file is there and does not read, which is then never written over.
/// Kotlin's reads a broken one as empty, and the next proposal kept writes over it.
fn book(root: &DataRoot, deck: &str) -> Option<ProposalBook> {
    let path = at(deck);
    if !stored::there(root, &path) {
        return Some(proposals::decode(None));
    }
    let text = String::from_utf8(root.read(&path).ok()?).ok()?;
    let kept = proposals::decode(Some(&text));
    let holds = !kept.proposals.is_empty() || !kept.deck_id.is_empty() || kotlin::is_blank(&text);
    holds.then_some(kept)
}

/// `keepProposal(p)`: `p` in its deck's book, in place of the one with its id.
fn keep(root: &DataRoot, p: Proposal) -> Result<(), String> {
    let path = at(&p.deck_id);
    let kept = book(root, &p.deck_id)
        .ok_or_else(|| format!("{path} could not be read just now, so nothing is written over it. Try again."))?;
    let unkept = |why: String| format!("Not now could not be kept: {why}");
    let deck_id = p.deck_id.clone();
    let text = proposals::encode(&ProposalBook { deck_id, ..kept }.put(p)).map_err(|why| unkept(why.to_string()))?;
    let folder = format!("ai/{}", proposals::FOLDER);
    root.create_dir(&folder).and_then(|()| root.write(&path, text.as_bytes())).map_err(|why| unkept(why.to_string()))
}

/// `Not now` on the proposal at `row`: put aside in its deck's book, and only then on its card.
pub(super) fn decline(app: &mut App, row: usize) {
    let said = app.with(|ai: &mut AiState, app| {
        let Some(Entry::Proposed(p)) = ai.rows().get(row) else { return None };
        let aside = Proposal { state: DECLINED.to_string(), decided_at: Some(library::now()), ..(**p).clone() };
        if let Some(root) = &app.folder
            && let Err(why) = keep(root, aside.clone())
        {
            return Some(why);
        }
        ai.became_of(vec![(row, aside)]);
        None
    });
    if let Some(why) = said {
        app.note(why);
    }
}

/// `proposalNow(p)` for each on screen, once each time its conversation is put there. Whether any stands otherwise than was drawn.
pub(super) fn settle(app: &mut App) -> bool {
    if !app.held::<AiState>().is_some_and(|ai| ai.unsettled) {
        return false;
    }
    app.with(|ai: &mut AiState, app| {
        ai.unsettled = false;
        let Some(root) = &app.folder else { return false };
        let mut books: Vec<(String, Option<ProposalBook>)> = Vec::new();
        let mut now = Vec::new();
        for (row, entry) in ai.rows().iter().enumerate() {
            let Entry::Proposed(p) = entry else { continue };
            if !books.iter().any(|(deck, _)| *deck == p.deck_id) {
                books.push((p.deck_id.clone(), book(root, &p.deck_id)));
            }
            let kept = books.iter().find(|(deck, _)| *deck == p.deck_id).and_then(|(_, book)| book.as_ref());
            if let Some(kept) = kept.and_then(|book| book.by_id(&p.id)).filter(|kept| **kept != **p) {
                now.push((row, kept.clone()));
            }
        }
        let any = !now.is_empty();
        ai.became_of(now);
        any
    })
}
