//! The changes Ai proposes, as their deck's book keeps them in `ai/proposals/<deck>.json` (`AiProposals.kt`): what became of each
//! is read from there when a conversation comes on screen, and put there when the person applies one or puts it aside.

use neue_core::ai::proposals::proposals::{self, APPLIED, DECLINED, OPEN, Proposal, ProposalBook};
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::rows::Entry;
use super::state::AiState;
use super::stored;
use crate::library;
use crate::prep::Prep;
use crate::shell::App;
use crate::tools;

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

/// `Apply` on the proposal at `row`: made on the builder as one step of undo, and kept so in its deck's book. What came of it is
/// said on its card. One decided elsewhere since it was drawn is shown as it stands, and nothing is made of it again.
pub(super) fn apply(app: &mut App, row: usize) {
    let p = app.held::<AiState>().filter(|ai| !ai.running()).and_then(|ai| match ai.rows().get(row) {
        Some(Entry::Proposed(p)) => Some((**p).clone()),
        _ => None,
    });
    let Some(p) = p else { return };
    let kept = app.folder.as_ref().and_then(|root| book(root, &p.deck_id)).and_then(|book| book.by_id(&p.id).cloned());
    if kept.as_ref().is_none_or(|kept| kept.state == OPEN) {
        let tools::Decided { made, said } = tools::apply_proposal(app, &p);
        app.with(|ai: &mut AiState, _| {
            if made {
                ai.made.insert(p.id.clone());
            }
            ai.applied.insert(p.id, said);
        });
    }
    app.with(|ai: &mut AiState, _| ai.unsettled = true);
    settle(app);
}

/// What the games since say of each proposal applied on screen (`Proposals.outcome`), read as its conversation is put there.
fn since(app: &mut App) -> bool {
    let of = |ai: &AiState| {
        let on = ai.rows().iter().filter_map(|row| if let Entry::Proposed(p) = row { Some(p) } else { None });
        on.filter(|p| p.state == APPLIED).map(|p| (**p).clone()).collect::<Vec<_>>()
    };
    let applied = app.held::<AiState>().map(of).unwrap_or_default();
    if applied.is_empty() {
        return false;
    }
    let said: Vec<(String, String)> = app.with(|prep: &mut Prep, app| {
        let read = |p: &Proposal| proposals::outcome(p, &prep.read_ledger(app, Some(&p.deck_id), None).all);
        applied.iter().filter_map(|p| Some((p.id.clone(), proposals::outcome_words(&read(p)?)))).collect()
    });
    app.with(|ai: &mut AiState, _| {
        let now = said.into_iter().collect();
        let other = ai.since != now;
        ai.since = now;
        other
    })
}

/// `proposalNow(p)` for each on screen, once each time its conversation is put there. Whether any stands otherwise than was drawn.
pub(super) fn settle(app: &mut App) -> bool {
    if !app.held::<AiState>().is_some_and(|ai| ai.unsettled) {
        return false;
    }
    let changed = app.with(|ai: &mut AiState, app| {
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
            let mut stands = kept.and_then(|book| book.by_id(&p.id)).unwrap_or(p).clone();
            // Made, though its book could not be written: a second press would make it twice.
            if stands.state == OPEN && ai.made.contains(&p.id) {
                stands.state = APPLIED.to_string();
            }
            if stands != **p {
                now.push((row, stands));
            }
        }
        let any = !now.is_empty();
        ai.became_of(now);
        any
    });
    since(app) || changed
}
