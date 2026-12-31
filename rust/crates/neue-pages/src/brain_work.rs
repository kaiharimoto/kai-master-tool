//! A deck's brain for whoever works on it away from the window (`AiSleep.kt`'s `brainRead` and `sleepRecheck`, `Swarms.kt`'s
//! asks of the app): Sleep and Heavy Swarm. What only the window knows is asked there, quickly; what takes long is done on the
//! caller's own thread, and what comes of it is written only where nothing moved meanwhile.

use std::sync::Arc;

use neue_core::ai::brain::brain_checks::BrainCheck;
use neue_core::ai::brain::brain_items::BrainItem;
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::evidence::ledger::Proven;
use neue_core::ai::playbook::playbook::{Kind, Play, Playbook};
use neue_core::ai::playbook::playbook_edits::Draft;
use neue_core::ai::swarm::rate::counted::Counted;
use neue_core::ai::swarm::rate::parts::WebDeck;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::WebEntry;
use neue_profile::DataRoot;
use neue_store::decks;

use crate::ai::AiState;
use crate::ai::crews::Wishes;
use crate::effects;
use crate::shell::App;
use crate::tools::{brain, brains, files, learn};
use crate::webs::Webs;
use crate::work::Asked;

/// Every item of a brain, as the stores say its state is for a view of it (`BrainRead.items`).
pub type Items = Box<dyn Fn(&BrainView) -> Vec<BrainItem> + Send + Sync>;

/// A deck's brain as the stores hold it now.
pub struct Brain {
    /// The playbook as it is kept.
    pub book: Playbook,
    /// The guide's entries.
    pub guide: Vec<String>,
    /// The ledger of numbers.
    pub ledger: Vec<Proven>,
    /// This device's own checks.
    pub checks: Vec<BrainCheck>,
    /// Its items, for a view of it.
    pub items: Items,
}

const CLOSED: &str = "the window closed";

/// `brainRead(deck)`; none when a store of it cannot be read, or the window closed.
#[must_use]
pub fn read(window: &Wishes, deck: &str) -> Option<Brain> {
    let of = deck.to_string();
    let (read, root, cards) = window.does(move |app| {
        let read = brain::read(app, &of)?;
        Some((read, app.folder.clone(), app.builder.cards.clone()))
    })??;
    let brain::BrainRead { book, guide, ledger, checks, prints } = read;
    let stands = checks.clone();
    let items = move |v: &BrainView| {
        let of = brain::BrainRead {
            book: v.book.clone(),
            guide: v.guide.clone(),
            ledger: v.ledger.clone(),
            checks: stands.clone(),
            prints: prints.clone(),
        };
        of.items_of(root.as_ref(), &cards)
    };
    Some(Brain { book, guide, ledger, checks, items: Box::new(items) })
}

/// The builder's deck's print when it is `deck`, saved and not empty; else nothing.
#[must_use]
pub fn open_print(window: &Wishes, deck: &str) -> String {
    let of = deck.to_string();
    let prints = window.does(move |app| brain::prints_now(app, &of)).unwrap_or_default();
    prints.into_iter().next().unwrap_or_default()
}

/// Every deck of the library's, by its id; none where it cannot be read, or the window closed.
#[must_use]
pub fn deck_ids(window: &Wishes) -> Option<Vec<String>> {
    window.does(|app| decks::ids(app.library.as_deref()?).ok()).flatten()
}

/// The print of a deck as it is saved now, or as it is open; empty where it cannot be read, or the window closed.
#[must_use]
pub fn deck_print(window: &Wishes, deck: &str) -> String {
    let of = deck.to_string();
    window.does(move |app| learn::deck_print(app, &of)).unwrap_or_default()
}

/// What a deck's entries are measured and followed with, taken from the window.
struct Bench {
    on: crate::tools::measure::Bench,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
}

fn bench(window: &Wishes, deck: &str) -> Result<Bench, String> {
    let of = deck.to_string();
    let made = window.does(move |app| {
        let on = brains::bench(app, &of)?;
        Ok(Bench { on, cards: app.builder.cards.clone(), root: app.folder.clone() })
    });
    made.unwrap_or_else(|| Err(CLOSED.to_string()))
}

/// `AiBrainTools.measure(deck, stale)`: those run again by the app's own checks: their records, and nothing written.
#[must_use]
pub fn measure(window: &Wishes, deck: &str, stale: &[Play]) -> Vec<BrainCheck> {
    let Ok(Bench { on, cards, root }) = bench(window, deck) else { return Vec::new() };
    let (matchups, rest): (Vec<Play>, Vec<Play>) =
        stale.iter().filter(|p| p.kind != Kind::Principle).cloned().partition(|p| p.kind == Kind::Matchup);
    let of = deck.to_string();
    let mut out = if matchups.is_empty() {
        Vec::new()
    } else {
        window.does(move |app| brains::by_games(app, &of, &matchups).records).unwrap_or_default()
    };
    let kit = effects::kit(root.as_ref(), &cards);
    if let Ok(measured) = on.measure(&rest, &kit, &cards, &Asked::default()) {
        out.extend(measured.into_iter().flat_map(|m| m.records));
    }
    out
}

/// `AiLearn.check(deck, lines)`: those lines followed on the engine, each one's check written into the playbook; why it did not
/// run, or that the deck changed while it did.
#[must_use]
pub fn check(window: &Wishes, deck: &str, ids: &[String]) -> Option<String> {
    let (of, asked) = (deck.to_string(), ids.to_vec());
    let lines = match window.does(move |app| learn::lines(app, &of, asked, None)) {
        Some(Ok(Ok(lines))) => lines,
        Some(Ok(Err(why)) | Err(why)) => return Some(why),
        None => return Some(CLOSED.to_string()),
    };
    let print = lines.deck.fingerprint.clone();
    let pool = lines.cards.clone();
    let kit = effects::kit(lines.root.as_ref(), &pool);
    let ran = learn::follow(lines, (&kit, &pool), &Asked::default());
    let of = deck.to_string();
    match window.does(move |app| learn::proved(app, &of, &print, &ran, None)) {
        // What a deck that moved is told ends on it: nothing was written.
        Some(Ok(said)) if said.is_error || said.content.ends_with(learn::DECK_MOVED) => Some(said.content),
        Some(Ok(_)) => None,
        Some(Err(why)) => Some(why),
        None => Some(CLOSED.to_string()),
    }
}

/// Those decisions and rulings of the playbook measured by the search and the engine, each one's record kept; why it was not done, or
/// that the deck changed while it was.
#[must_use]
pub fn prove(window: &Wishes, deck: &str, ids: &[String]) -> Option<String> {
    let Bench { on, cards, root } = match bench(window, deck) {
        Ok(bench) => bench,
        Err(why) => return Some(why),
    };
    if cards.cards().is_empty() {
        return Some(learn::NO_CARDS.to_string());
    }
    let (of, asked) = (deck.to_string(), ids.to_vec());
    let Some(book) = window.does(move |app| files::playbook(app, &of)).flatten() else {
        return Some("the playbook could not be read".to_string());
    };
    let entries: Vec<Play> = asked.iter().filter_map(|id| book.entry(id)).cloned().collect();
    let print = deck_print(window, deck);
    let kit = effects::kit(root.as_ref(), &cards);
    let found = match on.measure(&entries, &kit, &cards, &Asked::default()) {
        Ok(found) => found.into_iter().flat_map(|m| m.records).collect(),
        Err(why) => return Some(why),
    };
    if deck_print(window, deck) != print {
        return Some(learn::DECK_MOVED.to_string());
    }
    let of = deck.to_string();
    let kept = window.does(move |app| brains::records(app, &of, found));
    kept.unwrap_or_else(|| Err(CLOSED.to_string())).err()
}

/// What the app has counted of how `deck` is played: the openings its last map found, the person's own judged decisions and their
/// games, each opponent by its deck in the web. What is not there counts for nothing.
#[must_use]
pub fn counted(window: &Wishes, deck: &str) -> Counted {
    let of = deck.to_string();
    window.does(move |app| brains::counted(app, &of)).unwrap_or_default()
}

/// `AiLearn.save(book)`: the playbook written, and in words beside it, where it still reads as `was`, which `book` was made
/// from. Read and written in one go on the window's thread, where the person's own hand and Ai's tools write it: what they put
/// in it since is never written over. False when it reads otherwise, and nothing is written.
///
/// # Errors
///
/// It is as it was: why.
pub fn save(window: &Wishes, root: &DataRoot, was: &Playbook, book: &Playbook) -> Result<bool, String> {
    let (at, before, after) = (root.clone(), was.clone(), book.clone());
    let said = window.does(move |app| {
        let name = learn::deck_name(app, &after.deck_id);
        crate::playbooks::save_over(&at, &before, &after, &name)
    });
    // Closed, no window writes it any more.
    said.unwrap_or_else(|| crate::playbooks::save_over(root, was, book, "the deck"))
}

/// `AiLearn.keep(deck, listOf(draft))`: the person's own correction kept in the playbook: the answer in words.
#[must_use]
pub fn correct(window: &Wishes, deck: &str, draft: &Draft) -> String {
    let (of, draft) = (deck.to_string(), draft.clone());
    window
        .does(move |app| crate::playbooks::keep(app, &of, &[draft], None))
        .unwrap_or_else(|| "Not kept: the window closed.".to_string())
}

/// Whether the panel answers now in a conversation of `AiSession.DECK_MODES` about `deck` (`learningBusy`).
#[must_use]
pub fn tuning(window: &Wishes, deck: &str) -> bool {
    let of = deck.to_string();
    let answers = move |app: &mut App| {
        app.held::<AiState>().is_some_and(|ai| {
            ai.running()
                && ai.session().is_some_and(|s| {
                    s.deck_id.as_deref() == Some(of.as_str())
                        && neue_core::ai::chat::DECK_MODES.contains(&s.mode.as_str())
                })
        })
    };
    window.does(answers).unwrap_or(false)
}

/// The decks of the web that holds `deck`, each by its name and its share.
#[must_use]
pub fn web(window: &Wishes, deck: &str) -> Vec<WebDeck> {
    let of = deck.to_string();
    window.does(move |app| web_of(app, &of)).unwrap_or_default()
}

/// [`web`] on the window's own thread.
pub(crate) fn web_of(app: &mut App, deck: &str) -> Vec<WebDeck> {
    app.with(|webs: &mut Webs, app| {
        let Some(web) = webs.library().web_of(Some(deck)).cloned() else { return Vec::new() };
        let one = |e: &WebEntry| WebDeck {
            id: e.deck_id.clone(),
            name: learn::known_name(app, &e.deck_id).unwrap_or_else(|| e.deck_id.chars().take(8).collect()),
            share: f64::from(e.share.unwrap_or(0)) / 100.0,
            mine: e.mine || e.deck_id == deck,
        };
        web.entries.iter().map(one).collect()
    })
}

/// A deck's name in the library; none where it is not there.
#[must_use]
pub fn deck_name(window: &Wishes, deck: &str) -> Option<String> {
    let of = deck.to_string();
    window.does(move |app| learn::known_name(app, &of))?
}

/// A deck as it is kept: the builder's while it is open there, else the library's.
#[must_use]
pub fn deck(window: &Wishes, id: &str) -> Option<Deck> {
    let id = id.to_string();
    window.does(move |app| learn::deck_of(app, &id).ok().flatten())?
}

/// Every card there is; none where the window has closed.
#[must_use]
pub fn cards(window: &Wishes) -> Arc<CardIndex> {
    window.does(|app| Arc::clone(&app.builder.cards)).unwrap_or_default()
}

/// Whether the library has no such deck; one that cannot be read, or a window that has closed, is not taken for gone.
#[must_use]
pub fn deck_is_gone(window: &Wishes, deck: &str) -> bool {
    let of = deck.to_string();
    window.does(move |app| crate::tools::is_gone(app, &of)).unwrap_or(false)
}

/// A card by its name: its own, and its text.
#[must_use]
pub fn card(window: &Wishes, name: &str) -> Option<(String, String)> {
    let name = kotlin::trim(name).to_string();
    window.does(move |app| app.builder.cards.by_name(&name).map(|c| (c.name.clone(), c.description.clone())))?
}

/// Whether `reference` names a replay a course holds out for its exam, whichever deck it teaches.
#[must_use]
pub fn held_out(window: &Wishes, reference: &str) -> bool {
    let reference = reference.to_string();
    // Where that cannot be said it is held out: the exam is never shown to a study.
    window.does(move |app| learn::holds_out(app, &reference)).unwrap_or(true)
}
